"""Local review page for the generated voice packs.

Usage:  uv run review.py [--port 8765] [--no-open]

Serves review.html on 127.0.0.1: every key in every pack side by side, the spare takes,
number chains played back to back, and verdicts and swapped takes saved to out/review.json.
Standard library only. See README.md.
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import sys
import threading
import webbrowser
from dataclasses import dataclass, field
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import unquote, urlsplit

from common import BUNDLED, HERE, OUT, PHRASES, load_review, read_registry, save_review

PAGE = HERE / "review.html"
BUNDLED_ID = "bundled"
MAX_BODY = 64 * 1024
VERDICTS = {"good", "bad", None}

# Chains of keys as preset_plan in crates/race-refinery-audio/src/preview.rs builds them,
# worked out from the push_* helpers in phrasing.rs. An int is a pause in milliseconds.
CHAINS: list[tuple[str, str, list[str | int]]] = [
    ("lap", "Lap 12, 1:29.452, 0.3 faster",
     ["lap", "n12", 180, "n1", "minute", "n20", "n9", "point", "n5", "n3", "tenths", "faster"]),
    ("sector", "Sector 2, 31.420, 1.24 slower",
     ["sector", "n2", 180, "n30", "n1", "point", "n4", "n1", "point", "n2", "seconds", "slower"]),
    ("gap", "Gap ahead 1.4 s, behind 3.0 s",
     ["gap_ahead", "n1", "point", "n4", "seconds", "gap_behind", "n3", "seconds"]),
    ("position", "Up to P7", ["position_up", "n7"]),
    ("fuel", "Fuel low, 12 L, 5.6 laps",
     ["fuel_low", "fuel", "n12", "liters", "about", "n6", "laps", "of_fuel"]),
    ("incident", "15 incidents, limit 17", ["incident_intro", "n15", "limit", "n17"]),
    ("numbers", "29, then 45", ["n20", "n9", 300, "n40", "n5"]),
    # Not presets: chains that stress the numbers.
    ("lap_oh", "Lap 7, 1:05.3 (with \"oh\")",
     ["lap", "n7", 180, "n1", "oh", "n5", "point", "n3"]),
    ("gap_under_second", "Gap ahead 0.8 s", ["gap_ahead", "n0", "point", "n8", "seconds"]),
    ("count", "Count 1 to 10", [f"n{i}" for i in range(1, 11)]),
]

# {key}.{n}-{plain|stop}-seed{s}-x{speed}.wav, as generate.py names spare takes.
TAKE_RE = re.compile(r"^(?P<key>.+)\.(?P<n>\d+)-(?P<prompt>plain|stop)-seed(?P<seed>\d+)"
                     r"-x(?P<speed>\d+(?:\.\d+)?)\.wav$")


@dataclass
class Pack:
    id: str
    name: str
    dir: Path
    readonly: bool
    clips: dict[str, str]  # key -> file name in dir, from manifest.json
    takes: dict[str, list[dict]] = field(default_factory=dict)  # key -> spare takes
    take_files: dict[str, set[str]] = field(default_factory=dict)  # key -> take file names
    chosen: dict[str, dict] = field(default_factory=dict)


def read_json(path: Path) -> dict:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}
    return data if isinstance(data, dict) else {}


def load_pack(pack_id: str, name: str, folder: Path, readonly: bool, keys: set[str]) -> Pack:
    manifest = read_json(folder / "manifest.json")
    clips = {k: v for k, v in manifest.items()
             if k in keys and isinstance(v, str) and (folder / v).is_file()
             and (folder / v).resolve().parent == folder.resolve()}
    pack = Pack(pack_id, name, folder, readonly, clips)
    takes_dir = folder / "takes"
    if not readonly and takes_dir.is_dir():
        for f in sorted(takes_dir.iterdir(), key=lambda p: p.name):
            m = TAKE_RE.match(f.name)
            if not f.is_file() or not m or m["key"] not in keys:
                continue
            pack.takes.setdefault(m["key"], []).append({
                "file": f.name, "n": int(m["n"]), "prompt": m["prompt"],
                "seed": int(m["seed"]), "speed": float(m["speed"]),
            })
            pack.take_files.setdefault(m["key"], set()).add(f.name)
        for entries in pack.takes.values():
            entries.sort(key=lambda t: t["n"])
        chosen = read_json(takes_dir / "summary.json").get("chosen", {})
        pack.chosen = {k: v for k, v in chosen.items() if k in keys and isinstance(v, dict)}
    meta = read_json(folder / "meta.json")
    if not readonly and isinstance(meta.get("name"), str):
        pack.name = meta["name"]
    return pack


def scan(keys: set[str]) -> list[Pack]:
    packs = [load_pack(BUNDLED_ID, "Bundled (recorded)", BUNDLED, True, keys)]
    if OUT.is_dir():
        for folder in sorted(OUT.iterdir(), key=lambda p: p.name):
            if folder.is_dir() and folder.name != BUNDLED_ID and (folder / "manifest.json").is_file():
                packs.append(load_pack(folder.name, folder.name, folder, False, keys))
    return packs


class App:
    def __init__(self, port: int):
        self.port = port
        self.phrases = read_registry(PHRASES)
        self.keys = {p.key for p in self.phrases}
        self.packs = {p.id: p for p in scan(self.keys)}
        self.review = load_review(OUT)
        self.lock = threading.Lock()
        self.origins = {f"http://127.0.0.1:{port}", f"http://localhost:{port}"}
        self.hosts = {f"127.0.0.1:{port}", f"localhost:{port}"}

    def generated(self) -> list[Pack]:
        return [p for p in self.packs.values() if not p.readonly]

    def state(self) -> dict:
        with self.lock:
            review = json.loads(json.dumps(self.review))
        return {
            "packs": [{
                "id": p.id, "name": p.name, "readonly": p.readonly,
                "keys": sorted(p.clips), "chosen": p.chosen, "takes": p.takes,
            } for p in self.packs.values()],
            "phrases": [{"section": p.section, "key": p.key, "prompt": p.prompt}
                        for p in self.phrases],
            "chains": [{"id": cid, "label": label,
                        "items": [{"pause": i} if isinstance(i, int) else {"key": i} for i in items]}
                       for cid, label, items in CHAINS],
            "review": review,
        }

    def entry(self, pack_id: str) -> dict:
        e = self.review.setdefault(pack_id, {})
        for part in ("verdicts", "chains", "swaps"):
            e.setdefault(part, {})
        return e

    def tidy(self, pack_id: str) -> None:
        e = self.review.get(pack_id, {})
        for part in ("verdicts", "chains", "swaps"):
            if part in e and not e[part]:
                del e[part]
        if pack_id in self.review and not e:
            del self.review[pack_id]

    # --- POST handlers: each returns (status, body) ---

    def set_verdict(self, body: dict) -> tuple[int, dict]:
        pack = self.packs.get(body.get("pack"))
        if pack is None:
            return 404, {"error": "unknown pack"}
        verdict = body.get("verdict")
        if verdict not in VERDICTS:
            return 400, {"error": "verdict must be good, bad or null"}
        note = body.get("note")
        if note is not None and not isinstance(note, str):
            return 400, {"error": "note must be a string"}
        if "chain" in body:
            if body["chain"] not in {c[0] for c in CHAINS}:
                return 404, {"error": "unknown chain"}
            part, name = "chains", body["chain"]
        else:
            if body.get("key") not in self.keys:
                return 404, {"error": "unknown key"}
            part, name = "verdicts", body["key"]
        with self.lock:
            records = self.entry(pack.id)[part]
            old = records.get(name, {})
            record = {"verdict": verdict, "note": old.get("note", "") if note is None else note}
            if record["verdict"] or record["note"]:
                records[name] = record
            else:
                records.pop(name, None)
            self.tidy(pack.id)
            save_review(OUT, self.review)
        return 200, {"ok": True}

    def clip_target(self, body: dict) -> tuple[Pack | None, str | None, tuple[int, dict] | None]:
        pack = self.packs.get(body.get("pack"))
        if pack is None:
            return None, None, (404, {"error": "unknown pack"})
        if pack.readonly:
            return None, None, (403, {"error": "the bundled pack is read-only"})
        key = body.get("key")
        if key not in pack.clips:
            return None, None, (404, {"error": "unknown key"})
        return pack, key, None

    def use_take(self, body: dict) -> tuple[int, dict]:
        pack, key, err = self.clip_target(body)
        if err:
            return err
        take = body.get("take")
        if take not in pack.take_files.get(key, set()):
            return 404, {"error": "unknown take"}
        clip = pack.dir / pack.clips[key]
        original = pack.dir / "takes" / f"{key}.original.wav"
        with self.lock:
            if not original.exists():
                shutil.copyfile(clip, original)
            shutil.copyfile(pack.dir / "takes" / take, clip)
            e = self.entry(pack.id)
            e["swaps"][key] = take
            e["verdicts"].pop(key, None)  # the verdict was for the old audio
            self.tidy(pack.id)
            save_review(OUT, self.review)
        return 200, {"ok": True}

    def restore(self, body: dict) -> tuple[int, dict]:
        pack, key, err = self.clip_target(body)
        if err:
            return err
        original = pack.dir / "takes" / f"{key}.original.wav"
        if not original.is_file():
            return 409, {"error": "nothing to restore"}
        with self.lock:
            shutil.copyfile(original, pack.dir / pack.clips[key])
            original.unlink()
            e = self.entry(pack.id)
            e["swaps"].pop(key, None)
            e["verdicts"].pop(key, None)  # the verdict was for the swapped audio
            self.tidy(pack.id)
            save_review(OUT, self.review)
        return 200, {"ok": True}


class Handler(BaseHTTPRequestHandler):
    app: App
    server_version = "voicegen-review"

    def log_message(self, fmt: str, *args) -> None:
        pass  # quiet; errors still reach the page

    def send(self, status: int, body: bytes, ctype: str, no_store: bool = False) -> None:
        self.send_response(status)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        if no_store:
            self.send_header("Cache-Control", "no-store")
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(body)

    def send_json(self, status: int, data: dict) -> None:
        self.send(status, json.dumps(data).encode("utf-8"), "application/json", no_store=True)

    def not_found(self) -> None:
        self.send_json(404, {"error": "not found"})

    def do_GET(self) -> None:
        parts = [unquote(p) for p in urlsplit(self.path).path.split("/")[1:]]
        app = self.app
        if parts == [""]:
            self.send(200, PAGE.read_bytes(), "text/html; charset=utf-8", no_store=True)
        elif parts == ["api", "state"]:
            self.send_json(200, app.state())
        elif len(parts) == 3 and parts[0] == "audio":
            pack = app.packs.get(parts[1])
            key = parts[2][:-4] if parts[2].endswith(".wav") else None
            if pack is None or key not in pack.clips:
                return self.not_found()
            self.send_wav(pack.dir / pack.clips[key])
        elif len(parts) == 4 and parts[0] == "audio" and parts[2] == "takes":
            pack = app.packs.get(parts[1])
            m = TAKE_RE.match(parts[3])
            if pack is None or not m or parts[3] not in pack.take_files.get(m["key"], set()):
                return self.not_found()
            self.send_wav(pack.dir / "takes" / parts[3])
        else:
            self.not_found()

    def send_wav(self, path: Path) -> None:
        try:
            data = path.read_bytes()
        except OSError:
            return self.not_found()
        self.send(200, data, "audio/wav", no_store=True)

    def do_POST(self) -> None:
        app = self.app
        if self.headers.get("Host") not in app.hosts or self.headers.get("Origin") not in app.origins:
            return self.send_json(403, {"error": "requests only from this page"})
        ctype = (self.headers.get("Content-Type") or "").split(";")[0].strip().lower()
        if ctype != "application/json":
            return self.send_json(415, {"error": "expected application/json"})
        try:
            length = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            length = -1
        if length < 0 or length > MAX_BODY:
            return self.send_json(400, {"error": "bad length"})
        try:
            body = json.loads(self.rfile.read(length) or b"null")
        except json.JSONDecodeError:
            return self.send_json(400, {"error": "bad JSON"})
        if not isinstance(body, dict):
            return self.send_json(400, {"error": "expected a JSON object"})
        # The handlers use these as dict and set keys: a list or object there would raise.
        for name in ("pack", "key", "chain", "take"):
            if name in body and not isinstance(body[name], str):
                return self.send_json(400, {"error": f"{name} must be a string"})
        if body.get("verdict") is not None and not isinstance(body["verdict"], str):
            return self.send_json(400, {"error": "verdict must be a string or null"})
        routes = {"/api/verdict": app.set_verdict, "/api/use-take": app.use_take,
                  "/api/restore": app.restore}
        handler = routes.get(urlsplit(self.path).path)
        if handler is None:
            return self.not_found()
        try:
            status, data = handler(body)
        except OSError as e:
            status, data = 500, {"error": str(e)}
        self.send_json(status, data)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--port", type=int, default=8765, help="port on 127.0.0.1 (default 8765)")
    parser.add_argument("--no-open", action="store_true", help="do not open the browser")
    args = parser.parse_args()

    try:
        app = App(args.port)
    except ValueError as e:
        print(f"{e}\nFix or remove the file, then start again.")
        return 1
    if not app.generated():
        print(f"No packs in {OUT}. Build one first, for example:\n"
              "  uv run generate.py --voice am_michael")
        return 1

    Handler.app = app
    try:
        server = ThreadingHTTPServer(("127.0.0.1", args.port), Handler)
    except OSError as e:
        print(f"Cannot listen on 127.0.0.1:{args.port}: {e}. Try --port.")
        return 1
    url = f"http://127.0.0.1:{args.port}/"
    names = ", ".join(p.id for p in app.packs.values())
    print(f"Reviewing {len(app.packs)} packs ({names}) at {url}  (Ctrl+C to stop)")
    if not args.no_open:
        webbrowser.open(url)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
