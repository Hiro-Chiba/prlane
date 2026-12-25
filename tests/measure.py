#!/usr/bin/env python3
"""Measures memory, processor time and output against a fake GitHub.

    python3 tests/measure.py --binary target/release/prlane

Linux only, because it reads /proc. Takes about a minute.
"""

import argparse
import os
import statistics
import subprocess
import time

from terminal_e2e import Case


def memory(pid, field="VmRSS"):
    for line in open(f"/proc/{pid}/status"):
        if line.startswith(field):
            return int(line.split()[1]) / 1024
    raise ValueError(field)


def cpu(pid):
    f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
    return (int(f[11]) + int(f[12])) / os.sysconf("SC_CLK_TCK")


def board(binary, count, crowded, month, seconds):
    """In 500 merges a rainbow flows, as long as the window is in use."""
    c = Case(binary, count, abs(month))
    if crowded:
        for n in range(1, count + 1):
            c.github.comment(n, 20, "A long review comment. " * 130)
    began = time.time()
    s = c.open()
    s.wait("Sample change")
    s.wait("just updated", 30)
    loaded = time.time() - began
    if month < 0:
        s.press("\x1b[O")  # The terminal says that another window is in use.
    s.read(3)
    points, used, start = c.github.points, cpu(s.pid), time.time()
    written = s.written(seconds)
    span = time.time() - start
    name = f"{count} open" + (", 20 long comments each" if crowded else "")
    name += {500: ", rainbow", -500: ", rainbow in the background"}.get(month, "")
    print(f"{name}: {memory(s.pid):.1f} MB now, {memory(s.pid, 'VmHWM'):.1f} MB at most, "
          f"{(cpu(s.pid) - used) / span * 100:.2f}% CPU, {written} bytes drawn in {span:.0f} s, "
          f"{(c.github.points - points) / span * 3600:.0f} points an hour, "
          f"loaded in {loaded:.2f} s", flush=True)
    if count == 60 and month == 41:
        took = []
        for _ in range(30):
            t = time.time()
            r = subprocess.run([binary, "status", "--json"], env=c.env, capture_output=True)
            took.append(time.time() - t)
        print(f"status --json with 60 open: {statistics.median(took) * 1000:.1f} ms, "
              f"{len(r.stdout)} bytes", flush=True)
    s.press("q")
    s.ended()


def demo(binary, seconds):
    s = Case(binary).open("demo")
    s.wait("@you")
    s.read(1)
    used, start = cpu(s.pid), time.time()
    s.read(seconds)
    span = time.time() - start
    print(f"demo, a card sliding every few seconds: {(cpu(s.pid) - used) / span * 100:.2f}% CPU, "
          f"{memory(s.pid):.1f} MB", flush=True)
    s.press("q")
    s.ended()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True)
    parser.add_argument("--seconds", type=int, default=40)
    args = parser.parse_args()
    binary = os.path.abspath(args.binary)
    jobs = [(board, 10, False, 41), (board, 60, False, 41), (board, 90, True, 41),
            (board, 60, False, 500), (board, 60, False, -500), (demo,)]
    children = []
    for job, *rest in jobs:
        pid = os.fork()
        if pid == 0:
            job(binary, *rest, args.seconds)
            os._exit(0)
        children.append(pid)
    for pid in children:
        os.waitpid(pid, 0)


if __name__ == "__main__":
    main()
