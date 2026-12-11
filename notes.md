# Better Advanced Tooltips — port notes

- **Class / tier**: `client-ui` / `client` (ledger row and `horizon/docs/modpacks.md`
  §"Classes"/"Tiers"). The approach is a **client tooltip mod**: no content carry,
  no machines, no deep entities — only the readable tooltip-line hook and client
  host reads.
- **Licence**: **MIT**, rank 0 (`META-INF/neoforge.mods.toml` in the cached jar and
  the upstream repo's `LICENSE`, "Copyright (c) 2026 Latvian DEV"). Publication is
  the orchestrator's call; first publication version **0.1.0**.
- **Pin**: `11cd4438f756aa5ed1fb90802dfde0cf7a9e38be` + mixins
  `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, game 26.3, `api = "0.2"`, R9: SDK
  path dependency only, no `[workspace]`, no packed `Cargo.lock`. (The
  `0a875da` pin below is the retired first-publication record.)
- **Upstream**: latvian.dev/better-advanced-tooltips, commit
  `d1e922ccf46456a344e202db7de252301861412e`, version 2101.1.0-build.5. See
  `FINDINGS.md` for the full inventory and behaviour extraction.

Skills: superpowers/using-superpowers, brainstorming, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Jar inventory (before any family was chosen)

37,653 B, SHA-256 `0f76d46f2f18eb67e67c7974170d7b27deb66473396461c8dc50d6949de1449b`,
64 entries: eight client tooltip/config classes and two mixins, two metadata files,
a logo, and `assets/betteradvancedtooltips/` with `font/icons.json`, `font/tags.json`,
`lang/en_us.json` and 30 PNG glyphs. **No** blocks, items, models, recipes or loot
tables. The artefact, not the mod's name, decided the families below.

## Client gate (binding, done before code)

The brief requires a stamped tooltip hook exposing a **readable** value, not just
a rendered image. Measured from `ports/_shared/sdk/0a875da/surface.json`:

```
hook:item_tooltip   side=client contract=listen
  arguments: stack: &'a ItemStack, advanced: bool, creative: bool,
             lines: &'a mut Vec<(text::Text, u32)>
  doc: "Add, change, reorder or remove lines. ... Asked each frame the tooltip
        shows ... Client-side."
method:prelude::ClientInputClientHost::modifiers
  -> ClientModifiers { bits: u32 }     # shift 1, control 2, alt 4, super 8
method:prelude::ItemsHost::item_burn_time(ItemKey) -> Option<i32>
handle:item::item_stack::Components::as_nbt -> &Compound
handle:NetworkClientHost::chat_line(Text) -> Result<(), TextFormError>
```

So the gate **passes**: a parsed tooltip line is readable, the mod's Shift/Alt
gating is exactly reproducible, and both families use real game reads rather than
invented data. `chat_line` puts the probe's parsed line into client chat, which
`horizon-ctl messages` reads — an oracle, not a screenshot.

## Red-first TDD (verbatim)

First `cargo test --offline` on the stubbed `runtime.rs`:

```
running 8 tests
...
test result: FAILED. 2 passed; 6 failed; 0 ignored; 0 measured; 0 filtered out
failures:
    runtime::tests::component_lines_read_id_and_value_or_removal
    runtime::tests::fuel_coal_is_ticks_seconds_and_items
    runtime::tests::fuel_fractional_values_keep_java_short_decimals
    runtime::tests::gating_alt_is_components_and_bare_advanced_is_nothing
    runtime::tests::gating_shift_is_fuel_and_alt_wins_over_shift
    runtime::tests::probe_parses_both_families_and_refuses_other_lines
error: test failed, to rerun pass `--lib`
```

Saved as `ports/_shared/evidence/betteradvancedtooltips/sdk-test-red.log`.
A second red pinned the whole-line SNBT parse (`sdk-test-red3.log`):

```
assertion `left == right` failed
  left: Components("{id:")
 right: Components("{id: \"minecraft:stone\", count: 1, components: {\"minecraft:damage\": 5}}")
test result: FAILED. 0 passed; 1 failed; 8 filtered out
```

After implementation: **9 passed, 0 failed** (`sdk-test.log`).

## Coverage table — every family in the jar

| Family (jar evidence) | State | Assertion / reason |
|---|---|---|
| **fuel tooltip** (`BATClientEventHandler.java:113-133`) | **tested** | unit: 1600 → `Fuel: 1600 t \| 80 s \| 8x`, fractional and non-fuel cases; in-game: `/bat fuel minecraft:coal` → exact parsed line in `ctl messages`, `minecraft:stone` control emits none, `SELFTEST=1` inverts to `EXIT:1` |
| **component tooltip** (`:59-111`) | **tested** | unit: `id=value` and `!id`; in-game: `/bat components {…components:{minecraft:damage:5}}` → `minecraft:damage=5`, a patch-free stack control emits none, `SELFTEST=1` inverts |
| **prototype components with Shift+Alt** (`:91-110`) | **tested** (0.1.4, pin `11cd443`) | unit: empty-patch defaults print, patched components excluded, lacking component silent (20 tests total); in-game: `/bat prototype minecraft:stone` → `minecraft:max_stack_size=64` + `minecraft:rarity=common`, no `minecraft:max_damage…` row (stone lacks it); `/bat prototypepatch minecraft:stone` (patch `max_stack_size=32`) drops the `=64` row, other defaults still print; `SELFTEST=1` inverts; unmodded CONTROL refuses `/bat prototype`. Enumeration is the game's own registry listing (`KeysHost::registry_entries("minecraft:data_component_type")`) read one-by-one through `item_default_component` — no hard-coded component list (see the 0.1.4 slice). |
| **tag tooltip** (`:135-191`, `TagInstance`, `TooltipTagType`) | **tested** (0.1.1 item rows, 0.1.3 block/fluid rows, pin `11cd443`) | unit: sorted/deduped `#<tag>` lines, empty input; `tag_rows` water-bucket fluid row, oak_planks block row vs oak_log, absent-registry silence, bucket-stem candidates. In-game: `/bat tags minecraft:oak_log` → `#minecraft:logs` + `block:#minecraft:logs` (no `block:#minecraft:planks`), `oak_planks` → `#minecraft:planks` + `block:#minecraft:planks` (no `#minecraft:logs`), `water_bucket` → `fluid:#minecraft:water` + bare item rows (no `block:` row), unknown id → none, `SELFTEST=1` inverts. Unblocked by `Tags::item_tags`; block/fluid rows by `Host::item_block` + `Tags::block_tags` and the reverse-confirmed bucket fluid + `Tags::fluid_tags` (see slice section). Entity-type piece: **blocked(Tags::entity_type_tags)** — the stack-to-entity read exists (prototype `minecraft:entity_data` via `item_default_component`) but the pin has no entity-tag enumeration, and a hard-coded tag-name probe list was rejected (see the entitytags slice). In-game leg asserts the `entity:` row's absence for `pig_spawn_egg`/`stick` and must fail if it ever appears. |
| **remove component count tooltip** (default true) | not ported | vanilla line; no stable identity in the finished `lines` list to remove and assert |
| **remove creative tab tooltip** (default false) | not ported | same; a screen-mixin behaviour with no readable identity |
| **font icons / custom glyphs** (`assets/.../font/icons.json`, 30 PNGs) | not ported | rendered images, not readable text; the client gate forbids dressing a screenshot up as proof |

Tag-family history: it was `blocked(no-item-tag-enumeration)` at pin `0a875da`, whose `Tags` trait
offered only `is_in_tag(ItemKey, TagKey)` and `items(TagKey)` — membership of a *named* tag. At the
campaign pin `11cd443` the surface declares the enumeration:

```
method:Tags::item_tags   fn item_tags(&self, ItemKey) -> Option<Vec<TagKey>>
  "The item tags `item` is in (vanilla's `Holder.tags()`, `ItemStack.getTags()`), by tag
   name, over the same merged tags `is_in_tag` reads: `is_in_tag(item, tag)` is true for
   exactly the tags listed. Empty for an item in no tag. None as for the member reads, and
   never a partial list."
method:Tags::name        fn name(&self, TagKey) -> Option<Identifier>   # TagKey -> " minecraft:logs"
```

Source agreement: `ports/_shared/sdk/11cd443/crates/horizon-mod-vocab/src/world/tags.rs:85`, wire
import `wire_guest_generated.rs:208` (`Tags::item_tags#51bf5740997bd7c9`). The trait's `side` is
`both`, so a client mod may read it. No tag is hard-coded: the port prints what the game answers.

## Verification (final, re-read from the artefacts)

- **Package**: `ports/betteradvancedtooltips/betteradvancedtooltips.hmod`,
  **12,052 B**, SHA-256 `ba7ed7bc9a498d930a60732f072b2c14cca9eded75e4834c81792c2816929a38`,
  8 entries (`sdk-check.log`). No packed `Cargo.lock`, R9 tables only.
- **Tests**: `cargo test --offline` → **9 passed, 0 failed** (`sdk-test.log`);
  the two red legs are preserved in `sdk-test-red.log` / `sdk-test-red3.log`.
- **Clippy / fmt**: `cargo clippy --all-targets -- -D warnings` → 0 warnings
  (`sdk-clippy.log`); `cargo fmt --check` clean (`sdk-fmt.log`).
- **`check`**: `cargo horizon-mod check` → `native-mod, format native-1/0a875da…`,
  **EXIT 0** (`sdk-check.log`).
- **Both `fits`**: pin `0a875da  made for` **EXIT 0** (`sdk-fits.log`); other build
  `0b14f8a  fits` **EXIT 0** (`sdk-fits-other.log`).
- **Package gate**: `python3 ports/tools/verify-sdk-package.py betteradvancedtooltips`
  → **1/1** (runtime byte-identical, package matches tree, R9, tests, clippy, check,
  fits, skills gate).
- **In-game** (launcher-built game with the package compiled in, `--offscreen`,
  `horizon-ctl`, scratch home): transcript in
  `ports/_shared/evidence/betteradvancedtooltips-e2e/e2e.log` —
  `ctl chat "/bat fuel minecraft:coal"` → `ctl messages` `["Fuel: 1600 t | 80 s | 8x"]`;
  `minecraft:stone` control → no new line;
  `ctl chat "/bat components minecraft:diamond_sword"` → `["minecraft:custom_name=Probe Blade"]`;
  unknown-id control → no new line; differential game WITHOUT the package →
  `Unknown command`, no fuel line. `PASS … EXIT:0`.
  `SELFTEST=1` (`e2e-selftest.log`) inverts the fuel assertion and ends
  `FAIL: selftest: coal emitted the fuel line … / EXIT:1`.
  `python3 ports/tools/check-e2e-logs.py … --strict` → `logs=2 ok=2 missing-exit=0 bad-exit=0`.
- A `fits` red was found and fixed, not waived: the analyzer read this crate's
  `Probe::Components` enum variant as an SDK `Components` literal. Renaming the
  variants to `FuelProbe`/`ComponentsProbe` made **both** builds green.

## Gaps and deviations

1. **Tag family ported at 0.1.1 (item), 0.1.3 (block/fluid)** — it was
   `blocked(no-item-tag-enumeration)` until pin `11cd443` exposed `Tags::item_tags`;
   the coverage row and the evidence above record every state. Item, block and
   fluid rows are real reads (see the 0.1.3 slice). What remains unlisted:
   the entity-type walk (spawn eggs, gated in the entitytags slice below: the
   read exists, the enumeration does not — `blocked(Tags::entity_type_tags)`)
   and the enchantment/instrument/painting-variant/banner-pattern registries of
   `:135-191` — no stack-to-those key reads were attempted, and no row is
   guessed. The fluid
   walk is confirmed-only: a bucket whose fluid id is not its item stem minus
   `_bucket` gets no fluid row (`blocked(direct item->fluid key read)` for that
   shape; the pin offers only the reverse `fluid_bucket`).
2. **Upstream text quirk kept**: `BATClientEventHandler.java:129` slices the
   seconds string by the smelted string's length. Reproduced in `runtime::fuel_line`
   so the observable text matches; recorded in `FINDINGS.md`.
3. **Glyph prefixes are not in the parsed oracle**: the mod's lines start with a
   custom-font glyph. The hook still appends `Text::literal` of the readable part;
   the icon itself is a render-only asset this port does not ship.
4. **Probe command**: `/bat …` is a harness device the mod registers as a client
   command. It calls the same `runtime` functions as the tooltip hook and reports
   the result through `chat_line`; it is not a gameplay feature.
5. **SDK quirk found while building the probe**: `ItemStack::set_components` stores
   `minecraft:damage` in a dedicated field and removes it from the patch
   (`item_stack.rs:387-399`), and `item_from_snbt` decodes a stack whose
   `components()` is `None`. A parsed component line therefore needs a non-damage
   patch; the probe writes `minecraft:custom_name`. The tooltip hook itself reads
   whatever patch the game supplies, so this affects only the oracle, not the port.

## Slice — tag tooltip (2026-12-09, SDK 11cd443)

**Family**: the tag tooltip, the last family the port recorded as `blocked`. It became expressible at
the campaign pin, so this slice ports it instead of re-verifying a block.

**Manifest diff** (`ports/tools/repin-port.sh betteradvancedtooltips --bump patch --apply`):

```
-version = "0.1.0"                                  -> +version = "0.1.1"
 horizon = "0a875da91dbb0fdcb7ba8c42c11341aa229af51a" -> horizon = "11cd4438f756aa5ed1fb90802dfde0cf7a9e38be"
 mixins  = "e59da9094f0c2fdda6c627fe9eff22dec6a906f0"   (unchanged)
 .horizon/sdk/build = 11cd4438f756aa5ed1fb90802dfde0cf7a9e38be
```

**What changed in code**: `runtime::tag_lines` (pure: `#<tag>`, sorted, deduplicated),
`runtime::Probe::TagsProbe` + the `tags ` prefix in `parse_probe`, and glue `tags_for`
(`Tags::item_tags` → `Tags::name`), used by **both** the `item_tooltip` Shift branch (the real
behaviour, upstream `:135-191`) and the `/bat tags` probe.

**Red first** (TDD, the tests existed before the code):

```
error[E0425]: cannot find function `tag_lines` in this scope
error[E0599]: no variant, association, or constant named `TagsProbe` found for enum `runtime::Probe`
```

**Gates** (all at pin `11cd443`, `HORIZON_SDK_BASE=ports/_shared/sdk/11cd443/channel`):

| gate | result |
|---|---|
| `cargo test --offline --locked` | **12 passed, 0 failed** (was 9; +3 tag tests) |
| `cargo clippy --all-targets --offline --locked -- -D warnings` | exit 0, no warnings |
| `cargo fmt --check` | clean |
| `horizon-mod check betteradvancedtooltips.hmod` | `0.1.1 (native-mod, format native-1/11cd4438f…/e59da909…, for 26.3)` |
| `horizon-mod fits betteradvancedtooltips.hmod --build 11cd443` | `11cd443  fits` |

**Package**: `ports/betteradvancedtooltips/betteradvancedtooltips.hmod`, **15,894 B**,
SHA-256 `b36f4da6d9300dbc9849854b55822d769c2b880735f09a3d0234d32e927ae8d0`, newer than
`horizon-mod.toml` (mtime 1796811037 > 1796810729).

**In-game verdicts** (launcher-built game, `--offscreen`, `horizon-ctl`, scratch home):

- `e2e-0.1.1-default.log` — **PASS / `EXIT:0`**. Fuel `Fuel: 1600 t | 80 s | 8x`; non-fuel control
  silent; components `minecraft:custom_name=Probe Blade`; unknown id silent; **tags
  `#minecraft:logs`** for `oak_log`; `oak_planks` → `#minecraft:planks` **and not** `#minecraft:logs`
  (per-item, not a constant list); tags on an unknown id silent; unmodded differential silent.
- `e2e-0.1.1-selftest.log` — **FAIL / `EXIT:1`**, `selftest: coal emitted the fuel line; the inverted
  assertion (must be absent) fails as required`.
- `python3 ports/tools/check-e2e-logs.py betteradvancedtooltips --strict` → `logs=2 ok=2
  missing-exit=0 bad-exit=0`.

**A wrong control, corrected rather than waived.** The first tag leg used `minecraft:diamond` as an
"untagged" item; the run failed because 26.3 gives diamond real tags
(`#minecraft:beacon_payment_items`, `#minecraft:trim_materials`, …). Every item in 26.3 carries at
least one tag, so "an untagged item" is not a control that exists. The leg was replaced by a
per-item differential (`oak_planks` positive for `#minecraft:planks`, negative for `#minecraft:logs`),
which a fixed list cannot satisfy. The failed attempt is in the evidence log's history.

Skills: superpowers/using-superpowers, brainstorming, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Slice — validation and stale tags text (2026-12-11, pin 11cd443)

**Goal**: close the two PR #1877 reviewer items without publishing here (the orchestrator appends to
PR #1877): add `VALIDATION.md` build proof tying the archive digest to Horizon `11cd443` + mixins
`e59da909`, and fix the stale tags text in the packaged manifest. Version **0.1.2**.

**Stale-text census (before)**:

- `horizon-mod.toml:11` description: "The tag-icon family of the original is not ported: this pin can
  test tag membership but cannot enumerate every tag an item belongs to."
- `src/lib.rs:11-13` crate doc: "The tag family is not ported: the SDK's Tags service answers
  membership for a named tag but cannot enumerate every tag an item belongs to (see notes.md)."
- `README.md:19-21` (also packed) carried the same not-ported claim and still named pin `0a875da`.

The 0.1.1 code already contradicted the text: `tags_for` at `src/lib.rs:151-153` calls
`Tags::item_tags(item)` and names each key through `Tags::name`, used by the Shift branch of
`item_tooltip` (`src/lib.rs:71-74`) and by `/bat tags` (`src/lib.rs:50`, `probe_tags` `:136-144`).
Pin surface: `ports/_shared/sdk/11cd443/crates/horizon-mod-vocab/src/world/tags.rs:85`.

**Fix**: the description now ends with the item-tag sentence ("read through Tags::item_tags at this
pin"); the `lib.rs` doc states only upstream's glyph images are not shipped; README gained the tags
bullet and the `11cd443` pin; `Cargo.toml` description names all three families. The only `.rs`
change is that comment, so compiled behaviour is unchanged and `runtime.rs` is untouched.

**Fresh legs (this slice, via build-slot, evidence in
`ports/_shared/evidence/betteradvancedtooltips/validation-0.1.2/`)**:

| gate | result |
|---|---|
| `cargo test --offline --locked` | **12 passed, 0 failed**, EXIT:0 |
| `cargo clippy --all-targets --offline --locked -- -D warnings` | exit 0, 0 warnings |
| `cargo fmt --check` | exit 0, clean |
| `cargo horizon-mod build` x2 (lock removed first) | byte-identical (`cmp`), **13,561 B**, SHA-256 `1c3e07fc59bed70b3b2d9494093bf352d4834209f1820eda7cdcc98f46b95195`, 8 entries, no packed `Cargo.lock` |
| `cargo horizon-mod check` (full pin) | `0.1.2 (native-mod, format native-1/11cd4438f756aa5ed1fb90802dfde0cf7a9e38be/e59da9094f0c2fdda6c627fe9eff22dec6a906f0, for 26.3)`, 13561 bytes, exit 0 |
| `cargo horizon-mod fits --build 11cd4438f756aa5ed1fb90802dfde0cf7a9e38be` | `11cd443  made for`, exit 0 |
| `verify-sdk-package.py` | 1/1 |

**Package census**: unpacked `horizon-mod.toml` contains the corrected `Tags::item_tags` sentence and
no stale claim; packed `src/lib.rs` and `README.md` likewise (`package-census.log`). The archive is
13,561 B, smaller than 0.1.1 (15,894 B) because 0.1.1 packed a `Cargo.lock` and this build does not.

**In-game legs: carried, not re-run.** No fresh e2e is claimed for 0.1.2. The 0.1.1 logs stand:
`e2e-0.1.1-default.log` PASS + EXIT:0 (fuel, components, per-item tags, controls, unmodded
differential) and `e2e-0.1.1-selftest.log` FAIL + EXIT:1, in
`ports/_shared/evidence/betteradvancedtooltips/repin-11cd443/`. Carrying them is honest here because
the slice changed no compiled behaviour.

**Changelog 0.1.2**: add VALIDATION.md build proof for pin 11cd443; correct the packaged description,
crate doc and README to state the item-tag family is ported through Tags::item_tags (it has been
since 0.1.1); no behaviour change.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices, rust-review, rust-port

## Slice — block/fluid tag rows (2026-12-11, pin 11cd443, version 0.1.3)

**Gate first (measured at the pin before any code)**:

| Piece | Surface | Verdict |
|---|---|---|
| block tags | `Tags::block_tags(BlockKey) -> Option<Vec<TagKey>>`, `crates/horizon-mod-vocab/src/world/tags.rs:93` | present |
| fluid tags | `Tags::fluid_tags(FluidKey) -> Option<Vec<TagKey>>`, `tags.rs:101` | present |
| item to block key | `Host::item_block(ItemKey) -> Option<BlockKey>`, `host/block_states.rs:56` (side both; `ClientHost: Host`) | present — block piece expressible |
| item to fluid key | no direct read: no `item_fluid`/`fluid_of` on `Host`; `KeysHost` (`host/keys.rs`) enumerates block/item/entity/menu/enchantment keys, no fluids | reverse only — `Host::fluid_bucket(&str) -> Option<ItemKey>` (`host/tags.rs:53`), `Host::fluid_key(&str)` (`host/block_states.rs:14`), `ItemKey::id(host)` |
| entity/other registries | not attempted | unlisted, not guessed |

**Fluid rule**: candidate = item id minus its `_bucket` suffix
(`runtime::bucket_fluid_candidate`); a fluid row is emitted only when the game
confirms `fluid_bucket(candidate) == item`. Non-conventional bucket names get
no fluid row — `blocked(direct item->fluid key read)` for that shape.

**Row format**: item rows bare `#<tag>` (0.1.1 oracle unchanged), block rows
`block:#<tag>`, fluid rows `fluid:#<tag>`; each group sorted/deduped
(`runtime::tag_rows`). Upstream merges one line per tag with per-registry
glyphs; the glyphs are images, so one marked line per (registry, tag) is the
readable parsed equivalent.

**Red first**: new tests failed with `E0425 cannot find function tag_rows /
bucket_fluid_candidate` (`blocktags-0.1.3/sdk-test-red.log`), then green:
**16 passed** (was 12). Clippy `-D warnings` 0, fmt clean. Package built
twice byte-identical: **15,709 B**, SHA-256
`a10616f9e74ec2d677b6fec5982454f9fb5a0d2abaf5e0f3ee8dee594522dd17`, 8 entries,
no packed `Cargo.lock`; `check` and `fits` green; `verify-sdk-package.py`
1/1. Full proof in `VALIDATION.md` §0.1.3.

**In-game verdicts** (launcher-built game with 0.1.3 compiled in, `--offscreen`,
`horizon-ctl`): `e2e-0.1.3-default.log` **PASS / EXIT:0** — fuel and component
legs unchanged; `oak_planks` → `block:#minecraft:planks`, `oak_log` →
`block:#minecraft:logs` and not `block:#minecraft:planks`; `water_bucket` →
`fluid:#minecraft:water` plus bare `#minecraft:furnace_fuel_bottom_takeable`,
no `block:` row; unknown id silent; unmodded CONTROL refuses `/bat` on every
path. `e2e-0.1.3-selftest.log` **FAIL / EXIT:1**. No screenshot: the harness
is headless/offscreen and asserts parsed chat text, so no visual check exists
to report (see the vision ruling: stated, not claimed).

**Environment repair**: the shared prepared root was stale (output v3;
`block-tags.json` missing) and crashed the game before its socket opened. It
was re-prepared with a locally built pin `horizon-prepare` (command in
VALIDATION.md §0.1.3). Two earlier failed e2e attempts in the slice log chain
(missing resources, then a slot-cached foreign game via the bare
`build-slot e2e` route) are superseded by the launcher-route logs above —
the launcher route (`launcher-game.sh run --rebuild`) is the one that builds
the game carrying this package.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

**Changelog 0.1.3**: add block-marked and fluid-marked tag rows to the Shift
tag tooltip and the `/bat tags` probe, read through `Host::item_block` +
`Tags::block_tags` and the reverse-confirmed bucket fluid + `Tags::fluid_tags`;
item rows unchanged; entity/other-registry rows stay unlisted.

## Slice — entity-type tag gate (2026-12-11, pin 11cd443, BLOCKED, no version change)

**Gate first (measured at the pin before any code; full log in
`ports/_shared/evidence/betteradvancedtooltips/entitytags-blocked/gate-entitytags.md`)**:

| Piece | Surface | Verdict |
|---|---|---|
| stack/item -> entity type | `Host::item_default_component(item, "minecraft:entity_data")` (SDK `host/items.rs:30`, side both) — the prototype component. Prepared 26.3 `items.json`: all 88 `*_spawn_egg` items carry `entity_data {id: minecraft:<stem>}`, no non-egg item does. Game's own order: patch `entity_data` first, else the egg's own type (`block_entity_item.rs:92-102`, `item_tooltip.rs:675-694`). Confirm with `entity_type_exists` (`host/entities.rs:54`). | present — expressible without guessing |
| entity-tag enumeration | `Tags` enumerates item/block/fluid only (`world/tags.rs:85,93,101`; pin impls `native_tags.rs:82-93,122-133`, `loot_tags.rs:32-40`). No `entity_type_tags(EntityTypeKey)`, no entity-type member read, no tag-name listing (`registry_entries` lists entries, not tag names). Only named membership: `entity_type_in_tag` (`host/items.rs:51`) over the internal `MobData.entity_tags` table (`mobs/data.rs:195-196`). `EntityRef`/`UnspawnedMob` tags are server score tags, a different registry. | **absent — `blocked(Tags::entity_type_tags)`** |
| row marking | `runtime::marked_lines` prefix groups (`block:`, `fluid:`); an `entity:` group would be consistent | pattern present, not wired (dead without the enumeration piece) |

Probing the pin's 56 vanilla entity-type tag names through `entity_type_in_tag` was
considered and rejected: the memberships would be game answers, but the list would
silently miss datapack/mod tags — the same hard-coding this port refused for item tags
before `item_tags` existed. No package change, no bump: the delivered `.hmod` stays
**0.1.3, 15,709 B, SHA-256 `a10616f9e74ec2d677b6fec5982454f9fb5a0d2abaf5e0f3ee8dee594522dd17`**,
rebuilt twice byte-identical in this slice (`cmp`), `check`/`fits` green,
`verify-sdk-package.py` 1/1, 16 tests, clippy/fmt clean (all via `build-slot.sh`,
forwarded; logs in the evidence dir above).

**Expected rows, derived from pin data before playing**: prepared
`data/minecraft/tags/entity_type/*.json` put `minecraft:pig` in exactly
`minecraft:can_equip_saddle`, `minecraft:dismounts_underwater` and
`minecraft:followable_friendly_mobs` (nested `#` references add nothing;
`minecraft:zombies` contains `zombified_piglin`, not pig). A future implementation
must print those three `entity:` rows for `pig_spawn_egg` and none for `stick`.

**In-game (0.1.3 bytes, launcher route, `--offscreen`, `horizon-ctl`)**:
`e2e-0.1.3-reconfirm-default.log` **PASS / EXIT:0** — fuel, component, item, block and
fluid legs unchanged green; new legs assert `pig_spawn_egg` and `stick` emit no
`entity:` row (both probes emitted no new lines at all; the `/bat tags` path itself is
proven live by the oak/water legs in the same run); unmodded CONTROL refuses `/bat`.
`e2e-0.1.3-reconfirm-selftest.log` **FAIL / EXIT:1** (inverted fuel assertion).
No screenshot: parsed-text harness, stated rather than claimed. The pig leg must fail
the day an `entity:` row appears, forcing this record to be revisited.

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

## Slice — prototype components (2026-12-11, pin 11cd443, version 0.1.4)

**Gate first (measured at the pin before coding; full log in
`ports/_shared/evidence/betteradvancedtooltips/prototype-0.1.4/gate-prototype.md`)**:

| Piece | Surface | Verdict |
|---|---|---|
| One default by id | `ItemsHost::item_default_component(item, component) -> Option<Tag>`, SDK `host/items.rs:30` (side both) | present (known) |
| Direct per-item enumeration | no plural `item_default_components` on `ItemsHost`; `modify_default_components` is a load-time mutation event whose snapshot goes stale | absent as a live read — not needed |
| Component-type registry listing | `KeysHost::registry_entries("minecraft:data_component_type") -> Option<Vec<Identifier>>`, SDK `host/keys.rs:38` (side both); game impl `native_registry_entries.rs:369,386` reaches the builtin component registry (122 entries in prepared 26.3 `registries.json`) | **present — expressible**: enumerate the registry listing, probe each id with `item_default_component`; `None` (item lacks it) stays silent. The only literal is the registry name, never a component list |
| Patch filter | patch keys name a value (`id`) or a removal (`!id`); `minecraft:damage` is normalized out of the patch into a dedicated field (`item_stack.rs:281-284,387-399`), read via `damage_component()` | present: filter set = patch keys with `!` stripped, plus `minecraft:damage` when a damage override is stored (upstream `:95`) |

**What changed**: `runtime::prototype_lines` (pure: exclude patch-mentioned ids,
`id=value` lines, sorted/deduped), `Probe::PrototypeProbe` /
`PrototypePatchProbe` + `/bat prototype` / `/bat prototypepatch` probes, and glue
`prototype_lines_for` (registry enumeration x one-by-id default read, cached after
the first non-empty listing) wired into the `Components` branch of `item_tooltip`
when Shift is also held (`:91-110`). TDD red first: `E0425 prototype_lines` /
`E0599 PrototypeProbe` (`prototype-0.1.4/sdk-test-red.log`), then **20 passed**
(was 16). Package built twice byte-identical: **18,087 B**, SHA-256
`3df2eb1b1852cff27a619eb25887c046d5fbb0010093341d8c5c8102605933a8`, 8 entries, no
packed `Cargo.lock`; `check`/`fits` green; `verify-sdk-package.py` 1/1 (20 tests).
Full proof in `VALIDATION.md` §0.1.4.

**In-game verdicts** (launcher-built game, 0.1.4 compiled in, `--offscreen`,
`horizon-ctl`, parsed text — no screenshot exists to report): 
`e2e-0.1.4-default.log` **PASS / EXIT:0** — fuel, components and item/block/fluid
tag legs unchanged green; `/bat prototype minecraft:stone` prints
`minecraft:max_stack_size=64` and `minecraft:rarity=common` among stone's 13
prototype defaults (values derived from the prepared 26.3 `items.json` before
playing) and no `minecraft:max_damage…` row; `/bat prototypepatch minecraft:stone`
drops the `=64` row while other defaults still print; the `entity:` absence legs
stay green; unmodded CONTROL refuses `/bat prototype`. 
`e2e-0.1.4-selftest.log` **FAIL / EXIT:1** (inverted fuel assertion).

Skills: superpowers/using-superpowers, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices

**Changelog 0.1.4**: add the Shift+Alt prototype-component lines (every default
component of the item the patch does not mention, upstream `:91-110`), enumerated
through the `minecraft:data_component_type` registry listing at pin `11cd443`
with per-id default reads; patched components excluded, lacking components
silent; entity rows stay `blocked(Tags::entity_type_tags)`.

## Next slice

**Family**: re-gate the **entity-type tag row** (`blocked(Tags::entity_type_tags)`,
entitytags slice): the stack-to-entity read exists (prototype
`minecraft:entity_data` via `item_default_component`, now exercised by the
prototype enumeration), but no entity-tag enumeration exists at pin `11cd443`.
**Gap line**: coverage table tag row — "Entity-type piece:
**blocked(Tags::entity_type_tags)** … a hard-coded tag-name probe list was
rejected".
**Why it fits the tier**: still `client-ui`/`client` — more parsed lines from the
same Shift branch. Gate first at the next pin: grep the new surface for an
entity-tag enumeration (`Tags::entity_type_tags` or any per-entity-type tag
listing); absent that, keep the blocked record and the absence legs — never a
hard-coded probe list of the pin's 56 tag names.
**In-game assertion**: `/bat tags minecraft:pig_spawn_egg` prints exactly
`entity:#minecraft:can_equip_saddle`, `entity:#minecraft:dismounts_underwater`
and `entity:#minecraft:followable_friendly_mobs` (derived from the prepared 26.3
`tags/entity_type/` data before playing) and `minecraft:stick` prints none, with
`SELFTEST=1` inverting to `EXIT:1`; today's absence legs must fail the day an
`entity:` row appears.
