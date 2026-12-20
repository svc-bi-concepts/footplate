# gpui-pre-apple

This is the buildable source and Apache license from crates.io
`gpui-pre-apple` 0.3.15 (Zed a36d4850f3c087bfef8a3552e2e15d72d97efdf4).
The archive's SHA-256 is
`37ade52bf2059ba94ee7f28717c7ebf08a826aca63c9a0590bd40564ed9fce09`.
The copy includes the gpui sources its build script reads for shader bindings.

Only `src/metal_renderer.rs` and `src/shaders.metal` change. They add
single-plane BGRA alongside two-plane YUV and keep the source buffer
alive until Metal has finished sampling. The patch includes the renderer
test. To export it against the original crate after building that version
once from the registry, run from the repository root

    base=$(echo ~/.cargo/registry/src/index.crates.io-*/gpui-pre-apple-0.3.15)
    for f in src/metal_renderer.rs src/shaders.metal; do
        diff -u -L a/$f -L b/$f "$base/$f" "vendor/gpui-pre-apple/$f"
    done > bgra.patch

Apply with `patch -p1` in the Apple crate. Remove the path override and copy
when the pinned release supports both formats and retains the buffer
through completion.
