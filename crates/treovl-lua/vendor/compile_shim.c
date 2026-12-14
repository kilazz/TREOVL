/* Minimal C shim exposing the game-format Lua 5.0.3 compiler to Rust.
 * Ported from TowerHeart's src/formats/script/src/compile.cpp (MIT). */
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "lauxlib.h"
#include "lobject.h"
#include "lopcodes.h"
#include "lstate.h"
#include "lua.h"
#include "lundump.h"

/* Numeral mode lives in Rust thread-local storage: th_lua_compile sets it
 * through th_lua_set_float_numerals and the Lua lexer reads it through
 * th_lua_get_float_numerals (both declared in lua_game_config.h). */

typedef struct {
    unsigned char* data;
    size_t len;
    size_t cap;
} ByteBuf;

static int reserve(ByteBuf* b, size_t extra) {
    if (b->len + extra <= b->cap) return 1;
    size_t cap = b->cap ? b->cap : 256;
    while (cap < b->len + extra) cap *= 2;
    unsigned char* p = (unsigned char*)realloc(b->data, cap);
    if (!p) return 0;
    b->data = p;
    b->cap = cap;
    return 1;
}

static void put(ByteBuf* b, const void* data, size_t size) {
    if (!reserve(b, size)) return;
    memcpy(b->data + b->len, data, size);
    b->len += size;
}

static void put_byte(ByteBuf* b, int value) {
    unsigned char x = (unsigned char)value;
    put(b, &x, 1);
}

static void put_i32(ByteBuf* b, int32_t value) { put(b, &value, 4); }
static void put_u32(ByteBuf* b, uint32_t value) { put(b, &value, 4); }
static void put_number(ByteBuf* b, lua_Number value) { put(b, &value, 8); }

/* Lua strings store the trailing NUL; a null TString is written as size 0. */
static void put_string(ByteBuf* b, const TString* s) {
    if (!s) {
        put_u32(b, 0);
        return;
    }
    size_t size = (size_t)s->tsv.len + 1;
    put_u32(b, (uint32_t)size);
    put(b, getstr((TString*)s), size);
}

static void put_function(ByteBuf* b, const Proto* f, const TString* parent) {
    put_string(b, f->source == parent ? NULL : f->source);
    put_i32(b, f->lineDefined);
    put_byte(b, f->nups);
    put_byte(b, f->numparams);
    put_byte(b, f->is_vararg);
    put_byte(b, f->maxstacksize);

    put_i32(b, f->sizelineinfo);
    put(b, f->lineinfo, (size_t)f->sizelineinfo * sizeof(int));

    put_i32(b, f->sizelocvars);
    for (int i = 0; i < f->sizelocvars; ++i) {
        put_string(b, f->locvars[i].varname);
        put_i32(b, f->locvars[i].startpc);
        put_i32(b, f->locvars[i].endpc);
    }

    put_i32(b, f->sizeupvalues);
    for (int i = 0; i < f->sizeupvalues; ++i) put_string(b, f->upvalues[i]);

    put_i32(b, f->sizek);
    for (int i = 0; i < f->sizek; ++i) {
        const TObject* o = &f->k[i];
        put_byte(b, ttype(o));
        switch (ttype(o)) {
        case LUA_TNUMBER: put_number(b, nvalue(o)); break;
        case LUA_TSTRING: put_string(b, tsvalue(o)); break;
        default: break;
        }
    }

    put_i32(b, f->sizep);
    for (int i = 0; i < f->sizep; ++i) put_function(b, f->p[i], f->source);

    put_i32(b, f->sizecode);
    put(b, f->code, (size_t)f->sizecode * sizeof(Instruction));
}

static void dump_chunk(ByteBuf* b, const Proto* main) {
    put(b, LUA_SIGNATURE, 4);
    put_byte(b, VERSION);
    put_byte(b, luaU_endianness());
    put_byte(b, 4); /* int */
    put_byte(b, 4); /* size_t */
    put_byte(b, 4); /* Instruction */
    put_byte(b, SIZE_OP);
    put_byte(b, SIZE_A);
    put_byte(b, SIZE_B);
    put_byte(b, SIZE_C);
    put_byte(b, 8); /* lua_Number */
    put_number(b, TEST_NUMBER);
    put_function(b, main, NULL);
}

static void copy_error(char* dst, size_t cap, const char* text) {
    if (!dst || cap == 0) return;
    if (!text) text = "the chunk does not compile";
    size_t n = strlen(text);
    if (n >= cap) n = cap - 1;
    memcpy(dst, text, n);
    dst[n] = '\0';
}

int th_lua_compile(const char* source, size_t len, int float_numerals,
                   unsigned char** out, size_t* out_len,
                   char* error, size_t error_cap) {
    if (out) *out = NULL;
    if (out_len) *out_len = 0;
    copy_error(error, error_cap, "");

    th_lua_set_float_numerals(float_numerals);
    lua_State* L = lua_open();
    if (!L) {
        copy_error(error, error_cap, "cannot open a Lua state");
        return 2;
    }
    /* The game compiled its scripts under an empty chunk name. */
    if (luaL_loadbuffer(L, source, len, "") != 0) {
        copy_error(error, error_cap, lua_tostring(L, -1));
        lua_close(L);
        return 1;
    }
    const TObject* top = L->top - 1;
    if (!ttisfunction(top) || clvalue(top)->c.isC) {
        copy_error(error, error_cap, "the loader left no Lua function on the stack");
        lua_close(L);
        return 2;
    }
    ByteBuf buf = {0};
    dump_chunk(&buf, clvalue(top)->l.p);
    lua_close(L);
    if (!buf.data) {
        copy_error(error, error_cap, "out of memory");
        return 2;
    }
    if (out) *out = buf.data;
    else free(buf.data);
    if (out_len) *out_len = buf.len;
    return 0;
}

/* th_lua_free is provided by Rust; output buffer is C-allocated `malloc`. */
