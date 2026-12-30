//! Run once per name and table size. Aggregate failures without hiding later cases.
use crate::{payment, practice};
#[path = "conditional_effects.rs"]
mod effects;
#[path = "conditional_menu.rs"]
mod routes;
use mtg_engine::{
    mana::{Mana, ManaVia},
    scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Target, Zone,
};
use practice::{Answer, Selection};
use serde_json::{json, Value};
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::Arc,
};
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn send(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    payment::submit(g, p, a).unwrap();
}
fn idle(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn resolve(g: &mut Game, bridge: bool) {
    for _ in 0..250 {
        if idle(g) || g.game_over.is_some() {
            return;
        }
        let action = match g.pending() {
            Decision::Priority { .. } => Action::Pass,
            _ if practice::energy_confirmation(g) => Action::PickOptions { picks: vec![0] },
            d => {
                if bridge {
                    practice::menu(g, &Selection::default(), false).unwrap();
                }
                practice::bot(g, d.player().unwrap())
            }
        };
        send(g, action);
    }
    panic!("resolution stalled: {:?}", g.pending());
}
fn to(g: &mut Game, ok: impl Fn(&Game) -> bool) {
    for _ in 0..60 {
        if ok(g) {
            return;
        }
        let a = match g.pending() {
            Decision::Priority { .. } => Action::Pass,
            _ => scenario::default_answer(g).unwrap().1,
        };
        send(g, a)
    }
    panic!("unreachable game step")
}
fn mana(g: &mut Game, p: PlayerId) {
    for c in 0..6 {
        g.players[p.0 as usize]
            .pool
            .add_n(Mana::new(c, None, ManaVia::Effect), 3);
    }
}
fn find(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == n)
        .unwrap_or_else(|| panic!("missing {n}"))
}
fn cast(g: &mut Game, db: &mut CardDb, n: &str, targets: Vec<Target>) {
    let who = g.pending().player().unwrap();
    let id = g.create_card(who, db.get(n).unwrap(), Zone::Hand);
    g.refresh();
    send(g, Action::cast(id, targets));
}
fn combat(g: &mut Game, attacker: PlayerId, n: &str) {
    let victim = if attacker == A { B } else { A };
    let atk = find(
        g,
        attacker,
        match n {
            "Gideon's Defeat" | "You Cannot Pass!" => "Isamaru, Hound of Konda",
            "Slingbow Trap" => "Wind Drake",
            "Surge of Righteousness" => "Raging Goblin",
            "Time to Reflect" => "Walking Corpse",
            _ => "Grizzly Bears",
        },
    );
    let wall = find(g, victim, "Wall of Wood");
    to(g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    let mut attackers = vec![(atk, Target::Player(victim))];
    if n == "False Orders" {
        attackers.push((find(g, attacker, "Raging Goblin"), Target::Player(victim)));
    }
    send(g, Action::DeclareAttackers { attackers });
    if !matches!(
        n,
        "Camouflage"
            | "Melee"
            | "Savage Beating"
            | "Gideon's Defeat"
            | "Slingbow Trap"
            | "Surge of Righteousness"
            | "Searing Light"
    ) {
        to(g, |g| {
            matches!(g.pending(), Decision::DeclareBlockers { .. })
        });
        let mut blocks = if matches!(
            n,
            "Curtain of Light"
                | "Dazzling Beauty"
                | "Mirror Strike"
                | "Reciprocate"
                | "Jabari's Influence"
        ) {
            vec![]
        } else {
            vec![(wall, atk)]
        };
        if n == "Dissension in the Ranks" {
            blocks.push((find(g, victim, "Memnite"), atk));
        }
        send(g, Action::DeclareBlockers { blocks });
        if matches!(
            n,
            "Jabari's Influence" | "Glyph of Reincarnation" | "Reciprocate"
        ) {
            to(g, |g| g.step == mtg_engine::Step::Main2);
        }
    }
    to(g, |g| g.pending().player() == Some(A));
}
fn check(db: &mut CardDb, n: &str, seats: usize, row: &mut Value) {
    let attack = matches!(
        n,
        "Camouflage" | "Melee" | "Savage Beating" | "Duelist's Flame" | "False Orders"
    );
    let defend = matches!(
        n,
        "Curtain of Light"
            | "Dazzling Beauty"
            | "Dissension in the Ranks"
            | "Gideon's Defeat"
            | "Glyph of Delusion"
            | "Glyph of Destruction"
            | "Glyph of Reincarnation"
            | "Jabari's Influence"
            | "Mirror Strike"
            | "Reciprocate"
            | "Searing Light"
            | "Slingbow Trap"
            | "Surge of Righteousness"
            | "Time to Reflect"
            | "You Cannot Pass!"
    );
    let response = matches!(
        n,
        "Avoid Fate"
            | "Confound"
            | "Guttural Response"
            | "Hindering Light"
            | "Hisoka's Defiance"
            | "Intervene"
            | "Keep Safe"
            | "Laquatus's Disdain"
            | "Not of This World"
            | "Psychic Rebuttal"
            | "Rebuff the Wicked"
            | "Rust"
            | "Second Guess"
            | "Sideswipe"
            | "Teferi's Response"
            | "Turn Aside"
    );
    let active = if defend || response || n == "Festival" {
        B
    } else {
        A
    };
    let phase = match n {
        "Festival" => "upkeep",
        "Necrologia" => "end",
        _ => "main1",
    };
    let mut ours = vec!["Forest", "Grizzly Bears", "Memnite"];
    let mut foe = vec!["Island", "Grizzly Bears", "Memnite"];
    if attack || defend {
        for f in [&mut ours, &mut foe] {
            f.extend([
                "Wind Drake",
                "Wall of Wood",
                "Isamaru, Hound of Konda",
                "Raging Goblin",
                "Walking Corpse",
            ]);
        }
    }
    match n {
        "Avenging Arrow" | "Executioner's Swing" | "Treacherous Greed" => {
            ours.push("Prodigal Sorcerer")
        }
        "Garruk the Slayer" => ours.push(n),
        "Ass Whuppin'" => foe.push("Joyride Rigger"),
        "Radiant Purge" | "Psychotic Fury" | "Brace for Impact" => foe.push("Watchwolf"),
        "Blizzard" | "On Thin Ice" => ours.push("Snow-Covered Forest"),
        "Trip Wire" => foe.push("Wu Scout"),
        "Blazing Hope" => foe.push("Gigantosaurus"),
        "Backslide" | "Break Open" => foe.push("Willbender"),
        "Feast of Blood" | "New Blood" => ours.extend(["Vampire Lacerator", "Child of Night"]),
        "Champion of the Clachan"
        | "Champion of the Path"
        | "Champion of the Weird"
        | "Champions of the Shoal"
        | "Fodder Launch"
        | "Goblin Grenade"
        | "Fire Giant's Fury"
        | "Giant's Grasp"
        | "Time Lord Regeneration" => ours.push("Universal Automaton"),
        "Elspeth's Talent" | "Liliana's Talent" | "Vivien's Talent" | "Teferi's Talent"
        | "Rowan's Talent" => ours.push("Jace Beleren"),
        "Confront the Past" => foe.push("Jace Beleren"),
        "Rend Spirit" => foe.push("Will-o'-the-Wisp"),
        "Gaze of Justice" => ours.extend(["Savannah Lions", "Savannah Lions", "Savannah Lions"]),
        "Crumble to Dust"
        | "Lava Blister"
        | "Sowing Salt"
        | "Uncontrolled Infestation"
        | "Volcanic Offering" => foe.push("Command Tower"),
        "Savage Order" => ours.push("Gigantosaurus"),
        "Rust" => foe.push("Jayemdae Tome"),
        "Crushing Pain" | "Fatal Blow" | "Mirrodin Avenged" | "You Are Already Dead" => {
            foe.push("Serra Angel")
        }
        "Regicide" => foe.push("Savannah Lions"),
        "Imperiosaur" => ours.extend(["Forest"; 6]),
        "Myr Superion" => ours.extend(["Llanowar Elves", "Llanowar Elves"]),
        "Asmoranomardicadaistinaculdacar" => ours.push("Wild Mongrel"),
        "Goryo's Vengeance" => (),
        _ => ours.push("Isamaru, Hound of Konda"),
    }
    let mut me = json!({"life":if n=="Blazing Hope"{4}else{28},"library":["Wind Drake","Forest","Island","Plains","Swamp","Air Elemental","Grizzly Bears","Island","Island","Island","Island","Island","Island","Island","Island","Island","Island","Island","Island","Island","Island","Island","Island","Island"],"hand":[n,"Forest"],"battlefield":ours,"graveyard":["Raging Goblin","Watchwolf","Isamaru, Hound of Konda","Spider-Man, Web-Slinger","Pacifism"],"exile":["Think Twice"]});
    let enemy = json!({"life":30,"library":["Grizzly Bears","Forest","Island","Swamp","Forest","Plains","Wind Drake","Mountain","Forest","Island","Forest","Plains","Mountain","Forest","Island","Island","Island","Island","Island","Island","Island"],"hand":["Forest"],"battlefield":foe,"graveyard":["Think Twice"],"exile":["Forest"]});
    if n == "Garruk the Slayer" {
        me["hand"] = json!([])
    }
    if n == "Haakon, Stromgald Scourge" {
        me["hand"] = json!([]);
        me["graveyard"] = json!([n])
    }
    if n == "Savage Order" {
        me["library"][0] = json!("Gigantosaurus");
    }
    let mut players = vec![me, enemy];
    for _ in 2..seats {
        players.push(json!({"library":vec!["Plains";20]}))
    }
    let sc: scenario::Scenario = serde_json::from_value(
        json!({"name":n,"players":players,"start":{"turn":37,"active":active.0,"phase":phase}}),
    )
    .unwrap();
    let mut g = scenario::build(db, &sc).unwrap();
    let id = match n {
        "Haakon, Stromgald Scourge" => g.player(A).graveyard[0],
        "Garruk the Slayer" => find(&g, A, n),
        _ => g.player(A).hand[0],
    };
    g.track.turns_taken.insert(A, 9);
    assert_eq!(g.obj(id).card.name, n);
    if practice::needs_card_library(n) {
        static LIB: std::sync::OnceLock<Arc<mtg_engine::db::CardLibrary>> =
            std::sync::OnceLock::new();
        g.set_card_library(
            LIB.get_or_init(|| {
                Arc::new(mtg_engine::db::CardLibrary::new(practice::catalog_db(&[])))
            })
            .clone(),
        );
    }
    if attack || defend {
        combat(&mut g, active, n);
    }
    if response || n == "Festival" {
        mana(&mut g, B);
    }
    if !matches!(n, "Imperiosaur" | "Myr Superion") {
        mana(&mut g, A)
    }
    let own = find(&g, A, "Grizzly Bears");
    let opp = find(&g, B, "Grizzly Bears");
    use Target::{Object as O, Player as P};
    row["stage"] = json!("prepare");
    match n {
        "Ass Whuppin'" => {
            let target = g.create_card(
                B,
                practice::table_live::physical(db, "UST/114", "Joyride Rigger").unwrap(),
                Zone::Battlefield,
            );
            assert_eq!(g.obj(target).controller, B);
            g.refresh();
        }
        "Darkpact" => {
            g.enable_virtual_ante();
            g.start_virtual_ante();
            assert_eq!(g.virtual_ante().len(), seats);
        }
        "Regicide" => {
            use mtg_engine::mana::Color::*;
            g.set_deck_note(
                A,
                n,
                mtg_engine::deck_notes::DeckNote {
                    colors: vec![W, B, G],
                    ..Default::default()
                },
            );
        }
        "Confound" | "Avoid Fate" | "Hindering Light" | "Intervene" | "Keep Safe"
        | "Not of This World" | "Rebuff the Wicked" | "Turn Aside" => {
            cast(&mut g, db, "Shock", vec![O(own)])
        }
        "Guttural Response" => cast(&mut g, db, "Opt", vec![]),
        "Psychic Rebuttal" => cast(&mut g, db, "Shock", vec![P(A)]),
        "Hisoka's Defiance" | "Sideswipe" => cast(&mut g, db, "Glacial Ray", vec![O(own)]),
        "Laquatus's Disdain" => {
            let grave = g.player(B).graveyard[0];
            let a = g
                .legal_actions_of_card(B, grave)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            send(&mut g, a);
        }
        "Rust" => {
            let src = find(&g, B, "Jayemdae Tome");
            let a = g
                .legal_actions_of_card(B, src)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            send(&mut g, a);
        }
        "Teferi's Response" => {
            let land = find(&g, A, "Forest");
            cast(&mut g, db, "Stone Rain", vec![O(land)])
        }
        "Second Guess" => {
            cast(&mut g, db, "Memnite", vec![]);
            resolve(&mut g, false);
            cast(&mut g, db, "Memnite", vec![]);
        }
        "Cradle to Grave" | "Double Major" => cast(&mut g, db, "Memnite", vec![]),
        "Backslide" => (),
        "Break Open" => {
            let t = find(&g, B, "Willbender");
            cast(&mut g, db, "Backslide", vec![O(t)]);
        }
        "Cut the Earthly Bond"
        | "Daybreak Coronet"
        | "Feast of Dreams"
        | "Venomous Vines"
        | "Aura Finesse"
        | "Aura Graft"
        | "Enchantment Alteration" => cast(&mut g, db, "Pacifism", vec![O(opp)]),
        "Mutant's Prey" | "Lion Umbra" => cast(&mut g, db, "Battlegrowth", vec![O(own)]),
        "Grim Return" | "Grim Wanderer" | "Reenact the Crime" => {
            cast(&mut g, db, "Shock", vec![O(opp)])
        }
        "Crushing Pain" | "Fatal Blow" | "Mirrodin Avenged" | "You Are Already Dead" => {
            let t = find(&g, B, "Serra Angel");
            cast(&mut g, db, "Shock", vec![O(t)])
        }
        "For the Common Good" => cast(&mut g, db, "Dragon Fodder", vec![]),
        "Suffocation" => cast(&mut g, db, "Shock", vec![P(A)]),
        "Needle Drop" | "Rakdos, Lord of Riots" => cast(&mut g, db, "Shock", vec![P(B)]),
        "Illusory Angel" | "Hewed Stone Retainers" | "Skyshroud Condor" | "Talara's Battalion" => {
            cast(&mut g, db, "Llanowar Elves", vec![])
        }
        "Asmoranomardicadaistinaculdacar" => {
            let src = find(&g, A, "Wild Mongrel");
            let a = g
                .legal_actions_of_card(A, src)
                .into_iter()
                .find(|a| {
                    matches!(a, Action::Activate { .. })
                        && !format!("{a:?}").contains(&format!("{id:?}"))
                })
                .unwrap();
            send(&mut g, a);
        }
        _ => (),
    }
    if !response && n != "Double Major" {
        resolve(&mut g, false)
    }
    if response || n == "Festival" {
        to(&mut g, |g| g.pending().player() == Some(A));
    }
    if matches!(
        n,
        "Avenging Arrow" | "Executioner's Swing" | "Treacherous Greed"
    ) {
        let src = find(&g, A, "Prodigal Sorcerer");
        let bolt = g
            .legal_actions_of_card(A, src)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        send(&mut g, bolt);
        resolve(&mut g, false);
    }
    row["stage"] = json!("legal");
    assert_eq!(g.pending().player(), Some(A));
    let host = if n == "Evermind" {
        let r = g.create_card(A, db.get("Desperate Ritual").unwrap(), Zone::Hand);
        g.refresh();
        r
    } else {
        id
    };
    let initial = g.obj(id).zone;
    let actions = g.legal_actions_of_card(A, host);
    let action = if n == "Jaya's Immolating Inferno" {
        let mut a = Action::cast(id, vec![P(B)]);
        if let Action::Cast { choices, .. } = &mut a {
            choices.x = 2
        }
        a
    } else if n == "Yawgmoth's Vile Offering" {
        let mut a = Action::cast(id, vec![]);
        if let Action::Cast { choices, .. } = &mut a {
            choices.targets = vec![vec![O(g.player(A).graveyard[0])], vec![O(opp)]]
        }
        a
    } else if n == "False Orders" {
        Action::cast(id, vec![O(find(&g, B, "Wall of Wood"))])
    } else if n == "New Blood" {
        actions
            .into_iter()
            .find(|a| {
                matches!(a,Action::Cast{choices,..} if choices.targets==vec![vec![O(opp)]])
                    && g.check_action(A, a).is_ok()
            })
            .unwrap()
    } else if n == "Necrologia" {
        let mut a = Action::cast(id, vec![]);
        if let Action::Cast { choices, .. } = &mut a {
            choices.x = 2
        };
        a
    } else if n == "Evermind" {
        let mut a = Action::cast(host, vec![]);
        if let Action::Cast { choices, .. } = &mut a {
            choices.splice.push(id)
        }
        a
    } else {
        actions
            .into_iter()
            .find(|a| {
                matches!(a, Action::Cast { .. } | Action::Activate { .. })
                    && g.check_action(A, a).is_ok()
            })
            .expect("no legal spell or activation")
    };
    row["action"] = json!(format!("{action:?}").chars().take(160).collect::<String>());
    row["stage"] = json!("menu");
    let (via_menu, path) = routes::play(&g, host, id, matches!(action, Action::Cast { .. }));
    row["path"] = json!(path);
    let mut branch = g.clone();
    send(&mut branch, via_menu);
    resolve(&mut branch, true);
    row["visible"] = json!(true);
    row["stage"] = json!("submit");
    let is_cast = matches!(action, Action::Cast { .. });
    let hand_len = g.player(A).hand.len();
    let before = g.battlefield.len();
    send(&mut g, action);
    row["stage"] = json!("resolve");
    if n == "False Orders" {
        effects::reblock(&mut g);
    }
    resolve(&mut g, true);
    if !is_cast && n != "Garruk the Slayer" {
        let ex = g.obj(id).moved_to.expect("suspended card did not move");
        assert_eq!(g.obj(ex).zone, Zone::Exile);
        row["stage"] = json!("suspend");
        for _ in 0..1250 {
            if g.obj(ex).moved_to.is_some() {
                break;
            }
            if g.cast_window().is_some() {
                let p = g.pending().player().unwrap();
                practice::menu(&g, &Selection::default(), false).unwrap();
                let a = g
                    .legal_actions_of_card(p, ex)
                    .into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }))
                    .unwrap();
                send(&mut g, a);
            } else {
                let a = scenario::default_answer(&g).unwrap().1;
                send(&mut g, a);
            }
        }
        assert!(g.obj(ex).moved_to.is_some(), "suspend never cast");
        if n == "Hypergenesis" {
            effects::hypergenesis(&g);
        }
        resolve(&mut g, true);
    }
    row["stage"] = json!("verify");
    if n == "Garruk the Slayer" {
        assert_eq!(before + 1, g.battlefield.len())
    } else if n == "Evermind" {
        assert!(g.player(A).hand.contains(&id));
        assert_eq!(hand_len, g.player(A).hand.len())
    } else {
        assert!(g.obj(id).moved_to.is_some(), "source did not move");
    }
    let mut curr = id;
    let mut path = vec![format!("{initial:?}")];
    while let Some(next) = g.obj(curr).moved_to {
        curr = next;
        path.push(format!("{:?}", g.obj(curr).zone));
        assert!(path.len() < 20);
    }
    row["zones"] = json!(path);
    assert!(g.game_over.is_none(), "unexpected game end");
    effects::verify(&g, n, db);
    if n == "Aura Graft" {
        effects::aura_edges(db, seats);
    }
    row["stage"] = json!("done");
    row["status"] = json!("pass");
}
pub(crate) fn run(filter: &str, mut record: impl FnMut(&Value)) -> usize {
    let mut db = practice::catalog_db(&[]);
    let mut fail = 0;
    let mut count = 0;

    for n in include_str!("../conditional_cards.txt")
        .lines()
        .filter(|n| filter.is_empty() || filter.split('|').any(|s| n.contains(s)))
    {
        for seats in [2, 4] {
            let mut row = json!({"name":n,"seats":seats,"stage":"init","status":"error"});
            if let Err(e) = catch_unwind(AssertUnwindSafe(|| check(&mut db, n, seats, &mut row))) {
                row["error"] = json!(e
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| e.downcast_ref::<&str>().copied())
                    .unwrap_or("unknown panic")
                    .chars()
                    .take(300)
                    .collect::<String>());
                fail += 1;
            }
            record(&row);
            count += 1;
        }
    }
    assert!(count > 0);
    if filter.is_empty() {
        assert_eq!(count, 290);
    }
    fail
}

#[test]
fn conditional_cards_both_table_sizes() {
    let names = include_str!("../conditional_cards.txt")
        .lines()
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(names.len(), 145);
    let failures = run("", |row| {
        if row["status"] != "pass" {
            eprintln!("{row}")
        }
    });
    assert_eq!(failures, 0, "some scenario(s) failed");
}

// These boards intentionally contain conflicting choices. They remain useful
// even for cards whose original one-card profiles pass in isolation.
#[cfg_attr(test, test)]
pub(crate) fn choice_regressions_both_table_sizes() {
    let mut db = practice::catalog_db(&[]);
    for seats in [2, 4] {
        for (n, expected) in [
            ("Aggressive Biomancy", "InputSelectTargets"),
            ("Desert Cenote", "dialog"),
            ("Dune Mover", "InputSelectCardsFromList"),
            ("Ecological Appreciation", "InputSelectCardsFromList"),
            ("Fossil Find", "OrderCards"),
            ("Happy Hogan, Bodyguard", "dialog"),
            ("Power of Persuasion", "dialog"),
            ("Seasons Past", "InputSelectCardsFromList"),
            ("Shrieking Drake", "InputSelectCardsFromList"),
            ("Spectral Adversary", "dialog"),
            ("Whitemane Lion", "InputSelectCardsFromList"),
        ] {
            let mut players = vec![
                json!({"life":35,"hand":[n,"Island","Runeclaw Bear"],
                    "battlefield":["Forest","Swamp","Memnite","Grizzly Bears","Glorious Anthem"],
                    "graveyard":["Forest","Shock","Runeclaw Bear","Memnite","Mountain"],
                    "library":["Shock","Forest","Plains","Runeclaw Bear","Wind Drake","Swamp","Island","Forest","Mountain","Memnite"]}),
                json!({"life":30,"hand":["Forest","Runeclaw Bear"],
                    "battlefield":["Island","Grizzly Bears","Memnite","Glorious Anthem"],
                    "graveyard":["Island","Grizzly Bears","Shock"],
                    "library":["Runeclaw Bear","Forest","Mountain","Swamp","Island","Island"]}),
            ];
            for _ in 2..seats {
                let mut other = players[1].clone();
                other["battlefield"] = json!(["Mountain", "Memnite"]);
                players.push(other);
            }
            let sc = serde_json::from_value(json!({"name":n,"players":players,
                "start":{"turn":5,"active":0,"phase":"main1"}}))
            .unwrap();
            let mut g = scenario::build(&mut db, &sc).unwrap();
            mana(&mut g, A);
            let source = g.player(A).hand[0];
            let a = g
                .legal_actions_of_card(A, source)
                .into_iter()
                .find(|a| {
                    matches!(a, Action::Cast { .. } | Action::PlayLand { .. })
                        && g.check_action(A, a).is_ok()
                })
                .unwrap_or_else(|| panic!("no play for {n}"));
            send(&mut g, a);
            let mut seen = false;
            for _ in 0..220 {
                if idle(&g) {
                    break;
                }
                let decision = g.pending();
                let who = decision.player().unwrap();
                let a = if matches!(decision, Decision::Priority { .. }) {
                    Action::Pass
                } else {
                    let menu = practice::menu(&g, &Selection::default(), false)
                        .unwrap_or_else(|e| panic!("{n} in {seats} seats: {e}"));
                    assert!(!menu.choices.is_empty(), "{n} had no menu choices");
                    seen |= menu.kind == expected;
                    practice::bot(&g, who)
                };
                payment::submit(&mut g, who, a)
                    .unwrap_or_else(|e| panic!("{n} in {seats} seats: {e:?}"));
            }
            assert!(
                seen && idle(&g) && g.game_over.is_none(),
                "{n}: missing {expected} or stalled on {:?}",
                g.pending()
            );
        }
    }
}
