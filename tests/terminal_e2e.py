#!/usr/bin/env python3
"""Runs the real binary in a terminal against a fake GitHub.

    python3 tests/terminal_e2e.py --binary target/debug/prlane

Standard library only. Needs a Unix PTY. Touches no personal settings.
"""

import argparse
import fcntl
import json
import os
import pty
import re
import select
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time
import unicodedata

from fake_github import FakeGithub

CASE_SECONDS = 90
LEAVE = b"\x1b[?1049l"
MOUSE_ON, MOUSE_OFF = b"\x1b[?1000h", b"\x1b[?1000l"


class Screen:
    """One `prlane` in a PTY of its own."""

    def __init__(self, binary, env, *args, size=(30, 130), folder=None):
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.chdir(folder or ".")
            os.execve(binary, [binary, *args], env)
        fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack("HHHH", *size, 0, 0))
        self.raw = b""

    def read(self, seconds):
        end = time.time() + seconds
        while time.time() < end:
            if select.select([self.fd], [], [], 0.05)[0]:
                try:
                    self.raw += os.read(self.fd, 65536)
                except OSError:
                    return

    def lines(self):
        """What is on the screen. The board draws only cells that changed, so
        the output has to be played back to be read."""
        row, col, cells = 0, 0, {}
        out = self.raw.decode(errors="replace")
        for esc, char in re.findall(r"\x1b(\[[0-9;?<>=]*[A-Za-z]|\][^\x07]*\x07|[()].|.)|(.)", out, re.S):
            if esc.endswith("H") and esc[0] == "[":
                at = [int(n or 1) for n in (esc[1:-1] + ";").split(";")[:2]]
                row, col = at[0], at[1] or 1
            elif esc == "[2J":
                cells = {}
            elif char and char >= " ":
                wide = unicodedata.east_asian_width(char) in "WF"
                cells[row, col] = char
                if wide:
                    cells.pop((row, col + 1), None)
                col += 1 + wide
        lines, ends = {}, {}
        for (r, c), char in sorted(cells.items()):
            gap = " " * (c - ends.get(r, 1))
            lines[r] = lines.get(r, "") + gap + char
            ends[r] = c + 1 + (unicodedata.east_asian_width(char) in "WF")
        return [(r, lines[r]) for r in sorted(lines)]

    def text(self):
        return "\n".join(line for _, line in self.lines())

    def wait(self, what, seconds=12):
        end = time.time() + seconds
        while time.time() < end:
            if what in self.text():
                return
            self.read(0.1)
        raise AssertionError(f"never showed {what!r}:\n{self.text()[-1500:]}")

    def press(self, keys):
        os.write(self.fd, keys.encode())

    def resize(self, rows, cols):
        fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
        os.kill(self.pid, signal.SIGWINCH)

    def click(self, what):
        """Presses the left button on the first place that shows `what`."""
        for y, line in self.lines():
            if what in line:
                x = sum(2 if unicodedata.east_asian_width(c) in "WF" else 1
                        for c in line[:line.index(what)]) + 1
                self.press(f"\x1b[<0;{x};{y}M\x1b[<0;{x};{y}m")
                return
        raise AssertionError(f"nothing to click: {what!r}\n{self.text()}")

    def written(self, seconds):
        """How many bytes the program writes in that time."""
        self.read(0.2)
        before = len(self.raw)
        self.read(seconds)
        return len(self.raw) - before

    def ended(self, seconds=5):
        end = time.time() + seconds
        while time.time() < end:
            self.read(0.05)
            pid, status = os.waitpid(self.pid, os.WNOHANG)
            if pid:
                return os.waitstatus_to_exitcode(status)
        os.kill(self.pid, signal.SIGKILL)
        raise AssertionError("did not end")


class Case:
    def __init__(self, binary, count=3, month=41):
        self.binary = binary
        self.github = FakeGithub(count, month)
        self.home = tempfile.mkdtemp(prefix="prlane-e2e-")
        self.env = {"PATH": os.environ["PATH"], "HOME": self.home, "TERM": "xterm-256color",
                    "LANG": "en_US.UTF-8", "PRLANE_HOME": self.home,
                    "PRLANE_FAKE_API": self.github.url}

    def open(self, *args, **kw):
        return Screen(self.binary, self.env, *args, **kw)

    def run(self, *args, env=None, folder=None):
        return subprocess.run([self.binary, *args], env=env or self.env, capture_output=True,
                              text=True, timeout=30, cwd=folder)

    def status(self, *args):
        r = self.run("status", "--json", *args)
        return r.returncode, json.loads(r.stdout or "null")

    def followups(self, *args):
        r = self.run("followups", "--json", *args)
        return r.returncode, json.loads(r.stdout or "null")


def board_updates_and_closes_cleanly(c):
    s = c.open()
    s.wait("Sample change number 3")
    s.wait("In review 3")
    s.wait("Merged this month")
    c.github.approve(2)
    changed = time.time()
    s.wait("approved, CI passed", 8)
    assert time.time() - changed < 7, "slower than the five-second watch"
    code, v = c.status("docs#2")
    assert code == 0 and v["prs"][0]["next"] == "merge", v
    # A card at rest costs nothing: no output between two checks.
    s.read(1.5)
    n = s.written(3)
    assert n < 400, n
    s.press("q")
    assert s.ended() == 0 and LEAVE in s.raw


def a_long_list_comes_in_without_moving(c):
    """The details come ten at a time. Each part only takes its place."""
    for n in range(4, 37):
        c.github.add(n)
    c.github.delay = 0.3
    for again in (False, True):
        s = c.open()
        s.wait("In review 36" if not again else "Needs action 12")
        s.wait("just updated")
        s.read(0.5)
        # The one that waited longest came last, and is in view.
        if not again:
            assert "#36 " in next(line for _, line in s.lines() if "#" in line), s.text()
        assert "\u2191" not in s.text(), s.text()
        frames = s.raw.count(b"\x1b[?2026l")
        assert frames < 30, f"{frames} frames"
        s.press("q")
        assert s.ended() == 0
        for n in range(1, 13):
            c.github.comment(n)


def signals_restore_the_terminal(c):
    for sig in (signal.SIGTERM, signal.SIGHUP):
        s = c.open()
        s.wait("Sample change")
        os.kill(s.pid, sig)
        assert s.ended() == 0 and LEAVE in s.raw and MOUSE_OFF in s.raw


def it_can_be_put_aside_and_brought_back(c):
    """Ctrl+Z gives the terminal back, `fg` takes it again."""
    s = c.open()
    s.wait("In review 3")
    s.press("\x1a")
    end = time.time() + 5
    while LEAVE not in s.raw:
        assert time.time() < end, "did not leave"
        s.read(0.1)
    assert MOUSE_OFF in s.raw
    s.raw = b""
    os.kill(s.pid, signal.SIGCONT)
    s.wait("In review 3", 5)
    assert MOUSE_ON in s.raw
    s.press("q")
    assert s.ended() == 0


def two_boards_share_one_fetcher(c):
    first = c.open()
    first.wait("Sample change number 1")
    second = c.open()
    second.wait("Sample change number 1")
    before = c.github.count()
    first.read(6)
    second.read(6)
    asked = c.github.count() - before
    assert asked <= 4, f"{asked} queries in 12 seconds"
    # The survivor takes over, even when the first one is killed.
    # On a Mac it only ends once its last output has been read.
    os.kill(first.pid, signal.SIGKILL)
    first.ended()
    c.github.change(1, statusCheckRollup={"state": "FAILURE"})
    second.wait("CI failed: unit-test")
    second.press("q")
    assert second.ended() == 0


def offline_keeps_the_last_board(c):
    s = c.open()
    s.wait("Sample change number 1")
    c.github.mode = "broken"
    s.wait("GitHub error (502)")
    code, v = c.status()
    assert len(v["prs"]) == 3 and v["problem"], v
    c.github.mode = "ok"
    s.wait("just updated", 25)
    s.press("q")
    s.ended()


def only_organizations_and_back(c):
    c.github.prs["PR_1"]["repository"]["nameWithOwner"] = "you/hobby"
    s = c.open()
    s.wait("In review 3")
    s.wait("all repositories")
    s.press("a")
    s.wait("your organizations only")
    s.wait("In review 2")
    assert "hobby" not in s.text(), s.text()
    # The first time, the count comes with the next answer.
    end = time.time() + 10
    while c.status()[1]["counts"]["merged_this_month"] != 12:
        assert time.time() < end, c.status()
        time.sleep(0.1)
    # The words themselves switch as well.
    s.click("your organizations only")
    s.wait("all repositories")
    s.wait("In review 3", 10)
    s.wait("hobby")
    # From now on both views are here, so switching asks GitHub for nothing
    # but the usual checks.
    c.github.mode = "broken"
    for words, count in (("your organizations only", 2), ("all repositories", 3)):
        s.press("a")
        s.wait(words)
        s.wait(f"In review {count}", 1)
        assert c.status()[1]["counts"]["in_review"] == count
    c.github.mode = "ok"
    c.github.organizations = []
    assert c.run("config", "--organizations-only", "on").returncode == 0
    s.wait("You are not in an organization", 20)
    s.wait("hobby", 10)
    s.press("q")
    s.ended()


def exclusion_is_saved_and_undone(c):
    s = c.open()
    s.wait("In review 3")
    s.press("lx")
    s.wait("Press u to undo")
    config = os.path.join(c.home, "config", "config.json")
    assert len(json.load(open(config))["exclude"]) == 1
    s.wait("In review 2")
    s.press("u")
    s.wait("again")
    assert json.load(open(config))["exclude"] == []
    s.wait("In review 3")
    s.press("q")
    s.ended()


def a_click_opens_the_pull_request(c):
    bin_dir, seen = os.path.join(c.home, "bin"), os.path.join(c.home, "opened")
    os.mkdir(bin_dir)
    for name in ("xdg-open", "open"):
        path = os.path.join(bin_dir, name)
        with open(path, "w") as f:
            f.write(f'#!/bin/sh\nprintf %s "$1" > "{seen}"\n')
        os.chmod(path, 0o755)
    c.env["PATH"] = bin_dir + ":" + c.env["PATH"]
    s = c.open()
    s.wait("Sample change number 2")
    s.click("#2 ")
    end = time.time() + 5
    while not os.path.exists(seen) or not os.path.getsize(seen):
        assert time.time() < end, "nothing opened"
        s.read(0.1)
    assert re.fullmatch(r"https://github\.com/[^/]+/[^/]+/pull/2", open(seen).read())
    s.press("q")
    assert s.ended() == 0
    assert MOUSE_ON in s.raw and s.raw.rfind(MOUSE_OFF) > s.raw.rfind(MOUSE_ON)
    # Turned off, the terminal keeps its own way to select text.
    assert c.run("config", "--mouse", "off").returncode == 0
    s = c.open()
    s.wait("Sample change number 2")
    s.press("q")
    assert s.ended() == 0 and MOUSE_ON not in s.raw


def the_window_can_change_at_any_time(c):
    s = c.open()
    s.wait("Sample change number 1")
    for rows, cols, want in [(34, 60, "In review"), (12, 40, "Review 3"), (5, 20, "Please"),
                             (9, 24, "Action 0"), (24, 80, "In review"), (40, 130, "In review")]:
        s.raw = b""
        s.resize(rows, cols)
        s.wait(want, 5)
    s.press("q")
    assert s.ended() == 0


def an_agent_needs_no_other_source(c):
    """From the list to the code to change, without another question to GitHub."""
    text = "Could this be simpler?\n\n```suggestion\n\tlet b = 2;\n```\n" + "Because. " * 100
    c.github.comment(2, 1, text)
    s = c.open()
    s.wait("Needs action 1")
    asked = len(c.github.calls)
    code, v = c.status("--column", "needs_work")
    row = v["prs"][0]
    assert code == 0 and row["next"] == "answer_comments", row
    code, v = c.status(row["url"])
    pr = v["prs"][0]
    [note] = pr["comments"]
    assert note["text_untrusted"] == text.strip(), note
    assert (note["path"], note["line"]) == ("src/main.rs", 7), note
    assert "let b = a;" in note["diff_untrusted"] and note["url"].startswith("https://"), note
    assert pr["description_untrusted"].startswith("What change 2 is for."), pr
    assert pr["branch"] and pr["mergeability"] and pr["ci"] == "passed", pr
    r = c.run("status", "--json", "--history")
    assert r.returncode == 2, "history of everything"
    assert len(c.github.calls) - asked <= 1, "asked GitHub"
    s.press("q")
    assert s.ended() == 0
    assert len(os.listdir(os.path.join(c.home, "data", "talks"))) == 3


def a_followup_is_kept_until_it_is_done(c):
    """From an approval to the pull request that does the work, without another
    kind of question to GitHub."""
    text = "LGTM\n\nBoth can go to a separate PR:\n- The name of the flag\n- The second test"
    c.github.review(1, text)
    url = c.github.prs["PR_1"]["url"]
    link, line = f"{url}#pullrequestreview-1", f"{url}#discussion_r7"
    c.github.comment(1, 1, "Read twice. A follow-up PR is fine.", line)
    s = c.open()
    s.wait("Sample change number 1")

    def states():
        code, v = c.followups("--all")
        assert code == 0, v
        return [f["state"] for f in v["followups"]]

    def until(want):
        end = time.time() + 12
        while states() != want:
            assert time.time() < end, (want, c.followups("--all"))
            s.read(0.2)

    until(["open"] * 3)
    c.github.merge(1)
    s.wait("3 follow-ups")
    asked = {name for _, name, _ in c.github.calls}
    code, v = c.followups()
    assert v["counts"] == {"open": 3, "has_pr": 0, "done": 0}, v
    name, test, twice = v["followups"]
    assert name["text_untrusted"] == "The name of the flag" and name["url"] == link, name
    assert twice["path"] == "src/main.rs" and "comment" not in twice, twice
    # One of them with everything that is needed to work on it.
    code, v = c.followups(twice["id"])
    [one] = v["followups"]
    assert "let b = a;" in one["comment"]["diff_untrusted"], one
    # Done by hand, here and in an open window.
    r = c.run("followups", "done", name["id"])
    assert r.returncode == 0 and name["id"] in r.stdout, r
    s.wait("2 follow-ups", 3)
    assert c.run("followups", "done", "0000000000", test["id"]).returncode == 5
    until(["open", "open", "done"])
    s.press("f")
    s.wait("[ ] ")
    s.wait("The second test")
    assert "[\u2713]" in s.text(), s.text()
    s.press("d")
    s.wait("Marked one follow-up")
    s.press("\x1b")
    s.wait("1 follow-up")
    until(["open", "done", "done"])
    c.run("followups", "reopen", test["id"], name["id"])
    until(["open"] * 3)
    # Another pull request links to them. Once it is merged, the line is done.
    # The review has two points, and only a person knows whether it did both.
    c.github.describe(2, f"Does what {link} and {line}, seen on the page {url}/files#r7, ask for.")
    until(["has_pr"] * 3)
    c.github.merge(2)
    until(["open", "open", "done"])
    code, v = c.followups()
    assert [[m["number"] for m in f["maybe"]] for f in v["followups"]] == [[2], [2]], v
    c.run("followups", "done", name["id"], test["id"])
    until(["done"] * 3)
    assert {name for _, name, _ in c.github.calls} == asked, "another kind of question"
    s.press("q")
    assert s.ended() == 0


def a_promise_of_mine_is_listed(c):
    """From my reply to the pull request that does it."""
    url = c.github.prs["PR_1"]["url"]
    c.github.comment(1, replies=[("you", "I'll do that in a separate PR.", f"{url}#discussion_r8")])
    s = c.open()
    s.wait("Sample change number 1")
    c.github.merge(1)
    s.wait("1 follow-up")
    s.press("f")
    s.wait("you: I'll do that in a separate PR.")
    s.wait("Could this be simpler?")
    _, v = c.followups()
    [one] = v["followups"]
    assert one["mine"] and one["author"] == "you" and one["state"] == "open", one
    c.github.describe(2, f"Promised in {url}#discussion_r8")
    s.wait("[~]")
    c.github.merge(2)
    s.wait("[\u2713]")
    s.press("\x1b")
    s.wait("Merged today")
    s.press("q")
    assert s.ended() == 0


def the_details_keep_the_past(c):
    """What was settled stays readable, and news arrive while reading."""
    c.github.comment(3, 1, "First point")
    s = c.open()
    s.wait("Needs action 1")
    s.press("1\r")
    s.wait("First point")
    s.read(1.1)  # GitHub tells changes apart by the second.
    with c.github.lock:
        threads = c.github.details["PR_3"]["reviewThreads"]
        threads["nodes"][0]["isResolved"] = True
        threads["nodes"].append({"isResolved": False, "path": "b.rs", "line": 9, "comments": {
            "totalCount": 1, "nodes": [{**threads["nodes"][0]["comments"]["nodes"][0],
                                        "body": "Second point", "bodyText": "Second point"}]}})
        threads["totalCount"] = 14
    c.github.change(3)
    s.wait("Second point", 8)
    text = s.text()
    assert text.index("Second point") < text.index("Earlier 1") < text.index("First point"), text
    assert "resolved" in text and "12 older comments only on GitHub" in text, text
    s.press("\x1b")
    s.wait("choose")
    s.press("q")
    assert s.ended() == 0


def settings_reach_an_open_board(c):
    """A change made in another terminal shows at once and is not lost when
    the board saves a setting of its own."""
    s = c.open()
    s.wait("Needs action")
    s.wait("In review 3")
    assert c.run("config", "--lang", "ja").returncode == 0
    s.wait("レビュー待ち 3", 3)
    assert c.run("config", "--mouse", "off").returncode == 0
    s.read(1.5)
    assert s.raw.rfind(MOUSE_OFF) > s.raw.rfind(MOUSE_ON), "still catching clicks"
    other = "example/docs"
    assert c.run("config", "--exclude", other, "--lang", "en").returncode == 0
    # At once, before the board has seen that change.
    s.press("lx")
    s.wait("In review 1", 3)
    s.read(0.5)
    saved = json.load(open(os.path.join(c.home, "config", "config.json")))
    assert other in saved["exclude"] and len(saved["exclude"]) == 2, saved
    assert saved["lang"] == "en" and saved["mouse"] is False, saved
    s.press("q")
    assert s.ended() == 0


def notes_reach_the_other_window(c):
    first, second = c.open(), c.open()
    for s in (first, second):
        s.wait("In review 3")
    first.press("lp")
    first.wait("Why is it on hold")
    first.press("release\r")
    first.wait("on hold: release")
    second.wait("on hold: release", 3)
    for s in (first, second):
        s.press("q")
        assert s.ended() == 0


def a_rainbow_rests_in_the_background(c):
    c.github.month = 500
    s = c.open()
    s.wait("Sample change number 1")
    s.read(1)
    assert s.written(1) > 500, "nothing flows"
    s.press("\x1b[O")  # What a terminal sends when another window is chosen.
    s.read(0.5)
    n = s.written(2)
    assert n < 400, n
    s.press("\x1b[I")
    s.read(0.5)
    assert s.written(1) > 500, "does not go on"
    s.press("q")
    assert s.ended() == 0 and b"\x1b[?1004l" in s.raw


def status_never_asks_github(c):
    code, v = c.status()
    assert code == 4 and v["fresh"] is False
    assert c.run("status", "--refresh").returncode == 0
    asked = c.github.count()
    for _ in range(5):
        code, v = c.status()
        assert code == 0 and v["updater_running"] is False
    assert c.github.count() == asked
    assert c.status("--max-age", "0")[0] in (0, 3)
    assert c.status("nothing#99")[0] == 5
    assert c.run("status", "--column", "bogus").returncode == 2
    found = 0
    for folder, _, names in os.walk(os.path.join(c.home, "data")):
        assert os.stat(folder).st_mode & 0o077 == 0, folder
        for name in names:
            path = os.path.join(folder, name)
            assert os.stat(path).st_mode & 0o077 == 0, name
            assert "fake" not in open(path).read(), "token on disk"
            found += 1
    assert found > 3 + 2, "looked at too few files"


def watch_updates_without_a_screen(c):
    p = subprocess.Popen([c.binary, "watch"], env=c.env, stderr=subprocess.PIPE)
    try:
        end = time.time() + 10
        while c.status()[0] != 0:
            assert time.time() < end
            time.sleep(0.2)
        c.github.comment(3)
        time.sleep(7)
        code, v = c.status("--column", "needs_work")
        assert v["updater_running"] and v["prs"][0]["open_comments"] == 1, v
    finally:
        p.terminate()
        p.wait()


def hostile_titles_cannot_drive_the_terminal(c):
    c.github.add(9, "evil\x1b]0;owned\x07\x1b[2J\u202etxt")
    s = c.open()
    s.wait("evil")
    s.press("q")
    s.ended()
    assert b"owned\x07" not in s.raw and "\u202e".encode() not in s.raw


def missing_login_says_what_to_do(c):
    env = {k: v for k, v in c.env.items() if k != "PRLANE_FAKE_API"}
    bin_dir = os.path.join(c.home, "bin")
    os.mkdir(bin_dir)
    env["PATH"] = bin_dir
    r = c.run("status", "--refresh", env=env)
    assert "cli.github.com" in r.stderr, r.stderr
    gh = os.path.join(bin_dir, "gh")
    with open(gh, "w") as f:
        f.write("#!/bin/sh\nexit 1\n")
    os.chmod(gh, 0o755)
    r = c.run("status", "--refresh", env=env)
    assert "gh auth login" in r.stderr, r.stderr
    r = c.run("status", "--refresh", env={**c.env, "PRLANE_FAKE_API": "http://example.com/"})
    assert "127.0.0.1" in r.stderr, r.stderr


def doctor_measures_every_query(c):
    r = c.run("doctor")
    assert r.returncode == 0, r.stderr
    asked = [name for _, name, _ in c.github.calls]
    assert len(asked) == 3 and "List" in asked, asked


def demo_needs_no_network(c):
    env = {**c.env, "PRLANE_FAKE_API": "http://127.0.0.1:9/"}
    s = Screen(c.binary, env, "demo")
    s.wait("@you")
    assert s.written(4.5) > 2_000, "nothing moved"
    s.press("q")
    assert s.ended() == 0
    assert not os.path.exists(os.path.join(c.home, "data", "board.json"))


def branches_that_conflict_are_found(c):
    """Before anything is pushed, in a real repository that stays as it is."""
    folder = os.path.join(c.home, "clone")
    os.mkdir(folder)

    clock = [int(time.time()) - 1000]

    def git(*args):
        # A time of its own for each, because the newest comes first.
        clock[0] += 10
        env = {**c.env, "GIT_COMMITTER_DATE": f"{clock[0]} +0000"}
        base = ["git", "-c", "user.name=t", "-c", "user.email=t", "-c", "commit.gpgsign=false"]
        r = subprocess.run([*base, *args], cwd=folder, env=env, capture_output=True, text=True)
        assert r.returncode == 0, r
        return r.stdout.strip()

    def branch(name, text):
        git("checkout", "-q", "-b", name, "main")
        with open(os.path.join(folder, "a.txt"), "w") as f:
            f.write(text)
        git("commit", "-qam", name)
        head = git("rev-parse", "HEAD")
        git("checkout", "-q", "main")
        return head

    git("init", "-q", "-b", "main")
    git("remote", "add", "origin", "https://github.com/example/web-app.git")
    open(os.path.join(folder, "a.txt"), "w").close()
    git("add", ".")
    git("commit", "-qm", "start")
    c.github.prs["PR_3"]["headRefOid"] = branch("feature-3", "mine\n")
    branch("idea", "another\n")
    theirs = branch("theirs", "of aki\n")
    git("branch", "-qD", "theirs")
    c.github.others = [{**c.github.prs["PR_3"], "number": 30, "headRefName": "theirs",
                        "headRefOid": theirs, "title": "Of aki", "author": {
                            "__typename": "User", "login": "aki"}}]
    before = git("for-each-ref"), git("status", "--porcelain=v2", "--branch")
    s = c.open(folder=folder)
    s.wait("Sample change number 3")
    s.press("b")
    s.wait("idea \u00d7 feature-3 #3")
    assert "a.txt  content" in s.text(), s.text()
    s.press("r")
    s.wait("idea \u00d7 feature-3 #3")
    s.press("b")
    s.wait("Needs action")
    calls = c.github.count("Others")
    r = c.run("conflicts", "--json", folder=folder)
    v = json.loads(r.stdout)
    assert r.returncode == 6 and v["counts"]["conflicts"] == 1, r
    [one] = v["conflicts"]
    assert {one["a"]["branch"], one["b"]["branch"]} == {"feature-3", "idea"}, one
    assert c.github.count("Others") == calls == 0, "asked GitHub without being told to"
    r = c.run("conflicts", "HEAD", "--others", "--json", folder=folder)
    assert r.returncode == 0, r
    r = c.run("conflicts", "idea", "--others", "--json", folder=folder)
    v = json.loads(r.stdout)
    assert v["github"]["points"] == 1 and c.github.count("Others") == 2, v
    assert v["counts"]["conflicts"] == 2, v
    assert sum(x.get("author") == "aki" for f in v["conflicts"] for x in (f["a"], f["b"])) == 1, v
    # Silence would read as "no conflicts".
    git("remote", "set-url", "origin", "https://github.com/example/hidden.git")
    c.github.hidden = "example/hidden"
    r = c.run("conflicts", "--others", folder=folder)
    assert r.returncode == 1 and "example/hidden" in r.stderr and not r.stdout, r
    git("remote", "set-url", "origin", "https://gitlab.com/example/web-app.git")
    before_calls = c.github.count("Others")
    r = c.run("conflicts", "--others", folder=folder)
    assert r.returncode == 1 and c.github.count("Others") == before_calls, r
    assert c.run("conflicts", "nosuch", folder=folder).returncode == 5
    assert c.run("conflicts", folder=c.home).returncode == 1
    assert (git("for-each-ref"), git("status", "--porcelain=v2", "--branch")) == before
    s.press("q")
    assert s.ended() == 0
    left = [f for _, d, _ in os.walk(c.home) for f in d if f.startswith("merges-")]
    assert not left, left


CASES = [
    only_organizations_and_back,
    board_updates_and_closes_cleanly, signals_restore_the_terminal, two_boards_share_one_fetcher,
    offline_keeps_the_last_board, exclusion_is_saved_and_undone, a_click_opens_the_pull_request,
    the_window_can_change_at_any_time, an_agent_needs_no_other_source, the_details_keep_the_past,
    a_followup_is_kept_until_it_is_done, a_promise_of_mine_is_listed,
    settings_reach_an_open_board, notes_reach_the_other_window,
    a_rainbow_rests_in_the_background, status_never_asks_github,
    watch_updates_without_a_screen, hostile_titles_cannot_drive_the_terminal,
    missing_login_says_what_to_do, doctor_measures_every_query, demo_needs_no_network, it_can_be_put_aside_and_brought_back,
    a_long_list_comes_in_without_moving, branches_that_conflict_are_found,
]


def too_long(*_):
    raise AssertionError(f"still running after {CASE_SECONDS} seconds")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True)
    parser.add_argument("--only")
    args = parser.parse_args()
    binary = os.path.abspath(args.binary)
    cases = [c for c in CASES if not args.only or args.only in c.__name__]
    # Each case has its own server, home and terminal, so they run side by side.
    children = {}
    for case in cases:
        pid = os.fork()
        if pid == 0:
            # A case that hangs should say which one it is.
            signal.signal(signal.SIGALRM, too_long)
            signal.alarm(CASE_SECONDS)
            try:
                case(Case(binary))
            except BaseException as e:
                print(f"{case.__name__}: {type(e).__name__}: {e}", file=sys.stderr, flush=True)
                os._exit(1)
            os._exit(0)
        children[pid] = case.__name__
    failed = 0
    while children:
        pid, status = os.wait()
        ok = status == 0
        failed += not ok
        print(f"{'ok  ' if ok else 'FAIL'} {children.pop(pid)}", flush=True)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
