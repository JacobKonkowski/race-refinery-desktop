# voicegen: generated voice packs

Dev-time scripts that build complete Race Refinery voice packs from the stock voices of
[Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M), an openly licensed text-to-speech
model, review them by ear, and copy the chosen ones into the app. The app's two built-in
voices, Heart (`af_heart`) and Puck (`am_puck`), were made this way. Generated clips reach the
repository only through `export.py`, as finished packs; `out/` is a local, uncommitted
workshop. The app itself never synthesizes speech.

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
   bundled default pack (`src-tauri/resources/audio/coach/default/`, which is now the shipped
   Heart voice). The others go to `takes/`.
3. Cleans each take the way Voice Studio does: 22,050 Hz mono, 40 ms lead-in and 90 ms tail,
   voiced level near -18 dBFS with peaks under -1 dBFS, 5 ms fades, 16-bit PCM.
4. Rejects a take that is silent, clipped, shorter than 0.15 s, or more than twice as long as
   the bundled default clip, and tries again (up to three times). Kokoro's timing does not change with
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

To swap in another take, use the review page below (or copy it over `{key}.wav` by hand). A
new run deletes the pack folder. If `out/review.json` holds verdicts, chain verdicts or swaps
for that pack, the run lists them and stops before deleting anything; `--force` deletes the
pack anyway and removes its entry from `review.json`. A take copied over by hand, outside the
page, is not recorded there and is lost.

### Only what a pack lacks

```powershell
uv run generate.py --voice af_heart --missing
```

Adds to an existing pack only the phrase keys it has no `{key}.wav` for, such as a key newly
added to `phrases.txt`. For each it generates three seeds of the prompt (and three with a full
stop added when the prompt has none), whatever the section, keeps the take nearest the length
of the bundled default clip (or the median when the bundled pack has none), writes the others
to `takes/`, adds the key to `manifest.json` and merges it into `chosen` in
`takes/summary.json`. It deletes nothing and rewrites no existing clip or take, and it leaves
`out/review.json` alone, so review work on the pack stays. The pack folder must exist; with
nothing missing it says so and stops.

## Listen

### Review page

```powershell
uv run review.py
```

This opens a local page (on `127.0.0.1:8765`; `--port` picks another, `--no-open` skips the
browser) with every pack under `out/` side by side, and the app's default built-in pack
first as "Bundled default" (the shipped Heart voice; Puck is not shown). It needs only the
Python standard library.

- **Clips**: one row per key, grouped by section, one column per pack. Click a cell to play it.
  A cell shows its verdict and tags: `stop` (the take chosen had a full stop added), `×1.1`
  (spoken faster after a retry), `swapped` (a spare take is in use). Filter by section, or
  show only rows not yet reviewed or only rows with a bad clip. The line above the grid counts
  good, bad and unreviewed per pack.
- **Takes**: `takes` on a row (or `T`) lists each pack's spare takes. **Use this take** copies
  the take over `{key}.wav`, keeping the first original as `takes/{key}.original.wav`;
  **Restore** puts the original back. Swapping or restoring clears that clip's verdict, since
  it was for the old audio. Spare takes are never deleted or renamed. The bundled pack is
  read-only.
- **Chains**: the Voice Studio presets, two more live lines (a lap against the previous lap,
  and the lap-end fuel status) and three number tests (a lap time with "oh", a gap under a
  second, a count to ten), played back to back with no gap added. The coach's own
  timing may differ, so Voice Studio stays the final check.

Keys: arrow keys move and play, `Space` replays, `G` good, `B` bad, `N` note, `U` clears the
verdict, `T` opens the takes.

Verdicts, notes and swaps are saved to `out/review.json` on every change (not committed, like
the rest of `out/`). Verdicts on bundled clips are allowed and kept there too.

### In the app

For a voice worth keeping, check it where the coach plays it:

1. In the app: **Settings → Audio coach → Use folder…**, and pick a folder under
   `tools/voicegen/out/`.
2. Open **Voice Studio → Preview** and play the presets (lap time, sector, gap, position,
   fuel, the two-digit numbers) and the **Spotter playlist**.
3. Repeat for the built-in packs to compare.

## Export

```powershell
uv run export.py default
uv run export.py puck
uv run export.py --all
```

Copies a reviewed pack from `out/` into the app as a built-in pack. The packs are fixed in
the script: `default` (Heart) comes from `out/proto-kokoro-af-heart/` and `puck` (Puck) from
`out/proto-kokoro-am-puck/`, into `src-tauri/resources/audio/coach/<target>/`.

It refuses, writes nothing and lists every problem unless:

- every phrase key has a clip verdict of good in `out/review.json`;
- all twelve review chains have a verdict of good, and no other chain verdict for the pack is bad;
- every `{key}.wav` exists and is 22,050 Hz, mono, 16-bit PCM;
- the target folder holds only `*.wav`, `manifest.json` and `meta.json` (anything else, such as
  a subfolder, has to be removed by hand).

There is no `--force`. On success it empties the target of clips, copies each `{key}.wav`
byte for byte (no trimming or re-encoding), and writes `manifest.json` and `meta.json` (name,
author "Generated with Kokoro-82M (hexgrad)", licence Apache-2.0). Nothing from `takes/`, and
nothing else in the pack folder, is copied. `out/` is only read.

Commit the changed folder: the exported pack is what ships. A new phrase key needs a clip in
each built-in pack: run `generate.py --missing` for both voices, mark the new clip (and any
chain that uses it) on the review page, and export both again.

## License and credit

The Kokoro-82M model and its voices are by hexgrad, released under the Apache License 2.0.
Generated packs are marked `Apache-2.0` in `meta.json`, and `NOTICE` credits the model for
the built-in packs. Kokoro's model card credits CC BY
training audio only for some Japanese and French voices; none of the English voices used here
is among them.

Among Kokoro's dependencies, the `espeakng-loader` package (itself MIT) installs a copy of
espeak-ng 1.52.0 into the local venv. espeak-ng is "GPL version 3 or later" per the espeak-ng
project's README; the wheel itself declares no licence. It is a dev-time tool only: it is not
linked into or bundled with the app, and it does not affect the licence of the generated audio.
