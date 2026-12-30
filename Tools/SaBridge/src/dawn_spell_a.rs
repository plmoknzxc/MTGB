//! Dawn spell scenarios. Setup changes only the opening position. Follow zone
//! changes by physical identity, including costs, triggered casts and copies.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    decision::AltCast,
    Target::{Object, Player},
    Zone::{self, *},
};

#[track_caller]
fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?}: {e:?}"));
}
fn settled(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn until(g: &mut Game, n: &str, done: impl Fn(&Game) -> bool) {
    for _ in 0..300 {
        if done(g) {
            return;
        }

        let act = match g.pending() {
            Decision::PickTargets {
                options, player: A, ..
            } if n == "Healing Technique copy" => Action::PickTargets {
                targets: vec![*options
                    .iter()
                    .find(|&&t| matches!(t,Object(i) if g.obj(i).card.name=="Shock"))
                    .unwrap()],
            },
            Decision::Allocate {
                purpose: Purpose::ManaCombination,
                ..
            } if n == "Burnt Offering" => Action::Allocate {
                amounts: vec![1, 3],
            },
            Decision::Priority { .. } if n == "Ancestral Vision" && g.cast_window().is_some() => {
                let mut cast = Action::cast(g.cast_window().unwrap().card, vec![Player(A)]);
                if let Action::Cast { choices, .. } = &mut cast {
                    choices.alt = Some(AltCast::Free);
                }
                cast
            }
            Decision::PickOptions {
                purpose: Purpose::PayCost,
                ..
            } if n == "Abstruse Interference" => Action::yes(false),
            Decision::PickCards {
                mut options,
                min,
                max,
                ..
            } if !n.is_empty() && max > 0 => {
                let desired = match n {
                    "Devour Flesh"
                    | "Tribute to Hunger"
                    | "Entrapment Maneuver"
                    | "Grab the Reins" => "Rumbling Baloth",
                    "Rupture" | "Tip the Scales" | "Breaking of the Fellowship" => "Runeclaw Bear",
                    "Epic Experiment" => "Shock",
                    _ => "",
                };
                options.sort_by_key(|&id| g.obj(id).card.name != desired);
                let count = match n {
                    "Crumble to Dust" => max,
                    "Harmony of Nature"
                    | "Marshaling the Troops"
                    | "Cathartic Pyre"
                    | "Ill-Timed Explosion"
                    | "Mind Bomb" => max.min(2),
                    _ => min.max(1),
                };
                Action::PickCards {
                    cards: options.into_iter().take(count).collect(),
                }
            }
            Decision::PickTargets { options, .. }
                if matches!(
                    n,
                    "Fiery Encore"
                        | "Foray of Orcs"
                        | "Jailbreak"
                        | "Dreadmaw's Ire"
                        | "Imp's Mischief"
                        | "Epic Experiment"
                        | "Ancestral Vision"
                        | "It's Clobberin' Time!"
                        | "Edgar's Awakening"
                ) =>
            {
                let t = if matches!(n, "Imp's Mischief" | "Epic Experiment") {
                    Player(B)
                } else if n == "Ancestral Vision" {
                    Player(A)
                } else {
                    let desired = match n {
                        "Jailbreak" | "Edgar's Awakening" => "Walking Corpse",
                        "Dreadmaw's Ire" | "It's Clobberin' Time!" => "Memnite",
                        _ => "Rumbling Baloth",
                    };
                    *options.iter().find(|&&t|matches!(t,Object(id) if g.obj(id).card.name==desired && (desired!="Memnite"||g.obj(id).controller==B))).unwrap()
                };
                Action::PickTargets { targets: vec![t] }
            }
            Decision::PickNumber { max, .. }
                if matches!(
                    n,
                    "Harmony of Nature" | "Marshaling the Troops" | "Mind Bomb" | "Cathartic Pyre"
                ) =>
            {
                Action::PickNumber { n: max.min(2) }
            }
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            } if n == "Healing Technique" => Action::yes(false),
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        submit(g, act)
    }
    panic!("no progress {:?}", g.pending())
}
fn next_main(g: &mut Game) {
    let turn = g.turn;
    until(g, "", |g| {
        g.turn > turn && g.step == Step::Main1 && settled(g)
    })
}
fn attack(g: &mut Game, id: ObjectId, p: PlayerId) {
    until(g, "", |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    submit(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, Player(p))],
        },
    );
    until(g, "", |g| settled(g) && g.pending().player() == Some(A));
}
fn add(g: &mut Game, p: PlayerId, id: ObjectId, z: Zone) -> ObjectId {
    g.create_card(p, g.obj(id).card.clone(), z)
}
fn find(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == n)
        .expect(n)
}
#[track_caller]
fn moved(g: &Game, id: ObjectId, z: Zone) -> ObjectId {
    let new = g
        .obj(id)
        .moved_to
        .unwrap_or_else(|| panic!("{} {id:?} did not move to {z:?}", g.obj(id).card.name));
    assert_eq!(g.obj(new).zone, z);
    new
}
fn pt(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
#[track_caller]
fn tokens(g: &Game, kind: &str, num: usize, p: i32, t: i32) -> Vec<ObjectId> {
    let ids = g
        .battlefield
        .iter()
        .copied()
        .filter(|&i| g.obj(i).token && g.obj(i).controller == A)
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), num, "{kind}");
    for &id in &ids {
        assert!(g.characteristics(id).types.has_subtype(kind));
        assert_eq!(pt(g, id), (p, t));
    }
    ids
}
fn side_paths(mut g: Game, n: &str, id: ObjectId, db: &mut mtg_engine::CardDb) {
    let shock = g.player(A).graveyard[1];
    let body = g.player(A).graveyard[0];
    match n {
        "Psychic Purge" | "Edgar's Awakening" => {
            for land in ["Swamp", "Forest"] {
                let source = find(&g, A, land);
                add(&mut g, B, source, Battlefield);
            }
            let extra = add(&mut g, A, shock, Hand);
            let rot = g.create_card(B, db.get("Mind Rot").unwrap(), Hand);
            g.refresh();
            next_main(&mut g);
            submit(&mut g, Action::cast(rot, vec![Player(A)]));
            until(&mut g, n, settled);
            moved(&g, id, Graveyard);
            moved(&g, extra, Graveyard);
            if n == "Psychic Purge" {
                assert_eq!((g.player(A).life, g.player(B).life), (40, 35));
            } else {
                moved(&g, body, Hand);
            }
        }
        "Colossal Collision" => {
            let action = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut g, action);
            moved(&g, id, Graveyard);
            until(&mut g, n, settled);
            assert_eq!(g.player(A).hand.len(), 1);
            assert!(matches!(
                g.obj(g.player(A).hand[0]).card.name.as_str(),
                "Forest" | "Plains"
            ));
            assert_eq!(g.player(A).library.len(), 24);
        }
        "Evermind" => {
            assert!(g.check_action(A, &Action::cast(id, vec![])).is_err());
            let ritual = g.create_card(A, db.get("Desperate Ritual").unwrap(), Hand);
            let top = *g.player(A).library.last().unwrap();
            g.refresh();
            let mut cast = Action::cast(ritual, vec![]);
            if let Action::Cast { choices, .. } = &mut cast {
                choices.splice.push(id)
            }
            submit(&mut g, cast);
            until(&mut g, n, settled);
            moved(&g, top, Hand);
            assert!(g.player(A).hand.contains(&id));
            assert_eq!(g.player(A).pool.counts(), [0, 0, 0, 3, 0, 0]);
        }
        "Ancestral Vision" => {
            assert!(g
                .check_action(A, &Action::cast(id, vec![Player(A)]))
                .is_err());
            let action = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            submit(&mut g, action);
            until(&mut g, n, settled);
            let ex = moved(&g, id, Exile);
            for time in (1..=4).rev() {
                assert_eq!(
                    g.obj(ex).counters.get(&CounterKind::Named("TIME".into())),
                    Some(&time)
                );
                next_main(&mut g);
                let turn = g.turn;
                until(&mut g, n, |g| {
                    g.turn > turn && g.step == Step::Main1 && settled(g)
                });
            }
            moved(&g, g.obj(ex).moved_to.unwrap(), Graveyard);
            assert_eq!(g.player(A).hand.len(), 7);
        }
        _ => unreachable!(),
    }
}
pub(super) fn check(mut g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    let n = r["name"].as_str().unwrap();
    let card = g.player(A).hand[0];
    assert_eq!(g.obj(card).card.name, n);
    let foe = find(&g, B, "Rumbling Baloth");
    match n {
        "Evermind" | "Ancestral Vision" => return side_paths(g, n, card, db),
        "Psychic Purge" | "Edgar's Awakening" | "Colossal Collision" => {
            side_paths(g.clone(), n, card, db)
        }
        "Burnt Offering" => {
            let sac = find(&g, A, "Rumbling Baloth");
            let mut cast = Action::cast(card, vec![]);
            if let Action::Cast { choices, .. } = &mut cast {
                choices.sacrifice = vec![sac];
            }
            submit(&mut g, cast);
            moved(&g, sac, Graveyard);
            until(&mut g, n, settled);
            let counts = g.player(A).pool.counts();
            assert_eq!((counts[2], counts[3]), (1, 3));
            assert_eq!(g.player(A).pool.total(), 4);
            return;
        }
        "Death Frenzy" => {
            let bear = find(&g, A, "Runeclaw Bear");
            submit(&mut g, Action::cast(card, vec![]));
            until(&mut g, n, settled);
            moved(&g, bear, Graveyard);
            assert_eq!(g.player(A).life, 41);
            assert_eq!(pt(&g, foe), (2, 2));
            return;
        }
        "Kozilek's Return" => {
            let eldrazi = g.create_card(A, db.get("Eldrazi Devastator").unwrap(), Hand);
            let forest = find(&g, A, "Forest");
            for _ in 0..3 {
                add(&mut g, A, forest, Battlefield);
            }
            g.refresh();
            let victims = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| matches!(g.obj(id).card.name.as_str(), "Wind Drake" | "Memnite"))
                .collect::<Vec<_>>();
            assert!(victims.len() > 1);
            submit(&mut g, Action::cast(card, vec![]));
            until(&mut g, n, settled);
            for i in victims {
                moved(&g, i, Graveyard);
            }
            assert_eq!(g.obj(foe).damage, 2);
            let grave = moved(&g, g.obj(card).moved_to.unwrap(), Graveyard);
            next_main(&mut g);
            next_main(&mut g);
            assert_eq!(g.obj(foe).damage, 0);
            submit(&mut g, Action::cast(eldrazi, vec![]));
            until(&mut g, n, settled);
            moved(&g, grave, Exile);
            moved(&g, foe, Graveyard);
            moved(&g, g.obj(eldrazi).moved_to.unwrap(), Battlefield);
            return;
        }
        _ => (),
    }
    let branches = match n {
        "Nahiri's Sacrifice"
        | "Fiery Encore"
        | "Healing Technique"
        | "Finishing Move"
        | "Harmony of Nature"
        | "Marshaling the Troops" => 2,
        "Grab the Reins" | "Brutal Expulsion" | "Amazing Acrobatics" => 3,
        "Cathartic Pyre"
        | "Heliod's Intervention"
        | "Destructive Tampering"
        | "It's Clobberin' Time!"
        | "Ice Out"
        | "Elemental Appeal"
        | "Beastie Beatdown"
        | "Burrog Barrage"
        | "Harness by Force" => 2,
        _ => 1,
    };
    for variant in 0..branches {
        resolve(g.clone(), n, card, foe, variant)
    }
}
fn resolve(mut g: Game, n: &str, card: ObjectId, foe: ObjectId, variant: u32) {
    use Keyword::*;
    let bear = find(&g, A, "Runeclaw Bear");
    let rock = find(&g, A, "Memnite");
    let metal = find(&g, B, "Memnite");
    let fly = find(&g, B, "Wind Drake");
    let island = find(&g, B, "Island");
    let corpse = g.player(A).graveyard[0];
    let shock = g.player(A).graveyard[1];
    let dead = g.player(B).graveyard[0];
    let mut extras = vec![];
    let mut stack_spell = None;
    match n {
        "Entrapment Maneuver" | "Chastise" | "Condemn" | "Judge Unworthy" => {
            if n == "Judge Unworthy" {
                add(&mut g, A, fly, Library);
            }
            if n == "Entrapment Maneuver" {
                next_main(&mut g);
            }
            attack(&mut g, foe, A)
        }
        "Dreadmaw's Ire" => {
            next_main(&mut g);
            attack(&mut g, bear, B)
        }
        "Abstruse Interference"
        | "Essence Backlash"
        | "Horribly Awry"
        | "Ice Out"
        | "Imp's Mischief"
        | "Amazing Acrobatics" => {
            if n == "Amazing Acrobatics" {
                let land = find(&g, A, "Forest");
                add(&mut g, B, land, Battlefield);
                extras.push(add(&mut g, B, bear, Hand));
                g.refresh();
            }
            let spell = extras.first().copied().unwrap_or(g.player(B).hand[0]);
            if n == "Amazing Acrobatics" {
                next_main(&mut g);
            }
            submit(
                &mut g,
                Action::cast(
                    spell,
                    if n == "Imp's Mischief" {
                        vec![Player(A)]
                    } else {
                        vec![]
                    },
                ),
            );
            until(&mut g, "", |g| {
                g.pending().player() == Some(A) && !g.stack.is_empty()
            });
            stack_spell = Some(moved(&g, spell, Stack));
        }
        "Fiery Encore" => {
            if variant == 1 {
                for _ in 0..2 {
                    let spell = add(&mut g, A, rock, Hand);
                    g.refresh();
                    submit(&mut g, Action::cast(spell, vec![]));
                    until(&mut g, "", settled);
                }
                extras.push(add(&mut g, A, corpse, Hand));
                extras.push(add(&mut g, A, island, Hand));
            }
            extras.push(add(&mut g, A, shock, Hand));
        }
        "Finishing Move" if variant == 1 => {
            use mtg_engine::card::seat::{StickerKind, StickerSpec};
            g.seat.sticker_sheets.insert(
                A,
                vec![vec![mtg_engine::seat::sticker::StickerEntry {
                    used: false,
                    spec: StickerSpec {
                        kind: StickerKind::PT,
                        word: None,
                        text: "3/3".into(),
                        tickets: 2,
                        pt: Some((3, 3)),
                        keywords: vec![],
                        activated: vec![],
                        mana_abilities: vec![],
                        triggers: vec![],
                        statics: vec![],
                    },
                }]],
            );
        }
        "Cathartic Pyre" | "Hex Magic" => {
            extras.push(add(&mut g, A, fly, Hand));
            extras.push(add(&mut g, A, island, Hand));
        }
        "Beastie Beatdown" if variant == 1 => {
            add(&mut g, A, rock, Graveyard);
            add(&mut g, A, island, Graveyard);
        }
        "Burrog Barrage" if variant == 1 => {
            let prior = add(&mut g, A, shock, Hand);
            g.refresh();
            submit(&mut g, Action::cast(prior, vec![Player(B)]));
            until(&mut g, "", settled);
        }
        "Harness by Force" => {
            for i in [foe, fly] {
                std::sync::Arc::make_mut(&mut g.objects[i.0 as usize]).tapped = true;
            }
        }
        "Crumble to Dust" => {
            let tower = find(&g, B, "Command Tower");
            for z in [Hand, Graveyard, Library] {
                extras.push(add(&mut g, B, tower, z));
            }
            extras.push(tower);
        }
        "Gravitic Punch" => {
            extras.push(add(&mut g, A, rock, Hand));
            let m = find(&g, A, "Mountain");
            add(&mut g, A, m, Battlefield);
        }
        _ => (),
    }
    g.refresh();
    let top = |p| {
        g.player(p)
            .library
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
    };
    let ours = top(A);
    let theirs = top(B);
    let hand = g.player(A).hand.clone();
    let mut cast = Action::cast(card, vec![]);
    let Action::Cast { choices: c, .. } = &mut cast else {
        unreachable!()
    };
    let pair = |x, y| vec![vec![Object(x)], vec![Object(y)]];
    let single = |x| vec![vec![Object(x)]];
    let player = |p| vec![vec![Player(p)]];
    c.targets = match n {
        "Devour Flesh" | "Entrapment Maneuver" | "Psychic Purge" | "Tribute to Hunger" => player(B),
        "Jailbreak" => single(dead),
        "Nahiri's Sacrifice" => {
            c.sacrifice = vec![bear];
            if variant == 0 {
                single(foe)
            } else {
                vec![vec![Object(foe), Object(fly)]]
            }
        }
        "Abstruse Interference"
        | "Essence Backlash"
        | "Horribly Awry"
        | "Ice Out"
        | "Imp's Mischief" => {
            if n == "Ice Out" && variant == 1 {
                c.optional_costs = vec![0];
                c.sacrifice = vec![rock];
            }
            single(stack_spell.unwrap())
        }
        "Adverse Conditions" => vec![vec![Object(foe), Object(fly)]],
        "Amazing Acrobatics" => {
            let mut v = vec![];
            if variant != 1 {
                c.modes.push(0);
                v.push(vec![Object(stack_spell.unwrap())]);
            }
            if variant != 0 {
                c.modes.push(1);
                v.push(vec![Object(foe), Object(fly)]);
            }
            v
        }
        "Ambuscade"
        | "Assert Perfection"
        | "Beastie Beatdown"
        | "Bite Down"
        | "Burrog Barrage"
        | "Clear Shot"
        | "Colossal Collision"
        | "Cosmic Hunger"
        | "Diplomatic Relations"
        | "Domri's Ambush"
        | "Felling Blow"
        | "Finishing Move"
        | "Hard-Hitting Question"
        | "Huatli's Final Strike"
        | "Hunter's Edge"
        | "Knockout Maneuver"
        | "Master's Rebuke" => pair(bear, foe),
        "Kapow!" => pair(bear, fly),
        "Aura Mutation" => single(find(&g, B, "Glorious Anthem")),
        "Betrayal at the Vault" => vec![vec![Object(bear)], vec![Object(foe), Object(fly)]],
        "Breaking of the Fellowship" => pair(fly, foe),
        "Brutal Expulsion" => {
            let mut v = vec![];
            if variant != 1 {
                c.modes.push(0);
                v.push(vec![Object(foe)]);
            }
            if variant != 0 {
                c.modes.push(1);
                v.push(vec![Object(fly)]);
            }
            v
        }
        "Builder's Bane" => {
            c.x = 2;
            vec![vec![Object(rock), Object(metal)]]
        }
        "Cathartic Pyre" => {
            c.modes = vec![variant as usize];
            if variant == 0 {
                single(foe)
            } else {
                vec![]
            }
        }
        "Charge of the Forever-Beast" => {
            c.cost_picks = vec![vec![hand[1]]];
            single(foe)
        }
        "Chastise" | "Condemn" | "Judge Unworthy" => single(foe),
        "Command the Dreadhorde" => vec![vec![Object(corpse), Object(dead)]],
        "Commune with Lava" | "Dread Summons" | "Epic Experiment" => {
            c.x = 3;
            vec![]
        }
        "Crumble to Dust" => single(extras[3]),
        "Dead Reckoning" | "Foul Renewal" | "Lie in Wait" => pair(corpse, foe),
        "Destructive Tampering" => {
            c.modes = vec![variant as usize];
            if variant == 0 {
                single(metal)
            } else {
                vec![]
            }
        }
        "Dreadmaw's Ire" | "Fateful Handoff" => single(bear),
        "Dwell on the Past" => vec![vec![Player(A)], vec![Object(corpse), Object(shock)]],
        "Edgar's Awakening" | "Healing Technique" => single(corpse),
        "Elemental Appeal" => {
            c.kicked = variant == 1;
            vec![]
        }
        "Enter the God-Eternals" => vec![vec![Object(foe)], vec![Player(B)]],
        "Grab the Reins" => match variant {
            0 => {
                c.modes = vec![0];
                single(foe)
            }
            1 => {
                c.modes = vec![1];
                player(B)
            }
            _ => {
                c.optional_costs = vec![0];
                c.modes = vec![0, 1];
                vec![vec![Object(foe)], vec![Player(B)]]
            }
        },
        "Gravitic Punch" => vec![vec![Object(bear)], vec![Player(B)]],
        "Grip of Desolation" => pair(foe, island),
        "Harness by Force" => {
            if variant == 0 {
                single(foe)
            } else {
                vec![vec![Object(foe), Object(fly)]]
            }
        }
        "Heliod's Intervention" => {
            c.x = 2;
            c.modes = vec![variant as usize];
            if variant == 0 {
                vec![vec![Object(rock), Object(metal)]]
            } else {
                player(A)
            }
        }
        "It's Clobberin' Time!" => {
            c.modes = vec![variant as usize];
            if variant == 0 {
                pair(bear, foe)
            } else {
                single(metal)
            }
        }
        "Karn's Touch" => single(find(&g, A, "Sol Ring")),
        "Faerie Slumber Party"
        | "Fiery Encore"
        | "Foray of Orcs"
        | "Harmony of Nature"
        | "Ill-Timed Explosion"
        | "Marshaling the Troops"
        | "Mind Bomb"
        | "Rupture"
        | "Tip the Scales"
        | "Hex Magic"
        | "Mass Polymorph" => vec![],
        _ => panic!("unmapped {n}"),
    };
    let mana = |g: &Game| {
        g.battlefield
            .iter()
            .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
            .count()
    };
    if n == "Nahiri's Sacrifice" {
        let mut illegal = c.clone();
        illegal.sacrifice = vec![rock];
        assert!(g
            .check_action(
                A,
                &Action::Cast {
                    card,
                    choices: illegal
                }
            )
            .is_err());
        let mut over = c.clone();
        over.targets = vec![vec![Object(foe), Object(fly), Object(metal)]];
        assert!(g
            .check_action(
                A,
                &Action::Cast {
                    card,
                    choices: over
                }
            )
            .is_err());
        assert!(g.legal_actions_of_card(A,card).iter().any(|a|matches!(a,Action::Cast{choices,..}if choices.sacrifice==[bear]&&choices.targets==c.targets)));
    }
    let first = c.targets.first().and_then(|v| v.first()).copied();
    submit(&mut g, cast);
    if n == "Ice Out" {
        assert_eq!(mana(&g), 3 - variant as usize);
        if variant == 1 {
            moved(&g, rock, Graveyard);
        }
    }
    if n == "Nahiri's Sacrifice" {
        moved(&g, bear, Graveyard);
    }
    if n == "Harness by Force" {
        assert_eq!(mana(&g), 3 + 3 * variant as usize);
    }
    let policy = match (n, variant) {
        ("Healing Technique", 1) => "Healing Technique copy",
        ("Harmony of Nature" | "Marshaling the Troops", 1) => "",
        _ => n,
    };
    until(&mut g, policy, settled);
    let a = g.player(A);
    let b = g.player(B);
    let life = (a.life, b.life);
    let gone = |id, z| {
        moved(&g, id, z);
    };
    let kw = |id, k| g.card_view(id).keywords.contains(&k);
    let plus = |id| {
        g.obj(id)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
    };
    let damage = |id| g.obj(id).damage;
    let tap = |id| g.obj(id).tapped;
    let draw = |count| {
        assert_eq!(a.hand.len(), count);
        for &i in &ours[..count] {
            gone(i, Hand);
        }
    };
    let single_target = || {
        if let Some(Object(id)) = first {
            id
        } else {
            unreachable!()
        }
    };
    let spell = g.obj(card).moved_to.expect("spell did not enter stack");
    match n {
        "Devour Flesh" | "Tribute to Hunger" | "Entrapment Maneuver" => {
            gone(foe, Graveyard);
            match n {
                "Devour Flesh" => assert_eq!(life, (40, 44)),
                "Tribute to Hunger" => assert_eq!(life, (44, 40)),
                _ => {
                    tokens(&g, "Soldier", 4, 1, 1);
                }
            }
        }
        "Faerie Slumber Party" => {
            for i in [bear, rock, foe, metal, fly] {
                gone(i, Hand);
            }
            assert!(tokens(&g, "Faerie", 2, 1, 1)
                .into_iter()
                .all(|i| kw(i, Flying)));
        }
        "Fiery Encore" => {
            for i in extras {
                gone(i, Graveyard);
            }
            assert_eq!(damage(foe), if variant == 1 { 3 } else { 1 });
            draw(if variant == 1 { 3 } else { 1 });
        }
        "Foray of Orcs" => {
            let army = tokens(&g, "Army", 1, 2, 2)[0];
            assert!(g.characteristics(army).types.has_subtype("Orc"));
            assert_eq!((plus(army), damage(foe)), (2, 2));
        }
        "Harmony of Nature" | "Marshaling the Troops" => {
            assert_eq!((tap(bear), tap(rock)), (variant == 0, variant == 0));
            assert_eq!(a.life, if variant == 0 { 48 } else { 40 });
        }
        "Ill-Timed Explosion" => {
            assert_eq!((a.graveyard.len(), a.hand.len(), damage(foe)), (7, 0, 3));
            for id in [rock, bear, fly, metal] {
                gone(id, Graveyard);
            }
        }
        "Jailbreak" => {
            assert_eq!(g.obj(moved(&g, dead, Battlefield)).controller, B);
            assert_eq!(g.obj(moved(&g, corpse, Battlefield)).controller, A);
        }
        "Mind Bomb" => {
            assert_eq!(life, (37, 39));
            assert!(b.hand.is_empty());
        }
        "Nahiri's Sacrifice" => assert_eq!(
            (damage(foe), damage(fly)),
            if variant == 0 { (2, 0) } else { (1, 1) }
        ),
        "Psychic Purge" => assert_eq!(life, (40, 39)),
        "Rupture" => {
            for i in [bear, metal, rock] {
                gone(i, Graveyard);
            }
            assert_eq!((life, damage(foe), damage(fly)), ((38, 38), 2, 0));
        }
        "Tip the Scales" => {
            for i in [bear, metal, rock, fly] {
                gone(i, Graveyard);
            }
            assert_eq!(pt(&g, foe), (2, 2));
        }
        "Abstruse Interference" | "Essence Backlash" | "Horribly Awry" | "Ice Out" => {
            gone(
                stack_spell.unwrap(),
                if n == "Horribly Awry" {
                    Exile
                } else {
                    Graveyard
                },
            );
            match n {
                "Abstruse Interference" => {
                    tokens(&g, "Scion", 1, 1, 1);
                }
                "Essence Backlash" => assert_eq!(life, (40, 38)),
                _ => (),
            }
        }
        "Adverse Conditions" => {
            let scion = tokens(&g, "Scion", 1, 1, 1)[0];
            assert!(tap(foe) && tap(fly) && !tap(metal));
            let pay = Action::ActivateMana {
                source: scion,
                index: 0,
                color: None,
            };
            submit(&mut g, pay);
            assert_eq!(g.player(A).pool.counts(), [0, 0, 0, 0, 0, 1]);
            assert!(!g.battlefield.contains(&scion));
            next_main(&mut g);
            assert!(g.obj(foe).tapped && g.obj(fly).tapped);
            next_main(&mut g);
            next_main(&mut g);
            assert!(!g.obj(foe).tapped && !g.obj(fly).tapped);
        }
        "Amazing Acrobatics" => {
            gone(
                stack_spell.unwrap(),
                if variant == 1 { Battlefield } else { Graveyard },
            );
            assert_eq!((tap(foe), tap(fly)), (variant != 0, variant != 0));
        }
        "Ambuscade"
        | "Assert Perfection"
        | "Clear Shot"
        | "Diplomatic Relations"
        | "Huatli's Final Strike"
        | "Burrog Barrage" => {
            let power = if n == "Burrog Barrage" && variant == 0 {
                2
            } else {
                3
            };
            assert_eq!(pt(&g, bear), (power, if n == "Clear Shot" { 3 } else { 2 }));
            assert_eq!(damage(foe), power);
            assert_eq!(kw(bear, Vigilance), n == "Diplomatic Relations");
            next_main(&mut g);
            assert_eq!(pt(&g, bear), (2, 2));
            assert!(!g.card_view(bear).keywords.contains(&Vigilance));
        }
        "Aura Mutation" => {
            gone(single_target(), Graveyard);
            tokens(&g, "Saproling", 3, 1, 1);
        }
        "Beastie Beatdown" => {
            assert_eq!(plus(bear), 2 * variant as i32);
            if variant == 0 {
                assert_eq!(damage(foe), 2)
            } else {
                gone(foe, Graveyard);
            }
        }
        "Betrayal at the Vault" => {
            assert_eq!(damage(foe), 2);
            gone(fly, Graveyard);
        }
        "Bite Down"
        | "Cosmic Hunger"
        | "Finishing Move"
        | "Hard-Hitting Question"
        | "Master's Rebuke" => {
            assert_eq!((damage(foe), damage(bear)), (2 + variant as i32, 0));
            if n == "Finishing Move" {
                assert_eq!(g.tickets_of(A), if variant == 0 { 2 } else { 0 });
                assert_eq!(g.stickers_on(bear).len(), variant as usize);
            }
        }
        "Breaking of the Fellowship" => {
            assert_eq!(damage(foe), 2);
            let marks = g.seat_markers(A);
            assert_eq!((marks.ring_level, marks.ring_bearer), (1, Some(bear)));
        }
        "Brutal Expulsion" => {
            if variant != 1 {
                gone(foe, Hand);
            } else {
                assert!(g.battlefield.contains(&foe));
            }
            if variant != 0 {
                gone(fly, Exile);
            } else {
                assert!(g.battlefield.contains(&fly));
            }
        }
        "Builder's Bane" => {
            gone(metal, Graveyard);
            gone(rock, Graveyard);
            assert_eq!(life, (39, 39));
        }
        "Cathartic Pyre" => {
            if variant == 0 {
                assert_eq!(damage(foe), 3);
            } else {
                for i in extras {
                    gone(i, Graveyard);
                }
                draw(2);
            }
        }
        "Charge of the Forever-Beast" => {
            assert_eq!(a.hand, [hand[1]]);
            gone(foe, Graveyard);
        }
        "Chastise" => {
            gone(foe, Graveyard);
            assert_eq!(life, (44, 40));
        }
        "Colossal Collision" | "Domri's Ambush" | "Felling Blow" | "Hunter's Edge"
        | "Knockout Maneuver" | "Kapow!" => {
            assert_eq!(plus(bear), 1);
            assert_eq!(pt(&g, bear), (3, 3));
            if n == "Kapow!" {
                gone(fly, Graveyard);
                assert_eq!(damage(bear), 2);
            } else {
                assert_eq!((damage(foe), damage(bear)), (3, 0));
            }
        }
        "Command the Dreadhorde" => {
            assert_eq!(life, (36, 40));
            for i in [corpse, dead] {
                assert_eq!(g.obj(moved(&g, i, Battlefield)).controller, A);
            }
        }
        "Commune with Lava" | "Hex Magic" => {
            let exiled = if n == "Hex Magic" {
                draw(hand.len() - 1);
                &hand[1..]
            } else {
                &ours[..3]
            };
            assert_eq!(a.exile.len(), exiled.len());
            for &i in exiled {
                gone(i, Exile);
            }
            let land = moved(
                &g,
                if n == "Hex Magic" { extras[1] } else { ours[0] },
                Exile,
            );
            let permitted = |g: &Game| {
                g.legal_actions_of_card(A, land)
                    .iter()
                    .any(|a| matches!(a, Action::PlayLand { .. }))
            };
            assert!(permitted(&g));
            next_main(&mut g);
            next_main(&mut g);
            assert!(permitted(&g));
            next_main(&mut g);
            next_main(&mut g);
            assert!(!permitted(&g));
        }
        "Condemn" => {
            assert_eq!(b.library.first(), Some(&moved(&g, foe, Library)));
            assert_eq!(life, (40, 44));
        }
        "Crumble to Dust" => {
            for i in extras {
                gone(i, Exile);
            }
            assert_eq!(b.exile.len(), 4);
            assert!(g.battlefield.contains(&island));
        }
        "Dead Reckoning" => {
            assert_eq!(a.library.last(), Some(&moved(&g, corpse, Library)));
            assert_eq!(damage(foe), 2);
        }
        "Destructive Tampering" => {
            if variant == 0 {
                gone(metal, Graveyard);
            } else {
                attack(&mut g, bear, B);
                until(&mut g, "", |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. })
                });
                assert!(g
                    .clone()
                    .submit(
                        B,
                        Action::DeclareBlockers {
                            blocks: vec![(foe, bear)]
                        }
                    )
                    .is_err());
                submit(
                    &mut g,
                    Action::DeclareBlockers {
                        blocks: vec![(fly, bear)],
                    },
                );
            }
        }
        "Dread Summons" => {
            for &id in ours[..3].iter().chain(&theirs[..3]) {
                gone(id, Graveyard);
            }
            assert!(tokens(&g, "Zombie", 2, 2, 2).into_iter().all(tap));
        }
        "Dreadmaw's Ire" => {
            assert_eq!(pt(&g, bear), (4, 4));
            assert!(kw(bear, Trample));
            until(&mut g, n, |g| g.step == Step::Main2 && settled(g));
            moved(&g, metal, Graveyard);
            assert_eq!(g.player(B).life, 36);
        }
        "Dwell on the Past" => {
            gone(corpse, Library);
            gone(shock, Library);
            assert_eq!(a.library.len(), 27);
            assert_eq!(b.graveyard, [dead]);
        }
        "Edgar's Awakening" => {
            gone(corpse, Battlefield);
        }
        "Elemental Appeal" => {
            let token = tokens(&g, "Elemental", 1, 7 + 7 * variant as i32, 1)[0];
            assert!(kw(token, Haste) && kw(token, Trample));
            next_main(&mut g);
            assert!(!g.battlefield.contains(&token));
        }
        "Enter the God-Eternals" => {
            gone(foe, Graveyard);
            assert_eq!(a.life, 44);
            for &i in &theirs[..4] {
                gone(i, Graveyard);
            }
            let army = tokens(&g, "Army", 1, 4, 4)[0];
            assert_eq!(plus(army), 4);
            assert!(g.characteristics(army).types.has_subtype("Zombie"));
        }
        "Epic Experiment" => {
            assert_eq!(life, (40, 38));
            for &i in &ours[..3] {
                let ex = g.obj(i).moved_to.unwrap();
                if g.obj(i).card.name == "Shock" {
                    gone(g.obj(ex).moved_to.unwrap(), Graveyard);
                } else {
                    gone(ex, Graveyard);
                }
            }
            assert!(a.exile.is_empty());
        }
        "Fateful Handoff" => {
            draw(2);
            assert_eq!(g.obj(bear).controller, B);
        }
        "Foul Renewal" => {
            gone(corpse, Hand);
            assert_eq!(pt(&g, foe), (2, 2));
        }
        "Grab the Reins" => match variant {
            0 => {
                assert_eq!(g.obj(foe).controller, A);
                assert!(kw(foe, Haste));
                next_main(&mut g);
                assert_eq!(g.obj(foe).controller, B);
            }
            1 => {
                gone(bear, Graveyard);
                assert_eq!(b.life, 38);
            }
            _ => {
                gone(foe, Graveyard);
                assert_eq!(b.life, 36);
            }
        },
        "Gravitic Punch" => {
            assert_eq!(life, (40, 38));
            let grave = moved(&g, spell, Graveyard);
            let mut again = Action::cast(grave, vec![]);
            if let Action::Cast { choices: c, .. } = &mut again {
                c.targets = vec![vec![Object(bear)], vec![Player(B)]];
                c.alt = Some(AltCast::JumpStart);
                c.discard = extras.clone();
            }
            submit(&mut g, again);
            moved(&g, extras[0], Graveyard);
            until(&mut g, n, settled);
            assert_eq!(g.player(B).life, 36);
            moved(&g, g.obj(grave).moved_to.unwrap(), Exile);
        }
        "Grip of Desolation" => {
            gone(foe, Exile);
            gone(island, Exile);
        }
        "Harness by Force" => {
            for &id in &[foe, fly][..1 + variant as usize] {
                assert_eq!(g.obj(id).controller, A);
                assert!(kw(id, Haste) && !tap(id));
            }
            next_main(&mut g);
            for id in [foe, fly] {
                assert_eq!(g.obj(id).controller, B);
                assert!(!g.card_view(id).keywords.contains(&Haste));
            }
        }
        "Healing Technique" => {
            if variant == 1 {
                gone(dead, Hand);
                gone(shock, Hand);
            }
            gone(corpse, Hand);
            gone(spell, Exile);
            assert_eq!(life, if variant == 1 { (43, 42) } else { (42, 40) });
        }
        "Heliod's Intervention" => {
            if variant == 0 {
                gone(rock, Graveyard);
                gone(metal, Graveyard);
            } else {
                assert_eq!(life, (44, 40));
            }
        }
        "Imp's Mischief" => assert_eq!(life, (39, 38)),
        "It's Clobberin' Time!" => {
            if variant == 0 {
                assert_eq!(damage(foe), 2);
            } else {
                gone(metal, Graveyard);
            }
            let ex = moved(&g, spell, Exile);
            next_main(&mut g);
            until(&mut g, "", |g| g.cast_window().is_some());
            assert_eq!(g.cast_window().unwrap().card, ex);
            if variant == 0 {
                let mut again = Action::cast(ex, vec![Object(metal)]);
                if let Action::Cast { choices, .. } = &mut again {
                    choices.alt = Some(AltCast::Free);
                    choices.modes = vec![1];
                }
                submit(&mut g, again);
                until(&mut g, "", settled);
                moved(&g, metal, Graveyard);
                moved(&g, g.obj(ex).moved_to.unwrap(), Graveyard);
            } else {
                submit(&mut g, Action::Pass);
                until(&mut g, "", settled);
                assert!(g.player(A).exile.contains(&ex));
            }
        }
        "Judge Unworthy" => {
            assert_eq!(damage(foe), 3);
            assert_eq!(a.library.last(), Some(&ours[0]));
        }
        "Karn's Touch" => {
            let ring = single_target();
            assert_eq!(pt(&g, ring), (1, 1));
            assert!(g.is_creature(ring));
            next_main(&mut g);
            assert!(!g.is_creature(ring));
        }
        "Lie in Wait" => {
            gone(corpse, Hand);
            assert_eq!(damage(foe), 2);
        }
        "Mass Polymorph" => {
            gone(bear, Exile);
            gone(rock, Exile);
            gone(ours[1], Battlefield);
            gone(ours[3], Battlefield);
            assert_eq!(a.library.len(), 23);
        }
        _ => panic!("missing assertion for {n}"),
    }
}
