"""A stand-in for GitHub's GraphQL API with made-up pull requests.

Used by terminal_e2e.py and measure.py. Listens on this machine only.
"""

import json
import re
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def iso(at):
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(at))


def user(name):
    return {"__typename": "User", "login": name}


class FakeGithub:
    def __init__(self, count=3, month=41):
        self.organizations = ["example"]
        self.prs, self.details, self.calls = {}, {}, []
        self.mode, self.delay = "ok", 0.0
        self.month, self.points = month, 0
        self.others, self.hidden = [], None
        self.lock = threading.Lock()
        for n in range(1, count + 1):
            self.add(n)
        fake = self

        class Handler(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *_):
                pass

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                time.sleep(fake.delay)
                with fake.lock:
                    status, headers, answer = fake.answer(body, self.headers)
                raw = json.dumps(answer).encode()
                self.send_response(status)
                for k, v in headers.items():
                    self.send_header(k, v)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)

        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.server.daemon_threads = True
        self.url = f"http://127.0.0.1:{self.server.server_port}/graphql"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def add(self, n, title=None):
        at = time.time() - 3600 * (n % 40 + 1)
        repo = ["web-app", "api-server", "docs"][n % 3]
        self.prs[f"PR_{n}"] = {
            "id": f"PR_{n}", "number": n, "title": title or f"Sample change number {n}",
            "url": f"https://github.com/example/{repo}/pull/{n}", "state": "OPEN",
            "isDraft": False, "createdAt": iso(at), "updatedAt": iso(at), "mergedAt": None,
            "mergeable": "MERGEABLE", "mergeStateStatus": "BLOCKED",
            "reviewDecision": "REVIEW_REQUIRED", "headRefOid": f"{n:040x}",
            "headRefName": f"feature-{n}", "baseRefName": "main", "isInMergeQueue": False,
            "totalCommentsCount": 0, "repository": {"nameWithOwner": f"example/{repo}"},
            "statusCheckRollup": {"state": "SUCCESS"},
        }
        self.details[f"PR_{n}"] = {
            "id": f"PR_{n}", "headRefOid": f"{n:040x}",
            "body": f"What change {n} is for.\n\n- one\n- two",
            "commits": {"nodes": [{"commit": {"committedDate": iso(at)}}]},
            "reviews": {"totalCount": 0, "nodes": []}, "opinions": {"nodes": []},
            "reviewRequests": {"nodes": [{"requestedReviewer": user("mika")}]},
            "asked": {"nodes": [{"createdAt": iso(at), "requestedReviewer": user("mika")}]},
            "labels": {"nodes": []}, "comments": {"totalCount": 0, "nodes": []},
            "reviewThreads": {"totalCount": 0, "nodes": []},
        }

    def change(self, n, **fields):
        with self.lock:
            self.prs[f"PR_{n}"].update(fields, updatedAt=iso(time.time()))

    def approve(self, n):
        with self.lock:
            d = self.details[f"PR_{n}"]
            d["reviewRequests"]["nodes"] = []
            review = {"state": "APPROVED", "body": "", "bodyText": "", "submittedAt": iso(time.time()),
                      "url": "https://github.com/x", "author": user("mika"),
                      "commit": {"oid": f"{n:040x}"}}
            d["opinions"]["nodes"] = d["reviews"]["nodes"] = [review]
        self.change(n, reviewDecision="APPROVED", mergeStateStatus="CLEAN")

    def merge(self, n):
        self.change(n, state="MERGED", mergedAt=iso(time.time()))

    def describe(self, n, body):
        with self.lock:
            self.details[f"PR_{n}"]["body"] = body
        self.change(n)

    def review(self, n, body, at="pullrequestreview-1"):
        """An approval with a text."""
        self.approve(n)
        with self.lock:
            [review] = self.details[f"PR_{n}"]["reviews"]["nodes"]
            review.update(body=body, bodyText=body, url=f"{self.prs[f'PR_{n}']['url']}#{at}")
        self.change(n)

    def comment(self, n, count=1, text="Could this be simpler?", url="https://github.com/x", replies=()):
        """A thread of ken. A reply is who wrote it, what, and the address."""
        with self.lock:
            note = {"body": text, "bodyText": text, "createdAt": iso(time.time()),
                    "diffHunk": "@@ -5,3 +5,4 @@ fn main() {\n     let a = 1;\n+    let b = a;",
                    "url": url, "author": user("ken")}
            notes = [note] + [{**note, "body": body, "bodyText": body, "url": at, "author": user(who)}
                              for who, body, at in replies]
            thread = {"isResolved": False, "path": "src/main.rs", "line": 7,
                      "comments": {"totalCount": len(notes), "nodes": notes}}
            self.details[f"PR_{n}"]["reviewThreads"] = {
                "totalCount": count, "nodes": [thread] * count}
        self.change(n)

    def answer(self, body, headers):
        query, v = body["query"], body["variables"]
        name = re.match(r"query (\w+)", query)[1]
        self.calls.append((time.time(), name, headers.get("Authorization")))
        if self.mode == "limited":
            return 403, {"Retry-After": "2"}, {"message": "You have exceeded a secondary rate limit"}
        if self.mode == "expired":
            return 401, {}, {"message": "Bad credentials"}
        if self.mode == "broken":
            return 502, {}, {}
        for needed in re.findall(r"\$(\w+): [^,)]*!", query):
            if v.get(needed) is None:
                why = f"Variable ${needed} was provided invalid value"
                return 200, {}, {"errors": [{"message": why}]}
        cost = 1
        page = lambda state: {
            "pageInfo": {"hasNextPage": False, "endCursor": None},
            "nodes": [p for p in self.prs.values() if p["state"] == state][:v.get("first", 100)]}
        nodes = lambda table: [table.get(i) for i in v["ids"]]
        if name == "Organizations":
            data = {"viewer": {**user("you"), "organizations": {
                "nodes": [{"login": o} for o in self.organizations]}}}
        elif name == "List":
            ours = {"issueCount": 12} if re.search(r" org:\S", v["ours"]) else None
            assert v["limited"] == bool(ours)
            data = {"viewer": user("you"), "open": page("OPEN"), "merged": page("MERGED"),
                    "month": {"issueCount": self.month}}
            if v["limited"]:
                data["ours"] = ours
        elif name == "Probe":
            data = {"nodes": nodes(self.prs)}
        elif name == "Detail":
            cost = max(1, round(len(v["ids"]) * (8 + v["threads"]) / 100))
            data = {"nodes": nodes(self.details)}
        elif name == "Checks":
            data = {"nodes": [{"id": i, "statusCheckRollup": {"contexts": {"nodes": [
                {"__typename": "CheckRun", "name": "unit-test", "conclusion": "FAILURE",
                 "detailsUrl": None}]}}} for i in v["ids"]]}
        elif name == "Others":
            repo = f"{v['owner']}/{v['name']}"
            data = {"viewer": user("you"), "repository": None if repo == self.hidden else {"pullRequests": {
                "pageInfo": {"hasNextPage": False, "endCursor": None},
                "nodes": [{**p, "author": user("you")} for p in self.prs.values()
                          if p["repository"]["nameWithOwner"] == repo] + self.others}}}
        else:
            raise ValueError(name)
        self.points += cost
        data["rateLimit"] = {"cost": cost, "limit": 5000, "remaining": 5000 - self.points,
                             "resetAt": iso(time.time() + 3600)}
        return 200, {}, {"data": data}

    def count(self, name=None):
        return sum(1 for c in self.calls if name in (None, c[1]))
