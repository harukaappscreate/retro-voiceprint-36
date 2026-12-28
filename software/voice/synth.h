/* Minimal freestanding integer formant speech synthesizer header.
 *
 * Copyright (c) 2026 haruka_apps. MIT License.
 *
 * Generates 8,000 Hz 16-bit signed LE mono PCM using pure integer arithmetic
 * (zero floating point, zero external libraries). Emits PCM chunks via a
 * read-only console OSC doorbell:
 *   ESC ] A , <va_hex> , <nsamp_dec> , <fnv32_hex> BEL
 */

#ifndef ESP32_XNU_SYNTH_H
#define ESP32_XNU_SYNTH_H

void synth_speak_hello(int fd);
void synth_speak_romaji(int fd, const char *text);

#endif
