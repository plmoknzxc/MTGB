"""Offline SA migration inventory. No report changes duel eligibility."""
import argparse
from collections import Counter, defaultdict
import csv
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

from audit_printings import audit
from token_events import ACTION_TOKENS
from flashback_spells import MAKERS

from catalog import ARTIFACT_TOKENS, ASSETS, HERE, build, write
from evasion import COLOR_PROTECTION
from auto_family import profile


FLASHBACK_CREATURE_TOKENS = frozenset(row["key"] for row in MAKERS.values())


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encode(obj):
    return json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def _activated_only(text, name):
    """Only discard a trigger tag if every path to this SVar starts at an activation."""
    incoming = {}
    for line in text.splitlines():
        if not line.startswith(("A:", "T:", "R:", "S:", "SVar:")):
            continue
        owner = line.split(":", 2)[1] if line.startswith("SVar:") else None
        for field in line.split("|"):
            key, sep, value = field.partition("$")
            if sep and key.strip() in {"SubAbility", "Choices", "Execute", "RepeatSubAbility",
                                       "TrueSubAbility", "FalseSubAbility", "AddAbility", "AddTrigger"}:
                for ref in value.split(","):
                    incoming.setdefault(ref.strip(), []).append((owner, line.startswith("A:AB$")))
    def exclusively_active(node, path):
        if node in path or node not in incoming:
            return False
        return all(active or (parent is not None and exclusively_active(parent, path | {node}))
                   for parent, active in incoming[node])
    return exclusively_active(name, set())


def features(text):
    """Structural hints only. Keep the source fingerprint separate from this lossy grouping."""
    # Keep the original source hash for admission, but exercise the effective
    # ability (e.g. encore is granted by Pump, not by animating a permanent).
    if text.startswith("Name:"):
        name = text.partition("\n")[0][5:].strip()
        from zone_corrections import PATCHES, corrected
        if name in PATCHES:
            import field_profiles, mesa_profiles, peak_profiles, spire_profiles
            field = field_profiles.cases().get(name) or mesa_profiles.cases().get(name) or peak_profiles.cases().get(name) or spire_profiles.cases().get(name)
            if field and digest(text.encode()) == field["script_sha256"]:
                text = corrected(name, text)
                if digest(text.encode()) != field["trial_sha256"]:
                    raise ValueError("Recheck field correction for " + name)
    labels = ["effect:AutoKeyword"] if profile(text) else []
    for row in text.splitlines():
        row = row.strip()
        if not row or row.startswith("#") or row == "ALTERNATE":
            continue
        key, _, body = row.partition(":")
        if key in {"Name", "Oracle", "PT", "Colors", "Loyalty", "Defense"}:
            continue
        if key == "Types":
            if {"Legendary", "Creature"} <= set(body.split()):
                labels.append("effect:LegendaryCreature")
            labels.extend("type:" + t for t in body.split() if t in {
                "Creature", "Artifact", "Instant", "Sorcery", "Land", "Enchantment",
                "Battle", "Planeswalker", "Kindred", "Tribal"})
        elif key == "ManaCost":
            if re.search(r"\b[WUBRG]{2}\b", body):
                labels.append("mana:hybrid")
            if re.search(r"\b[WUBRG]P\b", body):
                labels.append("mana:phyrexian")
            if "X" in body.split() or body.strip() == "no cost":
                labels.append("mana:" + ("X" if "X" in body.split() else "none"))
        elif key in {"K", "AlternateMode", "DeckRule"}:
            labels.append(key + ":" + body.split(":")[0].strip())
        elif key in {"A", "T", "R", "S", "SVar"}:
            if (key == "A" and body.startswith("SP$ DamageAll | ")
                    and re.search(r" \| NumDmg\$ [0-9]+ \| ", body) and " | Cost$ " not in text):
                labels.append("effect:FixedMassDamage")
            if key == "A" and body.startswith("AB$ Mana | Cost$ 1 T | Produced$ "):
                labels.append("effect:FilterMana")
            if key == "A" and body.startswith("AB$ Regenerate | ") and "ValidTgts$" not in body and "Defined$ Equipped" not in body:
                labels.append("effect:EnchantedRegeneration" if "Defined$ Enchanted" in body.split(" | ")
                              else "effect:SelfRegeneration")
            if (key == "A" and body.startswith(("SP$ ChangeZone | ", "SP$ Destroy | ", "SP$ DealDamage | "))
                    and " | SubAbility$ DBGain | " in body and "SVar:DBGain:DB$ GainLife | " in text):
                if " | Origin$ Graveyard | Destination$ Battlefield | " in body:
                    labels.append("effect:ReanimateLife")
                else:
                    labels.append("effect:RemovalLife")
                if "SVar:X:TargetedLKICopy$CardPower" in text:
                    labels.append("effect:ExiledPower")
            if key == "SVar" and body.startswith("TrigSearch:DB$ ChangeZone | Origin$ Library | Destination$ Hand | "):
                labels.append("effect:EntrySearch")
            if key in ("A", "SVar") and ("$ Token | " in body or body.endswith("$ Investigate")):
                token = re.search(r"(?:^| \| )TokenScript\$ (\w+)(?: \||$)", body)
                if "A:SP$ Counter " in text:
                    labels.append("effect:CounterToken")
                elif body.endswith("$ Investigate") or token and token[1] in ({"c_a_powerstone_mana"} | ACTION_TOKENS.keys() | {v[0] for v in ARTIFACT_TOKENS.values()}):
                    labels.append("effect:ArtifactToken")
                elif token and token[1] in {"new_planet", "c_land_forest"}:
                    labels.append("effect:LandToken")
                elif token and (token[1] in FLASHBACK_CREATURE_TOKENS or re.match(r"[a-z]+_(?:\d+|x)_(?:\d+|x)_", token[1])):
                    labels.append("effect:CreatureToken")
                    if "T:Mode$ Taps | ValidCard$ Card.Self | " in text:
                        labels.append("effect:TapToken")
            if key == "S" and body.startswith("Mode$ Continuous | Affected$ Card.Self"):
                labels.append("effect:ConditionalSelf")
            if (key == "SVar" and ":DB$ Pump | Defined$ Self | " in body
                    and "T:Mode$ " in text and "T:Mode$ Attacks " not in text
                    and not _activated_only(text, body.partition(":")[0])):
                labels.append("effect:TemporarySelfTrigger")
            if (key == "S" and body.startswith("Mode$ Continuous | Affected$ Creature")
                    and " | AddPower$ " in body and "Creature.EnchantedBy" not in body
                    and "Creature.EquippedBy" not in body):
                labels.append("effect:CreatureAnthem")
            if (key == "S" and body.startswith("Mode$ Continuous | Affected$ Creature")
                    and " | AddKeyword$ " in body and "Creature.EnchantedBy" not in body
                    and "Creature.EquippedBy" not in body):
                labels.append("effect:ContinuousKeywords")
                if " | AddKeyword$ Menace | " in body:
                    labels.append("effect:GrantMenace")
            if key == "SVar" and body.startswith("TrigBounce:DB$ ChangeZone ") and "ChangeType$ Land.YouCtrl" in body:
                labels.append("effect:ReturnLand" if "Types:Land\n" in text else "effect:ReturnControlledLand")
            if key == "SVar" and "Types:Land\n" in text and ":DB$ Tap | Defined$ Self | ETB$ True" in body:
                if "UnlessCost$ Reveal<1/" in body:
                    labels.append("cost:RevealLand")
                if "ConditionPresent$ Player.lifeLE13" in body or "ConditionPresent$ Planeswalker.YouCtrl" in body:
                    labels.append("effect:StateAtLandEntry")
            if (key == "SVar" and ":DB$ PutCounter | Defined$ Self | CounterType$ P1P1 | CounterNum$ " in body
                    and "T:Mode$ " in text and "K:Delve" not in text):
                labels.append("effect:GrowthTrigger")
            if (key == "SVar" and ":DB$ PutCounter | ValidTgts$ Creature" in body
                    and "T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self " in text):
                labels.append("effect:TargetedCounter")
            if key == "A" and body.startswith("SP$ PutCounter | "):
                if " | CounterType$ ENERGY | " in body:
                    labels.append("effect:EnergySpell")
                elif " | ValidTgts$ Creature" in body and re.search(r" \| CounterType\$ (?:P1P1|M1M1) \| ", body):
                    labels.append("effect:CreatureCounterSpell")
            if key == "SVar":
                body = body.partition(":")[2]
            head, *parts = map(str.strip, body.split("|"))
            op, sep, arg = head.partition("$")
            if not sep:
                labels.append("review:" + key)
            elif op in {"AB", "DB", "SP", "ST", "Mode", "Event"}:
                labels.append(key + ":" + op + ":" + arg.strip())
            else:
                labels.append(key + ":" + op)
            for part in parts:
                field, _, value = part.partition("$")
                if field == "ValidTgts":
                    labels.append("target:" + value.strip())
                elif field == "Cost":
                    labels.extend("cost:" + x for x in re.findall(r"([A-Za-z]+)<", value))
                    if key == "A" and op == "AB" and re.search(r"Sac<1/(?!CARDNAME[/>])", value):
                        labels.append("cost:ChooseSacrifice")
                    if "T" in value.split():
                        labels.append("cost:tap")
                elif field in {"TargetMin", "TargetMax", "OptionalDecider", "Choices",
                               "SubAbility", "Defined", "Condition", "AlternativeCost"}:
                    labels.append("field:" + field)
        else:
            labels.append("review:" + key)
    return tuple(sorted(labels or ["review:empty"]))


def collect_cases(log, admitted):
    found = defaultdict(set)
    for line in log.splitlines():
        if "MTGB_CASE\t" in line:
            case, name = line.split("MTGB_CASE\t", 1)[1].split("\t")
            if name not in admitted or not case:
                raise ValueError(f"Unknown case attribution {line}")
            found[name].add(case)
    if not found:
        raise ValueError("Missing per-card test output")
    return found


# One card can have several independent contracts. A combat test alone would
# otherwise hide, for example, a missing cycling or targeting regression.
SACRIFICE_CASE = "catalog_sacrifice::choose_one_permanent_and_pay_before_resolution"
BOUNCE_CASE = "catalog_bounce::return_one_land_and_produce_both_units"
REQUIRED_CASES = {
    "catalog_auto::paired_keyword_effects": ("effect:AutoKeyword",),
    "catalog_batch::self_regeneration": ("effect:SelfRegeneration",),
    "catalog_changeling::creature_types_across_zones_and_controllers": ("K:Changeling",),
    "catalog_hybrid::all_hybrid_payments_and_color_boundaries": ("mana:hybrid",),
    "catalog_hybrid::phyrexian_mana_and_life_boundaries": ("mana:phyrexian",),
    "catalog_affinity::count_only_matching_permanents_and_preserve_colors": ("K:Affinity",),
    "catalog_lands::filters_need_external_mana_and_pay_colored_costs": ("effect:FilterMana",),
    "catalog_removal::removal_checks_each_legal_and_illegal_target": ("effect:RemovalLife",),
    "catalog_removal::exile_uses_last_power_after_responses": ("effect:ExiledPower",),
    "catalog_legend::keep_one_same_name_per_controller": ("effect:LegendaryCreature",),
    "catalog_spells::cast_and_resolve_every_fixed_spell": ("A:SP:DestroyAll", "effect:FixedMassDamage", "A:SP:Mana"),
    "catalog_trigger_boost::printed_trigger_and_cleanup": ("K:Prowess", "effect:TemporarySelfTrigger"),
    "catalog_conditional_boost::printed_conditions": ("effect:ConditionalSelf",),
    "catalog_protection::colour_protection": tuple("K:" + tag for tag in COLOR_PROTECTION),
    "catalog_convoke::each_assisted_spell_pays_once": ("K:Convoke", "K:Improvise"),
    "catalog_tokens::every_token_source": ("effect:CreatureToken", "effect:LandToken"),
    "catalog_tokens::tap_is_not_an_attack_trigger": ("effect:TapToken",),
    "catalog_counters::match_targets_pay_decline_and_resist_countering": ("effect:CounterToken",),
    "catalog_counters::token_recipient_and_lost_target": ("effect:CounterToken",),
    "catalog_artifact_tokens::artifact_token_costs_and_effects": ("effect:ArtifactToken",),
    "catalog_growth::only_the_printed_event_grows_the_source": ("effect:GrowthTrigger",),
    "catalog_trigger_targets::check_every_targeted_entry": ("effect:TargetedCounter",),
    "catalog_pump::permanent_counters": ("effect:CreatureCounterSpell",),
    "catalog_variable::pay_energy_including_zero_and_prior_counters": ("effect:EnergySpell",),
    "catalog_anthem::continuous_scope_and_source_removal": ("effect:CreatureAnthem",),
    "catalog_anthem::keyword_scope_and_source_removal": ("effect:ContinuousKeywords",),
    BOUNCE_CASE: ("effect:ReturnLand",),
    "catalog_lands::reveal_hand_on_entry": ("cost:RevealLand",),
    "catalog_lands::state_at_land_entry": ("effect:StateAtLandEntry",),
    "catalog_aura::enchant_and_lose_host": ("K:Enchant",),
    "catalog_search::entry_search_to_hand": ("effect:EntrySearch",),
    "catalog_equipment::equip_move_and_detach": ("K:Equip",),
    "catalog_pump::groups_lock_on_resolution_and_expire": ("A:SP:PumpAll",),
    SACRIFICE_CASE: ("cost:ChooseSacrifice",),
    "catalog_combat::every_admitted_creature_attacks_and_checks_evasion":
        ("type:Creature", "S:Mode:CantBlockBy", "K:CARDNAME can't block.", "K:Crew"),
    "catalog_modular::event_and_effects": ("K:Crew", "effect:ReturnControlledLand", "effect:ReanimateLife", "effect:EnchantedRegeneration"),
    "catalog_cycling::pay_discard_respond_draw_or_search": ("K:Cycling", "K:TypeCycling"),
    "catalog_static::flash_only_with_priority_and_enough_mana": ("K:Flash",),
    "catalog_pump::every_temporary_modifier": ("T:Mode:Attacks",),
    "catalog_delve::every_delve_cost_rejects_short_or_wrong_color_payment": ("K:Delve",),
    "catalog_evasion::landwalk_uses_defending_players_subtypes": ("K:Landwalk",),
    "catalog_evasion::printed_block_limits_apply_in_the_right_direction": ("S:Mode:CantBlockBy",),
    "catalog_menace::menace_requires_a_group_or_no_block": ("K:Menace", "effect:GrantMenace"),
    "catalog_evasion::targeted_spells_respect_controller_and_reject_forged_targets":
        ("K:Hexproof", "K:Shroud"),
    "catalog_evasion::color_artifact_and_horsemanship_are_independent_checks":
        ("K:Fear", "K:Intimidate", "K:Horsemanship"),
}

# Activated abilities with the same operation may use different cost/target
# suites. Accept only a corresponding effect test, never just the combat case.
FIXED_ACTIVATION = "catalog_simple_activations::every_fixed_activation_has_the_printed_cost_targets_and_effect"
TARGET_ACTIVATION = "catalog_modular::event_and_effects"
ACTIVATION_CASES = {
    "Destroy": (TARGET_ACTIVATION,),
    "Tap": (TARGET_ACTIVATION,),
    "Untap": (TARGET_ACTIVATION,),
    "PeekAndReveal": ("catalog_peek::only_controller_sees_target_library_after_resolution",),
    "Pump": ("catalog_pump::every_temporary_modifier", TARGET_ACTIVATION),
    "PutCounter": ("catalog_pump::permanent_counters", TARGET_ACTIVATION),
    "PumpAll": (TARGET_ACTIVATION,),
    "PutCounterAll": (TARGET_ACTIVATION,),
    "LoseLife": (TARGET_ACTIVATION,),
    "Discard": (TARGET_ACTIVATION,),
    "Draw": (FIXED_ACTIVATION, SACRIFICE_CASE, TARGET_ACTIVATION, "catalog_utility::mana_source_cannot_fund_its_own_tap_and_sacrifice",
             "catalog_static::looter_taps_draws_then_discards_one_from_hand", "catalog_hero::tuck"),
    "DealDamage": (FIXED_ACTIVATION, SACRIFICE_CASE, TARGET_ACTIVATION, "catalog_static::restrictions_and_activated_damage"),
    "GainLife": (FIXED_ACTIVATION, SACRIFICE_CASE, TARGET_ACTIVATION),
    "Mill": (FIXED_ACTIVATION, TARGET_ACTIVATION),
    "Regenerate": ("catalog_activated::jar_replaces_one_destruction_including_lethal_damage_but_not_exile",
                   "catalog_batch::self_regeneration"),
    "ChangeZoneAll": ("catalog_activated::crypt_exiles_only_the_target_graveyard_as_it_exists_on_resolution",
                      "catalog_vacuum::linked_only_to_this_permanent"),
    "ChangeZone": ("catalog_search::every_land_search_pays_filters_moves_and_shuffles",
                   "catalog_vacuum::linked_only_to_this_permanent", "catalog_hero::tuck",
                   "catalog_walkers::bounce_or_draw", TARGET_ACTIVATION),
    "Charm": (TARGET_ACTIVATION,),
    "PreventDamage": (TARGET_ACTIVATION,),
    "Effect": ("catalog_hero::tuck", "catalog_walkers::bounce_or_draw"),
    "Mana": ("catalog_lands::every_source_enters_and_produces_exact_printed_mana", TARGET_ACTIVATION,
             BOUNCE_CASE,
             "catalog_modal::every_modal_land_enters_produces_printed_mana_and_leaves_as_its_front",
             "catalog_conditional_mana::verge_requires_either_land_type_under_your_control",
             "catalog_conditional_mana::opal_counts_itself_and_rechecks_after_legend_rule",
             "catalog_conditional_mana::temple_counts_itself_but_not_opposing_lands"),
}


# These sources require their dedicated two-branch fixtures (including the
# conditional cast trigger, channel from hand, or a rider when spending mana).
# Keep the generic suites mandatory for every other source.
LAND_EFFECT_CASES = {
    "effect:CreatureToken": {"Drowner of Truth", "Emeria's Call", "Sokenzan, Crucible of Defiance"},
    "effect:FilterMana": {"Guildmages' Forum"},
    "A:AB:Token": {"Sokenzan, Crucible of Defiance"},
    "A:AB:ManaReflected": {"Exotic Orchard", "Gond Gate", "Meteor Crater", "Reflecting Pool"},
}


# These fixed-script profiles verify choices and outcomes in support/classic.rs.
# Do not route other cards with the same opcode away from their generic tests.
CLASSIC_EFFECT_CASES = {
    "effect:CreatureToken": {"Captain of the Watch", "Devout Invocation", "Molten Birth", "Krenko, Mob Boss"},
    "A:AB:Token": {"Krenko, Mob Boss"},
    "A:AB:Regenerate": {"Ring of Xathrid"},
    "A:AB:Dig": {"Garruk, Caller of Beasts"},
    "A:AB:Effect": {"Garruk, Caller of Beasts", "Courtly Provocateur"},
    "cost:ChooseSacrifice": {"Gnawing Zombie"},
}


def missing_mechanic_cases(cards):
    for card in cards:
        if card["status"] != "active":
            continue
        dedicated = {tag for suite in (LAND_EFFECT_CASES, CLASSIC_EFFECT_CASES) for tag,names in suite.items()
                     if card.get("name") in names and TARGET_ACTIVATION in card["cases"]}
        # Entry scenarios exercise the complete trigger instead of treating
        # individual sub-abilities as standalone unconditional effects.
        if "wire::entry_tests::entry_resolution" in card["cases"]:
            import entry_profiles
            row = entry_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update({"effect:ArtifactToken", "effect:GrowthTrigger", "effect:EntrySearch",
                                  "effect:CreatureToken", "effect:LandToken", "effect:TemporarySelfTrigger",
                                  "effect:TargetedCounter"})
        if "wire::entry_tests::trigger_resolution" in card["cases"]:
            import entry_profiles
            row = entry_profiles.triggers().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                if row["event"] == "attack":
                    dedicated.add("T:Mode:Attacks")
                if card["name"] in entry_profiles.templates()["sources"]:
                    dedicated.update({"effect:ArtifactToken", "effect:CreatureToken"})
                if row["event"] == "enter":
                    dedicated.update({"effect:TemporarySelfTrigger", "effect:GrowthTrigger", "effect:TargetedCounter"})
        if "wire::wave_tests::wave_resolution" in card["cases"]:
            import wave_profiles
            row = wave_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                # Only the explicitly reviewed per-card scenario can replace
                # a generic effect test. Combat, legend etc. remain required.
                dedicated.update(row.get("verified_features", ()))
        if "wire::burst_tests::burst_resolution" in card["cases"]:
            import burst_profiles
            row = burst_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::surge_tests::surge_resolution" in card["cases"]:
            import surge_profiles
            row = surge_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::stride_tests::stride_resolution" in card["cases"]:
            import stride_profiles
            row = stride_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::leap_tests::leap_resolution" in card["cases"]:
            import leap_profiles
            row = leap_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        # Even a trigger with no generic REQUIRED_CASES tag must have its
        # own resolution receipt, bound to this exact script and name.
        import mesa_profiles
        row = mesa_profiles.cases().get(card.get("name"))
        if row or mesa_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or mesa_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["mesa:identity"], case=mesa_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import atlas_profiles
        row = atlas_profiles.cases().get(card.get("name"))
        if row or atlas_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or atlas_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["atlas:identity"], case=atlas_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import terra_profiles
        row = terra_profiles.cases().get(card.get("name"))
        if row or terra_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or terra_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["terra:identity"], case=terra_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import eclipse_profiles
        row = eclipse_profiles.cases().get(card.get("name"))
        if row or eclipse_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or eclipse_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["eclipse:identity"], case=eclipse_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import alchemy_profiles
        row = alchemy_profiles.cases().get(card.get("name"))
        if row or alchemy_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or alchemy_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["alchemy:identity"], case=alchemy_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import aligned_profiles
        row = aligned_profiles.cases().get(card.get("name"))
        if row or aligned_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or aligned_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["aligned:identity"], case=aligned_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import table_profiles
        row = table_profiles.cases().get(card.get("name"))
        if row or {table_profiles.CASE, table_profiles.HOST_CASE}.intersection(card["cases"]):
            required = table_profiles.required(card["name"])
            if not row or row["script_sha256"] != card.get("script_sha256") or not set(required).issubset(card["cases"]):
                for case in required:
                    if not row or row["script_sha256"] != card.get("script_sha256") or case not in card["cases"]:
                        yield dict(name=card["name"], features=["table:identity"], case=case)
            else:
                dedicated.update(row.get("verified_features", ()))
        import merge_profiles
        row = merge_profiles.cases().get(card.get("name"))
        if row or merge_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or merge_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["merge:identity"], case=merge_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import mosaic_profiles
        row = mosaic_profiles.cases().get(card.get("name"))
        if row or mosaic_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or mosaic_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["mosaic:identity"], case=mosaic_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import spire_profiles
        row = spire_profiles.cases().get(card.get("name"))
        if row or spire_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or spire_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["spire:identity"], case=spire_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import peak_profiles
        row = peak_profiles.cases().get(card.get("name"))
        if row or peak_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or peak_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["peak:identity"], case=peak_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import field_profiles
        row = field_profiles.cases().get(card.get("name"))
        if row or field_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or field_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["field:identity"], case=field_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import vale_profiles
        row = vale_profiles.cases().get(card.get("name"))
        if row or vale_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or vale_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["vale:identity"], case=vale_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import ridge_profiles
        row = ridge_profiles.cases().get(card.get("name"))
        if row or ridge_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or ridge_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["ridge:identity"], case=ridge_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        import alpine_profiles
        row = alpine_profiles.cases().get(card.get("name"))
        if row or alpine_profiles.CASE in card["cases"]:
            if not row or row["script_sha256"] != card.get("script_sha256") or alpine_profiles.CASE not in card["cases"]:
                yield dict(name=card["name"], features=["alpine:identity"], case=alpine_profiles.CASE)
            else:
                dedicated.update(row.get("verified_features", ()))
        if "wire::zenith_tests::summit_resolution" in card["cases"]:
            import summit_profiles
            row = summit_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::zenith_tests::horizon_resolution" in card["cases"]:
            import horizon_profiles
            row = horizon_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::zenith_tests::zenith_resolution" in card["cases"]:
            import zenith_profiles
            row = zenith_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::aurora_tests::aurora_resolution" in card["cases"]:
            import aurora_profiles
            row = aurora_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::dawn_tests::dawn_resolution" in card["cases"]:
            import dawn_profiles
            row = dawn_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::supplement_tests::supplement_resolution" in card["cases"]:
            import supplement_profiles
            row = supplement_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::lunar_tests::lunar_resolution" in card["cases"]:
            import lunar_profiles
            row = lunar_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::solar_tests::solar_resolution" in card["cases"]:
            import solar_profiles
            row = solar_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::orbit_tests::orbit_resolution" in card["cases"]:
            import orbit_profiles
            row = orbit_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::pulse_tests::pulse_resolution" in card["cases"]:
            import pulse_profiles
            row = pulse_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::nova_tests::nova_resolution" in card["cases"]:
            import nova_profiles
            row = nova_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::delta_tests::delta_resolution" in card["cases"]:
            import delta_profiles
            row = delta_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::river_tests::river_resolution" in card["cases"]:
            import river_profiles
            row = river_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::brook_tests::brook_resolution" in card["cases"]:
            import brook_profiles
            row = brook_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::tide_tests::tide_resolution" in card["cases"]:
            import tide_profiles
            row = tide_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        if "wire::crest_tests::crest_resolution" in card["cases"]:
            import crest_profiles
            row = crest_profiles.cases().get(card["name"])
            if row and row["script_sha256"] == card.get("script_sha256"):
                dedicated.update(row.get("verified_features", ()))
        for case, tags in REQUIRED_CASES.items():
            matched = sorted(set(tags).intersection(card["features"]) - dedicated)
            # An Aura imposes the restriction on its host. Only the host
            # blocking test applies; the Aura cannot attack independently.
            if (case == "catalog_combat::every_admitted_creature_attacks_and_checks_evasion"
                    and "type:Creature" not in card["features"]
                    and "K:Enchant" in card["features"]
                    and "catalog_evasion::printed_block_limits_apply_in_the_right_direction" in card["cases"]):
                matched = [m for m in matched if m != "S:Mode:CantBlockBy"]
            if ("catalog_modular::event_and_effects" in card["cases"]
                    and case in ("catalog_growth::only_the_printed_event_grows_the_source",
                                 "catalog_trigger_boost::printed_trigger_and_cleanup",
                                 "catalog_pump::every_temporary_modifier")):
                # Only closed modular triggers with per-card evidence have this alternative.
                matched = [m for m in matched if m not in {"effect:GrowthTrigger","effect:TemporarySelfTrigger","T:Mode:Attacks"}]
            if TARGET_ACTIVATION in card["cases"]:
                matched = [m for m in matched if m not in {"effect:TargetedCounter","effect:CreatureCounterSpell",
                                                         "effect:CreatureAnthem","effect:ContinuousKeywords"}]
            if matched and case not in card["cases"]:
                yield dict(name=card["name"], features=matched, case=case)
        for tag in sorted(set(card["features"])):
            if tag.startswith("A:AB:") and tag not in dedicated:
                allowed = ACTIVATION_CASES.get(tag.removeprefix("A:AB:"), ())
                # Public top card and evasion activations have separate scenarios
                # from private peeks and planeswalker loyalty abilities.
                if (tag == "A:AB:PeekAndReveal" and card["name"] == "Druidic Satchel" or
                        tag == "A:AB:Effect" and card["name"] in {"Alluring Siren", "Goblin Tunneler", "Crafty Pathmage",
                        "Frostpeak Yeti", "Trespassing Souleater", "Agent of Horizons", "Ashiok's Skulker", "Blockade Runner", "Frilled Sea Serpent",
                        "Amphin Pathmage", "Coralhelm Guide", "Elvenking's Harper", "Passwall Adept",
                        "Suspicious Bookcase", "Wormhole Serpent",
                        "Dwarven Nomad", "Dwarven Warriors", "Pathmaker Initiate", "Sneaking Guide", "Harbor Bandit"}):
                    allowed = (TARGET_ACTIVATION,)
                if tag == "A:AB:Regenerate" and "effect:EnchantedRegeneration" in card["features"]:
                    # scenarios171 exercises the shield on the enchanted creature,
                    # destroys it and checks tapping, survival and shield consumption.
                    allowed = (TARGET_ACTIVATION,)
                if tag == "A:AB:Token" and {"effect:CreatureToken", "effect:ArtifactToken"}.intersection(card["features"]):
                    # The corresponding token fixture is also mandatory via REQUIRED_CASES.
                    allowed = (TARGET_ACTIVATION,)
                # Individual activation witnesses in tests/support/review165.rs.
                if tag in {
                    "Oko, Lord of the Fae": {"A:AB:Animate","A:AB:Effect"},
                    "Quintorius, Fate Splitter": {"A:AB:Proliferate","A:AB:Seek"},
                    "The Darkhold": {"A:AB:SetLife"},
                    "Selfless Germinator": {"A:AB:MakeCard"},
                }.get(card["name"], ()):
                    allowed = (TARGET_ACTIVATION,)
                if not any(case in card["cases"] for case in allowed):
                    yield dict(name=card["name"], features=[tag], require_one_of=allowed)


def check_plan(summary):
    if summary.get("missing_mechanic_cases"):
        raise SystemExit("Review missing mechanic tests in plan.json")
    if summary["unknown_deck_keys"] or summary["lost_cases"] or summary["missing_cases"]:
        raise SystemExit("Review deck keys and test coverage in plan.json and checklist.tsv")
    if any(summary["changes"].get(key) for key in ("removed", "renamed", "lost")):
        raise SystemExit("Review lost or renamed printings in changes.jsonl")


def inspect_sources(root, target, runtime, out, decks, verify):
    # Never rewrite the game or the existing build to make a stale audit pass.
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        scripts, tokens, local, zh = build(root, tmp / "mtgb-name-faces.txt")
        for file in tmp.iterdir():
            if (target / file.name).read_bytes() != file.read_bytes():
                raise ValueError(f"Stale {file.name}, rebuild with build.ps1")
        active, pending, info = audit(tmp, runtime, out, decks)
    unique = {n: lst[0] for n, lst in scripts.items() if len(lst) == 1}
    unique.update(local)
    cargo = ["--release", "--offline", "--locked", "--manifest-path", str(HERE / "Cargo.toml")]
    env = dict(os.environ, CARGO_TARGET_DIR=str(target),
               MTGB_SA_NAME_INDEX=str(target / "mtgb-name-faces.txt"),
               MTGB_SA_CARDS=str(target / "mtgb-cards.rs"),
               MTGB_SA_PRINTINGS=str(target / "mtgb-printings.tsv"))
    subprocess.run(["cargo", "build", *cargo, "--example", "scan"], env=env, check=True)
    exe = target / "release/examples" / ("scan.exe" if os.name == "nt" else "scan")
    # Probe the executable version; retain the pinned upstream hashes for comparisons.
    import review165
    import atlas_profiles, terra_profiles, mosaic_profiles, eclipse_profiles, alchemy_profiles, merge_profiles, aligned_profiles, table_profiles
    registered = set(active.values())
    executable={n:aligned_profiles.runtime(n,merge_profiles.runtime(n,alchemy_profiles.runtime(n,eclipse_profiles.runtime(n,mosaic_profiles.runtime(n,terra_profiles.runtime(n,atlas_profiles.runtime(n,review165.runtime(n,v)))))))) if n in registered else review165.runtime(n,v) for n,v in unique.items()}
    proc = subprocess.run([exe], input=encode(dict(scripts=executable, tokens=tokens)).encode(),
                          stdout=subprocess.PIPE, check=True)
    errors = json.loads(proc.stdout)
    if errors.keys() != unique.keys():
        raise ValueError("SA probe missed scripts")
    cases = {}
    if verify:
        import four_seats, atlas_profiles
        import summit_profiles, alpine_profiles, ridge_profiles, vale_profiles, field_profiles, mesa_profiles, peak_profiles, spire_profiles
        plan = four_seats.prepare(HERE, out, env, executable, set(active.values()), set(summit_profiles.cases()) | set(alpine_profiles.cases()) | set(ridge_profiles.cases()) | set(vale_profiles.cases()) | set(field_profiles.cases()) | set(mesa_profiles.cases()) | set(peak_profiles.cases()) | set(spire_profiles.cases()) | set(atlas_profiles.cases()) | set(terra_profiles.cases()) | set(mosaic_profiles.cases()) | set(eclipse_profiles.cases()) | set(alchemy_profiles.cases()) | set(merge_profiles.cases()) | set(aligned_profiles.cases()) | set(table_profiles.cases()) )
        # Suites use isolated games. Keep sequential execution on memory-constrained
        # machines while allowing independent mechanism groups to run in parallel.
        threads = int(os.environ.get("MTGB_SA_TEST_THREADS", "1"))
        if not 1 <= threads <= 8:
            raise ValueError("MTGB_SA_TEST_THREADS must be between 1 and 8")
        # The generated catalog is duplicated in two large test targets. Keep
        # the production worker and its engine optimized, but let small hosts
        # compile the test harness without LLVM's release optimization peak.
        harness = []
        if os.environ.get("MTGB_SA_LOW_MEMORY_TESTS") == "1":
            harness = ["--config", "profile.release.package.mtgb-sa.opt-level=0",
                       "--config", "profile.release.package.mtgb-sa.incremental=false",
                       "--config", "profile.release.package.mtgb-sa.codegen-units=32"]
        suite = ["--test", "catalog_suite"] if harness else ["--lib"]
        command = ["cargo", "test", *cargo, *harness, *suite, "--bin", "mtgb-sa"]
        test_env = dict(env, MTGB_SA_EVIDENCE="1")
        # Recursive triggered abilities can exhaust the default Windows test stack.
        test_env.setdefault("RUST_MIN_STACK", "67108864")
        if harness and os.environ.get("MTGB_SA_RESUME_TESTS") == "1":
            import suite_runner
            tests = suite_runner.run(command, test_env, out, threads)
        else:
            tests = subprocess.run([*command, "--", "--nocapture", f"--test-threads={threads}"],
                                   env=test_env, capture_output=True)
        # Never merge libtest progress on stdout with per-card records on stderr.
        messages = tests.stderr.decode("utf-8", errors="strict")
        log = tests.stdout.decode("utf-8", errors="replace") + "\n" + messages
        write(out / "engine.log", log)
        if tests.returncode:
            raise RuntimeError(f"SA tests failed, see {out / 'engine.log'}")
        four_seats.verify(out, plan)
        cases = collect_cases(messages, set(active.values()))
    return active, pending, info, unique, zh, errors, cases


def inventory(active, pending, unique, zh, errors, cases, deck_counts):
    rows = defaultdict(dict)
    for key, name in active.items():
        rows[name][key] = "active"
    for key, (reason, name) in pending.items():
        if key in active:
            raise ValueError(f"Printing is both active and pending: {key}")
        rows[name][key] = reason
    for name, prints in sorted(rows.items()):
        reasons = set(prints.values())
        script = unique.get(name)
        if {"active", "outside_batch"} & reasons and not script:
            raise ValueError(f"Expected unique script for {name}")
        if "active" in reasons:
            state = "active"
        elif "outside_batch" not in reasons:
            state = "mapping_review"
        elif errors[name]:
            state = "load_error"
        elif not zh.get(name):
            state = "translation_review"
        else:
            state = "candidate"
        tags = features(script) if script else ()
        matching = {k: deck_counts[k] for k in prints if k in deck_counts}
        yield dict(name=name, zh=zh.get(name), prints=prints, status=state, features=tags,
                   script_sha256=digest(script.encode()) if script else None,
                   probe=("unmatched" if not script else "error" if errors[name] else "loaded"),
                   error=errors.get(name), cases=sorted(cases.get(name, ())), decks=matching)


def tables(cards, out, verified=False):
    groups = defaultdict(list)
    counts = defaultdict(Counter)
    known = set()
    for card in cards:
        tags = card["features"]
        if card["status"] == "active":
            known.add(tags)
        if card["status"] == "candidate":
            groups[tags].append(card)
        for tag in set(tags):
            counts[tag][card["status"]] += 1
    def table(filename, header, rows):
        with (out / filename).open("w", encoding="utf-8-sig", newline="") as stream:
            writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
            writer.writerow(header)
            writer.writerows(rows)
    def item(tags, members):
        decks = Counter()
        for card in members:
            for key, values in card["decks"].items():
                if card["prints"][key] == "outside_batch":
                    decks.update(values)
        printing_count = sum(list(c["prints"].values()).count("outside_batch") for c in members)
        return (len(members), printing_count, len(decks), sum(decks.values()),
                int(tags in known), " · ".join(tags), " / ".join(c["zh"] for c in members[:3]))
    ranked = [item(tags, members) for tags, members in groups.items()]
    if sum(row[0] for row in ranked) != sum(c["status"] == "candidate" for c in cards):
        raise ValueError("Candidate group membership mismatch")
    ranked.sort(key=lambda x: (-x[2], -x[3], -x[0], -x[1], x[5]))
    table("groups.tsv", ["牌名数", "候选印刷数", "涉及样例牌组", "涉及张数", "已有相似结构", "脚本结构", "示例"], ranked)
    table("features.tsv", ["脚本特征", "待适配", "已接入", "加载错误", "映射待查", "中文待查"],
          ((tag, c["candidate"], c["active"], c["load_error"], c["mapping_review"], c["translation_review"])
           for tag, c in sorted(counts.items(), key=lambda x: (-x[1]["candidate"], x[0]))))
    # One searchable row per name, including partial reprints. Never infer
    # successful effect tests from shared labels or a successful parser call.
    def checklist(card):
        state = card["status"]
        job = {"active": "已接入", "mapping_review": "核对映射", "candidate": "待适配",
               "translation_review": "核对中文名", "load_error": "加载失败"}[state]
        pending = [key for key, why in card["prints"].items() if why != "active"]
        if state == "active" and pending:
            job = "部分印刷已接入"
        if verified and state == "active" and not card["cases"]:
            job = "待关联用例"
        decks = sorted(set().union(*card["decks"].values()))
        return (job, card["zh"] or "", card["name"], len(card["prints"]) - len(pending),
                len(pending), ", ".join(decks), " · ".join(card["features"]), card["error"] or "",
                ", ".join(card["cases"]), ", ".join(pending))
    table("checklist.tsv", ["事项", "中文名", "牌名", "已接入印刷", "剩余印刷", "涉及样例牌组",
                            "脚本结构", "加载错误", "本次引擎用例", "剩余编号"], map(checklist, cards))
    return len(groups)


def snapshot(cards):
    result = {}
    for card in cards:
        for key, state in card["prints"].items():
            if key in result:
                raise ValueError(f"Duplicate inventory key: {key}")
            result[key] = (card["name"], state, card["script_sha256"])
    return result


def changes(old, new):
    for key in sorted(old.keys() | new.keys()):
        before, after = old.get(key), new.get(key)
        if before == after:
            continue
        if not before:
            kind = "added"
        elif not after:
            kind = "removed"
        elif before[0] != after[0]:
            kind = "renamed"
        elif before[1] == "active" and after[1] != "active":
            kind = "lost"
        elif before[1] != "active" and after[1] == "active":
            kind = "enabled"
        elif before[2] != after[2]:
            kind = "script_changed"
        else:
            kind = "reclassified"
        yield dict(key=key, change=kind, before=before, after=after)


def read_snapshot(folder, previous_cases=None):
    info = json.loads((folder / "plan.json").read_text(encoding="utf-8"))
    data = (folder / "cards.jsonl").read_bytes()
    if digest(data) != info["inventory_sha256"]:
        raise ValueError("Corrupt baseline inventory")
    cards = [json.loads(row) for row in data.splitlines()]
    if previous_cases is not None and info["tests_run"]:
        previous_cases.update({(c["name"], case) for c in cards for case in c["cases"]})
    return snapshot(cards)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--out", type=Path, default=ASSETS.parents[1] / ".tools/sa-plan")
    cli.add_argument("--runtime", type=Path, default=ASSETS / "SaRuntime")
    cli.add_argument("--decks", type=Path, default=ASSETS.parents[1] / "Decks")
    cli.add_argument("--build", type=Path, default=Path(os.environ.get(
        "CARGO_TARGET_DIR", Path(tempfile.gettempdir()) / "mtgb-sa-build")))
    cli.add_argument("--verify", action="store_true", help="Run Rust tests and collect explicit test cases")
    cli.add_argument("--baseline", type=Path, help="Compare to a previous migration output directory")
    args = cli.parse_args()
    out = args.out.resolve()
    if args.baseline and args.baseline.resolve() == out:
        cli.error("Preserve the baseline by specifying a different output directory")
    previous_cases = set()
    baseline = read_snapshot(args.baseline, previous_cases) if args.baseline else None
    meta = json.loads(subprocess.check_output(["cargo", "metadata", "--manifest-path",
        str(HERE / "Cargo.toml"), "--format-version", "1", "--offline", "--locked"]))
    engine, = [Path(p["manifest_path"]).parent for p in meta["packages"] if p["name"] == "mtg-meter"]
    root = subprocess.check_output(["git", "-C", engine, "rev-parse", "--show-toplevel"],
                                   encoding="utf-8").strip()
    active, pending, info, unique, zh, errors, cases = inspect_sources(
        root, args.build.resolve(), args.runtime, out, args.decks, args.verify)
    decks = defaultdict(Counter)
    unknown = []
    with (out / "deck-gaps.tsv").open(encoding="utf-8-sig") as stream:
        for row in csv.DictReader(stream, delimiter="\t", quoting=csv.QUOTE_NONE):
            if row["printing"] not in pending:
                unknown.append(row)
            decks[row["printing"]][row["deck"]] += int(row["count"])
    cards = list(inventory(active, pending, unique, zh, errors, cases, decks))
    index = snapshot(cards)
    if len(index) != info["total"] or len(cards) != info["total_names"]:
        raise ValueError("Incomplete migration inventory")
    groups = tables(cards, out, args.verify)
    lost_cases = sorted(previous_cases - {(n, case) for n in cases for case in cases[n]}) if args.verify else None
    delta = list(changes(baseline, index)) if baseline is not None else []
    write(out / "changes.jsonl", "".join(encode(d) + "\n" for d in delta))
    data = "".join(encode(c) + "\n" for c in cards)
    write(out / "cards.jsonl", data)
    summary = dict(engine=info["engine"], printing_sha256=info["sha256"], total=len(index),
                   partial_names=sum(c["status"] == "active" and len(set(c["prints"].values())) > 1
                                     for c in cards),
                   partial_pending_printings=sum(why != "active" for c in cards if c["status"] == "active"
                                                  for why in c["prints"].values()),
                   inventory_sha256=digest(data.encode()), names=len(cards), groups=groups,
                   status=Counter(c["status"] for c in cards),
                   probe=Counter(c["probe"] for c in cards), unknown_deck_keys=unknown,
                   tests_run=args.verify, names_with_case=len(cases) if args.verify else None,
                   missing_mechanic_cases=list(missing_mechanic_cases(cards)) if args.verify else None,
                   case_links=sum(map(len, cases.values())) if args.verify else None,
                   lost_cases=lost_cases, missing_cases=info["scripts"] - len(cases) if args.verify else None,
                   baseline=bool(args.baseline), changes=Counter(d["change"] for d in delta))
    write(out / "plan.json", json.dumps(summary, indent=2, ensure_ascii=False, sort_keys=True) + "\n")
    print(encode(summary))
    check_plan(summary)


if __name__ == "__main__":
    main()
