//! Lua 5.0.3 compiler producing the bytecode format used by Overlord I.
//!
//! The C sources in `vendor/lua50` are the unmodified Lua 5.0.3 release (MIT,
//! see `vendor/lua50/COPYRIGHT`). The small shim and the game-format dump
//! follow TowerHeart's MIT-licensed `src/formats/script/src/compile.cpp`.

use std::cell::Cell;
use std::ffi::{CString, c_char, c_int};
use std::fmt;
use std::sync::{Mutex, MutexGuard};

unsafe extern "C" {
    fn th_lua_compile(
        source: *const c_char,
        len: usize,
        float_numerals: c_int,
        out: *mut *mut u8,
        out_len: *mut usize,
        error: *mut c_char,
        error_cap: usize,
    ) -> c_int;
    fn free(ptr: *mut core::ffi::c_void);
}

// Numeral mode for the C Lua compiler, stored per thread.
// `th_lua_compile` sets it through `th_lua_set_float_numerals` and the Lua
// lexer reads it through `th_lua_get_float_numerals` (see
// `vendor/lua_game_config.h`). Thread-local state replaces the old exported
// mutable global, so concurrent compiles cannot observe each other's mode.
thread_local! {
    static FLOAT_NUMERALS: Cell<c_int> = const { Cell::new(1) };
}

/// Called by `th_lua_compile` before Lua parsing starts.
#[unsafe(no_mangle)]
pub extern "C" fn th_lua_set_float_numerals(value: c_int) {
    FLOAT_NUMERALS.with(|cell| cell.set(value));
}

/// Called by `th_lua_str2number` for every numeral.
#[unsafe(no_mangle)]
pub extern "C" fn th_lua_get_float_numerals() -> c_int {
    FLOAT_NUMERALS.with(|cell| cell.get())
}

/// Free a C-allocated output buffer returned by `th_lua_compile`.
///
/// Ported from the C shim `th_lua_free`; ABI unchanged.
#[unsafe(no_mangle)]
pub extern "C" fn th_lua_free(ptr: *mut u8) {
    // The buffer was allocated with C `malloc`/`realloc` in `compile_shim.c`.
    unsafe { free(ptr.cast::<core::ffi::c_void>()) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    pub line: u32,
    pub message: String,
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}", self.message)
        } else {
            write!(f, "line {}: {}", self.line, self.message)
        }
    }
}

impl std::error::Error for CompileError {}

/// How numerals are read from the source text. The game compiled fractional
/// literals at float precision but kept integral ids exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Numerals {
    Game,
    Double,
}

static COMPILER_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    COMPILER_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Windows-1252 replacements for code points above U+00FF; `None` is not representable.
fn cp1252_high(code: u32) -> Option<u8> {
    Some(match code {
        0x20AC => 0x80,
        0x201A => 0x82,
        0x0192 => 0x83,
        0x201E => 0x84,
        0x2026 => 0x85,
        0x2020 => 0x86,
        0x2021 => 0x87,
        0x02C6 => 0x88,
        0x2030 => 0x89,
        0x0160 => 0x8A,
        0x2039 => 0x8B,
        0x0152 => 0x8C,
        0x017D => 0x8E,
        0x2018 => 0x91,
        0x2019 => 0x92,
        0x201C => 0x93,
        0x201D => 0x94,
        0x2022 => 0x95,
        0x2013 => 0x96,
        0x2014 => 0x97,
        0x02DC => 0x98,
        0x2122 => 0x99,
        0x0161 => 0x9A,
        0x203A => 0x9B,
        0x0153 => 0x9C,
        0x017E => 0x9E,
        0x0178 => 0x9F,
        _ => return None,
    })
}

/// Convert UTF-8 text to the game's Windows-1252 code page. The line of the
/// first unrepresentable character is reported, like the upstream compiler.
/// A character below U+0100 is the byte of its own code, so a chunk whose
/// strings were read byte for byte compiles back unchanged; the punctuation
/// that only Windows-1252 places in 0x80..0x9F is mapped below.
fn encode_source(source: &str) -> Result<Vec<u8>, CompileError> {
    let mut bytes = Vec::with_capacity(source.len());
    for (line, text) in source.split('\n').enumerate() {
        if line > 0 {
            bytes.push(b'\n');
        }
        for ch in text.chars() {
            let code = ch as u32;
            let byte = if code <= 0xFF {
                code as u8
            } else {
                cp1252_high(code).ok_or_else(|| CompileError {
                    line: line as u32 + 1,
                    message: format!("character U+{code:04X} is not in Windows-1252"),
                })?
            };
            bytes.push(byte);
        }
    }
    Ok(bytes)
}

/// Parse `[string ""]:3: message` into a line and a message.
fn parse_error(text: &str) -> CompileError {
    let Some(close) = text.find("]:") else {
        return CompileError {
            line: 0,
            message: text.to_string(),
        };
    };
    let rest = &text[close + 2..];
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || !rest[digits..].starts_with(": ") {
        return CompileError {
            line: 0,
            message: text.to_string(),
        };
    }
    CompileError {
        line: rest[..digits].parse().unwrap_or(0),
        message: rest[digits + 2..].to_string(),
    }
}

/// Compile Lua source into an Overlord I bytecode chunk.
pub fn compile(source: &str, numerals: Numerals) -> Result<Vec<u8>, CompileError> {
    let source = encode_source(source)?;
    let _guard = lock();
    let error = [0 as c_char; 512];
    let mut error = error;
    let mut out: *mut u8 = std::ptr::null_mut();
    let mut out_len = 0usize;
    // The shim takes a length; CString::new appends a terminator.
    // Interior NULs are rejected.
    let c_source = CString::new(source).map_err(|_| CompileError {
        line: 0,
        message: "source contains a NUL byte".to_string(),
    })?;
    let status = unsafe {
        th_lua_compile(
            c_source.as_ptr(),
            c_source.as_bytes().len(),
            i32::from(numerals == Numerals::Game),
            &mut out,
            &mut out_len,
            error.as_mut_ptr(),
            error.len(),
        )
    };
    if status != 0 {
        let text = unsafe {
            std::ffi::CStr::from_ptr(error.as_ptr())
                .to_string_lossy()
                .into_owned()
        };
        return Err(parse_error(&text));
    }
    let bytes = unsafe { std::slice::from_raw_parts(out, out_len) }.to_vec();
    th_lua_free(out);
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_a_game_format_chunk() {
        let bytes = compile("local x = 1 print(x)", Numerals::Game).unwrap();
        assert_eq!(&bytes[..4], b"\x1bLua");
        assert_eq!(bytes[4], 0x50);
        assert_eq!(bytes[5], 1); // little endian on x86/x64 Windows
        assert_eq!(&bytes[6..9], &[4, 4, 4]); // int, size_t, Instruction
        assert_eq!(bytes[13], 8); // lua_Number
        // An empty chunk name: a one-byte string holding only the NUL.
        assert_eq!(bytes[22..26], [1, 0, 0, 0]);
        assert_eq!(bytes[26], 0);
    }

    #[test]
    fn reports_the_line_of_a_syntax_error() {
        let err = compile("local = 1", Numerals::Game).unwrap_err();
        assert_eq!(err.line, 1);
        assert!(!err.message.is_empty());
    }

    #[test]
    fn numeral_mode_changes_fractional_constants() {
        let game = compile("local x = 0.2", Numerals::Game).unwrap();
        let double = compile("local x = 0.2", Numerals::Double).unwrap();
        assert_ne!(game, double);
        // Integral ids are exact in both modes.
        assert_eq!(
            compile("local id = 574619671", Numerals::Game).unwrap(),
            compile("local id = 574619671", Numerals::Double).unwrap()
        );
    }

    #[test]
    fn windows_1252_text_is_accepted_but_other_scripts_are_rejected() {
        assert!(compile("local s = \"caf\u{e9}\"", Numerals::Game).is_ok());
        let err = compile("local s = \"\u{0400}\"", Numerals::Game).unwrap_err();
        assert_eq!(err.line, 1);
    }

    #[test]
    fn concurrent_compiles_keep_their_own_numeral_mode() {
        let source = "local x = 0.2 local id = 574619671";
        let expected_game = compile(source, Numerals::Game).unwrap();
        let expected_double = compile(source, Numerals::Double).unwrap();

        let handles: Vec<_> = (0..8)
            .map(|i| {
                let mode = if i % 2 == 0 {
                    Numerals::Game
                } else {
                    Numerals::Double
                };
                std::thread::spawn(move || compile(source, mode).unwrap())
            })
            .collect();
        for (i, handle) in handles.into_iter().enumerate() {
            let expected = if i % 2 == 0 {
                &expected_game
            } else {
                &expected_double
            };
            let result = handle.join().unwrap();
            assert_eq!(&result, expected, "numeral mode leaked between threads");
        }
    }
}
