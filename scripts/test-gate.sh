#!/bin/sh
# Tests for the warm cache of .yardr/test, the gate: a worktree seeded from
# the cache compiles footplate from its own sources, whatever their times,
# in every build directory the seed holds (the debug one the gate builds, a
# release, a target's), and takes nothing but its dependencies from the seed.
# A gate that passes cleans footplate out of the worktree's own target and
# leaves a cache of the dependencies alone; a clean that fails leaves the old
# cache standing.
# The gate also checks the release profile, where code that only a debug build
# uses is dead and no debug step sees it: it does, in a seeded worktree too.
# Before seeding or calling cargo, the gate skips when nothing compiled changed
# since the base ($YARDR_BASE, else origin/main), and runs in full when a named
# file changed or the base cannot be resolved. A document is named in src/ only
# as an include names it: its name as a plain string there opens nothing.
# It type-checks the tree for Windows too, by scripts/check-windows.sh, and a
# target's incremental files are not copied into the cache.
# The gate is run for real in worktrees of a throwaway crate named footplate
# (the package the gate cleans) with a dependency of its own to stand for
# gpui's tree, and in a home of its own: nothing here compiles gpui, and the
# machine's own cache is neither read nor written. The worktrees are built by
# the toolchain the gate runs (rust-toolchain.toml): what cargo keeps under
# target/ is its toolchain's, and under the pinned cargo the gate once cleaned
# nothing while these tests, run by the default one, passed.
set -eu

root=$(CDPATH='' cd "$(dirname "$0")/.." && pwd)
gate=$root/.yardr/test
tmp=$(mktemp -d)
cleanup() {
    rm -rf "${tmp:?}"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

fail() {
    echo "test-gate.sh: $1" >&2
    exit 1
}

# The gate puts $HOME/.cargo/bin first on PATH, and the home below has no cargo:
# the toolchain is found where it is now, with cargo's and rustup's homes
# kept. A target dir of the person's own would switch the seeding off, and a
# toolchain of their own would win over the one each worktree names.
PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null 2>&1 || {
    echo "test-gate.sh: requires cargo" >&2
    exit 77
}
CARGO_HOME=${CARGO_HOME:-$HOME/.cargo}
RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
CARGO_TERM_COLOR=never
export PATH CARGO_HOME RUSTUP_HOME CARGO_TERM_COLOR
unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTUP_TOOLCHAIN YARDR_BASE
real_cargo=$(command -v cargo)
mkdir "$tmp/home"
HOME=$tmp/home
export HOME
cache=$HOME/.cache/footplate-warm-target

# Keep the throwaway gates out of the machine's queue, even when this script
# runs on its own. Fail a second request, including when tickets are off and
# compute runs its child without a ticket.
unset YARDR_LANDING YARDR_COMPUTE_HELD TEST_WORKER TEST_TICKETS_OFF
mkdir -p "$HOME/.cargo/bin"
cat > "$HOME/.cargo/bin/yardr" <<'EOF'
#!/bin/sh
if [ "$*" = "compute --help" ]; then
    echo '  yardr compute [flags] -- <command>'
    exit 0
fi
echo "yardr $*" >&2
[ -z "$YARDR_COMPUTE_HELD$TEST_WORKER" ] || exit 1
export TEST_WORKER=1
if [ -z "$TEST_TICKETS_OFF" ]; then export YARDR_COMPUTE_HELD=fixture; fi
while [ "$1" != -- ]; do shift || exit 1; done
shift
exec "$@"
EOF
chmod +x "$HOME/.cargo/bin/yardr"

# A crate named footplate, with a dependency on a path. It prints the name of
# its directory, so that a binary says which tree built it.
make_tree() {
    mkdir -p "$1/src" "$1/dep/src"
    cp "$root/rust-toolchain.toml" "$1/"
    cat > "$1/Cargo.toml" <<'EOF'
[package]
name = "footplate"
version = "0.1.0"
edition = "2021"

[dependencies]
dep = { path = "dep" }
EOF
    cat > "$1/dep/Cargo.toml" <<'EOF'
[package]
name = "dep"
version = "0.1.0"
edition = "2021"
EOF
    cat > "$1/dep/src/lib.rs" <<'EOF'
pub fn answer() -> u32 {
    42
}
EOF
    sed "s/@name@/${1##*/}/" > "$1/src/main.rs" <<'EOF'
fn main() {
    println!("@name@");
}

#[cfg(test)]
mod tests {
    #[test]
    fn first() {
        assert_eq!(dep::answer(), 42);
    }
}
EOF
    (cd "$1" && cargo generate-lockfile --offline -q)
}

# A throwaway crate made a git repository with a base commit on main, an
# unreferenced doc (docs/notes.md) and a doc compiled in via include_str!
# (docs/named.md).
make_git_tree() {
    make_tree "$1"
    printf '/target\n' > "$1/.gitignore"
    mkdir -p "$1/docs"
    printf 'plain\n' > "$1/docs/notes.md"
    printf 'named\n' > "$1/docs/named.md"
    sed "s/@name@/${1##*/}/" > "$1/src/main.rs" <<'EOF'
const NAMED: &str = include_str!("../docs/named.md");

fn main() {
    println!("@name@: {}", NAMED.trim());
}

#[cfg(test)]
mod tests {
    #[test]
    fn first() {
        assert_eq!(dep::answer(), 42);
    }
}
EOF
    (
        cd "$1"
        git init -q
        git checkout -q -b main
        git add .
        git -c user.name=test -c user.email=test@example.com commit -q -m "base"
        git checkout -q -b branch
    )
}

# What a branch adds to the crate: a test the cache's build does not have.
add_test() {
    cat >> "$1/src/main.rs" <<'EOF'

#[cfg(test)]
mod more {
    #[test]
    fn second() {}
}
EOF
}

# What a branch adds to the crate: a call that only a debug build makes, which
# leaves the function it calls dead in a release build and nowhere else.
debug_only_call() {
    cat > "$1/src/main.rs" <<'EOF'
fn main() {
    #[cfg(debug_assertions)]
    only_a_debug_build_calls_this();
}

fn only_a_debug_build_calls_this() {}
EOF
}

# A worktree held for days, or a branch behind main: none of its files is
# newer than the build the cache holds.
age() {
    find "$1" -type f -exec touch -t 200001010000 {} +
}

# Runs the gate in the worktree $1 and keeps what it said in $tmp/$2.log.
gate_in() {
    (cd "$tmp/$1" && sh "$gate") > "$tmp/$2.log" 2>&1 || {
        tail -n 40 "$tmp/$2.log" >&2
        fail "the gate failed in $1"
    }
}

# Runs cargo with the arguments after the second in the worktree $1 and keeps
# what it said in $tmp/$2.log. Its input is closed: it is run in a loop that
# reads its lines from a here-document, which a program reading its input
# would take them from.
cargo_in() {
    dir=$1
    log=$2
    shift 2
    (cd "$tmp/$dir" && cargo "$@") < /dev/null > "$tmp/$log.log" 2>&1 || {
        tail -n 40 "$tmp/$log.log" >&2
        fail "cargo $* failed in $dir"
    }
}

# Whether the log $1 has the line $2 in it.
said() {
    grep -q -F -- "$2" "$tmp/$1.log"
}

# A cargo in $tmp/bin, for the front of PATH, that fails the calls whose
# arguments match the case pattern $1 and is the real one for anything else.
refusing_cargo() {
    mkdir -p "$tmp/bin"
    cat > "$tmp/bin/cargo" <<EOF
#!/bin/sh
case "\$*" in $1) exit 1 ;; esac
exec "$real_cargo" "\$@"
EOF
    chmod +x "$tmp/bin/cargo"
}

# What the gate builds, in the worktree $1, without the gate: the target of a
# gate that cleaned nothing, footplate's builds and all.
gate_steps() {
    cargo_in "$1" "$1-steps" clippy --all-targets --locked -- -D warnings
    cargo_in "$1" "$1-steps" clippy --release --locked -- -D warnings
    cargo_in "$1" "$1-steps" test --locked
    cargo_in "$1" "$1-steps" build --locked
}

# The cache as a gate from before footplate was cleaned out of it left it: the
# whole target of the worktree $1, its builds of footplate included.
old_cache() {
    rm -rf "${cache:?}"
    mkdir -p "$cache"
    cp -pR "$tmp/$1/target" "$cache/target"
    printf '%s' "$tmp/$1" > "$cache/from"
}

# Fails unless the target $1, said as $2, holds a build of the dependency and
# nothing of footplate's, whatever cargo calls its files.
dependencies_only() {
    left=$(find "$1" -name '*footplate*' | head -n 3)
    [ -z "$left" ] || fail "$2 keeps footplate: $left"
    [ -n "$(find "$1" -name 'libdep*' | head -n 1)" ] || fail "$2 keeps no build of the dependency"
}

# The fixture's path dependency lives under the source worktree. Cargo keeps
# its old target root in dep's dep-info and build output, then relocates it via
# run/root-output; exclude those expected paths and check the rest of the files
# Cargo reads for build scripts, depfiles or fingerprints.
seed_source_absent() {
    found=$(find "$1" -type f \
        \( -path '*/build/*/run/*' -o -name '*.d' -o -path '*/.fingerprint/*' \) \
        -not -path '*/build/dep/*' \
        -not -name 'dep-*' \
        -exec grep -lF -- "$2" {} + 2>/dev/null | head -n 1)
    [ -z "$found" ] || fail "$3 names the source worktree in $found"
}

n=0
ok() {
    echo "ok - $1"
    n=$((n + 1))
}

# The first gate has no cache to start from, and leaves one. Neither it nor the
# worktree's own target keeps a build of footplate.
make_tree "$tmp/a"
gate_in a a
said a "yardr compute --why footplate-gate -- sh $gate" || fail "the gate did not take a ticket"
[ -f "$cache/from" ] || fail "the gate left no cache"
dependencies_only "$cache/target" "the cache"
dependencies_only "$tmp/a/target" "the worktree's target"
ok "a gate that passes leaves a cache of the dependencies and none of footplate, in its own target too"

# The next worktree is older than the cache's build and has a test that
# build lacks. Its tests are its own, and the dependency is the seed's.
make_tree "$tmp/b"
add_test "$tmp/b"
age "$tmp/b"
seed=$tmp/a
(YARDR_COMPUTE_HELD=test-gate gate_in b b)
! said b "yardr compute" || fail "the gate asked again with a ticket in hand"
seed_source_absent "$tmp/b/target" "$seed" "a seeded worktree"
said b "test more::second ... ok" || fail "a seeded worktree ran the cache's tests, not its own"
said b "Compiling footplate " || fail "a seeded worktree did not compile footplate"
! said b "Compiling dep " || fail "a seeded worktree compiled the dependency of the seed again"
# The checks of the debug and of the release profile are in the cache too: a
# fresh worktree checks footplate in the release profile, not the whole tree.
! said b "Checking dep " || fail "a seeded worktree checked the dependency of the seed again"
ok "a seeded worktree compiles footplate and keeps the seed's dependency"

# The gate cleaned footplate out of the worktree it passed in, so the next run
# there compiles it again, and not the dependency.
gate_in b b-again
said b-again "Compiling footplate " || fail "a worktree's next run did not compile footplate"
! said b-again "Compiling dep " || fail "a worktree's next run compiled its dependency again"
! said b-again "Checking dep " || fail "a worktree's next run checked its dependency again"
ok "a worktree with a target of its own keeps its dependencies"

# A clean that fails drops the seed, so the build is from nothing, and a gate
# that cannot clean its own target leaves the old cache as it is.
refusing_cargo 'clean*'
make_tree "$tmp/c"
age "$tmp/c"
: > "$cache/kept"
(PATH=$tmp/bin:$PATH && gate_in c c)
said c "Compiling dep " || fail "a failed clean kept the seed"
[ -e "$cache/kept" ] || fail "a gate whose clean failed replaced the cache"
[ ! -e "$cache.tmp" ] || fail "a gate whose clean failed left a half-made cache"
ok "a clean that fails drops the seed and keeps the old cache"

# A cache written before footplate was cleaned out of it still holds it, the
# debug build the gate makes and others besides: a release (what
# scripts/bundle-mac.sh is run after) and builds for a target (the Windows
# cross-check, the release's Macs), each in a directory of its own; the host
# stands for the target here. The gate of a worktree seeded from such a cache
# cleans them all before it builds, so that a worktree older than the builds (a
# bead held for days) is tested as itself, and the cache that its pass leaves
# holds none.
host=$(rustc -vV | sed -n 's/^host: //p')
make_tree "$tmp/h"
gate_steps h
cargo_in h h-release build --release --locked
cargo_in h h-target build --target "$host" --locked
cargo_in h h-target-release build --release --target "$host" --locked
old_cache h
make_tree "$tmp/i"
add_test "$tmp/i"
age "$tmp/i"
gate_in i i
said i "test more::second ... ok" || fail "a seeded worktree ran the old cache's tests, not its own"
said i "Compiling footplate " || fail "a seeded worktree did not compile footplate over an old cache's build"
! said i "Compiling dep " || fail "a seeded worktree compiled the dependency of an old cache again"
dependencies_only "$cache/target" "the cache that replaces an old one"
dependencies_only "$tmp/i/target" "a worktree seeded from an old cache"
# The copy drops a target's incremental files too, not the host's debug alone.
[ -d "$tmp/i/target/$host/debug/incremental" ] || fail "no target's incremental files to drop"
[ ! -e "$cache/target/$host/debug/incremental" ] || fail "the cache keeps a target's incremental files"
ok "a worktree seeded from a cache that holds footplate tests itself"

# Cargo goes by the same rule for each of those directories, so a build of them
# outside the gate would hand on the seed's binary. A gate that stops at its
# first step leaves the target as the seed left it.
old_cache h
make_tree "$tmp/e"
age "$tmp/e"
refusing_cargo 'fmt*'
if (cd "$tmp/e" && PATH=$tmp/bin:$PATH sh "$gate") > "$tmp/e.log" 2>&1; then
    fail "the gate passed with a cargo that fails fmt"
fi
while read -r binary args; do
    # $args is several words.
    cargo_in e e-build build --locked $args
    says=$("$tmp/e/target/$binary" 2>&1 || true)
    [ "$says" = e ] || fail "a seeded worktree's build for '$args' is not its own: it says '$says'"
    ! said e-build "Compiling dep " || fail "a seeded worktree compiled the dependency of the seed again for '$args'"
done <<EOF
release/footplate --release
$host/debug/footplate --target $host
$host/release/footplate --release --target $host
EOF
ok "a seeded worktree's release and target builds are its own"

# A clean that fails after the first, here the release's, drops the seed as
# well, and again the old cache stays.
refusing_cargo 'clean*--release*'
make_tree "$tmp/f"
age "$tmp/f"
: > "$cache/kept"
(PATH=$tmp/bin:$PATH && gate_in f f)
said f "Compiling dep " || fail "a clean that failed after the first kept the seed"
[ -e "$cache/kept" ] || fail "a gate whose clean failed after the first replaced the cache"
ok "a clean that fails after the first drops the seed and keeps the old cache"

# What only a debug build calls is dead in a release build, and the steps that
# build debug do not see it, so the gate checks the release profile as well.
# The cache holds a release check of footplate, and this worktree is older than
# it: a seed that was trusted would pass the gate with the check of the other
# tree.
old_cache h
make_tree "$tmp/g"
debug_only_call "$tmp/g"
age "$tmp/g"
if (cd "$tmp/g" && sh "$gate") > "$tmp/g.log" 2>&1; then
    fail "the gate passed code that only a debug build calls"
fi
said g "only_a_debug_build_calls_this" || fail "the gate failed, but not on what only a debug build calls"
ok "a gate fails on code that only a debug build calls"

# A change to a docs file that neither src/ nor build.rs names skips fmt,
# clippy, tests and build without seeding or touching the warm cache. Cargo
# fails every call so any cargo invocation fails the case.
make_git_tree "$tmp/skip"
printf 'updated\n' >> "$tmp/skip/docs/notes.md"
(cd "$tmp/skip" && git -c user.name=test -c user.email=test@example.com commit -q -am "doc change")
refusing_cargo '*'
: > "$cache/kept"
(PATH=$tmp/bin:$PATH YARDR_BASE=main gate_in skip skip)
! said skip "yardr compute" || fail "a skipped gate asked for a ticket"
said skip "test: nothing compiled changed since main (1 files): fmt, clippy, tests and build skipped" \
    || fail "an unreferenced docs change did not print the skip line"
[ ! -e "$tmp/skip/target" ] || fail "a skipped gate seeded target/"
[ -e "$cache/kept" ] || fail "a skipped gate replaced the warm cache"
# Cargo also compiles the local Apple renderer outside src/. A shader
# change alone must reach the build, even on a branch with no Rust edits.
mkdir -p "$tmp/skip/vendor/gpui-pre-apple/src"
: > "$tmp/skip/vendor/gpui-pre-apple/src/shaders.metal"
(YARDR_BASE=HEAD gate_in skip shader)
said shader "compiled change since HEAD: vendor/gpui-pre-apple/src/shaders.metal" \
    || fail "a change to a vendored Metal shader skipped the gate"
ok "an unreferenced doc skips the gate and a vendored shader runs it"

# A change to a shot script alone, or to the helper the shot scripts source,
# compiles nothing, and still runs the shot scripts' tests: a red one fails
# the gate. The stand-in says that it ran.
make_git_tree "$tmp/shots"
mkdir "$tmp/shots/scripts"
printf 'plain\n' > "$tmp/shots/scripts/linux-container.sh"
printf 'plain\n' > "$tmp/shots/scripts/shot-example.sh"
printf 'echo "the shot tests ran"\n' > "$tmp/shots/scripts/test-shots.sh"
(cd "$tmp/shots" && git add scripts \
    && git -c user.name=test -c user.email=test@example.com commit -q -m "shot scripts")
refusing_cargo '*'
for changed in linux-container.sh shot-example.sh; do
    (cd "$tmp/shots" && git checkout -q -- scripts)
    printf 'changed\n' >> "$tmp/shots/scripts/$changed"
    (PATH=$tmp/bin:$PATH YARDR_BASE=HEAD gate_in shots "$changed")
    said "$changed" "the shot tests ran" || fail "a changed $changed did not run the shot tests"
    said "$changed" "test: nothing compiled changed since HEAD (1 files): fmt, clippy, tests and build skipped" \
        || fail "a changed $changed did not skip cargo"
done
printf 'exit 1\n' >> "$tmp/shots/scripts/test-shots.sh"
if (cd "$tmp/shots" && PATH=$tmp/bin:$PATH YARDR_BASE=HEAD sh "$gate") > "$tmp/shotsred.log" 2>&1; then
    fail "the gate passed a red shot test"
fi
said shotsred "the shot tests ran" || fail "the gate failed, but not on the shot tests"
ok "a changed shot script, or their helper, skips cargo and runs the shot tests"

# A change to a file named by include_str! in src/ counts as compiled and runs
# the gate in full.
make_git_tree "$tmp/named"
printf 'changed\n' >> "$tmp/named/docs/named.md"
(cd "$tmp/named" && git -c user.name=test -c user.email=test@example.com commit -q -am "named doc change")
(YARDR_BASE=main YARDR_LANDING=1 TEST_TICKETS_OFF=1 gate_in named named)
said named "yardr compute --class landing --why footplate-gate -- sh $gate" \
    || fail "a landing did not ask for a landing ticket"
! said named "skipped" || fail "a change to an include_str! file skipped the gate"
said named "Compiling footplate " || fail "a change to an include_str! file did not compile footplate"
said named "test tests::first ... ok" || fail "a change to an include_str! file did not run tests"
ok "a change to a file named by include_str! runs the gate in full"

# A role's and a flow's name as plain strings, as the sample yards in src/ hold
# them, open nothing: a change to those files skips the gate. Cargo fails every
# call, so a full run would fail the case.
make_git_tree "$tmp/sample"
mkdir -p "$tmp/sample/.yardr/roles" "$tmp/sample/.yardr/flows"
printf 'plain\n' > "$tmp/sample/.yardr/roles/builder.md"
printf 'plain\n' > "$tmp/sample/.yardr/flows/default.flow"
printf 'pub const YARD: [&str; 2] = [".yardr/roles/builder.md", ".yardr/flows/default.flow"];\n' \
    > "$tmp/sample/src/sample.rs"
(cd "$tmp/sample" && git add . \
    && git -c user.name=test -c user.email=test@example.com commit -q -m "sample yard")
printf 'updated\n' >> "$tmp/sample/.yardr/roles/builder.md"
printf 'updated\n' >> "$tmp/sample/.yardr/flows/default.flow"
refusing_cargo '*'
(PATH=$tmp/bin:$PATH YARDR_BASE=HEAD gate_in sample sample)
said sample "test: nothing compiled changed since HEAD (2 files): fmt, clippy, tests and build skipped" \
    || fail "a role and a flow that src/ names as plain strings did not skip the gate"
ok "a role or a flow that src/ names as a plain string skips the gate"

# An include from a directory of src/ has ../ twice before the document's name,
# and a change to it still runs the gate; so does a change to a document that
# build.rs names by its path from the root. Cargo fails every call, so the gate
# stops at the first, having said what it decided.
make_git_tree "$tmp/nested"
mkdir "$tmp/nested/src/sub"
printf 'mod sub;\n\nfn main() {\n    println!("{}", sub::NAMED.trim());\n}\n' \
    > "$tmp/nested/src/main.rs"
printf 'pub const NAMED: &str = include_str!("../../docs/named.md");\n' \
    > "$tmp/nested/src/sub/mod.rs"
printf 'fn main() {\n    println!("cargo:rerun-if-changed=docs/notes.md");\n}\n' \
    > "$tmp/nested/build.rs"
(cd "$tmp/nested" && git add . \
    && git -c user.name=test -c user.email=test@example.com commit -q -m "nested include")
for doc in docs/named.md docs/notes.md; do
    (cd "$tmp/nested" && git checkout -q -- docs)
    printf 'changed\n' >> "$tmp/nested/$doc"
    if (cd "$tmp/nested" && PATH=$tmp/bin:$PATH YARDR_BASE=HEAD sh "$gate") > "$tmp/nested.log" 2>&1; then
        fail "a change to $doc did not run the gate"
    fi
    said nested "test: full run (compiled change since HEAD: $doc (named in src/ or build.rs))" \
        || fail "the gate did not say that $doc is named"
done
ok "a document included from a directory of src/, or named by build.rs, runs the gate"

# The gate runs a tree's scripts/check-windows.sh after the release check and
# before the tests, fails where it fails, and runs in full for a change to it
# alone.
make_git_tree "$tmp/win"
mkdir "$tmp/win/scripts"
printf 'echo "the Windows check ran"\nexit 1\n' > "$tmp/win/scripts/check-windows.sh"
if (cd "$tmp/win" && YARDR_BASE=main sh "$gate") > "$tmp/winred.log" 2>&1; then
    fail "the gate passed a red Windows check"
fi
said winred "test: full run (compiled change since main: scripts/check-windows.sh)" \
    || fail "a change to the Windows check alone did not run the gate in full"
said winred "the Windows check ran" || fail "the gate failed, but not on the Windows check"
! said winred "test tests::first" || fail "the gate ran the tests after a red Windows check"
printf 'echo "the Windows check ran"\n' > "$tmp/win/scripts/check-windows.sh"
(YARDR_BASE=main gate_in win win)
# The line of $tmp/win.log that says $1 first.
at() {
    grep -n -m 1 -F -- "$1" "$tmp/win.log" | cut -d: -f1
}
[ "$(at 'Finished `release`')" -lt "$(at 'the Windows check ran')" ] \
    && [ "$(at 'the Windows check ran')" -lt "$(at 'test tests::first')" ] \
    || fail "the Windows check did not run between the release check and the tests"
ok "the gate runs the Windows check after the release check, and fails where it fails"

# The Windows check itself, with stand-ins for uname, rustc and cargo in a home
# of their own, which it puts first on PATH. Off a Mac, or where the toolchain
# has no Windows target, it says that it skipped and runs nothing. Else cargo
# is asked to check the tree and its tests for Windows, with C tools named by
# bare names, which the cargo here works as build scripts do, and which go with
# the run; cargo's failure is the script's.
cw=$tmp/cw
mkdir -p "$cw/.cargo/bin" "$cw/libdir" "$cw/out"
printf '#!/bin/sh\necho "$CW_UNAME"\n' > "$cw/.cargo/bin/uname"
printf '#!/bin/sh\necho "$CW_LIBDIR"\n' > "$cw/.cargo/bin/rustc"
cat > "$cw/.cargo/bin/cargo" <<'EOF'
#!/bin/sh
set -e
echo "$*" > "$CW_OUT/args"
for tool in "$CC_x86_64_pc_windows_msvc" "$CXX_x86_64_pc_windows_msvc" \
    "$AR_x86_64_pc_windows_msvc" "$RC_x86_64_pc_windows_msvc"; do
    case $tool in */*) echo "a path for a tool: $tool" >&2; exit 9 ;; esac
    command -v "$tool" >> "$CW_OUT/tools"
done
"$CC_x86_64_pc_windows_msvc" -nologo -c x.c -Fo"$CW_OUT/x.o"
"$CC_x86_64_pc_windows_msvc" -E x.c
"$CXX_x86_64_pc_windows_msvc" '-?'
"$AR_x86_64_pc_windows_msvc" -out:"$CW_OUT/x.lib" -nologo "$CW_OUT/x.o"
"$RC_x86_64_pc_windows_msvc" -V '/?' | grep -q 'Resource Converter'
"$RC_x86_64_pc_windows_msvc" /fo "$CW_OUT/r.lib" /C 65001 -- r.rc
exit "${CW_EXIT:-0}"
EOF
chmod +x "$cw"/.cargo/bin/*
check_windows() {
    HOME=$cw CW_OUT=$cw/out CW_LIBDIR=$cw/libdir sh "$root/scripts/check-windows.sh"
}
says=$(CW_UNAME=Linux check_windows) || fail "the Windows check failed off a Mac"
[ "$says" = "check-windows: skipped (not a Mac)" ] || fail "off a Mac the check said: $says"
says=$(CW_UNAME=Darwin check_windows) || fail "the Windows check failed without the target"
[ "$says" = "check-windows: skipped (no x86_64-pc-windows-msvc target for the pinned toolchain)" ] \
    || fail "without the target the check said: $says"
[ ! -e "$cw/out/args" ] || fail "a skipped Windows check ran cargo"
: > "$cw/libdir/libstd-0.rlib"
(CW_UNAME=Darwin check_windows) || fail "the Windows check failed with a cargo that passes"
[ "$(cat "$cw/out/args")" = "check --target x86_64-pc-windows-msvc --all-targets --locked" ] \
    || fail "cargo was not asked for the Windows check: $(cat "$cw/out/args")"
for made in x.o x.lib r.lib; do
    [ -e "$cw/out/$made" ] || fail "a stand-in did not make $made"
done
while read -r tool; do
    [ ! -e "$tool" ] || fail "the Windows check left $tool behind"
done < "$cw/out/tools"
if (CW_UNAME=Darwin CW_EXIT=101 check_windows); then
    fail "the Windows check passed a cargo that fails"
fi
ok "the Windows check skips off a Mac or without the target, and else runs cargo with stand-ins"

# When YARDR_BASE names no commit here, even a docs-only change runs the gate
# in full and the first line says why.
make_git_tree "$tmp/nobase"
printf 'updated\n' >> "$tmp/nobase/docs/notes.md"
(cd "$tmp/nobase" && git -c user.name=test -c user.email=test@example.com commit -q -am "doc change")
# An older yardr answers an unknown command's --help with root help.
printf '%s\n' '#!/bin/sh' "echo '  yardr [flags]'" > "$HOME/.cargo/bin/yardr"
(YARDR_BASE=no-such-commit gate_in nobase nobase)
said nobase "test: yardr compute unavailable, running without a ticket" \
    || fail "the gate did not report an old yardr"
first=$(head -n 1 "$tmp/nobase.log")
case "$first" in
    *"no base no-such-commit"*) ;;
    *) fail "a missing YARDR_BASE did not say so in the first line: $first" ;;
esac
! said nobase "skipped" || fail "a missing YARDR_BASE skipped the gate"
said nobase "Compiling footplate " || fail "a missing YARDR_BASE did not compile footplate"
ok "a YARDR_BASE naming no commit runs the gate in full and says so"

# The Mac install proof accepts a relative output path even though it changes
# into its private work directory to serve the package. Its temporary files
# must go away, and the user's prior Metal cache must return after cold/warm.
proof="$tmp/proof-install"
mkdir -p "$proof/bin" "$proof/cache/dev.yardr.footplate.view.signalbox/com.apple.metal"
proof_cache="$proof/cache/dev.yardr.footplate.view.signalbox/com.apple.metal"
printf 'old cache\n' > "$proof_cache/original"
printf 'package\n' > "$proof/view.fpview"
printf 'public key\nZmFrZQ==\n' > "$proof/test.pub"
printf '{"api":"lines-v1"}\n' > "$proof/request.json"
cat > "$proof/bin/getconf" <<'EOF'
#!/bin/sh
[ "$1" = DARWIN_USER_CACHE_DIR ] || exit 1
printf '%s/\n' "$PROOF_TEST_CACHE_ROOT"
EOF
cat > "$proof/bin/footplate" <<'EOF'
#!/bin/sh
store=
caged=0
while [ "$#" -gt 0 ]; do
    case "$1" in
        --view-install) caged=1; shift ;;
        --store) store=$2; shift 2 ;;
        *) shift ;;
    esac
done
if [ "$caged" -eq 1 ]; then
    rm -rf "$PROOF_TEST_CACHE_ROOT/dev.yardr.footplate.view.signalbox"
fi
render="$store/signalbox-0.1.0/Render.app/Contents/MacOS/render"
mkdir -p "$(dirname "$render")"
cat > "$render" <<'RENDER'
#!/usr/bin/env python3
import json
import os
import struct
import sys
head = json.dumps({"size": [1, 1]}).encode()
sys.stdout.buffer.write(struct.pack("<I", len(head)) + head + bytes(4))
sys.stdout.flush()
os.makedirs(os.environ["PROOF_TEST_CACHE"], exist_ok=True)
with open(os.path.join(os.environ["PROOF_TEST_CACHE"], "generated"), "w") as cache:
    cache.write("generated cache\n")
RENDER
chmod +x "$render"
printf 'simulated install and frame\n'
if [ "$caged" -eq 1 ]; then
    rm -rf "$PROOF_TEST_CACHE_ROOT/dev.yardr.footplate.view.signalbox"
fi
EOF
chmod +x "$proof/bin/getconf" "$proof/bin/footplate"
(
    cd "$proof"
    PATH="$proof/bin:$PATH" TMPDIR="$proof" \
        PROOF_TEST_CACHE_ROOT="$proof/cache" PROOF_TEST_CACHE="$proof_cache" \
        "$root/scripts/proof-view-install-mac.sh" \
        bin/footplate view.fpview test.pub request.json proof-results
)
[ -f "$proof/proof-results/arms.txt" ] || fail "a relative proof output path was lost after cd"
grep -q -F 'simulated install and frame' "$proof/proof-results/arms.txt" \
    || fail "the proof script recorded no arm output"
grep -q -F 'cache seeded with stale data before launch' "$proof/proof-results/arms.txt" \
    || fail "the proof script did not seed stale cache data before the cage"
grep -q -F 'cache absent after both launches' "$proof/proof-results/arms.txt" \
    || fail "the proof script did not confirm cache cleanup after caged launches"
grep -q -F 'uncaged cold: request to first frame 1x1' "$proof/proof-results/arms.txt" \
    || fail "the proof script did not measure an uncaged first frame"
[ -f "$proof_cache/original" ] || fail "the proof script did not restore the Metal cache"
[ ! -e "$proof_cache/generated" ] || fail "the proof script left its benchmark cache behind"
left=$(find "$proof" -mindepth 1 -maxdepth 1 -name 'tmp.*' -print -quit)
[ -z "$left" ] || fail "the proof script left its temporary work directory: $left"
ok "the Mac install proof keeps relative output, restores Metal cache and removes temporary files"

sh "$root/scripts/test-view-linux.sh"
ok "the Linux view proof checks both profiles, frame size, refusal and stage cleanup"

echo "test-gate.sh: pass ($n cases)"
