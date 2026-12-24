#!/bin/sh
# Tests for the warm cache of .yardr/test, the gate: a worktree seeded from
# the cache compiles footplate from its own sources, whatever their times,
# in every build directory the seed holds (the debug one the gate builds, a
# release, a target's), and takes nothing but its dependencies from the seed.
# A gate that passes cleans footplate out of the worktree's own target and
# leaves a cache of the dependencies alone; a clean that fails leaves the old
# cache standing. A cache that is a link stays one, and one that leads nowhere
# switches the cache off.
# The gate also checks the release profile, where code that only a debug build
# uses is dead and no debug step sees it: it does, in a seeded worktree too.
# Before seeding or calling cargo, the gate skips when nothing compiled changed
# since the base ($YARDR_BASE, else origin/main), and runs in full when a named
# file changed or the base cannot be resolved.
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
tmp=$(cd "${tmp:?}" && pwd -P)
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
# kept. A target dir of the person's own would put builds outside $tmp, and a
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
unset GITHUB_ACTIONS RUNNER_ENVIRONMENT RUNNER_OS
unset CARGO_BUILD_BUILD_DIR CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR RUSTUP_TOOLCHAIN YARDR_BASE
real_cargo=$(command -v cargo)
mkdir "$tmp/home"
HOME=$tmp/home
export HOME
cache=$HOME/.cache/footplate-warm-target

# Keep the throwaway gates out of the machine's queue, even when this script
# runs on its own. Fail a second request, including when tickets are off and
# compute runs its child without a ticket.
unset YARD_GATE_SLOT_HELD YARDR_LANDING YARDR_COMPUTE_HELD TEST_WORKER TEST_TICKETS_OFF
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

# Some shells let cd "" succeed. If mktemp fails, the cleanup trap
# must never take the calling directory for its temporary home.
mkdir -p "$tmp/no-temp/home"
printf '%s\n' '#!/bin/sh' 'exit 73' > "$tmp/no-temp/mktemp"
chmod +x "$tmp/no-temp/mktemp"
rc=0
(cd "$tmp/no-temp" && PATH="$tmp/no-temp:$PATH" sh "$root/scripts/test-gate.sh") || rc=$?
[ "$rc" = 73 ] && [ -d "$tmp/no-temp/home" ] || fail "unsafe cleanup after mktemp failed"
ok "a failed mktemp leaves the calling directory alone"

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
# A docs-only change must also pass a slot helper that would refuse it.
slot=$HOME/ws_yardr/integrations/gate-slot.sh
mkdir -p "${slot%/*}"
cat > "$slot" <<'EOF'
echo "slot: $*"
exit 7
EOF
: > "$cache/kept"
(PATH=$tmp/bin:$PATH YARDR_BASE=main gate_in skip skip)
! said skip "yardr compute" || fail "a skipped gate asked for a ticket"
said skip "test: nothing compiled changed since main (1 files): fmt, clippy, tests and build skipped" \
    || fail "an unreferenced docs change did not print the skip line"
[ ! -e "$tmp/skip/target" ] || fail "a skipped gate seeded target/"
[ -e "$cache/kept" ] || fail "a skipped gate replaced the warm cache"
# The compute worker hands the gate and its arguments to the helper once.
rc=0
(cd "$tmp/a" && sh "$gate" extra) > "$tmp/slot.log" 2>&1 || rc=$?
[ "$rc" = 7 ] || fail "the gate through the slot exited $rc"
said slot "slot: -- sh $gate --worker extra" || fail "the slot did not get the worker"
ok "a full gate takes a host slot and returns its exit status"

(YARD_GATE_SLOT_HELD=1 gate_in a a-held)
! said a-held "slot:" || fail "a gate inside a slot asked for another"
rm "$slot"
ok "a gate inside a slot runs at once"

# Cargo also compiles the local Apple renderer outside src/. A shader
# change alone must reach the build, even on a branch with no Rust edits.
mkdir -p "$tmp/skip/vendor/gpui-pre-apple/src"
: > "$tmp/skip/vendor/gpui-pre-apple/src/shaders.metal"
(YARDR_BASE=HEAD gate_in skip shader)
said shader "compiled change since HEAD: vendor/gpui-pre-apple/src/shaders.metal" \
    || fail "a change to a vendored Metal shader skipped the gate"
ok "an unreferenced doc skips the gate and a vendored shader runs it"

# A change to a shot script alone compiles nothing, and still runs the shot
# scripts' tests: a red one fails the gate. The stand-in says that it ran.
make_git_tree "$tmp/shots"
mkdir "$tmp/shots/scripts"
printf 'plain\n' > "$tmp/shots/scripts/shot-example.sh"
printf 'echo "the shot tests ran"\n' > "$tmp/shots/scripts/test-shots.sh"
(cd "$tmp/shots" && git add scripts \
    && git -c user.name=test -c user.email=test@example.com commit -q -m "shot scripts")
printf 'changed\n' >> "$tmp/shots/scripts/shot-example.sh"
refusing_cargo '*'
(PATH=$tmp/bin:$PATH YARDR_BASE=HEAD gate_in shots shots)
said shots "the shot tests ran" || fail "a changed shot script did not run the shot tests"
said shots "test: nothing compiled changed since HEAD (1 files): fmt, clippy, tests and build skipped" \
    || fail "a changed shot script did not skip cargo"
printf 'exit 1\n' >> "$tmp/shots/scripts/test-shots.sh"
if (cd "$tmp/shots" && PATH=$tmp/bin:$PATH YARDR_BASE=HEAD sh "$gate") > "$tmp/shotsred.log" 2>&1; then
    fail "the gate passed a red shot test"
fi
said shotsred "the shot tests ran" || fail "the gate failed, but not on the shot tests"
ok "a changed shot script skips cargo and runs the shot tests"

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

# Give the seed the old host, release and cross builds again.
targets="$tmp/ssd/cargo targets"
old_cache h
make_tree "$tmp/n"
add_test "$tmp/n"
age "$tmp/n"
(CARGO_BUILD_TARGET_DIR="$targets/n" gate_in n n)
said n "test more::second ... ok" || fail "the explicit target ran the old tests"
said n "Compiling footplate " || fail "the explicit target trusted an old build"
! said n "Compiling dep " || fail "CARGO_BUILD_TARGET_DIR was not seeded"
[ ! -e "$tmp/n/target" ] || fail "CARGO_BUILD_TARGET_DIR made a worktree target"
[ ! -e "$targets/n/$host/release/footplate" ] || fail "a cross build survived the seed"
dependencies_only "$cache/target" "the CARGO_BUILD_TARGET_DIR copy"
(CARGO_BUILD_TARGET_DIR="$targets/n" gate_in n n-again)
! said n-again "Compiling footplate " || fail "an explicit target's own build was compiled again"
ok "CARGO_BUILD_TARGET_DIR builds this tree and keeps its build for the next run"

# The cache may be a link to another volume, as the yard keeps it on the
# mini's SSD: a gate reads it through the link and replaces what the link
# points to, beside it, and the link stays. $tmp/ssd stands for the volume.
# Whether the cache is a link to $1 with the build of the worktree $2 in it,
# and nothing of the cache is a real directory in the home.
linked_to() {
    [ -L "$cache" ] || fail "the gate in $2 replaced the link with a directory"
    [ "$(readlink "$cache")" = "$1" ] || fail "the gate in $2 changed the link to $(readlink "$cache")"
    [ "$(cat "$cache/from")" = "$tmp/$2" ] || fail "the cache behind the link is not $2's build"
    [ -z "$(find "$HOME/.cache" -name 'footplate-warm-target*' -type d)" ] || fail "the gate in $2 left a directory of the cache in the home"
}
mkdir -p "$tmp/ssd/cache"
mv "$cache" "$tmp/ssd/cache/footplate-warm-target"
ln -s "$tmp/ssd/cache/footplate-warm-target" "$cache"
make_tree "$tmp/link"
age "$tmp/link"
gate_in link link
! said link "Compiling dep " || fail "a worktree was not seeded through the link"
linked_to "$tmp/ssd/cache/footplate-warm-target" link
ok "a cache that is a link is read through it and stays a link"

# A target on the volume stays built. Only the copy gives up footplate.
make_tree "$tmp/m"
age "$tmp/m"
(CARGO_TARGET_DIR="$targets/m" gate_in m m)
! said m "Compiling dep " || fail "the explicit target was not seeded"
[ -x "$targets/m/debug/footplate" ] || fail "the explicit build is gone"
[ ! -e "$tmp/m/target" ] || fail "the gate made a worktree target"
linked_to "$tmp/ssd/cache/footplate-warm-target" m
dependencies_only "$cache/target" "the copy of the explicit target"
ok "an explicit target is seeded and only its copy is cleaned"

# Cargo takes the first variable even with a relative path and trailing
# slashes. The empty directory already exists.
make_tree "$tmp/m2"
age "$tmp/m2"
mkdir "$targets/m2"
(CARGO_TARGET_DIR="../ssd/cargo targets/m2///" CARGO_BUILD_TARGET_DIR="$targets/unused" gate_in m2 m2)
! said m2 "Compiling dep " || fail "the empty relative target was not seeded"
[ -x "$targets/m2/debug/footplate" ] || fail "the relative target was not built"
[ ! -e "$targets/unused" ] && [ ! -e "$tmp/m2/target" ] || fail "the gate used a second target"
linked_to "$tmp/ssd/cache/footplate-warm-target" m2
ok "an empty relative CARGO_TARGET_DIR takes precedence"

# Cargo can refuse to clean the copy of an unmarked directory. Only the
# build and the existing file are promised here.
make_tree "$tmp/q"
age "$tmp/q"
mkdir "$targets/q"
echo mine > "$targets/q/.keep"
(CARGO_TARGET_DIR="$targets/q" gate_in q q)
[ "$(cat "$targets/q/.keep")" = mine ] || fail "the gate removed an existing file"
said q "Compiling dep " || fail "a nonempty target was seeded"
ok "a target holding even a hidden file is built in as it is"

# The mini keeps its cache on the SSD between jobs. The Linux job's
# explicit target would be copied into a home that goes away with the job.
make_tree "$tmp/mini"
age "$tmp/mini"
(GITHUB_ACTIONS=true RUNNER_ENVIRONMENT=self-hosted RUNNER_OS=macOS gate_in mini mini)
! said mini "Compiling dep " || fail "the self-hosted Mac was not seeded"
linked_to "$tmp/ssd/cache/footplate-warm-target" mini
ok "self-hosted macOS seeds and refreshes the cache on GitHub Actions"

before=$(cat "$cache/from")
make_tree "$tmp/r"
age "$tmp/r"
actions_without_cache() {
    (GITHUB_ACTIONS=true CARGO_TARGET_DIR="$targets/$1" gate_in r "$1")
    said "$1" "Compiling dep " || fail "$1 was seeded"
    [ "$(cat "$cache/from")" = "$before" ] || fail "$1 replaced the cache"
    ok "$1 leaves the cache alone on GitHub Actions"
}
RUNNER_ENVIRONMENT=github-hosted RUNNER_OS=macOS actions_without_cache hosted
RUNNER_OS=macOS actions_without_cache unset-environment
RUNNER_ENVIRONMENT=self-hosted RUNNER_OS=Linux actions_without_cache linux
RUNNER_ENVIRONMENT=self-hosted RUNNER_OS=Windows actions_without_cache windows
RUNNER_ENVIRONMENT=self-hosted actions_without_cache unset-os

# A target inside the cache would be removed by the swap.
make_tree "$tmp/overlap"
(CARGO_TARGET_DIR="$cache/build" gate_in overlap overlap)
[ -x "$cache/build/debug/footplate" ] || fail "the swap removed an explicit target"
[ "$(cat "$cache/from")" = "$before" ] || fail "a gate copied an overlapping target"
ok "a target under the cache is safe from the swap"

refusing_cargo 'clean*'
make_tree "$tmp/o"
age "$tmp/o"
(PATH=$tmp/bin:$PATH CARGO_TARGET_DIR="$targets/o" gate_in o o)
said o "Compiling dep " || fail "a failed clean kept an explicit seed"
[ -x "$targets/o/debug/footplate" ] || fail "a failed clean lost the explicit build"
[ "$(cat "$cache/from")" = "$before" ] || fail "a failed clean published the copy"
ok "a failed clean drops the explicit seed and leaves the old cache"

# A link inside a copied profile must never lead clean back to the build.
mv "$targets/m/debug/build" "$targets/live"
ln -s "$targets/live" "$targets/m/debug/build"
(CARGO_TARGET_DIR="$targets/m" gate_in m m-linked)
[ -d "$targets/live/footplate" ] || fail "the copy cleaned through a link"
[ "$(cat "$cache/from")" = "$before" ] || fail "a linked build entered the cache"
ok "a link inside the explicit build leaves it and the cache alone"

# Cargo may keep intermediate files outside the target altogether.
(CARGO_TARGET_DIR="$targets/split" CARGO_BUILD_BUILD_DIR="$targets/work" gate_in m m-split)
[ -d "$targets/work/debug/build/footplate" ] || fail "the copy cleaned a separate build directory"
ok "a clean of the copy leaves separate intermediates alone"

# A link may name its target from the link's own directory.
rm "$cache"
ln -s ../../ssd/cache/footplate-warm-target "$cache"
make_tree "$tmp/relative"
age "$tmp/relative"
gate_in relative relative
! said relative "Compiling dep " || fail "a worktree was not seeded through a relative link"
linked_to ../../ssd/cache/footplate-warm-target relative
ok "a cache that is a relative link stays the same link"

# A link may name its target with slashes after it, as a shell completes a
# directory: the cache is still replaced beside the target, not inside it.
rm "$cache"
ln -s "$tmp/ssd/cache/footplate-warm-target//" "$cache"
make_tree "$tmp/slash"
age "$tmp/slash"
gate_in slash slash
! said slash "Compiling dep " || fail "a worktree was not seeded through a link with a slash after it"
linked_to "$tmp/ssd/cache/footplate-warm-target//" slash
[ -z "$(find "$tmp/ssd/cache/footplate-warm-target" -mindepth 1 -maxdepth 1 -name '.*')" ] || fail "the gate worked inside the target of a link with a slash after it"
ok "a cache that is a link with a slash after it is replaced beside its target"

# A link to a volume that is not mounted: the gate runs without the cache and
# makes nothing where the volume would be, which is the internal disk.
rm "$cache"
ln -s "$tmp/gone/cache/footplate-warm-target" "$cache"
make_tree "$tmp/unmounted"
age "$tmp/unmounted"
gate_in unmounted unmounted
said unmounted "Compiling dep " || fail "a worktree was seeded from a link to nothing"
said unmounted "warm cache: $tmp/gone/cache is missing" || fail "the gate did not say why it ran without the cache"
[ ! -e "$tmp/gone" ] || fail "the gate made the missing volume's directory"
[ "$(readlink "$cache")" = "$tmp/gone/cache/footplate-warm-target" ] || fail "the gate changed a link to nothing"
[ -z "$(find "$HOME/.cache" -name 'footplate-warm-target*' -type d)" ] || fail "the gate left a directory of the cache in the home"
ok "a link to a missing volume switches the cache off"

# Links that lead round to themselves never name a directory: the gate runs
# without the cache and leaves them as they are.
rm "$cache"
ln -s "$cache.loop" "$cache"
ln -s "$cache" "$cache.loop"
make_tree "$tmp/loop"
age "$tmp/loop"
gate_in loop loop
said loop "Compiling dep " || fail "a worktree was seeded through links that do not end"
said loop "do not end, so the gate runs without the cache" || fail "the gate did not say the links do not end"
[ "$(readlink "$cache")" = "$cache.loop" ] || fail "the gate changed links that do not end"
[ -z "$(find "$HOME/.cache" -name 'footplate-warm-target*' -type d)" ] || fail "the gate left a directory of the cache in the home"
ok "links that do not end switch the cache off"

# The volume may go while the gate builds: the refresh after it makes nothing
# where the volume was, and the gate still passes. A cargo in $tmp/bin takes
# the volume away once the gate's last build is done.
rm "$cache" "$cache.loop"
mkdir -p "$tmp/vol/cache"
ln -s "$tmp/vol/cache/footplate-warm-target" "$cache"
mkdir -p "$tmp/bin"
cat > "$tmp/bin/cargo" <<EOF
#!/bin/sh
"$real_cargo" "\$@" || exit
if [ "\$1" = build ]; then
    rm -rf "$tmp/vol"
fi
EOF
chmod +x "$tmp/bin/cargo"
make_tree "$tmp/volume"
(PATH=$tmp/bin:$PATH && gate_in volume volume)
said volume "warm cache: $tmp/vol/cache is missing, so the gate leaves the cache as it was" || fail "the gate did not say why it left the cache"
[ ! -e "$tmp/vol" ] || fail "the gate made the directory of a volume that went"
[ "$(readlink "$cache")" = "$tmp/vol/cache/footplate-warm-target" ] || fail "the gate changed the link to a volume that went"
[ -z "$(find "$HOME/.cache" -name 'footplate-warm-target*' -type d)" ] || fail "the gate left a directory of the cache in the home"
ok "a volume that goes during the gate is not made again"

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
