// SPDX-License-Identifier: GPL-3.0-or-later
#include "audio_output.h"
#include <windows.h>
#include <mmeapi.h>
#include <math.h>
#include <stdint.h>
#include <string.h>
#include <libavcodec/avcodec.h>
#include <libavutil/mem.h>
#include <libswresample/swresample.h>

enum {
    PCM = 1,
    ALAC = 2,
    AAC_LC = 4,
    AAC_ELD = 8,
    SAMPLE_RATE = 44100,
    CHANNELS = 2,
    FRAME_BYTES = CHANNELS * sizeof(int16_t),
    MAX_FRAME_SAMPLES = 4096,
    QUEUE_LIMIT = SAMPLE_RATE / 10,
    PREROLL = SAMPLE_RATE * 25 / 1000,
    BUFFER_COUNT = 16,
};

struct audio_buffer {
    WAVEHDR header;
    int16_t samples[MAX_FRAME_SAMPLES * CHANNELS];
};

static struct {
    CRITICAL_SECTION lock;
    unsigned char codec;
    unsigned short samples_per_frame;
    AVCodecContext *decoder;
    AVPacket *packet;
    AVFrame *decoded;
    AVFrame *pcm;
    SwrContext *resampler;
    HWAVEOUT device;
    struct audio_buffer buffers[BUFFER_COUNT];
    BOOL playing;
    float gain;
    ULONGLONG retry_device_at;
} output;

void audio_output_init(void) {
    InitializeCriticalSection(&output.lock);
    output.gain = 1.f;
}

static void flush_device(void) {
    if (!output.device) return;
    waveOutReset(output.device);
    for (int i = 0; i < BUFFER_COUNT; i++) {
        WAVEHDR *header = &output.buffers[i].header;
        if (header->dwFlags & WHDR_PREPARED) {
            waveOutUnprepareHeader(output.device, header, sizeof(*header));
        }
    }
    output.playing = FALSE;
}

static BOOL open_device(void) {
    if (output.device) return TRUE;
    ULONGLONG now = GetTickCount64();
    if (now < output.retry_device_at) return FALSE;
    const WAVEFORMATEX format = {
        .wFormatTag = WAVE_FORMAT_PCM,
        .nChannels = CHANNELS,
        .nSamplesPerSec = SAMPLE_RATE,
        .nAvgBytesPerSec = SAMPLE_RATE * FRAME_BYTES,
        .nBlockAlign = FRAME_BYTES,
        .wBitsPerSample = 16,
    };
    HWAVEOUT device = NULL;
    if (waveOutOpen(&device, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) != MMSYSERR_NOERROR) {
        output.retry_device_at = now + 1000;
        return FALSE;
    }
    output.device = device;
    return TRUE;
}

static void play_pcm(const uint8_t *pcm, int frames) {
    if (frames <= 0 || frames > MAX_FRAME_SAMPLES || !open_device()) return;
    unsigned int queued = 0;
    struct audio_buffer *available = NULL;
    for (int i = 0; i < BUFFER_COUNT; i++) {
        struct audio_buffer *buffer = &output.buffers[i];
        if (buffer->header.dwFlags & WHDR_PREPARED) {
            if (waveOutUnprepareHeader(output.device, &buffer->header, sizeof(buffer->header)) != MMSYSERR_NOERROR) {
                queued += buffer->header.dwBufferLength / FRAME_BYTES;
                continue;
            }
        }
        if (!available) available = buffer;
    }
    // Keep jitter buffering short and drop excess audio when the sender bursts.
    if (!available || queued + (unsigned int)frames > QUEUE_LIMIT) return;
    if (queued == 0) {
        output.playing = waveOutPause(output.device) != MMSYSERR_NOERROR;
    }
    size_t bytes = (size_t)frames * FRAME_BYTES;
    memcpy(available->samples, pcm, bytes);
    if (output.gain != 1.f) {
        for (int i = 0; i < frames * CHANNELS; i++) {
            available->samples[i] = (int16_t)(available->samples[i] * output.gain);
        }
    }
    WAVEHDR *header = &available->header;
    *header = (WAVEHDR){ .lpData = (char *)available->samples, .dwBufferLength = (DWORD)bytes };
    if (waveOutPrepareHeader(output.device, header, sizeof(*header)) != MMSYSERR_NOERROR) return;
    if (waveOutWrite(output.device, header, sizeof(*header)) != MMSYSERR_NOERROR) {
        flush_device();
        if (waveOutClose(output.device) == MMSYSERR_NOERROR) output.device = NULL;
        return;
    }
    if (!output.playing && queued + (unsigned int)frames >= PREROLL) {
        output.playing = waveOutRestart(output.device) == MMSYSERR_NOERROR;
    }
}

static void free_decoder(void) {
    swr_free(&output.resampler);
    av_frame_free(&output.pcm);
    av_frame_free(&output.decoded);
    av_packet_free(&output.packet);
    avcodec_free_context(&output.decoder);
}

static BOOL open_decoder(void) {
    // AirPlay's 44.1 kHz stereo audio configurations match the receiver's
    // negotiated compression type: ALAC magic cookie or AAC AudioSpecificConfig.
    uint8_t alac[] = {
        0, 0, 0, 36, 'a', 'l', 'a', 'c', 0, 0, 0, 0,
        0, 0, 1, 96, 0, 16, 40, 10, 14, 2, 0, 255, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0xac, 0x44,
    };
    uint8_t eld[] = { 0xf8, 0xe8, 0x50, 0 };
    const uint8_t lc[] = { 0x12, 0x10 };
    const uint8_t *config;
    size_t config_size;
    enum AVCodecID codec_id;
    switch (output.codec) {
    case ALAC:
        if (output.samples_per_frame > 0 && output.samples_per_frame <= MAX_FRAME_SAMPLES) {
            alac[14] = (uint8_t)(output.samples_per_frame >> 8);
            alac[15] = (uint8_t)output.samples_per_frame;
        }
        config = alac;
        config_size = sizeof(alac);
        codec_id = AV_CODEC_ID_ALAC;
        break;
    case AAC_LC:
        config = lc;
        config_size = sizeof(lc);
        codec_id = AV_CODEC_ID_AAC;
        break;
    case AAC_ELD:
        if (output.samples_per_frame == 512) eld[2] &= ~0x10;
        config = eld;
        config_size = sizeof(eld);
        codec_id = AV_CODEC_ID_AAC;
        break;
    default:
        return FALSE;
    }

    const AVCodec *codec = avcodec_find_decoder(codec_id);
    if (!codec) return FALSE;
    output.decoder = avcodec_alloc_context3(codec);
    if (!output.decoder) return FALSE;
    output.decoder->extradata = av_mallocz(config_size + AV_INPUT_BUFFER_PADDING_SIZE);
    if (!output.decoder->extradata) return FALSE;
    memcpy(output.decoder->extradata, config, config_size);
    output.decoder->extradata_size = (int)config_size;
    // Raw AirPlay packets have no container to supply stream parameters.
    output.decoder->sample_rate = SAMPLE_RATE;
    av_channel_layout_default(&output.decoder->ch_layout, CHANNELS);
    output.decoder->thread_count = 1;
    if (avcodec_open2(output.decoder, codec, NULL) < 0) return FALSE;
    output.packet = av_packet_alloc();
    output.decoded = av_frame_alloc();
    output.pcm = av_frame_alloc();
    output.resampler = swr_alloc();
    return output.packet && output.decoded && output.pcm && output.resampler;
}

void audio_output_format(unsigned char codec, unsigned short samples_per_frame) {
    EnterCriticalSection(&output.lock);
    flush_device();
    free_decoder();
    output.codec = codec;
    output.samples_per_frame = samples_per_frame;
    LeaveCriticalSection(&output.lock);
}

static void decode(const uint8_t *data, int length) {
    if (!output.decoder && !open_decoder()) {
        free_decoder();
        output.codec = 0;
        return;
    }
    if (av_new_packet(output.packet, length) < 0) return;
    memcpy(output.packet->data, data, (size_t)length);
    int status = avcodec_send_packet(output.decoder, output.packet);
    av_packet_unref(output.packet);
    if (status < 0) return;
    while (avcodec_receive_frame(output.decoder, output.decoded) == 0) {
        AVFrame *pcm = output.pcm;
        av_frame_unref(pcm);
        av_channel_layout_default(&pcm->ch_layout, CHANNELS);
        pcm->format = AV_SAMPLE_FMT_S16;
        pcm->sample_rate = SAMPLE_RATE;
        int converted = swr_convert_frame(output.resampler, pcm, output.decoded);
        if (converted == AVERROR_INPUT_CHANGED) {
            swr_close(output.resampler);
            converted = swr_convert_frame(output.resampler, pcm, output.decoded);
        }
        if (converted == 0) play_pcm(pcm->data[0], pcm->nb_samples);
    }
}

void audio_output_play(unsigned char codec, const unsigned char *packet, int length) {
    if (!packet || length <= 0 || length > 64 * 1024) return;
    EnterCriticalSection(&output.lock);
    if (codec == output.codec) {
        if (codec == PCM) {
            if (length % FRAME_BYTES == 0) play_pcm(packet, length / FRAME_BYTES);
        } else if (codec != 0) {
            decode(packet, length);
        }
    }
    LeaveCriticalSection(&output.lock);
}

void audio_output_volume(float decibels) {
    if (!isfinite(decibels)) return;
    EnterCriticalSection(&output.lock);
    if (decibels <= -144.f) output.gain = 0.f;
    else output.gain = decibels >= 0.f ? 1.f : powf(10.f, decibels / 20.f);
    LeaveCriticalSection(&output.lock);
}

void audio_output_flush(void) {
    EnterCriticalSection(&output.lock);
    flush_device();
    if (output.decoder) avcodec_flush_buffers(output.decoder);
    if (output.resampler) swr_close(output.resampler);
    LeaveCriticalSection(&output.lock);
}

void audio_output_close(void) {
    // Called only after the receiver has joined its stream threads.
    audio_output_flush();
    if (output.device) waveOutClose(output.device);
    free_decoder();
    DeleteCriticalSection(&output.lock);
}
