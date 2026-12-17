#!/usr/bin/env bash
# In-game proof for Better Advanced Tooltips (client tier, first publication 0.1.0).
#
# The mod adds parsed lines to item tooltips. The pin's `item_tooltip` hook exposes
# `lines: Vec<(Text, u32)>` (readable text), and `ClientHost::modifiers` exposes the
# exact Shift/Alt bits, so this port needs no screenshot: a client probe command runs
# the very same pure rules as the tooltip hook and reports the line into client chat,
# which `horizon-ctl messages` reads back as parsed text.
#
# Legs (all on a launcher-built game that carries this package):
#   * fuel        `/bat fuel minecraft:coal` -> exact `Fuel: 1600 t | 80 s | 8x`;
#   * fuel-empty  `/bat fuel minecraft:stone` -> no Fuel line (non-fuel control);
#   * components  `/bat components minecraft:diamond_sword` -> `minecraft:custom_name=Probe Blade`;
#   * comp-empty  `/bat components no_such:item` -> no component line (unknown id refused);
#   * tags        `/bat tags minecraft:oak_log` -> `#minecraft:logs` (shift branch, `:135-191`);
#   * tags-other  `/bat tags minecraft:oak_planks` -> `#minecraft:planks` but NO `#minecraft:logs`
#                 (per-item enumeration: the answer is the item's own tags, not a constant list);
#   * tags-bad    `/bat tags no_such:item` -> no `#` line (unknown id refused).
#   * blktags     `/bat tags minecraft:oak_planks` -> `block:#minecraft:planks`;
#                 `/bat tags minecraft:oak_log` -> `block:#minecraft:logs` and NO
#                 `block:#minecraft:planks` (0.1.3 block rows, per-item);
#   * flu        `/bat tags minecraft:water_bucket` -> `fluid:#minecraft:water`
#                 plus bare item rows, and no `block:` row (0.1.3 fluid rows).
#   * prototype  `/bat prototype minecraft:stone` -> `minecraft:max_stack_size=64`
#                 plus `minecraft:rarity=common`, and NO `minecraft:max_damage=…`
#                 row (stone lacks it; Shift+Alt branch, upstream `:91-110`).
#                 Expected values derived BEFORE playing from the prepared 26.3
#                 `items.json` stone prototype (13 components).
#   * proto-patch `/bat prototypepatch minecraft:stone` (patch writes
#                 `max_stack_size=32`) -> NO `minecraft:max_stack_size=64` row,
#                 other defaults still print (patched components excluded, `:95`).
#   * ent-blocked `/bat tags minecraft:pig_spawn_egg` and `minecraft:stick` -> NO
#                 `entity:` row. The entity-type read exists (prototype
#                 `minecraft:entity_data`), but the pin has no entity-tag enumeration
#                 (`Tags::entity_type_tags` absent), so the row stays unlisted:
#                 blocked(Tags::entity_type_tags). This leg must FAIL the day an
#                 `entity:` row appears, forcing the notes/gap update.
#   * reg-blocked `/bat tags <carrier>` for minecraft:diamond_sword, goat_horn,
#                 painting and white_banner -> NO `enchantment:`/`instrument:`/
#                 `painting_variant:`/`banner_pattern:` row: there is no
#                 per-registry tag-name listing at the pin, so those upstream
#                 walks stay unlisted. Expected rows if one ever arrives are
#                 derived in the leg; it must FAIL the day one appears.
#   * remove-line `/bat tooltip <item>` and `/bat tabs <item>` -> NO line-removal
#                 report (`removed:`/`components-count:`/`creative-tab:`):
#                 remove_component_count_tooltip is blocked(no tooltip-line
#                 identity) and remove_creative_tab_tooltip is
#                 blocked(no creative-tab tooltip hook). A future implementation
#                 must report its rows through a probe; this tripwire FAILS the
#                 day one appears, forcing the blocked record to be revisited.
# CONTROL_GAME adds a differential leg: the same Nightly WITHOUT the package knows
# no `/bat` and emits no line, so a green run cannot come from the engine.
# SELFTEST=1 inverts the fuel and tag assertions (coal must emit NO line, oak_log MUST
# emit none): the run MUST fail,
# which is the fail-capability proof. Every run's last line is `EXIT:<status>`.
set -uo pipefail

CLONE=${CLONE:-$PWD}
PORT=${PORT:-$CLONE}
CTL=${CTL:-$PORT/target/horizon-cargo/fast/horizon-ctl}
GAME=${GAME:-$PORT/target/horizon-cargo/fast/horizon-client}
CONTROL_GAME=${CONTROL_GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
SOCK=${SOCK:-/tmp/opencode/betteradvancedtooltips-e2e.sock}
SELFTEST=${SELFTEST:-0}

[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -x "$GAME" ] || { echo "missing launcher-built game: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }

SCRATCH=$(mktemp -d /tmp/opencode/bat-home.XXXXXX)
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
mkdir -p "$(dirname "$SOCK")"
rm -f "$SOCK"
cd "$SCRATCH"

ctl() { "$CTL" --socket "$SOCK" "$@"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "PASS: $*"; }
say() { echo "== $*"; }

cleanup() {
    local status=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    rm -rf "$SCRATCH" || true
    # The last line of every log: check-e2e-logs.py reads it as the verdict.
    echo "EXIT:$status"
}
trap cleanup EXIT

launch() { # launch WORLD [GAME]
    local game=${2:-$GAME}
    rm -f "$SOCK"
    "$CTL" --socket "$SOCK" launch \
        --game "$game" --world "$1" --seed 20261105 --creative --offscreen --wait \
        --game-dir "$SCRATCH/game" --resources "$RES"
    ctl wait-ready 180
}

# Send one probe command through the player's chat (a native mod command needs
# `ctl chat`, not `ctl command`). Chat history is never cleared, so diff the
# message list before and after and return only the lines this call added: that
# is what makes the "no line" control assertions non-vacuous.
probe() { # probe <full command without slash>
    local before after
    before=$(ctl messages 100 | jq -c '.chat')
    echo "== ctl chat \"/$1\"" >&2
    ctl chat "/$1"
    ctl wait 2
    after=$(ctl messages 100 | jq -c '.chat')
    echo "ctl messages before -> $before" >&2
    echo "ctl messages after  -> $after" >&2
    jq -r -n --argjson b "$before" --argjson a "$after" '
        ($b | group_by(.) | map({k: .[0], n: length})) as $B
        | ($a | group_by(.) | map({k: .[0], n: length})) as $A
        | [ $A[] | . as $x
            | (($B | map(select(.k == $x.k)) | .[0].n) // 0) as $bn
            | range(0; $x.n - $bn) | $x.k ]
        | .[]'
}

# --- modded game ---------------------------------------------------------------
say "launch (creative, offscreen, the package compiled into the game)"
launch BatE2E

say "family: fuel tooltip (F3+H + Shift)"
out=$(probe 'bat fuel minecraft:coal')
echo "$out"
if printf '%s\n' "$out" | grep -Fq 'Fuel: 1600 t | 80 s | 8x'; then
    if [ "$SELFTEST" = 1 ]; then
        fail "selftest: coal emitted the fuel line; the inverted assertion (must be absent) fails as required (selftest, must fail)"
    fi
    pass "parsed fuel line present: 'Fuel: 1600 t | 80 s | 8x'"
else
    if [ "$SELFTEST" = 1 ]; then
        pass "selftest: coal emitted no fuel line, the inverted assertion holds"
    else
        fail "coal emitted no parsed fuel line (expected 'Fuel: 1600 t | 80 s | 8x')"
    fi
fi

say "control: a vanilla item with no burn time emits no fuel line"
out=$(probe 'bat fuel minecraft:stone')
echo "$out"
if printf '%s\n' "$out" | grep -Fq 'Fuel:'; then
    fail "a non-fuel vanilla item emitted a fuel line"
else
    pass "non-fuel control emitted no fuel line"
fi

say "family: component tooltip (F3+H + Alt)"
out=$(probe 'bat components minecraft:diamond_sword')
echo "$out"
if printf '%s\n' "$out" | grep -Fq 'minecraft:custom_name=Probe Blade'; then
    pass "parsed component line present: 'minecraft:custom_name=Probe Blade'"
else
    if [ "$SELFTEST" = 1 ]; then
        pass "selftest: the component line is absent, as inverted"
    else
        fail "a patched component emitted no parsed line (expected 'minecraft:custom_name=Probe Blade')"
    fi
fi

say "control: an unknown item id is refused and emits no component line"
out=$(probe 'bat components no_such:item')
echo "$out"
if printf '%s\n' "$out" | grep -Eq 'minecraft:custom_name=|![a-z_]+:'; then
    fail "an unknown item id emitted a component line"
else
    pass "unknown-id control emitted no component line"
fi

say "family: tag tooltip (F3+H + Shift, upstream :135-191)"
out=$(probe 'bat tags minecraft:oak_log')
echo "$out"
if printf '%s\n' "$out" | grep -Fxq '#minecraft:logs'; then
    if [ "$SELFTEST" = 1 ]; then
        fail "selftest: oak_log emitted tag lines; the inverted assertion (must be absent) fails as required (selftest, must fail)"
    fi
    pass "parsed tag line present: '#minecraft:logs'"
else
    if [ "$SELFTEST" = 1 ]; then
        pass "selftest: oak_log emitted no tag line, the inverted assertion holds"
    else
        fail "oak_log emitted no parsed tag line (expected '#minecraft:logs')"
    fi
fi

say "differential: a different item answers its own tags, not a constant list"
# Every item in 26.3 carries at least one tag, so "an untagged item" is not a control
# that exists: the honest differential is a second item whose tag set differs from the
# first. `oak_planks` is in `#minecraft:planks` and not in `#minecraft:logs`, while
# `oak_log` is the reverse — a fixed/guessed list cannot satisfy both legs.
out=$(probe 'bat tags minecraft:oak_planks')
echo "$out"
if ! printf '%s\n' "$out" | grep -Fxq '#minecraft:planks'; then
    fail "oak_planks emitted no '#minecraft:planks' tag line"
elif printf '%s\n' "$out" | grep -Fxq '#minecraft:logs'; then
    fail "oak_planks emitted '#minecraft:logs' — the tag set is not per-item"
else
    pass "oak_planks emitted '#minecraft:planks' and not '#minecraft:logs' (per-item tags)"
fi

say "family: block tag rows (0.1.3, Tags::block_tags via Host::item_block)"
# The oak_planks output above must carry its block row, marked `block:`; the
# item rows stay bare, so the bare-# assertions above still read the item walk.
if printf '%s\n' "$out" | grep -Fxq 'block:#minecraft:planks'; then
    pass "oak_planks emitted the block-marked row 'block:#minecraft:planks'"
else
    fail "oak_planks emitted no 'block:#minecraft:planks' row"
fi

say "differential: oak_log has its own block row and not the planks block row"
out=$(probe 'bat tags minecraft:oak_log')
echo "$out"
if printf '%s\n' "$out" | grep -Fxq 'block:#minecraft:planks'; then
    fail "oak_log emitted 'block:#minecraft:planks' — the block row is not per-item"
elif ! printf '%s\n' "$out" | grep -Fxq 'block:#minecraft:logs'; then
    fail "oak_log emitted no 'block:#minecraft:logs' row"
else
    pass "oak_log emitted 'block:#minecraft:logs' and not 'block:#minecraft:planks' (per-item block rows)"
fi

say "family: fluid tag rows (0.1.3, Tags::fluid_tags via the confirmed bucket fluid)"
out=$(probe 'bat tags minecraft:water_bucket')
echo "$out"
if printf '%s\n' "$out" | grep -Fxq 'fluid:#minecraft:water'; then
    if [ "$SELFTEST" = 1 ]; then
        fail "selftest: water_bucket emitted the fluid row; the inverted assertion (must be absent) fails as required (selftest, must fail)"
    fi
    pass "parsed fluid row present: 'fluid:#minecraft:water'"
else
    if [ "$SELFTEST" = 1 ]; then
        pass "selftest: water_bucket emitted no fluid row, the inverted assertion holds"
    else
        fail "water_bucket emitted no 'fluid:#minecraft:water' row"
    fi
fi
if ! printf '%s\n' "$out" | grep -Eq '^#[a-z_]+:'; then
    fail "water_bucket emitted no bare item tag row alongside its fluid row"
else
    pass "water_bucket also emitted bare item tag rows"
fi
if printf '%s\n' "$out" | grep -q '^block:'; then
    fail "water_bucket emitted a block row — a bucket places no block"
else
    pass "water_bucket emitted no block row"
fi

say "family: prototype components (F3+H + Shift+Alt, upstream :91-110)"
# The expected rows were derived BEFORE playing from the prepared 26.3
# items.json: minecraft:stone's prototype carries max_stack_size=64 and
# rarity="common" among its 13 components, and no max_damage at all. The ids
# themselves come from the game's data-component registry listing at run time
# (registry_entries + item_default_component), never from a list in this port.
out=$(probe 'bat prototype minecraft:stone')
echo "$out"
if printf '%s\n' "$out" | grep -Fxq 'minecraft:max_stack_size=64'; then
    if [ "$SELFTEST" = 1 ]; then
        fail "selftest: plain stone emitted prototype defaults; the inverted assertion (must be absent) fails as required (selftest, must fail)"
    fi
    pass "parsed prototype line present: 'minecraft:max_stack_size=64'"
else
    if [ "$SELFTEST" = 1 ]; then
        pass "selftest: plain stone emitted no prototype line, the inverted assertion holds"
    else
        fail "plain stone emitted no prototype default (expected 'minecraft:max_stack_size=64')"
    fi
fi
if ! printf '%s\n' "$out" | grep -Fxq 'minecraft:rarity=common'; then
    fail "plain stone emitted no 'minecraft:rarity=common' prototype row"
else
    pass "plain stone also emitted 'minecraft:rarity=common'"
fi
if printf '%s\n' "$out" | grep -q '^minecraft:max_damage='; then
    fail "stone emitted a max_damage prototype row — stone has no max_damage component"
else
    pass "stone emitted no max_damage prototype row (a lacking component is silent)"
fi

say "patched exclusion: a patched component prints no prototype row (upstream :95)"
out=$(probe 'bat prototypepatch minecraft:stone')
echo "$out"
if printf '%s\n' "$out" | grep -Fxq 'minecraft:max_stack_size=64'; then
    fail "a stack patched with max_stack_size=32 still printed the prototype row 'minecraft:max_stack_size=64'"
elif printf '%s\n' "$out" | grep -Fxq 'minecraft:max_stack_size=32'; then
    fail "the prototype rows printed the patch value 'minecraft:max_stack_size=32' — patched rows are the components family's, not prototype rows"
elif ! printf '%s\n' "$out" | grep -Fxq 'minecraft:rarity=common'; then
    fail "the patched stack emitted no other prototype default (expected 'minecraft:rarity=common')"
else
    pass "patched max_stack_size excluded from prototype rows; other defaults still print"
fi

say "blocked: no entity: row for a spawn egg or a non-egg (blocked(Tags::entity_type_tags))"
# Pin data (prepared 26.3 tags/entity_type) puts minecraft:pig in exactly
# can_equip_saddle, dismounts_underwater and followable_friendly_mobs, so a future
# entity row for pig_spawn_egg must print those three marked rows. Today the pin
# exposes no entity-tag enumeration, so NO entity: row may appear for the egg or
# for stick; if one does, this leg fails and the blocked record must be revisited.
out=$(probe 'bat tags minecraft:pig_spawn_egg')
echo "$out"
if printf '%s\n' "$out" | grep -q '^entity:'; then
    fail "pig_spawn_egg emitted an entity: row — blocked(Tags::entity_type_tags) no longer holds; update notes.md/coverage"
else
    pass "pig_spawn_egg emitted no entity: row (entity piece blocked, as recorded)"
fi
out=$(probe 'bat tags minecraft:stick')
echo "$out"
if printf '%s\n' "$out" | grep -q '^entity:'; then
    fail "stick emitted an entity: row"
else
    pass "stick emitted no entity: row"
fi

say "blocked: no enchantment:/instrument:/painting_variant:/banner_pattern: rows (no per-registry tag-name listing)"
# Derived before playing from the prepared 26.3 tag data, if a listing ever
# arrives: minecraft:sharpness -> enchantment:#minecraft:exclusive_set/damage,
# #minecraft:non_treasure, #minecraft:tooltip_order; minecraft:ponder_goat_horn
# -> instrument:#minecraft:regular_goat_horns; minecraft:kebab ->
# painting_variant:#minecraft:placeable; minecraft:creeper ->
# banner_pattern:#minecraft:pattern_item/creeper. Today Tags enumerates only
# item/block/fluid tags (Tags::item_tags/block_tags/fluid_tags), and named
# membership would need a hard-coded tag list, so no such row may appear for
# these carriers; the leg fails the day one does.
for carrier in minecraft:diamond_sword minecraft:goat_horn minecraft:painting minecraft:white_banner; do
    out=$(probe "bat tags $carrier")
    echo "$out"
    if printf '%s\n' "$out" | grep -Eq '^(enchantment|instrument|painting_variant|banner_pattern):'; then
        fail "$carrier emitted a registry-marked tag row — the blocked record must be revisited; update notes.md/coverage"
    else
        pass "$carrier emitted no enchantment:/instrument:/painting_variant:/banner_pattern: row (blocked, as recorded)"
    fi
done

say "control: an unknown item id is refused and emits no tag line"
out=$(probe 'bat tags no_such:item')
echo "$out"
if printf '%s\n' "$out" | grep -q '^#'; then
    fail "an unknown item id emitted a tag line"
else
    pass "unknown-id control emitted no tag line"
fi

say "blocked: no line-removal report for the deferred remove-line options"
# remove_component_count_tooltip -> blocked(no tooltip-line identity): the finished
# lines list is only (Text, colour); the count line is a localized literal and the
# count is engine-private. remove_creative_tab_tooltip -> blocked(no creative-tab
# tooltip hook): the tab lines are spliced into the drawn tooltip AFTER item_tooltip,
# and the client host has no creative-tab listing. Neither probe mode exists today;
# a future implementation must report rows through a probe, and the reserved marker
# names below make that appearance fail this leg.
for mode in tooltip tabs; do
    out=$(probe "bat $mode minecraft:diamond_sword")
    echo "$out"
    if printf '%s\n' "$out" | grep -Eq '^(removed|components-count|creative-tab):'; then
        fail "$mode emitted a line-removal report row — the blocked record must be revisited; update notes.md/coverage"
    else
        pass "$mode emitted no line-removal report (blocked, as recorded)"
    fi
done

# --- differential leg ----------------------------------------------------------
if [ -n "$CONTROL_GAME" ]; then
    say "differential: the same Nightly built WITHOUT this package"
    launch BatControl "$CONTROL_GAME"
    out=$(probe 'bat fuel minecraft:coal')
    echo "$out"
    if printf '%s\n' "$out" | grep -Fq 'Fuel:'; then
        fail "the unmodded game emitted the fuel line — the assertion is vacuous"
    else
        pass "unmodded control emitted no fuel line"
    fi
    out=$(probe 'bat tags minecraft:water_bucket')
    echo "$out"
    if printf '%s\n' "$out" | grep -q '^#\|^block:#\|^fluid:#'; then
        fail "the unmodded game emitted a tag row — the tag assertions are vacuous"
    else
        pass "unmodded control emitted no tag row (no /bat path, nothing for the block/fluid rows)"
    fi
    out=$(probe 'bat prototype minecraft:stone')
    echo "$out"
    if printf '%s\n' "$out" | grep -q '^minecraft:'; then
        fail "the unmodded game emitted a prototype row — the prototype assertions are vacuous"
    else
        pass "unmodded control emitted no prototype row (no /bat path)"
    fi
fi

pass "all tooltip families asserted from parsed in-game text (fuel, components, prototype components, item/block/fluid tags; entity row blocked(Tags::entity_type_tags), absence asserted)"
