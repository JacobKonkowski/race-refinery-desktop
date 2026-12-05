"""Generate a prototype Race Refinery voice pack from a Kokoro stock voice.

Usage:  uv run generate.py --voice am_michael
        uv run generate.py --voice am_michael --missing

Reads every key in crates/race-refinery-audio/src/phrases.txt, synthesizes it with
Kokoro (CPU), cleans each take the way Voice Studio does, checks it, and writes a
complete pack to out/proto-kokoro-<voice>/. With --missing it only adds the keys the
existing pack has no clip for, and changes nothing else. See README.md.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import sys
import time
import warnings
from dataclasses import dataclass
from pathlib import Path

from common import BUNDLED, HERE, OUT, PHRASES, Phrase, guard_reviewed_pack, read_registry

# Keep every model download inside this folder, even if HF_HOME is already set.
os.environ["HF_HOME"] = str(HERE / ".cache" / "huggingface")
os.environ.setdefault("HF_HUB_DISABLE_TELEMETRY", "1")
warnings.filterwarnings("ignore")

import numpy as np  # noqa: E402
import soundfile as sf  # noqa: E402
from scipy.signal import resample_poly  # noqa: E402

KOKORO_RATE = 24_000
PACK_RATE = 22_050  # 24000 * 147 / 160
LEAD_S = 0.040
TAIL_S = 0.090
FADE_S = 0.005
TARGET_DBFS = -18.0
PEAK_CEILING_DBFS = -1.0
FRAME_S = 0.010
VOICED_REL_DB = -35.0  # a frame is voiced if within 35 dB of the loudest frame
MIN_PEAK_DBFS = -45.0  # below this the take counts as silent
MIN_DURATION_S = 0.15
MAX_REF_RATIO = 2.0
MAX_ATTEMPTS = 3  # generations per take before giving up
# Kokoro's timing does not depend on the seed, so a retry also speaks a little faster.
RETRY_SPEED_STEP = 0.1
MULTI_TAKE_SECTIONS = {"engineer numbers", "engineer glue"}
SEEDS = (1, 2, 3)
# The "{n}-" after "{key}." in a spare take's file name.
TAKE_N_RE = re.compile(r"^(?P<n>\d+)-(plain|stop)-seed\d+-x[\d.]+\.wav$")


@dataclass
class Take:
    audio: np.ndarray  # cleaned, PACK_RATE, float32
    text: str
    seed: int
    speed: float = 1.0

    @property
    def duration(self) -> float:
        return len(self.audio) / PACK_RATE


def reference_duration(key: str) -> float | None:
    path = BUNDLED / f"{key}.wav"
    if not path.exists():
        return None
    info = sf.info(str(path))
    return info.frames / info.samplerate


def db(x: float) -> float:
    return 20.0 * np.log10(max(x, 1e-10))


def frame_rms(audio: np.ndarray, rate: int) -> np.ndarray:
    n = max(1, int(rate * FRAME_S))
    count = len(audio) // n
    if count == 0:
        return np.array([np.sqrt(np.mean(audio**2))]) if len(audio) else np.zeros(1)
    frames = audio[: count * n].reshape(count, n)
    return np.sqrt(np.mean(frames**2, axis=1))


def clean(raw: np.ndarray) -> np.ndarray | None:
    """Resample, trim, normalize and fade. None if no speech is found."""
    audio = resample_poly(raw.astype(np.float64), 147, 160)
    rms = frame_rms(audio, PACK_RATE)
    loudest = rms.max()
    if loudest <= 0:
        return None
    voiced = np.where(20 * np.log10(np.maximum(rms, 1e-10) / loudest) > VOICED_REL_DB)[0]
    if len(voiced) == 0:
        return None
    n = int(PACK_RATE * FRAME_S)
    start = max(0, voiced[0] * n - int(PACK_RATE * LEAD_S))
    end = min(len(audio), (voiced[-1] + 1) * n + int(PACK_RATE * TAIL_S))
    audio = audio[start:end]

    voiced_rms = np.sqrt(np.mean(rms[voiced] ** 2))
    gain = 10 ** ((TARGET_DBFS - db(voiced_rms)) / 20)
    peak = np.max(np.abs(audio)) * gain
    ceiling = 10 ** (PEAK_CEILING_DBFS / 20)
    if peak > ceiling:
        gain *= ceiling / peak
    audio = audio * gain

    fade = min(int(PACK_RATE * FADE_S), len(audio) // 2)
    if fade > 0:
        ramp = np.linspace(0.0, 1.0, fade)
        audio[:fade] *= ramp
        audio[-fade:] *= ramp[::-1]
    return audio.astype(np.float32)


def check(raw: np.ndarray, take: np.ndarray | None, ref: float | None) -> str | None:
    """Return why a take is rejected, or None if it passes."""
    if take is None or len(raw) == 0 or db(float(np.max(np.abs(raw)))) < MIN_PEAK_DBFS:
        return "silent"
    if np.count_nonzero(np.abs(raw) >= 0.999) >= 3:
        return "clipped"
    duration = len(take) / PACK_RATE
    if duration < MIN_DURATION_S:
        return f"too short ({duration:.2f} s)"
    if ref is not None and duration > MAX_REF_RATIO * ref:
        return f"too long ({duration:.2f} s vs {ref:.2f} s bundled)"
    return None


class Synth:
    def __init__(self, voice: str):
        import torch
        from kokoro import KPipeline

        self.torch = torch
        self.voice = voice
        lang = voice[0]  # 'a' American, 'b' British
        self.pipe = KPipeline(lang_code=lang, repo_id="hexgrad/Kokoro-82M")
        self.calls = 0

    def say(self, text: str, seed: int, speed: float = 1.0) -> np.ndarray:
        self.calls += 1
        self.torch.manual_seed(seed)
        parts = [r.audio.numpy() for r in self.pipe(text, voice=self.voice, speed=speed) if r.audio is not None]
        return np.concatenate(parts) if parts else np.zeros(0, dtype=np.float32)


def generate_take(synth: Synth, phrase: Phrase, text: str, seed: int, ref: float | None,
                  rejects: list[str]) -> Take | None:
    """Generate one take, regenerating with a new seed up to MAX_ATTEMPTS times."""
    for attempt in range(MAX_ATTEMPTS):
        s = seed + attempt * 100
        speed = round(1.0 + attempt * RETRY_SPEED_STEP, 2)
        raw = synth.say(text, s, speed)
        take = clean(raw)
        reason = check(raw, take, ref)
        if reason is None:
            return Take(take, text, s, speed)
        msg = f"rejected {phrase.key} ({text!r}, seed {s}, speed {speed}): {reason}"
        rejects.append(msg)
        print(msg)
    return None


def write_wav(path: Path, audio: np.ndarray) -> None:
    sf.write(str(path), audio, PACK_RATE, subtype="PCM_16")


def generate_takes(synth: Synth, phrase: Phrase, ref: float | None,
                   rejects: list[str]) -> list[Take]:
    """Three seeds of the prompt, and three more with a full stop when it has none,
    sorted nearest the reference length first (the median when there is none)."""
    texts = [phrase.prompt]
    if not phrase.prompt.endswith("."):
        texts.append(phrase.prompt + ".")
    takes = []
    for text in texts:
        for seed in SEEDS:
            take = generate_take(synth, phrase, text, seed, ref, rejects)
            if take:
                takes.append(take)
    if takes:
        target = ref if ref is not None else float(np.median([t.duration for t in takes]))
        takes.sort(key=lambda t: abs(t.duration - target))
    return takes


def take_name(key: str, n: int, take: Take) -> str:
    stop = "stop" if take.text.endswith(".") else "plain"
    return f"{key}.{n}-{stop}-seed{take.seed}-x{take.speed}.wav"


def chosen_entry(phrase: Phrase, take: Take) -> dict:
    return {
        "text": take.text,
        "prompt": "stop" if take.text != phrase.prompt else "plain",
        "seed": take.seed,
        "speed": take.speed,
    }


def read_json_object(path: Path) -> dict:
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data, dict):
        raise ValueError(f"{path}: expected a JSON object")
    return data


def add_missing(voice: str, pack_id: str, pack: Path, phrases: list[Phrase]) -> int:
    """Generate only the keys with no {key}.wav in an existing pack. Writes those clips and
    their spare takes, and adds them to manifest.json and to "chosen" in takes/summary.json;
    deletes and rewrites nothing else."""
    if not pack.is_dir():
        print(f"{pack_id}: no such pack in {OUT}; --missing only adds to an existing pack")
        return 1
    missing = [p for p in phrases if not (pack / f"{p.key}.wav").exists()]
    if not missing:
        print(f"{pack_id}: nothing missing, all {len(phrases)} keys have a clip")
        return 0
    manifest_path = pack / "manifest.json"
    takes_dir = pack / "takes"
    summary_path = takes_dir / "summary.json"
    try:
        manifest = read_json_object(manifest_path) if manifest_path.exists() else {}
        summary = read_json_object(summary_path) if summary_path.exists() else {}
    except (OSError, ValueError) as e:
        print(f"{pack_id}: {e}; nothing written")
        return 1
    print(f"{pack_id}: generating {len(missing)} missing key(s): "
          f"{', '.join(p.key for p in missing)}")
    takes_dir.mkdir(exist_ok=True)
    synth = Synth(voice)
    rejects: list[str] = []
    failed: list[str] = []
    chosen: dict[str, dict] = {}
    for phrase in missing:
        takes = generate_takes(synth, phrase, reference_duration(phrase.key), rejects)
        if not takes:
            failed.append(phrase.key)
            continue
        best, spare = takes[0], takes[1:]
        # Number after any takes already there, so none is overwritten.
        used = [int(m["n"]) for f in takes_dir.glob(f"{phrase.key}.*.wav")
                if (m := TAKE_N_RE.match(f.name[len(phrase.key) + 1:]))]
        first = max(used, default=0) + 1
        for n, t in enumerate(spare, start=first):
            write_wav(takes_dir / take_name(phrase.key, n, t), t.audio)
        write_wav(pack / f"{phrase.key}.wav", best.audio)
        manifest[phrase.key] = f"{phrase.key}.wav"
        chosen[phrase.key] = chosen_entry(phrase, best)

    if chosen:
        manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        merged = summary.get("chosen")
        summary["chosen"] = {**(merged if isinstance(merged, dict) else {}), **chosen}
        summary_path.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    print(f"{pack_id}: added {len(chosen)}/{len(missing)} clips, {len(rejects)} rejected")
    if failed:
        print(f"FAILED keys: {', '.join(failed)}")
        return 1
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--voice", required=True, help="Kokoro voice name, e.g. am_michael")
    parser.add_argument("--force", action="store_true",
                        help="delete the pack even if out/review.json has review work for it")
    parser.add_argument("--missing", action="store_true",
                        help="only add the keys the existing pack has no clip for")
    args = parser.parse_args()
    voice = args.voice
    if args.missing and args.force:
        parser.error("--missing deletes nothing, so --force does not apply")

    phrases = read_registry(PHRASES)
    pack_id = f"proto-kokoro-{voice.replace('_', '-')}"
    pack = OUT / pack_id
    if args.missing:
        return add_missing(voice, pack_id, pack, phrases)
    if pack.exists():
        if not guard_reviewed_pack(OUT, pack_id, args.force):
            return 1
        shutil.rmtree(pack)
    takes_dir = pack / "takes"
    takes_dir.mkdir(parents=True)

    print(f"{pack_id}: {len(phrases)} keys")
    synth = Synth(voice)
    rejects: list[str] = []
    failed: list[str] = []
    manifest: dict[str, str] = {}
    chosen: dict[str, dict] = {}
    started = time.perf_counter()

    for phrase in phrases:
        ref = reference_duration(phrase.key)
        if phrase.section in MULTI_TAKE_SECTIONS:
            takes = generate_takes(synth, phrase, ref, rejects)
            if not takes:
                failed.append(phrase.key)
                continue
            best, spare = takes[0], takes[1:]
            for i, t in enumerate(spare, start=1):
                write_wav(takes_dir / take_name(phrase.key, i, t), t.audio)
        else:
            best = generate_take(synth, phrase, phrase.prompt, SEEDS[0], ref, rejects)
            if best is None:
                failed.append(phrase.key)
                continue
        write_wav(pack / f"{phrase.key}.wav", best.audio)
        manifest[phrase.key] = f"{phrase.key}.wav"
        chosen[phrase.key] = chosen_entry(phrase, best)

    elapsed = time.perf_counter() - started
    generated = synth.calls
    (pack / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    meta = {
        "name": f"Prototype: Kokoro {voice}",
        "author": "generated",
        "language": "en",
        "license": "Apache-2.0",
        "formatVersion": 1,
    }
    (pack / "meta.json").write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
    summary = {
        "voice": voice,
        "keys": len(phrases),
        "written": len(manifest),
        "failed": failed,
        "rejected": rejects,
        "synthesisCalls": generated,
        "seconds": round(elapsed, 1),
        "secondsPerCall": round(elapsed / max(generated, 1), 3),
        "chosen": chosen,
    }
    (takes_dir / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    print(f"{pack_id}: wrote {len(manifest)}/{len(phrases)} clips, {generated} syntheses in "
          f"{elapsed:.0f} s ({summary['secondsPerCall']} s each), {len(rejects)} rejected")
    if failed:
        print(f"FAILED keys: {', '.join(failed)}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
