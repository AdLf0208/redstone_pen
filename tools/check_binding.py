#!/usr/bin/env python3
"""Check that the track, relay and bridge blockstates bind every declared state.

Two modes:

- online (a `model-states.json` argument): reads the client's built state table
  (the e2e copies it to `/tmp/opencode/redstonepen-model-states.json`) and the
  content's blockstate JSONs. A state with no matching selector is "unbound"; a
  selector naming a property the block does not have is an error.
- offline (`--offline`, no client needed): enumerates the cartesian product of
  the properties the blockstate selectors name, and checks that every
  combination matches exactly one variant, that no selector names a property
  the block does not declare (its horizon block definition's
  `state_properties` plus the template's own properties), and that every
  referenced model file exists.
"""
import itertools
import json
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_STATES = Path("/tmp/opencode/redstonepen-model-states.json")
BLOCKS = [
    "redstonepen:track",
    "redstonepen:relay",
    "redstonepen:inverted_relay",
    "redstonepen:pulse_relay",
    "redstonepen:bistable_relay",
    "redstonepen:bridge_relay",
    "redstonepen:basic_gauge",
    "redstonepen:basic_lever",
]
# The content template each block derives its non-declared properties from.
TEMPLATE_PROPERTIES = {
    "minecraft:basalt": {"axis"},
    "minecraft:end_rod": {"facing"},
    "minecraft:glass": set(),
    "minecraft:lever": {"face", "facing", "powered"},
}


def key_matches(selector, state):
    if not selector:
        return True
    for clause in selector.split(","):
        name, _, value = clause.partition("=")
        if state.get(name) != value:
            return False
    return True


def check_selector_names(selector, state, block, where):
    names = set()
    if selector:
        for clause in selector.split(","):
            names.add(clause.partition("=")[0])
    for name in names:
        if name not in state:
            raise SystemExit(f"{block}: {where} selects unknown property {name}")


def blockstate_path(block):
    return ROOT / "assets/redstonepen/blockstates" / f"{block.split(':')[1]}.json"


def declared_properties(block):
    name = block.split(":")[1]
    definition = json.loads(
        (ROOT / "data/redstonepen/horizon/block" / f"{name}.json").read_text()
    )
    declared = set(definition.get("state_properties", {}))
    template = definition.get("template")
    declared |= TEMPLATE_PROPERTIES.get(template, set())
    return definition, declared


def property_values(definition, block_state_properties, prop, selector_values):
    spec = block_state_properties.get(prop)
    if spec is None:
        # A template property: its values are whatever the selectors use.
        return sorted(selector_values.get(prop, set()))
    if spec.get("type") == "boolean":
        return ["false", "true"]
    return sorted(spec.get("values", []))


def check_offline():
    failed = False
    for block in BLOCKS:
        variants = json.loads(blockstate_path(block).read_text())["variants"]
        definition, declared = declared_properties(block)
        state_properties = definition.get("state_properties", {})
        selector_values = {}
        for selector in variants:
            for clause in (selector.split(",") if selector else []):
                prop, _, value = clause.partition("=")
                if prop not in declared:
                    raise SystemExit(f"{block}: variant selects unknown property {prop}")
                selector_values.setdefault(prop, set()).add(value)
        names = sorted(declared)
        domains = [
            property_values(definition, state_properties, prop, selector_values)
            for prop in names
        ]
        combos = list(itertools.product(*domains))
        counts = [
            sum(
                1
                for selector in variants
                if key_matches(selector, dict(zip(names, combo)))
            )
            for combo in combos
        ]
        unbound = sum(1 for count in counts if count == 0)
        missing = sorted(
            {
                model
                for variant in variants.values()
                for model in [variant["model"]]
                if not (
                    ROOT
                    / "assets"
                    / model.split(":")[0]
                    / "models"
                    / f"{model.split(':')[1]}.json"
                ).is_file()
            }
        )
        print(
            f"{block}: {len(combos)} states, {len(variants)} variants, "
            f"{unbound} unbound, variant counts {dict(Counter(counts))}, "
            f"missing models: {missing}"
        )
        failed |= unbound != 0 or any(count != 1 for count in counts) or bool(missing)
    print("FAIL: a state did not bind" if failed else "PASS: every state binds")
    return 1 if failed else 0


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "--offline":
        return check_offline()
    states_path = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_STATES
    table = json.loads(states_path.read_text())
    failed = False
    for block in BLOCKS:
        entry = table.get(block)
        if entry is None:
            raise SystemExit(f"{block}: not in {states_path}")
        states = entry["states"]
        variants = json.loads(blockstate_path(block).read_text())["variants"]
        for selector in variants:
            check_selector_names(selector, states[0], block, "variant")
        counts = [
            sum(1 for selector in variants if key_matches(selector, state))
            for state in states
        ]
        unbound = sum(1 for count in counts if count == 0)
        print(
            f"{block}: {len(states)} states, {len(variants)} variants, "
            f"{unbound} unbound, variant counts {dict(Counter(counts))}"
        )
        failed |= unbound != 0 or any(count != 1 for count in counts)
    print("FAIL: a state did not bind" if failed else "PASS: every state binds")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
