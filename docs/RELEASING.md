# Releases & updater

## Versioning

Single source of truth for the app version:

- Root [`package.json`](../package.json) `version`
- Workspace [`Cargo.toml`](../Cargo.toml) `[workspace.package] version`
- [`src-tauri/tauri.conf.json`](../src-tauri/tauri.conf.json) `version`
- [`src-tauri/Cargo.toml`](../src-tauri/Cargo.toml) package version

Keep these aligned on every release. Prefer SemVer (`0.1.0`).

## Tag → installer

1. Update [CHANGELOG.md](../CHANGELOG.md) (`## [x.y.z] - date`).
2. Bump versions in the four places above.
3. `git tag v0.1.0 && git push origin v0.1.0`
4. CI runs `build` and `advisories`, then the `release` job:
   - builds the OpenXR layer with CMake (Release, x64; the OpenXR SDK headers are fetched by
     CMake) and stages `race-refinery-openxr-layer.dll` in `src-tauri/resources/openxr-layer/`
     beside the checked-in manifest. The job fails if either file is missing.
   - runs `npm run tauri build`. The workspace builds into the repo-root `target/`, so the
     installers land in `target/release/bundle/msi/*.msi` and `target/release/bundle/nsis/*.exe`.
   - uploads both as the `race-refinery-msi` workflow artifact.
   - creates a **draft pre-release** for the tag with both installers attached and generated
     release notes. Nothing is public until you open the draft on GitHub and publish it.

To test the job without a tag, run the CI workflow by hand (Actions → CI → Run workflow). A
manual run builds and uploads the artifact but creates no release.

Installers are **unsigned**: Windows SmartScreen warns on first run ("More info" → "Run
anyway"). The updater is off (see below).

## Local release build

```powershell
cmake -S openxr-layer -B openxr-layer/build -A x64
cmake --build openxr-layer/build --config Release
copy openxr-layer\build\Release\race-refinery-openxr-layer.dll src-tauri\resources\openxr-layer\
npm run tauri build
```

The manifest JSON in `src-tauri/resources/openxr-layer/` is checked in; only the DLL needs
copying after each layer rebuild. Installers land in `target/release/bundle/`.

## Tauri versions

`tauri build` stops if an npm Tauri package and its Rust crate differ in major or minor
version. Keep `@tauri-apps/api` and `@tauri-apps/cli` on the same minor as the Rust `tauri`
crate in `Cargo.lock`; they are pinned with `~` in `package.json` so an npm-only update cannot
move them a minor ahead. The same rule applies to each plugin pair (`@tauri-apps/plugin-dialog`
and `tauri-plugin-dialog`, `@tauri-apps/plugin-updater` and `tauri-plugin-updater`): update
the npm and Rust side together.

## Auto-updater

Race Refinery uses `@tauri-apps/plugin-updater` / `tauri-plugin-updater`.

1. Generate signing keys: `npm run tauri signer generate -w ~/.tauri/race-refinery.key`
2. Set GitHub secrets / env for the private key at release time.
3. Publish update JSON next to release artifacts (see Tauri updater docs).
4. Frontend may call `check()` on startup (opt-in in settings when wired).

Until keys and a public update endpoint exist, updater checks should remain
disabled by default so contributors are not blocked.
