# Race Refinery

A Windows desktop app (Tauri 2, Rust workspace, React + TypeScript) that helps iRacing drivers
get faster: IBT import and lap analysis, a live monitor, a voice coach, and monitor / VR overlays.
Everything runs locally; the app calls no AI or cloud service.

Do not load the docs wholesale. Read the one that covers the area you are changing:

| Area | Read |
|---|---|
| System map, crates, data flow | `docs/ARCHITECTURE.md` |
| Voice coach rules, priorities, phrasing | `docs/AUDIO_COACH.md` |
| Voice packs, Voice Studio | `docs/VOICE_PACKS.md` |
| Live telemetry fields | `docs/LIVE_TELEMETRY.md`, `docs/COMPARISON.md` |
| Tauri commands and IPC types | `docs/API.md`, `docs/DATA_MODEL.md` |
| Frontend shell and features | `docs/FRONTEND.md` |
| VR layer | `docs/NATIVE_VR.md` |
| Why a thing is the way it is | `docs/DESIGN_NOTES.md` |
| Which doc to update for which change | `docs/CONTRIBUTING.md` ("Documentation maintenance") |

## Workflow

The session's model, Fable, plans, briefs and verifies. **Fable does not change code itself.**
Every code change goes to a subagent that Fable launches in the same session with the Agent
tool: Opus for complex changes, Sonnet for simple ones. If the session's model is not Fable,
ask the user how they want to work before doing anything.

1. **Talk it through** with the user: options, a worked example of each, and a recommendation.
   What to build is settled in the conversation; there are no plan files.
2. **Build.** When the user says to go ahead, cut a local branch from an up-to-date `main`,
   named for the work (`coach-variants`). Write a brief (the files, the exact behaviour wanted,
   the docs to read and to update, how to verify) and launch the subagent.
3. **Verify.** Read the diff against what was agreed, run the full checks, and check the docs
   against the code. Anything to fix, however small, goes back to a subagent.
4. **Land.** Only when the user accepts it: push the branch and open a pull request. CI runs
   there. The user merges; never merge or enable auto-merge.

Who does what:

| Task | Who |
|---|---|
| Reading a specific piece of code to plan a change | Fable, directly |
| Searching or reading widely across many files | Haiku or Sonnet agent (Explore) |
| Changes to code and docs | Opus or Sonnet agent |
| Builds and tests during the work | The agent writing the code |
| Diagnosing a failing build or test | Opus or Sonnet agent (the fix is a code change) |
| Builds and tests as a final check | Fable, directly |
| Final review of the diff, and of the docs against the code | Fable, directly |

Which model writes the code:

- **Opus**: the coach's rules and timing, telemetry, the VR layer, threading, IPC,
  architecture, and anything tuned by feel.
- **Sonnet**: well-specified, contained changes that copy an existing pattern, such as a new
  callout rule beside a similar one, a setting, or a docs update.
- **Haiku**: never writes code; searching and summarizing only.

Rules that hold throughout:

- **Talking about design is not a go-ahead to build.** Change code only when asked to.
- **Never commit to `main`. Never push until the user has accepted the work.**
- A subagent does not change the design or widen the work. When it is unsure, it stops and
  reports the question, and Fable takes it to the user.
- Fable itself writes only `CLAUDE.md`.

## Sessions and output

- A subagent knows only its brief. Point it at the files and docs rather than retyping them.
  Send fixes to the same subagent while it is still reachable, so it keeps its context;
  otherwise brief a new one.
- One subagent writes at a time: they share the checkout.
- Ask search agents for the conclusion with `file:line` references, not file contents. Keep
  the session's model for judgement.
- Keep command output short. Send long output to a file in the scratchpad and print only the
  summary and the failures. Never print a full build or test log.
- Read part of a large file (`src-tauri/src/commands/mod.rs`, `docs/API.md`), not all of it.

## Checking work

Narrow, by the subagent while it builds (only the crate or files it changed):

- One crate: `cargo test -p race-refinery-audio --lib -q`
- Frontend: `npx vitest run src/features/analyze` and `npx tsc --noEmit`

Full, by Fable once as the final check (this is what CI runs):

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace --lib`
- `npm test` and `npm run build`
- `powershell -ExecutionPolicy Bypass -File scripts/check-ipc-drift.ps1` when a command or IPC
  type changed

Sound, the VR headset and a running iRacing session cannot be checked from a session. Tell the
user what was not checked, for them to try.

## Rules for the code

- IPC JSON is camelCase; TypeScript types in `src/shared/types.ts` mirror the Rust structs.
- The coach never synthesizes speech at run time: every callout is clips from the active voice
  pack. Phrase keys in `crates/race-refinery-audio/src/phrases.txt` are part of the pack format;
  never rename one. A new key needs a clip in each built-in pack (a test enforces it).
- New dependencies must pass `deny.toml` (MIT-compatible licenses). Nothing GPL is linked or
  bundled. Do not copy code, phrases or audio from other apps.
- A change is not done until the docs that cover it are updated in the same branch.
- The repository is public. No personal paths, names or account details in code, docs or
  commit messages.
