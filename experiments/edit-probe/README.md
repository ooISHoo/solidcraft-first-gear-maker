# edit-probe: re-editing and reading the selection

The results and the plan are in [doc/11-reedit-and-origin-recheck.md](../../doc/11-reedit-and-origin-recheck.md).

- `inplace_update.py`: changes real gears in place, headless, and compares volumes (`python inplace_update.py`).
- `src/`, `edit-probe/`, `make_manifest.py`: a probe plugin (`look`, `make`, `edit`, `here`; see `src/src/lib.rs`).
  It was installed, tried in the desktop app and removed on 2026-12-01 (doc/11, section 7).

Build the probe in this folder:

```powershell
python make_manifest.py
```

```powershell
cargo build --release --target wasm32-unknown-unknown --manifest-path src/Cargo.toml
```

```powershell
wasm-tools component new src/target/wasm32-unknown-unknown/release/edit_probe.wasm -o edit-probe/edit-probe.wasm
```
