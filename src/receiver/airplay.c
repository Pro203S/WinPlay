// SPDX-License-Identifier: GPL-3.0-or-later
// WinPlay's Windows adapter for the UxPlay receiver library.
#include <winsock2.h>
#include <windows.h>
#include <shellapi.h>
#include <fcntl.h>
#include <io.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "raop.h"
#include "audio_output.h"

static FILE *channel;
static CRITICAL_SECTION writer;
static volatile LONG finished;
static volatile LONG connected;
static volatile LONG64 last_activity;

// Reserve the original stdout pipe for framed events. The receiver library
// may itself print diagnostics, so redirect its stdout to the console.
static void emit(char kind, const void *payload, uint32_t size) {
    uint32_t length = htonl(size);
    EnterCriticalSection(&writer);
    if (fputc(kind, channel) == EOF || fwrite(&length, 1, 4, channel) != 4 ||
        (size && fwrite(payload, 1, size, channel) != size) || fflush(channel)) {
        InterlockedExchange(&finished, 1);
    }
    LeaveCriticalSection(&writer);
}

static void activity(void *ctx) {
    InterlockedExchange64(&last_activity, (LONG64)GetTickCount64());
}

static void video(void *ctx, raop_ntp_t *clock, video_decode_struct *frame) {
    if (frame->is_h265 || frame->data_len < 5 || frame->data_len > 16 * 1024 * 1024 || frame->data[0]) return;
    activity(ctx);
    emit('V', frame->data, frame->data_len);
}

static int configure(void *ctx, video_codec_t codec, unsigned short sw, unsigned short sh,
                     unsigned short x, unsigned short y, unsigned short w, unsigned short h) {
    return codec == VIDEO_CODEC_H264 ? 0 : -1;
}

static void client(void *ctx, char *id, char *model, char *name, bool *admit) {
    *admit = true;
    activity(ctx);
    InterlockedExchange(&connected, 1);
    if (!name || !*name) name = "Mac";
    emit('C', name, (uint32_t)strnlen(name, 128));
}

// UxPlay password mode 3 requests a new on-screen code at each connection.
static const char *password(void *ctx, int *length) {
    *length = -1;
    return NULL;
}
static void pin(void *ctx, char *digits) { emit('P', digits, 4); }
static void stop(void *ctx) { InterlockedExchange(&finished, 1); }
static void reset(void *ctx, int reason) { stop(ctx); }
static void end_video(void *ctx, reset_type_t reason) { stop(ctx); }
static void mirror(void *ctx, bool running) { if (!running) stop(ctx); }
static void pause_video(void *ctx) { emit('B', NULL, 0); }
static void resume_video(void *ctx) { emit('R', NULL, 0); }

static void audio(void *ctx, raop_ntp_t *clock, audio_decode_struct *data) {
    activity(ctx);
    if (!InterlockedCompareExchange(&finished, 0, 0)) {
        audio_output_play(data->ct, data->data, data->data_len);
    }
}

static void audio_format(void *ctx, unsigned char *ct, unsigned short *spf, bool *screen, bool *media, uint64_t *format) {
    audio_output_format(*ct, *spf);
}

static void audio_flush(void *ctx) { audio_output_flush(); }
static void set_volume(void *ctx, float decibels) { audio_output_volume(decibels); }
static double volume(void *ctx) { return 0; }

static void log_error(void *ctx, int level, const char *text) {
    if (level <= LOGGER_ERR) fprintf(stderr, "AirPlay: %.512s\n", text);
}

int main(void) {
    int argc = 0;
    wchar_t **argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    char name[49], id[18];
    if (!argv || argc != 5 ||
        !WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, argv[1], -1, name, sizeof name, NULL, NULL) ||
        WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, argv[2], -1, id, sizeof id, NULL, NULL) != 18) return 2;
    unsigned char device[6];
    for (int i = 0; i < 6; i++) {
        char *end;
        device[i] = (unsigned char)strtoul(id + 3 * i, &end, 16);
        if (end != id + 3 * i + 2) return 2;
    }
    InitializeCriticalSection(&writer);
    channel = _fdopen(_dup(_fileno(stdout)), "wb");
    if (!channel || _dup2(_fileno(stderr), _fileno(stdout))) return 2;
    _setmode(_fileno(channel), _O_BINARY);

    ntp_global_init();
    audio_output_init();
    raop_callbacks_t callbacks = {
        .audio_process = audio, .audio_get_format = audio_format, .audio_set_client_volume = volume,
        .audio_set_volume = set_volume, .audio_flush = audio_flush,
        .video_process = video, .video_set_codec_and_size = configure, .video_reset = end_video,
        .video_pause = pause_video, .video_resume = resume_video, .mirror_video_running = mirror,
        .conn_feedback = activity, .conn_reset = reset, .report_client_request = client,
        .passwd = password, .display_pin = pin
    };
    raop_t *server = raop_init(&callbacks);
    if (!server) return 3;
    raop_set_log_callback(server, log_error, NULL);
    raop_set_log_level(server, LOGGER_ERR);
    if (raop_init2(server, 0, id, "")) return 3;
    raop_set_plist(server, "width", _wtoi(argv[3]));
    raop_set_plist(server, "height", _wtoi(argv[4]));
    LocalFree(argv);
    raop_set_plist(server, "refreshRate", 60);
    raop_set_plist(server, "maxFPS", 60);

    int error = 0;
    dnssd_t *services = dnssd_init(name, (int)strlen(name), (const char *)device, 6, 3, &error);
    if (!services || error) return 4;
    dnssd_set_airplay_features(services, 27, 0); // password pairing
    raop_set_dnssd(server, services);
    unsigned short port = 0;
    if (raop_start_httpd(server, &port) < 0 || !port) return 5;
    raop_set_port(server, port);
    if (dnssd_register_raop(services, port) || dnssd_register_airplay(services, port)) return 4;
    uint16_t service_port = htons(port);
    emit('A', &service_port, 2);

    // Removing the parent's stdin pipe also ends discovery if the UI crashes.
    HANDLE parent = GetStdHandle(STD_INPUT_HANDLE);
    while (!InterlockedCompareExchange(&finished, 0, 0)) {
        DWORD pending = 0;
        if (!PeekNamedPipe(parent, NULL, 0, NULL, &pending, NULL) || pending) break;
        if (InterlockedCompareExchange(&connected, 0, 0) &&
            GetTickCount64() - InterlockedCompareExchange64(&last_activity, 0, 0) > 20000) break;
        Sleep(100);
    }
    dnssd_unregister_raop(services);
    dnssd_unregister_airplay(services);
    raop_destroy(server);
    audio_output_close();
    dnssd_destroy(services);
    return 0;
}
