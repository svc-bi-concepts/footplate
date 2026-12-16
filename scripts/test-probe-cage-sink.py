#!/usr/bin/env python3
"""Regression tests for packet classification in probe-cage-sink.py."""

import contextlib
import importlib.util
import io
import socket
import struct
import unittest
from pathlib import Path


PROBE_PATH = Path(__file__).with_name("probe-cage-sink.py")
SPEC = importlib.util.spec_from_file_location("probe_cage_sink", PROBE_PATH)
probe = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(probe)


def icmp6_packet(destination, message_type):
    payload = struct.pack("!BBHI", message_type, 0, 0, 0)
    packet = bytearray(40) + payload
    packet[0] = 0x60
    packet[4:6] = struct.pack("!H", len(payload))
    packet[6] = 58
    packet[7] = 255
    packet[8:24] = socket.inet_pton(socket.AF_INET6, "fd77::1")
    packet[24:40] = socket.inet_pton(socket.AF_INET6, destination)
    return bytes(packet)


class PacketClassificationTests(unittest.TestCase):
    def test_leaves_out_router_solicitations_to_link_local_scope(self):
        packet = icmp6_packet("ff02::2", 133)
        self.assertEqual(probe.classify(packet), (None, "ff02::2"))

    def test_counts_other_packets_to_link_local_scope(self):
        mdns = icmp6_packet("ff02::fb", 136)
        echo = icmp6_packet("ff02::2", 128)
        self.assertEqual(probe.classify(mdns), ("icmp6", "ff02::fb"))
        self.assertEqual(probe.classify(echo), ("icmp6", "ff02::2"))

    def test_counts_router_solicitations_to_other_destinations(self):
        packet = icmp6_packet("2001:db8::2", 133)
        self.assertEqual(probe.classify(packet), ("icmp6", "2001:db8::2"))

    def test_missing_command_is_reported_as_a_step_failure(self):
        output = io.StringIO()
        with contextlib.redirect_stdout(output), self.assertRaises(SystemExit) as raised:
            probe.run(2, "probe-cage-sink-test-command-that-does-not-exist")
        self.assertEqual(raised.exception.code, 1)
        self.assertIn("SINK FAIL step=2", output.getvalue())

    def test_failure_text_stays_on_the_final_line(self):
        output = io.StringIO()
        with contextlib.redirect_stdout(output), self.assertRaises(SystemExit):
            probe.fail(3, "first line\nsecond line")
        self.assertEqual(
            output.getvalue().splitlines(),
            ["SINK FAIL step=3 first line second line"],
        )

    def test_namespace_nsswitch_uses_only_files_and_dns_for_hosts(self):
        original = "passwd: files\nhosts: mymachines resolve [!UNAVAIL=return] files dns\n"
        self.assertEqual(
            probe.dns_only_nsswitch(original),
            "passwd: files\nhosts: files dns\n",
        )


if __name__ == "__main__":
    unittest.main()
