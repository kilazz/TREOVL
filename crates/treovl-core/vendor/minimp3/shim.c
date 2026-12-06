/* Public-domain minimp3 shim: decode a whole MP3 buffer to interleaved s16. */
#define MINIMP3_IMPLEMENTATION
#include "minimp3_ex.h"

#include <stdlib.h>
#include <string.h>

int th_mp3_decode(const unsigned char* data, size_t len, short** out,
                  int* channels, int* sample_rate, int* samples)
{
    mp3dec_t decoder;
    mp3dec_file_info_t info;
    memset(&decoder, 0, sizeof(decoder));
    memset(&info, 0, sizeof(info));
    if (mp3dec_load_buf(&decoder, data, len, &info, NULL, NULL) != 0) {
        return 1;
    }
    if (!info.buffer || info.samples <= 0 || info.channels <= 0 || info.hz <= 0) {
        free(info.buffer);
        return 2;
    }
    *out = info.buffer;
    *channels = info.channels;
    *sample_rate = info.hz;
    *samples = info.samples;
    return 0;
}

/* `th_mp3_free` is provided by Rust; buffer is C-allocated `malloc`. */
