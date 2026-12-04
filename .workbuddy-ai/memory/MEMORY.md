# restazy project notes

- Product brand is **restazy**. Build outputs and release/install artifacts must not use `probe` names:
  - Desktop binary target: `restazy` (`restazy.exe` on Windows).
  - CLI binary target: `restazy-cli` (`restazy-cli.exe` on Windows).
  - Release assets/packages: `restazy-*`, `restazy-cli-*`; Linux desktop `Exec=restazy`.
- Cargo package/crate names intentionally remain `probe-*` for source-level compatibility; do not rename them as part of branding tasks.
- Windows builds need an explicit resource compiler path in this environment:
  `RC_PATH='C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe'`.
- Canonical app artwork is `G:\MyApp\restazy\logo.png` (1536x1024, orange rocket on a
  black glow canvas); regenerate every platform icon with
  `python scripts/generate-app-icons.py`, then rebuild `probe-desktop` so the exe
  resource, About dialog (`source/restazy-logo.png`), and taskbar icon update.
- Windows shell names: Task Manager and file properties read the exe's
  `FileDescription` (set in `crates/desktop/build.rs`); the taskbar/Alt-Tab label
  uses the native window title (`TitlebarOptions.title`), falling back to the pinned
  shortcut name when the title is empty.
