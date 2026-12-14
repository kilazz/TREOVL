/* Configuration of the vendored Lua 5.0.3 for the compiler of the game,
 * pulled in by lua.h through LUA_USER_H.
 *
 * The compiler of the game read fractional numerals at float precision: 0.2
 * is stored as 0.20000000298023224, the float 0.2f widened to a double, and
 * so is every fractional constant of the game. Integral numerals were read
 * exactly: ids of nine digits such as 574619671 are stored as they are,
 * which no float could hold. Numbers stay doubles everywhere else (the chunk
 * header says eight bytes), only the text to number step differs. */

#ifndef TH_LUA_GAME_CONFIG_H
#define TH_LUA_GAME_CONFIG_H

#include <math.h>
#include <stdlib.h>

/* Non zero while the numerals are to be read the way the game did; a few
 * chunks of the game were built by a tool that kept fractions as doubles.
 * The mode lives in Rust thread-local storage, reached through these C
 * functions, so concurrent compilations cannot observe each other's mode. */
extern int  th_lua_get_float_numerals(void);
extern void th_lua_set_float_numerals(int value);

static double th_lua_str2number(const char* s, char** end)
{
    const double value = strtod(s, end);
    if (!th_lua_get_float_numerals() || floor(value) == value) {
        return value;
    }
    return (double)(float)value;
}

#define lua_str2number(s, p) th_lua_str2number((s), (p))

#endif
