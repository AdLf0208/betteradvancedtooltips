//! Better Advanced Tooltips for Horizon — the one `impl Hooks` at the crate root.
//!
//! The rules live in [`runtime`] and have no `mod_api` type. This file only reads the
//! game (advanced flag, Shift/Alt bits, burn time, the stack's component patch) and
//! writes the parsed lines back into the tooltip or, for the probe command, the
//! client chat so a harness can assert them.
//!
//! Upstream `BATClientEventHandler.onItemTooltip` only acts in F3+H mode: Alt adds
//! one line per patched component, and with Shift as well one line per prototype
//! (default) component the patch does not mention (`:91-110`); Shift alone adds
//! the fuel line and the tag lines. The
//! pin exposes `advanced`/`creative` on the hook and the exact Shift/Alt bits on the
//! client host, so that gating is preserved. The item-tag lines are read through
//! `Tags::item_tags`, which enumerates every tag the item is in (never a partial
//! list); only upstream's registry glyph images are not shipped, because the
//! readable part of a tag line is `#<tag>` (see notes.md). Since 0.1.3 the Shift
//! branch also adds the block rows of the block the item places and the fluid
//! rows of a bucket's fluid, marked `block:`/`fluid:` in the readable text.

pub mod runtime;

use mod_api::{
    self, ClientHost, ClientModifiers, Command, CommandEvent, Compound, Flow, Hooks, Identifier,
    ItemKey, ItemStack, ItemTooltipEvent, RegisterClientCommandsEvent, Tag, Text,
};

/// GLFW modifier bits, as `ClientModifiers` documents them.
const SHIFT: u32 = 1;
const ALT: u32 = 4;

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// A client command the probe can type. Registering it makes chat complete it;
    /// the `command` hook below answers it before the game's own dispatcher runs.
    fn register_client_commands(
        &self,
        _host: &mut dyn ClientHost,
        event: &mut RegisterClientCommandsEvent<'_>,
    ) {
        event
            .commands
            .push(Command::new("bat <mode:word> <item:word>"));
    }

    /// `/bat fuel <item>` and `/bat components <snbt>` report the exact line the
    /// tooltip hook would append, into this client's chat, so `horizon-ctl messages`
    /// can assert parsed text. A plain string is not a rendered image.
    fn command(&self, host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
        let lines = match runtime::parse_probe(event.command) {
            runtime::Probe::FuelProbe(item) => probe_fuel(host, &item),
            runtime::Probe::ComponentsProbe(snbt) => probe_components(host, &snbt),
            runtime::Probe::TagsProbe(item) => probe_tags(host, &item),
            runtime::Probe::PrototypeProbe(item) => probe_prototype(host, &item, false),
            runtime::Probe::PrototypePatchProbe(item) => probe_prototype(host, &item, true),
            runtime::Probe::Unknown => return Flow::Continue,
        };
        for line in lines {
            let _ = host.chat_line(Text::literal(line));
        }
        Flow::Cancel
    }

    /// The mod's real behaviour: append the family's lines to the finished tooltip.
    fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        let modifiers: ClientModifiers = host.modifiers();
        let shift = modifiers.bits & SHIFT != 0;
        let alt = modifiers.bits & ALT != 0;
        match runtime::mode_for(event.advanced, shift, alt) {
            runtime::Mode::None => {}
            runtime::Mode::Fuel => {
                let ticks = host.item_burn_time(event.stack.item()).unwrap_or(0);
                if let Some(line) = runtime::fuel_line(ticks) {
                    event.lines.push((Text::literal(line), u32::MAX));
                }
                // The tag lines upstream adds in the same Shift branch (`:135-191`).
                for line in tags_for(host, event.stack.item()) {
                    event.lines.push((Text::literal(line), u32::MAX));
                }
            }
            runtime::Mode::Components => {
                for line in component_lines(event.stack) {
                    event.lines.push((Text::literal(line), u32::MAX));
                }
                // Shift+Alt (`:91-110`): after the patched rows, the prototype
                // defaults the patch does not mention.
                if shift {
                    for line in prototype_lines_for(host, event.stack) {
                        event.lines.push((Text::literal(line), u32::MAX));
                    }
                }
            }
        }
    }
}

/// Resolve an item id to a burn-time probe. An unresolvable id yields no line, the
/// same as a non-fuel item, so the harness can pair it with a burnable control.
fn probe_fuel(host: &dyn ClientHost, item: &str) -> Vec<String> {
    let Ok(id) = Identifier::parse(item) else {
        return Vec::new();
    };
    let Some(key) = host.item_key(&id) else {
        return Vec::new();
    };
    runtime::fuel_line(host.item_burn_time(key).unwrap_or(0))
        .into_iter()
        .collect()
}

/// Report the patched components of a stack with one known patch, so the
/// component family has the same parsed in-game oracle as the fuel family.
///
/// `minecraft:damage` lives in the stack's dedicated damage field, not its
/// `Components` patch (SDK `item_stack.rs:387-399`), so the probe writes a
/// `minecraft:custom_name` string instead: that produces a genuine patch that
/// `ItemStack::components()` exposes to the very same `component_lines` the
/// tooltip hook calls.
fn probe_components(host: &dyn ClientHost, item: &str) -> Vec<String> {
    let Ok(id) = Identifier::parse(item) else {
        return Vec::new();
    };
    let Some(key) = host.item_key(&id) else {
        return Vec::new();
    };
    let Some(mut stack) = ItemStack::new(key, 1) else {
        return Vec::new();
    };
    let patch: Compound = [(
        "minecraft:custom_name".into(),
        Tag::String("Probe Blade".into()),
    )]
    .into_iter()
    .collect();
    if stack.set_components(patch).is_err() {
        return Vec::new();
    }
    component_lines(&stack)
}

/// Report the item tags of a stack, so the tag family has the same parsed in-game
/// oracle as the fuel and component families.
///
/// `Tags::item_tags` answers every item tag the item is in, over the same merged tags
/// `is_in_tag` reads and never a partial list (`tags.rs:85`), which is exactly what
/// upstream walks for the item registry. An unresolvable id, or a client whose
/// authoritative tags are not applied yet (`None`), emits no line.
fn probe_tags(host: &dyn ClientHost, item: &str) -> Vec<String> {
    let Ok(id) = Identifier::parse(item) else {
        return Vec::new();
    };
    let Some(key) = host.item_key(&id) else {
        return Vec::new();
    };
    tags_for(host, key)
}

/// Report the prototype (default) components of a stack, so the Shift+Alt
/// family has the same parsed in-game oracle as the other families.
///
/// `/bat prototype <item>` builds a plain stack (empty patch): every default
/// component of the item prints. `/bat prototypepatch <item>` first writes a
/// `minecraft:max_stack_size=32` patch, so the excluded-default leg can assert
/// the prototype row for that component is gone (upstream `:95`) while the
/// other defaults still print.
fn probe_prototype(host: &dyn ClientHost, item: &str, patched: bool) -> Vec<String> {
    let Ok(id) = Identifier::parse(item) else {
        return Vec::new();
    };
    let Some(key) = host.item_key(&id) else {
        return Vec::new();
    };
    let Some(mut stack) = ItemStack::new(key, 1) else {
        return Vec::new();
    };
    if patched {
        let patch: Compound = [("minecraft:max_stack_size".into(), Tag::Int(32))]
            .into_iter()
            .collect();
        if stack.set_components(patch).is_err() {
            return Vec::new();
        }
    }
    prototype_lines_for(host, &stack)
}

/// The prototype-component lines for a stack: every default component of its
/// item that the stack's patch does not mention (upstream `:91-110`).
///
/// The pin has no enumeration of one item's defaults in a single call, so the
/// component ids come from the game's own registry listing
/// (`KeysHost::registry_entries("minecraft:data_component_type")`, side both)
/// and each id is read back with the one-by-id
/// `ItemsHost::item_default_component` — `None` where the item lacks the
/// component, which stays silent. No component id is hard-coded; the only
/// literal is the registry's name. The patch filter mirrors upstream's
/// `getPatch(type) == null`: patch keys name a value (`id`) or a removal
/// (`!id`), and a stored damage override lives outside the patch map in this
/// SDK, so it counts as a patched `minecraft:damage`.
fn prototype_lines_for(host: &dyn ClientHost, stack: &ItemStack) -> Vec<String> {
    let item = stack.item();
    let prototype: Vec<(String, String)> = component_type_ids(host)
        .iter()
        .filter_map(|component| {
            host.item_default_component(item, component)
                .map(|value| (component.clone(), tag_text(&value)))
        })
        .collect();
    runtime::prototype_lines(prototype, patch_ids_for(stack))
}

/// The component ids the stack's patch mentions, normalized for the filter:
/// removals lose their `!`, and a stored numeric damage override counts as
/// `minecraft:damage` (the SDK keeps it out of the patch map).
fn patch_ids_for(stack: &ItemStack) -> Vec<String> {
    let mut ids: Vec<String> = stack
        .components()
        .map(|components| {
            components
                .as_nbt()
                .keys()
                .map(|id| id.to_string_lossy().trim_start_matches('!').to_owned())
                .collect()
        })
        .unwrap_or_default();
    if stack.damage_component().is_some() {
        ids.push("minecraft:damage".to_owned());
    }
    ids
}

/// Every registered data-component type id, from the game's registry listing,
/// cached after the first non-empty answer (the registry is fixed once
/// defaults bind; an unavailable answer is retried next tooltip instead of
/// being cached as empty).
fn component_type_ids(host: &dyn ClientHost) -> Vec<String> {
    static COMPONENT_TYPE_IDS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    if let Some(ids) = COMPONENT_TYPE_IDS.get() {
        return ids.clone();
    }
    let ids: Vec<String> = host
        .registry_entries("minecraft:data_component_type")
        .map(|entries| entries.iter().map(ToString::to_string).collect())
        .unwrap_or_default();
    if !ids.is_empty() {
        let _ = COMPONENT_TYPE_IDS.set(ids.clone());
    }
    ids
}

/// The item's tag lines, read through `Tags::item_tags` and named by `Tags::name`.
///
/// `TagKey` is an opaque slot, so `Tags::name` is the documented way back to the
/// namespaced name (`minecraft:logs`, `c:logs`) upstream prints. An unavailable tag
/// table answers `None` and yields no line rather than a guessed one.
fn tags_for(host: &dyn ClientHost, item: ItemKey) -> Vec<String> {
    let tags_service = host.tags();
    let Some(tags) = tags_service.item_tags(item) else {
        return Vec::new();
    };
    let item_names: Vec<String> = tags
        .iter()
        .filter_map(|key| tags_service.name(*key))
        .map(|id| id.to_string())
        .collect();
    // The block the item places (`BlockItem.getBlock`): a BlockItem's block
    // rows, upstream's block walk (`:135-191`). None for an item that places
    // no block — then there is no block row to print.
    let block_names = host.item_block(item).and_then(|block| {
        tags_service
            .block_tags(block)
            .map(|keys| tag_names(tags_service, &keys))
    });
    runtime::tag_rows(item_names, block_names, fluid_tag_names(host, item))
}

/// The fluid tag names of a bucket item, or `None` when the item holds no
/// fluid.
///
/// The pin's only item-to-fluid path is the reverse read
/// `Host::fluid_bucket(fluid) -> item` plus `Host::fluid_key(fluid)`: the
/// candidate fluid id is the item id minus its `_bucket` suffix, and a fluid
/// row is emitted only when the game itself confirms that candidate's bucket
/// is this item. A bucket whose fluid is not named by that stem (or a
/// `milk_bucket`, whose candidate names no fluid) gets no fluid row — listed
/// nowhere rather than guessed.
fn fluid_tag_names(host: &dyn ClientHost, item: ItemKey) -> Option<Vec<String>> {
    let candidate = runtime::bucket_fluid_candidate(&item.id(host))?;
    if host.fluid_bucket(&candidate) != Some(item) {
        return None;
    }
    let fluid = host.fluid_key(&candidate)?;
    let tags_service = host.tags();
    tags_service
        .fluid_tags(fluid)
        .map(|keys| tag_names(tags_service, &keys))
}

/// Name each tag key through `Tags::name`, dropping a key with no name.
fn tag_names(tags_service: &dyn mod_api::Tags, keys: &[mod_api::TagKey]) -> Vec<String> {
    keys.iter()
        .filter_map(|key| tags_service.name(*key))
        .map(|id| id.to_string())
        .collect()
}

/// The readable part of each patched component on a stack, in the component id's
/// canonical order (`Components::as_nbt` is a `BTreeMap`, like upstream's sorted map).
fn component_lines(stack: &ItemStack) -> Vec<String> {
    let Some(components) = stack.components() else {
        return Vec::new();
    };
    components
        .as_nbt()
        .iter()
        .map(|(id, value)| runtime::component_line(&id.to_string_lossy(), Some(&tag_text(value))))
        .collect()
}

/// A component value as plain text. The NBT leaves are the readable ones; a nested
/// compound/list is reported by its kind, as upstream's pretty component would show
/// a structured value rather than a single scalar.
fn tag_text(tag: &Tag) -> String {
    match tag {
        Tag::Byte(value) => value.to_string(),
        Tag::Short(value) => value.to_string(),
        Tag::Int(value) => value.to_string(),
        Tag::Long(value) => value.to_string(),
        Tag::Float(bits) => f32::from_bits(*bits).to_string(),
        Tag::Double(bits) => f64::from_bits(*bits).to_string(),
        Tag::String(value) => value.to_string_lossy(),
        Tag::End => "end".to_owned(),
        Tag::ByteArray(_) => "byte_array".to_owned(),
        Tag::List(_) => "list".to_owned(),
        Tag::Compound(_) => "compound".to_owned(),
        Tag::IntArray(_) => "int_array".to_owned(),
        Tag::LongArray(_) => "long_array".to_owned(),
    }
}
