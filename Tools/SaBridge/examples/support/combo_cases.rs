//! Combine roles, never store a hand-picked list of interactions. Scripts with
//! extra abilities that invalidate the expected result are out of scope.
use super::*;
use mtgb_sa::Printing;
type Name = &'static str;

#[derive(Clone, Copy)]
pub enum Case {
    Host {
        host: Name,
        own: bool,
        aura: Name,
        damage: Name,
    },
    CostedDamage {
        maker: Name,
        spell: Name,
        same: bool,
    },
    Death {
        maker: Name,
        outlet: Name,
        watcher: Name,
    },
    Targets {
        maker: Name,
        spell: Name,
        picks: usize,
    },
}

fn printed(name: &str) -> &'static Printing {
    let deck = practice::CARDS;
    &deck[deck.binary_search_by_key(&name, |p| p.name).unwrap()]
}

fn number(script: &str, tag: &str) -> i32 {
    script
        .split_once(tag)
        .unwrap()
        .1
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

fn hosts(s: &str) -> bool {
    s.lines()
        .any(|l| l.starts_with("Types:") && l.contains("Creature"))
        && !s.contains("ALTERNATE")
        && s.lines().all(|l| {
            matches!(
                l.split_once(':').map(|p| p.0),
                Some("Types" | "Name" | "ManaCost" | "PT" | "Oracle")
            ) || matches!(
                l,
                "K:Hexproof"
                    | "K:Shroud"
                    | "K:Protection from red"
                    | "K:Protection from white"
                    | "K:Indestructible"
                    | "K:Flash"
                    | "K:First Strike"
                    | "K:Vigilance"
                    | "K:Flying"
            )
        })
}

fn creature_steps(s: &str) -> Vec<&str> {
    s.lines()
        .filter(|l| l.contains("ValidTgts$ Creature |"))
        .collect()
}

pub fn matrix() -> Vec<Case> {
    let mut out = vec![];
    let mut hosts_by_type = std::collections::BTreeMap::<&str, Vec<Name>>::new();
    let mut makers = vec![];
    let mut outlets = vec![];
    let mut auras = vec![];
    let mut damage = vec![];
    let mut watchers = vec![];
    let mut costed = vec![];
    let mut optional = vec![];
    let mut chained = vec![];
    for p in practice::CARDS {
        let s = p.script;
        let n = p.name;
        if s.contains("ALTERNATE") || s.contains("AlternateMode:") {
            continue;
        }
        if hosts(s) {
            let t = [
                "K:Indestructible",
                "K:Shroud",
                "K:Hexproof",
                "K:Protection from red",
                "K:Protection from white",
            ]
            .into_iter()
            .find(|k| s.contains(k));
            if let Some(key) = t {
                hosts_by_type.entry(key).or_default().push(n);
            }
        }
        if s.contains("K:Enchant:Creature\n")
            && s.contains("S:Mode$ CantAttack ")
            && s.contains("S:Mode$ CantBlock ")
            && s.lines().all(|l| {
                !l.starts_with("S:")
                    || l.starts_with("S:Mode$ CantAttack ")
                    || l.starts_with("S:Mode$ CantBlock ")
            })
            && s.lines()
                .all(|l| !l.starts_with("K:") || l == "K:Enchant:Creature")
            && !s.contains("SVar:")
            && !s.contains("\nT:")
            && !s.contains("\nA:")
            && !s.contains("Condition")
            && s.lines()
                .any(|l| l.starts_with("ManaCost:") && l.ends_with(" W"))
        {
            auras.push(n);
        }
        if s.contains("A:SP$ DealDamage | ValidTgts$ Any | NumDmg$ ")
            && s.contains(" damage to any target.\n")
            && s.lines()
                .any(|l| l.starts_with("ManaCost:") && l.ends_with('R') && l.len() <= 13)
            && !s.contains("SubAbility")
            && !s.contains("SVar:")
            && !s.contains("Color:")
            && !s.contains("K:")
            && !s.contains("S:")
            && !s.contains("Exile")
        {
            damage.push(n)
        }
        if s.contains("A:SP$ Token | TokenAmount$ 2 | TokenScript$ ")
            && s.contains("_1_1_")
            && s.contains("TokenOwner$ You")
            && !s.contains("K:")
            && !s.contains("SVar:")
            && !s.contains("Additional")
            && !s.contains("SubAbility")
            && !s.contains("Sac<")
            && !s.contains(" Devils")
            && !s.contains(" Pest")
        {
            makers.push(n);
        }
        if s.contains("A:SP$ DealDamage | Cost$ Sac<1/")
            && s.contains("NumDmg$ ")
            && (s.contains("Sac<1/Creature>") || s.contains("Sac<1/Artifact;Creature/"))
            && (s.contains("ValidTgts$ Any |") || s.contains("ValidTgts$ Creature |"))
            && ![
                "K:",
                "TargetMin",
                "TargetMax",
                "Condition",
                "Mode$",
                "SVar:",
            ]
            .iter()
            .any(|k| s.contains(k))
        {
            costed.push(n);
        }
        if s.contains("A:SP$ Draw")
            && s.contains("NumCards$ 2")
            && (s.contains("Sac<1/Creature>") || s.contains("Sac<1/Artifact;Creature/"))
            && (s.contains("Types:Instant") || s.contains("Types:Sorcery"))
            && !s.contains("DBMore")
        {
            outlets.push(n);
        }
        if s.contains(
            "T:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ ",
        ) && s.lines().any(|l| {
            l.starts_with("T:Mode$ ChangesZone | Origin$ Battlefield")
                && (l.contains("Creature.YouCtrl")
                    || l.contains("Card.Self,Creature.Other+YouCtrl"))
        }) && (s.contains("Defined$ Player.Opponent | LifeAmount$ 1 | SubAbility$ DBGain")
            || s.contains("Defined$ Player.Opponent | NumDmg$ 1 | SubAbility$ DBGain"))
            && s.contains("DBGain:DB$ GainLife | Defined$ You | LifeAmount$ 1")
            && !s.contains("Condition")
            && !s.contains("CheckSVar")
            && s.contains("you control dies,")
        {
            watchers.push(n);
        }
        if s.contains("ValidTgts$ Creature |")
            && s.contains("TargetMin$ 0 | TargetMax$ 2")
            && !s.contains("K:")
            && !s.contains("SubAbility")
            && !s.contains("SVar:")
            && !s.contains("Condition")
            && !s.contains("KW$")
            && (s.contains("A:SP$ Tap |")
                || s.contains("A:SP$ ChangeZone |") && s.contains("Destination$ Hand")
                || s.contains("A:SP$ PutCounter |") && s.contains("CounterType$ P1P1")
                || s.contains("A:SP$ Pump |") && s.contains("NumAtt$ +"))
        {
            optional.push(n);
        }
        if (s.contains("A:SP$ Pump | ValidTgts$ Creature |")
            || s.contains("A:SP$ PutCounter | ValidTgts$ Creature |"))
            && !s.contains("K:")
            && !s.contains("TargetMin")
            && !s.contains("Condition")
        {
            let steps = creature_steps(s);
            if (2..=3).contains(&steps.len())
                && steps.iter().all(|l| {
                    l.contains("CounterType$ P1P1 | CounterNum$ ") || l.contains("NumAtt$ +")
                })
            {
                chained.push(n);
            }
        }
    }
    assert_eq!(hosts_by_type.len(), 5);
    assert!(
        auras.len() >= 2
            && damage.len() >= 2
            && makers.len() >= 4
            && watchers.len() >= 2
            && outlets.len() >= 3
            && optional.len() >= 2
            && chained.len() >= 3
            && costed.len() >= 2
    );
    eprintln!("roles: auras={auras:?} damage={damage:?} makers={makers:?} outlets={outlets:?} watchers={watchers:?} optional={optional:?} chained={chained:?} costed={costed:?}");
    // Bound the default cross product without losing a keyword or target side.
    let mut subjects = vec!["Grizzly Bears"];
    for group in hosts_by_type.values() {
        subjects.extend(group.iter().take(2).copied())
    }
    for host in subjects {
        for own in [true, false] {
            for &aura in &auras {
                for &damage in &damage {
                    out.push(Case::Host {
                        host,
                        own,
                        aura,
                        damage,
                    })
                }
            }
        }
    }
    for maker in makers {
        for &spell in &costed {
            for same in [true, false] {
                out.push(Case::CostedDamage { maker, spell, same });
            }
        }
        for &outlet in &outlets {
            for &watcher in &watchers {
                out.push(Case::Death {
                    maker,
                    outlet,
                    watcher,
                });
            }
        }
        for &spell in &optional {
            for picks in 0..=2 {
                out.push(Case::Targets {
                    maker,
                    spell,
                    picks,
                })
            }
        }
        for &spell in &chained {
            for picks in 1..=2 {
                out.push(Case::Targets {
                    maker,
                    spell,
                    picks,
                })
            }
        }
    }
    out
}

impl Case {
    pub fn key(&self, seats: usize) -> String {
        match self {
            Case::Host {
                host,
                own,
                aura,
                damage,
            } => format!("{seats}|host|{host}|{own}|{aura}|{damage}"),
            Case::CostedDamage { maker, spell, same } => {
                format!("{seats}|costed|{maker}|{spell}|{same}")
            }
            Case::Death {
                maker,
                outlet,
                watcher,
            } => format!("{seats}|death|{maker}|{outlet}|{watcher}"),
            Case::Targets {
                maker,
                spell,
                picks,
            } => format!("{seats}|targets|{maker}|{spell}|{picks}"),
        }
    }
    pub fn family(&self) -> &'static str {
        match self {
            Case::Host { .. } => "host",
            Case::CostedDamage { .. } => "costed",
            Case::Death { .. } => "death",
            Case::Targets { .. } => "targets",
        }
    }
    pub fn check(self, db: &mut CardDb, seats: usize, row: &mut Value) {
        match self {
            Case::Host {
                host,
                own,
                aura,
                damage,
            } => attachment(db, seats, row, host, own, aura, damage),
            Case::CostedDamage { maker, spell, same } => {
                costed_damage(db, seats, row, maker, spell, same)
            }
            Case::Death {
                maker,
                outlet,
                watcher,
            } => death(db, seats, row, maker, outlet, watcher),
            Case::Targets {
                maker,
                spell,
                picks,
            } => targets(db, seats, row, maker, spell, picks),
        }
    }
}

fn attachment(
    db: &mut CardDb,
    seats: usize,
    row: &mut Value,
    host: Name,
    own: bool,
    aura: Name,
    damage: Name,
) {
    let mut g = if own {
        game(db, seats, &[aura, damage], &[host], &["Memnite"])
    } else {
        game(db, seats, &[aura, damage], &["Memnite"], &[host])
    };
    let permanent = |n| {
        *g.battlefield
            .iter()
            .find(|&&i| g.obj(i).card.name == n)
            .unwrap()
    };
    let id = permanent(host);
    let control = permanent("Memnite");
    let s = printed(host).script;
    let selectable = !s.contains("K:Shroud") && (own || !s.contains("K:Hexproof"));
    let can_attach = selectable && !s.contains("K:Protection from white");
    let can_damage = selectable && !s.contains("K:Protection from red");
    row["targetable"] = json!([can_attach, can_damage]);
    let target = if can_attach { id } else { control };
    for (spell, allowed) in [(aura, can_attach), (damage, can_damage)] {
        row["stage"] = json!(format!("legality {spell}"));
        let source = card(&g, spell);
        let a = Action::cast(source, vec![Target::Object(id)]);
        assert_eq!(g.check_action(A, &a).is_ok(), allowed, "action legality");
        if !allowed {
            assert!(
                menu_cast(&g, source, &[id], &[], row).is_none(),
                "illegal menu target"
            );
            assert!(
                payment::submit(&mut g.clone(), A, a).is_err(),
                "illegal target submitted"
            );
        }
        cast(
            &mut g,
            spell,
            &[if allowed { id } else { control }],
            &[],
            row,
        );
        if spell == aura {
            let new = *g
                .battlefield
                .iter()
                .find(|&&i| g.obj(i).card.name == aura)
                .unwrap();
            assert_eq!(g.obj(new).attached_to, Some(target));
        }
    }
    let hit = if can_damage { id } else { control };
    let dmg = number(printed(damage).script, "NumDmg$ ");
    let lethal = hit == control
        || (!s.contains("K:Indestructible") && dmg >= number(s.split_once("PT:").unwrap().1, "/"));
    assert_eq!(g.battlefield.contains(&hit), !lethal);
    if !lethal {
        assert_eq!(g.obj(hit).damage, dmg);
    }
    let fallen = lethal && hit == target;
    assert_eq!(
        g.player(A)
            .graveyard
            .iter()
            .any(|&i| g.obj(i).card.name == aura),
        fallen
    );
    assert_eq!(
        g.battlefield
            .iter()
            .any(|&i| g.obj(i).card.name == aura && g.obj(i).attached_to == Some(target)),
        !fallen
    );
}

fn make(g: &mut Game, maker: Name, row: &mut Value) -> Vec<ObjectId> {
    cast(g, maker, &[], &[], row);
    let tokens = g
        .battlefield
        .iter()
        .copied()
        .filter(|&i| g.obj(i).token && g.is_creature(i))
        .collect::<Vec<_>>();
    assert_eq!(tokens.len(), 2);
    tokens
}

// Targets are chosen before costs. A creature targeted and then sacrificed to
// pay for the same spell is a legal cast but the spell has no legal target on
// resolution. The alternative branch hits the last opponent's creature.
fn costed_damage(
    db: &mut CardDb,
    seats: usize,
    row: &mut Value,
    maker: Name,
    spell: Name,
    same: bool,
) {
    let mut g = game(db, seats, &[maker, spell], &[], &["Grizzly Bears"]);
    let tokens = make(&mut g, maker, row);
    let bear = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == "Grizzly Bears")
        .unwrap();
    let pick = if same { tokens[1] } else { bear };
    row["stage"] = json!(format!("menu {spell}"));
    let action =
        menu_cast(&g, card(&g, spell), &[pick], &[tokens[1]], row).expect("missing costed target");
    row["stage"] = json!(format!("pay {spell}"));
    send(&mut g, action);
    assert!(g.battlefield.contains(&bear));
    assert!(g.battlefield.contains(&tokens[0]) && !g.battlefield.contains(&tokens[1]));
    row["stage"] = json!(format!("resolve {spell}"));
    settle(&mut g);
    row["stage"] = json!(format!("verify {spell}"));
    let dmg = number(printed(spell).script, "NumDmg$ ");
    assert_eq!(g.battlefield.contains(&bear), same || dmg < 2);
    if same || dmg < 2 {
        assert_eq!(g.obj(bear).damage, if same { 0 } else { dmg });
    }
    assert!(g.battlefield.contains(&tokens[0]));
    assert!(g
        .player(A)
        .graveyard
        .iter()
        .any(|&id| g.obj(id).card.name == spell));
}

fn death(db: &mut CardDb, seats: usize, row: &mut Value, maker: Name, outlet: Name, watcher: Name) {
    let mut g = game(db, seats, &[maker, outlet], &[watcher], &[]);
    let tokens = make(&mut g, maker, row);
    let drawn = g.cards_drawn_this_turn(A);
    cast(&mut g, outlet, &[], &[tokens[1]], row);
    assert!(g.battlefield.contains(&tokens[0]) && !g.battlefield.contains(&tokens[1]));
    assert_eq!(g.cards_drawn_this_turn(A), drawn + 2);
    assert_eq!(g.player(A).life, 21);
    assert!(g.players.iter().skip(1).all(|p| p.life == 19));
    assert!(g.player(A).graveyard.iter().all(|&i| !g.obj(i).token));
}

fn targets(db: &mut CardDb, seats: usize, row: &mut Value, maker: Name, spell: Name, picks: usize) {
    let mut g = game(db, seats, &[maker, spell], &[], &["Grizzly Bears"]);
    let mut ids = make(&mut g, maker, row);
    ids.push(
        *g.battlefield
            .iter()
            .find(|&&i| g.obj(i).card.name == "Grizzly Bears")
            .unwrap(),
    );
    let s = printed(spell).script;
    let steps = creature_steps(s);
    // A group with an optional target count forbids duplicates within that
    // group. Distinct groups may reuse a target unless marked unique.
    let selected = if s.contains("TargetUnique$ True") {
        let mut order = ids[..steps.len()].to_vec();
        if picks == 2 {
            order.reverse();
        }
        order
    } else if steps.len() > 1 {
        (0..steps.len()).map(|i| ids[i % picks]).collect()
    } else {
        ids[..picks].to_vec()
    };
    if s.contains("TargetMin$ 0") || s.contains("TargetUnique$ True") {
        let id = card(&g, spell);
        let mut invalid = Action::cast(id, vec![Target::Object(ids[0]); 2]);
        if s.contains("TargetUnique$ True") {
            if let Action::Cast { choices, .. } = &mut invalid {
                choices.targets = vec![vec![Target::Object(ids[0])]; steps.len()]
            }
        }
        assert!(
            payment::submit(&mut g.clone(), A, invalid).is_err(),
            "illegal duplicate target"
        );
    }
    let tapped: Vec<_> = ids.iter().map(|&i| g.obj(i).tapped).collect();
    let powers: Vec<_> = ids.iter().map(|&i| g.card_view(i).power.unwrap()).collect();
    cast(&mut g, spell, &selected, &[], row);
    for ((&id, power), was_tapped) in ids.iter().zip(powers).zip(tapped) {
        if s.contains("A:SP$ ChangeZone") {
            if selected.contains(&id) {
                assert!(!g.battlefield.contains(&id));
                assert!(g.player(A).hand.iter().all(|&i| !g.obj(i).token));
            } else {
                assert!(g.battlefield.contains(&id));
            }
        } else if s.contains("A:SP$ Tap") {
            assert_eq!(g.obj(id).tapped, was_tapped || selected.contains(&id));
        } else {
            let mut gain = 0;
            for (index, &chosen) in selected.iter().enumerate() {
                if chosen == id {
                    let step = if steps.len() > 1 {
                        steps[index]
                    } else {
                        steps[0]
                    };
                    gain += if step.contains("NumAtt$ ") {
                        number(step, "NumAtt$ ")
                    } else {
                        number(step, "CounterNum$ ")
                    };
                }
            }
            assert_eq!(g.card_view(id).power.unwrap(), power + gain);
        }
    }
}
