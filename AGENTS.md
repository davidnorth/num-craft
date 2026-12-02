# AGENTS.md

Guidance for AI agents and contributors working in this repository.

## What this is

`numi` is a local, text-based calculator for macOS in the spirit of Numi. It is
written in Rust with `eframe`/`egui` and renders its own window chrome so the
UI can match the reference screenshot in `reference/picture-1.png`.

The app is shown as **num-craft** (window title, About box, `.app` bundle) to
avoid clashing with the original Numi. The Cargo package and binary remain
`numi`. Keep that split: build scripts and entrypoints depend on it.

## Layout

- `app/` — the Rust application.
  - `app/src/engine.rs` — document parser, evaluator, units, formatting.
  - `app/src/main.rs` — egui UI, menus, file handling, screenshot mode.
  - `app/assets/` — app icon.
  - `app/mechanics.json`, `app/MECHANICS.md` — measured behaviour and UI notes.
  - `app/make-app.sh` — release build plus `num-craft.app` packaging.
  - `app/install.command` — copies the bundle to `/Applications`.
- `reference/picture-1.png` — the UI reference to match.
- `docs/screenshot.png` — current build screenshot used by the README.
- `checks/`, `capture/`, `inbox/`, `pinned/`, `investigation.cany/` and the
  top-level JSON files are local investigation state; they are gitignored.

## Build, test, run

From `app/`:

```sh
cargo test                     # engine and UI unit tests
cargo build --release          # binary at target/release/numi
./make-app.sh                  # rebuilds num-craft.app
./target/release/numi          # run from source
```

Screenshot mode (renders the default document, writes a PNG, then exits):

```sh
./target/release/numi --screenshot shots/check.png
```

It needs a graphical macOS session and takes a few seconds.

## Rules of the codebase

- Target macOS first; keep the app fast to start and dependency-light. Do not
  add a GUI toolkit, dialog library, or network dependency without a clear need.
- Preserve the dark palette, spacing, typography and default document unless a
  task explicitly asks to change them. Sample colours and metrics from
  `reference/picture-1.png` before inventing new values.
- Engine changes belong in `engine.rs` with unit tests next to the existing
  tests. Do not hard-code results in the UI.
- Precision is a display concern: store full values and format at draw time.
- File operations use plain UTF-8 text and must not lose the document on error.
- When behaviour or measured values change, update `app/MECHANICS.md` and
  `app/mechanics.json` so they stay truthful.
- Do not commit build output (`app/target/`), packaged `*.app` bundles, or
  `app/shots/`; the `.gitignore` covers them.
- Keep `README.md` user-facing and minimal; keep investigative detail in
  `app/MECHANICS.md`.

## Verification

Before reporting a UI change as done:

1. `cargo test` passes.
2. `./make-app.sh` succeeds without warnings that indicate real problems.
3. Take a fresh `--screenshot` and compare it with `reference/picture-1.png`.
4. State any intentional visual differences (for example, the num-craft name
   or the File/Edit/View/Help menu bar, which are requested additions and are
   not in the reference picture).
