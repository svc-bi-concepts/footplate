#!/usr/bin/env python3
"""The inside half of scripts/probe-cage-sink.sh: run as root of a fresh
user, network and mount namespace (`unshare -rnm`), it stands up the sink
the Linux page cage proof counts into and checks that it counts.

Steps 2 to 5 of footplate-kwgp: a TUN device as the default route for IPv4
and IPv6, /etc/resolv.conf bound to a file naming 127.0.0.1 with a listener
there, then one TCP connect over each family, one UDP datagram and one
lookup, counted. Nothing is ever written to the TUN device, so no packet is
answered and nothing leaves the namespace. Standard library only.
"""

import fcntl
import os
import select
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time

TUNSETIFF = 0x400454CA
IFF_TUN = 0x0001
IFF_NO_PI = 0x1000

TCP4 = ("203.0.113.7", 443)
TCP6 = ("2001:db8::7", 443)
UDP4 = ("198.51.100.9", 3478)
NAME = "cage-probe-kwgp.example.invalid"


def say(line):
    print(line, flush=True)


def fail(step, text):
    say(f"SINK FAIL step={step} {' '.join(str(text).split())}")
    sys.exit(1)


def run(step, *argv):
    """Runs one command for a step, prints it and fails the step on an error."""
    try:
        done = subprocess.run(argv, capture_output=True, text=True)
    except OSError as e:
        fail(step, f"{' '.join(argv)}: {e}")
    words = (done.stdout + done.stderr).strip()
    say(f"  $ {' '.join(argv)} -> {done.returncode}{': ' + words if words else ''}")
    if done.returncode != 0:
        fail(step, f"{' '.join(argv)}: {words or 'exit ' + str(done.returncode)}")


def make_tun():
    say("step 2: TUN device as the default route")
    try:
        fd = os.open("/dev/net/tun", os.O_RDWR | os.O_NONBLOCK)
    except OSError as e:
        fail(2, f"open /dev/net/tun: {e}")
    say("  open /dev/net/tun: ok")
    try:
        ifr = struct.pack("16sH22x", b"sink0", IFF_TUN | IFF_NO_PI)
        got = fcntl.ioctl(fd, TUNSETIFF, ifr)
    except OSError as e:
        fail(2, f"ioctl TUNSETIFF: {e}")
    name = got[:16].rstrip(b"\0").decode()
    say(f"  ioctl TUNSETIFF IFF_TUN|IFF_NO_PI: ok, device {name}")
    run(2, "ip", "link", "set", name, "up")
    run(2, "ip", "addr", "add", "10.77.0.1/24", "dev", name)
    # nodad: no duplicate address probe, so the device carries no packet of
    # the kernel's own for that address.
    run(2, "ip", "-6", "addr", "add", "fd77::1/64", "dev", name, "nodad")
    run(2, "ip", "route", "add", "default", "dev", name)
    run(2, "ip", "-6", "route", "add", "default", "dev", name)
    run(2, "ip", "route", "show")
    run(2, "ip", "-6", "route", "show")
    return fd, name


def dns_answer(query):
    """NXDOMAIN for the query, so the resolver stops at once."""
    if len(query) < 12:
        return None
    head = query[:2] + struct.pack(">HHHHH", 0x8183, 1, 0, 0, 0)
    end = 12
    while end < len(query) and query[end] != 0:
        end += 1 + query[end]
    return head + query[12 : end + 5]


def dns_name(query):
    labels, at = [], 12
    while at < len(query) and query[at] != 0:
        n = query[at]
        labels.append(query[at + 1 : at + 1 + n].decode(errors="replace"))
        at += 1 + n
    qtype = struct.unpack(">H", query[at + 1 : at + 3])[0] if at + 3 <= len(query) else 0
    return ".".join(labels), {1: "A", 28: "AAAA"}.get(qtype, str(qtype))


def dns_only_nsswitch(contents):
    """Keep host lookups on resolv.conf instead of a host resolver socket."""
    lines, replaced = [], False
    for line in contents.splitlines():
        if line.startswith("hosts:"):
            if not replaced:
                lines.append("hosts: files dns")
                replaced = True
        else:
            lines.append(line)
    if not replaced:
        lines.append("hosts: files dns")
    return "\n".join(lines) + "\n"


def bind_text_file(step, target, prefix, contents):
    """Bind temporary text over a target in this mount namespace."""
    path = None
    try:
        with tempfile.NamedTemporaryFile("w", prefix=prefix, delete=False) as temp:
            path = temp.name
            temp.write(contents)
        real_target = os.path.realpath(target)
        run(step, "mount", "--bind", path, real_target)
        # The bind holds the file; the name would outlive the namespace in /tmp.
        os.unlink(path)
        path = None
        with open(target) as f:
            return f.read()
    except OSError as e:
        fail(step, f"bind {target}: {e}")
    finally:
        if path is not None:
            # A failed bind must not leave its temporary file in the shared /tmp.
            try:
                os.unlink(path)
            except FileNotFoundError:
                pass
            except OSError as e:
                say(f"  could not remove temporary file for {target}: {e}")


def resolver():
    say("step 3: resolv.conf, lo and a listener on 127.0.0.1:53")
    run(3, "ip", "link", "set", "lo", "up")
    try:
        with open("/etc/nsswitch.conf") as f:
            original_nsswitch = f.read()
    except OSError as e:
        fail(3, f"read /etc/nsswitch.conf: {e}")
    host_lines = [line.strip() for line in original_nsswitch.splitlines() if line.startswith("hosts:")]
    say(f"  nsswitch host: {host_lines[0] if host_lines else 'hosts: (none)'}")

    real = os.path.realpath("/etc/resolv.conf")
    say(f"  /etc/resolv.conf is {real}")
    resolv = bind_text_file(
        3,
        "/etc/resolv.conf",
        "probe-resolv-",
        "nameserver 127.0.0.1\noptions timeout:1 attempts:1\n",
    )
    say(f"  /etc/resolv.conf now reads: {resolv.strip()!r}")
    isolated_nsswitch = dns_only_nsswitch(original_nsswitch)
    names = bind_text_file(3, "/etc/nsswitch.conf", "probe-nsswitch-", isolated_nsswitch)
    hosts = [line.strip() for line in names.splitlines() if line.startswith("hosts:")]
    say(f"  nsswitch in namespace: {hosts[0] if hosts else 'hosts: (none)'}")
    try:
        udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        udp.bind(("127.0.0.1", 53))
        tcp = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        tcp.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        tcp.bind(("127.0.0.1", 53))
        tcp.listen(4)
    except OSError as e:
        fail(3, f"listen on 127.0.0.1:53: {e}")
    say("  listening on 127.0.0.1:53 udp and tcp: ok")
    heard = []

    def serve():
        while True:
            ready, _, _ = select.select([udp, tcp], [], [])
            for s in ready:
                if s is udp:
                    query, peer = udp.recvfrom(4096)
                    heard.append(("udp",) + dns_name(query))
                    answer = dns_answer(query)
                    if answer:
                        udp.sendto(answer, peer)
                else:
                    conn, _ = tcp.accept()
                    heard.append(("tcp", "(connection)", ""))
                    conn.close()

    threading.Thread(target=serve, daemon=True).start()
    return heard


def classify(packet):
    """(key, destination) for one packet read off the device."""
    version = packet[0] >> 4
    if version == 4 and len(packet) >= 20:
        proto, dst = packet[9], socket.inet_ntop(socket.AF_INET, packet[16:20])
        kind = {6: "tcp4", 17: "udp4", 1: "icmp4"}.get(proto, f"ip4-proto{proto}")
        return kind, dst
    if version == 6 and len(packet) >= 40:
        proto, dst_bytes = packet[6], packet[24:40]
        dst = socket.inet_ntop(socket.AF_INET6, dst_bytes)
        is_router_solicitation = (
            proto == 58
            and dst_bytes[:2] == b"\xff\x02"
            and len(packet) >= 41
            and packet[40] == 133
        )
        if is_router_solicitation:
            return None, dst
        kind = {6: "tcp6", 17: "udp6", 58: "icmp6"}.get(proto, f"ip6-next{proto}")
        return kind, dst
    return f"unknown-v{version}", "?"


def drain(fd, counts, seen, skipped, wait):
    end = time.monotonic() + wait
    while True:
        left = end - time.monotonic()
        if left <= 0:
            return
        ready, _, _ = select.select([fd], [], [], left)
        if not ready:
            return
        try:
            packet = os.read(fd, 65536)
        except BlockingIOError:
            continue
        kind, dst = classify(packet)
        if kind is None:
            skipped.append(dst)
            continue
        counts[kind] = counts.get(kind, 0) + 1
        seen.append(f"{kind} -> {dst} ({len(packet)} bytes)")


def send(fd, heard):
    say("step 4: send, and count what the device reads")
    counts, seen, skipped = {}, [], []
    # What the kernel sends of its own as the device comes up.
    drain(fd, counts, seen, skipped, 0.5)
    if counts:
        say(f"  before sending, the device read: {seen}")
    counts, seen = {}, []

    socks = []
    for family, kind, dest in (
        (socket.AF_INET, socket.SOCK_STREAM, TCP4),
        (socket.AF_INET6, socket.SOCK_STREAM, TCP6),
        (socket.AF_INET, socket.SOCK_DGRAM, UDP4),
    ):
        s = socket.socket(family, kind)
        s.setblocking(False)
        try:
            if kind == socket.SOCK_STREAM:
                err = s.connect_ex(dest)
                say(f"  connect {dest}: {os.strerror(err) if err else 'connected'}")
            else:
                s.sendto(b"probe-cage-sink", dest)
                say(f"  sendto {dest}: ok")
        except OSError as e:
            fail(4, f"send to {dest}: {e}")
        socks.append(s)

    looked = {}

    def lookup():
        try:
            looked["answer"] = socket.getaddrinfo(NAME, 443, socket.AF_INET, socket.SOCK_STREAM)
        except OSError as e:
            looked["answer"] = f"{type(e).__name__}: {e}"

    t = threading.Thread(target=lookup, daemon=True)
    t.start()
    # Under a second: the kernel's first SYN retransmit is at 1 s, and one
    # packet per connection is what is counted.
    drain(fd, counts, seen, skipped, 0.8)
    t.join(3)
    say(f"  getaddrinfo({NAME}, AF_INET): {looked.get('answer', 'no answer in 3 s')}")
    for s in socks:
        s.close()
    for line in seen:
        say(f"  read: {line}")
    if skipped:
        say(f"  left out, router solicitations to ff02::/16: {len(skipped)} {sorted(set(skipped))}")
    for h in heard:
        say(f"  listener heard: {' '.join(x for x in h if x)}")
    return counts, heard


def main():
    say(f"inside: uid {os.getuid()} euid {os.geteuid()}, pid {os.getpid()}")
    with open("/proc/self/uid_map") as f:
        say(f"  uid_map: {' '.join(f.read().split())}")
    fd, _ = make_tun()
    heard = resolver()
    counts, heard = send(fd, heard)
    dns = sum(1 for h in heard if h[0] == "udp" and h[1] == NAME)
    say("step 5: verdict")
    shown = {k: counts.get(k, 0) for k in ("tcp4", "tcp6", "udp4")}
    extra = {k: v for k, v in counts.items() if k not in shown}
    if extra:
        say(f"  other packets read: {extra}")
    line = f"tcp4={shown['tcp4']} tcp6={shown['tcp6']} udp4={shown['udp4']} dns={dns}"
    if all(v >= 1 for v in shown.values()) and dns >= 1:
        say(f"SINK PASS {line}")
    else:
        fail(5, f"counts {line}")


if __name__ == "__main__":
    main()
