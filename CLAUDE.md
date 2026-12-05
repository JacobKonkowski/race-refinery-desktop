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

Work goes through two roles, held by different models. **Fable plans and reviews. Opus builds**,
unless the plan's header names Sonnet as builder (work that copies an existing pattern, such as
a new callout rule beside a similar one). If you are not sure which role you hold in a session,
ask the user before doing anything.

1. **Design** (planner, with the user). Talk the piece through: options, a worked example of
   each, and a recommendation. Record what is settled in the design file for that area under
   `docs/plans/` straight away.
2. **Plan** (planner). Write one numbered plan in `docs/plans/`. Plans are written one at a time:
   what the user finds by using the last one shapes the next. Do not write plans ahead.
3. **Build** (builder). The user points a session at one plan. Work in the main checkout on a
   local branch named for it (`plan-03-coach-variants`), cut from an up-to-date `main`. Follow
   `docs/plans/README.md`. When unsure, write the question in the plan file and stop rather
   than guess. Finish by filling in the plan's "Report" section and setting its status to
   "in review".
4. **Review** (planner). Read the branch's diff against the plan, run the plan's checks, and
   check the docs against the code. Write what must be fixed in the plan's "Review" section,
   or say it is ready.
5. **Land.** Only when the user accepts it: push the branch and open a pull request. CI runs
   there. The user merges; never merge or enable auto-merge.
6. Back to step 1 with what was learned.

The planner never changes code, not even a small fix found in review; it goes back to the
builder. The planner writes only `CLAUDE.md` and `docs/plans/`. The builder does not change the
design or the scope of a plan; it asks.

`docs/plans/` is local and gitignored: plans, reports and reviews are never committed. It lives
only in the main checkout, so builds do not run in a separate worktree. If the folder is
missing, say so and stop.

- **Talking about design is not a go-ahead to build.** Change code only when asked to.
- **Never commit to `main`. Never push until the user has accepted the plan.**

## Sessions and output

- One session per plan build and one per review, each started fresh. Everything a session needs
  is in `CLAUDE.md`, the plan file, the docs the plan names, and the branch diff. Design talk
  may run longer.
- Use Sonnet subagents (the Explore agent) for searching and reading code, and ask them for the
  conclusion with `file:line` references, not file contents. Keep the session's model for
  judgement.
- Keep command output short. Send long output to a file in the scratchpad and print only the
  summary and the failures. Never print a full build or test log.
- While building, test only the crate or files you changed. Run the full set once, at the end.
- Read part of a large file (`src-tauri/src/commands/mod.rs`, `docs/API.md`), not all of it.

## Checking work

Narrow, while building:

- One crate: `cargo test -p race-refinery-audio --lib -q`
- Frontend: `npx vitest run src/features/analyze` and `npx tsc --noEmit`

Full, once before "in review" (this is what CI runs):

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace --lib`
- `npm test` and `npm run build`
- `powershell -ExecutionPolicy Bypass -File scripts/check-ipc-drift.ps1` when a command or IPC
  type changed

Sound, the VR headset and a running iRacing session cannot be checked from a session. List
those under "Not checked" in the report for the user to try.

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
