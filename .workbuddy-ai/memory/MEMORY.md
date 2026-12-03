# restazy project notes

- Product brand is **restazy**. Build outputs and release/install artifacts must not use `probe` names:
  - Desktop binary target: `restazy` (`restazy.exe` on Windows).
  - CLI binary target: `restazy-cli` (`restazy-cli.exe` on Windows).
  - Release assets/packages: `restazy-*`, `restazy-cli-*`; Linux desktop `Exec=restazy`.
- Cargo package/crate names intentionally remain `probe-*` for source-level compatibility; do not rename them as part of branding tasks.
- Windows builds need an explicit resource compiler path in this environment:
  `RC_PATH='C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe'`.
- Canonical app artwork is `D:\MyApp\restazy\logo.png`; generated icons come from `scripts/generate-app-icons.py`.
