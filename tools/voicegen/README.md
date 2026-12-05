# voicegen: prototype voice packs

A dev-time script that builds complete Race Refinery voice packs from the stock voices of
[Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M), an openly licensed text-to-speech
model. The packs are for listening tests only: nothing here ships with the app, and the app
itself never synthesizes speech.

## Setup

Needs [uv](https://docs.astral.sh/uv/) and Python 3.11. Everything is installed inside this
folder:

```powershell
cd tools/voicegen
uv venv --python 3.11
uv sync
```

The first run downloads the Kokoro weights and the chosen voice (about 330 MB) from Hugging
Face into `.cache/`; the script always points `HF_HOME` there, even if it is already set
elsewhere. The Python packages (PyTorch for the CPU, Kokoro, spaCy and its small
English model) take about 1.1 GB in `.venv/`. No GPU and no system install of espeak-ng are
needed: the `espeakng-loader` package ships its own copy.

## Run

```powershell
uv run generate.py --voice am_michael
```

Any Kokoro voice name works. The first letter picks the accent: `a` American, `b` British.
Voices tried so far: `am_michael`, `am_fenrir`, `am_puck`, `bm_george`, `af_heart`. A run takes
a minute or two on the CPU.

The script:

1. Reads every key in `crates/race-refinery-audio/src/phrases.txt`, so the pack is complete.
2. Generates one take per phrase. For numbers and glue words (`[engineer numbers]`,
   `[engineer glue]`) it generates three seeds with the plain prompt and three with a full
   stop added ("Seven."), and keeps the take whose length is closest to the same clip in the
   bundled pack. The others go to `takes/`.
3. Cleans each take the way Voice Studio does: 22,050 Hz mono, 40 ms lead-in and 90 ms tail,
   voiced level near -18 dBFS with peaks under -1 dBFS, 5 ms fades, 16-bit PCM.
4. Rejects a take that is silent, clipped, shorter than 0.15 s, or more than twice as long as
   the bundled clip, and tries again (up to three times). Kokoro's timing does not change with
   the seed, so each retry also speaks 10% faster. Each rejected take prints one line.

Output goes to `out/proto-kokoro-<voice>/` (for example `out/proto-kokoro-am-michael/`):

```text
proto-kokoro-am-michael/
  meta.json        name "Prototype: Kokoro am_michael", license Apache-2.0
  manifest.json
  {key}.wav        one per phrase
  takes/           unused takes ({key}.{n}-{plain|stop}-seed{s}-x{speed}.wav) and summary.json
```

`takes/summary.json` lists rejected takes and timing, and under `chosen` records which take
became each `{key}.wav`: the prompt text, `plain` or `stop` (full stop added), the seed and
the speed.

To swap in another take, copy it over `{key}.wav` in the pack folder. A new run deletes the
pack folder, so any take swapped in by hand is lost.

## Listen

1. In the app: **Settings → Audio coach → Use folder…**, and pick a folder under
   `tools/voicegen/out/`.
2. Open **Voice Studio → Preview** and play the presets (lap time, sector, gap, position,
   fuel, the two-digit numbers) and the **Spotter playlist**.
3. Repeat for each pack, and for the bundled pack to compare.

## License and credit

The Kokoro-82M model and its voices are by hexgrad, released under the Apache License 2.0.
Generated packs are marked `Apache-2.0` in `meta.json`. Kokoro's model card credits CC BY
training audio only for some Japanese and French voices; none of the English voices used here
is among them.

Among Kokoro's dependencies, the `espeakng-loader` package (itself MIT) installs a copy of
espeak-ng 1.52.0 into the local venv. espeak-ng is "GPL version 3 or later" per the espeak-ng
project's README; the wheel itself declares no licence. It is a dev-time tool only: it is not
linked into or bundled with the app, and it does not affect the licence of the generated audio.
