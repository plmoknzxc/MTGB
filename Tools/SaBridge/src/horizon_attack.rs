//! Attack path checks in addition to the entry/cast scenarios.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword::*},
    decision::Opt,
    scenario, Target,
};
use serde_json::json;

fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}

fn advance(g: &mut Game, aim: Target, stop: impl Fn(&Game) -> bool) {
    for _ in 0..120 {
        if stop(g) {
            return;
        }
        let who = g.pending().player().unwrap();
        let action = match g.pending() {
            Decision::PickTargets {
                mut options,
                min,
                max,
                ..
            } => {
                options.sort_by_key(|t| *t != aim);
                options.truncate(min.max(1).min(max));
                Action::PickTargets { targets: options }
            }
            Decision::PickCards {
                mut options, max, ..
            } => {
                options.sort_by_key(|&id| Target::Object(id) != aim);
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickOptions { options, .. }
                if options.iter().any(|o| matches!(o, Opt::Subtype(_))) =>
            {
                let pick = options
                    .iter()
                    .position(|o| matches!(o,Opt::Subtype(s)if s=="Bear"))
                    .unwrap();
                Action::PickOptions { picks: vec![pick] }
            }
            _ => scenario::default_answer(g).unwrap().1,
        };
        g.submit(who, action).unwrap();
    }
    panic!("pending {:?}", g.pending());
}

fn counter(g: &mut Game, id: ObjectId, k: CounterKind, n: i32) {
    std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
        .counters
        .insert(k, n);
    g.refresh();
}

fn pt(g: &Game, id: ObjectId, p: i32, t: i32) {
    assert!(g.battlefield.contains(&id));
    let v = g.card_view(id);
    assert_eq!((v.power, v.toughness), (Some(p), Some(t)), "{}", v.name);
}

fn tokens(g: &Game, p: PlayerId, kind: &str, count: usize) -> Vec<ObjectId> {
    let ids: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            g.obj(id).controller == p
                && g.obj(id).token
                && g.characteristics(id).types.has_subtype(kind)
        })
        .collect();
    assert_eq!(ids.len(), count, "{kind}");
    ids
}

pub(super) fn check(db: &mut mtg_engine::CardDb, n: &str) {
    let contrast = matches!(
        n,
        "Dreadhorde Invasion"
            | "Angelic Sell-Sword"
            | "Bloodhall Priest"
            | "Deathgorge Scavenger"
            | "Eddytrail Hawk"
            | "Kiora, the Rising Tide"
            | "Loafing Giant"
            | "Maulfist Doorbuster"
            | "Namor, Atlantean King"
            | "Redemption Choir"
            | "Robobrain War Mind"
            | "Siege Dragon"
            | "Viv Vision, Teen Synthezoid"
            | "Voltaic Brawler"
    );
    for on in [true, false] {
        if !on && !contrast {
            break;
        }
        let mut field = vec![n];
        let mut enemy = vec![];
        let mut lib = vec!["Island"; 12];
        let mut yard = vec![];
        let mut hand = vec![];
        match n {
            "Bristlebud Farmer" | "Esika's Chariot" => {
                field = vec!["Forest"; 4];
                hand.push(n);
            }
            "Contempt" => {
                field = vec!["Runeclaw Bear", "Island", "Island"];
                hand.push(n);
            }
            "Neriv, Crackling Vanguard" => {
                field = vec!["Mountain", "Mountain", "Mountain", "Plains", "Swamp"];
                hand.push(n);
            }
            "Raphael, Most Attitude" => hand.push("Memnite"),
            "Bess, Soul Nourisher" => field.extend(["Memnite", "Runeclaw Bear"]),
            "Bloodhall Priest" if !on => hand.push("Island"),
            "Captain Kirk, Boldly Going" => lib = vec!["Forest"; 12],
            "Commissar Severina Raine" | "Wingmate Roc" | "Wingnut, Bat on the Belfry" => {
                field.extend(["Runeclaw Bear", "Wind Drake", "Memnite"])
            }
            "Deathgorge Scavenger" => yard.push(if on { "Memnite" } else { "Island" }),
            "Duskana, the Rage Mother" => field.extend(["Runeclaw Bear", "Memnite"]),
            "Eddytrail Hawk"
            | "Expanding Ooze"
            | "Namor, Atlantean King"
            | "Qala, Ajani's Pridemate"
            | "Silver Sable, Mercenary Leader"
            | "Wildwood Mentor" => field.extend(["Runeclaw Bear", "Memnite"]),
            "Frodo, Determined Hero" => field.push("Vulshok Morningstar"),
            "Goblin Rabblemaster" | "Muxus, Goblin Grandee" => {
                field.extend(["Goblin Piker", "Goblin Raider"])
            }
            "Godo, Bandit Warlord" => field.extend(["Mothrider Samurai", "Memnite"]),
            "Hazel's Brewmaster" => yard.push("Island"),
            "Hiveheart Shaman" => field.push("Forest"),
            "Infinite Guideline Station" => {
                field.extend(["Burning-Tree Emissary", "Runeclaw Bear"])
            }
            "Karona, False God" => {
                field.extend(["Runeclaw Bear", "Memnite"]);
                enemy.push("Runeclaw Bear");
            }
            "Kiora, the Rising Tide" => yard = vec!["Forest"; if on { 7 } else { 6 }],
            "Korvold, Fae-Cursed King"
            | "Sutina, Speaker of the Tajuru"
            | "West Wind Avatar"
            | "Yuma, Proud Protector" => field.push("Forest"),
            "Loafing Giant" if !on => lib = vec!["Memnite"; 12],
            "Maulfist Doorbuster" => enemy.push("Runeclaw Bear"),
            "Overlord of the Balemurk" => lib = vec!["Runeclaw Bear"; 12],
            "Recon Craft Theta" | "Royal Talon Fighter Jet" => field.push("Rumbling Baloth"),
            "Redemption Choir" => {
                field.push("Runeclaw Bear");
                if on {
                    field.push("Memnite");
                }
                yard.push("Forest");
            }
            "Restless Ridgeline" => {
                field.extend(["Runeclaw Bear", "Mountain", "Forest", "Island", "Island"])
            }
            "Robobrain War Mind" => hand.push("Forest"),
            "Shadowfax, Lord of Horses" => hand.extend(["Runeclaw Bear", "Rumbling Baloth"]),
            "Siege Dragon" | "Torrent Elemental" => {
                enemy.extend(["Runeclaw Bear", "Wind Drake", "Rumbling Baloth", "Island"]);
                if !on {
                    enemy.push("Wall of Wood");
                }
            }
            "Tanazir Quandrix" => field.extend(["Runeclaw Bear", "Memnite"]),
            "Ureni of the Unwritten" => lib = vec!["Shivan Dragon"; 12],
            _ => {}
        }
        let state = json!({"name":n,"players":[
            {"life":20,"battlefield":field,"hand":hand,"library":lib,"graveyard":yard},
            {"life":if n=="Namor, Atlantean King" && on {21}else{20},"battlefield":enemy,"library":["Mountain","Mountain"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}});
        let mut g = scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap();
        let mut actual = None;
        if matches!(
            n,
            "Bristlebud Farmer" | "Esika's Chariot" | "Neriv, Crackling Vanguard"
        ) {
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap();
            advance(&mut g, Target::Player(B), |g| {
                g.turn == 6 && g.step == Step::Main1 && ready(g)
            });
            let source = *g
                .battlefield
                .iter()
                .find(|&&i| g.obj(i).card.name == n)
                .unwrap();
            actual = Some(source);
            if n == "Esika's Chariot" {
                tokens(&g, A, "Cat", 2);
                let crew = g
                    .legal_actions_of_card(A, source)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
                g.submit(A, crew).unwrap();
                advance(&mut g, Target::Player(B), ready);
                assert!(g.is_creature(source));
            }
            if n == "Bristlebud Farmer" {
                tokens(&g, A, "Food", 2);
            }
            if n == "Neriv, Crackling Vanguard" {
                tokens(&g, A, "Goblin", 2);
            }
        }
        if n == "Contempt" {
            g.submit(
                A,
                Action::cast(g.player(A).hand[0], vec![Target::Object(g.battlefield[0])]),
            )
            .unwrap();
            advance(&mut g, Target::Player(B), ready);
            actual = Some(g.battlefield[0]);
            assert_eq!(g.obj(g.battlefield[3]).attached_to, actual);
        }
        if n == "Dreadhorde Invasion" {
            advance(&mut g, Target::Player(B), |g| {
                g.turn == 8 && g.step == Step::Main1 && ready(g)
            });
            let army = tokens(&g, A, "Zombie", 1)[0];
            counter(&mut g, army, CounterKind::P1P1, if on { 6 } else { 5 });
            actual = Some(army);
        }
        if n == "Raphael, Most Attitude" {
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap();
            advance(&mut g, Target::Player(B), ready);
            assert_eq!(g.player(A).exile.len(), 1);
            assert!(g.legal_actions_of_card(A, g.player(A).exile[0]).is_empty());
        }
        let ids = g.battlefield.clone();
        let id = actual.unwrap_or(ids[0]);
        if !matches!(n, "Contempt" | "Dreadhorde Invasion") {
            assert_eq!(g.obj(id).card.name, n);
        }
        let mut aim = Target::Player(B);
        let mut attackers = vec![id];
        let energy = CounterKind::parse("ENERGY");
        let need = if n == "Robobrain War Mind" { 3 } else { 1 };
        if matches!(
            n,
            "Eddytrail Hawk" | "Maulfist Doorbuster" | "Robobrain War Mind" | "Voltaic Brawler"
        ) {
            g.players[0]
                .counters
                .insert(energy.clone(), if on { need } else { need - 1 });
            g.refresh();
        }
        match n {
            "Angelic Sell-Sword" | "Viv Vision, Teen Synthezoid" => {
                counter(&mut g, id, CounterKind::P1P1, if on { 2 } else { 1 })
            }
            "Bess, Soul Nourisher" | "Qala, Ajani's Pridemate" => {
                counter(&mut g, id, CounterKind::P1P1, 2)
            }
            "Expanding Ooze" | "Silver Sable, Mercenary Leader" => {
                counter(&mut g, ids[1], CounterKind::P1P1, 1)
            }
            "Infinite Guideline Station" => counter(&mut g, id, CounterKind::parse("CHARGE"), 12),
            "Recon Craft Theta" | "Restless Ridgeline" | "Royal Talon Fighter Jet" => {
                if n == "Royal Talon Fighter Jet" {
                    counter(&mut g, id, CounterKind::P1P1, 2);
                }
                if n == "Recon Craft Theta" {
                    counter(&mut g, ids[1], CounterKind::P1P1, 1);
                }
                let act = g
                    .legal_actions_of_card(A, id)
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate { .. }))
                    .unwrap();
                g.submit(A, act).unwrap();
                advance(&mut g, Target::Object(ids[1]), ready);
                assert!(g.is_creature(id));
            }
            _ => {}
        }
        if matches!(
            n,
            "Commissar Severina Raine"
                | "Duskana, the Rage Mother"
                | "Godo, Bandit Warlord"
                | "Wingmate Roc"
                | "Wingnut, Bat on the Belfry"
        ) {
            attackers.extend([ids[1], ids[2]]);
        }
        if matches!(
            n,
            "Eddytrail Hawk"
                | "Namor, Atlantean King"
                | "Qala, Ajani's Pridemate"
                | "Restless Ridgeline"
                | "Wildwood Mentor"
        ) {
            attackers.push(ids[1]);
        }
        if matches!(
            n,
            "Eddytrail Hawk"
                | "Expanding Ooze"
                | "Frodo, Determined Hero"
                | "Maulfist Doorbuster"
                | "Restless Ridgeline"
                | "Silver Sable, Mercenary Leader"
                | "Wildwood Mentor"
        ) {
            aim = Target::Object(ids[1]);
        }
        if n == "Sutina, Speaker of the Tajuru" {
            aim = Target::Object(id);
        }
        advance(&mut g, aim, |g| {
            matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        if n == "Goblin Rabblemaster" {
            attackers.extend([ids[1], ids[2], tokens(&g, A, "Goblin", 1)[0]]);
        }
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: attackers.iter().map(|&i| (i, Target::Player(B))).collect(),
            },
        )
        .unwrap();
        advance(&mut g, aim, ready);
        let v = g.card_view(id);
        let ac = g.player(A);
        let bc = g.player(B);
        let kw = |i, k| g.card_view(i).keywords.contains(&k);
        let draw = |cnt| {
            assert_eq!(ac.hand.len(), cnt);
            assert_eq!(ac.library.len(), 12 - cnt);
        };
        if matches!(
            n,
            "Eddytrail Hawk" | "Maulfist Doorbuster" | "Robobrain War Mind" | "Voltaic Brawler"
        ) {
            assert_eq!(
                ac.counters.get(&energy).copied().unwrap_or(0),
                if on { 0 } else { need - 1 }
            );
        }
        match n {
            "Angelic Sell-Sword" | "Viv Vision, Teen Synthezoid" => draw(usize::from(on)),
            "Bess, Soul Nourisher" => {
                pt(&g, ids[1], 3, 3);
                pt(&g, ids[2], 2, 2);
                pt(&g, id, 3, 3);
            }
            "Bloodhall Priest" => assert_eq!(bc.life, if on { 18 } else { 20 }),
            "Bristlebud Farmer" => {
                tokens(&g, A, "Food", 1);
                assert_eq!(ac.graveyard.len(), 2);
                assert_eq!(ac.hand.len(), 2);
                assert_eq!(ac.library.len(), 8);
            }
            "Contempt" => {
                advance(&mut g, aim, |g| g.step == Step::Main2 && ready(g));
                for k in [n, "Runeclaw Bear"] {
                    assert!(g.player(A).hand.iter().any(|&x| g.obj(x).card.name == k));
                }
            }
            "Dreadhorde Invasion" => assert_eq!(kw(id, Lifelink), on),
            "Esika's Chariot" => {
                for x in tokens(&g, A, "Cat", 3) {
                    pt(&g, x, 2, 2);
                }
            }
            "Maulfist Doorbuster" => assert_eq!(g.can_block(ids[1], id), !on),
            "Neriv, Crackling Vanguard" => {
                assert_eq!(ac.exile.len(), 1);
                assert_eq!(ac.library.len(), 10);
            }
            "Raphael, Most Attitude" => {
                let land = ac.exile[0];
                advance(&mut g, aim, |g| g.step == Step::Main2 && ready(g));
                assert!(g
                    .legal_actions_of_card(A, land)
                    .into_iter()
                    .any(|a| matches!(a, Action::PlayLand { .. })));
                advance(&mut g, aim, |g| {
                    g.turn == 6 && g.step == Step::Main1 && ready(g)
                });
                assert!(g.legal_actions_of_card(A, land).is_empty());
            }
            "Captain Kirk, Boldly Going" => {
                draw(1);
                assert_eq!(g.obj(ac.hand[0]).card.name, "Forest");
            }
            "Commissar Severina Raine" => assert_eq!(bc.life, 18),
            "Deathgorge Scavenger" => {
                assert_eq!(ac.exile.len(), 1);
                assert_eq!(ac.life, if on { 22 } else { 20 });
                let d = i32::from(!on);
                pt(&g, id, 3 + d, 2 + d);
            }
            "Duskana, the Rage Mother" => {
                pt(&g, ids[1], 5, 5);
                pt(&g, ids[2], 1, 1);
                pt(&g, id, 5, 5);
            }
            "Eddytrail Hawk" => {
                assert_eq!(kw(ids[1], Flying), on);
                assert!(!kw(ids[2], Flying));
            }
            "Expanding Ooze" => {
                pt(&g, ids[1], 4, 4);
                assert_eq!(g.obj(ids[1]).counters[&CounterKind::P1P1], 2);
            }
            "Frodo, Determined Hero" => {
                assert_eq!(g.obj(ids[1]).attached_to, Some(id));
                pt(&g, id, 4, 4);
            }
            "Goblin Rabblemaster" => pt(&g, id, 5, 2),
            "Godo, Bandit Warlord" => {
                assert!(!g.obj(id).tapped && !g.obj(ids[1]).tapped && g.obj(ids[2]).tapped);
                advance(&mut g, aim, |g| {
                    matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                assert_eq!(g.turn, 4);
                g.submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(id, Target::Player(B))],
                    },
                )
                .unwrap();
                advance(&mut g, aim, ready);
                assert!(g.obj(id).tapped);
            }
            "Hazel's Brewmaster" => {
                tokens(&g, A, "Food", 1);
                assert_eq!(ac.exile.len(), 1);
            }
            "Hiveheart Shaman" => {
                assert_eq!(g.battlefield.len(), 3);
                assert_eq!(ac.library.len(), 11);
                assert_eq!(g.obj(g.battlefield[2]).card.name, "Island");
            }
            "Infinite Guideline Station" => draw(2),
            "Karona, False God" => {
                pt(&g, ids[1], 5, 5);
                pt(&g, ids[2], 1, 1);
                pt(&g, ids[3], 5, 5);
            }
            "Kiora, the Rising Tide" => {
                let a = tokens(&g, A, "Octopus", usize::from(on));
                if on {
                    pt(&g, a[0], 8, 8);
                }
            }
            "Korvold, Fae-Cursed King" => {
                assert_eq!(ac.graveyard.len(), 1);
                assert!(!g.battlefield.contains(&ids[1]));
                pt(&g, id, 5, 5);
                draw(1);
            }
            "Loafing Giant" => {
                assert_eq!(ac.graveyard.len(), 1);
                advance(&mut g, aim, |g| g.step == Step::Main2 && ready(g));
                assert_eq!(g.player(B).life, if on { 20 } else { 16 });
            }
            "Muxus, Goblin Grandee" => pt(&g, id, 6, 6),
            "Namor, Atlantean King" => {
                pt(&g, ids[1], if on { 4 } else { 2 }, 2);
                pt(&g, ids[2], 1, 1);
            }
            "Overlord of the Balemurk" => {
                assert_eq!(ac.graveyard.len(), 3);
                assert_eq!(ac.library.len(), 8);
                assert_eq!(ac.hand.len(), 1);
            }
            "Overlord of the Hauntwoods" => {
                let x = tokens(&g, A, "Island", 1)[0];
                assert!(g.obj(x).tapped);
                for k in ["Plains", "Swamp", "Mountain", "Forest"] {
                    assert!(g.characteristics(x).types.has_subtype(k));
                }
            }
            "Overlord of the Mistmoors" => {
                for x in tokens(&g, A, "Insect", 2) {
                    pt(&g, x, 2, 1);
                    assert!(kw(x, Flying));
                }
            }
            "Ox Drover" => {
                pt(&g, tokens(&g, B, "Ox", 1)[0], 2, 4);
                draw(1);
            }
            "Qala, Ajani's Pridemate" => {
                pt(&g, ids[1], 4, 2);
                pt(&g, ids[2], 1, 1);
            }
            "Rampart Architect" => {
                let x = tokens(&g, A, "Wall", 1)[0];
                pt(&g, x, 1, 3);
                assert!(kw(x, Defender));
            }
            "Recon Craft Theta" => {
                pt(&g, ids[1], 6, 6);
                assert_eq!(g.obj(ids[1]).counters[&CounterKind::P1P1], 2);
            }
            "Redemption Choir" => {
                assert_eq!(ac.graveyard.len(), usize::from(!on));
                assert_eq!(g.battlefield.len(), field.len() + usize::from(on));
                if on {
                    assert_eq!(g.obj(*g.battlefield.last().unwrap()).card.name, "Forest");
                }
            }
            "Restless Ridgeline" => {
                pt(&g, ids[1], 4, 2);
                assert!(!g.obj(ids[1]).tapped);
            }
            "Robobrain War Mind" => {
                assert_eq!(ac.hand.len(), 1 + usize::from(on));
                assert_eq!(ac.library.len(), 12 - usize::from(on));
            }
            "Royal Talon Fighter Jet" => {
                for x in tokens(&g, A, "Soldier", 2) {
                    pt(&g, x, 1, 1);
                }
            }
            "Shadowfax, Lord of Horses" => {
                let x = g.battlefield[1];
                assert_eq!(g.obj(x).card.name, "Runeclaw Bear");
                assert!(g.obj(x).tapped);
                assert!(g
                    .combat
                    .as_ref()
                    .unwrap()
                    .attackers
                    .contains(&(x, Target::Player(B))));
            }
            "Siege Dragon" => {
                assert_eq!(g.battlefield.contains(&ids[1]), !on);
                assert_eq!(g.obj(ids[2]).damage, 0);
                assert_eq!(g.obj(ids[3]).damage, if on { 2 } else { 0 });
            }
            "Silver Sable, Mercenary Leader" => {
                assert!(kw(ids[1], Lifelink));
                assert!(!kw(ids[2], Lifelink));
            }
            "Sutina, Speaker of the Tajuru" => {
                pt(&g, id, 3, 3);
                assert_eq!(ac.hand.len(), 1);
                assert_eq!(g.obj(ac.hand[0]).card.name, "Forest");
            }
            "Tanazir Quandrix" => {
                pt(&g, ids[1], 4, 4);
                pt(&g, ids[2], 4, 4);
            }
            "The Unbeatable Squirrel Girl" => pt(&g, tokens(&g, A, "Squirrel", 1)[0], 1, 1),
            "Time Elemental" => {
                advance(&mut g, aim, |g| g.step == Step::Main2 && ready(g));
                assert!(!g.battlefield.contains(&id));
                assert_eq!(g.player(A).life, 15);
                assert_eq!(g.player(A).graveyard.len(), 1);
            }
            "Torrent Elemental" => {
                for &x in &ids[1..4] {
                    assert!(g.obj(x).tapped);
                }
                assert!(!g.obj(ids[4]).tapped);
            }
            "Ureni of the Unwritten" => {
                assert_eq!(ac.library.len(), 11);
                assert_eq!(g.obj(g.battlefield[1]).card.name, "Shivan Dragon");
            }
            "Voltaic Brawler" => {
                pt(&g, id, 3 + i32::from(on), 2 + i32::from(on));
                assert_eq!(v.keywords.contains(&Trample), on);
            }
            "West Wind Avatar" | "Yuma, Proud Protector" => {
                assert_eq!(ac.graveyard.len(), 1);
                assert!(!g.battlefield.contains(&ids[1]));
                if n == "West Wind Avatar" {
                    assert_eq!(ac.life, 23);
                } else {
                    draw(1);
                }
            }
            "Wildwood Mentor" => {
                pt(&g, ids[1], 3, 3);
                pt(&g, ids[2], 1, 1);
            }
            "Wingmate Roc" => assert_eq!(ac.life, 23),
            "Wingnut, Bat on the Belfry" => {
                pt(&g, ids[1], 3, 2);
                pt(&g, ids[2], 3, 2);
                pt(&g, ids[3], 1, 1);
                pt(&g, id, 1, 2);
            }
            _ => panic!("missing attack fixture for {n}"),
        }
    }
}
