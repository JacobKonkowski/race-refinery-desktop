"""Pieces shared by generate.py and review.py: paths, the phrase registry and the review file.

Standard library only, so review.py can start without the audio packages.
"""

from __future__ import annotations

import json
import os
import sys
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
PHRASES = REPO / "crates" / "race-refinery-audio" / "src" / "phrases.txt"
BUNDLED = REPO / "src-tauri" / "resources" / "audio" / "coach" / "default"
OUT = HERE / "out"
REVIEW_FILE = "review.json"


@dataclass
class Phrase:
    section: str
    key: str
    prompt: str


def read_registry(path: Path) -> list[Phrase]:
    phrases: list[Phrase] = []
    section = ""
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("[") and line.endswith("]"):
            section = line[1:-1].strip()
            continue
        key, sep, prompt = line.partition("=")
        if not sep or not key.strip():
            sys.exit(f"phrases.txt: cannot parse line: {raw!r}")
        phrases.append(Phrase(section, key.strip(), prompt.strip()))
    return phrases


def load_review(out: Path) -> dict:
    """The saved review state ({} if there is none). Raises ValueError if it cannot be read."""
    path = out / REVIEW_FILE
    if not path.exists():
        return {}
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as e:
        raise ValueError(f"cannot read {path}: {e}") from e
    if not isinstance(data, dict):
        raise ValueError(f"{path}: expected a JSON object")
    return data


def save_review(out: Path, data: dict) -> None:
    """Write the whole review file to a temporary file, then rename it into place."""
    path = out / REVIEW_FILE
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    os.replace(tmp, path)


def review_work(entry: dict) -> list[str]:
    """What a pack's review entry holds that a new run would lose, one line each."""
    lines = []
    clips = [k for k, v in entry.get("verdicts", {}).items() if v.get("verdict") or v.get("note")]
    chains = [k for k, v in entry.get("chains", {}).items() if v.get("verdict") or v.get("note")]
    swaps = list(entry.get("swaps", {}))
    if clips:
        lines.append(f"{len(clips)} clip verdict(s) or note(s): {', '.join(clips)}")
    if chains:
        lines.append(f"{len(chains)} chain verdict(s) or note(s): {', '.join(chains)}")
    if swaps:
        lines.append(f"{len(swaps)} swapped take(s): {', '.join(swaps)}")
    return lines


def guard_reviewed_pack(out: Path, pack_id: str, force: bool) -> bool:
    """Before a run deletes out/<pack_id>: True if it may go ahead.

    Refuses when review.json holds verdicts, chain verdicts or swaps for the pack, unless
    force is set; with force, that pack's entry is removed from review.json.
    """
    try:
        review = load_review(out)
    except ValueError as e:
        print(f"{e}; not deleting {pack_id}. Fix or remove the file first.")
        return False
    entry = review.get(pack_id)
    lines = review_work(entry) if isinstance(entry, dict) else []
    if not lines:
        return True
    if not force:
        print(f"{pack_id} has review work in {out / REVIEW_FILE} that a new run would lose:")
        for line in lines:
            print(f"  {line}")
        print("Run again with --force to delete the pack and that review work.")
        return False
    del review[pack_id]
    save_review(out, review)
    print(f"--force: removed the review entry for {pack_id}")
    return True
