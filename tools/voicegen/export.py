"""Copy a reviewed pack from out/ into the app as a built-in voice pack.

Usage:  uv run export.py default | puck | --all

The packs and their names are fixed below. A pack is copied only when every clip and every
review chain is marked good on the review page, and every clip is 22,050 Hz mono 16-bit PCM.
Only {key}.wav files are copied, byte for byte; manifest.json and meta.json are written fresh.
Reads out/ and never changes it. Standard library only. See README.md.
"""

from __future__ import annotations

import argparse
import json
import shutil
import sys
import wave
from pathlib import Path

from common import BUNDLED, CHAINS, OUT, PHRASES, load_review, read_registry

COACH = BUNDLED.parent

# target folder under resources/audio/coach -> (pack id in out/, name shown in the app)
TARGETS: dict[str, tuple[str, str]] = {
    "default": ("proto-kokoro-af-heart", "Heart"),
    "puck": ("proto-kokoro-am-puck", "Puck"),
}

AUTHOR = "Generated with Kokoro-82M (hexgrad)"
LICENSE = "Apache-2.0"
RATE, CHANNELS, SAMPLE_WIDTH = 22050, 1, 2
WRITTEN = {"manifest.json", "meta.json"}


def check_review(review: dict, pack_id: str, keys: list[str]) -> list[str]:
    """Why the pack's review does not allow an export; empty if it does."""
    entry = review.get(pack_id)
    if not isinstance(entry, dict):
        return [f"no review entry for {pack_id} in out/review.json"]
    problems = []
    verdicts = entry.get("verdicts") or {}
    for key in keys:
        verdict = (verdicts.get(key) or {}).get("verdict")
        if verdict != "good":
            problems.append(f"clip {key}: verdict is {verdict or 'missing'}")
    chains = entry.get("chains") or {}
    chain_ids = [c[0] for c in CHAINS]
    for cid in chain_ids:
        verdict = (chains.get(cid) or {}).get("verdict")
        if verdict != "good":
            problems.append(f"chain {cid}: verdict is {verdict or 'missing'}")
    for cid, value in sorted(chains.items()):
        verdict = (value or {}).get("verdict") if isinstance(value, dict) else value
        if cid not in chain_ids and verdict is not None and verdict != "good":
            problems.append(f"chain {cid}: verdict is {verdict}")
    return problems


def check_clip(path: Path) -> str | None:
    """Why the clip cannot be copied, or None."""
    if not path.is_file():
        return f"{path.name}: missing"
    try:
        with wave.open(str(path), "rb") as w:
            fmt = (w.getframerate(), w.getnchannels(), w.getsampwidth(), w.getcomptype())
    except (wave.Error, EOFError, OSError) as e:
        return f"{path.name}: not a readable PCM WAV ({e})"
    if fmt != (RATE, CHANNELS, SAMPLE_WIDTH, "NONE"):
        return (f"{path.name}: {fmt[0]} Hz, {fmt[1]} channel(s), {fmt[2] * 8}-bit; "
                f"expected {RATE} Hz, mono, 16-bit PCM")
    return None


def check_target(target: Path) -> list[str]:
    """Files or folders in the target that export would not replace; empty if none."""
    if not target.exists():
        return []
    if not target.is_dir():
        return [f"{target} is not a folder"]
    return [f"{target.name}/{p.name}: not a clip, manifest.json or meta.json; remove it by hand"
            for p in sorted(target.iterdir(), key=lambda p: p.name)
            if not p.is_file() or not (p.suffix.lower() == ".wav" or p.name in WRITTEN)]


def export_pack(out: Path, target: Path, pack_id: str, name: str, keys: list[str]) -> list[str]:
    """Copy out/<pack_id> into target. Returns the reasons it refused (nothing written then)."""
    source = out / pack_id
    try:
        review = load_review(out)
    except ValueError as e:
        return [str(e)]
    problems = check_review(review, pack_id, keys)
    problems += [p for p in (check_clip(source / f"{k}.wav") for k in keys) if p]
    problems += check_target(target)
    if problems:
        return problems

    target.mkdir(parents=True, exist_ok=True)
    for old in target.iterdir():
        old.unlink()
    for key in keys:
        shutil.copyfile(source / f"{key}.wav", target / f"{key}.wav")
    manifest = {key: f"{key}.wav" for key in sorted(keys)}
    meta = {"name": name, "author": AUTHOR, "language": "en", "license": LICENSE,
            "formatVersion": 1}
    for file, data in (("manifest.json", manifest), ("meta.json", meta)):
        (target / file).write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8",
                                   newline="\n")
    return []


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    group = ap.add_mutually_exclusive_group(required=True)
    group.add_argument("target", nargs="?", choices=sorted(TARGETS))
    group.add_argument("--all", action="store_true", help="export every built-in pack")
    args = ap.parse_args()

    keys = [p.key for p in read_registry(PHRASES)]
    targets = sorted(TARGETS) if args.all else [args.target]
    failed = False
    for t in targets:
        pack_id, name = TARGETS[t]
        problems = export_pack(OUT, COACH / t, pack_id, name, keys)
        if problems:
            failed = True
            print(f"{t}: not exported from {pack_id} ({len(problems)} problem(s)):")
            for p in problems:
                print(f"  {p}")
        else:
            print(f"{t}: exported {len(keys)} clips from {pack_id} as \"{name}\"")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
