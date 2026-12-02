# num-craft

A fast, local text calculator for macOS, built in Rust with egui. It is a
from-scratch reimplementation inspired by [Numi](https://numi.app), with a
compact dark window and results that update as you type.

![num-craft screenshot](docs/screenshot.png)

## Features

- Inline results for every line; a running total at the bottom.
- Variables (`x = 5`, then `x + y`).
- `sum`, `average` and `prev` over the lines above.
- Unit conversion for length, area, volume, mass, time, data, angle and
  temperature.
- Percentages such as `20% of 30`, `200 + 10%`, `6% off 40`.
- Plain-text documents with New, Open, Save and Export.
- Adjustable decimal precision and an always-on-top option.

## Build and run

Requires macOS, the Xcode command-line tools, and Rust 1.85 or newer.

```sh
cd app
cargo build --release
./target/release/numi
```

To produce a double-clickable app bundle:

```sh
cd app
./make-app.sh
open num-craft.app
```

`app/install.command` copies the bundle to `/Applications`. The app is named
`num-craft` so it cannot overwrite the original Numi.

## Tests

```sh
cd app
cargo test
```

## Documentation

- `app/INSTALL.txt` — install and usage notes.
- `app/MECHANICS.md` — measured behaviour, unit tables and UI values.
- `AGENTS.md` — contributor and agent guidance.

## Status

An early, focused build. Currency conversion and full date arithmetic are not
implemented yet. Not affiliated with or endorsed by Numi.
