//! Pure rules for Better Advanced Tooltips — no `mod_api` type, no world access.
//!
//! Everything here is the port's own logic, exercised by `cargo test` without staging
//! the game. The glue in `lib.rs` only reads the game (burn time, modifier keys, the
//! component patch) and hands the numbers to these functions.

/// Which extra lines the mod adds for a tooltip with these flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// F3+H is off, or no modifier is held: no extra lines.
    None,
    /// F3+H + Shift: the fuel line and, at this pin, the tag lines.
    Fuel,
    /// F3+H + Alt: the data-component lines (Shift is ignored when Alt is down).
    Components,
}

/// Pick the family from the tooltip's advanced flag and the window's modifier bits.
///
/// Upstream `BATClientEventHandler.onItemTooltip` (lines 45, 59, 112): return unless
/// `flags.isAdvanced()`; Alt takes the component branch; else Shift takes the fuel/tag
/// branch. The pin exposes Shift/Alt through `ClientHost::modifiers`, so the gating is
/// exact rather than approximated.
pub fn mode_for(advanced: bool, shift: bool, alt: bool) -> Mode {
    if !advanced {
        return Mode::None;
    }
    if alt {
        return Mode::Components;
    }
    if shift {
        return Mode::Fuel;
    }
    Mode::None
}

/// The fuel line upstream appends for a burnable stack (`BATClientEventHandler:113-132`).
///
/// `burn_ticks` is `ItemStack.getBurnTime` in ticks. The text is
/// `Fuel: <ticks> t | <seconds> s | <items>x`, where the seconds are
/// `ticks / 20` and the smelted count is `ticks / 200`, each printed with Java
/// float-string formatting (an integral float keeps one `.0` internally, which the
/// upstream code then strips). `None` for a stack that is not fuel.
pub fn fuel_line(burn_ticks: i32) -> Option<String> {
    if burn_ticks <= 0 {
        return None;
    }
    // Java's `String.valueOf(float)` keeps one `.0` for an integral value; the
    // upstream code later strips it. Rust prints `80` for `80.0f32`, so add it back
    // first to reproduce upstream's exact string operations.
    fn java_float(value: f32) -> String {
        let text = format!("{value}");
        if text.contains('.') {
            text
        } else {
            format!("{text}.0")
        }
    }
    let seconds = java_float(burn_ticks as f32 / 20.0);
    let smelted = java_float(burn_ticks as f32 / 200.0);

    let seconds_shown = seconds.strip_suffix(".0").unwrap_or(&seconds);
    // Upstream uses `s.substring(0, i.length() - 2)` here (BATClientEventHandler:129),
    // i.e. a slice of the *seconds* string sized by the *smelted* string. Keep it: it
    // is the observable text, and changing it would break parity for other burn times.
    let smelted_shown = if smelted.ends_with(".0") {
        let cut = smelted.len() - 2;
        seconds.get(..cut).unwrap_or(&seconds)
    } else {
        &smelted
    };
    Some(format!(
        "Fuel: {burn_ticks} t | {seconds_shown} s | {smelted_shown}x"
    ))
}

/// The readable part of one data-component line (`BATClientEventHandler:60-110`).
///
/// Upstream prefixes a font glyph and a colour; the glyph is an image, not text, so
/// the parsed value this port exposes is `id=value`, or `!id` for a removed component
/// (upstream's `!` marker), which is what an oracle can assert.
pub fn component_line(id: &str, value: Option<&str>) -> String {
    match value {
        Some(value) => format!("{id}={value}"),
        None => format!("!{id}"),
    }
}

/// The tag lines upstream appends for an item in F3+H + Shift mode
/// (`BATClientEventHandler:135-191`, `TagInstance:20-32`).
///
/// Upstream collects every tag of the item (and of its block, fluid, entity type and
/// the other registries a stack can name) into one map keyed by tag id, sorts it, and
/// prints one line per entry: a registry glyph, `#<tag>` in dark grey, then one
/// glyph per registry the tag belongs to. The glyphs are images, so the readable part
/// this port exposes and an oracle can assert is `#<namespaced tag>`.
///
/// This pin's `Tags::item_tags(ItemKey)` answers exactly the item tags the mod walks
/// for the item registry — "the same merged tags `is_in_tag` reads", never a partial
/// list — so no tag is invented and none is guessed from a name. Input order is the
/// game's, as upstream's sorted map discards it; the output is sorted and deduplicated.
pub fn tag_lines(tags: impl IntoIterator<Item = String>) -> Vec<String> {
    marked_lines("", tags)
}

/// One registry's readable tag lines: `<prefix>#<tag>`, sorted and deduplicated.
///
/// The empty prefix is the item registry (the 0.1.1 format, kept so its parsed
/// oracle is unchanged); `block:` and `fluid:` mark the block and fluid
/// registries. Upstream prints one line per tag with one glyph per registry the
/// tag belongs to (`TagInstance`); glyphs are images upstream ships, so this
/// port's parsed equivalent is one marked line per (registry, tag) — the same
/// information, distinguishable in text.
fn marked_lines(prefix: &str, tags: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut lines: Vec<String> = tags
        .into_iter()
        .map(|tag| format!("{prefix}#{tag}"))
        .collect();
    lines.sort_unstable();
    lines.dedup();
    lines
}

/// All readable tag rows for one stack: bare item rows, `block:` rows for the
/// block the item places, and `fluid:` rows for the fluid a bucket item holds.
///
/// `block_tags`/`fluid_tags` are `None` when the stack resolves to no such
/// registry entry (a non-block item has no block row, a non-bucket no fluid
/// row) or when the game's tag table is unavailable; those registries then
/// contribute nothing rather than a guessed line. Each group is sorted and
/// deduplicated; groups are concatenated item, block, fluid.
pub fn tag_rows(
    item_tags: Vec<String>,
    block_tags: Option<Vec<String>>,
    fluid_tags: Option<Vec<String>>,
) -> Vec<String> {
    let mut rows = marked_lines("", item_tags);
    if let Some(block_tags) = block_tags {
        rows.extend(marked_lines("block:", block_tags));
    }
    if let Some(fluid_tags) = fluid_tags {
        rows.extend(marked_lines("fluid:", fluid_tags));
    }
    rows
}

/// The fluid id a bucket item *candidate* names: `minecraft:water_bucket`
/// becomes `minecraft:water`.
///
/// The pin has no direct item-to-fluid read: it offers the reverse,
/// `TagsHost::fluid_bucket(fluid) -> item`. The glue confirms a candidate by
/// that reverse read (`fluid_bucket(candidate) == item`) before any fluid row
/// is emitted, so a candidate here is a search key, never evidence on its own.
/// An id without the `_bucket` suffix (including the empty `bucket` itself)
/// names no candidate.
pub fn bucket_fluid_candidate(item_id: &str) -> Option<String> {
    let stem = item_id.strip_suffix("_bucket")?;
    (!stem.is_empty()).then(|| stem.to_owned())
}

/// The probe command a harness sends: `/bat fuel <item>`, `/bat components <item>` or
/// `/bat tags <item>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Probe {
    FuelProbe(String),
    ComponentsProbe(String),
    TagsProbe(String),
    Unknown,
}

/// Parse the bare command text (no leading slash) into a probe.
pub fn parse_probe(line: &str) -> Probe {
    let Some(rest) = line.strip_prefix("bat ") else {
        return Probe::Unknown;
    };
    if let Some(item) = rest.strip_prefix("fuel ") {
        return Probe::FuelProbe(item.to_owned());
    }
    if let Some(item) = rest.strip_prefix("components ") {
        return Probe::ComponentsProbe(item.to_owned());
    }
    if let Some(item) = rest.strip_prefix("tags ") {
        return Probe::TagsProbe(item.to_owned());
    }
    Probe::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuel_coal_is_ticks_seconds_and_items() {
        assert_eq!(fuel_line(1600).as_deref(), Some("Fuel: 1600 t | 80 s | 8x"));
    }

    #[test]
    fn fuel_fractional_values_keep_java_short_decimals() {
        assert_eq!(fuel_line(100).as_deref(), Some("Fuel: 100 t | 5 s | 0.5x"));
        assert_eq!(
            fuel_line(150).as_deref(),
            Some("Fuel: 150 t | 7.5 s | 0.75x")
        );
        assert_eq!(
            fuel_line(2400).as_deref(),
            Some("Fuel: 2400 t | 120 s | 12x")
        );
    }

    #[test]
    fn fuel_non_positive_is_not_a_line() {
        assert_eq!(fuel_line(0), None);
        assert_eq!(fuel_line(-1), None);
    }

    #[test]
    fn gating_requires_advanced_tooltips() {
        assert_eq!(mode_for(false, true, false), Mode::None);
        assert_eq!(mode_for(false, false, true), Mode::None);
    }

    #[test]
    fn gating_shift_is_fuel_and_alt_wins_over_shift() {
        assert_eq!(mode_for(true, true, false), Mode::Fuel);
        assert_eq!(mode_for(true, true, true), Mode::Components);
    }

    #[test]
    fn gating_alt_is_components_and_bare_advanced_is_nothing() {
        assert_eq!(mode_for(true, false, true), Mode::Components);
        assert_eq!(mode_for(true, false, false), Mode::None);
    }

    #[test]
    fn component_lines_read_id_and_value_or_removal() {
        assert_eq!(
            component_line("minecraft:damage", Some("5")),
            "minecraft:damage=5"
        );
        assert_eq!(component_line("minecraft:lore", None), "!minecraft:lore");
    }

    #[test]
    fn probe_parses_both_families_and_refuses_other_lines() {
        assert_eq!(
            parse_probe("bat fuel minecraft:coal"),
            Probe::FuelProbe("minecraft:coal".into())
        );
        assert_eq!(
            parse_probe("bat components minecraft:stone"),
            Probe::ComponentsProbe("minecraft:stone".into())
        );
        assert_eq!(parse_probe("bat"), Probe::Unknown);
        assert_eq!(parse_probe("give minecraft:coal"), Probe::Unknown);
    }

    #[test]
    fn probe_keeps_a_namespaced_item_id() {
        let line = "bat components minecraft:diamond_sword";
        assert_eq!(
            parse_probe(line),
            Probe::ComponentsProbe("minecraft:diamond_sword".to_owned())
        );
    }

    #[test]
    fn tag_lines_are_sorted_namespaced_hash_lines() {
        let tags = vec!["minecraft:logs".to_owned(), "c:logs".to_owned()];
        assert_eq!(
            tag_lines(tags),
            vec!["#c:logs".to_owned(), "#minecraft:logs".to_owned()]
        );
    }

    #[test]
    fn tag_lines_are_empty_for_an_untagged_item() {
        assert!(tag_lines(Vec::new()).is_empty());
    }

    #[test]
    fn probe_parses_the_tag_family() {
        assert_eq!(
            parse_probe("bat tags minecraft:oak_log"),
            Probe::TagsProbe("minecraft:oak_log".into())
        );
    }

    #[test]
    fn tag_rows_water_bucket_has_a_fluid_row_and_its_item_rows() {
        let rows = tag_rows(
            vec!["minecraft:buckets".to_owned()],
            None,
            Some(vec![
                "minecraft:water".to_owned(),
                "minecraft:water_source".to_owned(),
            ]),
        );
        assert_eq!(
            rows,
            vec![
                "#minecraft:buckets".to_owned(),
                "fluid:#minecraft:water".to_owned(),
                "fluid:#minecraft:water_source".to_owned(),
            ]
        );
    }

    #[test]
    fn tag_rows_oak_planks_block_row_is_not_on_oak_log() {
        let planks = tag_rows(
            vec!["minecraft:planks".to_owned()],
            Some(vec!["minecraft:planks".to_owned()]),
            None,
        );
        assert!(planks.contains(&"block:#minecraft:planks".to_owned()));
        let log = tag_rows(
            vec!["minecraft:logs".to_owned()],
            Some(vec!["minecraft:logs".to_owned()]),
            None,
        );
        assert!(!log.contains(&"block:#minecraft:planks".to_owned()));
        assert!(log.contains(&"block:#minecraft:logs".to_owned()));
    }

    #[test]
    fn tag_rows_absent_block_and_fluid_emit_only_item_rows_sorted_deduped() {
        let rows = tag_rows(
            vec![
                "minecraft:logs".to_owned(),
                "c:logs".to_owned(),
                "minecraft:logs".to_owned(),
            ],
            None,
            None,
        );
        assert_eq!(
            rows,
            vec!["#c:logs".to_owned(), "#minecraft:logs".to_owned()]
        );
    }

    #[test]
    fn bucket_fluid_candidate_strips_the_bucket_suffix_only() {
        assert_eq!(
            bucket_fluid_candidate("minecraft:water_bucket").as_deref(),
            Some("minecraft:water")
        );
        assert_eq!(
            bucket_fluid_candidate("minecraft:lava_bucket").as_deref(),
            Some("minecraft:lava")
        );
        assert_eq!(bucket_fluid_candidate("minecraft:bucket"), None);
        assert_eq!(bucket_fluid_candidate("minecraft:oak_planks"), None);
        assert_eq!(bucket_fluid_candidate("bucket"), None);
    }
}
