#!/usr/bin/env python3
"""Records the images of both READMEs. See assets/README.md.

A screen recorder drops frames and blurs cells, so this plays the output of the
terminal back and draws every picture itself, 50 times a second.
"""

import argparse
import fcntl
import multiprocessing
import os
import pty
import select
import shutil
import struct
import subprocess
import tempfile
import termios
import time

import pyte
from PIL import Image, ImageDraw, ImageFont

FPS = 50  # What browsers show at most.
SIZE, CELL_W, CELL_H = 25, 15, 31
MARGIN, PAD, BAR, FOOT = 22, 26, 42, 84
PAGE, WINDOW, TEXT, EDGE = (13, 17, 23), (30, 30, 46), (205, 214, 244), (69, 71, 90)
DIM, CHIP = (147, 153, 178), (49, 50, 68)
DOTS = [(243, 139, 168), (249, 226, 175), (166, 227, 161)]
COLORS = {"red": DOTS[0], "brown": DOTS[1], "green": DOTS[2], "white": TEXT}
END, BEGIN = b"\x1b[?2026l", b"\x1b[?2026h"
FADE = 6

# `run` lets time pass, `hold` stops the picture for reading, and `skip` leaves
# out time in which nothing moves. The demo changes 3, 6, and 9 seconds after
# its start and begins again at 15, so the longest rest is at the end.
TOUR = [
    ("say", [], "Your pull requests, each in its lane"),
    ("run", 0.4), ("type", "prlane demo"), ("run", 0.2), ("start",), ("run", 0.5), ("hold", 1.5),
    ("say", ["enter"], "Read the comments beside their code"),
    ("hold", 0.5), ("key", "\r"), ("run", 0.15), ("hold", 1.0),
    ("say", ["n", "o"], "Go to the next one, or open it on GitHub"),
    ("hold", 0.3), ("key", "n"), ("run", 0.15), ("hold", 1.2), ("key", "n"), ("run", 0.15), ("hold", 1.0),
    ("say", ["l", "n"], "The next card. CI failed? Straight to the check"),
    ("hold", 0.3), ("key", "l"), ("run", 0.15), ("hold", 0.7), ("key", "n"), ("run", 0.15), ("hold", 1.2),
    ("key", "\x1b"), ("run", 0.15),
    ("say", [], "Answered? The card moves on by itself"),
    ("hold", 0.7), ("until", 2.8), ("run", 1.4), ("hold", 0.4),
    ("say", [], "Approved, and ready to merge"), ("until", 5.8), ("run", 1.4), ("hold", 0.4),
    ("say", [], "Merged, and counted"), ("until", 8.8), ("run", 1.4), ("hold", 0.7),
    ("say", ["d"], "Follow-ups of a review are not forgotten"),
    ("key", "4"), ("run", 0.1), ("hold", 0.4), ("key", "\r"), ("run", 0.15), ("hold", 1.2),
    ("key", "d"), ("run", 0.15), ("hold", 1.0), ("key", "\x1b"), ("run", 0.1), ("key", "1"), ("run", 0.1),
    ("say", ["a"], "Only your organizations, or everything"),
    ("hold", 0.5), ("key", "a"), ("run", 0.5), ("hold", 1.2), ("key", "a"), ("run", 0.5),
    ("say", ["x", "u"], "Leave out a repository, or bring it back"),
    ("hold", 0.4), ("key", "x"), ("run", 0.5), ("hold", 0.9), ("key", "u"), ("run", 0.5),
    ("say", ["p"], "Put one on hold, with a note"),
    ("hold", 0.4), ("key", "p"), ("run", 0.1), ("type", "after v2"), ("run", 0.1), ("hold", 0.4),
    ("key", "\r"), ("run", 0.4), ("hold", 1.0),
]
COLORS = [("start",), ("until", 8.8), ("say", [], "Every merge counts, all the way to the rainbow"),
          ("hold", 0.4), ("run", 1.2), ("hold", 0.5)]
RAINBOW = COLORS[:-1] + [("run", 2.4)]
NARROW = [
    ("start",), ("skip", 0.6), ("hold", 1.4), ("key", "l"), ("run", 0.2), ("hold", 0.6),
    ("until", 2.8), ("run", 1.2), ("hold", 0.5), ("key", "l"), ("run", 0.2), ("hold", 0.5),
    ("until", 5.8), ("run", 1.2), ("hold", 0.5), ("key", "l"), ("run", 0.2), ("hold", 0.4),
    ("until", 8.8), ("run", 3.6),
]
# Merges to begin with, and the steps from there. Each is a start of its own.
IMAGES = {
    "demo": (100, 24, True, [(29, TOUR), (99, COLORS), (299, COLORS), (499, RAINBOW)]),
    "narrow": (46, 24, False, [(499, NARROW)]),
}


class Recorder:
    def __init__(self, cols, rows, font, bold, captions):
        self.cols, self.rows, self.captions = cols, rows, captions
        self.font = ImageFont.truetype(font, SIZE)
        self.bold = ImageFont.truetype(bold, SIZE)
        self.small = ImageFont.truetype(font, 26)
        self.baseline = (CELL_H + self.font.getbbox("M")[3] - self.font.getbbox("M")[1]) // 2 + 1
        self.glyphs = {}
        self.strip = None
        w = cols * CELL_W + 2 * PAD
        h = rows * CELL_H + BAR + PAD
        self.window = (MARGIN, MARGIN, MARGIN + w, MARGIN + h)
        self.size = (w + 2 * MARGIN, h + 2 * MARGIN + (FOOT - MARGIN if captions else 0))
        big = Image.new("RGB", (self.size[0] * 2, self.size[1] * 2), PAGE)
        d = ImageDraw.Draw(big)
        box = [2 * v for v in self.window]
        d.rounded_rectangle(box, 28, fill=WINDOW, outline=EDGE, width=2)
        for i, c in enumerate(DOTS):
            x, y = box[0] + 44 + 44 * i, box[1] + 42
            d.ellipse((x - 11, y - 11, x + 11, y + 11), fill=c)
        self.back = big.resize(self.size, Image.LANCZOS)

    def color(self, name, default):
        if name == "default":
            return default
        if name in COLORS:
            return COLORS[name]
        return tuple(int(name[i:i + 2], 16) for i in (0, 2, 4))

    def cell(self, char, fg, bg, bold, under):
        """Lines and blocks have to touch, which those of a font do not."""
        key = (char, fg, bg, bold, under)
        if key in self.glyphs:
            return self.glyphs[key]
        w, h = CELL_W, CELL_H
        im = Image.new("RGB", (w, h), bg)
        d = ImageDraw.Draw(im)
        x, y = w // 2, h // 2
        box = lambda a, b, c, e: d.rectangle((a, b, c - 1, e - 1), fill=fg)
        left, right = lambda t: box(0, y - t // 2, x + 1, y + t - t // 2), lambda t: box(x - 1, y - t // 2, w, y + t - t // 2)
        up, down = lambda t: box(x - t // 2, 0, x + t - t // 2, y + 1), lambda t: box(x - t // 2, y - 1, x + t - t // 2, h)
        shapes = {
            "─": lambda: (left(2), right(2)), "━": lambda: (left(5), right(5)),
            "│": lambda: (up(2), down(2)), "┃": lambda: (up(5), down(5)),
            "┌": lambda: (right(2), down(2)), "┐": lambda: (left(2), down(2)),
            "└": lambda: (right(2), up(2)), "┘": lambda: (left(2), up(2)),
            "┍": lambda: (right(5), down(2)), "┑": lambda: (left(5), down(2)),
            "█": lambda: box(0, 0, w, h), "▀": lambda: box(0, 0, w, y), "▄": lambda: box(0, y, w, h),
            "▌": lambda: box(0, 0, w // 2, h), "▖": lambda: box(0, y, w // 2, h),
            "●": lambda: None,
        }
        if char == "●":
            dot = Image.new("L", (w * 4, h * 4))
            ImageDraw.Draw(dot).ellipse((w * 2 - 22, h * 2 - 22, w * 2 + 22, h * 2 + 22), fill=255)
            im.paste(fg, mask=dot.resize((w, h), Image.LANCZOS))
        elif char in shapes:
            shapes[char]()
        elif char.strip():
            d.text((0, self.baseline), char, font=self.bold if bold else self.font, fill=fg, anchor="ls")
        if under:
            box(0, self.baseline + 4, w, self.baseline + 6)
        self.glyphs[key] = im
        return im

    def draw(self, screen):
        im = self.back.copy()
        for row in range(self.rows):
            line = screen.buffer[row]
            for col in range(self.cols):
                c = line[col]
                fg, bg = self.color(c.fg, TEXT), self.color(c.bg, WINDOW)
                if c.reverse:
                    fg, bg = bg, fg
                if c.data.strip() or bg != WINDOW or c.underscore:
                    at = (MARGIN + PAD + col * CELL_W, MARGIN + BAR + row * CELL_H)
                    im.paste(self.cell(c.data or " ", fg, bg, c.bold, c.underscore), at)
        if screen.cursor.y < self.rows and not screen.cursor.hidden:
            x, y = MARGIN + PAD + screen.cursor.x * CELL_W, MARGIN + BAR + screen.cursor.y * CELL_H
            ImageDraw.Draw(im).rectangle((x, y + 3, x + CELL_W - 2, y + CELL_H - 4), fill=TEXT)
        return im

    def caption(self, keys, text):
        w, h = self.size[0], FOOT
        im = Image.new("RGB", (w, h), PAGE)
        d = ImageDraw.Draw(im)
        chips = [d.textlength(k, font=self.small) + 26 for k in keys]
        full = sum(c + 10 for c in chips) + (8 if keys else 0) + d.textlength(text, font=self.small)
        x, y = (w - full) // 2, h // 2
        for k, c in zip(keys, chips):
            d.rounded_rectangle((x, y - 23, x + c, y + 19), 8, fill=CHIP, outline=EDGE, width=2)
            d.text((x + 13, y + 8), k, font=self.small, fill=DOTS[2], anchor="ls")
            x += c + 10
        d.text((x + (8 if keys else 0), y + 8), text, font=self.small, fill=TEXT, anchor="ls")
        return im

    def play(self, binary, merged, steps):
        """What the terminal wrote and what the steps say, each with its time."""
        home = tempfile.mkdtemp(prefix="prlane-record-")
        tool = os.path.join(home, "prlane")
        with open(tool, "w") as f:
            f.write(f'#!/bin/sh\nexec "{binary}" "$@" --merged {merged}\n')
        os.chmod(tool, 0o755)
        # Nothing of this computer: no settings, no login, a neutral time zone.
        env = {"PATH": f"{home}:/usr/bin:/bin", "HOME": home, "PRLANE_HOME": home, "TERM": "xterm-256color",
               "COLORTERM": "truecolor", "LANG": "en_US.UTF-8", "LC_ALL": "en_US.UTF-8", "TZ": "UTC",
               "PS1": "$ ", "BASH_SILENCE_DEPRECATION_WARNING": "1"}
        pid, fd = pty.fork()
        if pid == 0:
            os.chdir(home)
            os.execve("/bin/bash", ["bash", "--norc", "--noprofile", "-i"], env)
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", self.rows, self.cols, 0, 0))
        chunks, marks, began = [], [], time.perf_counter()
        now = lambda: time.perf_counter() - began

        def wait(end):
            while (left := end - now()) > 0:
                if select.select([fd], [], [], left)[0]:
                    chunks.append((now(), os.read(fd, 1 << 16)))

        wait(0.5)
        at, started = now(), None
        if ("type", "prlane demo") not in steps:
            os.write(fd, b"prlane demo")
            wait(now() + 0.2)
        marks.append((at := now(), "begin", 0))
        for name, *rest in steps:
            if name == "type":
                for c in rest[0]:
                    os.write(fd, c.encode())
                    wait(at := at + 0.06)
            elif name == "start":
                os.write(fd, b"\r")
                started = at
            elif name == "key":
                os.write(fd, rest[0].encode())
            elif name in ("hold", "say"):
                marks.append((at, name, rest))
            else:
                end = started + rest[0] if name == "until" else at + rest[0]
                assert end >= at, (name, rest, at - started)
                if name != "run":
                    marks.append((at, "cut", end))
                wait(end)
                at = end
        marks.append((at, "end", 0))
        os.write(fd, b"\x1bqq")
        time.sleep(0.2)
        os.close(fd)
        os.waitpid(pid, 0)
        shutil.rmtree(home)
        return chunks, marks

    def frames(self, chunks, marks):
        """Pictures, and for how many frames each stays."""
        screen = pyte.Screen(self.cols, self.rows)
        stream = pyte.ByteStream(screen)
        out, rest, i = [], b"", 0
        picture = self.draw(screen)

        def show(count):
            im = picture
            if self.strip is not None:
                im = picture.copy()
                im.paste(self.strip, (0, self.size[1] - FOOT))
            if out and out[-1][0].tobytes() == im.tobytes():
                out[-1][1] += count
            else:
                out.append([im, count])

        def read(until):
            nonlocal rest, picture, i
            while i < len(chunks) and chunks[i][0] <= until:
                rest += chunks[i][1]
                i += 1
            # Half of a picture is never shown.
            begun = rest.rfind(BEGIN)
            whole = begun if begun > rest.rfind(END) else len(rest)
            if whole:
                stream.feed(rest[:whole])
                rest = rest[whole:]
                picture = self.draw(screen)

        clock = marks[0][0]
        read(clock)
        for (at, name, what), (until, *_) in zip(marks, marks[1:]):
            if name == "say" and self.captions:
                old, new = self.strip, self.caption(*what)
                fade = FADE if old and old.tobytes() != new.tobytes() else 0
                for k in range(1, fade):
                    self.strip = Image.blend(old, new, k / FADE)
                    show(1)
                self.strip = new
            elif name == "hold":
                show(round(what[0] * FPS))
            elif name == "cut":
                clock = what
                read(clock)
            while clock < until - 1e-6:
                clock += 1 / FPS
                read(clock)
                show(1)
        return out


def save(frames, path, work):
    """One set of colors for all, without a pattern of dots."""
    os.makedirs(work)
    with open(os.path.join(work, "list"), "w") as f:
        for n, (im, count) in enumerate(frames):
            im.save(os.path.join(work, f"{n:05}.png"), compress_level=1)
            # A GIF counts in hundredths. Browsers slow down anything below two.
            f.write(f"file {n:05}.png\noption framerate 100\nduration {count / FPS}\n")
    subprocess.run([
        "ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", os.path.join(work, "list"), "-fps_mode", "passthrough",
        "-filter_complex", "split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle",
        "-final_delay", str(frames[-1][1] * 100 // FPS), path], check=True)


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    fonts = os.path.expanduser("~/Library/Fonts/FiraCodeNerdFontMono-")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default=os.path.join(here, "../target/release/prlane"))
    parser.add_argument("--font", default=fonts + "Regular.ttf")
    parser.add_argument("--bold", default=fonts + "SemiBold.ttf")
    parser.add_argument("--out", default=here)
    args = parser.parse_args()
    binary = os.path.abspath(args.binary)
    # Side by side, since most of the time is spent waiting.
    children = []
    for name, (cols, rows, captions, parts) in IMAGES.items():
        pid = os.fork()
        if pid == 0:
            r = Recorder(cols, rows, args.font, args.bold, captions)
            with multiprocessing.get_context("fork").Pool(len(parts)) as pool:
                takes = pool.starmap(r.play, [(binary, merged, steps) for merged, steps in parts])
            frames = [f for take in takes for f in r.frames(*take)]
            path = os.path.join(args.out, name + ".gif")
            with tempfile.TemporaryDirectory() as work:
                save(frames, path, os.path.join(work, "f"))
            seconds = sum(n for _, n in frames) / FPS
            print(f"{path}: {seconds:.1f} s, {len(frames)} pictures, {os.path.getsize(path) / 1e6:.1f} MB, {r.size}", flush=True)
            os._exit(0)
        children.append(pid)
    failed = [pid for pid in children if os.waitpid(pid, 0)[1]]
    raise SystemExit(bool(failed))


if __name__ == "__main__":
    main()
