"""Run from this directory. Keep completed pairs on interruption."""
import argparse
import itertools
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import sys


def percentile(values, p):
    return sorted(values)[math.ceil(len(values) * p / 100) - 1]


def summary(row):
    paint, gpu, gpui = zip(*row["frames"])
    host, host_rss, child, child_rss = zip(*row["samples"])

    def rss(samples):
        return f"{statistics.median(samples[-5:]):.0f}/{max(samples):.0f}"

    arm, scene, width, scale = row["case"]
    size = "1440×900" if width == "1440" else "2200×1400"
    mode = "12 Hz" if row["motion"] else "fit"
    p95 = percentile(paint, 95)
    cpu = statistics.mean(host)
    verdict = ""
    if width == "2200" and scale == "2" and row["motion"]:
        verdict = "pass" if p95 < 83 and cpu <= 27.48 else "fail"
    counts = f'{len(paint)}/{row["asked"]}/{row["target"]}'
    return (f"|{arm}|{scene}|{size} @{scale}|{mode}|{counts}|"
            f"{cpu:.2f}/{statistics.mean(child):.2f}|{rss(host_rss)}|{rss(child_rss)}|"
            f"{percentile(paint, 50):.2f}/{p95:.2f}|{percentile(gpu, 95):.2f}|"
            f"{statistics.mean(gpui):.2f}|{verdict}|")


def validate(pair, seconds):
    assert [r["motion"] for r in pair] == [False, True]
    for r in pair:
        assert len(r["samples"]) == seconds
        assert r["target"] == (12 * seconds if r["motion"] else 1)
        # Reject a run dominated by background timer coalescing. A single
        # slow frame or scheduling outlier remains in the recorded data.
        if r["motion"] and seconds >= 30:
            assert percentile(r["wake_ms"], 50) < 10, "check timer coalescing"
        assert 0 < len(r["frames"]) == r["asked"] <= r["target"]
        assert all(0 < paint <= gpu and 0 < present <= gpu
                   for paint, gpu, present in r["frames"])


def run(case, seconds):
    print(*case, file=sys.stderr, flush=True)
    # Launch directly so Bevy resolves its assets beside the binary.
    proc = subprocess.run(["target/release/mac-frames", *case, str(seconds)],
                          env={"PATH": "/usr/bin:/bin", "HOME": os.environ["HOME"]},
                          check=True, stdout=subprocess.PIPE, text=True,
                          timeout=2 * seconds + 90)
    pair = [json.loads(line) for line in proc.stdout.splitlines()]
    validate(pair, seconds)
    return [dict(r, case=case) for r in pair]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, help="read a completed .jsonl log")
    parser.add_argument("--smoke", action="store_true", help="one second per mode")
    args = parser.parse_args()
    cases = list(itertools.product(["pipe", "fd", "iosurface"], ["cpu", "signal"],
                                   ["1440", "2200"], ["1", "2"]))
    print("|Arm|Scene|Pane|Mode|Done/asked/slots|CPU H/C %|RSS H|RSS C|Paint p50/p95|GPU p95|gpui mean|Gate|")
    print("|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---|")
    if args.report:
        rows = [json.loads(line) for line in args.report.read_text().splitlines()]
        assert len(rows) == 2 * len(cases)
        assert len({r["commit"] for r in rows}) == 1
        for i, case in enumerate(cases):
            pair = rows[2*i:2*i+2]
            assert all(tuple(r["case"]) == case for r in pair)
            validate(pair, 30)
            for row in pair:
                print(summary(row))
        return

    commit = subprocess.check_output(["git", "rev-parse", "--short", "HEAD"], text=True).strip()
    directory = Path("target") / commit
    directory.mkdir(exist_ok=True)
    seconds = 1 if args.smoke else 30
    rows = []
    for case in cases:
        path = directory / ("-".join(case) + ".json")
        if not args.smoke and path.is_file():
            pair = json.loads(path.read_text())
            validate(pair, seconds)
            assert all(tuple(r["case"]) == case and r["commit"] == commit for r in pair)
        else:
            pair = [dict(r, commit=commit) for r in run(case, seconds)]
            if not args.smoke:
                path.with_suffix(".part").write_text(json.dumps(pair))
                path.with_suffix(".part").replace(path)
        rows.extend(pair)
        for row in pair:
            print(summary(row), flush=True)
    if not args.smoke:
        (directory / "frames.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))


if __name__ == "__main__":
    main()
