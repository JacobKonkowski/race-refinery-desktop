# Running on Mac

**Status:** a proposal. Nothing here is built yet.

The goal is to run Race Refinery on Mac for work after a session (importing, analyzing, the lap
library, voice packs) with the live features turned off. Live telemetry comes from iRacing's
shared memory, which exists only on Windows.

Sketch of the proposed result:

```
   Windows               Mac
 ┌──────────┐        ┌──────────┐
 │ Home     │        │ Home     │  no live, VR or recording rows
 │ Analyze  │        │ Analyze  │
 │ Library  │        │ Library  │
 │ Live     │        │          │  hidden
 │ Overlays │        │          │  hidden
 │ Voice    │        │ Voice    │
 │ Settings │        │ Settings │
 └──────────┘        └──────────┘
```

## Where it stands

`race-refinery-live` is the only crate whose own code fails to compile on Mac. The crates that
depend on it are blocked until it does. The VR layer install, the wheel and button-box input, and
the check for files still being recorded already have stand-ins for other systems.

Checked on a Mac, in a throwaway copy with the live connection stubbed out:

- `cargo check --workspace --all-targets` succeeded, with unused-code warnings.
- `cargo test --workspace --lib` passed.

Not checked: launching the app, building an installer, importing a file through the app, sound,
and recording in Voice Studio.

## Steps

### 1. Install the locked frontend packages

Run `npm ci`. If `npx tsc --noEmit` reports `recharts` errors, the installed packages are older
than `package-lock.json` asks for. This is not specific to Mac.

### 2. Make the live crate compile

In `crates/race-refinery-live/src/lib.rs`, build `run_loop` and `run_session` only on Windows,
with an empty `run_loop` elsewhere. On other systems `pitwall` provides only a `connect()` that
always returns an error, so the calls that read frames and session updates do not exist.

Keep the crate itself: the coach and the VR code use its types.

Allow the unused code that remains on Mac here and in `race-refinery-input`. Otherwise
`cargo clippy --workspace --all-targets -- -D warnings` fails.

### 3. Refuse live features in the backend

- In `src-tauri/src/commands/mod.rs`, the commands that start the live monitor, the demo clock,
  the audio coach, the monitor overlays and the VR overlay return "Only available on Windows".
- In `src-tauri/src/recenter.rs`, do not register the VR recenter hotkey.

### 4. Tell the frontend what is supported

Add one command that returns a value such as `liveSupported`, registered in
`src-tauri/src/lib.rs`, with matching entries in `src/shared/api.ts` and `src/shared/types.ts`.
The screens then do not have to guess the platform.

### 5. Hide the live parts of the UI

| File | Change |
|------|--------|
| `src/App.tsx` | Leave Live and Overlays out of the features passed to the shell |
| `src/shell/AppShell.tsx` | Hide the live indicator in the header |
| `src/features/home/ReadyPanel.tsx` | Hide the live monitor, telemetry recording and VR layer rows |
| `src/features/analyze/AnalyzePage.tsx` | Reword the `app.ini` tip |

### 6. Check importing

The app watches `Documents/iRacing/telemetry` and creates the folder if it is missing. On a Mac
the driver copies `.ibt` files there from the Windows PC, or uses Import.

Two things to test:

- The watcher reacts only to newly created files. Files that are moved in, or that arrive by
  AirDrop or cloud sync, may not be noticed.
- The check for a file still being written always answers "no" outside Windows. The watcher still
  waits for the file size to hold steady, so try a slow copy.

### 7. Package it

- Add `src-tauri/tauri.macos.conf.json` to build a `.app` and `.dmg` without the OpenXR layer
  files.
- Add `src-tauri/Info.plist` with a microphone message (`NSMicrophoneUsageDescription`) for
  recording in Voice Studio.
- Sharing the app with other people also needs Apple signing and notarization.

### 8. Add a Mac CI job and update the docs

CI builds and tests the app only on Windows today. Add a macOS job that runs the frontend and
Rust checks.

Docs to update with the change: [SETUP.md](SETUP.md), [FEATURES.md](FEATURES.md),
[API.md](API.md), [ARCHITECTURE.md](ARCHITECTURE.md) and [RELEASING.md](RELEASING.md).

## Choices to confirm

These are proposals, not decisions.

| Choice | Proposed | Alternative |
|--------|----------|-------------|
| Live and Overlays tabs | Hidden, because a Mac cannot use them | Shown grayed out with a note |
| Demo clock | Off with the other live features | Kept, to preview the live screens without iRacing |
| Voice Studio and Test Coach | Kept, because neither needs a live connection | Hidden |
