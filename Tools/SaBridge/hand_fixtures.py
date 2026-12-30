"""Turn a cast probe into a legal starting position for either table size.

The original per-wave fixtures often store a board but leave the actions
before the test spell in their individual Rust drivers. Spell targets,
combat and prior events must be recreated by submitting those actions.
"""


def _targets(groups):
    return {spell: target for target, spells in groups.items() for spell in spells}


# A stack_subject is cast by the opponent before returning priority.
# Use a spell with a live target for copies and changes of target.
RESPONSES = _targets({
    "Shock": {
        "Absorb", "Access Denied", "An Offer You Can't Refuse", "Assert Authority",
        "Broken Concentration", "Calculated Dismissal", "Confirm Suspicions",
        "Contradict", "Controvert", "Convolute", "Counterlash", "Deflection",
        "Deprive", "Devious Cover-Up", "Disallow", "Disappearing Act",
        "Discombobulate", "Dismiss", "Dismissive Denial", "Dispel",
        "Disruption Protocol", "Dissolve", "Dovin's Veto", "Electrosiphon",
        "Faerie Trickery", "Failed Inspection", "Fall of the Gavel",
        "Familiar's Ruse", "Fervent Denial", "Flare of Denial", "Flash Counter",
        "Flashfreeze", "Forbid", "Force of Will", "Forceful Denial", "Fork",
        "Frazzle", "Hindering Light", "Last Word", "Liquify", "Lost in the Mist",
        "Make Disappear", "Memory Drain", "Mental Misstep", "Mindstatic",
        "Minor Misstep", "Muddle the Mixture", "Mystic Genesis", "Narset's Reversal",
        "Neutralize", "Offering to Asha", "Ooze Spill", "Out of Air", "Put Away",
        "Redirect", "Refute", "Reiterate", "Reprieve", "Reverberate",
        "Revolutionary Rebuff", "Rewind", "Runeboggle", "Saruman's Trickery",
        "Saw It Coming", "Scatter Arc", "Scatter to the Winds", "Shunt",
        "Sinister Sabotage", "Sokka's Haiku", "Spell Blast", "Spell Burst",
        "Spell Swindle", "Stoic Rebuttal", "Suffocating Blast", "Swan Song",
        "Thoughtbind", "Thwart", "Traumatic Visions", "Twincast", "Unwind",
        "Voidslime", "Wild Unraveling", "Wizard's Retort",
    },
    "Runeclaw Bear": {
        "Bar the Gate", "Bone to Ash", "Deny Entry", "Deny the Divine",
        "Essence Capture", "Exclude", "Geist Snatch", "Hornswoggle", "Launch Mishap",
        "Mystic Denial", "No Escape", "Nullify", "Spell Snare", "Stern Scolding",
        "Strix Serenade", "Summoner's Bane", "Syphon Essence", "Trap Essence",
        "Withering Boon",
    },
    "Memnite": {
        "Annul", "Artifact Blast", "Ceremonious Rejection", "Consign to Memory",
        "Halt Order", "Illumination",
    },
    "Divination": {"Envelop", "Extinguish"},
    "Opt": {"Gainsay", "Guttural Response"},
    "Watchwolf": {"Neutralizing Blast"},
    "Accursed Spirit": {"Hisoka's Defiance"},
    "Rumbling Baloth": {"Disdainful Stroke"},
})

ATTACK = {
    "Aethertow", "Arrows of Justice", "Balduvian Rage",
    "Blood Frenzy", "Bright Reprisal", "Built to Smash", "Burning Oil",
    "Champion's Victory", "Command of Unsummoning", "Cosmium Blast",
    "Deft Dismissal", "Devouring Light", "Divine Arrow", "Divine Retribution",
    "Divine Verdict", "Dragon's Presence", "Eightfold Maze", "Elspeth's Smite",
    "Enduring Victory", "Fire at Will", "Focus Fire", "Gideon's Reproach",
    "Hamato Ninpō", "Immolating Glare", "Impeccable Timing", "Joust Through",
    "Kill Shot", "Knockout Blow", "Lens Flare", "Neck Snap", "Not on My Watch",
    "Outflank", "Panic", "Piercing Light", "Protective Response",
    "Razorgrass Ambush", "Rebuke", "Remove", "Righteous Blow", "Run Amok",
    "Sandblast", "Second Thoughts",
    "Silverstrike", "Slash of Talons", "Steer Clear", "Sudden Strike",
    "Wanderer's Intervention", "Whisk Away",
}
BLOCK = {
    "Aang's Defense", "Aliban's Tower", "Captain's Defense", "Dissension in the Ranks",
    "Evasive Maneuvers", "Furious Resistance", "Gallantry", "Righteousness",
    "Sizzling Barrage", "Smite", "Tactical Advantage", "Time to Reflect",
    "Vanquish", "You Cannot Pass!", "Surge of Righteousness",
}
TAPPED = {
    "Aerial Assault", "Artillery Blast", "Assassinate", "Cut Short", "Deadly Riposte",
    "Death Stroke", "Entangling Vines", "Eriette's Lullaby", "Excoriate", "Expel",
    "Galestrike", "Glimmerdust Nap", "Iron Verdict", "Murderous Compulsion",
    "Resolute Rejection", "Select for Inspection", "Sheer Drop", "Summary Judgment",
    "Swift Response", "Take Vengeance", "Vengeance",
}
PERMANENTS = _targets({
    "Glorious Anthem": {
        "Allay", "Aura Blast", "Aura Extraction", "Clear", "Cursebreak", "Demystify",
        "Erase", "Mystic Repeal", "Quiet Purity", "Ray of Dissolution",
        "Ray of Revelation", "Urgent Exorcism", "Wipe Clean",
    },
    "Rumbling Baloth": {
        "Despark", "Epic Downfall", "Guiding Bolt", "Radiant's Judgment",
        "Repel Calamity", "Stand Up for Yourself", "Triumphant Surge", "Vanquish the Foul",
    },
    "Elite Vanguard": {"Combust", "Glare of Heresy", "Human Frailty", "Isolate", "Rending Volley"},
    "Walking Corpse": {"Celestial Purge", "Dark Betrayal"},
    "Wall of Wood": {"Clear a Path", "Tunnel"},
    "Isamaru, Hound of Konda": {"Hero's Demise"},
    "Shu Cavalry": {"Trip Wire"},
    "Wind Drake": {"Wallop"},
    "Accursed Spirit": {"Rend Spirit"},
    # Commander initializes life to 40. Test equality in either table size.
    "Serra Avatar": {"Blazing Hope"},
})
GRAVEYARD = _targets({
    "Memnite": {
        "Argivian Find", "Argivian Restoration", "Reconstruction", "Refurbish",
        "Ritual of Restoration",
    },
    "Divination": {"Déjà Vu", "Sage's Knowledge"},
    "Goblin Piker": {"Boggart Birth Rite"},
    "Runeclaw Bear": {"Revive"},
})


def refine(row):
    """Return a new plan row without mutating any historical fixture."""
    name = row["name"]
    if name in RESPONSES:
        return dict(row, stack_subject=RESPONSES[name])
    if name in ATTACK:
        return dict(row, combat=True)
    if name == "Serra Avenger":
        return dict(row, turns_taken=4)
    if name == "Mascot Interception":
        # In a duel there are no extra seats supplying a creature to steal.
        fixture = row["fixture"]
        caster, foe = fixture["players"]
        if not foe.get("battlefield"):
            foe = dict(foe, battlefield=["Rumbling Baloth"])
        return dict(row, fixture=dict(fixture, players=[caster, foe]))

    # Two actors in the fixture. The Rust probe assigns their actual seats.
    def player(hand, battlefield):
        return dict(life=40, hand=hand, battlefield=battlefield, graveyard=[],
                    library=["Island", "Runeclaw Bear", "Forest", "Wind Drake"] * 5)

    a = player([name], ["Runeclaw Bear", "Plains", "Mountain", "Forest"])
    b = player(["Shock"], ["Rumbling Baloth", "Mountain"])
    setup = {}
    if name in TAPPED:
        setup["tap_foe"] = True
    elif name in {"Armed Response", "Practiced Tactics"}:
        # Four Equipment or two party members deal exactly lethal to a 4/4.
        if name == "Armed Response":
            a["battlefield"] += ["Bone Saw", "Short Sword", "Leonin Scimitar", "Bonesplitter"]
        else:
            a["battlefield"] += ["Universal Automaton", "Prodigal Sorcerer"]
        setup["mesa_setup"] = "unblocked"
    elif name in BLOCK:
        if name == "Dissension in the Ranks":
            a["battlefield"].append("Memnite")
        elif name == "Time to Reflect":
            a["battlefield"][0] = "Walking Corpse"
        elif name == "You Cannot Pass!":
            a["battlefield"][0] = "Isamaru, Hound of Konda"
        elif name == "Surge of Righteousness":
            b["battlefield"][0] = "Walking Corpse"
        setup["hand_setup"] = "blockers"
    elif name in {"Penance Stare", "Searing Light", "Puncturing Light", "Terashi's Verdict"}:
        setup["terra_setup"] = "attack"  # The attacking Bear is 2/2 with mana value two.
    elif name in {"Avenging Arrow", "Executioner's Swing", "Reciprocate"}:
        setup["mesa_setup"] = "postcombat"
    elif name in {"Crushing Pain", "Fatal Blow", "Mirrodin Avenged", "You Are Already Dead"}:
        a["hand"].append("Shock")
        setup["hand_setup"] = "wound"
    elif name in {"Grim Wanderer", "Reenact the Crime"}:
        a["hand"].append("Shock")
        b["battlefield"][0] = "Runeclaw Bear"
        setup["terra_setup"] = "kill"
    elif name in {"Cut the Earthly Bond", "Feast of Dreams", "Venomous Vines"}:
        a["hand"].append("Holy Strength")
        setup["pre_aura"] = True
    elif name in {"Hewed Stone Retainers", "Illusory Angel", "Skyshroud Condor",
                  "Talara's Battalion", "Cradle to Grave"}:
        a["hand"].append("Llanowar Elves")
        setup["hand_setup"] = "precast"
    elif name in {"Avoid Fate", "Confound", "Intervene", "Keep Safe",
                  "Rebuff the Wicked", "Turn Aside"}:
        setup["mesa_setup"] = "shock_card"
    elif name in {"Stifle", "Squelch", "Tale's End"}:
        b["battlefield"].append("Prodigal Sorcerer")
        setup["mesa_setup"] = "activated"
    elif name == "Abjure":
        a["battlefield"].append("Wind Drake")
        setup["mesa_setup"] = "spell_stack"
    elif name == "Second Guess":
        a["hand"].append("Memnite")
        setup.update(terra_setup="own_spell", mesa_setup="spell_stack")
    elif name == "Sideswipe":
        b["hand"] = ["Glacial Ray"]
        setup["mesa_setup"] = "spell_stack"
    elif name == "Double Major":
        a["hand"].append("Memnite")
        setup["terra_setup"] = "own_spell"
    elif name == "Rust":
        b["battlefield"] = ["Hedron Archive", "Island", "Island"]
        setup["hand_setup"] = "artifact_ability"
    elif name == "Laquatus's Disdain":
        b["battlefield"] = ["Island"] * 3
        b["graveyard"] = ["Think Twice"]
        setup["hand_setup"] = "flashback"
    elif name == "Evermind":
        # This Arcane spell has no mana cost. Exercise an actual free cast.
        a["battlefield"].append("Omniscience")
    elif name == "Gaze of Justice":
        a["battlefield"] += ["Elite Vanguard"] * 3
    elif name == "Death's Duet":
        a["graveyard"] = ["Walking Corpse", "Memnite"]
    elif name in PERMANENTS:
        b["battlefield"][0] = PERMANENTS[name]
    elif name in GRAVEYARD:
        a["graveyard"] = [GRAVEYARD[name]]
    else:
        return row
    fixture = dict(name=name, players=[a, b], start=dict(active=0, phase="main1", turn=5))
    return dict(row, fixture=fixture, **setup)
