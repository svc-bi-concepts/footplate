fn main() {
    println!("cargo:rerun-if-changed=src/mac.c");
    cc::Build::new()
        .file("src/mac.c")
        .flag("-Wno-deprecated-declarations")
        .compile("transport");
    println!("cargo:rustc-link-lib=framework=IOSurface");
    println!("cargo:rustc-link-lib=framework=CoreVideo");
    println!("cargo:rustc-link-lib=bsm");
    println!("cargo:rustc-link-lib=sandbox");
}
