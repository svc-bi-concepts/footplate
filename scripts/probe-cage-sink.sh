#!/usr/bin/env bash
# Can a plain user stand up the counting sink the Linux page cage proof
# needs? Run as that user, with no root and no sudo (footplate-kwgp, for the
# design of footplate-fpfs: footplate runs the proof itself, in a child, when
# it meets a WebKit build it has not seen).
#
# Step 1 is here: what the system allows, then `unshare -rnm`. Steps 2 to 5
# run inside the namespace, in scripts/probe-cage-sink.py: a TUN device as
# the default route for IPv4 and IPv6, /etc/resolv.conf bound to 127.0.0.1
# with a listener there, one TCP connect each way, one UDP datagram, one
# lookup, counted off the device, which is never written to. Nothing leaves
# the namespace. The last line is `SINK PASS ...` or `SINK FAIL step=<n> ...`.
#
# It changes nothing on the system: no sysctl, no device, no package.
set -u

here=$(cd "$(dirname "$0")" && pwd)

echo "probe-cage-sink: $(date -u +%Y-%m-%dT%H:%M:%SZ) on $(cat /etc/hostname 2>/dev/null || uname -n)"
echo "user: $(id)"
if [ "$(id -u)" = 0 ]; then
	echo "SINK FAIL step=1 run as root: the probe is for a plain user"
	exit 1
fi

echo "step 1: what the system allows"
echo "  kernel: $(uname -srm)"
for key in kernel.unprivileged_userns_clone user.max_user_namespaces \
	user.max_net_namespaces kernel.apparmor_restrict_unprivileged_userns; do
	file=/proc/sys/${key//.//}
	if [ -r "$file" ]; then
		echo "  $key = $(cat "$file")"
	else
		echo "  $key: not on this kernel"
	fi
done
echo "  /dev/net/tun: $(stat -c '%A %U:%G' /dev/net/tun 2>&1)"
echo "  nsswitch: $(grep '^hosts:' /etc/nsswitch.conf 2>&1)"

echo "the sandbox's own programs (the proof hashes these):"
for prog in bwrap xdg-dbus-proxy; do
	if out=$("$prog" --version 2>&1); then
		echo "  $prog --version: $(printf '%s' "$out" | head -n1)"
	else
		echo "  $prog --version: does not answer: $(printf '%s' "$out" | head -n1)"
	fi
done
for pkg in wpewebkit webkitgtk-6.0 libsoup3 glib2 bubblewrap xdg-dbus-proxy; do
	echo "  pacman -Q $pkg: $(pacman -Q "$pkg" 2>&1)"
done

echo "  \$ unshare -rnm python3 -I $here/probe-cage-sink.py"
if out=$(unshare -rnm python3 -I "$here/probe-cage-sink.py" 2>&1); then
	echo "  unshare -rnm: ok"
	printf '%s\n' "$out"
else
	code=$?
	printf '%s\n' "$out"
	if ! printf '%s\n' "$out" | grep -q '^SINK FAIL step='; then
		err=$(printf '%s' "$out" | tr '\n' ' ')
		[ -n "$err" ] || err="exit $code"
		echo "SINK FAIL step=1 unshare -rnm: $err"
	fi
	exit "$code"
fi
