//! Responses from a different seat. These check cast/response legality and the
//! final zone of the countered spell, not its effect when allowed to resolve.
use super::*;
use mtg_engine::Zone;

type Name = &'static str;

#[derive(Clone, Copy)]
pub struct Case {
    spell: Name,
    reply: Name,
    creature: bool,
    target: [Aim; 3],
    outcome: Outcome,
}

#[derive(Clone, Copy)]
enum Outcome {
    Counter(Zone),
    Shuffle,
    Rescue,
    Tax(bool, u32),
    Uncounterable,
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(" | ").find_map(|s| s.strip_prefix(key))
}

fn simple_mana(text: &str) -> bool {
    !text.is_empty()
        && text.split_whitespace().all(|s| {
            matches!(s, "W" | "U" | "B" | "R" | "G") || s.parse::<u32>().is_ok_and(|n| n <= 12)
        })
        && text.split_whitespace().count() <= 6
}

// Explicit target groups follow the source script's SubAbility chain.
// Use different objects for repeated groups, including a non-adjacent opponent.
#[derive(Clone, Copy)]
enum Aim {
    Us,
    Other,
    Next,
    Second,
    You,
    Them,
    Land,
    Grave,
    None,
}
fn aims(s: &str) -> Option<[Aim; 3]> {
    let mut result = [Aim::None; 3];
    let Some(mut line) = s.lines().find(|l| l.starts_with("A:SP$ ")) else {
        return Some(result);
    };
    let mut pos = 0;
    for _ in 0..12 {
        if let Some(t) = field(line, "ValidTgts$ ") {
            if pos == 3
                || line.contains("TargetType$ ")
                || line.contains("TargetMin$")
                || line.contains("TargetMax$")
                || line.contains("TgtZone$ ")
            {
                return None;
            }
            result[pos] = match t {
                _ if line.contains("TargetsWithDefinedController$ NextOpponentToYourLeft") => {
                    Aim::Next
                }
                _ if line.contains("TargetsWithDefinedController$ ParentTarget")
                    && pos > 0
                    && matches!(result[0], Aim::Other) =>
                {
                    Aim::Second
                }
                "Creature" if line.contains("Origin$ Graveyard") => Aim::Grave,
                "Creature.YouCtrl" | "Permanent.YouCtrl" => Aim::Us,
                "Creature.OppCtrl"
                | "Creature.YouDontCtrl"
                | "Creature.YouDontCtrl,Planeswalker.YouDontCtrl"
                | "Permanent.YouDontCtrl"
                | "Creature.withFlying" => Aim::Other,
                "Land" | "Land.YouCtrl" => Aim::Land,
                "Opponent" | "Player,Planeswalker" | "Player" => Aim::Them,
                "Creature"
                | "Creature,Planeswalker"
                | "Creature,Planeswalker,Battle"
                | "Creature,Planeswalker,Vehicle"
                | "Creature.NotDefinedTargeted"
                | "Creature.NotDefinedParentTarget"
                | "Permanent"
                | "Any" => {
                    if pos == 0 {
                        Aim::Us
                    } else if pos == 1 {
                        Aim::Other
                    } else {
                        Aim::You
                    }
                }
                _ => return None,
            };
            pos += 1;
        }
        let Some(next) = field(line, "SubAbility$ ") else {
            return Some(result);
        };
        line = s.lines().find_map(|l| {
            l.strip_prefix("SVar:")?
                .strip_prefix(next)?
                .strip_prefix(':')
        })?;
    }
    None
}

// A castable front face with an ordinary mana cost, no cast-time choices
// or triggers and (for nonpermanent spells) up to three simple target groups.
fn candidate(s: &str) -> Option<(bool, [Aim; 3])> {
    let mut creature = false;
    let mut spell = false;
    let mut spell_action = false;
    let mut cost = false;
    for l in s.lines() {
        if let Some(t) = l.strip_prefix("Types:") {
            if t.split_whitespace().any(|w| {
                matches!(
                    w,
                    "Land"
                        | "Aura"
                        | "Battle"
                        | "Scheme"
                        | "Plane"
                        | "Conspiracy"
                        | "Vanguard"
                        | "Dungeon"
                        | "Phenomenon"
                )
            }) {
                return None;
            }
            creature = t.split_whitespace().any(|w| w == "Creature");
            spell = t
                .split_whitespace()
                .any(|w| matches!(w, "Sorcery" | "Instant"));
            if !creature
                && !spell
                && !t
                    .split_whitespace()
                    .any(|w| matches!(w, "Artifact" | "Enchantment" | "Planeswalker"))
            {
                return None;
            }
        } else if let Some(m) = l.strip_prefix("ManaCost:") {
            cost = simple_mana(m);
        } else if l.starts_with("A:SP$ ") {
            if !spell || spell_action {
                return None;
            }
            if !l.split(" | ").all(|arg| {
                matches!(
                    arg.split('$').next().unwrap().trim(),
                    "A:SP"
                        | "ValidTgts"
                        | "TgtPrompt"
                        | "NumAtt"
                        | "NumDef"
                        | "KW"
                        | "CounterNum"
                        | "CounterType"
                        | "NumDmg"
                        | "NumCards"
                        | "TokenAmount"
                        | "TokenScript"
                        | "LifeAmount"
                        | "Defined"
                        | "Amount"
                        | "SpellDescription"
                        | "Destination"
                        | "Origin"
                        | "Destroy"
                        | "SubAbility"
                )
            }) {
                return None;
            }
            if !matches!(
                field(l, "A:SP$ ")?,
                "Token"
                    | "Draw"
                    | "GainLife"
                    | "Pump"
                    | "PutCounter"
                    | "DealDamage"
                    | "Destroy"
                    | "Tap"
                    | "Untap"
                    | "ChangeZone"
                    | "Mill"
                    | "Scry"
            ) {
                return None;
            }
            spell_action = true;
        } else if l.starts_with("K:") {
            if !matches!(
                l[2..].split(':').next()?,
                "Flying"
                    | "Haste"
                    | "Trample"
                    | "First Strike"
                    | "Double Strike"
                    | "Vigilance"
                    | "Reach"
                    | "Menace"
                    | "Lifelink"
                    | "Indestructible"
                    | "Hexproof"
                    | "Deathtouch"
                    | "Defender"
                    | "Flash"
                    | "Prowess"
                    | "Equip"
                    | "Crew"
                    | "Ward"
                    | "etbCounter"
                    | "Landwalk"
                    | "Partner"
                    | "Shroud"
                    | "Devoid"
                    | "Changeling"
                    | "Infect"
                    | "Toxic"
                    | "Fear"
                    | "Shadow"
                    | "Bushido"
                    | "Exalted"
                    | "Cumulative upkeep"
                    | "Echo"
                    | "Soulbond"
                    | "Unblockable"
                    | "Skulk"
                    | "Flanking"
                    | "Poisonous"
                    | "Persist"
                    | "Undying"
                    | "Wither"
                    | "Annihilator"
                    | "Provoke"
                    | "ETBReplacement"
                    | "TypeCycling"
                    | "Cycling"
            ) {
                return None;
            }
        } else if l.starts_with("T:")
            && (l.contains("SpellCast")
                || l.contains("SpellAbilityCast")
                || l.contains("Destination$ Stack")
                || l.contains("Origin$ Stack")
                || l.contains("TriggerZones$ Stack")
                || l.contains("Mode$ BecomesTarget")
                || l.contains("TriggerZones$ Graveyard"))
        {
            return None;
        } else if l.starts_with("S:")
            && (l.contains("Cost")
                || l.contains("CantBe")
                || l.contains("Cast")
                || l.contains("Play")
                || l.contains("Stack")
                || l.contains("EffectZone$ All"))
        {
            return None;
        } else if l.starts_with("R:")
            && (l.contains("Event$ Counter")
                || l.contains("Stack")
                || l.contains("ActiveZones$ All"))
            || l.starts_with("ALTERNATE")
            || l.starts_with("AlternateMode:")
            || l.starts_with("SPECIALIZE")
            || l.starts_with("Variant:")
        {
            return None;
        }
    }
    if !cost
        || spell_action != spell
        || s.contains("can't be countered")
        || s.contains("As an additional cost")
    {
        return None;
    }
    if s.contains("CharacteristicDefining$ True | ExcludeZone$ Battlefield | SetPower$ 1 | SetToughness$ 1 | AddType$ Creature") {creature=true;}
    Some((creature, aims(s)?))
}

pub fn matrix() -> Vec<Case> {
    let mut out = vec![];
    let mut answers = vec![];
    let mut taxes = vec![];
    for p in practice::CARDS {
        let lines: Vec<_> = p.script.lines().collect();
        if lines.len() != 5
            || lines[2] != "Types:Instant"
            || !lines[3].starts_with("A:SP$ Counter | TargetType$ Spell |")
        {
            continue;
        }
        let a = lines[3];
        if !a.split(" | ").all(|arg| {
            matches!(
                arg.split('$').next().unwrap().trim(),
                "A:SP"
                    | "TargetType"
                    | "ValidTgts"
                    | "TgtPrompt"
                    | "Destination"
                    | "SpellDescription"
                    | "UnlessCost"
                    | "UnlessPayer"
            )
        }) {
            continue;
        }
        let types = match field(a, "ValidTgts$ ") {
            Some("Card") => None,
            Some("Creature" | "Card.Creature") => Some(true),
            Some("Card.nonCreature") => Some(false),
            _ => continue,
        };
        let dest = match field(a, "Destination$ ") {
            None => Zone::Graveyard,
            Some("Exile") => Zone::Exile,
            Some("TopOfLibrary") => Zone::Library,
            _ => continue,
        };
        if let Some(n) = field(a, "UnlessCost$ ") {
            if types.is_none()
                && dest == Zone::Graveyard
                && field(a, "UnlessPayer$ ") == Some("TargetedController")
            {
                if let Ok(price) = n.parse::<u32>() {
                    taxes.push((p.name, price));
                }
            }
        } else {
            answers.push((p.name, types, dest));
        }
    }
    assert!(answers.len() >= 7 && taxes.len() >= 3);
    let eligible = |creature| {
        answers
            .iter()
            .copied()
            .filter(|(_, ty, _)| ty.is_none_or(|v| v == creature))
            .collect::<Vec<_>>()
    };
    let c = eligible(true);
    let n = eligible(false);
    for p in practice::CARDS {
        let Some((creature, target)) = candidate(p.script) else {
            continue;
        };
        let replies = if creature { &c } else { &n };
        let hash = p
            .name
            .bytes()
            .fold(0usize, |a, v| a.wrapping_mul(31).wrapping_add(v as usize));
        let (reply, _, zone) = replies[hash % replies.len()];
        let shuffles = p.script.contains("Destination$ Graveyard")
            && (p.script.contains("ReplaceWith$ DBShuffle")
                || p.script
                    .lines()
                    .any(|l| l.contains("Execute$ TrigShuffle") && l.contains("Origin$ Any")))
            && p.script.contains("Destination$ Library | Shuffle$ True");
        let outcome = if shuffles && zone == Zone::Graveyard {
            Outcome::Shuffle
        } else {
            Outcome::Counter(zone)
        };
        out.push(Case {
            spell: p.name,
            creature,
            target,
            reply,
            outcome,
        });
    }
    for (reply, price) in taxes {
        for spell in ["Grizzly Bears", "Memnite", "Runeclaw Bear"] {
            for pay in [false, true] {
                out.push(Case {
                    spell,
                    creature: true,
                    reply,
                    target: [Aim::None; 3],
                    outcome: Outcome::Tax(pay, price),
                });
            }
        }
    }
    for (reply, _, _) in c {
        for spell in ["Grizzly Bears", "Memnite", "Runeclaw Bear"] {
            out.push(Case {
                spell,
                creature: true,
                reply,
                target: [Aim::None; 3],
                outcome: Outcome::Rescue,
            });
        }
        for spell in [
            "Thrun, the Last Troll",
            "Carnage Tyrant",
            "Great Sable Stag",
        ] {
            out.push(Case {
                spell,
                creature: true,
                reply,
                target: [Aim::None; 3],
                outcome: Outcome::Uncounterable,
            });
        }
    }
    out
}

impl Case {
    pub fn family(&self) -> &'static str {
        match self.outcome {
            Outcome::Shuffle => "stack-shuffle",
            Outcome::Counter(_) if !matches!(self.target[1], Aim::None) => "stack-multitarget",
            Outcome::Counter(Zone::Exile) => "stack-exile",
            Outcome::Counter(Zone::Library) => "stack-library",
            Outcome::Counter(_) if !matches!(self.target[0], Aim::None) => "stack-targeted",
            Outcome::Counter(_) => "stack-counter",
            Outcome::Tax(true, _) => "stack-pay",
            Outcome::Tax(false, _) => "stack-decline",
            Outcome::Uncounterable => "stack-uncounterable",
            Outcome::Rescue => "stack-rescue",
        }
    }
    pub fn key(&self, seats: usize) -> String {
        format!("{seats}|{}|{}|{}", self.family(), self.spell, self.reply)
    }
    pub fn check(self, db: &mut CardDb, seats: usize, row: &mut Value) {
        let b = PlayerId((seats - 1) as u8);
        let wrong = if self.creature {
            "Negate"
        } else {
            "Essence Scatter"
        };
        let mut us = vec![self.spell];
        if matches!(self.outcome, Outcome::Rescue) {
            us.push("Counterspell");
        }
        let mut players = vec![json!({"life":20,"library":["Forest","Forest","Forest"]}); seats];
        players[0]["hand"] = json!(us);
        players[0]["battlefield"] = json!(["Grizzly Bears"]);
        if !matches!(self.target[0], Aim::None) {
            players[0]["battlefield"] = json!(["Grizzly Bears", "Island", "Memnite"]);
            players[0]["graveyard"] = json!(["Runeclaw Bear"]);
            players[b.0 as usize]["battlefield"] =
                json!(["Storm Crow", "Plains", "Fugitive Wizard"]);
        }
        if seats > 2 && self.target.iter().any(|a| matches!(a, Aim::Next)) {
            players[1]["battlefield"] = json!(["Savannah Lions"]);
        }
        players[b.0 as usize]["hand"] = json!([self.reply, wrong]);
        let scenario = serde_json::from_value(
            json!({"name":"stack","players":players,"start":{"turn":5,"active":0,"phase":"main1"}}),
        )
        .unwrap();
        let mut g: Game = scenario::build(db, &scenario).unwrap().into();
        for p in [A, b] {
            for color in 0..6 {
                g.players[p.0 as usize]
                    .pool
                    .add_n(Mana::new(color, None, ManaVia::Effect), 8);
            }
        }
        let bear = g.battlefield[0];
        let find = |name| {
            Target::Object(
                *g.battlefield
                    .iter()
                    .find(|&&id| g.obj(id).card.name == name)
                    .unwrap(),
            )
        };
        let target: Vec<Target> = self
            .target
            .iter()
            .filter_map(|t| {
                Some(match t {
                    Aim::None => return None,
                    Aim::Us => Target::Object(bear),
                    Aim::Other => find("Storm Crow"),
                    Aim::Next => find(if seats == 2 {
                        "Storm Crow"
                    } else {
                        "Savannah Lions"
                    }),
                    Aim::Second => find("Fugitive Wizard"),
                    Aim::You => find("Memnite"),
                    Aim::Them => Target::Player(b),
                    Aim::Land => find("Island"),
                    Aim::Grave => Target::Object(g.player(A).graveyard[0]),
                })
            })
            .collect();
        let spell = player_spell(&mut g, A, self.spell, &target, row);
        row["stage"] = json!("response legality");
        for _ in 0..seats - 1 {
            assert!(matches!(g.pending(), Decision::Priority { .. }));
            send(&mut g, Action::Pass);
        }
        assert_eq!(g.pending().player(), Some(b));
        let wrong_id = g.player(b).hand[1];
        assert!(g
            .check_action(b, &Action::cast(wrong_id, vec![Target::Object(spell)]))
            .is_err());
        assert!(
            menu_cast(&g, wrong_id, &[spell], &[], row).is_none(),
            "wrong spell type selectable"
        );
        let response = player_spell(&mut g, b, self.reply, &[Target::Object(spell)], row);
        if matches!(self.outcome, Outcome::Rescue) {
            player_spell(&mut g, A, "Counterspell", &[Target::Object(response)], row);
        }
        if let Outcome::Tax(pay, price) = self.outcome {
            for _ in 0..=seats {
                if !matches!(g.pending(), Decision::Priority { .. }) {
                    break;
                }
                send(&mut g, Action::Pass);
            }
            row["stage"] = json!("optional payment");
            assert_eq!(g.pending().player(), Some(A));
            assert_eq!(g.pay_question_cost().unwrap().mana.generic, price);
            let m = practice::menu(&g, &Selection::default(), false).unwrap();
            let k = if pay { "yes" } else { "no" };
            let Answer::Submit(a) = m.choices.into_iter().find(|x| x.key == k).unwrap().answer
            else {
                panic!("tax button")
            };
            send(&mut g, a);
        }
        row["stage"] = json!("resolution");
        settle(&mut g);
        let mut next = g.obj(spell).moved_to.unwrap();
        if matches!(self.outcome, Outcome::Shuffle) && g.obj(next).zone == Zone::Gone {
            next = g.obj(next).moved_to.expect("missing shuffle");
        }
        let expected = match self.outcome {
            Outcome::Counter(zone) => zone,
            Outcome::Shuffle => Zone::Library,
            Outcome::Tax(false, _) => Zone::Graveyard,
            _ => Zone::Battlefield,
        };
        assert_eq!(g.obj(next).zone, expected);
        if matches!(self.outcome, Outcome::Shuffle) {
            assert!(g.player(A).library.contains(&next));
        } else if expected == Zone::Library {
            assert_eq!(g.player(A).library.last().copied(), Some(next));
        }
        if expected == Zone::Battlefield {
            assert_eq!(g.obj(next).controller, A);
        }
        assert!(g
            .player(b)
            .graveyard
            .contains(&g.obj(response).moved_to.unwrap()));
        assert!(g.player(b).hand.contains(&wrong_id));
        assert!(g.battlefield.contains(&bear));
        assert_eq!(g.obj(bear).damage, 0);
        assert_eq!(g.card_view(bear).power, Some(2));
        assert!(g.stack.is_empty());
    }
}
