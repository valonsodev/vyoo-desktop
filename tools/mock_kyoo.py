#!/usr/bin/env python3
"""A small stand-in for a Kyoo server, for developing the client without a real instance.

It serves a fixed library: two movies and a serie with two seasons. Every video is the same
local file, and every image comes from a directory of JPEGs (poster*.jpg, thumb*.jpg).

    python3 tools/mock_kyoo.py --video ../../videox/fixtures/main10.mkv --images DIR [--port 8901]

Sign in with any username and the password "kyoo", or with the device code flow: the code is
approved automatically after two polls. Requests to /api and /video without the session token
get 401, as behind the real gateway. Progress posts are printed.
"""

import argparse
import json
import os
import re
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

TOKEN = "mock-session-token"
ARGS = None
POLLS = {}

TS = "2026-01-01T00:00:00Z"


def image(kind, n):
    return {"id": f"{kind}{n}", "source": "", "blurhash": ""}


def video_ref(slug):
    return {"id": f"vid-{slug}", "slug": slug, "path": f"/media/{slug}.mkv", "rendering": "x",
            "part": None, "version": 1}


def entry(slug, name, kind="episode", season=None, ep=None, img=1, percent=0, time=0, show=None):
    e = {
        "kind": kind, "id": f"entry-{slug}", "slug": slug, "name": name,
        "description": f"The description of {name}. " * 3,
        "airDate": "2024-05-01", "runtime": 24, "thumbnail": image("thumb", img),
        "content": "story", "order": ep or 1, "externalId": {},
        "createdAt": TS, "updatedAt": TS,
        "videos": [video_ref(slug)],
        "progress": {"percent": percent, "time": time, "playedDate": None, "videoId": None},
    }
    if kind == "episode":
        e["seasonNumber"] = season
        e["episodeNumber"] = ep
    if show:
        e["show"] = show
    return e


def show(kind, slug, name, img, **extra):
    s = {
        "kind": kind, "id": f"id-{slug}", "slug": slug, "name": name,
        "description": f"{name} is a show used to test the client. " * 4,
        "tagline": "A tagline that sets the mood" if kind == "movie" else None,
        "aliases": [], "tags": [], "genres": ["Animation", "Drama", "Fantasy"],
        "rating": {}, "status": "finished", "runtime": 104 if kind == "movie" else 24,
        "airDate": "2021-03-04", "startAir": "2019-01-10", "endAir": "2021-06-02",
        "poster": image("poster", img), "thumbnail": image("thumb", img),
        "banner": None, "logo": None, "original": {"language": "ja", "name": None, "latinName": None,
                                                    "poster": None, "thumbnail": None, "banner": None, "logo": None},
        "isAvailable": True, "watchStatus": None, "createdAt": TS, "updatedAt": TS,
        "entriesCount": 4, "availableCount": 4,
    }
    s.update(extra)
    return s


SERIE = show("serie", "lantern-coast", "Lantern Coast", 3)
EPISODES = {
    1: [entry("lantern-coast-s1e1", "Arrival", season=1, ep=1, img=4, percent=100, time=6),
        entry("lantern-coast-s1e2", "The Long Tide", season=1, ep=2, img=5, percent=40, time=2),
        entry("lantern-coast-s1e3", "Signal Fires", season=1, ep=3, img=6)],
    2: [entry("lantern-coast-s2e1", "Return", season=2, ep=1, img=7),
        entry("lantern-coast-s2e2", "Undertow", season=2, ep=2, img=8)],
}
SEASONS = [
    {"id": "season-1", "slug": "lantern-coast-s1", "seasonNumber": 1, "name": None,
     "entriesCount": 3, "availableCount": 3},
    {"id": "season-2", "slug": "lantern-coast-s2", "seasonNumber": 2, "name": "The Return",
     "entriesCount": 2, "availableCount": 2},
]
ALL_EPISODES = [e for s in sorted(EPISODES) for e in EPISODES[s]]
EPISODES[1][1]["progress"]["playedDate"] = TS
EPISODES[2][0]["progress"].update(percent=100, playedDate="2026-01-02T00:00:00Z")
SERIE["firstEntry"] = ALL_EPISODES[0]
SERIE["nextEntry"] = ALL_EPISODES[1]

MOVIES = [
    show("movie", "paper-moon-garden", "Paper Moon Garden", 1,
         videos=[video_ref("paper-moon-garden")], watchStatus={"status": "watching", "percent": 30}),
    show("movie", "glass-orchard", "The Glass Orchard", 2, videos=[video_ref("glass-orchard")],
         watchStatus={"status": "completed", "percent": 100}),
]
SHOWS = MOVIES + [SERIE] + [show("movie", f"filler-{i}", f"Filler Title {i}", (i % 8) + 1,
                                  videos=[video_ref(f"filler-{i}")]) for i in range(1, 15)]


def movie_entry(m):
    return entry(m["slug"], m["name"], kind="movie", img=int(m["poster"]["id"][-1]))


def find_video(slug):
    """The entry, show and neighbours of a video slug."""
    for i, e in enumerate(ALL_EPISODES):
        if e["slug"] == slug:
            prev = ALL_EPISODES[i - 1] if i > 0 else None
            nxt = ALL_EPISODES[i + 1] if i + 1 < len(ALL_EPISODES) else None
            return e, SERIE, prev, nxt
    for s in SHOWS:
        if s["slug"] == slug and s["kind"] == "movie":
            return movie_entry(s), s, None, None
    return None


def page(items, path, limit=50, after=0):
    chunk = items[after:after + limit]
    nxt = None
    if after + limit < len(items):
        nxt = f"http://{ARGS.host}:{ARGS.port}{path}{'&' if '?' in path else '?'}after={after + limit}"
    return {"items": chunk, "this": path, "next": nxt}


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        if ARGS.verbose:
            sys.stderr.write("%s\n" % (fmt % args))

    def send_json(self, status, body):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def error(self, status, message):
        self.send_json(status, {"status": status, "message": message, "details": None})

    def authed(self):
        return self.headers.get("Authorization") == f"Bearer {TOKEN}"

    def body(self):
        n = int(self.headers.get("Content-Length") or 0)
        return json.loads(self.rfile.read(n) or b"null")

    def redirect(self, location):
        self.send_response(302)
        self.send_header("Location", location)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def serve_file(self, path, content_type):
        size = os.path.getsize(path)
        start, end = 0, size - 1
        rng = self.headers.get("Range")
        status = 200
        if rng:
            m = re.match(r"bytes=(\d*)-(\d*)", rng)
            if m:
                if m.group(1):
                    start = int(m.group(1))
                    if m.group(2):
                        end = min(int(m.group(2)), size - 1)
                else:
                    start = size - int(m.group(2))
                status = 206
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Length", str(end - start + 1))
        if status == 206:
            self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
        self.end_headers()
        if self.command == "HEAD":
            return
        with open(path, "rb") as f:
            f.seek(start)
            left = end - start + 1
            try:
                while left > 0:
                    chunk = f.read(min(left, 1 << 16))
                    if not chunk:
                        break
                    self.wfile.write(chunk)
                    left -= len(chunk)
            except (BrokenPipeError, ConnectionResetError):
                pass

    def do_HEAD(self):
        self.do_GET()

    def do_GET(self):
        url = urlparse(self.path)
        path, q = url.path, parse_qs(url.query)
        after = int(q.get("after", ["0"])[0])
        limit = int(q.get("limit", ["50"])[0])

        if path == "/auth/info":
            return self.send_json(200, {"publicUrl": f"http://{ARGS.host}:{ARGS.port}",
                                        "allowRegister": False, "allowGuests": False,
                                        "guestClaims": None,
                                        "oidc": {"mock": {"name": "Mock SSO", "logo": ""}}})
        if not self.authed():
            return self.error(401, "Guests not allowed.")
        if path == "/auth/users/me":
            return self.send_json(200, {"id": "u1", "username": "tester", "claims": {}})
        if path == "/api/profiles/me/nextup":
            items = [dict(ALL_EPISODES[1], show=SERIE), dict(movie_entry(MOVIES[0]), show=MOVIES[0])]
            return self.send_json(200, page(items, self.path, limit))
        if path == "/api/news":
            items = [dict(e, show=SERIE) for e in reversed(ALL_EPISODES)]
            return self.send_json(200, page(items, self.path, limit))
        if path == "/api/shows":
            items = list(SHOWS)
            query = q.get("query", [""])[0].lower()
            if query:
                items = [s for s in items if query in s["name"].lower()]
            sort = q.get("sort", ["slug"])[0]
            key = sort.lstrip("-")
            if key in ("name", "slug"):
                items.sort(key=lambda s: s[key].lower(), reverse=sort.startswith("-"))
            base = re.sub(r"[&?]after=\d+", "", self.path)
            return self.send_json(200, page(items, base, limit, after))
        m = re.fullmatch(r"/api/(movies|series|collections)/([^/]+)", path)
        if m:
            for s in SHOWS:
                if s["slug"] == m.group(2):
                    return self.send_json(200, s)
            return self.error(404, "Not found")
        m = re.fullmatch(r"/api/series/([^/]+)/seasons", path)
        if m:
            return self.send_json(200, page(SEASONS, self.path, limit))
        m = re.fullmatch(r"/api/series/([^/]+)/entries", path)
        if m:
            f = q.get("filter", [""])[0]
            sm = re.search(r"seasonNumber eq (\d+)", f)
            items = EPISODES.get(int(sm.group(1)), []) if sm else ALL_EPISODES
            if q.get("sort") == ["-playedDate"]:
                items = sorted(items, key=lambda e: e["progress"]["playedDate"] or "", reverse=True)
            return self.send_json(200, page(items, self.path, limit))
        if path == "/api/series/lantern-coast/videos":
            return self.send_json(200, page([e["videos"][0] for e in ALL_EPISODES], self.path, limit))
        if path == "/api/videos":
            query = q.get("query", [""])[0].lower()
            videos = [e["videos"][0] for e in ALL_EPISODES if query in e["videos"][0]["path"].lower()]
            return self.send_json(200, page(videos, self.path, limit))
        if path == "/scanner/series":
            match = {
                "id": "123", "name": "Lantern Coast", "startAir": "2019-01-10",
                "externalId": {"themoviedb": [{"dataId": "123"}]},
            }
            return self.send_json(200, page([match], self.path, limit))
        m = re.fullmatch(r"/api/images/([a-z]+)(\d+)", path)
        if m:
            file = os.path.join(ARGS.images, f"{m.group(1)}{m.group(2)}.jpg")
            if not os.path.exists(file):
                return self.error(404, "Image not found")
            return self.serve_file(file, "image/jpeg")
        m = re.fullmatch(r"/api/videos/([^/]+)", path)
        if m:
            found = find_video(m.group(1).removeprefix("vid-"))
            if not found:
                return self.error(404, "Not found")
            e, s, prev, nxt = found
            return self.send_json(200, {
                "id": f"vid-{e['slug']}", "path": f"/media/{e['slug']}.mkv", "slugs": [e["slug"]],
                "progress": e["progress"], "entries": [e],
                "previous": {"video": prev["slug"], "entry": prev} if prev else None,
                "next": {"video": nxt["slug"], "entry": nxt} if nxt else None,
                "show": s,
            })
        m = re.fullmatch(r"/api/videos/([^/]+)/info", path)
        if m:
            return self.redirect(f"/video/{m.group(1)}/info")
        m = re.fullmatch(r"/video/([^/]+)/info", path)
        if m:
            return self.send_json(200, {
                "sha": "0", "path": "/media/x.mkv", "extension": "mkv", "duration": 6.0,
                "videos": [], "audios": [],
                "subtitles": [{"index": None, "title": "Commentary", "language": "en", "codec": "ass",
                               "extension": "ass", "isDefault": False, "isForced": False,
                               "isHearingImpaired": False, "isExternal": True, "path": "x",
                               "link": f"/video/{m.group(1)}/subtitle/ext-0.ass"}],
                "fonts": [],
                "chapters": [{"startTime": 0, "endTime": 3, "name": "Opening", "type": "intro"},
                             {"startTime": 3, "endTime": 6, "name": "Story", "type": "content"}],
            })
        m = re.fullmatch(r"/video/([^/]+)/subtitle/.*", path)
        if m and ARGS.subtitle:
            return self.serve_file(ARGS.subtitle, "text/x-ssa")
        m = re.fullmatch(r"/api/videos/([^/]+)/direct", path)
        if m:
            return self.redirect(f"/video/{m.group(1)}/direct/video.mkv?{url.query}")
        if re.fullmatch(r"/video/([^/]+)/direct/.*", path):
            return self.serve_file(ARGS.video, "video/x-matroska")
        return self.error(404, f"No mock for {path}")

    def do_POST(self):
        url = urlparse(self.path)
        if url.path == "/auth/sessions":
            body = self.body() or {}
            if body.get("password") != "kyoo":
                return self.error(403, "Invalid password")
            return self.send_json(201, {"id": "s1", "token": TOKEN})
        if url.path == "/auth/device":
            return self.send_json(201, {"deviceCode": "dev-secret", "userCode": "MOCKCODE",
                                        "expiresIn": 600, "interval": 2})
        if not self.authed():
            return self.error(401, "Guests not allowed.")
        if url.path == "/api/profiles/me/history":
            print("progress:", json.dumps(self.body()), flush=True)
            return self.send_json(201, {"status": 201, "inserted": 1})
        m = re.fullmatch(r"/api/(?:movies|series)/([^/]+)/watchstatus", url.path)
        if m:
            title = next((s for s in SHOWS if s["slug"] == m.group(1)), None)
            if title is None:
                return self.error(404, "Not found")
            value = (self.body() or {}).get("status")
            if value not in ("planned", "watching", "completed", "rewatching", "dropped"):
                return self.error(422, "Invalid watch status")
            title["watchStatus"] = {"status": value, "percent": 0}
            return self.send_json(200, title["watchStatus"])
        if url.path == "/scanner/series/lantern-coast/refresh":
            return self.send_json(201, {"status": "queued"})
        if url.path == "/scanner/series/lantern-coast/remap":
            body = self.body() or {}
            if body.get("externalId") != {"themoviedb": "123"} or body.get("videos") != []:
                return self.error(422, "Invalid metadata selection")
            return self.send_json(201, {"status": "queued"})
        return self.error(404, f"No mock for {url.path}")

    def do_PUT(self):
        if not self.authed():
            return self.error(401, "Guests not allowed.")
        if self.path == "/api/videos/link":
            data = self.body()
            if data != [{"id": "vid-lantern-coast-s1e2", "for": [{"slug": "lantern-coast-s1e1"}]}]:
                return self.error(422, "Invalid test mapping")
            return self.send_json(201, data)
        return self.error(404, f"No mock for {self.path}")

    def do_DELETE(self):
        url = urlparse(self.path)
        if url.path == "/auth/device":
            code = (self.body() or {}).get("deviceCode")
            POLLS[code] = POLLS.get(code, 0) + 1
            if POLLS[code] < 3:
                return self.error(428, "Login not yet approved")
            return self.send_json(201, {"id": "s2", "token": TOKEN})
        if url.path == "/auth/sessions/current":
            return self.send_json(200, {})
        if not self.authed():
            return self.error(401, "Guests not allowed.")
        m = re.fullmatch(r"/api/(?:movies|series)/([^/]+)/watchstatus", url.path)
        if m:
            title = next((s for s in SHOWS if s["slug"] == m.group(1)), None)
            if title is None:
                return self.error(404, "Not found")
            title["watchStatus"] = None
            return self.send_json(200, {})
        return self.error(404, f"No mock for {url.path}")


def main():
    global ARGS
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--video", required=True)
    p.add_argument("--images", required=True)
    p.add_argument("--subtitle")
    p.add_argument("--host", default="127.0.0.1")
    p.add_argument("--port", type=int, default=8901)
    p.add_argument("--verbose", action="store_true")
    ARGS = p.parse_args()
    print(f"mock Kyoo on http://{ARGS.host}:{ARGS.port}", flush=True)
    ThreadingHTTPServer((ARGS.host, ARGS.port), Handler).serve_forever()


if __name__ == "__main__":
    main()
