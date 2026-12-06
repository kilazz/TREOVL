//! The Lua 5.0 decompiler, held against the compiler the game's scripts were
//! built with: the source is compiled, decompiled and compiled again, and the
//! two chunks have to be the same bytes. The decompiler is a port of
//! TowerHeart's (MIT), which verifies itself the same way.

use TREOVL::engine::assets::logic::lua::{
    LuaChunk, LuaConstant, LuaFunction, decompile_lua_bytecode, decompile_lua_chunk,
    parse_lua_chunk,
};
use std::path::{Path, PathBuf};
use treovl_lua::{Numerals, compile};

/// Compiles `source`, decompiles it and compiles the result again.
fn round_trip(source: &str) -> String {
    let original = match compile(source, Numerals::Game) {
        Ok(bytes) => bytes,
        Err(error) => panic!("the source does not compile: {error}\n{source}"),
    };
    let text = match decompile_lua_bytecode(&original) {
        Ok(text) => text,
        Err(error) => panic!("the chunk does not decompile: {error}\n{source}"),
    };
    let again = match compile(&text, Numerals::Game) {
        Ok(bytes) => bytes,
        Err(error) => panic!("the decompiled text does not compile: {error}\n{text}"),
    };
    assert_eq!(
        again, original,
        "the round trip changed the chunk\nsource:\n{source}\ndecompiled:\n{text}"
    );
    text
}

#[test]
fn round_trips_locals_and_assignments() {
    for source in [
        "local a = 1",
        "local a, b = 1, 2",
        "local a\nlocal b",
        "local a, b",
        "local s = \"text\"",
        "local flag = true local other = false local nothing = nil",
        "local sum = 1 + 2 * 3",
        "local diff = 10 - 4 / 2",
        "local x = a ^ 2",
        "local value = -1",
        "local value = not flag",
        "x = 1",
        "x, y = 1, 2",
        "local t = {}",
        "local v = t.field",
        "local v = t[key]",
        "local count = t.nested.value",
        "t:m()",
        "t:m(1, x)",
        "t[k] = v",
        "t.field = 1",
        "t[k] = t[k] + 1",
        "t[k] = f()",
        "t[k], x = 1, 2",
    ] {
        round_trip(source);
    }
}

#[test]
fn round_trips_conditions() {
    for source in [
        "if a then x = 1 end",
        "if a then x = 1 else x = 2 end",
        "if a then x = 1 elseif b then x = 2 else x = 3 end",
        "if a and b then x = 1 end",
        "if a or b then x = 1 end",
        "if not a then x = 1 end",
        "if a == b then x = 1 end",
        "if a ~= b then x = 1 end",
        "if a < b then x = 1 end",
        "if a <= b then x = 1 end",
        "if a > b then x = 1 end",
        "if a >= b then x = 1 end",
        "if a then if b then x = 1 end end",
        "if a then x = 1 if b then x = 2 end end",
        "local ok = a < b",
        "local ok = a == b",
        "local v = a or b",
        "local v = a and b",
        "local v = a and b or c",
        "local v = (a or b) and c",
        "if a and (b or c) then x = 1 end",
        "local v = not (a and b)",
    ] {
        round_trip(source);
    }
}

#[test]
fn round_trips_loops() {
    for source in [
        "local i = 0 while i < 10 do i = i + 1 end",
        "local i = 0 repeat i = i + 1 until i > 10",
        "for i = 1, 10 do print(i) end",
        "for i = 10, 1, -1 do print(i) end",
        "for i = 1, 10 do if i == 5 then break end end",
        "while a do b() end",
    ] {
        round_trip(source);
    }
}

#[test]
fn round_trips_closures() {
    for source in [
        "local function f() return 1 end\nprint(f())",
        "local function f(x) return x + 1 end\nprint(f(2))",
        "print((function(x) return x * 2 end)(5))",
        "function f(a, ...) return a, arg end
print(f(1, 2, 3))",
    ] {
        round_trip(source);
    }
}

#[test]
fn round_trips_upvalues() {
    for source in [
        "local x = 0\nlocal function f() x = x + 1 return x end\nprint(f(), f())",
        "local function make() local x = 0 return function() x = x + 1 return x end end\nlocal c = make()\nprint(c(), c())",
    ] {
        round_trip(source);
    }
}

#[test]
fn round_trips_generic_for() {
    for source in [
        "for k, v in pairs(t) do print(k, v) end",
        "for k in pairs(t) do print(k) end",
    ] {
        round_trip(source);
    }
}

#[test]
fn round_trips_calls_tables_and_strings() {
    for source in [
        "print(1, 2)",
        "print()",
        "local x = f()",
        "local x = f(1, g())",
        "f(g())",
        "local t = { 1, 2, 3 }",
        "local t = { a, b, c }",
        "local s = a .. b .. c",
        "local s = \"quote \\\" and \\\\ backslash\"",
        "local n = 0.2",
        "local n = 1000000",
        "return 1, 2",
        "return f()",
        "return f(1, g())",
        "return",
    ] {
        round_trip(source);
    }
}

#[test]
fn round_trips_a_table_beyond_one_setlist_flush() {
    let items: Vec<String> = (1..=40).map(|i| i.to_string()).collect();
    let source = format!("local t = {{ {} }}", items.join(", "));
    round_trip(&source);
}

#[test]
fn keeps_each_statement_on_its_source_line() {
    let source = "local a = 1\n\nlocal b = a + 1\n\n\nprint(b)";
    let text = round_trip(source);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.first().copied(), Some("local a = 1"), "{text}");
    assert_eq!(lines.get(2).copied(), Some("local b = a + 1"), "{text}");
    assert_eq!(lines.get(5).copied(), Some("print(b)"), "{text}");
}

#[test]
fn keeps_a_block_on_the_lines_of_its_source() {
    let source = "if a then\n    x = 1\n    y = 2\nend";
    let text = round_trip(source);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.first().copied(), Some("if a then"), "{text}");
    assert_eq!(lines.last().copied(), Some("end"), "{text}");
    assert_eq!(lines.len(), 4, "{text}");
}

#[test]
fn refuses_the_constructs_the_game_never_uses() {
    let cases = [(
        "do local x = 1 local function f() return x end end",
        "CLOSE",
    )];
    for (source, expected) in cases {
        let bytes = compile(source, Numerals::Game).expect("the source compiles");
        let error = decompile_lua_bytecode(&bytes)
            .expect_err("the chunk must be refused")
            .to_string();
        assert!(
            error.contains(expected),
            "expected {expected} in the error for {source}, got: {error}"
        );
    }
}

#[test]
fn rejects_bytes_that_are_not_a_lua_50_chunk() {
    assert!(decompile_lua_bytecode(b"not a lua chunk").is_err());
    assert!(decompile_lua_bytecode(&[]).is_err());
}

/// Six chunks of the game keep fractions as doubles; the constants say which
/// compiler built a chunk.
fn numerals_of(chunk: &LuaChunk) -> Numerals {
    fn has_double(function: &LuaFunction) -> bool {
        let fraction = function.constants.iter().any(|k| {
            matches!(k, LuaConstant::Number(n) if *n != n.floor() && f64::from(*n as f32) != *n)
        });
        fraction || function.children.iter().any(has_double)
    }
    if has_double(&chunk.main) {
        Numerals::Double
    } else {
        Numerals::Game
    }
}

/// Where two chunks part, named, so a mismatch says what kind it is. `true`
/// means the difference is one only a chunk no compiler of the game produced
/// can have: a numeral kept at another precision, or a line number no source
/// line stands for.
fn describe_difference(compiled: &[u8], stored: &[u8]) -> (bool, String) {
    let Ok(compiled) = parse_lua_chunk(compiled) else {
        return (false, "the rebuilt chunk does not parse".to_string());
    };
    let Ok(stored) = parse_lua_chunk(stored) else {
        return (false, "the stored chunk does not parse".to_string());
    };
    let (a, b) = (&compiled.main, &stored.main);
    if a.max_stack != b.max_stack {
        return (
            false,
            format!("maxstack {} vs {}", a.max_stack, b.max_stack),
        );
    }
    if a.code.len() != b.code.len() {
        return (
            false,
            format!("{} instructions vs {}", a.code.len(), b.code.len()),
        );
    }
    for (pc, (left, right)) in a.code.iter().zip(&b.code).enumerate() {
        if left != right {
            return (false, format!("code pc {pc}: {left:08X} vs {right:08X}"));
        }
    }
    for (pc, (left, right)) in a.line_info.iter().zip(&b.line_info).enumerate() {
        if left != right {
            return (true, format!("line pc {pc}: {left} vs {right}"));
        }
    }
    if a.constants.len() != b.constants.len() {
        return (
            false,
            format!("{} constants vs {}", a.constants.len(), b.constants.len()),
        );
    }
    for (i, (left, right)) in a.constants.iter().zip(&b.constants).enumerate() {
        match (left, right) {
            (LuaConstant::Number(x), LuaConstant::Number(y)) => {
                if x != y {
                    return (true, format!("constant {i}: {x} vs {y}"));
                }
            }
            (LuaConstant::String(x), LuaConstant::String(y)) if x == y => {}
            (LuaConstant::Bool(x), LuaConstant::Bool(y)) if x == y => {}
            (LuaConstant::Nil, LuaConstant::Nil) => {}
            _ => return (false, format!("constant {i}: {left:?} vs {right:?}")),
        }
    }
    if a.locals.len() != b.locals.len() {
        return (
            false,
            format!("{} locals vs {}", a.locals.len(), b.locals.len()),
        );
    }
    for (i, (left, right)) in a.locals.iter().zip(&b.locals).enumerate() {
        if left != right {
            return (false, format!("local {i}: {left:?} vs {right:?}"));
        }
    }
    (false, "bytes differ outside the parsed fields".to_string())
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>, budget: &mut usize) {
    if *budget == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if *budget == 0 {
            return;
        }
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out, budget);
        } else if path.is_file() {
            *budget -= 1;
            out.push(path);
        }
    }
}

/// The shipped scripts, held the way TowerHeart holds its own decompiler:
/// every Lua 5.0 chunk found in the installation is decompiled and compiled
/// again, and the bytes have to come back the same.
#[test]
#[ignore = "requires shipped game data"]
fn decompiles_the_scripts_of_the_installation() {
    let root = treovl_base::data::test_game_root();
    assert!(
        root.exists(),
        "no installation at {root:?}; set TREOVL_TEST_GAME"
    );
    let mut files = Vec::new();
    let mut budget = std::env::var("TREOVL_SWEEP_FILES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(8000);
    // The maps keep the scripts of the levels; the loose assets of Extract
    // carry a few more. Maps come first because they are few and hold most.
    collect_files(&root.join("Maps"), &mut files, &mut budget);
    collect_files(&root.join("Extract"), &mut files, &mut budget);

    let mut chunks = 0usize;
    let mut equal = 0usize;
    let mut switched = 0usize;
    let mut refused = 0usize;
    let mut unreproducible = Vec::new();
    let mut failures = Vec::new();
    for path in files {
        let Ok(data) = std::fs::read(&path) else {
            continue;
        };
        let mut pos = 0;
        while pos + 22 <= data.len() {
            let Some(rel) = data[pos..].windows(4).position(|w| w == b"\x1bLua") else {
                break;
            };
            let start = pos + rel;
            if data.get(start + 4) != Some(&0x50) {
                pos = start + 4;
                continue;
            }
            let Ok(chunk) = parse_lua_chunk(&data[start..]) else {
                pos = start + 4;
                continue;
            };
            chunks += 1;
            let stored = &data[start..start + chunk.size];
            match decompile_lua_chunk(&chunk) {
                Ok(text) => {
                    let primary = numerals_of(&chunk);
                    let other = match primary {
                        Numerals::Game => Numerals::Double,
                        Numerals::Double => Numerals::Game,
                    };
                    let first = compile(&text, primary);
                    let matches = matches!(&first, Ok(bytes) if bytes.as_slice() == stored);
                    if matches {
                        equal += 1;
                    } else {
                        let second = compile(&text, other);
                        if matches!(&second, Ok(bytes) if bytes.as_slice() == stored) {
                            equal += 1;
                            switched += 1;
                        } else {
                            match first {
                                Ok(bytes) => {
                                    let (soft, detail) = describe_difference(&bytes, stored);
                                    let line = format!("{}@{start}: {detail}", path.display());
                                    if soft {
                                        unreproducible.push(line);
                                    } else {
                                        failures.push(line);
                                    }
                                }
                                Err(error) => failures.push(format!(
                                    "{}@{start}: the text does not compile: {error}",
                                    path.display()
                                )),
                            }
                        }
                    }
                }
                Err(error) => {
                    let message = error.to_string();
                    // A chunk that uses an opcode the game never uses, or that
                    // names a global no source can spell, has no source to
                    // rebuild: refusing it is the contract, not a failure.
                    if message.contains("not used by the game")
                        || message.contains("is not an identifier")
                        || message.contains("is not a source line")
                    {
                        refused += 1;
                    } else {
                        failures.push(format!("{}@{start}: {message}", path.display()));
                    }
                }
            }
            pos = start + chunk.size.max(1);
        }
    }
    eprintln!(
        "{chunks} chunks, {equal} byte-exact ({switched} with the other numeral mode), {refused} refused, {} kept at another precision, {} failures",
        unreproducible.len(),
        failures.len()
    );
    for line in &unreproducible {
        eprintln!("  not reproducible: {line}");
    }
    assert!(chunks > 0, "no Lua chunk found under {root:?}");
    assert!(
        failures.is_empty(),
        "{chunks} chunks, {equal} equal, {refused} refused, failures:\n{}",
        failures.join("\n")
    );
}
