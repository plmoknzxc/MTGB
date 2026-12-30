use crate::aurora_scope;
#[path = "support/boost207.rs"]
mod boost207;
#[path = "support/sticker211.rs"]
mod sticker211;
#[path="support/quantity.rs"]
mod quantity;
mod support;
#[path="support/supplement_scope.rs"]
mod supplement_scope;
#[path="support/orbit_conditional.rs"]
mod orbit_conditional;
#[path="support/solar_conditional.rs"] mod solar_conditional;
#[path="support/conditional197.rs"]
mod conditional197;
#[path="support/conditional198.rs"]
mod conditional198;
#[path="support/scenarios171.rs"]
mod scenarios171;
#[path="support/static_scope.rs"]
mod static_scope;
#[path="support/conditional190.rs"]
mod conditional190;
#[path="support/conditional191.rs"]
mod conditional191;
#[path="support/conditional191static.rs"]
mod conditional191static;
#[path="support/conditional193.rs"]
mod conditional193;
#[path="support/conditional194.rs"]
mod conditional194;
#[path="support/conditional196.rs"]
mod conditional196;
#[path="support/conditional195.rs"]
mod conditional195;
use mtg_engine::{scenario, Action, Choices, Decision, Game, PlayerId, Target};
use mtgb_sa::{catalog_db, Printing, CARDS};
use serde_json::json;
const A: PlayerId = PlayerId(0);

fn resolve(g: &mut Game) {
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!("{:?}", g.pending())
        };
        g.submit(player, Action::Pass).unwrap();
    }
    assert!(g.stack.is_empty());
}

// Derive the expectation from the printed sentence, not the engine selectors.
fn check(g: &Game, p: &Printing, active: bool, external: (i32, i32)) {
    check_bonuses(g, p, &[active], external);
}

fn check_bonuses(g: &Game, p: &Printing, active: &[bool], external: (i32, i32)) {
    let id = *g
        .battlefield
        .iter()
        .find(|&&x| g.obj(x).card.name == p.name)
        .unwrap();
    let view = g.card_view(id);
    let (power, toughness) = p.script.lines().nth(3).unwrap()[3..]
        .split_once('/')
        .unwrap();
    let oracle = p
        .face_script(false)
        .split_once("Oracle:")
        .unwrap()
        .1
        .trim()
        .to_lowercase();
    let mut expected: Vec<_> = p
        .script
        .lines()
        .filter_map(|line| line.strip_prefix("K:"))
        .map(|k| k.to_lowercase().replace(' ', ""))
        .collect();
    let (mut dp, mut dt) = external;
    for (line, on) in oracle.rsplit("\\n").filter(|l| !matches!(p.name,"Fireblade Charger"|"Mind Drill Assailant") || l.contains("as long as ")).filter(|l| !matches!(p.name, "Arctic Aven" | "Harbor Bandit" | "Flinthoof Boar" | "Sunblade Elf" | "Nightfire Giant") || !l.starts_with('{')).zip(active.iter().rev()) {
        if !on {
            continue;
        }
        let sentence = line.split('(').next().unwrap().trim();
        if let Some((_, rest)) = sentence.split_once("gets +") {
            let (a, b) = rest
                .split(|c: char| c.is_whitespace() || c == '.')
                .next()
                .unwrap()
                .split_once("/+")
                .unwrap();
            dp += a.parse::<i32>().unwrap();
            dt += b.parse::<i32>().unwrap();
        }
        // "an opponent has eight ... " is a condition, not a granted keyword.
        let effect = sentence.split(" as long as an opponent has ").next().unwrap();
        if let Some((_, keywords)) = effect.split_once("has ") {
            let words = keywords
                .split(" as long as ")
                .next()
                .unwrap()
                .trim_end_matches('.');
            expected.extend(
                words
                    .replace(", and ", ", ")
                    .replace(" and ", ", ")
                    .split(", ")
                    .map(|s| s.replace(' ', "")),
            );
        }
    }
    assert_eq!(
        (view.power, view.toughness),
        (
            Some(power.parse::<i32>().unwrap() + dp),
            Some(toughness.parse::<i32>().unwrap() + dt)
        ),
        "{} active={active:?}",
        p.name
    );
    let mut actual: Vec<_> = view
        .keywords
        .iter()
        .map(|k| format!("{k:?}").to_lowercase())
        .collect();
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected, "{} active={active:?}", p.name);
}

fn turns(db: &mut mtg_engine::CardDb, p: &Printing, own: bool) {
    let fixture = serde_json::from_value(json!({"name":p.name,"players":[
        {"battlefield":[p.name],"library":["Forest","Forest"]},
        {"library":["Island","Island"]}],"start":{"turn":2,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(db, &fixture).unwrap();
    let mut observed = [false; 3];
    for _ in 0..180 {
        if g.step == mtg_engine::Step::Main1 {
            check(&g, p, (g.active == A) == own, (0, 0));
            observed[(g.turn - 2) as usize] = true;
            if g.turn == 4 {
                break;
            }
        }
        let (player, action) = scenario::default_answer(&g).unwrap();
        g.submit(player, action).unwrap();
    }
    assert_eq!(observed, [true; 3], "{}", p.name);
}

fn state_change(db: &mut mtg_engine::CardDb, p: &Printing, clause: &str) {
    let (source, change, offset) = match clause {
        "this creature is equipped" | "it's equipped" => ("Bonesplitter", "Trial Return", (2, 0)),
        "this creature is enchanted" | "it's enchanted" => {
            ("Holy Strength", "Trial Return", (1, 2))
        }
        "it has a +1/+1 counter on it" | "this creature has a +1/+1 counter on it" => {
            ("Battlegrowth", "Trial Minus", (1, 1))
        }
        _ => unreachable!("{clause}"),
    };
    let mut field = vec![p.name, "Forest", "Plains", "Plains", "Ornithopter"];
    let mut hand = vec![change];
    if source == "Bonesplitter" {
        field.push(source)
    } else {
        hand.insert(0, source)
    }
    let fixture = serde_json::from_value(json!({"name":p.name,"players":[
        {"battlefield":field,"hand":hand,"library":["Forest"]},
        {"library":["Island"]}],"start":{"turn":3,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(db, &fixture).unwrap();
    let find = |g: &Game, name: &str| {
        *g.battlefield
            .iter()
            .find(|&&x| g.obj(x).card.name == name)
            .unwrap()
    };
    let host = find(&g, p.name);
    let equip = |g: &Game, id| {
        g.legal_actions_of_card(A,find(g,source)).into_iter()
        .find(|a|matches!(a, Action::Activate{choices,..} if choices.targets.iter().flatten().copied().eq([Target::Object(id)]))).unwrap()
    };
    check(&g, p, false, (0, 0));
    let action = if source == "Bonesplitter" {
        equip(&g, host)
    } else {
        Action::cast(g.player(A).hand[0], vec![Target::Object(host)])
    };
    g.submit(A, action).unwrap();
    check(&g, p, false, (0, 0));
    resolve(&mut g);
    check(&g, p, true, offset);
    if source == "Bonesplitter" {
        let mut moved = g.clone();
        moved.submit(A, equip(&g, find(&g, "Ornithopter"))).unwrap();
        resolve(&mut moved);
        check(&moved, p, false, (0, 0));
    }
    let target = if change == "Trial Minus" {
        host
    } else {
        find(&g, source)
    };
    g.submit(
        A,
        Action::cast(g.player(A).hand[0], vec![Target::Object(target)]),
    )
    .unwrap();
    check(&g, p, true, offset);
    resolve(&mut g);
    check(&g, p, false, (0, 0));
}

fn support_card(noun: &str) -> (String, usize) {
    let (stem, count) = match noun {
        "two or more artifacts" => ("Trial Relic", 2),
        "three or more artifacts" => ("Trial Relic", 3),
        "seven or more lands" => ("Forest", 7),
        "eight or more lands" => ("Forest", 8),
        "ten or more lands" => ("Forest", 10),
        "artifact" => ("Trial Relic", 1),
        "enchantment" => ("Trial Shrine", 1),
        "artifact creature" => ("Ornithopter", 1),
        "nonbasic land" => ("Tundra", 1),
        "snow land" => ("Snow-Covered Forest", 1),
        "Gate" => ("Trial Gate", 1),
        "Island" | "Swamp" | "Mountain" | "Plains" | "Forest" => (noun, 1),
        _ => {
            return (
                format!("Trial {}", noun.split_whitespace().next().unwrap()),
                1,
            )
        }
    };
    (stem.to_string(), count)
}

fn paired(db: &mut mtg_engine::CardDb, p: &Printing, printed: &str) {
    let support: Vec<_> = printed
        .split("\\n")
        .filter_map(|line| {
            let noun = line
                .split_once("as long as you control ")?
                .1
                .split_once('.')?
                .0;
            Some(support_card(noun.split_once(' ').unwrap().1).0)
        })
        .collect();
    assert_eq!(support.len(), 2, "{}", p.name);
    assert_ne!(support[0], support[1]);
    // Both uses of Trial Return resolve separately, in either order. The
    // opponent keeps both permanent types throughout all three states.
    for order in [[0, 1], [1, 0]] {
        let state=serde_json::from_value(json!({"name":p.name,"players":[
            {"battlefield":[p.name,support[0],support[1]],"hand":["Trial Return","Trial Return"],"library":["Forest"]},
            {"battlefield":support,"library":["Island"]}],
            "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(db, &state).unwrap();
        let mut active = [true, true];
        check_bonuses(&g, p, &active, (0, 0));
        for index in order {
            let target = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).controller == A && g.obj(id).card.name == support[index])
                .unwrap();
            let spell = *g
                .player(A)
                .hand
                .iter()
                .find(|&&id| g.obj(id).card.name == "Trial Return")
                .unwrap();
            g.submit(A, Action::cast(spell, vec![Target::Object(target)]))
                .unwrap();
            check_bonuses(&g, p, &active, (0, 0));
            resolve(&mut g);
            active[index] = false;
            check_bonuses(&g, p, &active, (0, 0));
        }
    }
}

// Cross the predicate boundary on the board, independently of the cast fixture.
// Put matching permanents on the opposite side to check ownership filters.
// Conditions that depend on more than a single printed noun. Use physical
// object IDs across turns and bracket each threshold independently.
fn lunar_condition(db: &mut mtg_engine::CardDb, p: &Printing) -> bool {
    use mtg_engine::{
        card::{CounterKind, Keyword::*},
        Step,
    };
    const B: PlayerId = PlayerId(1);
    fn advance(g: &mut Game, ready: impl Fn(&Game) -> bool) {
        for _ in 0..180 {
            if ready(g) {
                return;
            }
            let (who, a) = scenario::default_answer(g).unwrap();
            g.submit(who, a).unwrap();
        }
        panic!("unresolved {:?}", g.pending())
    }
    fn settled(g: &Game) -> bool {
        g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. })
    }
    let n = p.name;
    let mut make = |own: Vec<&str>,
                    opp: Vec<&str>,
                    hand: Vec<&str>,
                    yard: Vec<&str>,
                    other: Vec<&str>,
                    opp_hand: Vec<&str>| {
        let state = json!({"name":n,"players":[{"battlefield":own,"hand":hand,"graveyard":yard,"library":vec!["Forest";12]},
            {"battlefield":opp,"hand":opp_hand,"graveyard":other,"library":vec!["Island";12]}],"start":{"turn":3,"active":0,"phase":"main1"}});
        scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap()
    };
    match n {
        "Blanka, Ferocious Friend" => {
            let mut g = make(vec![n], vec![], vec!["Trial Draw"; 4], vec![], vec![], vec![]);
            let id = g.battlefield[0];
            assert!(g.has_keyword(id, &Haste));
            assert!(!g.has_keyword(id, &Trample));
            for count in 1..=4 {
                g.submit(A, Action::cast(g.player(A).hand[0], vec![])).unwrap();
                // Count casts, including the spell still on the stack.
                assert_eq!(g.has_keyword(id, &Trample), count >= 3);
                resolve(&mut g);
                assert_eq!(g.has_keyword(id, &Trample), count >= 3);
                assert_eq!(g.card_view(id).power, Some(5));
            }
            advance(&mut g, |g| g.active == B && g.step == Step::Main1);
            assert!(!g.has_keyword(id, &Trample));
        }
        "Bolshack Dragon" | "Dhalsim, Pliable Pacifist" | "Ratonhnhaké:ton" => {
            let mut g = make(vec![n], vec!["Memnite"], vec![],
                vec!["Shock", "Shock", "Forest"], vec!["Shock"], vec![]);
            let id = g.battlefield[0];
            let dragon = n == "Bolshack Dragon";
            let assassin = n == "Ratonhnhaké:ton";
            let base = g.card_view(id).power.unwrap();
            assert_eq!(g.has_keyword(id, &Hexproof), !dragon);
            if dragon {
                assert_eq!(base, 6);
                assert!(g.has_keyword(id, &DoubleStrike));
            }
            advance(&mut g, |g| matches!(g.pending(), Decision::DeclareAttackers { .. }));
            g.submit(A, Action::DeclareAttackers { attackers: vec![(id, Target::Player(B))] }).unwrap();
            advance(&mut g, |g| g.step == Step::DeclareAttackers && settled(g));
            assert_eq!(g.card_view(id).power, Some(base + if dragon { 2 } else { 0 }));
            assert_eq!(g.has_keyword(id, &Hexproof), assassin);
            if assassin {
                // Without a legal blocker the engine advances straight to priority.
                assert!(!g.can_block(g.battlefield[1], id));
            } else {
                advance(&mut g, |g| matches!(g.pending(), Decision::DeclareBlockers { .. }));
                g.submit(B, Action::DeclareBlockers { blocks: vec![] }).unwrap();
            }
            advance(&mut g, |g| g.step == Step::Main2);
            assert_eq!(g.player(B).life, 20 - if dragon { 16 } else { base });
            assert_eq!(g.card_view(id).power, Some(base));
            assert_eq!(g.has_keyword(id, &Hexproof), n == "Dhalsim, Pliable Pacifist");
        }
        "Forge, Neverwinter Charlatan" => {
            for count in 0..=3 {
                let mut own = vec![n, "Trial Relic"];
                own.extend(vec!["Trial Treasure"; count]);
                let g = make(own, vec!["Trial Treasure"], vec![], vec![], vec![], vec![]);
                let v = g.card_view(g.battlefield[0]);
                assert_eq!((v.power, v.toughness), (Some(2 + 2 * count as i32), Some(4)));
                assert!(v.keywords.contains(&Menace));
            }
        }
        "Michonne, Ruthless Survivor" => {
            let mut g = make(vec![n, "Bonesplitter", "Forest", "Forest", "Memnite"],
                vec!["Runeclaw Bear"], vec![], vec![], vec![], vec![]);
            let (host, gear, other) = (g.battlefield[0], g.battlefield[1], g.battlefield[4]);
            assert!(!g.has_keyword(host, &MustBeBlocked));
            for target in [host, other] {
                let equip = g.legal_actions_of_card(A, gear).into_iter().find(|a|
                    matches!(a, Action::Activate { choices, .. }
                        if choices.targets == vec![vec![Target::Object(target)]])).unwrap();
                g.submit(A, equip).unwrap();
                resolve(&mut g);
                assert_eq!(g.has_keyword(host, &MustBeBlocked), target == host);
                assert_eq!(g.card_view(host).power, Some(if target == host { 5 } else { 3 }));
            }
        }
        "Mind Flayer, the Shadow" => {
            use mtg_engine::card::CardType;
            let mut own = vec![n];
            own.extend(vec!["Mountain"; 9]);
            let mut g = make(own, vec!["Runeclaw Bear"; 3], vec!["Act of Treason"; 3],
                vec![], vec![], vec![]);
            let id = g.battlefield[0];
            let borrowed = g.battlefield[10..].to_vec();
            assert!(!g.characteristics(id).types.has(CardType::Creature));
            for (i, &bear) in borrowed.iter().enumerate() {
                g.submit(A, Action::cast(g.player(A).hand[0], vec![Target::Object(bear)])).unwrap();
                resolve(&mut g);
                assert_eq!((g.obj(bear).owner, g.obj(bear).controller), (B, A));
                assert_eq!(g.characteristics(id).types.has(CardType::Creature), i == 2);
            }
            assert_eq!(g.card_view(id).power, Some(9));
            advance(&mut g, |g| g.active == B && g.step == Step::Main1);
            assert!(borrowed.iter().all(|&bear| g.obj(bear).controller == B));
            assert!(!g.characteristics(id).types.has(CardType::Creature));
        }
        "Zangief, the Red Cyclone" => {
            let mut g = make(vec![n], vec![n], vec![], vec![], vec![], vec![]);
            for player in [A, B, A] {
                advance(&mut g, |g| g.active == player && g.step == Step::Main1);
                for &id in &g.battlefield {
                    assert_eq!(g.has_keyword(id, &Indestructible), g.obj(id).controller == player);
                }
            }
        }
        "Marang River Prowler" | "Oathsworn Vampire" => {
            // Enough mana throughout. The opponent's green permanent cannot enable the Prowler.
            let vampire = n == "Oathsworn Vampire";
            let conditions: &[(&str, bool)] = if vampire {
                &[("Revitalize", true)]
            } else {
                &[("Trial black", true), ("Trial green", true), ("Trial blue", false)]
            };
            for &(enabler, allowed) in conditions {
                let mut g = make(
                    vec!["Swamp", "Swamp", "Island", "Island", "Forest", "Plains"],
                    vec!["Trial green"], vec![enabler], vec![n], vec![], vec![],
                );
                let id = g.player(A).graveyard[0];
                let recast = |g: &Game| g.legal_actions_of_card(A, id).into_iter()
                    .find(|a| matches!(a, Action::Cast { .. }));
                assert!(recast(&g).is_none(), "{n}");
                g.submit(A, Action::cast(g.player(A).hand[0], vec![])).unwrap();
                advance(&mut g, settled);
                let action = recast(&g);
                assert_eq!(action.is_some(), allowed, "{n}: {enabler}");
                if let Some(action) = action {
                    g.submit(A, action).unwrap();
                    advance(&mut g, settled);
                    let entered = *g.battlefield.iter().find(|&&o| g.obj(o).card.name == n).unwrap();
                    assert_eq!(g.obj(entered).tapped, vampire);
                    assert!(!g.player(A).graveyard.contains(&id));
                }
            }
        }
        "Ghostfire" => {
            let mut g = make(vec!["Mountain"; 3], vec![], vec![n], vec![], vec![], vec![]);
            let id = g.player(A).hand[0];
            assert!(g.characteristics(id).colors.is_empty());
            g.submit(A, Action::cast(id, vec![Target::Player(B)]))
                .unwrap();
            assert!(g
                .characteristics(g.obj(id).moved_to.unwrap())
                .colors
                .is_empty());
            resolve(&mut g);
            assert_eq!(g.player(B).life, 17);
        }
        "Slippery Scoundrel" | "Phoenix Fleet Airship" => {
            for on in [false, true] {
                let air = n == "Phoenix Fleet Airship";
                let mut own = vec![n];
                own.extend(vec![
                    if air { n } else { "Island" };
                    if air { 6 } else { 8 } + usize::from(on)
                ]);
                let g = make(own, vec!["Runeclaw Bear"], vec![], vec![], vec![], vec![]);
                let id = g.battlefield[0];
                if air {
                    assert_eq!(g.is_creature(id), on);
                } else {
                    assert_eq!(g.card_view(id).keywords.contains(&Hexproof), on);
                    assert_eq!(g.can_block(*g.battlefield.last().unwrap(), id), !on);
                }
            }
        }
        "Orochi Merge-Keeper" => {
            let mut g = make(
                vec![n, "Forest"],
                vec![],
                vec!["Battlegrowth", "Trial Minus"],
                vec![],
                vec![],
                vec![],
            );
            let id = g.battlefield[0];
            for i in 0..3 {
                for index in 0..=1 {
                    let mut h=g.clone();
                    let generated=h.submit(A,Action::ActivateMana{source:id,index,color:None});
                    assert_eq!(generated.is_ok(),index==0||i==1,"{i} {index} {generated:?}");
                    if generated.is_ok(){assert_eq!(h.player(A).pool.count(4),1+index as u32);}
                }
                if i < 2 {
                    g.submit(
                        A,
                        Action::cast(g.player(A).hand[0], vec![Target::Object(id)]),
                    )
                    .unwrap();
                    resolve(&mut g);
                }
            }
        }
        "Gastal Raider" | "Gastal Thrillseeker" | "Tsagan, Raider Warlord" | "Nesting Bot" => {
            let mut field = vec!["Mana Confluence"; 8];
            field.push("Runeclaw Bear");
            let mut g = make(
                field,
                vec![],
                vec![n, "Shock", "Shock", "Shock"],
                vec![],
                vec![],
                vec![],
            );
            g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                .unwrap();
            advance(&mut g, settled);
            let id = *g
                .battlefield
                .iter()
                .find(|&&i| g.obj(i).card.name == n)
                .unwrap();
            for speed in (if n == "Gastal Thrillseeker" { 2 } else { 1 })..=4 {
                assert_eq!(g.speed(A), speed);
                let v = g.card_view(id);
                let on = speed == 4;
                let d = i32::from(on);
                match n {
                    "Gastal Raider" => {
                        assert_eq!((v.power, v.toughness), (Some(2 + d), Some(1 + d)));
                        assert_eq!(v.keywords.contains(&Menace), on);
                    }
                    "Nesting Bot" => assert_eq!(v.power, Some(1 + d)),
                    "Gastal Thrillseeker" => {
                        assert_eq!(v.keywords.contains(&Haste), on);
                        assert_eq!(v.keywords.contains(&Deathtouch), on);
                    }
                    _ => {
                        assert_eq!(v.keywords.contains(&Deathtouch), on);
                        assert_eq!(
                            g.card_view(g.battlefield[8])
                                .keywords
                                .contains(&FirstStrike),
                            on
                        );
                    }
                }
                if on {
                    break;
                }
                let t = g.turn;
                advance(&mut g, |g| {
                    g.turn > t && g.active == A && g.step == Step::Main1 && settled(g)
                });
                let shock = *g
                    .player(A)
                    .hand
                    .iter()
                    .find(|&&id| g.obj(id).card.name == "Shock")
                    .unwrap();
                g.submit(A, Action::cast(shock, vec![Target::Player(B)]))
                    .unwrap();
                advance(&mut g, settled);
            }
        }
        "Extinguisher Battleship" | "Rescue Skiff" | "Infinite Guideline Station"
        | "Romulan Bird-of-Prey" | "Wedgelight Rammer"
        | "Larval Scoutlander"
        | "The Seriema"
        | "U.S.S. Enterprise-D, Galaxy-Class"
        | "Uthros Scanship"
        | "Warmaker Gunship" => {
            let threshold = match n {
                "Extinguisher Battleship" => 5,
                "Rescue Skiff" => 10,
                "Infinite Guideline Station" => 12,
                "Romulan Bird-of-Prey" => 8,
                "Wedgelight Rammer" => 9,
                "Warmaker Gunship" => 6,
                "Uthros Scanship" => 8,
                _ => 7,
            };
            let mut g = make(vec![n], vec![], vec![], vec![], vec![], vec![]);
            let id = g.battlefield[0];
            for count in [threshold - 1, threshold, threshold + 1, threshold - 1] {
                std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
                    .counters
                    .insert(CounterKind::parse("CHARGE"), count);
                g.refresh();
                assert_eq!(g.is_creature(id), count >= threshold);
                let v = g.card_view(id);
                assert_eq!(v.keywords.contains(&Flying), count >= threshold);
                match n {
                    "Extinguisher Battleship" => assert_eq!(v.keywords.contains(&Trample), count >= threshold),
                    "Wedgelight Rammer" => assert_eq!(v.keywords.contains(&FirstStrike), count >= threshold),
                    "Romulan Bird-of-Prey" => assert_eq!(v.keywords.contains(&Hexproof), count < threshold),
                    _ => {}
                }
                assert_eq!(
                    v.keywords.contains(&Vigilance),
                    n.starts_with("U.S.S.") && count >= threshold
                );
            }
        }
        "Null Group Biological Assets"
        | "Shocker, Unshakable"
        | "Snowmelt Stag"
        | "Spider-Girl, Legacy Hero"
        | "Sun-Spider, Nimble Webber" => {
            let mut g = make(vec![n], vec![], vec![], vec![], vec![], vec![]);
            let id = g.battlefield[0];
            for who in [A, B, A] {
                advance(&mut g, |g| {
                    g.active == who && g.step == Step::Main1 && settled(g)
                });
                let v = g.card_view(id);
                match n {
                    "Snowmelt Stag" => assert_eq!(
                        (v.power, v.toughness),
                        if who == A {
                            (Some(5), Some(2))
                        } else {
                            (Some(2), Some(5))
                        }
                    ),
                    "Spider-Girl, Legacy Hero" | "Sun-Spider, Nimble Webber" => {
                        assert_eq!(v.keywords.contains(&Flying), who == A)
                    }
                    _ => assert_eq!(v.keywords.contains(&FirstStrike), who == A),
                }
            }
        }
        "Eldrazi Aggressor"
        | "Guul Draz Specter"
        | "Flourishing Bloom-Kin"
        | "Tymaret, Chosen from Death"
        | "Tenured Concocter" => {
            for on in [false, true] {
                let mut own = vec![n, "Forest"];
                if on {
                    own.extend(["Forest", "Memnite", "Walking Corpse"]);
                }
                let opp_hand = if on { vec![] } else { vec!["Island"] };
                let mut g = make(
                    own,
                    vec!["Memnite", "Walking Corpse", "Forest"],
                    vec!["Trial Lesson", "Forest", "Forest"],
                    vec![],
                    vec![],
                    opp_hand,
                );
                let id = g.battlefield[0];
                if n == "Tenured Concocter" && on {
                    g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                        .unwrap();
                    resolve(&mut g);
                }
                let v = g.card_view(id);
                let d = i32::from(on);
                let (a, b) = match n {
                    "Eldrazi Aggressor" => {
                        assert_eq!(v.keywords.contains(&Haste), on);
                        (2, 3)
                    }
                    "Guul Draz Specter" => (2 + 3 * d, 2 + 3 * d),
                    "Flourishing Bloom-Kin" => (1 + d, 1 + d),
                    "Tenured Concocter" => (4 + 2 * d, 5),
                    _ => (2, 2 + d),
                };
                assert_eq!((v.power, v.toughness), (Some(a), Some(b)));
            }
        }
        "Jace's Phantasm"
        | "Tenured Oilcaster"
        | "Thieves' Guild Enforcer"
        | "Master's Councillors"
        | "Wayward Angel"
        | "Lhurgoyf"
        | "Kinetic Augur" => {
            for (ours, theirs) in [(0, 0), (6, 7), (7, 6), (8, 8), (9, 9), (10, 10)] {
                let own = vec![
                    if n == "Kinetic Augur" {
                        "Shock"
                    } else {
                        "Runeclaw Bear"
                    };
                    ours
                ];
                let enemy = vec!["Runeclaw Bear"; theirs];
                let g = make(vec![n], vec![], vec![], own, enemy, vec![]);
                let id = g.battlefield[0];
                let v = g.card_view(id);
                let d = i32::from(theirs >= 8);
                let z = i32::from(ours >= 7);
                let (a, b) = match n {
                    "Lhurgoyf" => ((ours + theirs) as i32, (ours + theirs + 1) as i32),
                    "Jace's Phantasm" => {
                        let a = 1 + 4 * i32::from(theirs >= 10);
                        (a, a)
                    }
                    "Kinetic Augur" => (ours as i32, 4),
                    "Master's Councillors" => (1 + 2 * (z + i32::from(theirs >= 7)), 3),
                    "Tenured Oilcaster" => (2 + 3 * d, 4),
                    "Thieves' Guild Enforcer" => {
                        assert_eq!(v.keywords.contains(&Deathtouch), d == 1);
                        (1 + 2 * d, 1 + d)
                    }
                    _ => {
                        assert_eq!(v.keywords.contains(&Trample), z == 1);
                        assert_eq!(
                            g.characteristics(id)
                                .colors
                                .contains(&mtg_engine::mana::Color::B),
                            z == 1
                        );
                        (4 + 3 * z, 4 + 3 * z)
                    }
                };
                assert_eq!((v.power, v.toughness), (Some(a), Some(b)));
            }
        }
        "Decaying Soil" => {
            for count in [4, 7] {
                let mut g = make(
                    vec![n, "Mountain", "Forest", "Runeclaw Bear"],
                    vec![],
                    vec!["Shock"],
                    vec!["Forest"; count],
                    vec![],
                    vec![],
                );
                let bear = g.battlefield[3];
                g.submit(
                    A,
                    Action::cast(g.player(A).hand[0], vec![Target::Object(bear)]),
                )
                .unwrap();
                advance(&mut g, settled);
                assert_eq!(g.player(A).hand.len(), usize::from(count == 7));
                assert_eq!(
                    g.obj(g.obj(bear).moved_to.unwrap()).moved_to.is_some(),
                    count == 7
                );
            }
        }
        "Entourage of Trest" => {
            for cast in [false, true] {
                let field = if cast { vec!["Forest"; 5] } else { vec![n] };
                let mut g = make(
                    field,
                    vec!["Runeclaw Bear"; 2],
                    vec![n],
                    vec![],
                    vec![],
                    vec![],
                );
                if cast {
                    g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                        .unwrap();
                    advance(&mut g, settled);
                }
                assert_eq!(g.monarch() == Some(A), cast);
                let host = *g
                    .battlefield
                    .iter()
                    .find(|&&i| g.obj(i).card.name == n)
                    .unwrap();
                let foes = g
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&i| g.obj(i).controller == B)
                    .collect::<Vec<_>>();
                advance(&mut g, |g| {
                    g.active == B && matches!(g.pending(), Decision::DeclareAttackers { .. })
                });
                g.submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: foes.iter().map(|&id| (id, Target::Player(A))).collect(),
                    },
                )
                .unwrap();
                advance(&mut g, |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. })
                });
                let blocks = foes.iter().map(|&id| (host, id)).collect();
                assert_eq!(
                    g.submit(A, Action::DeclareBlockers { blocks }).is_ok(),
                    cast
                );
            }
        }
        "Cloister Gargoyle" => {
            let mut g = make(
                vec!["Plains"; 15],
                vec![],
                vec![n; 5],
                vec![],
                vec![],
                vec![],
            );
            for _ in 0..5 {
                g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                    .unwrap();
                advance(&mut g, settled);
                let complete = g.dungeons_completed(A) > 0;
                let v = g.card_view(g.battlefield[15]);
                assert_eq!(v.keywords.contains(&Flying), complete);
                let plus=g.obj(g.battlefield[15]).counters.get(&CounterKind::P1P1).copied().unwrap_or(0);
                assert_eq!(v.power, Some(plus+if complete { 3 } else { 0 }));
                if complete {
                    break;
                }
            }
            assert_eq!(g.dungeons_completed(A), 1);
        }
        _ => return false,
    }
    true
}

fn live_conditions(db: &mut mtg_engine::CardDb, p: &Printing) -> bool {
    use mtg_engine::card::Keyword;
    let state = |field: Vec<&str>, grave: Vec<&str>, hand: Vec<&str>, active| {
        serde_json::from_value(json!({"name":p.name,"players":[
          {"battlefield":field,"graveyard":grave,"hand":hand,"library":["Forest","Forest"]},
          {"battlefield":["Trial Relic","Runeclaw Bear","Island","Mountain","Trial black"],
           "library":["Forest","Forest"]}],"start":{"turn":4,"active":active,"phase":"main1"}}))
        .unwrap()
    };
    match p.name {
        "Ahn-Crop Invader" | "Gnoll Hunting Party" | "Inspiring Paladin" | "Dapper Shieldmate" => {
            let mut g = scenario::build(db, &state(vec![p.name], vec![], vec![], 0)).unwrap();
            let id = g.battlefield[0];
            let mut turns = [false; 3];
            for _ in 0..180 {
                if g.step == mtg_engine::Step::Main1 {
                    let v = g.card_view(id);
                    if p.name == "Dapper Shieldmate" {
                        assert_eq!(v.power, Some(if g.active == A { 4 } else { 2 }));
                    } else {
                        assert_eq!(
                            v.keywords.contains(&Keyword::FirstStrike),
                            g.active == A,
                            "{}",
                            p.name
                        );
                    }
                    turns[(g.turn - 4) as usize] = true;
                    if g.turn == 6 {
                        break;
                    }
                }
                let (who, a) = scenario::default_answer(&g).unwrap();
                g.submit(who, a).unwrap();
            }
            assert_eq!(turns, [true; 3], "{}", p.name);
        }
        "Paradise Druid" => {
            let mut g = scenario::build(db, &state(vec![p.name], vec![], vec![], 0)).unwrap();
            let id = g.battlefield[0];
            assert!(g.card_view(id).keywords.contains(&Keyword::Hexproof));
            let tap = g
                .legal_actions(A)
                .into_iter()
                .find(|a| matches!(a,Action::ActivateMana{source,..} if *source==id))
                .unwrap();
            g.submit(A, tap).unwrap();
            assert!(g.obj(id).tapped && !g.card_view(id).keywords.contains(&Keyword::Hexproof));
        }
        "Necromancer's Familiar" => {
            let mut g =
                scenario::build(db, &state(vec![p.name, "Swamp"], vec![], vec!["Forest"], 0))
                    .unwrap();
            let id = g.battlefield[0];
            assert!(!g.card_view(id).keywords.contains(&Keyword::Lifelink));
            let discard = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            g.submit(A, discard).unwrap();
            assert!(
                g.player(A).hand.is_empty()
                    && g.card_view(id).keywords.contains(&Keyword::Lifelink)
            );
        }
        "Reclusive Taxidermist"
        | "Cabal Initiate"
        | "Nantuko Calmer"
        | "Grim Flayer"
        | "Moorland Drifter"
        | "Mystic Familiar"
        | "Nim Mongoose"
        | "Windwright Mage"
        | "Xande, Dark Mage" => {
            let grave = match p.name {
                "Reclusive Taxidermist" => vec![
                    "Forest",
                    "Memnite",
                    "Runeclaw Bear",
                    "Memnite",
                    "Runeclaw Bear",
                ],
                "Grim Flayer" | "Moorland Drifter" => vec!["Forest", "Forest", "Memnite", "Shock"],
                "Windwright Mage" => vec!["Forest", "Runeclaw Bear", "Memnite"],
                "Xande, Dark Mage" => vec!["Forest", "Memnite", "Shock", "Shock"],
                _ => vec!["Forest"; 7],
            };
            let mut g = scenario::build(
                db,
                &state(
                    vec![p.name, "Tormod's Crypt", "Trial Relic"],
                    grave,
                    vec![],
                    0,
                ),
            )
            .unwrap();
            let src = g.battlefield[0];
            let check_gy = |g: &Game, on: bool| {
                let v = g.card_view(src);
                let n = i32::from(on);
                let pair = match p.name {
                    "Reclusive Taxidermist" => (1 + 3 * n, 2 + 2 * n),
                    "Cabal Initiate" => (2 + n, 1 + 2 * n),
                    "Nantuko Calmer" => (2 + n, 3 + n),
                    "Grim Flayer" => (2 + 2 * n, 2 + 2 * n),
                    "Moorland Drifter" | "Windwright Mage" => {
                        assert_eq!(v.keywords.contains(&Keyword::Flying), on);
                        (2, 2)
                    }
                    "Mystic Familiar" => {
                        assert_eq!(format!("{:?}", v.keywords).contains("Protection"), on);
                        (1 + n, 2 + n)
                    }
                    "Nim Mongoose" => (2 + 2 * n, 1),
                    "Xande, Dark Mage" => (3 + 2 * n, 3 + 2 * n),
                    _ => unreachable!(),
                };
                assert_eq!(
                    (v.power, v.toughness),
                    (Some(pair.0), Some(pair.1)),
                    "{}",
                    p.name
                );
            };
            check_gy(&g, true);
            g.submit(
                A,
                Action::Activate {
                    source: g.battlefield[1],
                    index: 0,
                    choices: Choices::targets(vec![vec![Target::Player(A)]]),
                },
            )
            .unwrap();
            resolve(&mut g);
            check_gy(&g, false);
        }
        "Faeburrow Elder"
        | "Storm-Kiln Artist"
        | "Brotherhood Vertibird"
        | "An-Havva Constable"
        | "Sardian Cliffstomper"
        | "Seraph of the Masses"
        | "Freedom Fighter Recruit"
        | "Primalcrux"
        | "Serpent of the Endless Sea" => {
            let (support, min, high, low) = match p.name {
                "Faeburrow Elder" => ("Trial red", 0, (3, 3), (2, 2)),
                "Storm-Kiln Artist" => ("Tormod's Crypt", 1, (4, 2), (3, 2)),
                "Brotherhood Vertibird" => ("Trial Relic", 1, (3, 4), (2, 4)),
                "An-Havva Constable" => ("Runeclaw Bear", 1, (2, 5), (2, 4)),
                "Sardian Cliffstomper" => ("Mountain", 3, (4, 4), (0, 4)),
                "Seraph of the Masses" => ("Runeclaw Bear", 2, (4, 4), (3, 3)),
                "Freedom Fighter Recruit" => ("Runeclaw Bear", 2, (4, 2), (3, 2)),
                "Primalcrux" => ("Runeclaw Bear", 0, (7, 7), (6, 6)),
                "Serpent of the Endless Sea" => ("Island", 1, (2, 2), (1, 1)),
                _ => unreachable!(),
            };
            let mut field = vec![p.name];
            field.extend(vec![support; min + 1]);
            let mut g =
                scenario::build(db, &state(field, vec![], vec!["Trial Return"], 0)).unwrap();
            let src = g.battlefield[0];
            let pt = |g: &Game| {
                let v = g.card_view(src);
                (v.power.unwrap(), v.toughness.unwrap())
            };
            assert_eq!(pt(&g), high, "{}", p.name);
            if p.name == "Storm-Kiln Artist" {
                // A bounce spell would replace the removed artifact with a Treasure.
                g.submit(
                    A,
                    Action::Activate {
                        source: g.battlefield[1],
                        index: 0,
                        choices: Choices::targets(vec![vec![Target::Player(A)]]),
                    },
                )
                .unwrap();
                assert_eq!(pt(&g), low);
                resolve(&mut g);
                assert_eq!(pt(&g), low);
                return true;
            }
            g.submit(
                A,
                Action::cast(g.player(A).hand[0], vec![Target::Object(g.battlefield[1])]),
            )
            .unwrap();
            assert_eq!(pt(&g), high, "{}", p.name);
            resolve(&mut g);
            assert_eq!(pt(&g), low, "{}", p.name);
        }
        _ => return false,
    }
    true
}

fn atlas_condition(db: &mut mtg_engine::CardDb, p: &Printing) -> bool {
    let enemy = PlayerId(1);
    match p.name {
        "Ratcatcher Trainee" => turns(db, p, true),
        "Gray Slaad" | "Most Decrepit Old Bird" => {
            // Leave eight cards but only three creatures for Gray Slaad. For
            // threshold use a single creature and six lands. The opponent's
            // graveyard and exile spell must not count towards either condition.
            let yard = if p.name == "Gray Slaad" {
                vec!["Runeclaw Bear","Walking Corpse","Memnite","Wind Drake","Forest","Island","Swamp","Forest","Island"]
            } else {
                vec!["Runeclaw Bear","Forest","Island","Swamp","Forest","Island","Swamp"]
            };
            let spec = serde_json::from_value(json!({
                "name":p.name, "players":[
                    {"battlefield":[p.name],"library":["Forest"],"graveyard":yard},
                    {"graveyard":["Runeclaw Bear"],"hand":["Module Exile"],"library":["Island"]}
                ],"start":{"turn":2,"active":1,"phase":"main1"}
            })).unwrap();
            let mut g = scenario::build(db, &spec).unwrap();
            check(&g, p, true, (0,0));
            let bear = *g.player(A).graveyard.iter().find(|&&id| g.obj(id).card.name == "Runeclaw Bear").unwrap();
            g.submit(enemy, Action::cast(g.player(enemy).hand[0], vec![Target::Object(bear)])).unwrap();
            resolve(&mut g);
            assert!(!g.player(A).graveyard.contains(&bear));
            check(&g, p, false, (0,0));
        }
        "Pearl Lake Warden" => {
            let spec = serde_json::from_value(json!({
                "name":p.name, "players":[
                    {"battlefield":["Island","Island","Island","Island"],"library":[p.name,p.name]},
                    {"library":["Forest"]}
                ],"start":{"turn":2,"active":0,"phase":"main1"}
            })).unwrap();
            let mut g = scenario::build(db, &spec).unwrap();
            let (below, top) = (g.player(A).library[0], g.player(A).library[1]);
            assert_eq!(g.known_library(A,A), vec![(0,top)]);
            assert!(g.known_library(enemy,A).is_empty());
            assert!(g.may_look_at_top(A, A));
            assert!(!g.may_look_at_top(A, enemy));
            assert!(g.may_play_off_zone(A, top));
            assert!(!g.may_play_off_zone(enemy, top));
            assert!(!g.may_play_off_zone(A, below));
            let choices = g.legal_actions_of_card(A, top).into_iter().find_map(|action| match action {
                Action::Cast { choices, .. } if choices.face.is_none() => Some(choices),
                _ => None,
            }).expect("the top card must offer a creature spell");
            assert_eq!(choices.alt, Some(mtg_engine::decision::AltCast::Permitted));
            assert!(g.submit(A, Action::Cast { card: below, choices: choices.clone() }).is_err());
            g.submit(A, Action::Cast { card: top, choices }).unwrap();
            assert_eq!(g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(), 4);
            resolve(&mut g);
            assert_eq!(g.known_library(A,A), vec![(0,below)]);
            assert!(g.may_play_off_zone(A, below));
            assert!(g.legal_actions_of_card(A, below).is_empty());
            assert!(g.known_library(enemy,A).is_empty());
            assert!(g.battlefield.iter().any(|&id| g.obj(id).card.name == p.name && g.is_creature(id)));
        }
        _ => return false,
    }
    true
}

#[test]
fn printed_conditions() {
    let mut probes:Vec<String>=vec![
        "Name:Trial Draw\nManaCost:0\nTypes:Instant\nA:SP$ Draw | NumCards$ 1".into(),
        "Name:Trial Army\nManaCost:1\nTypes:Creature Army\nPT:1/1".into(),
        "Name:Trial Room\nManaCost:1\nTypes:Enchantment Room".into(),
        "Name:Trial Nissa\nManaCost:1\nTypes:Planeswalker Nissa\nLoyalty:3".into(),
        "Name:Trial Lesson\nManaCost:1\nTypes:Sorcery Lesson\nA:SP$ GainLife | LifeAmount$ 2".into(),
        "Name:Trial Siege\nManaCost:1\nTypes:Battle Siege\nDefense:5".into(),
        "Name:Trial Trip\nManaCost:1 G\nTypes:Creature Warrior\nPT:2/2\nAlternateMode:Adventure\nALTERNATE\nName:Trip Reward\nManaCost:W\nTypes:Sorcery Adventure\nA:SP$ GainLife | LifeAmount$ 2".into(),
        "Name:Trial Shifter\nManaCost:G\nTypes:Creature Wolf\nPT:1/1\nAlternateMode:DoubleFaced\nALTERNATE\nName:Trial Moon\nManaCost:no cost\nTypes:Creature Werewolf\nPT:3/3".into(),
        "Name:Test Crow\nManaCost:W U\nTypes:Creature Pirate Mount Illusion\nPT:2/2".into(),
        "Name:Test Ronin\nManaCost:W\nTypes:Legendary Creature Samurai\nPT:2/2".into(),
        "Name:Test Gear\nManaCost:1\nTypes:Artifact Equipment".into(),
        "Name:Trial Relic\nManaCost:1\nTypes:Artifact".into(),
        "Name:Trial Treasure\nManaCost:1\nTypes:Artifact Treasure".into(),
        "Name:Trial Soldier\nManaCost:1\nTypes:Creature Soldier\nPT:1/1".into(),
        "Name:Trial Shrine\nManaCost:1\nTypes:Enchantment".into(),
        "Name:Trial Gate\nManaCost:no cost\nTypes:Land Gate".into(),
        "Name:Trial Minus\nManaCost:0\nTypes:Instant\nA:SP$ PutCounter | ValidTgts$ Creature | CounterType$ M1M1 | CounterNum$ 1 | SpellDescription$ Put a -1/-1 counter on target creature.".into(),
        "Name:Trial Return\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | Origin$ Battlefield | Destination$ Hand | ValidTgts$ Permanent | SpellDescription$ Return target permanent to its owner's hand.".into(),
    ];
    probes.extend(boost207::probes().iter().map(|s| s.to_string()));
    for (color, cost) in [
        ("white", "W"),
        ("blue", "U"),
        ("black", "B"),
        ("red", "R"),
        ("green", "G"),
    ] {
        probes.push(format!(
            "Name:Trial {color}\nManaCost:{cost}\nTypes:Creature Bear\nPT:2/2"
        ));
    }
    for subtype in [
        "Human", "Giant", "Bird", "Faerie", "Dragon", "Beast", "Dinosaur", "Vampire", "Warrior",
        "Cleric", "Rogue", "Griffin", "Wolf", "Werewolf", "Merfolk", "Goblin", "Orc",
    ] {
        probes.push(format!(
            "Name:Trial {subtype}\nManaCost:1\nTypes:Creature {subtype}\nPT:2/2"
        ));
    }
    for walker in [
        "Ajani", "Angrath", "Chandra", "Domri", "Dovin", "Elspeth", "Garruk", "Liliana", "Rowan", "Teferi",
        "Tezzeret", "Vivien", "Yanling",
    ] {
        probes.push(format!(
            "Name:Trial {walker}\nManaCost:1\nTypes:Planeswalker {walker}\nLoyalty:3"
        ));
    }
    let mut db = catalog_db(&probes.iter().map(String::as_str).collect::<Vec<_>>());
    let mut scoped = static_scope::db();
    let mut conditional_db=catalog_db(&[
      "Name:Module Relic\nManaCost:0\nTypes:Artifact",
      "Name:Module Kill\nManaCost:0\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Permanent",
      "Name:Module Exile\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZone | ValidTgts$ Card | TgtZone$ Graveyard | Origin$ Graveyard | Destination$ Exile"
    ]);
    let mut count = 0;
    for p in CARDS.iter().filter(|p| {
        // Chosen opponent, damage tracking and ability sharing require their four-seat fixtures.
        // variant_effects::table_effects is mandatory for each of these names.
        if matches!(p.name, "1996 World Champion" | "Oyaminartok, Polar Werebear" | "Vazal, the Compleat") { return false; }
        if crate::catalog_combat::eclipse::dfc(p) {
            return p.face_script(false).lines().any(|line| line.starts_with("S:Mode$ Continuous | Affected$ Card.Self")
                && (line.contains(" | AddPower$ ") || line.contains(" | SetPower$ ")));
        }
        p.name=="Ruric Thar, Magecrusher" || p.script
            .contains("S:Mode$ Continuous | Affected$ Card.Self")
    }) {
        if p.name == "Brokkos, Apex of Forever" {
            // This continuous effect grants casting permission in the
            // graveyard for the mutate cost only. It has no P/T clause.
            let setup = serde_json::from_value(json!({
                "name": p.name,
                "players":[
                    {"graveyard":[p.name], "battlefield":["Memnite","Forest","Forest","Forest","Island","Swamp","Swamp"]},
                    {"battlefield":["Runeclaw Bear"]}
                ],
                "start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap();
            let mut g = scenario::build(&mut db,&setup).unwrap();
            let card = g.player(A).graveyard[0];
            let host = g.battlefield[0];
            assert!(g.clone().submit(A,Action::cast(card,vec![])).is_err());
            let plays = g.legal_actions_of_card(A,card);
            assert!(!plays.is_empty());
            assert!(plays.iter().all(|a|matches!(a, Action::Cast{choices,..}
                if choices.alt == Some(mtg_engine::decision::AltCast::Mutate)
                    && choices.targets == vec![vec![Target::Object(host)]])));
            g.submit(A,plays[0].clone()).unwrap();
            for _ in 0..16 {
                if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) {break;}
                let (player,action) = scenario::default_answer(&g).unwrap();
                g.submit(player,action).unwrap();
            }
            assert!(g.player(A).graveyard.is_empty() && g.stack.is_empty());
            let parts = g.merged_cards(host);
            assert_eq!(parts.len(),2);
            assert!(parts.iter().any(|c|c.def.name==p.name));
            assert!(parts.iter().any(|c|c.def.name=="Memnite"));
            support::record(p.name);
            count+=1;
            continue;
        }
        // The Portal changes its land type on entry. The land suite also verifies the life payment.
        if p.name=="A-Thran Portal" {continue;}
        if p.name.starts_with("A-") && !crate::catalog_combat::eclipse::dfc(p) {
            crate::catalog_combat::eclipse::alchemy(&mut db,p.name);
            support::record(p.name);
            count+=1;
            continue;
        }
        if crate::catalog_combat::eclipse::dfc(p) {
            crate::catalog_combat::eclipse::condition(&mut db,p.name);
            support::record(p.name);
            count+=1;
            continue;
        }
        // Evershrike scales with the number of Auras. terra_perm checks
        // successive attachments, removal and reanimation, not a binary threshold.
        if p.name == "Evershrike" { continue; }
        // mosaic_levels exercises all bands and both sides of the case condition.
        if p.name == "Case of the Gorgon's Kiss" || p.script.contains("\nK:Level up:") {continue;}
        if atlas_condition(&mut conditional_db, p) {
            support::record(p.name);
            count += 1;
            continue;
        }
        if matches!(p.name,
            "Angel of Vitality"
            | "Anya, Merciless Angel"
            | "Awestruck Cygnet"
            | "Bane, Lord of Darkness"
            | "Cait, Cage Brawler"
            | "Centaur of Attention"
            | "Cetavolver"
            | "Degavolver"
            | "Descendant of Kiyomaro"
            | "Desert Were-Worm"
            | "Elenda, Saint of Dusk"
            | "Essence Channeler"
            | "Grand Master of Flowers"
            | "Grist, the Hunger Tide"
            | "Herald of Leshrac"
            | "Hero of Bretagard"
            | "Homarid"
            | "Honor Troll"
            | "Hundred-Battle Veteran"
            | "Idol of False Gods"
            | "Inspirit, Flagship Vessel"
            | "Kaito, Bane of Nightmares"
            | "Katara, Seeking Revenge"
            | "Kefka, Dancing Mad"
            | "Koh, the Face Stealer"
            | "Kruphix, God of Horizons"
            | "Mairsil, the Pretender"
            | "Majestic Myriarch"
            | "Master of Cruelties"
            | "Nicol Bolas, Dragon-God"
            | "Omnath, Locus of the Void"
            | "Ozai, the Phoenix King"
            | "Sokrates, Athenian Teacher"
            | "Soulflayer"
            | "Squadron Carrier"
            | "Storied Veteran"
            | "Super-Adaptoid"
            | "Teroh's Vanguard"
            | "Tom Bombadil"
            | "Ulamog, the Defiler"
            | "Urborg Scavengers"
            | "Weatherlight Compleated"
            | "Zurgo and Ojutai") {
            if !crate::catalog_combat::crest217::conditional(&mut db,p.name) {
                crate::spire_tests::verify(p.name);
            }
            support::record(p.name);
            count+=1;
            continue;
        }
        if crate::peak_tests::contains(p.name) && crate::catalog_combat::peak::conditional(&mut db,p.name) {
            support::record(p.name);
            count+=1; continue;
        }
        // These conditions involve changes in costs, timing, abilities or zones as well as power.
        if matches!(p.name,
            "Arixmethes, Slumbering Isle"
                | "Asinine Antics"
                | "Breaking Wave"
                | "Colossus of Akros"
                | "Death-Mask Duplicant"
                | "Djeru and Hazoret"
                | "Duggan, Private Detective"
                | "Ephara, God of the Polis"
                | "Evolving Adaptive"
                | "Exuberant Fuseling"
                | "Futurist Operative"
                | "Ghitu Fire"
                | "Gunner Conscript"
                | "Harbinger of the Tides"
                | "Karametra, God of Harvests"
                | "Kelsien, the Plague"
                | "Klothys, God of Destiny"
                | "Krang, Master Mind"
                | "Mistform Wall"
                | "Mogis, God of Slaughter"
                | "Molten Exhale"
                | "Myojin of Cleansing Fire"
                | "Myojin of Infinite Rage"
                | "Myojin of Life's Web"
                | "Myojin of Night's Reach"
                | "Myojin of Seeing Winds"
                | "Mystical Tether"
                | "Pharika, God of Affliction"
                | "Purphoros, Bronze-Blooded"
                | "Repentant Vampire"
                | "Roc Hatchling"
                | "Saproling Symbiosis"
                | "Shoreline Scout"
                | "Sigardian Paladin"
                | "Silver Scrutiny"
                | "Teething Wurmlet"
                | "Tegwyll's Scouring"
                | "The Tarrasque"
                | "Twilight's Call"
                | "Umbris, Fear Manifest"
                | "Uthros Research Craft"
                | "Viral Spawning"
                | "War Balloon"
                | "Warden of the Inner Sky"
                | "Winter Soldier, Icy Assassin"
        ) {
            crate::mesa_tests::trigger::supplement(&mut db, p.name);
            support::record(p.name);
            count += 1;
            continue;
        }
        if matches!(p.name,
            "Adaptive Automaton"
                | "Aura Gnarlid"
                | "Bloodfire Enforcers"
                | "Cairn Wanderer"
                | "Chittering Illuminator"
                | "Conspicuous Snoop"
                | "Coram, the Undertaker"
                | "Dog Umbra"
                | "Drana and Linvala"
                | "Dread Slag"
                | "Embereth Skyblazer"
                | "Entropic Specter"
                | "Escaped Shapeshifter"
                | "Gimli, Mournful Avenger"
                | "Haakon, Stromgald Scourge"
                | "Hound of Urabrask"
                | "Ichor Synthesizer"
                | "Illusion Spinners"
                | "Imperious Mindbreaker"
                | "K'Vort-Class Raider"
                | "Kalemne, Disciple of Iroas"
                | "Kosei, Penitent Warlord"
                | "Lost Order of Jarkeld"
                | "Lumbering Battlement"
                | "Manascape Refractor"
                | "Minas Tirith Garrison"
                | "Mirage Phalanx"
                | "Multiversal Passage"
                | "Nyxathid"
                | "Omnath, Locus of Mana"
                | "Pallimud"
                | "Phyrexian Ingester"
                | "Possessed Aven"
                | "Possessed Barbarian"
                | "Possessed Centaur"
                | "Possessed Nomad"
                | "Reborn Hero"
                | "Risen Executioner"
                | "Roaming Throne"
                | "Rose Tyler"
                | "Sewer Nemesis"
                | "Stern Mentor"
                | "Stormsurge Kraken"
                | "Sylvan Advocate"
                | "Tandem Lookout"
                | "Titan of Littjara"
                | "Tonberry"
                | "Tyrant's Familiar"
                | "Villainous Ogre"
        ) {
            crate::mesa_tests::verify(p.name);
            support::record(p.name);
            count += 1;
            continue;
        }
        if field_condition(p.name) {
            support::record(p.name);
            count += 1;
            continue;
        }
        if p.name == "Clandestine Chameleon" {
            let state = serde_json::from_value(json!({
                "name":p.name,
                "players":[{"hand":[p.name],"battlefield":["Trial Army","Forest","Forest","Forest","Forest"]},{}],
                "start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap();
            let mut g = scenario::build(&mut db, &state).unwrap();
            let (c, host) = (g.player(A).hand[0], g.battlefield[0]);
            sticker211::copy_ability(&mut g, c, host);
            support::record(p.name);
            count += 1;
            continue;
        }
        if p.name == "Molten Disaster" {
            split_second_kicker();
            support::record(p.name);
            count += 1;
            continue;
        }
        if boundaries208::verify(&mut db, p.name) {
            support::record(p.name);
            count += 1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target.ends_with("202")) && (boost207::verify(&mut db, p.name) || aurora_scope::verify(p.name) || supplement_scope::verify(p.name,"effect:ConditionalSelf") || lunar_condition(&mut db,p)) {
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target.ends_with("201")) {
            solar_conditional::verify(&mut db,p.name);
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target.ends_with("200")) {
            orbit_conditional::verify(&mut db,p.name);
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target.ends_with("198")) {
            conditional198::check(&mut db,p);
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target.ends_with("197")) {
            conditional197::check(&mut db,p);
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target.ends_with("196")) {
            conditional196::check(&mut db,p);
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target.ends_with("195")) {
            conditional195::check(&mut db, p);
            support::record(p.name);
            count += 1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target.ends_with("194")) {
            conditional194::check(&mut db, p);
            support::record(p.name);
            count += 1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target.ends_with("193")) {
            conditional193::check(&mut db, p);
            support::record(p.name);
            count += 1;
            continue;
        }
        if p.chain.is_some_and(|c| c.target=="static191") {
            assert!(conditional191static::check(&mut db,p),"{}",p.name);
            support::record(p.name);
            count+=1;
            continue;
        }
        if conditional191::check(&mut db,p) || conditional190::check(&mut db,p) {
            support::record(p.name);
            count+=1;
            continue;
        }
        if let Some(route)=quantity::path(p) {
            quantity::verify(&mut conditional_db,p,route);
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.chain.is_some_and(|c|c.event=="scenarios171") && (
            p.script.contains("Condition$ PlayerTurn")||p.script.contains("Condition$ Threshold")||
            p.script.contains("Condition$ Delirium")||p.script.contains("Card.Self+attacking")){
            scenarios171::verify(&mut conditional_db,p);
            support::record(p.name);
            count+=1;
            continue;
        }
        if live_conditions(&mut db,p){
            support::record(p.name);count+=1;continue;
        }
        if matches!(p.name,"Noble Ox"|"Ironfist Crusher"|"Knight of Sorrows"|"Wall of Glare"|"Ghastbark Twins"|"Foriysian Interceptor"|"Two-Headed Giant of Foriys"|"Two-Headed Dragon") {
            let state=serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":[p.name,"Runeclaw Bear"]},
                {"battlefield":["Runeclaw Bear","Runeclaw Bear","Runeclaw Bear"]}],
                "start":{"turn":4,"active":1,"phase":"main1"}})).unwrap();
            let mut g=scenario::build(&mut db,&state).unwrap();
            let ids=g.battlefield.clone();
            let opp=PlayerId(1);
            for _ in 0..50 {
                if matches!(g.pending(),Decision::DeclareAttackers{..}) {break;}
                let (who,a)=scenario::default_answer(&g).unwrap();g.submit(who,a).unwrap();
            }
            g.submit(opp,Action::DeclareAttackers{attackers:ids[2..].iter().map(|&o|(o,Target::Player(A))).collect()}).unwrap();
            for _ in 0..50 {
                if matches!(g.pending(),Decision::DeclareBlockers{..}) {break;}
                let (who,a)=scenario::default_answer(&g).unwrap();g.submit(who,a).unwrap();
            }
            for &blocker in &ids[..2] {
                for n in 1..=3 {
                    let blocks=ids[2..2+n].iter().map(|&o|(blocker,o)).collect();
                    assert_eq!(g.clone().submit(A,Action::DeclareBlockers{blocks}).is_ok(),
                        n==1 || blocker==ids[0] && (n==2 || matches!(p.name,"Noble Ox"|"Ironfist Crusher"|"Wall of Glare")));
                }
            }
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.name=="Sightless Ghoul" {
            let state=json!({"name":p.name,"players":[{"battlefield":[p.name,"Runeclaw Bear"]},{"battlefield":["Runeclaw Bear"]}],"start":{"turn":4,"active":0,"phase":"main1"}});
            let g=scenario::build(&mut db,&serde_json::from_value(state).unwrap()).unwrap();
            assert!(!g.can_block(g.battlefield[0],g.battlefield[2]));
            assert!(g.can_block(g.battlefield[1],g.battlefield[2]));
            support::record(p.name);
            count+=1;
            continue;
        }
        if let Some(case) = static_scope::scope(p.name) {
            assert_eq!(case.side,"self");
            case.personal(&mut scoped,p);
            support::record(p.name);
            count+=1;
            continue;
        }
        if matches!(p.name,"Didact Echo"|"Spineseeker Centipede"|"Dreadwing Scavenger"|"Madame Hydra, Reanimated"|"Serra Avatar"|"Zurgo Helmsmasher") {
            use mtg_engine::card::Keyword;
            for hit in [false,true] {
                let mut yard=vec!["Island","Runeclaw Bear","Holy Day"];
                if p.name=="Didact Echo" {yard[2]="Forest";}
                if p.name=="Dreadwing Scavenger" {yard.extend(["Island";3]);}
                if hit {yard.push(if p.name=="Madame Hydra, Reanimated"{"Runeclaw Bear"}else{"Bone Saw"});}
                let life=if hit{19}else{11};
                let state=json!({"name":p.name,"players":[{"life":life,"battlefield":[p.name],"graveyard":yard},{}],
                    "start":{"turn":3,"active":if hit{0}else{1},"phase":"main1"}});
                let g=scenario::build(&mut conditional_db,&serde_json::from_value(state).unwrap()).unwrap();
                let v=g.card_view(g.battlefield[0]);
                let z=i32::from(hit);
                let (power,toughness,granted)=match p.name{
                    "Didact Echo"=>(3,2,Some(Keyword::Flying)),
                    "Dreadwing Scavenger"=>(2+z,2+z,Some(Keyword::Deathtouch)),
                    "Spineseeker Centipede"=>(2+z,1+2*z,Some(Keyword::Vigilance)),
                    "Madame Hydra, Reanimated"=>(3+z,3+z,None),
                    "Serra Avatar"=>(life,life,None),
                    _=>(7,2,Some(Keyword::Indestructible)),
                };
                assert_eq!((v.power,v.toughness),(Some(power),Some(toughness)),"{}",p.name);
                if let Some(k)=granted{assert_eq!(v.keywords.contains(&k),hit,"{}",p.name);}
            }
            support::record(p.name);count+=1;continue;
        }
        if p.name == "Primordial Hydra" {
            for x in [9, 10, 11] {
                let state=json!({"name":p.name,"players":[
                    {"hand":[p.name],"battlefield":vec!["Forest";x+2],"library":["Forest"]},
                    {"library":["Island"]}],"start":{"turn":2,"active":0,"phase":"main1"}});
                let mut g=scenario::build(&mut db,&serde_json::from_value(state).unwrap()).unwrap();
                let mut cast=Action::cast(g.player(A).hand[0],vec![]);
                if let Action::Cast{choices,..}=&mut cast {choices.x=x as _;}
                g.submit(A,cast).unwrap();
                resolve(&mut g);
                let src=g.battlefield.iter().copied().find(|&id|g.obj(id).card.name==p.name).unwrap();
                assert_eq!(g.card_view(src).power, Some(x as i32));
                assert_eq!(format!("{:?}",g.card_view(src).keywords).contains("Trample"),x>=10);
            }
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.name == "Blackbloom Rogue" {
            for n in [0,7,8,9] {
                let state=json!({"name":p.name,"players":[
                    {"battlefield":[p.name],"graveyard":vec!["Trial Relic";9]},
                    {"graveyard":vec!["Trial Relic";n]}],
                    "start":{"turn":4,"active":0,"phase":"main1"}});
                let g=scenario::build(&mut db,&serde_json::from_value(state).unwrap()).unwrap();
                check(&g,p,n>=8,(0,0));
            }
            support::record(p.name);
            count+=1;
            continue;
        }
        let printed = p
            .face_script(false)
            .split_once("Oracle:")
            .unwrap()
            .1
            .replace("As long as ", "as long as ");
        if p.script
            .matches("S:Mode$ Continuous | Affected$ Card.Self |")
            .count()
            == 2
        {
            paired(&mut db, p, &printed);
            support::record(p.name);
            count += 1;
            continue;
        }
        if printed.starts_with("During ") {
            turns(&mut db, p, printed.starts_with("During your turn,"));
            support::record(p.name);
            count += 1;
            continue;
        }
        let clause = printed
            .split_once("as long as ")
            .unwrap()
            .1
            .split([',', '.'])
            .next()
            .unwrap();
        if clause.starts_with("this creature ") || clause.starts_with("it") {
            state_change(&mut db, p, clause);
            support::record(p.name);
            count += 1;
            continue;
        }
        let grave = clause.contains("in your graveyard");
        // Exercise each alternative by itself, preserving "three or more" etc.
        let alternatives: Vec<_> = if clause.contains(" or more ") || !clause.contains(" or ") {
            vec![clause]
        } else {
            clause
                .strip_prefix("you control ")
                .unwrap()
                .split(" or ")
                .collect()
        };
        for clause in alternatives {
            for active in [false, true] {
                let mut field = [vec![p.name], vec![]];
                let mut yard = [vec![], vec![]];
                let test_card;
                let opponent = clause.starts_with("an opponent");
                if grave {
                    field[0].push("Tormod's Crypt");
                    // A single artifact creature contributes two types, duplicate lands one.
                    let high = if clause.contains("four or more card types") {
                        vec!["Ornithopter", "Forest", "Forest", "Shock"]
                    } else {
                        vec!["Forest"; 7]
                    };
                    yard[0] = high[..high.len() - usize::from(!active)].to_vec();
                    if !active {
                        yard[1] = high;
                    }
                    test_card = String::from("Tormod's Crypt");
                } else {
                    let subject = clause
                        .strip_prefix("you control ")
                        .or_else(|| clause.strip_prefix("an opponent controls "))
                        .unwrap_or(clause);
                    let noun = ["another ", "an ", "a "]
                        .iter()
                        .find_map(|&s| subject.strip_prefix(s))
                        .unwrap_or(subject);
                    let (name, n) = support_card(noun);
                    test_card = name;
                    let side = usize::from(opponent);
                    let counts_itself = n > 1
                        && noun.ends_with("artifacts")
                        && p.script.contains("Types:Artifact Creature");
                    let required = n - usize::from(counts_itself);
                    field[side].extend(vec![test_card.as_str(); required - usize::from(!active)]);
                    if !active {
                        field[1 - side].push(test_card.as_str());
                    }
                }
                let fixture=serde_json::from_value(json!({"name":p.name,"players":[
                {"battlefield":field[0],"graveyard":yard[0],"hand":["Trial Return"],"library":["Forest"]},
                {"battlefield":field[1],"graveyard":yard[1],"library":["Island"]}],
                "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
                let mut g =
                    scenario::build(&mut db, &fixture).unwrap_or_else(|e| panic!("{} {e}", p.name));
                check(&g, p, active, (0, 0));
                if active {
                    let source = *g
                        .battlefield
                        .iter()
                        .find(|&&x| g.obj(x).card.name == test_card)
                        .unwrap();
                    let action = if grave {
                        Action::Activate {
                            source,
                            index: 0,
                            choices: Choices::targets(vec![vec![Target::Player(A)]]),
                        }
                    } else {
                        Action::cast(g.player(A).hand[0], vec![Target::Object(source)])
                    };
                    g.submit(A, action)
                        .unwrap_or_else(|e| panic!("{} {e}", p.name));
                    check(&g, p, true, (0, 0));
                    resolve(&mut g);
                    check(&g, p, false, (0, 0));
                }
            }
        }
        support::record(p.name);
        count += 1;
    }
    assert!(count > 0);
    println!("Checked {count} continuous self bonuses");
}

// Separate edge cases for conditional effects and permissions that cannot be
// represented by the generic single-clause parser above.
#[allow(dead_code, unused_imports)]
mod boundaries208 {
    fn verify_210(db: &mut mtg_engine::CardDb, n: &str) -> bool {
        use Keyword::*;
        if !matches!(
            n,
            "Animus of Predation"
                | "Mirran Safehouse"
                | "Pouncing Kavu"
                | "Pouncing Wurm"
                | "Zinnia, Valley's Voice"
        ) {
            return false;
        }
        let mut g = board(db);
        let src = put(&mut g, db, A, n, Hand);
        match n {
            "Animus of Predation" => {
                for (seat, grant) in [(B, false), (A, true)] {
                    let mut t = g.clone();
                    t.set_deck_note(
                        seat,
                        n,
                        mtg_engine::deck_notes::DeckNote {
                            keywords: vec!["First Strike".into(), "Menace".into(), "Vigilance".into()],
                            ..Default::default()
                        },
                    );
                    cast(&mut t, src, vec![]);
                    let j = find(&t, A, n);
                    for k in [FirstStrike, Menace, Vigilance] {
                        assert_eq!(kw(&t, j, k), grant);
                    }
                    for k in [Flying, Lifelink, Deathtouch] {
                        assert!(!kw(&t, j, k));
                    }
                }
            }
            "Mirran Safehouse" => {
                cast(&mut g, src, vec![]);
                let j = find(&g, A, n);
                let can_tap = |t: &Game| !t.legal_mana_actions(A, &|i| i == j).is_empty();
                assert!(!can_tap(&g));
                let one = put(&mut g, db, A, "Shivan Reef", Graveyard);
                let two = put(&mut g, db, B, "Llanowar Wastes", Graveyard);
                assert!(can_tap(&g));
                g.dev(DevOp::Remove { card: one }).unwrap();
                g.refresh();
                assert!(can_tap(&g));
                g.dev(DevOp::Remove { card: two }).unwrap();
                g.refresh();
                assert!(!can_tap(&g));
            }
            "Pouncing Kavu" | "Pouncing Wurm" => {
                for kicked in [false, true] {
                    let mut t = g.clone();
                    act(
                        &mut t,
                        Action::Cast {
                            card: src,
                            choices: Choices {
                                kicked,
                                ..Default::default()
                            },
                        },
                    );
                    pass(&mut t);
                    let j = find(&t, A, n);
                    let kavu = n == "Pouncing Kavu";
                    assert_eq!(
                        plus(&t, j),
                        if !kicked {
                            0
                        } else if kavu {
                            2
                        } else {
                            3
                        }
                    );
                    assert_eq!(kw(&t, j, Haste), kicked);
                    assert_eq!(kw(&t, j, FirstStrike), kavu);
                    advance(&mut t, None, |u| {
                        matches!(u.pending(), Decision::DeclareAttackers { .. })
                    });
                    assert_eq!(
                        t.submit(
                            A,
                            Action::DeclareAttackers {
                                attackers: vec![(j, Player(B))]
                            }
                        )
                        .is_ok(),
                        kicked
                    );
                }
            }
            "Zinnia, Valley's Voice" => {
                cast(&mut g, src, vec![]);
                let j = find(&g, A, n);
                let ally = find(&g, A, "Memnite");
                assert_eq!(pt(&g, j), (2, 3));
                let pump = put(&mut g, db, A, "Giant Growth", Hand);
                cast(&mut g, pump, vec![Object(ally)]);
                assert_eq!(pt(&g, ally), (4, 4));
                assert_eq!(pt(&g, j), (2, 3));
                g.dev(DevOp::Remove { card: ally }).unwrap();
                g.refresh();
                assert_eq!(pt(&g, j), (1, 3));
            }
            _ => unreachable!(),
        }
        true
    }
    fn verify_209(db: &mut mtg_engine::CardDb, n: &str) -> bool {
        use Keyword::*;
        if !matches!(
            n,
            "Deadeye Navigator" | "Thundering Mightmare" | "Masked Gorgon" | "Gatherer of Graces"
        ) {
            return false;
        }
        let mut g = board(db);
        let bear = find(&g, A, "Runeclaw Bear");
        let src = put(&mut g, db, A, n, Hand);
        act(&mut g, Action::cast(src, vec![]));
        advance(&mut g, Some(Object(bear)), quiet);
        let id = find(&g, A, n);
        match n {
            "Deadeye Navigator" | "Thundering Mightmare" => {
                if n == "Deadeye Navigator" {
                    assert!(!g.activated_of(id).is_empty() && !g.activated_of(bear).is_empty());
                }
                let k = put(&mut g, db, A, "Murder", Hand);
                cast(&mut g, k, vec![Object(id)]);
                moved(&g, id, Graveyard);
                if n == "Deadeye Navigator" {
                    assert!(g.activated_of(bear).is_empty());
                } else {
                    next(&mut g);
                    let m = put(&mut g, db, B, "Memnite", Hand);
                    cast(&mut g, m, vec![]);
                    assert_eq!(plus(&g, bear), 0);
                }
            }
            "Masked Gorgon" => {
                let k = put(&mut g, db, A, "Holy Strength", Hand);
                let legal = |g: &Game| {
                    g.legal_actions_of_card(A,k).iter().any(|a|matches!(a,Action::Cast{choices,..} if choices.targets.iter().flatten().any(|t|*t==Object(id))))
                };
                for _ in 0..6 {
                    add(&mut g, A, bear, Graveyard);
                }
                assert!(legal(&g));
                let j = add(&mut g, A, bear, Graveyard);
                assert!(!legal(&g));
                del(&mut g, j);
                assert!(legal(&g));
            }
            "Gatherer of Graces" => {
                for i in 1..=2 {
                    let k = put(&mut g, db, A, "Holy Strength", Hand);
                    cast(&mut g, k, vec![Object(id)]);
                    assert_eq!(pt(&g, id), (1 + 2 * i, 2 + 3 * i));
                }
                let j = find(&g, A, "Holy Strength");
                del(&mut g, j);
                assert_eq!(pt(&g, id), (3, 5));
            }
            _ => unreachable!(),
        }
        true
    }
    pub(super) fn verify(db: &mut mtg_engine::CardDb, n: &str) -> bool {
        if verify_210(db, n) || verify_209(db, n) {
            return true;
        }
        if !matches!(
            n,
            "Armored Scrapgorger"
                | "Avatar of Hope"
                | "Benalish Lancer"
                | "Boneshard Slasher"
                | "Centaur Chieftain"
                | "Cephalid Sage"
                | "Dragon's Rage Channeler"
                | "Drownyard Behemoth"
                | "Dáin's Company"
                | "Faerie Squadron"
                | "Frodo Baggins"
                | "Gaea's Liege"
                | "Galvanizing Sawship"
                | "Gloomdrifter"
                | "Gnarled Sage"
                | "Gobhobbler Rats"
                | "Hellkite Hatchling"
                | "Incisor Steed"
                | "Isleback Spawn"
                | "Jarad, Golgari Lich Lord"
                | "Kiyomaro, First to Stand"
                | "Lairwatch Giant"
                | "Leonin Surveyor"
                | "Lumen-Class Frigate"
                | "Malignus"
                | "Marvin, Murderous Mimic"
                | "Nighthowler"
                | "Pride of the Clouds"
                | "Primal Whisperer"
                | "Rampaging Ursaguana"
                | "Sabin, Master Monk"
                | "Skymarcher Aspirant"
                | "Skyward Spider"
                | "Tenacious Hunter"
                | "Thassa, God of the Sea"
                | "Thrasta, Tempest's Roar"
                | "Thrun, Breaker of Silence"
                | "Timeline Culler"
                | "Triton Wavebreaker"
                | "Tromokratis"
                | "Walking Sarcophagus"
                | "Wurmwall Sweeper"
        ) {
            return false;
        }
        run(db, n);
        true
    }

    use mtg_engine::decision::Purpose;
    use mtg_engine::Zone::*;
    use mtg_engine::{Action, Decision, Game, ObjectId, PlayerId, Step, Target};
    const A: PlayerId = PlayerId(0);
    const B: PlayerId = PlayerId(1);
    include!("../src/aurora_spell_common.rs");
    fn del(g: &mut Game, card: ObjectId) {
        g.dev(DevOp::Remove { card }).unwrap();
        g.refresh();
    }
    fn counters(g: &mut Game, card: ObjectId, kind: CounterKind, delta: i32) {
        g.dev(DevOp::Counters { card, kind, delta }).unwrap();
        g.refresh();
    }
    fn board(db: &mut mtg_engine::CardDb) -> Game {
        let cards = vec!["Forest"; 25];
        let scene = serde_json::json!({"name":"boundary","players":[
            {"battlefield":["Runeclaw Bear","Memnite"],"library":cards,"life":40},
            {"battlefield":["Rumbling Baloth","Wind Drake"],"library":cards,"life":40}
        ],"start":{"turn":6,"active":0,"phase":"main1"}});
        let mut g =
            mtg_engine::scenario::build(db, &serde_json::from_value(scene).unwrap()).unwrap();
        mana(&mut g, db, A);
        mana(&mut g, db, A);
        g
    }
    pub(super) fn run(db: &mut mtg_engine::CardDb, n: &str) {
        use mtg_engine::Zone::*;
        use Keyword::*;
        let mut g = board(db);
        let bear = find(&g, A, "Runeclaw Bear");
        let mine = find(&g, A, "Memnite");
        let foe = find(&g, B, "Rumbling Baloth");
        let drake = find(&g, B, "Wind Drake");
        let land = find(&g, A, "Forest");
        let src = put(&mut g, db, A, n, Hand);
        match n {
            "Sabin, Master Monk" | "Timeline Culler" => {
                let j = add(&mut g, A, src, Graveyard);
                if n == "Timeline Culler" {
                    g.dev(DevOp::Life { player: A, life: 1 }).unwrap();
                    g.refresh();
                    assert!(!casting(&g, A, j));
                    g.dev(DevOp::Life { player: A, life: 3 }).unwrap();
                    g.refresh();
                } else {
                    del(&mut g, src);
                    assert!(!casting(&g, A, j));
                    add(&mut g, A, bear, Hand);
                }
                let modes = g.legal_actions_of_card(A, j);
                assert!(casting(&g, A, j));
                assert!(modes
                    .iter()
                    .all(|a| !matches!(a,Action::Cast{choices,..} if choices.alt.is_none())));
                return;
            }
            "Benalish Lancer" | "Faerie Squadron" => {
                for paid in [false, true] {
                    let k = if paid { add(&mut g, A, src, Hand) } else { src };
                    let old = g.battlefield.clone();
                    act(
                        &mut g,
                        Action::Cast {
                            card: k,
                            choices: Choices {
                                kicked: paid,
                                ..Default::default()
                            },
                        },
                    );
                    pass(&mut g);
                    let j = *g.battlefield.iter().find(|i| !old.contains(i)).unwrap();
                    let key = if n == "Benalish Lancer" {
                        FirstStrike
                    } else {
                        Flying
                    };
                    assert_eq!(kw(&g, j, key.clone()), paid);
                    if paid {
                        counters(&mut g, j, CounterKind::P1P1, -2);
                        assert!(kw(&g, j, key));
                        assert!(!kw(
                            &g,
                            find(&g, A, n),
                            if n == "Benalish Lancer" {
                                FirstStrike
                            } else {
                                Flying
                            }
                        ));
                    }
                }
                return;
            }
            "Centaur Chieftain" | "Gloomdrifter" | "Cephalid Sage" | "Boneshard Slasher" => {
                for _ in 0..6 {
                    add(&mut g, A, land, Graveyard);
                }
                cast(&mut g, src, vec![]);
                let j = find(&g, A, n);
                let original = pt(&g, j);
                let lib = g.player(A).library.len();
                let seventh = add(&mut g, A, land, Graveyard);
                if n == "Boneshard Slasher" {
                    assert_eq!(pt(&g, j), (3, 3));
                    del(&mut g, seventh);
                    assert_eq!(pt(&g, j), original);
                    let k = put(&mut g, db, A, "Giant Growth", Hand);
                    cast(&mut g, k, vec![Object(j)]);
                    assert_eq!(pt(&g, j), (6, 6)); // Growth itself is the seventh card after resolving.
                } else {
                    // Crossing threshold after entry cannot retroactively trigger the ability.
                    assert_eq!(pt(&g, bear), (2, 2));
                    assert_eq!(pt(&g, foe), (4, 4));
                    assert!(!kw(&g, bear, Trample));
                    assert_eq!(g.player(A).library.len(), lib);
                    let k = add(&mut g, A, j, Hand);
                    cast(&mut g, k, vec![]);
                    match n {
                        "Centaur Chieftain" => assert!(kw(&g, bear, Trample)),
                        "Gloomdrifter" => assert_eq!(pt(&g, foe), (2, 2)),
                        _ => assert_eq!(g.player(A).library.len() + 3, lib),
                    }
                }
                return;
            }
            "Kiyomaro, First to Stand" => {
                for _ in 0..3 {
                    add(&mut g, A, land, Hand);
                }
            }
            "Hellkite Hatchling" => {
                let mut no = g.clone();
                act(&mut no, Action::cast(src, vec![]));
                advance(&mut no, None, |t| {
                    matches!(t.pending(), Decision::PickCards { min: 0, .. })
                });
                act(&mut no, Action::PickCards { cards: vec![] });
                pass(&mut no);
                let k = find(&no, A, n);
                assert!(!kw(&no, k, Flying) && !kw(&no, k, Trample));
                act(&mut g, Action::cast(src, vec![]));
                advance(&mut g, Some(Object(mine)), quiet);
                let j = find(&g, A, n);
                counters(&mut g, j, CounterKind::P1P1, -1);
                assert!(kw(&g, j, Flying) && kw(&g, j, Trample));
                return;
            }
            "Nighthowler" => {
                add(&mut g, B, foe, Graveyard);
            }
            "Skymarcher Aspirant" => {
                for k in g.battlefield.clone() {
                    if g.obj(k).controller == A && g.chars(k).is(mtg_engine::card::CardType::Land) {
                        del(&mut g, k);
                    }
                }
                setup(&mut g, db, "Plains", A, 6);
            }
            "Gaea's Liege" => {
                add(&mut g, B, land, Battlefield);
            }
            "Frodo Baggins" => {
                act(&mut g, Action::cast(src, vec![]));
                advance(&mut g, Some(Object(bear)), quiet);
                let id = find(&g, A, n);
                next(&mut g);
                next(&mut g);
                attack(&mut g, &[id], B);
                advance(&mut g, None, |t| {
                    matches!(t.pending(), Decision::DeclareBlockers { .. })
                });
                act(&mut g, Action::DeclareBlockers { blocks: vec![] });
                return;
            }
            _ => (),
        }
        cast(&mut g, src, vec![]);
        let id = find(&g, A, n);
        match n {
            "Avatar of Hope" => {
                let j = add(&mut g, A, id, Hand);
                for life in [1, 4, 3, 5] {
                    g.dev(DevOp::Life { player: A, life }).unwrap();
                    g.refresh();
                    assert_eq!(
                        g.spell_cost(A, j, &Choices::default()).mana_value(),
                        if life <= 3 { 2 } else { 8 }
                    );
                }
            }
            "Drownyard Behemoth" | "Thrasta, Tempest's Roar" => {
                mana(&mut g, db, B);
                let k = put(&mut g, db, B, "Shock", Hand);
                act(&mut g, Action::Pass);
                for turn in 0..2 {
                    let aimed = |x| {
                        g.legal_actions_of_card(B,k).iter().any(|a|matches!(a,Action::Cast{choices,..}if choices.targets.iter().flatten().any(|t|*t==Object(x))))
                    };
                    assert!(aimed(bear));
                    assert_eq!(aimed(id), turn == 1);
                    next(&mut g);
                }
            }
            "Lumen-Class Frigate" | "Galvanizing Sawship" | "Wurmwall Sweeper" => {
                let amount = match n {
                    "Lumen-Class Frigate" => 12,
                    "Galvanizing Sawship" => 3,
                    _ => 4,
                };
                for delta in [amount, -1, 1, -amount] {
                    counters(&mut g, id, CounterKind::Named("CHARGE".into()), delta);
                    assert_eq!(g.is_creature(id), delta > 0);
                    assert_eq!(kw(&g, id, Flying), delta > 0);
                }
            }
            "Gnarled Sage" => {
                for i in 1..=3 {
                    let k = put(&mut g, db, A, "Opt", Hand);
                    cast(&mut g, k, vec![]);
                    assert_eq!(kw(&g, id, Vigilance), i >= 2);
                    assert_eq!(pt(&g, id), if i == 1 { (4, 4) } else { (4, 6) });
                }
            }
            "Gobhobbler Rats" => {
                assert_eq!(pt(&g, id), (3, 2));
                let k = add(&mut g, A, mine, Hand);
                assert_eq!(pt(&g, id), (2, 2));
                cast(&mut g, k, vec![]);
                assert_eq!(pt(&g, id), (3, 2));
            }
            "Incisor Steed" => {
                g.dev(DevOp::PlayerCounters {
                    player: A,
                    kind: CounterKind::Named("POISON".into()),
                    delta: 4,
                })
                .unwrap();
                let j = add(&mut g, A, mine, Battlefield);
                assert_eq!(pt(&g, id), (1, 4));
                g.dev(DevOp::PlayerCounters {
                    player: B,
                    kind: CounterKind::Named("POISON".into()),
                    delta: 3,
                })
                .unwrap();
                g.refresh();
                assert_eq!(pt(&g, id), (4, 4));
                del(&mut g, j);
                assert_eq!(pt(&g, id), (1, 4));
            }
            "Isleback Spawn" => {
                for len in (19..25).rev() {
                    let j = g.player(B).library[0];
                    del(&mut g, j);
                    assert_eq!(pt(&g, id), if len <= 20 { (8, 16) } else { (4, 8) });
                }
            }
            "Malignus" => {
                for (p, life, x) in [(A, 7, 20), (B, 3, 2), (B, 2, 1), (B, 1, 1), (B, 41, 21)] {
                    g.dev(DevOp::Life { player: p, life }).unwrap();
                    g.refresh();
                    assert_eq!(pt(&g, id), (x, x));
                }
            }
            "Marvin, Murderous Mimic" => {
                put(&mut g, db, B, "Prodigal Sorcerer", Battlefield);
                assert!(g.activated_of(id).is_empty());
                let j = put(&mut g, db, A, "Prodigal Sorcerer", Battlefield);
                assert_eq!(g.activated_of(id).len(), 1);
                del(&mut g, j);
                assert!(g.activated_of(id).is_empty());
            }
            "Nighthowler" => {
                assert_eq!(pt(&g, id), (1, 1));
                let k = add(&mut g, B, foe, Graveyard);
                assert_eq!(pt(&g, id), (2, 2));
                del(&mut g, k);
                assert_eq!(pt(&g, id), (1, 1));
            }
            "Primal Whisperer" => {
                let mut down = vec![];
                for i in 1..=2 {
                    let k = add(&mut g, A, src, Hand);
                    act(
                        &mut g,
                        Action::Cast {
                            card: k,
                            choices: Choices {
                                face_down: true,
                                ..Default::default()
                            },
                        },
                    );
                    pass(&mut g);
                    assert_eq!(pt(&g, id), (2 + i * 2, 2 + i * 2));
                    down.push(*g.battlefield.last().unwrap());
                }
                del(&mut g, down[0]);
                assert_eq!(pt(&g, id), (4, 4));
            }
            "Rampaging Ursaguana" => {
                attack(&mut g, &[bear], B);
                assert_eq!(pt(&g, id), (4, 4));
                next(&mut g);
                next(&mut g);
                attack(&mut g, &[id], B);
                next(&mut g);
                assert_eq!(pt(&g, id), (6, 6));
            }
            "Skymarcher Aspirant" => {
                assert!(!kw(&g, id, Flying));
                let k = add(&mut g, A, mine, Hand);
                cast(&mut g, k, vec![]);
                assert!(kw(&g, id, Flying));
                del(&mut g, bear);
                assert!(kw(&g, id, Flying));
            }
            "Skyward Spider" => {
                let k = put(&mut g, db, A, "Holy Strength", Hand);
                cast(&mut g, k, vec![Object(id)]);
                assert!(kw(&g, id, Flying));
                let j = find(&g, A, "Holy Strength");
                del(&mut g, j);
                assert!(!kw(&g, id, Flying));
            }
            "Tenacious Hunter" => {
                counters(&mut g, bear, CounterKind::M1M1, 1);
                assert!(kw(&g, id, Deathtouch));
                del(&mut g, bear);
                assert!(!kw(&g, id, Deathtouch));
            }
            "Thrun, Breaker of Silence" => {
                let k = put(&mut g, db, A, "Murder", Hand);
                cast(&mut g, k, vec![Object(id)]);
                assert!(g.battlefield.contains(&id));
                next(&mut g);
                act(&mut g, Action::Pass);
                let j = put(&mut g, db, A, "Murder", Hand);
                cast(&mut g, j, vec![Object(id)]);
                moved(&g, id, mtg_engine::Zone::Graveyard);
            }
            "Triton Wavebreaker" => {
                let k = put(&mut g, db, A, "Divination", Hand);
                cast(&mut g, k, vec![]);
                assert_eq!(pt(&g, id), (2, 2));
                let j = add(&mut g, A, k, Hand);
                cast(&mut g, j, vec![]);
                assert_eq!(pt(&g, id), (3, 3));
                next(&mut g);
                assert_eq!(pt(&g, id), (1, 1));
            }
            "Tromokratis" => {
                next(&mut g);
                advance(&mut g, None, |t| {
                    matches!(t.pending(), Decision::DeclareAttackers { .. })
                });
                act(
                    &mut g,
                    Action::DeclareAttackers {
                        attackers: vec![(foe, Player(A))],
                    },
                );
                assert!(kw(&g, id, Hexproof));
                advance(&mut g, None, |t| {
                    matches!(t.pending(), Decision::DeclareBlockers { .. })
                });
                act(
                    &mut g,
                    Action::DeclareBlockers {
                        blocks: vec![(id, foe)],
                    },
                );
                assert!(!kw(&g, id, Hexproof));
                next(&mut g);
                assert!(kw(&g, id, Hexproof));
            }
            "Walking Sarcophagus" => {
                setup(&mut g, db, "Mountain", A, 3);
                for _ in 0..3 {
                    let k = put(&mut g, db, A, "Shock", Hand);
                    cast(&mut g, k, vec![Player(B)]);
                }
                assert_eq!(g.speed(A), 2);
                assert_eq!(pt(&g, id), (2, 1));
            }
            "Armored Scrapgorger" => {
                counters(&mut g, id, CounterKind::Named("OIL".into()), 2);
                assert_eq!(pt(&g, id), (0, 3));
                for delta in [1, -1] {
                    counters(&mut g, id, CounterKind::Named("OIL".into()), delta);
                    assert_eq!(pt(&g, id), if delta == 1 { (3, 3) } else { (0, 3) });
                }
            }
            "Dragon's Rage Channeler" => {
                add(&mut g, A, land, Graveyard);
                add(&mut g, A, bear, Graveyard);
                put(&mut g, db, A, "Shock", Graveyard);
                assert!(!kw(&g, id, Flying));
                let k = add(&mut g, A, mine, Graveyard);
                assert!(kw(&g, id, Flying) && g.must_attack(id));
                assert_eq!(pt(&g, id), (3, 3));
                del(&mut g, k);
                assert!(!kw(&g, id, Flying) && !g.must_attack(id));
                assert_eq!(pt(&g, id), (1, 1));
            }
            "Dáin's Company" => {
                assert!(!kw(&g, id, Lifelink));
                let j = add(&mut g, A, id, Battlefield);
                assert!(kw(&g, id, Lifelink));
                del(&mut g, j);
                assert!(!kw(&g, id, Lifelink));
            }
            "Gaea's Liege" => {
                next(&mut g);
                next(&mut g);
                assert_eq!(pt(&g, id), (4, 4));
                attack(&mut g, &[id], B);
                assert_eq!(pt(&g, id), (1, 1));
                next(&mut g);
                assert_eq!(pt(&g, id), (4, 4));
            }
            "Jarad, Golgari Lich Lord" => {
                let old = pt(&g, id);
                add(&mut g, B, foe, Graveyard);
                assert_eq!(pt(&g, id), old);
                let j = add(&mut g, A, bear, Graveyard);
                assert_eq!(pt(&g, id), (old.0 + 1, old.1 + 1));
                del(&mut g, j);
                assert_eq!(pt(&g, id), old);
            }
            "Kiyomaro, First to Stand" => {
                assert!(!kw(&g, id, Vigilance));
                let k = add(&mut g, A, mine, Hand);
                assert!(kw(&g, id, Vigilance));
                assert_eq!(pt(&g, id), (4, 4));
                cast(&mut g, k, vec![]);
                assert_eq!(pt(&g, id), (3, 3));
                assert!(!kw(&g, id, Vigilance));
            }
            "Leonin Surveyor" => {
                for i in [true, false, true] {
                    assert_eq!(kw(&g, id, FirstStrike), i);
                    next(&mut g);
                }
            }
            "Pride of the Clouds" => {
                assert_eq!(pt(&g, id), (2, 2));
                add(&mut g, A, drake, Battlefield);
                assert_eq!(pt(&g, id), (3, 3));
                del(&mut g, drake);
                assert_eq!(pt(&g, id), (2, 2));
            }
            "Thassa, God of the Sea" => {
                for i in 1..=4 {
                    put(&mut g, db, A, "Fugitive Wizard", Battlefield);
                    assert_eq!(g.is_creature(id), i == 4);
                }
            }
            "Lairwatch Giant" => {
                let j = add(&mut g, B, foe, Battlefield);
                next(&mut g);
                advance(&mut g, None, |t| {
                    matches!(t.pending(), Decision::DeclareAttackers { .. })
                });
                act(
                    &mut g,
                    Action::DeclareAttackers {
                        attackers: vec![(foe, Player(A)), (j, Player(A))],
                    },
                );
                advance(&mut g, None, |t| {
                    matches!(t.pending(), Decision::DeclareBlockers { .. })
                });
                act(
                    &mut g,
                    Action::DeclareBlockers {
                        blocks: vec![(id, foe), (id, j)],
                    },
                );
                pass(&mut g);
                assert!(kw(&g, id, FirstStrike));
            }
            _ => unreachable!(),
        }
    }
}

fn split_second_kicker() {
use mtg_engine::{Action,Decision,PlayerId,Target,scenario,decision::Choices};
use serde_json::json;

 let mut db=mtgb_sa::catalog_db(&[]);
 let a=PlayerId(0);let b=PlayerId(1);
 for kicked in [false,true]{
 let fixture=serde_json::from_value(json!({"name":"Molten Disaster","players":[{"hand":["Molten Disaster"],"battlefield":["Mountain","Mountain","Mountain","Mountain"]},{"hand":["Shock"],"battlefield":["Mountain","Memnite","Wind Drake"]}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
 let mut g=scenario::build(&mut db,&fixture).unwrap();
 g.submit(a,Action::Cast{card:g.player(a).hand[0],choices:Choices{x:1,kicked,..Default::default()}}).unwrap();
 if g.pending().player()==Some(a){g.submit(a,Action::Pass).unwrap();}
 assert_eq!(g.pending().player(),Some(b));
 let x=Action::cast(g.player(b).hand[0],vec![Target::Player(a)]);
 assert_eq!(g.check_action(b,&x).is_ok(),!kicked);
 assert_eq!(g.legal_actions_of_card(b,g.player(b).hand[0]).iter().any(|a|matches!(a,Action::Cast{..})),!kicked);
 g.submit(b,Action::Pass).unwrap();
 assert_eq!(g.player(a).life,19);assert_eq!(g.player(b).life,19);
 assert_eq!(g.obj(g.player(b).graveyard[0]).card.name,"Memnite");
 assert!(g.battlefield.iter().any(|&j|g.obj(j).card.name=="Wind Drake"&&g.obj(j).damage==0));

 }
}

// The dedicated fixtures drive the transition (e.g. monstrosity, station,
// copied activated abilities) rather than inferring state from the reminder text.
fn field_condition(name: &str) -> bool {
    if !matches!(
        name,
        "Agent Frank Horrigan"
            | "Allosaurus Rider"
            | "Anax, Hardened in the Forge"
            | "Balan, Wandering Knight"
            | "Bhaal, Lord of Murder"
            | "Blood Baron of Vizkopa"
            | "Chillerpillar"
            | "Dark Impostor"
            | "Darkblade Agent"
            | "Dawnsire, Sunstar Dreadnought"
            | "Debris Field Crusher"
            | "Domesticated Hydra"
            | "Earth Rumble Wrestlers"
            | "Eidolon of Countless Battles"
            | "Erebos, Bleak-Hearted"
            | "Erebos, God of the Dead"
            | "Evolved Spinoderm"
            | "Exploration Broodship"
            | "Flaring Flame-Kin"
            | "Fledgling Dragon"
            | "Fleecemane Lion"
            | "Galvanic Alchemist"
            | "Heliod, God of the Sun"
            | "Heliod, Sun-Crowned"
            | "Hundred-Handed One"
            | "Iroas, God of Victory"
            | "Iron Man, Master of Machines"
            | "Iymrith, Desert Doom"
            | "Metallic Mimic"
            | "Myr Welder"
            | "Necrosquito"
            | "Necrotic Ooze"
            | "Patchwork Crawler"
            | "Purphoros, God of the Forge"
            | "Radha, Heart of Keld"
            | "Robaran Mercenaries"
            | "Shanna, Sisay's Legacy"
            | "Sisay, Weatherlight Captain"
            | "Skill Borrower"
            | "Skycat Sovereign"
            | "Stonewright"
            | "Swarmborn Giant"
            | "Synthesizer Labship"
            | "Territory Forge"
            | "Thassa, Deep-Dwelling"
            | "The Prismatic Piper"
            | "Thranduil, the Elvenking"
            | "Trawler Drake"
            | "Trazyn the Infinite"
            | "Treacherous Vampire"
            | "Treacherous Werewolf"
            | "Tuvasa the Sunlit"
            | "Vigilant Sentry"
            | "Xenagos, God of Revels"
    ) {
        return false;
    }
    if matches!(
        name,
        "Erebos, Bleak-Hearted"
            | "Erebos, God of the Dead"
            | "Heliod, God of the Sun"
            | "Heliod, Sun-Crowned"
            | "Purphoros, God of the Forge"
            | "Thassa, Deep-Dwelling"
            | "Xenagos, God of Revels"
            | "Bhaal, Lord of Murder"
            | "Dawnsire, Sunstar Dreadnought"
            | "Debris Field Crusher"
            | "Synthesizer Labship"
            | "Iymrith, Desert Doom"
            | "Sisay, Weatherlight Captain"
            | "Radha, Heart of Keld"
            | "Dark Impostor"
            | "Patchwork Crawler"
    ) {
        field_transition(name);
    }
    crate::field_tests::verify(name);
    true
}

fn field_transition(name: &str) {
    use mtg_engine::{
        card::{CounterKind, Keyword::*},
        DevOp, Zone,
    };
    let (devotion, pips) = match name {
        "Erebos, Bleak-Hearted" | "Erebos, God of the Dead" => ("B", 4),
        "Heliod, God of the Sun" | "Heliod, Sun-Crowned" => ("W", 4),
        "Purphoros, God of the Forge" => ("R", 4),
        "Thassa, Deep-Dwelling" => ("U", 4),
        "Xenagos, God of Revels" => ("G", 5),
        _ => ("", 0),
    };
    let mut db = catalog_db(&[
        "Name:Field Color\nManaCost:R U\nTypes:Legendary Enchantment",
        "Name:Field Relic\nManaCost:R\nTypes:Legendary Artifact",
    ]);
    let mut g = scenario::build(
        &mut db,
        &serde_json::from_value(json!({
            "name":name, "players":[
                {"battlefield":[name,"Island","Island","Swamp","Swamp","Mountain","Forest"],
                 "library":["Forest"],"graveyard":["Prodigal Pyromancer"]},
                {"battlefield":["Prodigal Pyromancer"],"library":["Forest"]}
            ], "start":{"turn":4,"active":0,"phase":"main1"}
        }))
        .unwrap(),
    )
    .unwrap();
    let id = g.battlefield[0];
    let view = |g: &Game| g.card_view(id);
    if pips > 0 {
        let body = match devotion {
            "W" => "Savannah Lions",
            "U" => "Wind Drake",
            "B" => "Walking Corpse",
            "R" => "Mons's Goblin Raiders",
            _ => "Runeclaw Bear",
        };
        for i in 0..=pips {
            assert_eq!(g.is_creature(id), i == pips, "{name} at {i} pips");
            if i < pips {
                g.create_card(A, db.get(body).unwrap(), Zone::Battlefield);
                g.refresh();
            }
        }
        return;
    }
    match name {
        "Bhaal, Lord of Murder" => {
            for life in [11, 10, 9, 11] {
                g.dev(DevOp::Life { player: A, life }).unwrap();
                g.refresh();
                assert_eq!(view(&g).keywords.contains(&Indestructible), life <= 10);
            }
        }
        "Dawnsire, Sunstar Dreadnought" | "Debris Field Crusher" | "Synthesizer Labship" => {
            let threshold = if name.starts_with("Dawn") {
                20
            } else if name.starts_with("Debris") {
                8
            } else {
                9
            };
            for (delta, enabled) in [(threshold - 1, false), (1, true), (-1, false)] {
                g.dev(DevOp::Counters {
                    card: id,
                    kind: CounterKind::Named("CHARGE".into()),
                    delta,
                })
                .unwrap();
                g.refresh();
                assert_eq!(g.is_creature(id), enabled, "{name}");
                assert_eq!(view(&g).keywords.contains(&Flying), enabled, "{name}");
                if name == "Synthesizer Labship" {
                    assert_eq!(view(&g).keywords.contains(&Vigilance), enabled);
                }
            }
        }
        "Iymrith, Desert Doom" => {
            for tapped in [true, false] {
                g.dev(DevOp::Tap { card: id, tapped }).unwrap();
                g.refresh();
                assert_eq!(
                    view(&g).keywords.iter().any(|k| matches!(k, Ward(_))),
                    !tapped
                );
            }
        }
        "Sisay, Weatherlight Captain" => {
            assert_eq!(view(&g).power, Some(2));
            for card in ["Field Color", "Field Relic"] {
                g.create_card(A, db.get(card).unwrap(), Zone::Battlefield);
                g.refresh();
                assert_eq!((view(&g).power, view(&g).toughness), (Some(4), Some(4)));
            }
        }
        "Radha, Heart of Keld" => {
            assert!(view(&g).keywords.contains(&FirstStrike));
            for _ in 0..64 {
                if g.active != A {
                    break;
                }
                let (who, a) = scenario::default_answer(&g).unwrap();
                g.submit(who, a).unwrap();
            }
            assert_eq!(g.active, PlayerId(1));
            assert!(!view(&g).keywords.contains(&FirstStrike));
        }
        "Dark Impostor" | "Patchwork Crawler" => {
            let b = PlayerId(1);
            let host = if name == "Dark Impostor" {
                g.battlefield[7]
            } else {
                g.player(A).graveyard[0]
            };
            let find = |g: &Game, target| {
                g.legal_actions_of_card(A,id).into_iter().find(|a|
                matches!(a,Action::Activate{choices,..} if choices.targets == vec![vec![target]]))
            };
            assert!(find(&g, Target::Player(b)).is_none());
            g.submit(A, find(&g, Target::Object(host)).unwrap())
                .unwrap();
            for player in [A, b] {
                g.submit(player, Action::Pass).unwrap();
            }
            g.submit(
                A,
                find(&g, Target::Player(b)).expect("inherited damage ability"),
            )
            .unwrap();
            for player in [A, b] {
                g.submit(player, Action::Pass).unwrap();
            }
            assert_eq!(g.player(b).life, 19);
            assert!(g.obj(id).tapped);
        }
        _ => unreachable!("{name}"),
    }
}
