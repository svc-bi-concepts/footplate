//! Windows gives the main thread 1 MB of stack, where macOS and Linux give
//! it 8. gpui draws by recursion over the tree of a window's elements, whose
//! frames are large in a debug build, so the linker is asked for 8 MB there.
//!
//! footplate embeds no Windows manifest or icon of its own: gpui-pre's
//! `windows-manifest` feature (which `gpui-pre-platform` also enables on
//! Windows) embeds the one manifest. On a Mac the Lines handoff uses the SDK's Mach layouts.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(target_os = "macos")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/view_surface.c");
        cc::Build::new()
            .file("src/view_surface.c")
            .compile("view_surface");
        println!("cargo:rustc-link-lib=framework=IOSurface");
        println!("cargo:rustc-link-lib=framework=CoreVideo");
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
        println!("cargo:rustc-link-lib=bsm");
    }
    let target = |name: &str| std::env::var(name).unwrap_or_default();
    if target("CARGO_CFG_TARGET_OS") == "windows" && target("CARGO_CFG_TARGET_ENV") == "msvc" {
        println!("cargo:rustc-link-arg=/STACK:8388608");
    }
}
