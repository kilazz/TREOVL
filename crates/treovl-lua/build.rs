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
        build
            .flag("/O1")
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
}
