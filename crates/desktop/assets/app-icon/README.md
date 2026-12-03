# restazy application icon

The canonical artwork is the repository root `logo.png`. Run
`python3 scripts/generate-app-icons.py` from the repository root to rebuild all
platform assets from it (requires Pillow).

Generated assets:

- `source/restazy-logo.png` — square 1024 px master embedded in the About dialog.
- `windows/restazy.ico` — 16, 24, 32, 48, 64, 128, and 256 px PNG-compressed frames.
- `windows/png/restazy-*.png` — the individual Windows frame sources.
- `macos/restazy.icns` — PNG renditions from 32 through 1024 px.
- `macos/restazy.iconset/` — conventional macOS 1x and 2x source PNGs.
- `linux/hicolor/<size>x<size>/apps/dev.restazy.desktop.png` — 16 through 512 px.

`crates/desktop/build.rs` embeds `windows/restazy.ico` into the Windows binary.
`crates/desktop/Cargo.toml` selects the `.icns` and Linux PNGs for bundles, and
`packaging/linux/dev.restazy.desktop.desktop` points at `dev.restazy.desktop`.

The desktop application identifier is `dev.restazy.desktop`; the credential
store service keeps its previous identifier so existing stored secrets remain
readable.
