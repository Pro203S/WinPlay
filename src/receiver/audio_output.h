// SPDX-License-Identifier: GPL-3.0-or-later
#ifndef WINPLAY_AUDIO_OUTPUT_H
#define WINPLAY_AUDIO_OUTPUT_H

void audio_output_init(void);
void audio_output_format(unsigned char codec, unsigned short samples_per_frame);
void audio_output_play(unsigned char codec, const unsigned char *packet, int length);
void audio_output_volume(float decibels);
void audio_output_flush(void);
void audio_output_close(void);

#endif
