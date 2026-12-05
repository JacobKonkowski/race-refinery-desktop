"""Generate a prototype Race Refinery voice pack from a Kokoro stock voice.

Usage:  uv run generate.py --voice am_michael

Reads every key in crates/race-refinery-audio/src/phrases.txt, synthesizes it with
Kokoro (CPU), cleans each take the way Voice Studio does, checks it, and writes a
complete pack to out/proto-kokoro-<voice>/. See README.md.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import sys
import time
import warnings
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
PHRASES = REPO / "crates" / "race-refinery-audio" / "src" / "phrases.txt"
BUNDLED = REPO / "src-tauri" / "resources" / "audio" / "coach" / "default"
OUT = HERE / "out"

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


@dataclass
class Phrase:
    section: str
    key: str
    prompt: str


@dataclass
class Take:
    audio: np.ndarray  # cleaned, PACK_RATE, float32
    text: str
    seed: int
    speed: float = 1.0

    @property
    def duration(self) -> float:
        return len(self.audio) / PACK_RATE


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


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--voice", required=True, help="Kokoro voice name, e.g. am_michael")
    args = parser.parse_args()
    voice = args.voice

    phrases = read_registry(PHRASES)
    pack_id = f"proto-kokoro-{voice.replace('_', '-')}"
    pack = OUT / pack_id
    if pack.exists():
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
            texts = [phrase.prompt]
            if not phrase.prompt.endswith("."):
                texts.append(phrase.prompt + ".")
            takes = []
            for text in texts:
                for seed in SEEDS:
                    take = generate_take(synth, phrase, text, seed, ref, rejects)
                    if take:
                        takes.append(take)
            if not takes:
                failed.append(phrase.key)
                continue
            target = ref if ref is not None else float(np.median([t.duration for t in takes]))
            takes.sort(key=lambda t: abs(t.duration - target))
            best, spare = takes[0], takes[1:]
            for i, t in enumerate(spare, start=1):
                stop = "stop" if t.text.endswith(".") else "plain"
                write_wav(takes_dir / f"{phrase.key}.{i}-{stop}-seed{t.seed}-x{t.speed}.wav", t.audio)
        else:
            best = generate_take(synth, phrase, phrase.prompt, SEEDS[0], ref, rejects)
            if best is None:
                failed.append(phrase.key)
                continue
        write_wav(pack / f"{phrase.key}.wav", best.audio)
        manifest[phrase.key] = f"{phrase.key}.wav"
        chosen[phrase.key] = {
            "text": best.text,
            "prompt": "stop" if best.text != phrase.prompt else "plain",
            "seed": best.seed,
            "speed": best.speed,
        }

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
