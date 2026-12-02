fn main() {
    let mut build = cc::Build::new();
    build
        .include("vendor/minimp3")
        .file("vendor/minimp3/shim.c");
    if build.get_compiler().is_like_msvc() {
        build
            .flag("/wd4244")
            .flag("/wd4267")
            .flag("/wd4311")
            .flag("/wd4334")
            .define("_CRT_SECURE_NO_WARNINGS", None);
    } else {
        build.flag_if_supported("-Wno-unused-parameter");
    }
    build.compile("treovl_minimp3");
    println!("cargo:rerun-if-changed=vendor/minimp3");
}
