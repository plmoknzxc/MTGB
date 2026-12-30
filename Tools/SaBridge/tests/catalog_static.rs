mod support;

use mtg_engine::{scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Target};
use mtgb_sa::*;
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn db() -> CardDb {
    catalog_db(&[
        "Name:Test Shelter\nManaCost:1\nTypes:Enchantment\nS:Mode$ Continuous | Affected$ Creature | AddToughness$ 1",
        "Name:Test Vessel\nManaCost:1\nTypes:Artifact\nT:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ TrigDraw | TriggerDescription$ When this artifact enters, draw a card.\nSVar:TrigDraw:DB$ Draw | Defined$ You | NumCards$ 1",
        "Name:Test Familiar\nManaCost:1 U\nTypes:Creature Bird\nPT:1/1\nT:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Card.Self | Execute$ TrigDraw | TriggerDescription$ When this creature dies, draw a card.\nSVar:TrigDraw:DB$ Draw | Defined$ You | NumCards$ 1"
    ])
}
fn setup(db: &mut CardDb, field: &[&str], hand: &[&str], enemy: &[&str]) -> Game {
    let s = serde_json::from_value(json!({"name":"static","players":[
       {"battlefield":field,"hand":hand,"library":vec!["Island";10]},
       {"battlefield":enemy,"hand":["Lightning Bolt"],"library":vec!["Plains";10]}],
       "start":{"turn":2,"active":0,"phase":"main1"}}))
    .unwrap();
    scenario::build(db, &s).unwrap()
}
fn permanent(g: &Game, name: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .expect(name)
}
fn cast(g: &mut Game, name: &str, target: Option<Target>) {
    let id = *g
        .player(A)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .expect(name);
    let act=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets.iter().flatten().copied().eq(target))).expect(name);
    g.submit(A, act).unwrap();
}
fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}
fn resolve(g: &mut Game) {
    pass(g);
    pass(g);
}

#[test]
fn suppress_entering_does_not_counter_or_undo_triggers() {
    let mut db = db();
    for lock in [
        "Torpor Orb",
        "Tocatli Honor Guard",
        "Hushwing Gryff",
        "Hushbringer",
        "Doorkeeper Thrull",
    ] {
        support::record(lock);
        for subject in ["Elvish Visionary", "Test Vessel"] {
            for other in [true, false] {
                let mut field = vec!["Forest", "Forest"];
                if !other {
                    field.push(lock);
                }
                let enemies = if other { vec![lock] } else { vec![] };
                let mut g = setup(&mut db, &field, &[subject], &enemies);
                cast(&mut g, subject, None);
                resolve(&mut g);
                permanent(&g, subject);
                let triggers = subject == "Test Vessel" && lock != "Doorkeeper Thrull";
                assert_eq!(g.stack.len(), usize::from(triggers), "{lock} {subject}");
                if triggers {
                    resolve(&mut g);
                }
                assert_eq!(g.player(A).hand.len(), usize::from(triggers));
            }
        }
        let mut g = setup(
            &mut db,
            &["Mountain", "Test Familiar"],
            &["Lightning Bolt"],
            &[lock],
        );
        let id = permanent(&g, "Test Familiar");
        cast(&mut g, "Lightning Bolt", Some(Target::Object(id)));
        resolve(&mut g);
        assert_eq!(
            g.stack.len(),
            usize::from(lock != "Hushbringer"),
            "{lock} death"
        );
    }
    let mut g = setup(
        &mut db,
        &["Plains", "Plains", "Forest", "Forest"],
        &["Elvish Visionary", "Doorkeeper Thrull"],
        &[],
    );
    cast(&mut g, "Elvish Visionary", None);
    resolve(&mut g);
    assert_eq!(g.stack.len(), 1);
    cast(&mut g, "Doorkeeper Thrull", None);
    resolve(&mut g);
    assert_eq!(g.stack.len(), 1);
    resolve(&mut g);
    assert_eq!(g.player(A).hand.len(), 1);
}

#[test]
fn land_types_replace_old_abilities_and_restore() {
    let mut db = db();
    for setter in ["Blood Moon", "Harbinger of the Seas", "Magus of the Moon"] {
        let island = setter == "Harbinger of the Seas";
        let subtype = if island { "Island" } else { "Mountain" };
        for land in [
            "Fiery Islet",
            "Ancient Tomb",
            "Tundra",
            "Misty Rainforest",
            "Breeding Pool",
            "Wastes",
        ] {
            let removal = if setter == "Blood Moon" {
                "Disenchant"
            } else {
                "Lightning Bolt"
            };
            let mut g = setup(
                &mut db,
                &[land, "Plains", "Mountain", "Forest"],
                &[removal],
                &[setter],
            );
            let id = permanent(&g, land);
            let ch = g.characteristics(id);
            let mut branch = g.clone();
            assert!(
                branch.legal_actions_of_card(A, id).is_empty(),
                "{setter} {land} has a nonmana activation"
            );
            let actions = branch.legal_mana_actions(A, &|source| source == id);
            assert_eq!(actions.len(), 1, "{setter} {land}: {actions:?}");
            assert!(matches!(actions[0], Action::ActivateMana { .. }));
            branch.submit(A, actions[0].clone()).unwrap();
            assert_eq!(branch.player(A).life, 20);
            let pool = branch.player(A).pool.units();
            assert_eq!(pool.len(), 1);
            if land == "Wastes" {
                assert!(!ch.abilities_removed);
                assert_eq!(pool[0].color, 5);
            } else {
                assert!(ch.abilities_removed, "{setter} {land}");
                assert_eq!(ch.types.subtypes, [subtype]);
                assert_eq!(pool[0].color, if island { 1 } else { 3 });
            }
            let src = permanent(&g, setter);
            cast(&mut g, removal, Some(Target::Object(src)));
            resolve(&mut g);
            assert!(!g.battlefield.contains(&src));
            assert_eq!(g.characteristics(id).types, g.obj(id).def.types);
            assert!(!g.characteristics(id).abilities_removed);
        }
        let mut g = setup(&mut db, &[], &["Breeding Pool"], &[setter]);
        let id = g.player(A).hand[0];
        let play = g.legal_actions_of_card(A, id).into_iter().next().unwrap();
        g.submit(A, play).unwrap();
        let id = permanent(&g, "Breeding Pool");
        assert!(matches!(g.pending(), Decision::Priority { .. }));
        assert!(!g.obj(id).tapped);
        assert_eq!(g.characteristics(id).types.subtypes, [subtype]);
        support::record(setter);
    }
}

#[test]
fn looter_taps_draws_then_discards_one_from_hand() {
    let mut db = db();
    let name = "Merfolk Looter";
    let mut g = setup(&mut db, &[name], &["Forest"], &[]);
    let id = permanent(&g, name);
    let original = g.player(A).hand[0];
    let top = *g.player(A).library.last().unwrap();
    let activate = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|act| matches!(act, Action::Activate { .. }))
        .unwrap();
    g.submit(A, activate).unwrap();
    assert!(g.obj(id).tapped);
    assert_eq!(g.player(A).hand, [original]);
    assert!(g.legal_actions_of_card(A, id).is_empty());
    resolve(&mut g);
    let Decision::PickCards {
        player: A,
        purpose: mtg_engine::decision::Purpose::Discard,
        min: 1,
        max: 1,
        options,
        ..
    } = g.pending()
    else {
        panic!("{:?}", g.pending())
    };
    let drawn = *g.player(A).hand.iter().find(|&&c| c != original).unwrap();
    assert_eq!(g.obj(drawn).moved_from, Some(top));
    assert_eq!(options.len(), 2);
    for cards in [vec![], vec![id], vec![original, drawn]] {
        assert!(g.clone().submit(A, Action::PickCards { cards }).is_err());
    }
    for (discard, keep) in [(drawn, original), (original, drawn)] {
        let mut turn = g.clone();
        turn.submit(
            A,
            Action::PickCards {
                cards: vec![discard],
            },
        )
        .unwrap();
        assert_eq!(turn.player(A).hand, [keep]);
        assert_eq!(
            turn.obj(turn.player(A).graveyard[0]).moved_from,
            Some(discard)
        );
        assert!(matches!(turn.pending(), Decision::Priority { player: A }));
    }
    support::record(name);
}

#[test]
fn needle_stops_only_the_named_nonmana_ability() {
    let mut db = db();
    for named in ["Merfolk Looter", "Llanowar Elves"] {
        let mut g = setup(
            &mut db,
            &["Forest", "Merfolk Looter", "Llanowar Elves"],
            &["Pithing Needle"],
            &[],
        );
        cast(&mut g, "Pithing Needle", None);
        resolve(&mut g);
        assert!(matches!(g.pending(), Decision::NameCard { .. }));
        g.submit(A, Action::NameCard { name: named.into() })
            .unwrap();
        permanent(&g, "Pithing Needle");
        let looter = permanent(&g, "Merfolk Looter");
        let elves = permanent(&g, "Llanowar Elves");
        assert_eq!(
            g.legal_actions_of_card(A, looter).is_empty(),
            named == "Merfolk Looter"
        );
        assert!(!g.legal_mana_actions(A, &|id| id == elves).is_empty());
    }
    support::record("Pithing Needle");
}

#[test]
fn restrictions_and_activated_damage() {
    let mut db = db();
    let g = setup(
        &mut db,
        &["Forest", "Llanowar Elves", "Merfolk Looter"],
        &["Runeclaw Bear"],
        &["Cursed Totem"],
    );
    for name in ["Llanowar Elves", "Merfolk Looter"] {
        let id = permanent(&g, name);
        assert!(g.legal_actions_of_card(A, id).is_empty(), "{name}");
        assert!(g.legal_mana_actions(A, &|s| s == id).is_empty(), "{name}");
    }
    assert_eq!(g.legal_mana_actions(A, &|_| true).len(), 1);
    assert!(
        g.legal_actions_of_card(A, g.player(A).hand[0]).is_empty(),
        "autopay used a prohibited mana ability"
    );
    let open = setup(
        &mut db,
        &["Forest", "Llanowar Elves", "Merfolk Looter"],
        &["Runeclaw Bear"],
        &[],
    );
    assert!(!open
        .legal_actions_of_card(A, open.player(A).hand[0])
        .is_empty());
    assert!(!open
        .legal_actions_of_card(A, permanent(&open, "Merfolk Looter"))
        .is_empty());
    support::record("Cursed Totem");
    for lock in [
        "Arcane Laboratory",
        "Rule of Law",
        "Eidolon of Rhetoric",
        "Deafening Silence",
        "High Noon",
    ] {
        support::record(lock);
        let mut g = setup(
            &mut db,
            &["Mountain", "Mountain", "Forest", "Forest"],
            &["Lightning Bolt", "Lightning Bolt", "Runeclaw Bear"],
            &[lock, "Mountain"],
        );
        cast(&mut g, "Lightning Bolt", Some(Target::Player(B)));
        assert!(
            g.legal_actions_of_card(A, g.player(A).hand[0]).is_empty(),
            "{lock}"
        );
        pass(&mut g);
        assert!(
            !g.legal_actions_of_card(B, g.player(B).hand[0]).is_empty(),
            "{lock}"
        );
        pass(&mut g);
        assert!(
            !g.legal_actions_of_card(A, g.player(A).hand[1]).is_empty()
                == (lock == "Deafening Silence"),
            "{lock}"
        );
        assert!(
            g.legal_actions_of_card(A, g.player(A).hand[0]).is_empty(),
            "{lock}"
        );
    }
    let mut g = setup(
        &mut db,
        &[
            "High Noon",
            "Mountain",
            "Mountain",
            "Mountain",
            "Mountain",
            "Mountain",
            "Mountain",
            "Mountain",
        ],
        &["Lightning Bolt", "Lightning Bolt"],
        &["Runeclaw Bear"],
    );
    cast(&mut g, "Lightning Bolt", Some(Target::Player(B)));
    resolve(&mut g);
    let id = permanent(&g, "High Noon");
    let acts = g.legal_actions_of_card(A, id);
    assert_eq!(acts.len(), 3, "{acts:?}");
    let act = acts
        .into_iter()
        .find(
            |a| matches!(a,Action::Activate{choices,..}if choices.targets[0]==[Target::Player(B)]),
        )
        .unwrap();
    g.submit(A, act).unwrap();
    assert!(!g.battlefield.contains(&id));
    assert_eq!(g.player(B).life, 17);
    assert!(g
        .player(A)
        .graveyard
        .iter()
        .any(|&i| g.obj(i).card.name == "High Noon"));
    assert!(!g.legal_actions_of_card(A, g.player(A).hand[0]).is_empty());
    resolve(&mut g);
    assert_eq!(g.player(B).life, 12);
}

fn flash_creature_face(db: &mut CardDb, name: &str, mana: &[&str]) {
    for short in [true, false] {
        let lands = &mana[..mana.len() - usize::from(short)];
        let spec = serde_json::from_value(json!({
            "name":name, "players":[
                {"life":40,"battlefield":lands,"hand":[name],"library":["Forest","Island","Memnite","Runeclaw Bear"]},
                {"life":40,"battlefield":["Gigantosaurus"],"library":["Forest"]},
                {"life":40,"library":["Island"]},
                {"life":40,"library":["Mountain"]}
            ],"start":{"turn":5,"active":1,"phase":"main1"}
        })).unwrap();
        let mut g = scenario::build(db, &spec).unwrap();
        let id = g.player(A).hand[0];
        // Petty Theft costs less than Brazen Borrower. Check the exact front
        // cast instead of treating any legal spell on the card as a success.
        let front = Action::cast(id, vec![]);
        assert!(g.legal_actions_of_card(A, id).is_empty(), "{name}: no priority");
        assert!(g.clone().submit(A, front.clone()).is_err(), "{name}: no priority");
        for _ in 0..3 { pass(&mut g); }
        assert!(matches!(g.pending(), Decision::Priority { player: A }));
        assert_eq!(g.check_action(A, &front).is_ok(), !short, "{name}: front cost");
        if short {
            assert!(g.submit(A, front).is_err(), "{name}: short mana");
            if name == "Brazen Borrower" {
                assert!(g.legal_actions_of_card(A, id).iter().any(|a| matches!(a, Action::Cast { .. })));
            }
            continue;
        }
        g.submit(A, front).unwrap();
        assert_eq!(g.stack.len(), 1, "{name}");
        for _ in 0..40 {
            if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) { break; }
            let (player, action) = scenario::default_answer(&g).unwrap();
            g.submit(player, action).unwrap();
        }
        assert!(g.stack.is_empty() && g.active == B, "{name}");
        let creature = permanent(&g, name);
        assert!(g.is_creature(creature) && g.obj(creature).controller == A, "{name}");
        assert_eq!(g.obj(creature).tapped, name == "Horned Loch-Whale", "{name}");
        if name == "Cunning Azurescale" {
            assert_eq!(g.player(A).hand.len(), 2, "{name}: seek two on entry");
        }
    }
}

#[test]
fn flash_only_with_priority_and_enough_mana() {
    let mut db = db();
    let mut count = 0;
    for p in CARDS
        .iter()
        .filter(|p| p.face_script(false).lines().any(|l| l == "K:Flash"))
    {
        let mana = p
            .face_script(false)
            .lines()
            .find_map(|l| l.strip_prefix("ManaCost:"))
            .unwrap()
            .split_whitespace()
            .filter(|s| *s!="X" || p.name!="Ravener")
            // Flash timing needs one legal payment. catalog_hybrid checks both sides.
            .flat_map(|s| {
                match if s.len() == 2 && s.bytes().all(|b| b"WUBRG".contains(&b)) {
                    &s[..1]
                } else {
                    s
                } {
                    // Test the minimum legal X, with and without the last blue mana.
                    "X" if matches!(p.name,"Lost in the Maze" | "Wan Shi Tong, Librarian" | "Fated Firepower") => vec![],
                    "W" => vec!["Plains"],
                    "U" => vec!["Island"],
                    "B" => vec!["Swamp"],
                    "R" => vec!["Mountain"],
                    "G" => vec!["Forest"],
                    _ => vec!["Forest"; s.parse().unwrap()],
                }
            })
            .collect::<Vec<_>>();
        if matches!(p.name, "Brazen Borrower" | "Cunning Azurescale" | "Horned Loch-Whale" | "Whirlwing Stormbrood") {
            flash_creature_face(&mut db, p.name, &mana);
            count += 1;
            support::record(p.name);
            continue;
        }
        for short in [true, false] {
            let grim=p.name=="Grim Wanderer";
            let setup=serde_json::from_value(json!({"name":"flash","players":[
            {"battlefield":mana[..mana.len()-usize::from(short)].iter().copied().chain(p.script.contains("K:Enchant:Creature.YouCtrl").then_some("Runeclaw Bear")).chain((p.name=="Champion of the Clachan").then_some("Burrenton Forge-Tender")).collect::<Vec<_>>(),"hand":[p.name],"library":["Forest"]},
            {"battlefield":if grim{vec!["Mountain","Memnite"]}else if matches!(p.name,"Stunt Double"|"Activated Sleeper"){vec!["Gigantosaurus","Test Shelter"]}else{vec!["Gigantosaurus"]},"hand":if grim{vec!["Shock"]}else{vec![]},"library":["Plains"]}],"start":{"turn":2,"active":1,"phase":"main1"}})).unwrap();
            let mut g = scenario::build(&mut db, &setup).unwrap();
            let id = g.player(A).hand[0];
            assert!(g.legal_actions_of_card(A, id).is_empty());
            pass(&mut g);
            if grim {
                assert!(g.legal_actions_of_card(A,id).is_empty());
                pass(&mut g);
                let shock=Action::cast(g.player(B).hand[0],vec![Target::Object(permanent(&g,"Memnite"))]);
                g.submit(B,shock).unwrap(); resolve(&mut g); pass(&mut g);
            }
            // Cycling remains available with less than the flash cost.
            let acts: Vec<_> = g.legal_actions_of_card(A, id).into_iter()
                .filter(|a| matches!(a, Action::Cast { .. })).collect();
            assert_eq!(!acts.is_empty(), !short || matches!(p.name,"Cloudthresher"|"Briarhorn"), "{}", p.name);
            if !short {
                let normal=if p.name=="Cloudthresher"{Action::cast(id,vec![])}else{acts[0].clone()};
                g.submit(A, normal).unwrap();
                if matches!(p.name,"Callidus Assassin"|"Malleable Impostor"|"Ravener") {
                    // Copy effects change names and a Ravenous X=0 may die on entry.
                    for _ in 0..32 {
                        if g.stack.is_empty() && matches!(g.pending(),mtg_engine::Decision::Priority{..}) {break}
                        let (who,a)=scenario::default_answer(&g).unwrap();
                        g.submit(who,a).unwrap();
                    }
                    assert!(g.stack.is_empty() && !g.player(A).hand.contains(&id));
                    assert!(g.battlefield.iter().chain(g.player(A).graveyard.iter()).any(|&k|g.obj(k).card.name==p.name), "{}",p.name);
                    continue;
                }
                if p.name=="Elder Deep-Fiend" {
                    let target=permanent(&g,"Gigantosaurus");
                    assert!(matches!(g.pending(),Decision::PickTargets{player:A,min:0,max:4,ref options,..} if options.contains(&Target::Object(target))));
                    g.submit(A,Action::PickTargets{targets:vec![Target::Object(target)]}).unwrap();
                    assert_eq!(g.stack.len(),2);
                    resolve(&mut g);
                    assert!(g.obj(target).tapped);
                    assert_eq!(g.stack.len(),1);
                    resolve(&mut g);
                } else if matches!(p.name,"Sweet-Gum Recluse"|"Vile Redeemer"|"Sakashima's Protege"|"Stunt Double"|"Activated Sleeper"|"Wan Shi Tong, Librarian") {
                    for _ in 0..30{
                        if g.stack.is_empty() && matches!(g.pending(),mtg_engine::Decision::Priority{..}){break}
                        let (who,a)=scenario::default_answer(&g).unwrap();g.submit(who,a).unwrap();
                    }
                }else{resolve(&mut g);}
                if p.name == "Wan Shi Tong, Librarian" {
                    let x = permanent(&g,p.name);
                    assert_eq!(g.card_view(x).power, Some(1), "minimum legal X");
                    assert!(g.player(A).hand.is_empty());
                }
                if p.name == "Activated Sleeper" {
                    // No creature died. The 0/0 never copied a host and survives only thanks to Test Shelter.
                    assert_eq!(g.card_view(permanent(&g, p.name)).toughness, Some(1));
                }
                permanent(&g, p.name);
            }
        }
        count += 1;
        support::record(p.name);
    }
    assert!(count >= 38);
    println!("verified {count} flash spells");
}

#[test]
fn newest_land_setter_wins_and_reveals_the_previous_one_when_removed() {
    let mut db = db();
    for (earlier, later, remove, now, after) in [
        (
            "Blood Moon",
            "Harbinger of the Seas",
            "Lightning Bolt",
            "Island",
            "Mountain",
        ),
        (
            "Harbinger of the Seas",
            "Blood Moon",
            "Disenchant",
            "Mountain",
            "Island",
        ),
    ] {
        let mut g = setup(
            &mut db,
            &[
                "Fiery Islet",
                "Plains",
                "Plains",
                "Island",
                "Island",
                "Mountain",
                "Mountain",
                "Mountain",
            ],
            &[later, remove],
            &[earlier],
        );
        let land = permanent(&g, "Fiery Islet");
        cast(&mut g, later, None);
        resolve(&mut g);
        assert_eq!(g.characteristics(land).types.subtypes, [now]);
        let target = permanent(&g, later);
        cast(&mut g, remove, Some(Target::Object(target)));
        resolve(&mut g);
        assert_eq!(g.characteristics(land).types.subtypes, [after]);
    }
}
