//! Contrast each printed condition with its nearest failing state. Synthetic
//! support cards separate permanent types and ownership from unrelated abilities.
use mtg_engine::{
    card::Keyword::*, scenario, Action, CardDb, Decision, Game, PlayerId, Step, Target,
};
use serde_json::{json, Value};

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

pub(super) fn probes() -> &'static [&'static str] {
    &[
        "Name:Trial Hamster\nManaCost:1\nTypes:Creature Hamster\nPT:1/1",
        "Name:Trial Roll\nManaCost:0\nTypes:Instant\nA:SP$ RollDice | Sides$ 6 | ResultSubAbilities$ 6:DBGain\nSVar:DBGain:DB$ GainLife | LifeAmount$ 1",
        "Name:Trial Cat\nManaCost:1\nTypes:Creature Cat\nPT:1/1",
        "Name:Trial Desert\nManaCost:no cost\nTypes:Land Desert",
        "Name:Trial Snow\nManaCost:1\nTypes:Snow Artifact",
        "Name:Trial Plan\nManaCost:1\nTypes:Enchantment Plan",
        "Name:Trial Dryad\nManaCost:1\nTypes:Enchantment Creature Dryad\nPT:1/1",
        "Name:Trial Clues\nManaCost:0\nTypes:Instant\nA:SP$ Token | TokenScript$ c_a_clue_draw | TokenAmount$ 2",
    ]
}

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..140 {
        if done(g) {
            return;
        }
        let (who, action) = scenario::default_answer(g).unwrap();
        g.submit(who, action).unwrap();
    }
    panic!("unexpected pending {:?}", g.pending());
}

fn settled(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
}

fn stats(g: &Game, power: i32, toughness: i32) {
    let v = g.card_view(g.battlefield[0]);
    assert_eq!(
        (v.power, v.toughness),
        (Some(power), Some(toughness)),
        "{}",
        g.obj(g.battlefield[0]).card.name
    );
}

pub(super) fn verify(db: &mut CardDb, n: &str) -> bool {
    // Reserve the first battlefield slot for the subject.
    let mut play = |mut us: Value, mut them: Value| {
        us["library"] = json!(vec!["Forest"; 12]);
        them["library"] = json!(vec!["Island"; 12]);
        let spec =
            json!({"name":n,"players":[us,them],"start":{"turn":4,"active":0,"phase":"main1"}});
        scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap()
    };
    match n {
        "Bladewing's Thrall" | "Magitek Infantry" | "Mesmerizing Benthid" | "Doctor Doom" => {
            let sources: &[&str] = match n {
                "Bladewing's Thrall" => &["Trial Dragon"],
                "Magitek Infantry" => &["Trial Relic"],
                "Mesmerizing Benthid" => &["Test Crow"],
                _ => &["Memnite", "Trial Plan"],
            };
            for &source in sources {
                for on in [false, true] {
                    let mut board = vec![n];
                    if on {
                        board.push(source);
                    }
                    let g = play(
                        json!({"battlefield":board}),
                        json!({"battlefield":[source]}),
                    );
                    let v = g.card_view(g.battlefield[0]);
                    match n {
                        "Bladewing's Thrall" => assert_eq!(v.keywords.contains(&Flying), on),
                        "Magitek Infantry" => stats(&g, 1 + i32::from(on), 1),
                        "Mesmerizing Benthid" => assert_eq!(v.keywords.contains(&Hexproof), on),
                        _ => assert_eq!(v.keywords.contains(&Indestructible), on),
                    }
                }
            }
        }
        "Knight of Grace" | "Knight of Malice" => {
            let needed = if n == "Knight of Grace" {
                "Trial black"
            } else {
                "Trial white"
            };
            for (ours, theirs, bonus) in [
                ("Trial blue", "Trial blue", 0),
                (needed, "Trial blue", 1),
                ("Trial blue", needed, 1),
                (needed, needed, 1),
            ] {
                let g = play(
                    json!({"battlefield":[n,ours]}),
                    json!({"battlefield":[theirs]}),
                );
                stats(&g, 2 + bonus, 2);
            }
        }
        "Rankle, Pitiless Trickster" | "Syr Ginger, the Meal Ender" => {
            for field in [vec![], vec!["Trial Nissa"], vec!["Trial Soldier"]] {
                let g = play(
                    json!({"battlefield":[n,"Trial Nissa","Trial Soldier"]}),
                    json!({"battlefield":field}),
                );
                let v = g.card_view(g.battlefield[0]);
                if n.starts_with("Rankle") {
                    let on = field != ["Trial Soldier"];
                    assert_eq!(v.keywords.contains(&Haste), on);
                    assert_eq!(v.keywords.contains(&Lifelink), on);
                    assert!(v.keywords.contains(&Flying));
                } else {
                    for kw in [Haste, Trample, Hexproof] {
                        assert_eq!(v.keywords.contains(&kw), field == ["Trial Nissa"]);
                    }
                }
            }
        }
        "Bloodghast" | "Guul Draz Vampire" | "Ruthless Cullblade" => {
            for life in [11, 10, 9] {
                let g = play(json!({"battlefield":[n],"life":9}), json!({"life":life}));
                let v = g.card_view(g.battlefield[0]);
                let d = i32::from(life <= 10);
                match n {
                    "Bloodghast" => assert_eq!(v.keywords.contains(&Haste), life <= 10),
                    "Guul Draz Vampire" => {
                        stats(&g, 1 + 2 * d, 1 + d);
                        assert_eq!(v.keywords.contains(&Intimidate), life <= 10);
                    }
                    _ => stats(&g, 2 + 2 * d, 1 + d),
                }
            }
        }
        "Secretkeeper" | "Gathan Raiders" => {
            for (ours, theirs) in [(0, 0), (1, 2), (1, 1), (2, 1)] {
                let g = play(
                    json!({"battlefield":[n],"hand":vec!["Forest";ours]}),
                    json!({"hand":vec!["Island";theirs]}),
                );
                if n == "Secretkeeper" {
                    let x = if ours > theirs { 4 } else { 2 };
                    stats(&g, x, x);
                    assert_eq!(
                        g.card_view(g.battlefield[0]).keywords.contains(&Flying),
                        ours > theirs
                    );
                } else {
                    let x = if ours == 0 { 5 } else { 3 };
                    stats(&g, x, x);
                }
            }
        }
        "Cid, Freeflier Pilot"
        | "Kain, Traitorous Dragoon"
        | "Shao Jun"
        | "Yuna, Hope of Spira" => {
            let mut g = play(
                json!({"battlefield":[n,"Trial Dryad","Trial Soldier"]}),
                json!({"battlefield":["Trial Dryad"]}),
            );
            for turn in 4..=6 {
                advance(&mut g, |g| {
                    g.turn == turn && g.step == Step::Main1 && settled(g)
                });
                let active = g.active == A;
                assert_eq!(active, turn != 5);
                let v = g.card_view(g.battlefield[0]);
                if n == "Yuna, Hope of Spira" {
                    for (i, &id) in g.battlefield.iter().enumerate() {
                        let x = g.card_view(id);
                        let on = active && i < 2;
                        assert_eq!(x.keywords.contains(&Trample), on);
                        assert_eq!(x.keywords.contains(&Lifelink), on);
                        assert_eq!(
                            x.keywords
                                .iter()
                                .any(|k| format!("{k:?}").starts_with("Ward")),
                            on
                        );
                    }
                } else {
                    assert_eq!(v.keywords.contains(&Flying), active);
                    assert_eq!(v.keywords.contains(&FirstStrike), active && n == "Shao Jun");
                }
            }
        }
        "Seven Dwarves" | "Pride Sovereign" | "Spirit of the Aldergard" => {
            let source = match n {
                "Seven Dwarves" => n,
                "Pride Sovereign" => "Trial Cat",
                _ => "Trial Snow",
            };
            for count in 0..=2 {
                let mut board = vec![n, "Trial Soldier"];
                board.extend(vec![source; count]);
                let g = play(
                    json!({"battlefield":board}),
                    json!({"battlefield":[source]}),
                );
                let d = count as i32;
                if n.starts_with("Spirit") {
                    stats(&g, d, 4)
                } else {
                    stats(&g, 2 + d, 2 + d)
                }
            }
        }
        "Molten Man, Inferno Incarnate" | "Multani, Yavimaya's Avatar" => {
            for count in 1..=3 {
                let mut board = vec![n, "Trial blue"];
                board.extend(vec!["Mountain"; count]);
                let g = play(
                    json!({"battlefield":board,"graveyard":["Island","Mountain","Memnite"]}),
                    json!({"battlefield":["Mountain"]}),
                );
                let x = count as i32 + if n.starts_with("Multani") { 2 } else { 0 };
                stats(&g, x, x);
            }
        }
        "Rusted Relic" | "Nylea, God of the Hunt" => {
            let god = n.starts_with("Nylea");
            for count in 0..=5 {
                let mut board = vec![n];
                board.extend(vec![if god { "Trial green" } else { "Test Gear" }; count]);
                let g = play(
                    json!({"battlefield":board}),
                    json!({"battlefield":["Trial green","Test Gear"]}),
                );
                let id = g.battlefield[0];
                let on = if god { count >= 4 } else { count >= 2 };
                assert_eq!(g.is_creature(id), on);
                if god {
                    assert!(g.card_view(id).keywords.contains(&Indestructible));
                } else {
                    assert_eq!(g.characteristics(id).types.has_subtype("Golem"), on);
                }
                if on {
                    let x = if god { 6 } else { 5 };
                    stats(&g, x, x);
                }
            }
        }
        "Akawalli, the Seething Tower" | "Bloodcurdler" => {
            for count in [3, 4, 6, 7, 8] {
                let mut yard = vec!["Island"; count];
                if n.starts_with("Akawalli") {
                    yard.push("Shock");
                }
                let mut g = play(
                    json!({"battlefield":[n],"graveyard":yard}),
                    json!({"graveyard":vec!["Island";12]}),
                );
                if n.starts_with("Akawalli") {
                    let x = 3 + 2 * i32::from(count >= 4) + 2 * i32::from(count >= 8);
                    stats(&g, x, x);
                    assert_eq!(
                        g.card_view(g.battlefield[0]).keywords.contains(&Trample),
                        count >= 4
                    );
                } else {
                    let x = if count >= 7 { 2 } else { 1 };
                    stats(&g, x, x);
                    advance(&mut g, |g| {
                        g.active == B && g.step == Step::Main1 && settled(g)
                    });
                    let exiled = if count >= 7 { 2 } else { 0 };
                    assert_eq!(g.player(A).exile.len(), exiled);
                    assert_eq!(g.player(A).graveyard.len(), count - exiled);
                    stats(&g, 1, 1);
                }
            }
        }
        "Ramunap Hydra" => {
            for own in [0, 1, 2] {
                for yard in [0, 1, 2] {
                    let mut board = vec![n];
                    board.extend(vec!["Trial Desert"; own]);
                    let g = play(
                        json!({"battlefield":board,"graveyard":vec!["Trial Desert";yard]}),
                        json!({"battlefield":["Trial Desert"],"graveyard":["Trial Desert"]}),
                    );
                    let x = 3 + i32::from(own > 0) + i32::from(yard > 0);
                    stats(&g, x, x);
                }
            }
        }
        "Swimmer in Nightmares" => {
            for (ours, theirs) in [(9, 9), (10, 0), (0, 10), (10, 10)] {
                let g = play(
                    json!({"battlefield":[n],"graveyard":vec!["Island";ours]}),
                    json!({"graveyard":vec!["Island";theirs]}),
                );
                stats(&g, if ours >= 10 || theirs >= 10 { 4 } else { 1 }, 4);
            }
        }
        "Consuming Blob" => {
            for (yard, x) in [
                (vec![], 0),
                (vec!["Memnite"], 2),
                (vec!["Memnite", "Trial Soldier", "Test Gear", "Forest"], 3),
            ] {
                let g = play(
                    json!({"battlefield":[n],"graveyard":yard}),
                    json!({"graveyard":["Shock"]}),
                );
                stats(&g, x, x + 1);
            }
        }
        "Warden of the Beyond" => {
            for (ours, theirs) in [(0, 0), (1, 0), (0, 1), (1, 2)] {
                let g = play(
                    json!({"battlefield":[n],"exile":vec!["Island";ours]}),
                    json!({"exile":vec!["Forest";theirs]}),
                );
                assert_eq!(g.player(B).exile.len(), theirs);
                let x = if theirs > 0 { 4 } else { 2 };
                stats(&g, x, x);
            }
        }
        "Merry, Esquire of Rohan" => {
            let mut g = play(
                json!({"battlefield":[n,"Bonesplitter","Ornithopter","Island","Island"]}),
                json!({}),
            );
            let [host, gear, other] = [g.battlefield[0], g.battlefield[1], g.battlefield[2]];
            assert!(!g.card_view(host).keywords.contains(&FirstStrike));
            for target in [host, other] {
                let action=g.legal_actions_of_card(A,gear).into_iter().find(|a|matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().copied().eq([Target::Object(target)]))).unwrap();
                g.submit(A, action).unwrap();
                advance(&mut g, settled);
                assert_eq!(
                    g.card_view(host).keywords.contains(&FirstStrike),
                    target == host
                );
                assert!(g.card_view(host).keywords.contains(&Haste));
            }
        }
        "Sinuous Vermin" | "Skittering Crustacean" => {
            let (land, mana, x, y, kw) = if n == "Sinuous Vermin" {
                ("Swamp", 5, 5, 5, Menace)
            } else {
                ("Island", 7, 6, 7, Hexproof)
            };
            let mut board = vec![n];
            board.extend(vec![land; mana]);
            let mut g = play(json!({"battlefield":board}), json!({}));
            let id = g.battlefield[0];
            assert!(!g.card_view(id).keywords.contains(&kw));
            let action = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            g.submit(A, action).unwrap();
            advance(&mut g, settled);
            stats(&g, x, y);
            assert!(g.card_view(id).keywords.contains(&kw));
        }
        "The Third Doctor" => {
            let mut g = play(
                json!({"battlefield":[n,"Trial Relic"],"hand":["Trial Clues"]}),
                json!({}),
            );
            stats(&g, 2, 2);
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap();
            advance(&mut g, settled);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).token && g.obj(i).controller == A)
                    .count(),
                2
            );
            stats(&g, 4, 4);
        }
        "Glimpse the Cosmos" => {
            for control in [false, true] {
                let mut board = vec!["Island"];
                if control {
                    board.push("Trial Giant");
                }
                let mut g = play(
                    json!({"battlefield":board,"graveyard":[n]}),
                    json!({"battlefield":["Trial Giant"]}),
                );
                let id = g.player(A).graveyard[0];
                let cast = g
                    .legal_actions_of_card(A, id)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }));
                assert_eq!(cast.is_some(), control);
                if let Some(action) = cast {
                    g.submit(A, action).unwrap();
                    advance(&mut g, settled);
                    assert_eq!(g.player(A).hand.len(), 1);
                    assert_eq!(g.player(A).library.len(), 11);
                    assert_eq!(g.player(A).exile.len(), 1);
                    assert_eq!(g.obj(g.player(A).exile[0]).card.name, n);
                    assert!(g.player(A).graveyard.is_empty());
                }
            }
        }
        "Khan, Vengeful Heart" => {
            let mut g = play(
                json!({"battlefield":vec!["Swamp";4],"exile":[n],"graveyard":[n]}),
                json!({}),
            );
            let cast = |id| {
                g.legal_actions_of_card(A, id)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }))
            };
            assert!(cast(g.player(A).graveyard[0]).is_none());
            let a = cast(g.player(A).exile[0]).expect("Khan from exile");
            g.submit(A, a).unwrap();
            advance(&mut g, settled);
            assert!(g.player(A).exile.is_empty());
            assert_eq!(g.player(A).graveyard.len(), 1);
            assert!(g
                .battlefield
                .iter()
                .any(|&id| g.obj(id).card.name == n && g.obj(id).controller == A));
        }
        "Rolling Hamsphere" | "The Last Ride" => {
            for count in 0..=2 {
                let mut board = vec![n, "Rumbling Baloth"];
                board.extend(vec!["Trial Hamster"; count]);
                let life = 10 + count as i32;
                let mut g = play(
                    json!({"life":life,"battlefield":board}),
                    json!({"battlefield":["Trial Hamster"]}),
                );
                let id = g.battlefield[0];
                assert!(!g.is_creature(id));
                let a = g
                    .legal_actions_of_card(A, id)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
                g.submit(A, a).unwrap();
                advance(&mut g, settled);
                assert!(g.is_creature(id));
                let x = if n.starts_with("Rolling") {
                    4 + count as i32
                } else {
                    13 - life
                };
                stats(&g, x, x);
            }
        }
        "Molten Disaster" => {
            for kicked in [false, true] {
                let mut g = play(
                    json!({"hand":[n],"battlefield":vec!["Mountain";4]}),
                    json!({"hand":["Shock"],"battlefield":["Mountain"]}),
                );
                let mut a = Action::cast(g.player(A).hand[0], vec![]);
                if let Action::Cast { choices, .. } = &mut a {
                    choices.x = 1;
                    choices.kicked = kicked;
                }
                g.submit(A, a).unwrap();
                g.submit(A, Action::Pass).unwrap();
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&id| g.obj(id).controller == A && g.obj(id).tapped)
                        .count(),
                    if kicked { 4 } else { 3 }
                );
                assert!(matches!(g.pending(), Decision::Priority { player: B }));
                let response = g
                    .legal_actions_of_card(B, g.player(B).hand[0])
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }));
                let mut trial = g.clone();
                let actual = trial.submit(
                    B,
                    Action::cast(g.player(B).hand[0], vec![Target::Player(A)]),
                );
                assert_eq!(
                    actual.is_ok(),
                    !kicked,
                    "kicked={kicked}, offered={} response={actual:?}",
                    response.is_some()
                );
                assert_eq!(response.is_some(), !kicked);
                g.submit(B, Action::Pass).unwrap();
                assert_eq!((g.player(A).life, g.player(B).life), (19, 19));
            }
        }
        "Rampant Frogantua" => {
            for eliminated in 0..=2 {
                let spec = json!({"name":n,"players":[{"battlefield":[n],"library":["Island"]},{"library":["Forest"]},{"life":if eliminated>0{0}else{20},"library":["Forest"]},{"life":if eliminated>1{0}else{20},"library":["Forest"]}],"start":{"turn":4,"active":0,"phase":"main1"}});
                let g = scenario::build(db, &serde_json::from_value(spec).unwrap()).unwrap();
                assert_eq!(
                    g.players.iter().filter(|p| p.lost).count(),
                    eliminated as usize
                );
                let x = 3 + 10 * eliminated;
                stats(&g, x, x);
            }
        }
        "Eelectrocute" => {
            // Roll in-game. The marker ability gains one life only on a six.
            let mut g = play(
                json!({"graveyard":[n],"hand":vec!["Trial Roll";48],"battlefield":["Mountain","Mountain"]}),
                json!({}),
            );
            let id = g.player(A).graveyard[0];
            let cast = |g: &Game| {
                g.legal_actions_of_card(A,id).into_iter().find(|a| matches!(a,Action::Cast{choices,..} if choices.targets.iter().flatten().copied().eq([Target::Player(B)])))
            };
            assert!(cast(&g).is_none());
            for _ in 0..48 {
                g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                    .unwrap();
                advance(&mut g, settled);
                if g.player(A).life == 21 {
                    break;
                }
                assert!(cast(&g).is_none());
            }
            assert_eq!(g.player(A).life, 21);
            let action = cast(&g).unwrap();
            g.submit(A, action).unwrap();
            advance(&mut g, settled);
            assert_eq!(g.player(B).life, 18);
            assert_eq!(g.player(A).exile.len(), 1);
            assert_eq!(g.obj(g.player(A).exile[0]).card.name, n);
        }
        _ => return false,
    }
    true
}
