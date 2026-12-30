//! Evaluate each assignment as a whole, including independent target groups.
use super::*;

pub(super) fn score(g: &Game, who: PlayerId, p: &Printing, action: &Action) -> i32 {
    let Action::Cast { choices, .. } = action else {
        return 0;
    };
    let script = p.script;
    let x = choices.x.min(50) as i32;
    let player = g.player(who);
    let spell = script
        .lines()
        .find(|l| l.starts_with("A:SP$ "))
        .unwrap_or("");
    let response = spell.starts_with("A:SP$ ChangeTargets")
        || spell.starts_with("A:SP$ CopySpellAbility")
        || spell.contains("ValidTgts$ Spell")
        || spell.contains("PreventDamage");
    if !g.stack.is_empty() && !response && g.stack.last().is_some_and(|s| s.controller == who) {
        return 0;
    }
    if script.contains("PayLife<X>") && x + 2 >= player.life {
        return 0;
    }
    if script.contains("ManaCost:X") && x == 0 && !script.contains("cmcEQX") {
        return 0;
    }
    if script.contains("A:SP$ Draw") && (x as usize >= player.library.len() || x > 5) {
        return 0;
    }
    let mut value = if choices.targets.is_empty() { 5 } else { 2 };
    for (slot, group) in choices.targets.iter().enumerate() {
        let root = script
            .lines()
            .filter(|l| l.contains("ValidTgts$"))
            .nth(slot)
            .unwrap_or(spell);
        let friendly = root.contains("YouCtrl")
            || root.contains("YouOwn")
            || root.contains("NumAtt$ +")
            || root.contains("NumDef$ +")
            || root.contains("CounterType$ P1P1")
            || root.contains("DB$ GainLife")
            || root.contains("DB$ Draw")
            || root.contains("PreventDamage")
            || root.contains("DB$ Untap")
            || root.contains("KW$ ")
                && !root.contains("can't block")
                && !root.contains("CantBlock");
        for &target in group {
            let good = match target {
                Target::Player(id) => (id == who) == friendly,
                Target::Object(id) => {
                    let object = g.obj(id);
                    match object.zone {
                        Zone::Graveyard => {
                            object.owner == who || !root.contains("Destination$ Hand")
                        }
                        Zone::Stack => object.controller != who,
                        _ => (object.controller == who) == friendly,
                    }
                }
            };
            value += if good { 5 } else { -1 };
        }
    }
    if !choices.targets.is_empty()
        && choices.targets.iter().all(Vec::is_empty)
        && choices.modes.is_empty()
        && !script.contains("SubAbility$")
    {
        return 0;
    }
    value + x.min(6) + choices.modes.len() as i32
}
