//! Project SA's prepared copies as independent spell faces on the owning
//! physical printing. Only the engine decides when a copy exists or can be cast.
use super::*;
use serde_json::{json, Value};

fn text(p: &Printing, key: &str) -> Option<&'static str> {
    p.chain?
        .trigger_texts
        .iter()
        .find_map(|(k, t)| (*k == key).then_some(*t))
}

// A prepared name can also exist as an ordinary card. Use the creature's
// printing to disambiguate versions, translated text and token producers.
static FACES: LazyLock<HashMap<&'static str, Printing>> = LazyLock::new(|| {
    let mut faces = HashMap::new();
    for front in CARDS.iter() {
        if !front.script.lines().any(|s| s == "AlternateMode:Prepare") {
            continue;
        }
        let Some((_, script)) = front.script.split_once("\nALTERNATE\n") else {
            continue;
        };
        let script = script.trim_start();
        let Some(name) = script.lines().find_map(|s| s.strip_prefix("Name:")) else {
            continue;
        };
        let Some(zh) = text(front, "PrepareName") else {
            continue;
        };
        let Some(rules) = text(front, "PrepareRules") else {
            continue;
        };
        faces.insert(
            front.name,
            Printing {
                name,
                script,
                zh,
                self_trigger: rules,
                copy_rules: rules,
                target_text: rules,
                ..*front
            },
        );
    }
    faces
});

pub(super) fn by_name(name: &str) -> Option<&'static Printing> {
    FACES
        .iter()
        .filter(|(_, p)| p.name == name)
        .min_by_key(|(host, _)| *host)
        .map(|(_, p)| p)
}

pub(crate) fn host(g: &Game, id: ObjectId) -> Option<ObjectId> {
    g.prepared_source(id).or_else(|| g.prepared_cast_source(id))
}

pub(crate) fn face(g: &Game, id: ObjectId) -> Option<&'static Printing> {
    if let Some(source) = host(g, id) {
        return FACES.get(g.obj(source).card.name.as_str());
    }
    let obj = g.obj(id);
    if obj.token && obj.ext.prepared {
        return by_name(&obj.card.name);
    }
    None
}

pub(crate) fn display(g: &Game, ids: &Printings, id: ObjectId, zone: &str) -> Option<Value> {
    let obj = g.obj(id);
    let parent = if obj.zone == Zone::Command {
        g.effect_host(id)
    } else {
        id
    };
    let p = face(g, parent)?;
    let zone = if parent == id { zone } else { "Command" };
    let field = |k: &str| {
        p.script
            .lines()
            .find_map(|s| s.strip_prefix(k))
            .unwrap_or("")
    };
    let cost: String = field("ManaCost:")
        .split_whitespace()
        .map(|m| match m.as_bytes() {
            [a, b] if b"WUBRG".contains(a) && b"WUBRGP".contains(b) => {
                format!("{{{}/{}}}", *a as char, *b as char)
            }
            _ => format!("{{{m}}}"),
        })
        .collect();
    let shown = if zone == "Stack" {
        obj.moved_from.unwrap_or(id)
    } else {
        id
    };
    Some(
        json!({"id":shown.0+1,"ownerSeat":obj.owner.0+1,"name":p.name,
        "printingKey":ids.key(g,parent),"stateName":"PreparedSpell","zone":zone,
        "currentRules":p.self_trigger,"currentType":field("Types:"),"manaCost":cost,
        "keywords":[],"creature":false,"land":false,"tapped":false}),
    )
}

pub(crate) fn prepared(g: &Game, ids: &Printings, id: ObjectId) -> Option<Value> {
    let copy = g.prepared_copy_of(id)?;
    display(g, ids, copy, "Exile")
}

// The resolved spell has ceased to exist. The temporary effect in command
// now owns a different, repeatable mana ability until the cleanup step.
pub(super) fn channel(g: &Game, id: ObjectId) -> Option<&'static Printing> {
    if g.obj(id).zone != Zone::Command || g.obj(id).card.name != "Channel" {
        return None;
    }
    let parent = g.effect_host(id);
    (parent != id)
        .then(|| face(g, parent))
        .flatten()
        .filter(|p| p.name == "Channel")
}

pub(crate) fn command_cards<'a>(
    g: &'a Game,
    ids: &'a Printings,
    player: PlayerId,
) -> impl Iterator<Item = Value> + 'a {
    g.mem.command.iter().copied().filter_map(move |id| {
        if g.obj(id).controller != player {
            return None;
        }
        let face = channel(g, id)?;
        Some(json!({"id":id.0+1,"ownerSeat":player.0+1,"name":face.name,
            "printingKey":ids.key(g,g.effect_host(id)),"zone":"Command",
            "currentRules":face.self_trigger,"currentType":"Effect","manaCost":"",
            "keywords":[],"creature":false,"land":false,"tapped":false}))
    })
}

pub(super) fn answer(g: &Game, action: &Action) -> Option<Answer> {
    let Action::Cast { card, choices } = action else {
        return None;
    };
    g.prepared_source(*card)?;
    let p = face(g, *card)?;
    let variable = p
        .script
        .lines()
        .find_map(|l| l.strip_prefix("ManaCost:"))
        .is_some_and(|s| s.split_whitespace().any(|c| c == "X"));
    Some(if !choices.targets.is_empty() || variable {
        Answer::CastPath(cast_path::Path::new(*card))
    } else {
        Answer::Submit(action.clone())
    })
}

// The broad enumerator may stop after the first action for a physical card.
// Include each independently castable copy once. Normal activated and mana
// abilities retain the original permanent's ID.
pub(super) fn append(g: &Game, player: PlayerId, actions: &mut Vec<Action>) {
    for &id in &g.battlefield {
        let Some(copy) = g.prepared_copy_of(id) else {
            continue;
        };
        if g.prepared_caster(copy) != Some(player)
            || actions
                .iter()
                .any(|a| matches!(a,Action::Cast{card,..}if *card==copy))
        {
            continue;
        }
        if let Some(a) = g.legal_actions_of_card(player, copy).into_iter().find(|a| {
            matches!(a,Action::Cast{card,..} if *card==copy) && g.check_action(player, a).is_ok()
        }) {
            actions.push(a)
        }
    }
}

// Secondary spell choices use the actual legal actions for this particular
// copy. A collision with a separately registered card must not affect scoring.
pub(super) fn score(g: &Game, who: PlayerId, a: &Action) -> Option<i32> {
    let Action::Cast { card, choices } = a else {
        return None;
    };
    // The prepared spell has its own cost and targets. Do not apply
    // its targeting restrictions to the permanent that prepares it.
    let obj = g.obj(*card);
    if obj.zone == Zone::Hand && !obj.token && choices.targets.is_empty()
        && FACES.contains_key(obj.card.name.as_str()) {
        return Some(3);
    }
    g.prepared_source(*card)?;
    let name = g.obj(*card).card.name.as_str();
    let target = choices.targets.iter().flatten().next().copied();
    let mine = |id| g.obj(id).controller == who;
    let score = match (name, target) {
        ("Vicious Verse" | "Lightning Bolt", Some(Target::Player(p))) if p != who => 10,
        ("Lightning Bolt", Some(Target::Object(id))) if !mine(id) => 12,
        (
            "Swords to Plowshares" | "Rocket Volley" | "Unwind History" | "Simple Subtraction",
            Some(Target::Object(id)),
        ) if !mine(id) => 12,
        ("Ancestral Craving" | "Sign in Blood", Some(Target::Player(p)))
            if p == who && g.player(p).life > 3 =>
        {
            9
        }
        ("Ancestral Recall" | "Stream of Life" | "Braingeyser", Some(Target::Player(p)))
            if p == who =>
        {
            8 + choices.x as i32
        }
        ("Secret Rendezvous", Some(Target::Player(p))) if p != who => 6,
        ("Reanimate", Some(Target::Object(id)))
            if g.player(who).life > g.obj(id).card.mana_cost.mana_value() as i32 =>
        {
            9
        }
        ("Raise Dead" | "Regrowth" | "Restore Relic", Some(Target::Object(_))) => 8,
        (
            "Swords to Plowshares"
            | "Rocket Volley"
            | "Simple Subtraction"
            | "Lightning Bolt"
            | "Reanimate",
            _,
        ) => 0,
        (_, Some(Target::Object(_)))
            if choices
                .targets
                .iter()
                .flatten()
                .all(|t| matches!(t,Target::Object(id) if mine(*id))) =>
        {
            7 + choices.targets.iter().flatten().count() as i32
        }
        ("Seething Song" | "Channel" | "Molten Tide" | "Striking Palette", None)
            if g.player(who).hand.is_empty() =>
        {
            0
        }
        ("Run the Play", None) => 2,
        ("Exsanguinate" | "Oracle's Gift" | "Next Iteration", None) if choices.x == 0 => 0,
        (_, None) => 5 + choices.x.min(20) as i32,
        _ => 0,
    };
    Some(score)
}
