# pick-probe: a plugin for verifying click selection of a point and an axis

The content and results of the investigation are in [doc/06-point-and-axis-picking.md](../../doc/06-point-and-axis-picking.md).

| Folder | Contents |
|---|---|
| `src/` | Rust crate (the two packages use the same wasm) |
| `pick-probe/` | Package of the first version |
| `pick-probe-b/` | Package of the second version (a prototype of the specification that `place-safe` recommends) |
| `make_manifest.py` | Writes out both `plugin.json` files |

Build:

```powershell
python make_manifest.py
```

```powershell
cargo build --release --target wasm32-unknown-unknown --manifest-path src/Cargo.toml
```

```powershell
wasm-tools component new src/target/wasm32-unknown-unknown/release/pick_probe.wasm -o pick-probe-b/pick-probe-b.wasm
```

To install, make a zip and use `plugin.install` (the procedure is in [doc/03-build-test-install.md](../../doc/03-build-test-install.md)).
When the verification is finished, remove the plugins with `plugin.remove {"id": "pick-probe"}` and `plugin.remove {"id": "pick-probe-b"}`.
