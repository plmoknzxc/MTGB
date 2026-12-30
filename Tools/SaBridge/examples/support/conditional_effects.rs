//! Outcome checks for the fixed boards in conditional_scan. Keep these tied
//! to visible effects and object identity, never object indices or menu order.
use super::{A, B};
use mtg_engine::{card::Keyword, Game, ObjectId, PlayerId};

// The default bot can decline every optional placement. Fork the suspended
// spell before resolution to exercise one complete round and a stopping round.
pub(super) fn hypergenesis(g: &Game) {
    use super::{idle, practice, send, Selection};
    use mtg_engine::{Action, Decision, Zone};
    let mut fork = g.clone();
    let mut answers = Vec::new();
    let mut placed = Vec::new();
    for _ in 0..64 {
        if idle(&fork) {
            break;
        }
        let action = match fork.pending() {
            Decision::Priority { .. } => Action::Pass,
            Decision::PickCards {
                player,
                options,
                min: 0,
                ..
            } => {
                practice::menu(&fork, &Selection::default(), false).unwrap();
                assert!(options
                    .iter()
                    .all(|&id| fork.player(player).hand.contains(&id)));
                let mut cards = vec![];
                if !answers.contains(&player) {
                    let id = *options
                        .iter()
                        .find(|&&id| fork.chars(id).is(mtg_engine::card::CardType::Land))
                        .expect("missing land placement");
                    placed.push((player, id));
                    cards.push(id);
                }
                answers.push(player);
                Action::PickCards { cards }
            }
            d => panic!("unexpected placement prompt {d:?}"),
        };
        send(&mut fork, action);
    }
    assert!(idle(&fork));
    let order: Vec<_> = g.players.iter().map(|p| p.id).collect();
    assert_eq!(answers, order.repeat(2));
    for (player, id) in placed {
        let land = fork.obj(fork.obj(id).moved_to.expect("land did not move"));
        assert_eq!((land.zone, land.controller), (Zone::Battlefield, player));
    }
}

// Exercise both ways the script conveys a new host (Remembered / ChosenCard).
// Pacifism starts under the other player's control. Changing its attachment
// does not target the new host, so shroud is legal and protection is not.
pub(super) fn aura_edges(db: &mut mtg_engine::CardDb, seats: usize) {
    use super::{cast, find, idle, mana, practice, resolve, send, to, Answer, Selection};
    use mtg_engine::{scenario, Action, Decision, Target};
    use serde_json::json;
    for (spell, movable) in [
        ("Aura Graft", false),
        ("Aura Graft", true),
        ("Enchantment Alteration", true),
    ] {
        let mut ours = vec!["Forest", "Black Knight"];
        if movable {
            ours.extend(["Blastoderm", "Memnite"]);
        }
        let mut players = vec![
            json!({"battlefield":ours,"library":["Forest"]}),
            json!({"battlefield":["Grizzly Bears"],"library":["Island"]}),
        ];
        players.resize(seats, json!({"library":["Plains"]}));
        let sc: scenario::Scenario = serde_json::from_value(json!({
            "name":spell, "players":players, "start":{"turn":7,"active":B.0,"phase":"main1"}
        }))
        .unwrap();
        let mut g = scenario::build(db, &sc).unwrap();
        mana(&mut g, B);
        mana(&mut g, A);
        let original = find(&g, B, "Grizzly Bears");
        cast(&mut g, db, "Pacifism", vec![Target::Object(original)]);
        resolve(&mut g, true);
        let aura = find(&g, B, "Pacifism");
        to(&mut g, |g| g.pending().player() == Some(A));
        cast(&mut g, db, spell, vec![Target::Object(aura)]);
        to(&mut g, |g| {
            idle(g) || matches!(g.pending(), Decision::PickCards { .. })
        });
        let expected = if movable {
            let shrouded = find(&g, A, "Blastoderm");
            let legal = [shrouded, find(&g, A, "Memnite")];
            let choices = practice::menu(&g, &Selection::default(), false)
                .unwrap()
                .choices;
            let shown: Vec<_> = choices
                .into_iter()
                .filter_map(|c| match c.answer {
                    Answer::Toggle(id) => Some(id),
                    _ => None,
                })
                .collect();
            assert_eq!(shown.len(), legal.len(), "{spell} host menu");
            assert!(legal.iter().all(|id| shown.contains(id)));
            let protected = find(&g, A, "Black Knight");
            // check_action only validates Cast and Activate. Submit a real
            // answer on a fork so a rejected choice cannot affect this run.
            let mut illegal = g.clone();
            assert!(illegal
                .submit(
                    A,
                    Action::PickCards {
                        cards: vec![protected]
                    }
                )
                .is_err());
            send(
                &mut g,
                Action::PickCards {
                    cards: vec![shrouded],
                },
            );
            resolve(&mut g, true);
            shrouded
        } else {
            assert!(idle(&g), "no new legal host, unexpected prompt");
            original
        };
        assert_eq!(
            g.obj(aura).controller,
            if spell == "Aura Graft" { A } else { B }
        );
        assert_eq!(g.obj(aura).attached_to, Some(expected));
    }
}

// Exercise both outcomes using the actual confirmation commands. The first
// attacker must be unblocked even if the caster declines a second block.
pub(super) fn reblock(g: &mut Game) {
    use super::{find, idle, practice, resolve, send, to, Answer, Selection};
    use mtg_engine::{Action, Decision};
    let old = find(g, A, "Grizzly Bears");
    let new = find(g, A, "Raging Goblin");
    let wall = find(g, B, "Wall of Wood");
    assert!(g.combat.as_ref().unwrap().blocks.contains(&(wall, old)));
    to(g, |g| {
        idle(g) || matches!(g.pending(), Decision::PickCards { .. })
    });
    let Decision::PickCards {
        player: A,
        options,
        min: 0,
        max: 1,
        ..
    } = g.pending()
    else {
        panic!("missing optional block, got {:?}", g.pending())
    };
    assert_eq!(options.len(), 2);
    assert!(options.contains(&old) && options.contains(&new));
    let confirm = |cards: Vec<ObjectId>| {
        let m = practice::menu(
            g,
            &Selection {
                cards: cards.clone(),
                ..Default::default()
            },
            false,
        )
        .unwrap();
        m.choices
            .into_iter()
            .find_map(|c| match c.answer {
                Answer::Submit(Action::PickCards { cards: chosen }) if chosen == cards => {
                    Some(Action::PickCards { cards: chosen })
                }
                _ => None,
            })
            .expect("missing block confirmation")
    };
    let mut other = g.clone();
    send(&mut other, confirm(vec![new]));
    resolve(&mut other, true);
    let combat = other.combat.as_ref().unwrap();
    assert_eq!(combat.blocks, vec![(wall, new)]);
    assert!(combat.blocked.contains(&new) && !combat.blocked.contains(&old));
    let decline = confirm(vec![]);
    send(g, decline);
}

pub(super) fn verify(g: &Game, n: &str, db: &mut mtg_engine::CardDb) {
    use mtg_engine::{decision::Purpose, Action, Decision, Step, Target, Zone};
    let us = g.player(A);
    let them = g.player(B);
    let contains = |zone: &[ObjectId], name: &str| zone.iter().any(|&i| g.obj(i).card.name == name);
    let count = |p: PlayerId, name: &str| {
        g.battlefield
            .iter()
            .filter(|&&i| g.obj(i).controller == p && g.obj(i).card.name == name)
            .count()
    };
    let on = |p, name: &str| count(p, name) > 0;
    let permanent = |p, name: &str| super::find(g, p, name);
    let power = |p, name: &str| g.card_view(permanent(p, name)).power.unwrap();
    let tokens: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&i| g.obj(i).controller == A && g.obj(i).token)
        .collect();
    let bear = "Grizzly Bears";
    let dog = "Isamaru, Hound of Konda";
    let bot = "Universal Automaton";
    let wall = "Wall of Wood";
    let drawn = g.cards_drawn_this_turn(A);

    // Verify the actual destination rather than accepting any zone change.
    match n {
        "Evermind" => assert!(contains(&us.hand, n) && contains(&us.graveyard, "Desperate Ritual")),
        "Ultimate Nullification" => assert_eq!(g.obj(us.library[0]).card.name, n),
        "Gaea's Will" | "Karn's Temporal Sundering" | "Yawgmoth's Vile Offering" => {
            assert!(contains(&us.exile, n))
        }
        "Asmoranomardicadaistinaculdacar"
        | "Blizzard"
        | "Champion of the Clachan"
        | "Champion of the Path"
        | "Champion of the Weird"
        | "Champions of the Shoal"
        | "Daybreak Coronet"
        | "Deep Dish Pizza"
        | "Elspeth's Talent"
        | "Garruk the Slayer"
        | "Giant's Grasp"
        | "Grim Wanderer"
        | "Haakon, Stromgald Scourge"
        | "Hewed Stone Retainers"
        | "Illusory Angel"
        | "Imperiosaur"
        | "Jace Reawakened"
        | "Liliana's Talent"
        | "Lion Umbra"
        | "Lotus Bloom"
        | "Mox Tantalite"
        | "Myr Superion"
        | "On Thin Ice"
        | "Rakdos, Lord of Riots"
        | "Rowan's Talent"
        | "Serra Avenger"
        | "Skyshroud Condor"
        | "Sol Talisman"
        | "Spider-Man 2099"
        | "Talara's Battalion"
        | "Teferi's Talent"
        | "The Keeper of the Yellow Hat"
        | "Uncontrolled Infestation"
        | "Vivien's Talent" => assert!(on(A, n)),
        _ => assert!(
            contains(&us.graveyard, n),
            "{n} missing from caster's graveyard"
        ),
    }

    match n {
        "Aura Finesse"
        | "Confound"
        | "Curtain of Light"
        | "Evermind"
        | "Hindering Light"
        | "Keep Safe"
        | "Laquatus's Disdain"
        | "Mirrodin Avenged"
        | "Needle Drop"
        | "Psychotic Fury"
        | "You Are Already Dead" => assert_eq!(drawn, 1),
        "Necrologia" | "Teferi's Response" => assert_eq!(drawn, 2),
        "Ancestral Vision" | "Treacherous Greed" => assert_eq!(drawn, 3),
        _ => {}
    }

    // The special casting route must survive resolution, and the same
    // permanents must not become ordinary legal casts on an invalid board.
    match n {
        "Deep Dish Pizza" | "Lotus Bloom" | "Mox Tantalite" | "Sol Talisman" => {
            assert_eq!(g.cast_info(permanent(A, n)), Some((A, Some(Zone::Exile))))
        }
        "Blizzard"
        | "Haakon, Stromgald Scourge"
        | "Jace Reawakened"
        | "Serra Avenger"
        | "Spider-Man 2099" => {
            let from = if n == "Haakon, Stromgald Scourge" {
                Zone::Graveyard
            } else {
                Zone::Hand
            };
            assert_eq!(g.cast_info(permanent(A, n)), Some((A, Some(from))));
            let mut players =
                vec![serde_json::json!({"hand":[n],"library":["Island"],"battlefield":["Forest"]})];
            players.resize(g.players.len(), serde_json::json!({"library":["Plains"]}));
            let sc: mtg_engine::scenario::Scenario = serde_json::from_value(serde_json::json!({
                "name":n, "players":players, "start":{"turn":1,"active":A.0,"phase":"main1"}
            }))
            .unwrap();
            let mut invalid = mtg_engine::scenario::build(db, &sc).unwrap();
            invalid.track.turns_taken.insert(A, 1);
            super::mana(&mut invalid, A);
            let card = invalid.player(A).hand[0];
            assert!(!invalid
                .legal_actions_of_card(A, card)
                .iter()
                .any(|a| matches!(a, Action::Cast { .. })));
        }
        _ => {}
    }

    match n {
        "Ashaya's Enduring Bond" => {
            assert!(contains(&us.hand, "Wind Drake") && us.library.len() == 23)
        }
        "Asmoranomardicadaistinaculdacar" => assert!(contains(&us.graveyard, "Forest")),
        "Ass Whuppin'" => assert!(contains(&them.graveyard, "Joyride Rigger")),
        "Aura Finesse" | "Aura Graft" | "Enchantment Alteration" => {
            let host = g.obj(permanent(A, "Pacifism")).attached_to.unwrap();
            assert!(g.is_creature(host) && host != permanent(B, bear));
        }
        "Avenging Arrow" | "Executioner's Swing" => {
            assert!(contains(&us.graveyard, "Prodigal Sorcerer"))
        }
        "Avoid Fate" | "Confound" | "Hindering Light" | "Keep Safe" | "Intervene"
        | "Rebuff the Wicked" | "Not of This World" | "Turn Aside" | "Hisoka's Defiance" => {
            assert_eq!(g.obj(permanent(A, bear)).damage, 0);
            assert!(contains(
                &them.graveyard,
                if n == "Hisoka's Defiance" {
                    "Glacial Ray"
                } else {
                    "Shock"
                }
            ));
        }
        "Backslide" | "Break Open" => {
            assert_eq!(g.is_face_down(permanent(B, "Willbender")), n == "Backslide")
        }
        "Blazing Hope" => assert!(contains(&them.exile, "Gigantosaurus")),
        "Boggart Birth Rite" => assert!(contains(&us.hand, "Raging Goblin")),
        "Brace for Impact" | "Time Lord Regeneration" => {
            let mut after = g.clone();
            let target = if n == "Brace for Impact" {
                permanent(B, "Watchwolf")
            } else {
                after.create_card(A, db.get(bot).unwrap(), Zone::Library);
                permanent(A, bot)
            };
            super::mana(&mut after, A);
            super::cast(&mut after, db, "Shock", vec![Target::Object(target)]);
            super::resolve(&mut after, true);
            if n == "Brace for Impact" {
                assert_eq!(after.obj(target).damage, 0);
                assert_eq!(after.card_view(target).power, Some(5));
            } else {
                let replacement = super::find(&after, A, bot);
                assert_ne!(replacement, target);
                assert!(after
                    .player(A)
                    .graveyard
                    .iter()
                    .any(|&id| after.obj(id).card.name == bot));
            }
        }
        "Camouflage" => {
            let mut combat = g.clone();
            super::to(&mut combat, |g| g.step == Step::DeclareBlockers);
            let Decision::PickCards {
                player: B,
                purpose: Purpose::BlockPile,
                options,
                ..
            } = combat.pending()
            else {
                panic!("expected a blocking pile")
            };
            let blocker = permanent(B, wall);
            assert!(options.contains(&blocker));
            super::send(
                &mut combat,
                Action::PickCards {
                    cards: vec![blocker],
                },
            );
            assert!(combat
                .combat
                .as_ref()
                .unwrap()
                .blocks
                .contains(&(blocker, permanent(A, bear))));
        }
        "Champion of the Clachan"
        | "Champion of the Path"
        | "Champion of the Weird"
        | "Champions of the Shoal" => assert!(contains(&us.exile, bot) && !on(A, bot)),
        "Confront the Past" => assert!(contains(&them.graveyard, "Jace Beleren")),
        "Cradle to Grave" => {
            assert!(contains(&us.graveyard, "Memnite") && count(A, "Memnite") == 1)
        }
        "Crashing Footfalls" => {
            assert_eq!(tokens.len(), 2);
            assert!(tokens
                .iter()
                .all(|&i| g.card_view(i).power == Some(4) && g.has_keyword(i, &Keyword::Trample)));
        }
        "Crumble to Dust" | "Sowing Salt" => assert!(contains(&them.exile, "Command Tower")),
        "Crushing Pain" | "Fatal Blow" | "Mirrodin Avenged" | "You Are Already Dead" => {
            assert!(contains(&them.graveyard, "Serra Angel"))
        }
        "Curtain of Light" | "Dazzling Beauty" => assert!(g
            .combat
            .as_ref()
            .unwrap()
            .blocked
            .contains(&permanent(B, bear))),
        "Cut the Earthly Bond" => {
            assert!(contains(&them.hand, bear) && contains(&us.graveyard, "Pacifism"))
        }
        "Darkpact" => {
            assert_eq!(g.virtual_ante().len(), g.players.len());
            assert!(contains(g.virtual_ante(), "Forest"));
            assert_eq!(g.obj(us.library[0]).owner, A);
        }
        "Daybreak Coronet" => {
            assert_eq!(g.obj(permanent(A, n)).attached_to, Some(permanent(B, bear)));
            assert_eq!(power(B, bear), 5);
        }
        "Decoy Ploy" => assert!(contains(&us.hand, "Spider-Man, Web-Slinger")),
        "Dissension in the Ranks" => {
            assert_eq!(g.obj(permanent(A, wall)).damage, 1);
            assert!(on(A, "Memnite"));
        }
        "Double Major" => {
            assert_eq!(count(A, "Memnite"), 3);
            assert_eq!(tokens.len(), 1);
        }
        "Duelist's Flame" => {
            assert!(power(A, bear) > 2);
            assert!(g.has_keyword(permanent(A, bear), &Keyword::Trample));
        }
        "Elspeth's Talent" | "Liliana's Talent" | "Rowan's Talent" | "Teferi's Talent"
        | "Vivien's Talent" => assert_eq!(
            g.obj(permanent(A, n)).attached_to,
            Some(permanent(A, "Jace Beleren"))
        ),
        "False Orders" => {
            let combat = g.combat.as_ref().unwrap();
            assert!(!combat
                .blocks
                .iter()
                .any(|&(blocker, _)| blocker == permanent(B, wall)));
            assert!(!combat.blocked.contains(&permanent(A, bear)));
        }
        "Feast of Blood" => assert!(us.life == 32 && contains(&us.graveyard, bear)),
        "Feast of Dreams" | "Venomous Vines" => {
            assert!(contains(&them.graveyard, bear) && contains(&us.graveyard, "Pacifism"))
        }
        "Festival" => assert!(g.attack_candidates().is_empty()),
        "Fire Giant's Fury" => {
            assert!(power(A, bot) == 3 && g.has_keyword(permanent(A, bot), &Keyword::Trample))
        }
        "Fodder Launch" | "Goblin Grenade" => {
            assert!(contains(&us.graveyard, bot) && us.life == 23)
        }
        "For the Common Good" => {
            assert_eq!(tokens.len(), 10);
            assert_eq!(us.life, 38);
            assert!(tokens
                .iter()
                .all(|&i| g.has_keyword(i, &Keyword::Indestructible)));
        }
        "Gaea's Will" => {
            let mut after = g.clone();
            super::to(&mut after, |g| g.step == Step::Main1 && super::idle(g));
            super::mana(&mut after, A);
            let goblin = *us
                .graveyard
                .iter()
                .find(|&&id| g.obj(id).card.name == "Raging Goblin")
                .unwrap();
            let cast = after
                .legal_actions_of_card(A, goblin)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .expect("no graveyard permission");
            super::send(&mut after, cast);
            super::resolve(&mut after, true);
            assert!(after
                .battlefield
                .iter()
                .any(|&id| after.obj(id).card.name == "Raging Goblin"));
        }
        "Garruk the Slayer" => {
            assert!(tokens.len() == 1 && g.card_view(tokens[0]).power == Some(2))
        }
        "Gaze of Justice" => {
            assert!(contains(&us.exile, bear));
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).card.name == "Savannah Lions" && g.obj(i).tapped)
                    .count(),
                3
            );
        }
        "Giant's Grasp" => {
            assert_eq!(g.obj(permanent(A, n)).attached_to, Some(permanent(A, bot)));
            assert!(count(A, bear) == 2 && !on(B, bear));
        }
        "Gideon's Defeat" => assert!(contains(&them.exile, dog)),
        "Glimpse of Tomorrow" => {
            let ours: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| g.obj(id).controller == A)
                .collect();
            assert_eq!(ours.len(), 4);
            assert!(ours.iter().all(|&id| g.entered_this_turn(id)));
        }
        "Glyph of Delusion" => assert!(g
            .card_view(permanent(B, bear))
            .counters
            .iter()
            .any(|(_, k)| *k == 2)),
        "Glyph of Destruction" => assert_eq!(power(A, wall), 10),
        "Glyph of Reincarnation" => assert!(g.entered_this_turn(permanent(B, bear))),
        "Goryo's Vengeance" => assert!(g.has_keyword(permanent(A, dog), &Keyword::Haste)),
        "Grim Return" => assert!(count(A, bear) == 2 && !on(B, bear)),
        "Grim Wanderer" => assert!(contains(&them.graveyard, bear)),
        "Guttural Response" => {
            assert!(contains(&them.graveyard, "Opt") && g.cards_drawn_this_turn(B) == 0)
        }
        "Hewed Stone Retainers" | "Illusory Angel" | "Skyshroud Condor" | "Talara's Battalion" => {
            assert!(on(A, "Llanowar Elves") && g.spells_cast_this_turn() >= 2)
        }
        "Imperiosaur" => assert_eq!(
            g.battlefield
                .iter()
                .filter(|&&id| g.obj(id).card.name == "Forest" && g.obj(id).tapped)
                .count(),
            4
        ),
        "Inevitable Betrayal" => assert!(g
            .battlefield
            .iter()
            .any(|&id| g.obj(id).owner == B && g.obj(id).controller == A && g.is_creature(id))),
        "Isildur's Fateful Strike" | "Regicide" => assert!(contains(&us.graveyard, bear)),
        "Jabari's Influence" => assert!(count(A, bear) == 2 && !on(B, bear)),
        "Jaya's Immolating Inferno" => assert_eq!(them.life, 28),
        "Kamahl's Druidic Vow" => {
            assert_eq!(us.library.len(), 7);
            assert!(["Wind Drake", "Air Elemental", bear]
                .iter()
                .all(|name| contains(&us.graveyard, name)));
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&id| g.obj(id).controller == A
                        && g.chars(id).is(mtg_engine::card::CardType::Land))
                    .count(),
                15
            );
        }
        "Karn's Temporal Sundering" => assert_eq!(g.queued_extra_turns(A), 1),
        "Laquatus's Disdain" => {
            assert!(contains(&them.exile, "Think Twice") && g.cards_drawn_this_turn(B) == 0)
        }
        "Lava Blister" => assert!(contains(&them.graveyard, "Command Tower") || them.life == 24),
        "Lion Umbra" => assert!(
            g.obj(permanent(A, n)).attached_to == Some(permanent(A, bear)) && power(A, bear) == 6
        ),
        "Living End" => {
            assert!(
                ["Raging Goblin", "Watchwolf", "Spider-Man, Web-Slinger", dog]
                    .iter()
                    .all(|name| on(A, name))
            );
            assert!(
                contains(&us.graveyard, bear)
                    && contains(&them.graveyard, bear)
                    && !on(B, "Memnite")
            );
        }
        "Melee" => {
            let mut combat = g.clone();
            super::to(&mut combat, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            assert_eq!(combat.pending().player(), Some(A));
            super::send(&mut combat, Action::DeclareBlockers { blocks: vec![] });
            super::to(&mut combat, |g| g.step == Step::Main2);
            assert_eq!(combat.player(B).life, them.life);
            assert!(!combat.obj(permanent(A, bear)).tapped);
        }
        "Mirror Strike" => {
            let mut combat = g.clone();
            super::to(&mut combat, |g| g.step == mtg_engine::Step::Main2);
            assert_eq!(combat.player(A).life, us.life);
            assert_eq!(combat.player(B).life, them.life - 2);
        }
        "Mutant's Prey" => {
            assert!(contains(&them.graveyard, bear) && g.obj(permanent(A, bear)).damage == 2)
        }
        "Myr Superion" => assert_eq!(
            g.battlefield
                .iter()
                .filter(|&&i| g.obj(i).card.name == "Llanowar Elves" && g.obj(i).tapped)
                .count(),
            2
        ),
        "Necrologia" => assert_eq!(us.life, 26),
        "Needle Drop" => assert_eq!(them.life, 27),
        "New Blood" => {
            assert!(count(A, bear) == 2 && !on(B, bear));
            assert!(["Vampire Lacerator", "Child of Night"]
                .iter()
                .any(|name| g.obj(permanent(A, name)).tapped));
        }
        "On Thin Ice" => {
            assert_eq!(
                g.obj(permanent(A, n)).attached_to,
                Some(permanent(A, "Snow-Covered Forest"))
            );
            assert!(contains(&them.exile, bear) || contains(&them.exile, "Memnite"));
        }
        "Primevals' Glorious Rebirth" => assert!(on(A, "Spider-Man, Web-Slinger")),
        "Processor Assault" => {
            assert!(contains(&them.graveyard, "Forest") && contains(&us.graveyard, bear))
        }
        "Profane Tutor" => assert_eq!((us.library.len(), us.hand.len()), (22, 3)),
        "Psychic Rebuttal" => assert_eq!(us.life, 28),
        "Psychotic Fury" => {
            assert!(g.has_keyword(permanent(B, "Watchwolf"), &Keyword::DoubleStrike))
        }
        "Pull from Eternity" => assert!(contains(&us.graveyard, "Think Twice")),
        "Radiant Purge" => assert!(contains(&them.exile, "Watchwolf")),
        "Rakdos, Lord of Riots" => assert_eq!(them.life, 28),
        "Reborn Hope" => assert!(contains(&us.hand, "Watchwolf")),
        "Reciprocate" => assert!(contains(&them.exile, bear)),
        "Reenact the Crime" => {
            assert!(contains(&us.exile, "Shock") && !contains(&us.graveyard, "Shock"))
        }
        "Rend Spirit" => assert!(contains(&them.graveyard, "Will-o'-the-Wisp")),
        "Restore Balance" => {
            let totals = |p: PlayerId| {
                let ours = g
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| g.obj(id).controller == p);
                let lands = ours
                    .clone()
                    .filter(|&id| g.chars(id).is(mtg_engine::card::CardType::Land))
                    .count();
                (
                    lands,
                    ours.filter(|&id| g.is_creature(id)).count(),
                    g.player(p).hand.len(),
                )
            };
            assert!(g.players.iter().all(|p| totals(p.id) == totals(A)));
            assert!(contains(&us.graveyard, bear));
        }
        "Resurgent Belief" => assert!(g.obj(permanent(A, "Pacifism")).attached_to.is_some()),
        "Runic Repetition" => assert!(contains(&us.hand, "Think Twice")),
        "Rust" => {
            assert!(g.obj(permanent(B, "Jayemdae Tome")).tapped && g.cards_drawn_this_turn(B) == 0)
        }
        "Savage Beating" => assert!(g.has_keyword(permanent(A, bear), &Keyword::DoubleStrike)),
        "Savage Order" => assert!(
            contains(&us.graveyard, "Gigantosaurus")
                && g.has_keyword(permanent(A, "Gigantosaurus"), &Keyword::Indestructible)
        ),
        "Searing Light" => assert!(contains(&them.graveyard, bear)),
        "Second Guess" => assert!(count(B, "Memnite") == 2 && contains(&them.graveyard, "Memnite")),
        "Sideswipe" => assert!(on(A, bear) && contains(&them.graveyard, "Memnite")),
        "Slingbow Trap" => assert!(contains(&them.graveyard, "Wind Drake")),
        "Suffocation" => assert_eq!(us.life, 22),
        "Surge of Righteousness" => {
            assert!(contains(&them.graveyard, "Raging Goblin") && us.life == 30)
        }
        "Teferi's Response" => assert!(on(A, "Forest") && contains(&them.graveyard, "Stone Rain")),
        "The Keeper of the Yellow Hat" => assert_eq!(tokens.len(), 1),
        "Time to Reflect" => assert!(contains(&us.exile, wall)),
        "Treacherous Greed" => {
            assert!(contains(&us.graveyard, "Prodigal Sorcerer"));
            assert_eq!((us.life, them.life), (30, 27));
            assert!(g.players.iter().skip(2).all(|p| p.life == 17));
        }
        "Trip Wire" => assert!(contains(&them.graveyard, "Wu Scout")),
        "Ultimate Nullification" => assert!(
            g.players.iter().all(|p| p.graveyard.is_empty())
                && !g.battlefield.iter().any(|&i| g.is_creature(i))
        ),
        "Uncontrolled Infestation" => assert_eq!(
            g.obj(permanent(A, n)).attached_to,
            Some(permanent(B, "Command Tower"))
        ),
        "Urza's Ruinous Blast" => {
            assert!(on(A, dog) && contains(&us.exile, bear) && contains(&them.exile, bear))
        }
        "Volcanic Offering" => assert!(
            contains(&them.graveyard, "Command Tower")
                && (contains(&them.graveyard, bear) || contains(&them.graveyard, "Memnite"))
        ),
        "Wheel of Fate" => assert!(g.players.iter().all(|p| p.hand.len() == 7)),
        "Yawgmoth's Vile Offering" => {
            assert!(on(A, "Raging Goblin") && contains(&them.graveyard, bear))
        }
        "You Cannot Pass!" => assert!(contains(&us.graveyard, wall)),
        _ => {}
    }
}
