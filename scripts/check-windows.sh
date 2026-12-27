#!/bin/sh
# Type-checks the whole tree for Windows, tests included, for the gate, which
# builds for the Mac alone: windows.yml runs only by hand or for a release, so
# a name that only unix has would otherwise reach main unseen. It is `cargo
# check`: nothing is linked, no test runs and no warning is shown. Build scripts
# still ask for a Windows build's C tools, which a Mac lacks, so stand-ins
# answer with empty files. Off a Mac, and where the pinned toolchain has no
# Windows target, it says that it skipped and why. It installs nothing.
set -eu

target=x86_64-pc-windows-msvc
CDPATH='' cd "$(dirname "$0")/.."
# As the gate does, for a run by hand where PATH lacks cargo.
export PATH="$HOME/.cargo/bin:$PATH"
# A toolchain that is not installed is a reason to skip, not to fetch it.
export RUSTUP_AUTO_INSTALL=0
skip() {
    echo "check-windows: skipped ($1)"
    exit 0
}

[ "$(uname -s)" = Darwin ] || skip "not a Mac"
libdir=$(rustc --print target-libdir --target "$target" 2>/dev/null || true)
set -- "$libdir"/libstd-*.rlib
[ -e "$1" ] || skip "no $target target for the pinned toolchain"

# The stand-ins go to cargo by bare names found on PATH, for the one command
# below. A path in the value would differ in every worktree, and build scripts
# run again when CC_... changes, throwing away the cached dependencies.
tools=$(mktemp -d)
trap 'rm -rf "${tools:?}"' EXIT
trap 'exit 1' HUP INT TERM
# The C and C++ compiler. cc asks -E and -? what kind it is, takes a silent
# answer for MSVC's cl, and names the object it wants with -Fo.
cat > "$tools/footplate-win-cc" <<'EOF'
#!/bin/sh
out=
while [ $# -gt 0 ]; do
    case $1 in
        -E) exit 0 ;;
        -o) out=$2; shift ;;
        -Fo*) out=${1#-Fo} ;;
    esac
    shift
done
[ -z "$out" ] || : > "$out"
EOF
# The librarian.
cat > "$tools/footplate-win-lib" <<'EOF'
#!/bin/sh
for arg; do
    case $arg in -out:*) : > "${arg#-out:}" ;; esac
done
EOF
# The resource compiler, which gpui's manifest goes through: asked `/?` it
# calls itself what llvm-rc does, then it writes what /fo names.
cat > "$tools/footplate-win-rc" <<'EOF'
#!/bin/sh
while [ $# -gt 0 ]; do
    case $1 in
        '/?') echo "Resource Converter"; exit 0 ;;
        /fo) : > "$2"; shift ;;
    esac
    shift
done
EOF
chmod +x "$tools"/footplate-win-*

PATH="$tools:$PATH" \
    CC_x86_64_pc_windows_msvc=footplate-win-cc \
    CXX_x86_64_pc_windows_msvc=footplate-win-cc \
    AR_x86_64_pc_windows_msvc=footplate-win-lib \
    RC_x86_64_pc_windows_msvc=footplate-win-rc \
    CARGO_BUILD_WARNINGS=allow \
    cargo check --target "$target" --all-targets --locked
