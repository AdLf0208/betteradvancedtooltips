# Validation

## 0.1.2 — VALIDATION.md and the stale tags text fix (2026-12-11)

Validated on Linux against Horizon
`11cd4438f756aa5ed1fb90802dfde0cf7a9e38be` + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, game 26.3, `api = "0.2"`.
Every compile step ran through `ports/tools/build-slot.sh` (forwarded to
the remote runner; `CARGO_INCREMENTAL=0`; no `--target-dir`), with
`HORIZON_SDK_BASE=/home/adlf/Desktop/all_the_mods_10_rust_rewrite/ports/_shared/sdk/11cd443/channel`
exported for `check`/`fits`. Fresh evidence for this slice is in
`ports/_shared/evidence/betteradvancedtooltips/validation-0.1.2/`
(the same logs are also copied to the top-level `sdk-*.log` names that
`verify-sdk-package.py` reads).

This slice is text-only, closing the two PR #1877 reviewer items: this
file did not exist, and the packaged manifest still described the tag
family as not ported.

### Stale-text census (before, quoted from the 0.1.1 tree/package)

- `horizon-mod.toml:11` (description): "The tag-icon family of the
  original is not ported: this pin can test tag membership but cannot
  enumerate every tag an item belongs to."
- `src/lib.rs:11-13` (crate doc): "The tag family is not ported: the
  SDK's `Tags` service answers membership for a named tag but cannot
  enumerate every tag an item belongs to (see notes.md)."
- `README.md:19-21` (also packed): "The original's **tag-icon** family
  is not ported: the pin's `Tags` service can answer membership for a
  *named* tag but cannot enumerate every tag an item belongs to, so
  carrying it would require invented data." The README also still named
  the retired `0a875da…` pin.

The 0.1.1 code already contradicted those sentences:
`tags_for` at `src/lib.rs:151-153` calls `Tags::item_tags(item)` (and
`Tags::name` per key), used by both the `item_tooltip` Shift branch
(`src/lib.rs:71-74`) and the `/bat tags` probe
(`src/lib.rs:50`, `probe_tags` at `:136-144`). The pin surface declares
the enumeration at
`ports/_shared/sdk/11cd443/crates/horizon-mod-vocab/src/world/tags.rs:85`
("never a partial list").

### Stale-text fix (after)

- `horizon-mod.toml` description now ends: "…and with Shift held one
  `#<tag>` line per item tag the item belongs to, read through
  `Tags::item_tags` at this pin; all only while F3+H advanced tooltips
  are on." Version bumped `0.1.1 → 0.1.2`.
- `src/lib.rs` crate doc now states the item-tag lines are read through
  `Tags::item_tags` and only upstream's registry glyph images are not
  shipped. `README.md` gained the tags bullet and the `11cd443` pin;
  `Cargo.toml`'s description names all three families.
- No compiled behaviour changed: the only `.rs` change is that comment,
  and `src/runtime.rs` is byte-identical (see the package gate below).

### Fresh legs for the 0.1.2 bytes (re-run in this slice)

| Check | Command | Result |
|---|---|---|
| Unit tests | `cargo test --offline --locked` (build-slot step `test`) | **12 passed, 0 failed**, EXIT:0 (`validation-0.1.2/sdk-test.log`) |
| Lints | `cargo clippy --all-targets --offline --locked -- -D warnings` (step `lint`) | exit 0, **0 warnings** (`sdk-clippy.log`) |
| Formatting | `cargo fmt --check` (step `fmt`) | exit 0, clean (`sdk-fmt.log`) |
| Package, twice | `rm -f Cargo.lock`, then `cargo horizon-mod build` (step `build`), twice | exit 0 both, `cmp`-identical, **13,561 B**, SHA-256 `1c3e07fc59bed70b3b2d9494093bf352d4834209f1820eda7cdcc98f46b95195`, 8 entries, **no packed `Cargo.lock`** (`sdk-build.log`, `sdk-build-second.log`) |
| Registry check | `cargo horizon-mod check betteradvancedtooltips.hmod` (step `check`, `HORIZON_SDK_BASE` set) | `betteradvancedtooltips 0.1.2 (native-mod, format native-1/11cd4438f756aa5ed1fb90802dfde0cf7a9e38be/e59da9094f0c2fdda6c627fe9eff22dec6a906f0, for 26.3)`, 13561 bytes, SHA-256 `1c3e07fc…95195`, exit 0 (`sdk-check.log`) |
| Pinned build | `cargo horizon-mod fits betteradvancedtooltips.hmod --build 11cd4438f756aa5ed1fb90802dfde0cf7a9e38be` | `11cd443  made for`, exit 0 (`sdk-fits.log`) |
| Package gate | `python3 ports/tools/verify-sdk-package.py betteradvancedtooltips` | **1/1** — 13,561 B, `runtime.rs` byte-identical in tree and package, every packed file matches the tree, R9, no packed lock, 12 tests, clippy, check, fits, skills gate (`verify-sdk-package.log`) |
| Package census | unpack the built `.hmod`, read `horizon-mod.toml`, `src/lib.rs`, `README.md` | corrected `Tags::item_tags` sentence present in all three, **no stale claim present**, no `Cargo.lock` entry (`package-census.log`) |

The delivered archive is
`ports/betteradvancedtooltips/betteradvancedtooltips.hmod`, **13,561 B**,
SHA-256 `1c3e07fc59bed70b3b2d9494093bf352d4834209f1820eda7cdcc98f46b95195`
(8 entries). It is smaller than the 0.1.1 archive (15,894 B) because
0.1.1 packed a `Cargo.lock` and this build does not.

### In-game legs — carried from 0.1.1, explicitly not re-run fresh

No new e2e was run in this slice, and none is claimed for the 0.1.2
bytes. The in-game evidence below is the 0.1.1 run recorded in
`notes.md`, carried because this slice changed no compiled behaviour
(comment and manifest/README text only; `runtime.rs` untouched):

- `ports/_shared/evidence/betteradvancedtooltips/repin-11cd443/e2e-0.1.1-default.log`
  — **PASS + EXIT:0**: fuel `Fuel: 1600 t | 80 s | 8x` with the non-fuel
  control silent; components `minecraft:custom_name=Probe Blade` with
  the unknown-id control silent; tags `#minecraft:logs` for
  `oak_log`, `#minecraft:planks` and not `#minecraft:logs` for
  `oak_planks` (per-item), unknown-id tag control silent; and the
  unmodded differential (the same Nightly without the package knows no
  `/bat` and emits no fuel line).
- `ports/_shared/evidence/betteradvancedtooltips/repin-11cd443/e2e-0.1.1-selftest.log`
  — **FAIL + EXIT:1**: `selftest: coal emitted the fuel line; the
  inverted assertion (must be absent) fails as required`.
- `python3 ports/tools/check-e2e-logs.py betteradvancedtooltips --strict`
  → `logs=2 ok=2 missing-exit=0 bad-exit=0` (those two carried logs).

### Gates for this slice

- `python3 ports/tools/check-slice.py betteradvancedtooltips --strict` → exit 0.
- `python3 ports/tools/check-e2e-logs.py betteradvancedtooltips --strict` → exit 0.

Publishing: not done here. The orchestrator appends 0.1.2 to the open
PR #1877 (one MR per id); this file is the build proof that receipt
pointed at.
