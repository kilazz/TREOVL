fn main() {
    let out = std::path::Path::new("vendor/lua50");
    let sources = [
        "lapi.c",
        "lcode.c",
        "ldebug.c",
        "ldo.c",
        "ldump.c",
        "lfunc.c",
        "lgc.c",
        "llex.c",
        "lmem.c",
        "lobject.c",
        "lopcodes.c",
        "lparser.c",
        "lstate.c",
        "lstring.c",
        "ltable.c",
        "ltm.c",
        "lundump.c",
        "lvm.c",
        "lzio.c",
    ];
    let mut build = cc::Build::new();
    build
        .include(out.join("include"))
        .include(out.join("src"))
        .include("vendor")
        .define("LUA_USER_H", "\"lua_game_config.h\"")
        .define("_CRT_SECURE_NO_WARNINGS", None)
        .file(out.join("src/lib/lauxlib.c"))
        .file("vendor/compile_shim.c");
    for source in sources {
        build.file(out.join("src").join(source));
    }
    if build.get_compiler().is_like_msvc() {
        // Lua 5.0.3's computesizes() is miscompiled by MSVC 19.51 at /O2:
        // (n == -1) ? 0 : (1 << n) becomes 1 << 31. Keep the vendor at /O1.
        // Setting the opt level (instead of appending "/O1" as a custom flag)
        // stops cc from also emitting the profile's /O2 or /Od, which MSVC
        // reports as D9025 "overriding ...".
        build
            .opt_level(1)
            .flag("/wd4244")
            .flag("/wd4267")
            .flag("/wd4311")
            .flag("/wd4334");
    } else {
        build.flag_if_supported("-Wno-int-conversion");
        build.flag_if_supported("-Wno-pointer-to-int-cast");
    }
    build.compile("treovl_lua50");
    println!("cargo:rerun-if-changed=vendor");

    // Generate FFI bindings for Lua object layouts (no manual `Proto` reimplementation).
    let bindings = bindgen::Builder::default()
        .header(out.join("src/lobject.h").to_string_lossy())
        .clang_arg(format!("-I{}", out.join("src").display()))
        .clang_arg(format!("-I{}", out.join("include").display()))
        .clang_arg("-Ivendor")
        .clang_arg("-DLUA_USER_H=\"lua_game_config.h\"")
        .allowlist_type("Proto")
        .allowlist_type("TString")
        .allowlist_type("TObject")
        .allowlist_type("Closure")
        .allowlist_type("LClosure")
        .allowlist_type("CClosure")
        .allowlist_type("LocVar")
        .allowlist_type("Value")
        .allowlist_type("GCObject")
        .allowlist_type("lua_Number")
        .derive_default(true)
        .derive_copy(true)
        .layout_tests(false)
        .generate()
        .expect("generate Lua object bindings");
    let out_dir = std::env::var("OUT_DIR").unwrap();
    bindings
        .write_to_file(std::path::Path::new(&out_dir).join("lua_objects.rs"))
        .expect("write Lua object bindings");
}
