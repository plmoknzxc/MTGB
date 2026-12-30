use crate::aurora_scope;
#[path = "support/anthem207.rs"]
mod anthem207;
mod support;
#[path="support/supplement_scope.rs"]
mod supplement_scope;
#[path="support/orbit_anthem.rs"]
mod orbit_anthem;
#[path="support/solar_anthem.rs"]
mod solar_anthem;
#[path="support/lunar_anthem.rs"]
mod lunar_anthem;
#[path="support/anthem199.rs"]
mod anthem199;
#[path="support/anthem198.rs"]
mod anthem198;
#[path="support/anthem197.rs"]
mod anthem197;
#[path="support/anthem193.rs"]
mod anthem193;
#[path="support/anthem194.rs"]
mod anthem194;
#[path="support/anthem195.rs"]
mod anthem195;
#[path="support/anthem191.rs"]
mod anthem191;
#[path="support/static_scope.rs"]
mod static_scope;

use mtg_engine::{scenario, Action, Decision, Game, ObjectId, PlayerId, Target};
use mtgb_sa::*;
use serde_json::json;
const A: PlayerId = PlayerId(0);

fn resolve(g: &mut Game) {
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!("{:?}", g.pending())
        };
        g.submit(player, Action::Pass).unwrap();
    }
}
fn cast(g: &mut Game, name: &str, targets: Vec<Target>) {
    let id = *g
        .player(A)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .unwrap();
    g.submit(A, Action::cast(id, targets))
        .unwrap_or_else(|e| panic!("{name}: {e}"));
}
fn check(g: &Game, id: ObjectId, base: (i32, i32), bonus: (i32, i32), name: &str) {
    let v = g.card_view(id);
    assert_eq!(
        (v.power, v.toughness),
        (Some(base.0 + bonus.0), Some(base.1 + bonus.1)),
        "{name} affecting {} {:?}",
        v.name,
        g.obj(id).owner
    );
}

// Expected membership comes from the printed subject and the known fixtures,
// never the engine's parsed affected filter.
fn matches_subject(rule: &str, mine: bool, traits: &[&str]) -> bool {
    if rule.contains("you control") && !mine || rule.contains("your opponents") && mine {
        return false;
    }
    let subject = rule.trim_start_matches("other ").trim_start_matches("all ");
    let key = subject.split_whitespace().next().unwrap();
    let tag = match key {
        "creatures" if rule.contains("with flying") => "flying",
        "creatures" => return true,
        "creature" if rule.starts_with("creature tokens") => "token",
        "elves" | "elf" => "elf",
        "warriors" => "warrior",
        "squirrels" => "squirrel",
        "artifact" | "multicolored" | "legendary" | "sliver" | "dragon" | "soldier" | "warrior"
        | "kithkin" | "white" | "green" | "black" => key,
        _ => panic!("unverified subject {rule}"),
    };
    traits.contains(&tag)
}

// These sources depend on a player milestone, an entry choice or a specific
// permanent state. Exercise those transitions and then remove the source.
fn dawn_anthem(db: &mut mtg_engine::CardDb, name: &str) -> bool {
    use mtg_engine::{card::Keyword::*, Step};
    const B: PlayerId = PlayerId(1);
    fn advance(g: &mut Game, ready: impl Fn(&Game) -> bool) {
        for _ in 0..180 {
            if ready(g) {
                return;
            }
            let (who, action) = scenario::default_answer(g).unwrap();
            g.submit(who, action).unwrap();
        }
        panic!("unsettled {:?}", g.pending());
    }
    fn settled(g: &Game) -> bool {
        matches!(g.pending(), Decision::Priority { player: A }) && g.stack.is_empty()
    }
    let mut hand = match name {
        "Fíli the Pathfinder" => vec!["Ornithopter", "Ornithopter", "Boomerang"],
        "Nadaar, Selfless Paladin" => vec!["Cloister Gargoyle"; 5],
        "Propagator Drone" => vec!["Walking Corpse", "Rumbling Baloth"],
        "Rhythm of the Wild" => vec!["Walking Corpse"; 3],
        "The Seriema" | "Tsagan, Raider Warlord" => vec![],
        _ => return false,
    };
    hand.extend([name, "Boomerang"]);
    let mut own = vec!["Runeclaw Bear", "Island", "Island", "Island", "Island", "Mountain",
        "Swamp", "Swamp", "Swamp", "Forest", "Forest", "Forest", "Forest", "Forest"];
    if name == "The Seriema" {
        own.push("Isamaru, Hound of Konda");
    }
    own.extend(["Plains"; 20]);
    let state = json!({"name":name,"players":[
        {"battlefield":own,"hand":hand,"library":vec!["Forest";12]},
        {"battlefield":["Runeclaw Bear","Isamaru, Hound of Konda"],"library":vec!["Island";12]}],
        "start":{"turn":3,"active":0,"phase":"main1"}});
    let mut g = scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap();
    let (ally, foe) = (g.battlefield[0], g.battlefield[own.len()]);
    let field = |g: &Game, n: &str| *g.battlefield.iter().find(|&&id|
        g.obj(id).controller == A && g.obj(id).card.name == n).unwrap();
    cast(&mut g, name, vec![]);
    advance(&mut g, settled);
    let src = field(&g, name);
    let bounce = |g: &mut Game| {
        cast(g, "Boomerang", vec![Target::Object(src)]);
        advance(g, settled);
        assert!(!g.battlefield.contains(&src));
    };
    match name {
        "Fíli the Pathfinder" | "Nadaar, Selfless Paladin" => {
            let fili = name == "Fíli the Pathfinder";
            // Dungeon rooms may independently put a +1/+1 counter on the ally.
            let check_ally = |g: &Game, bonus: i32| {
                let counters = g.obj(ally).counters.get(&mtg_engine::card::CounterKind::P1P1)
                    .copied().unwrap_or(0);
                check(g, ally, (2 + counters, 2 + counters), (bonus, bonus), name);
            };
            check_ally(&g, 0);
            for i in 1..=5 {
                cast(&mut g, if fili { "Ornithopter" } else { "Cloister Gargoyle" }, vec![]);
                advance(&mut g, settled);
                let active = if fili { i == 2 } else { g.dungeons_completed(A) == 1 };
                check_ally(&g, i32::from(active));
                check(&g, foe, (2, 2), (0, 0), name);
                if active {
                    break;
                }
            }
            if fili {
                // Once achieved, the story persists below the threshold.
                let artifact = field(&g, "Ornithopter");
                cast(&mut g, "Boomerang", vec![Target::Object(artifact)]);
                advance(&mut g, settled);
                assert!(!g.battlefield.contains(&artifact));
            } else {
                assert_eq!(g.dungeons_completed(A), 1);
            }
            check_ally(&g, 1);
            check(&g, src, (3, 3), (0, 0), name);
            bounce(&mut g);
            check_ally(&g, 0);
        }
        "Propagator Drone" => {
            let action = g.legal_actions_of_card(A, src).into_iter()
                .find(|a| matches!(a, Action::Activate { .. })).unwrap();
            g.submit(A, action).unwrap();
            advance(&mut g, settled);
            let token = *g.battlefield.iter().find(|&&id| g.obj(id).token).unwrap();
            assert!(g.card_view(token).keywords.contains(&Evolve));
            check(&g, token, (0, 1), (0, 0), name);
            cast(&mut g, "Walking Corpse", vec![]);
            advance(&mut g, settled);
            check(&g, token, (0, 1), (1, 1), name);
            assert!(!g.card_view(ally).keywords.contains(&Evolve));
            bounce(&mut g);
            assert!(!g.card_view(token).keywords.contains(&Evolve));
            cast(&mut g, "Rumbling Baloth", vec![]);
            advance(&mut g, settled);
            check(&g, token, (0, 1), (1, 1), name);
        }
        "Rhythm of the Wild" => {
            for i in 0..3 {
                if i == 2 {
                    bounce(&mut g);
                }
                let before = g.battlefield.clone();
                cast(&mut g, "Walking Corpse", vec![]);
                assert_eq!(g.spell_uncounterable(g.stack.last().unwrap().card.unwrap()), i != 2);
                if i != 2 {
                    advance(&mut g, |g| matches!(g.pending(), Decision::PickOptions { .. }));
                    g.submit(A, Action::PickOptions { picks: vec![i] }).unwrap();
                }
                advance(&mut g, settled);
                let entered = *g.battlefield.iter().find(|id| !before.contains(id)).unwrap();
                let bonus = i32::from(i == 0);
                check(&g, entered, (2, 2), (bonus, bonus), name);
                assert_eq!(g.card_view(entered).keywords.contains(&Haste), i == 1);
            }
        }
        "The Seriema" => {
            let dog = field(&g, "Isamaru, Hound of Konda");
            assert!(!g.card_view(dog).keywords.contains(&Indestructible));
            for creature in [dog, ally] {
                let action = g.legal_actions_of_card(A, src).into_iter().find(|a| {
                    matches!(a, Action::Activate { choices, .. }
                        if choices.tap.contains(&creature) || choices.cost_picks.iter().flatten().any(|&id| id == creature))
                }).unwrap();
                g.submit(A, action).unwrap();
                advance(&mut g, settled);
                assert!(g.obj(creature).tapped);
            }
            assert!(g.card_view(dog).keywords.contains(&Indestructible));
            assert!(!g.card_view(ally).keywords.contains(&Indestructible));
            bounce(&mut g);
            assert!(!g.card_view(dog).keywords.contains(&Indestructible));
        }
        "Tsagan, Raider Warlord" => {
            for speed in 2..=4 {
                assert!(!g.card_view(ally).keywords.contains(&FirstStrike));
                advance(&mut g, |g| g.active == A && matches!(g.pending(), Decision::DeclareAttackers { .. }));
                g.submit(A, Action::DeclareAttackers { attackers: vec![(ally, Target::Player(B))] }).unwrap();
                advance(&mut g, |g| g.step == Step::Main2 && settled(g));
                assert_eq!(g.speed(A), speed);
            }
            assert!(g.card_view(ally).keywords.contains(&FirstStrike));
            assert!(!g.card_view(foe).keywords.contains(&FirstStrike));
            assert!(!g.card_view(src).keywords.contains(&FirstStrike));
            bounce(&mut g);
            assert!(!g.card_view(ally).keywords.contains(&FirstStrike));
        }
        _ => unreachable!(),
    }
    true
}

#[test]
fn continuous_scope_and_source_removal() {
    let mut scoped = static_scope::db();
    let mut extra = anthem207::db();
    for p in CARDS {
        if let Some(case) = static_scope::scope(p.name).filter(|c| c.side != "self") {
            case.group(&mut scoped,p);
            support::record(p.name);
        }
    }
    let fixtures: &[(&str, &[&str])] = &[
        ("Trial Knight", &["white", "soldier", "kithkin"]),
        ("Trial Machine", &["artifact", "flying", "dragon"]),
        ("Trial Elf", &["elf", "green", "warrior"]),
        ("Trial Hive", &["sliver", "black"]),
        (
            "Trial Hero",
            &["legendary", "white", "green", "multicolored"],
        ),
        ("Trial Bear", &[]),
        ("Trial Squirrel", &["squirrel"]),
    ];
    let mut db = catalog_db(&[
        "Name:Trial Knight\nManaCost:W\nTypes:Creature Kithkin Soldier\nPT:8/8",
        "Name:Trial Machine\nManaCost:1\nTypes:Artifact Creature Dragon\nPT:8/8\nK:Flying",
        "Name:Trial Elf\nManaCost:G\nTypes:Creature Elf Warrior\nPT:8/8",
        "Name:Trial Hive\nManaCost:B\nTypes:Creature Sliver\nPT:8/8",
        "Name:Trial Hero\nManaCost:G W\nTypes:Legendary Creature Human\nPT:8/8",
        "Name:Trial Bear\nManaCost:R\nTypes:Creature Bear\nPT:8/8",
        "Name:Trial Squirrel\nManaCost:1\nTypes:Creature Squirrel\nPT:8/8",
    ]);
    let mut count = 0;
    for card in CARDS.iter().filter(|c| {
        // Commander count, Spiders, attack state, draft notes, shoe counters or Attraction count.
        // variant_effects::table_effects is mandatory for each of these names.
        if matches!(c.name, "Champions of Archery" | "Ishkanah, Broodmother" | "The Muckslinger Gang" | "Noble Banneret" | "Shoe Tree" | "Spinnerette, Arachnobat") { return false; }
        if c.name.starts_with("A-") || crate::catalog_combat::eclipse::dfc(c) {return c.face_script(false).lines().any(|line|
            line.starts_with("S:Mode$ Continuous | Affected$ Creature") && line.contains(" | AddPower$ ")
                && !line.contains("AffectedZone$") && !line.contains("Creature.EnchantedBy") && !line.contains("Creature.EquippedBy"));}
        // Both faces and the resolved permanent are exercised by atlas_resolution.
        // The solved case, level band and unlocked Room are exercised
        // with their actual transitions in mosaic_levels and mosaic_split.
        if matches!(c.name, "Case of the Gateway Express" | "Kabira Vindicator"
            | "Solitary Study // Endless Corridor") {return false;}
        // terra_perm tests both Siege choices and Toxrill's per-slime scaling.
        if matches!(c.name, "Frostcliff Siege" | "Toxrill, the Corrosive") { return false; }
        if matches!(c.name, "An Unexpected Party" | "Hildibrand Manderville" | "Kellan, the Fae-Blooded" | "Pollen-Shield Hare" | "The Arkenstone") { return false; }
        static_scope::scope(c.name).is_none() && !c.chain.is_some_and(|v|v.event=="continuous") && c.script.contains("S:Mode$ Continuous | Affected$ Creature")
            && !c.script.contains("Creature.EnchantedBy")
            && (!c.script.contains("Creature.EquippedBy") || c.name == "Hexgold Hoverwings")
            && c.script.contains(" | AddPower$ ")
    }) {
        if card.name.starts_with("A-") {
            crate::catalog_combat::eclipse::alchemy(&mut db,card.name);
            support::record(card.name);
            count+=1;
            continue;
        }
        if crate::catalog_combat::eclipse::dfc(card) {
            crate::catalog_combat::eclipse::anthem(&mut db,card.name);
            support::record(card.name);
            count+=1;
            continue;
        }
        if crate::catalog_combat::crest217::anthem(&mut db,card.name) {
            support::record(card.name);
            count += 1;continue;
        }
        if crate::peak_tests::contains(card.name) && crate::catalog_combat::peak::anthem(&mut db,card.name) {
            support::record(card.name);
            count+=1; continue;
        }
        let name = card.name;
        // Test each continuous effect with a matching creature and the relevant board state.
        if matches!(name,
            "Balthor the Defiled"
                | "Don Andres, the Renegade"
                | "Forsaken Monument"
                | "Gauntlet of Power"
                | "Intrepid Adversary"
                | "Mikaeus, the Unhallowed"
                | "Myr Galvanizer"
                | "Righteous Valkyrie"
                | "Ruxa, Patient Professor"
                | "Soulcatchers' Aerie"
                | "Thrull Champion"
                | "Tolsimir Wolfblood"
        ) {
            crate::mesa_tests::trigger::supplement(&mut db, name);
            support::record(name);
            count += 1;
            continue;
        }
        if matches!(name,
            "Adaptive Automaton"
                | "Banner of Kinship"
                | "Crescendo of War"
                | "Criminal Past"
                | "Ichorplate Golem"
                | "Immerwolf"
                | "Lifecraft Engine"
                | "Morophon, the Boundless"
                | "Necromancer's Magemark"
                | "Silver-Fur Master"
        ) {
            crate::mesa_tests::verify(name);
            support::record(name);
            count += 1;
            continue;
        }
        if field_anthem(name, false) {
            support::record(name);
            count += 1;
            continue;
        }
        if boundaries208::verify_210(&mut db, name, false) || boundaries208::verify(&mut db, name) {
            support::record(name);
            count += 1;
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("202")) && (anthem207::verify(&mut extra,name) || aurora_scope::verify(name) || supplement_scope::verify(name,"effect:CreatureAnthem") || lunar_anthem::verify(name) || dawn_anthem(&mut db, name)) {
            support::record(name);
            count+=1;
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("201")) {
            solar_anthem::verify(name);
            support::record(name);
            count+=1;
            continue;
        }
        if orbit_anthem::handles(name) {
            orbit_anthem::verify(&mut db, name);
            support::record(name);
            count+=1;
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("199")) {
            anthem199::verify(&mut db, name);
            support::record(name);
            count+=1;
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("198")) {
            anthem198::verify(&mut db,name);
            support::record(name);
            count+=1;
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("197")) {
            anthem197::verify(&mut db,name);
            support::record(name);
            count+=1;
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("196")) {
            river_anthem(&mut db,name);
            support::record(name);
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("195")) {
            anthem195::verify(&mut db, name);
            support::record(name);
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("194")) {
            anthem194::verify(&mut db, name);
            support::record(name);
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("193")) {
            anthem193::verify(&mut db, name);
            support::record(name);
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("191")) {
            anthem191::verify(&mut db, name);
            support::record(name);
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("190")) {
            stride_anthem(&mut db,name);
            support::record(name);
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("189")) {
            conditional_group(&mut db,name);
            support::record(name);
            continue;
        }
        let field = |prefix: &str| card.script.lines().find_map(|l| l.strip_prefix(prefix));
        let text = field("Oracle:")
            .unwrap()
            .split(r"\n").find(|line| line.contains(" get ")).expect(name)
            .trim_end_matches('.')
            .to_lowercase();
        let (rule, delta) = text.strip_prefix("during your turn, ").unwrap_or(&text).split_once(" get ").unwrap();
        let delta=delta.split(" and have ").next().unwrap();
        let (p, t) = delta.split_once('/').unwrap();
        let bonus = (p.parse().unwrap(), t.parse().unwrap());
        let theirs: Vec<_> = fixtures.iter().map(|(n, _)| *n).collect();
        let mut own = theirs.clone();
        for unit in field("ManaCost:").unwrap().split_whitespace() {
            own.extend(match unit {
                "W" => vec!["Plains"],
                "U" => vec!["Island"],
                "B" => vec!["Swamp"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                n => vec!["Forest"; n.parse().unwrap()],
            });
        }
        own.extend(["Island", "Island", "Forest", "Plains"]);
        let state=serde_json::from_value(json!({"name":name,"players":[
          {"hand":[name,"Call of the Conclave","Boomerang"],"battlefield":own,"library":["Island","Plains"]},
          {"battlefield":theirs,"library":["Island","Island"]}],
          "start":{"turn":2,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(&mut db, &state).unwrap();
        let creatures: Vec<_> = g
            .battlefield
            .iter()
            .filter_map(|&id| {
                let (_, tags) = fixtures.iter().find(|(n, _)| *n == g.obj(id).card.name)?;
                Some((id, matches_subject(rule, g.obj(id).owner == A, tags)))
            })
            .collect();
        assert_eq!(creatures.len(), fixtures.len() * 2);
        // The two token scopes need an actual token on the opposing side too.
        if rule.starts_with("creature tokens") {
            let reverse=serde_json::from_value(json!({"name":name,"players":[
              {"hand":["Call of the Conclave"],"battlefield":["Forest","Plains"],"library":["Island"]},
              {"battlefield":[name],"library":["Island"]}],
              "start":{"turn":2,"active":0,"phase":"main1"}})).unwrap();
            let mut other = scenario::build(&mut db, &reverse).unwrap();
            cast(&mut other, "Call of the Conclave", vec![]);
            resolve(&mut other);
            let token = *other
                .battlefield
                .iter()
                .find(|&&id| other.obj(id).token)
                .unwrap();
            check(
                &other,
                token,
                (3, 3),
                if matches_subject(rule, false, &["token"]) {
                    bonus
                } else {
                    (0, 0)
                },
                name,
            );
        } else {
            assert!(creatures.iter().any(|(_, hit)| *hit), "{name}");
        }
        cast(&mut g, name, vec![]);
        for &(id, _) in &creatures {
            check(&g, id, (8, 8), (0, 0), name);
        }
        resolve(&mut g);
        if name=="Angel of Invention" {
            for _ in 0..10 {
                if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) {break}
                if let Decision::PickOptions{player,..}=g.pending(){
                    g.submit(player,Action::PickOptions{picks:vec![1]}).unwrap();
                }else{let (p,a)=scenario::default_answer(&g).unwrap();g.submit(p,a).unwrap();}
            }
            let servos:Vec<_>=g.battlefield.iter().copied().filter(|&o|g.obj(o).token).collect();
            assert_eq!(servos.len(),2);
            for o in servos {check(&g,o,(1,1),(1,1),name);}
        }
        let src = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == name)
            .unwrap();
        if let Some(pt) = field("PT:") {
            let (p, t) = pt.split_once('/').unwrap();
            let mut tags = Vec::new();
            for ty in field("Types:").unwrap().split_whitespace() {
                tags.push(ty.to_lowercase());
            }
            for (color, tag) in [("G", "green"), ("B", "black"), ("W", "white")] {
                if field("ManaCost:").unwrap().contains(color) {
                    tags.push(tag.to_string());
                }
            }
            let traits: Vec<_> = tags.iter().map(String::as_str).collect();
            let own_bonus = if rule.starts_with("other ") || !matches_subject(rule, true, &traits) {
                (0, 0)
            } else {
                bonus
            };
            check(
                &g,
                src,
                (p.parse().unwrap(), t.parse().unwrap()),
                own_bonus,
                name,
            );
        }
        cast(&mut g, "Call of the Conclave", vec![]);
        resolve(&mut g);
        let late = *g.battlefield.iter().rev().find(|&&id| g.obj(id).token).unwrap();
        check(
            &g,
            late,
            (3, 3),
            // Earl adds the Squirrel type to the newly made Centaur before the anthem applies.
            if name == "Earl of Squirrel" || matches_subject(rule, true, &["token", "green"]) {
                bonus
            } else {
                (0, 0)
            },
            name,
        );
        cast(&mut g, "Boomerang", vec![Target::Object(src)]);
        for &(id, hit) in &creatures {
            check(&g, id, (8, 8), if hit { bonus } else { (0, 0) }, name);
        }
        resolve(&mut g);
        assert!(!g.battlefield.contains(&src));
        for &(id, _) in &creatures {
            check(&g, id, (8, 8), (0, 0), name);
        }
        check(&g, late, (3, 3), (0, 0), name);
        support::record(name);
        count += 1;
    }
    assert!(count > 0);
}

#[test]
fn keyword_scope_and_source_removal() {
    // Independent actors for each trait ensure a subtype cannot accidentally
    // match a color or all artifacts. Late entrants pay their actual costs.
    let mut scoped = static_scope::db();
    let mut extra = anthem207::db();
    let samples = [
        ("Trial Sliver", "sliver", "U", "Creature Sliver"),
        ("Trial Cleric", "cleric", "W", "Creature Human Cleric"),
        (
            "Trial Machine",
            "artifact",
            "1",
            "Artifact Creature Construct",
        ),
        ("Trial Red", "red", "R", "Creature Goblin"),
        ("Trial Green", "green", "G", "Creature Bear"),
        ("Trial Black", "black", "B", "Creature Zombie"),
    ];
    let scripts = samples.map(|(name, _, cost, types)| {
        format!("Name:{name}\nManaCost:{cost}\nTypes:{types}\nPT:2/2")
    });
    let mut db = catalog_db(&scripts.each_ref().map(String::as_str));
    let mut count = 0;
    for card in CARDS.iter().filter(|p| {
        // Keyword grants depend on a draft record, a visit or an Attraction threshold.
        // variant_effects::table_effects is mandatory for each of these names.
        if matches!(p.name, "Noble Banneret" | "Soul Swindler" | "Spinnerette, Arachnobat") { return false; }
        if p.name.starts_with("A-") || crate::catalog_combat::eclipse::dfc(p) {return p.face_script(false).lines().any(|line|
            line.starts_with("S:Mode$ Continuous | Affected$ Creature") && line.contains(" | AddKeyword$ ")
                && !line.contains("AffectedZone$") && !line.contains("Creature.EnchantedBy") && !line.contains("Creature.EquippedBy"));}
        // Both faces and the resolved permanent are exercised by atlas_resolution.
        // mosaic_split and mosaic_prepare exercise the unlock and prepared conditions.
        if matches!(p.name, "Dazzling Theater // Prop Room" | "Vigorbloom Vanguard") {return false;}
        // terra_perm checks the token, transformed Incubator and chosen-mode predicates in play.
        if matches!(p.name, "Brudiclad, Telchor Engineer" | "Frostcliff Siege" | "Phyrexian Awakening") { return false; }
        if matches!(p.name, "Great Ugly-Looking Goblin") { return false; }
        if p.chain.is_some_and(|v|v.event=="continuous") {return false;}
        p.script.lines().any(|line| {
            // This fixture checks battlefield permanents. Hand-only casting
            // permissions (e.g. Yeva) are tested by the GreenFlash scenario.
            line.starts_with("S:Mode$ Continuous | Affected$ Creature")
                && !line.contains(" | AffectedZone$ Hand |")
                && line.contains(" | AddKeyword$ ")
                && !line.contains("Creature.EnchantedBy")
                && !line.contains("Creature.EquippedBy")
        })
    }) {
        if card.name.starts_with("A-") {
            crate::catalog_combat::eclipse::alchemy(&mut db,card.name);
            support::record(card.name);
            count+=1;
            continue;
        }
        if crate::catalog_combat::eclipse::dfc(card) {
            crate::catalog_combat::eclipse::anthem(&mut db,card.name);
            support::record(card.name);
            count+=1;
            continue;
        }
        if crate::catalog_combat::crest217::anthem(&mut db,card.name) {
            support::record(card.name);
            count += 1;continue;
        }
        if crate::peak_tests::contains(card.name) && crate::catalog_combat::peak::anthem(&mut db,card.name) {
            support::record(card.name);
            count+=1; continue;
        }
        let name = card.name;
        // Test each continuous effect with a matching creature and the relevant board state.
        if matches!(name,
            "Angrath, Captain of Chaos"
                | "Anikthea, Hand of Erebos"
                | "Artillery Enthusiast"
                | "Don Andres, the Renegade"
                | "Fear of Ridicule"
                | "Frost Fair Lure Fish"
                | "Herigast, Erupting Nullkite"
                | "Kindred Boon"
                | "Lo and Li, Twin Tutors"
                | "Mikaeus, the Unhallowed"
                | "Nahiri, Storm of Stone"
                | "Purphoros, Bronze-Blooded"
                | "Roshan, Hidden Magister"
                | "Skrelv's Hive"
                | "Tezzeret, Master of the Bridge"
                | "Zur, Eternal Schemer"
        ) {
            crate::mesa_tests::trigger::supplement(&mut db, name);
            support::record(name);
            count += 1;
            continue;
        }
        if matches!(name,
            "Aragorn, Hornburg Hero"
                | "Arcus Acolyte"
                | "Badgermole"
                | "Bramblewood Paragon"
                | "Criminal Past"
                | "Curse of Hospitality"
                | "Karrthus, Tyrant of Jund"
                | "Sephara, Sky's Blade"
                | "Serra's Emissary"
                | "Vexyr, Ich-Tekik's Heir"
                | "Zombie Master"
        ) {
            crate::mesa_tests::verify(name);
            support::record(name);
            count += 1;
            continue;
        }
        if field_anthem(name, true) {
            support::record(name);
            count += 1;
            continue;
        }
        if boundaries208::verify_210(&mut db, name, true) || boundaries208::verify(&mut db, name) {
            support::record(name);
            count += 1;
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("202")) && (anthem207::verify(&mut extra,name) || aurora_scope::verify(name) || supplement_scope::verify(name,"effect:ContinuousKeywords") || lunar_anthem::verify(name) || dawn_anthem(&mut db, name)) {
            support::record(name);
            count+=1;
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("201")) {
            solar_anthem::verify(name);
            support::record(name);
            count+=1;
            continue;
        }
        if orbit_anthem::handles(name) {
            orbit_anthem::verify(&mut db, name);
            support::record(name);
            count+=1;
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("199")) {
            anthem199::verify(&mut db, name);
            support::record(name);
            count+=1;
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("198")) {
            anthem198::verify(&mut db,name);
            support::record(name);
            count+=1;
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("197")) {
            anthem197::verify(&mut db,name);
            support::record(name);
            count+=1;
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("196")) {
            river_anthem(&mut db,name);
            support::record(name);
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("195")) {
            anthem195::verify(&mut db, name);
            support::record(name);
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("194")) {
            anthem194::verify(&mut db, name);
            support::record(name);
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("193")) {
            anthem193::verify(&mut db, name);
            support::record(name);
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("191")) {
            anthem191::verify(&mut db, name);
            support::record(name);
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("190")) {
            stride_anthem(&mut db,name);
            support::record(name);
            continue;
        }
        if card.chain.is_some_and(|c|c.target.ends_with("189")) {
            conditional_group(&mut db,name);
            support::record(name);
            continue;
        }
        if let Some(case) = static_scope::scope(name) {
            case.group(&mut scoped,card);
            support::record(name);
            continue;
        }
        let oracle = card.script.split_once("Oracle:").unwrap().1.to_lowercase();
        if name=="Sublime Archangel" {
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":name,"players":[
               {"hand":["Boomerang"],"battlefield":[name,"Trial Red","Island","Island"],"library":["Island"]},
               {"battlefield":["Trial Green"],"library":["Forest"]}],"start":{"turn":2,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let ids=g.battlefield.clone();
            let exalted=|g:&Game,o|g.characteristics(o).keywords.contains(&mtg_engine::card::Keyword::Exalted);
            assert!(exalted(&g,ids[0])&&exalted(&g,ids[1])&&!exalted(&g,ids[4]));
            cast(&mut g,"Boomerang",vec![Target::Object(ids[0])]);
            resolve(&mut g);
            assert!(!exalted(&g,ids[1]));
            support::record(name);count+=1;continue;
        }
        if matches!(name,"Ajani's Anguish"|"Smellerbee, Rebel Fighter"|"Hit It!"|"Regisaur Alpha") {
            use mtg_engine::card::Keyword;
            let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":name,"players":[
               {"hand":["Boomerang"],"battlefield":[name,"Trial Red","Colossal Dreadmaw","Island","Island"]},
               {"battlefield":["Trial Red"]}],"start":{"turn":2,"active":0,"phase":"main1"}})).unwrap()).unwrap();
            let ids=g.battlefield.clone();
            let keyword=if name=="Ajani's Anguish"{Keyword::Trample}else{Keyword::Haste};
            let has=|g:&Game,i:usize|g.card_view(ids[i]).keywords.contains(&keyword);
            assert_eq!(has(&g,1),name!="Regisaur Alpha");
            assert!(has(&g,2));
            assert!(!has(&g,5));
            cast(&mut g,"Boomerang",vec![Target::Object(ids[0])]);
            resolve(&mut g);
            assert!(!has(&g,1));
            assert_eq!(has(&g,2),name=="Ajani's Anguish");
            support::record(name);count+=1;continue;
        }
        if matches!(name,"Ainok Bond-Kin"|"Pridemalkin"|"Duskshell Crawler") {
            let state=serde_json::from_value(json!({"name":name,"players":[
                {"battlefield":[name,"Runeclaw Bear","Runeclaw Bear","Forest","Forest","Island","Island"],"hand":["Battlegrowth","Battlegrowth","Boomerang"]},
                {"battlefield":["Runeclaw Bear"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
            let mut g=scenario::build(&mut db,&state).unwrap();
            let ids=g.battlefield.clone();
            let granted=if name=="Ainok Bond-Kin"{mtg_engine::card::Keyword::FirstStrike}else{mtg_engine::card::Keyword::Trample};
            let strike=|g:&Game,id|g.characteristics(id).keywords.contains(&granted);
            for &id in &ids {assert!(!strike(&g,id));}
            for &id in &[ids[1],ids[7]] {
                cast(&mut g,"Battlegrowth",vec![Target::Object(id)]);
                resolve(&mut g);
                assert_eq!(g.obj(id).counters[&mtg_engine::card::CounterKind::P1P1],1);
            }
            assert!(strike(&g,ids[1]) && !strike(&g,ids[2]) && !strike(&g,ids[7]));
            cast(&mut g,"Boomerang",vec![Target::Object(ids[0])]);
            resolve(&mut g);
            assert!(!g.battlefield.contains(&ids[0]));
            assert!(!strike(&g,ids[1]));
            support::record(name);
            count+=1;
            continue;
        }
        let (subject, words) = oracle.split_once(" have ").unwrap();
        // The quoted activated ability is tested separately from vigilance.
        let words = if name == "Inga and Esika" {
            words.split_once(" and \"{t}:").unwrap().0
        } else {
            words
        };
        let subject=if name=="Street Riot"{"creatures you control"}else{subject};
        let mut expected: Vec<_> = words
            .split('.')
            .next()
            .unwrap()
            .split(" and ")
            .map(|s| s.replace(' ', ""))
            .collect();
        expected.sort();
        let local = subject.contains("you control");
        let scope = subject
            .trim_start_matches("all ")
            .split_whitespace()
            .next()
            .unwrap();
        let hits = |tag: &str| scope == "creatures" || scope == tag;
        let late = samples.iter().find(|s| hits(s.1)).unwrap().0;
        let theirs = samples.map(|s| s.0);
        let mut own = theirs.to_vec();
        own.extend([
            "Island", "Island", "Island", "Forest", "Plains", "Swamp", "Mountain",
        ]);
        for symbol in card.script.lines().nth(1).unwrap()[9..].split_whitespace() {
            own.extend(match symbol {
                "W" => vec!["Plains"],
                "U" => vec!["Island"],
                "R" => vec!["Mountain"],
                "G" => vec!["Forest"],
                "B" => vec!["Swamp"],
                n => vec!["Forest"; n.parse().unwrap()],
            });
        }
        let state = serde_json::from_value(json!({"name":name,"players":[
            {"hand":[name,late,"Boomerang"],"battlefield":own,"library":["Plains"]},
            {"battlefield":theirs,"library":["Plains"]}],
            "start":{"turn":2,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = scenario::build(&mut db, &state).unwrap();
        let check_board = |g: &Game, active: bool| {
            for &id in &g.battlefield {
                let v = g.card_view(id);
                let Some(sample) = samples.iter().find(|s| s.0 == v.name) else {
                    continue;
                };
                let affected = active && (!local || v.controller == A) && hits(sample.1);
                if name == "Inga and Esika" && v.controller == A && !g.summoning_sick_for_abilities(id) && !g.obj(id).tapped {
                    assert_eq!(!g.legal_mana_actions(A, &|o| o == id).is_empty(), active);
                }
                let mut actual: Vec<_> = v
                    .keywords
                    .iter()
                    .map(|k| format!("{k:?}").to_lowercase())
                    .collect();
                actual.sort();
                if affected {
                    assert_eq!(actual, expected, "{name} {}", v.name);
                } else {
                    assert!(actual.is_empty(), "{name} {} {actual:?}", v.name);
                }
                let power=2+i32::from(affected && name=="Street Riot");
                assert_eq!((v.power, v.toughness), (Some(power), Some(2)));
            }
        };
        cast(&mut g, name, vec![]);
        if name=="Maelstrom Wanderer" {support::resolve_double_cascade(&mut g);}
        check_board(&g, false);
        resolve(&mut g);
        check_board(&g, true);
        let src = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == name)
            .unwrap();
        let previous = g.battlefield.clone();
        cast(&mut g, late, vec![]);
        resolve(&mut g);
        let new = *g
            .battlefield
            .iter()
            .find(|id| !previous.contains(id))
            .unwrap();
        check_board(&g, true);
        assert_eq!(
            g.attack_candidates().contains(&new),
            expected.iter().any(|s| s == "haste"),
            "{name}"
        );
        cast(&mut g, "Boomerang", vec![Target::Object(src)]);
        check_board(&g, true);
        resolve(&mut g);
        assert!(!g.battlefield.contains(&src));
        assert!(!g.attack_candidates().contains(&new));
        check_board(&g, false);
        support::record(name);
        count += 1;
    }
    assert!(count > 0);
    println!("Checked {count} continuous keyword sources");
}

#[test]
fn double_strike_and_lifelink_change_both_life_totals() {
    let mut db = catalog_db(&[]);
    let state = serde_json::from_value(json!({"name":"combat grant","players":[
        {"battlefield":["Savannah Lions", "True Conviction"],"library":["Forest"]},
        {"library":["Forest"]}],"start":{"turn":2,"active":0,"phase":"main1"}}))
    .unwrap();
    let mut g = scenario::build(&mut db, &state).unwrap();
    let lion = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == "Savannah Lions")
        .unwrap();
    let mut life = vec![];
    for _ in 0..80 {
        let totals = (g.player(A).life, g.player(PlayerId(1)).life);
        if life.last() != Some(&totals) {
            life.push(totals);
        }
        if g.step == mtg_engine::Step::Main2 {
            break;
        }
        let (who, action) = if matches!(g.pending(), Decision::DeclareAttackers { player: A, .. }) {
            (
                A,
                Action::DeclareAttackers {
                    attackers: vec![(lion, Target::Player(PlayerId(1)))],
                },
            )
        } else {
            scenario::default_answer(&g).unwrap()
        };
        g.submit(who, action).unwrap();
    }
    assert_eq!(life, [(20, 20), (22, 18), (24, 16)]);
    support::record("True Conviction");
}

#[test]
fn stacked_sources_and_zero_toughness_after_removal() {
    let mut db = catalog_db(&[]);
    let state = serde_json::from_value(json!({
        "name":"anthem layers","players":[
            {"hand":["Boomerang","Boomerang"], "battlefield":["Savannah Lions","Glorious Anthem",
                "Glorious Anthem","Island","Island","Island","Island"],"library":["Plains"]},
            {"battlefield":["Dread of Night"],"library":["Swamp"]}],
        "start":{"turn":2,"active":0,"phase":"main1"}
    }))
    .unwrap();
    let mut g = scenario::build(&mut db, &state).unwrap();
    let lion = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == "Savannah Lions")
        .unwrap();
    for remaining in [2, 1] {
        let source = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == "Glorious Anthem")
            .unwrap();
        cast(&mut g, "Boomerang", vec![Target::Object(source)]);
        check(
            &g,
            lion,
            (2, 1),
            (remaining - 1, remaining - 1),
            "before resolution",
        );
        resolve(&mut g);
        assert_eq!(g.battlefield.contains(&lion), remaining == 2);
    }
    assert!(g
        .player(A)
        .graveyard
        .iter()
        .any(|&id| g.obj(id).card.name == "Savannah Lions"));
}

// Vary the affected permanent, controller and the presence of the source independently.
fn conditional_group(db: &mut mtg_engine::CardDb, name: &str) {
    use mtg_engine::card::Keyword;
    let combat = matches!(
        name,
        "Gruul War Chant" | "Nobilis of War" | "Windbrisk Raptor"
    );
    let mut own = vec![
        name,
        "Watchwolf",
        "Runeclaw Bear",
        "Island",
        "Island",
        "Memnite",
        "Memnite",
        "Memnite",
    ];
    if name == "Hold the Gates" {
        own.push("Azorius Guildgate");
    }
    own.extend(["Forest","Forest"]);
    let mut g = scenario::build(
        db,
        &serde_json::from_value(json!({"name":name,"players":[
 {"hand":["Boomerang","Battlegrowth","Battlegrowth"],"battlefield":own,"library":["Island","Forest"]},
 {"battlefield":["Watchwolf"],"library":["Island","Forest"]}],
 "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap(),
    )
    .unwrap();
    let ids = g.battlefield.clone();
    let (src, one, two, other) = (ids[0], ids[1], ids[2], *ids.last().unwrap());
    let counter = matches!(
        name,
        "Trollbred Guardian" | "Inspiring Paladin" | "Sapphire Drake" | "Training Regimen"
    );
    if counter {
        for id in [one, other] {
            cast(&mut g, "Battlegrowth", vec![Target::Object(id)]);
            resolve(&mut g);
        }
    }
    let global = matches!(name, "Divine Sacrament" | "Sulfur Elemental");
    let (p, t, k) = match name {
        "Gruul War Chant" => (1, 0, Some(Keyword::Menace)),
        "Nobilis of War" => (2, 0, None),
        "Windbrisk Raptor" => (0, 0, Some(Keyword::Lifelink)),
        "Urabrask the Hidden" | "Fires of Yavimaya" | "Maze Rusher" => (0, 0, Some(Keyword::Haste)),
        "Jor Kadeen, the Prevailer" => (3, 0, None),
        "Memorial Team Leader" => (1, 0, None),
        "Divine Sacrament" => (1, 1, None),
        "Sulfur Elemental" => (1, -1, None),
        "Inquisitor Greyfax" => (1, 0, Some(Keyword::Vigilance)),
        "Hold the Gates" => (0, 1, Some(Keyword::Vigilance)),
        "Inspiring Paladin" => (0, 0, Some(Keyword::FirstStrike)),
        "Maze Glider" | "Sapphire Drake" => (0, 0, Some(Keyword::Flying)),
        "Trollbred Guardian" | "Training Regimen" | "Ghalta the Unstoppable" => {
            (0, 0, Some(Keyword::Trample))
        }
        "Brave the Sands" => (0, 0, Some(Keyword::Vigilance)),
        _ => panic!("missing scope for {name}"),
    };
    let both = !(combat || counter || global || matches!(name, "Maze Glider" | "Maze Rusher"));
    let verify = |g: &Game, present: bool| {
        for (id, base, affected) in [
            (one, 3 + i32::from(counter), true),
            (two, 2, both),
            (other, 3 + i32::from(counter), global),
        ] {
            let hit = present && affected;
            check(g, id, (base, base), if hit { (p, t) } else { (0, 0) }, name);
            if let Some(ability) = &k {
                assert_eq!(
                    g.card_view(id).keywords.contains(ability),
                    hit,
                    "{name} {id:?}"
                );
            }
        }
    };
    if combat {
        verify(&g, false);
        for _ in 0..25 {
            if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                break;
            }
            let (pl, a) = scenario::default_answer(&g).unwrap();
            g.submit(pl, a).unwrap();
        }
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(one, Target::Player(PlayerId(1)))],
            },
        )
        .unwrap();
    }
    verify(&g, true);
    cast(&mut g, "Boomerang", vec![Target::Object(src)]);
    resolve(&mut g);
    assert!(!g.battlefield.contains(&src));
    verify(&g, false);
}

// These effects depend on the subject's characteristics, commander designation
// or a non-battlefield source. Hold an opposing copy as a control.
fn stride_anthem(db: &mut mtg_engine::CardDb, name: &str) {
    use mtg_engine::card::Keyword::*;
    let (ally, delta, keys) = match name {
        "Alela, Artful Provocateur" => ("Wind Drake", (1, 0), vec![]),
        "Arvad the Cursed" => ("Wilson, Refined Grizzly", (2, 2), vec![]),
        "Bloodsworn Steward" => ("Eager Cadet", (2, 2), vec![Haste]),
        "Celestial Crusader" => ("Eager Cadet", (1, 1), vec![]),
        "Giant Ankheg" => ("Runeclaw Bear", (0, 0), vec![Trample]),
        "Krang, Utrom Warlord" => (
            "Memnite",
            (0, 0),
            vec![Flying, Trample, Indestructible, Haste],
        ),
        "Kwende, Pride of Femeref" => ("Youthful Knight", (0, 0), vec![DoubleStrike]),
        "Ravos, Soultender" => ("Runeclaw Bear", (1, 1), vec![]),
        "The Wandering Rescuer" => ("Runeclaw Bear", (0, 0), vec![Hexproof]),
        "Thraben Watcher" => ("Runeclaw Bear", (1, 1), vec![Vigilance]),
        "Valor" => ("Runeclaw Bear", (0, 0), vec![FirstStrike]),
        _ => panic!("untested scope {name}"),
    };
    let grave = name == "Valor";
    let build = |db: &mut mtg_engine::CardDb, on: bool| {
        let mut field = vec![ally, "Plains"];
        let gy = if on && grave { vec![name] } else { vec![] };
        if on && !grave {
            field.push(name);
        }
        let mut game = scenario::build(
            db,
            &serde_json::from_value(json!({"name":name,
        "players":[{"battlefield":field,"graveyard":gy,"hand":["Memnite"]},{"battlefield":[ally]}],
        "start":{"turn":3,"active":0,"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap();
        if name == "Bloodsworn Steward" {
            game.seat.commanders.push((A, game.battlefield[0]));
        }
        if name == "The Wandering Rescuer" {
            for i in [0, field.len()] {
                let id = game.battlefield[i];
                std::sync::Arc::make_mut(&mut game.objects[id.0 as usize]).tapped = true;
            }
        }
        game.submit(A, Action::cast(game.player(A).hand[0], vec![]))
            .unwrap();
        game
    };
    let mut game = build(db, true);
    let control = build(db, false);
    let verify = |g: &Game, active: bool| {
        for side in [A, PlayerId(1)] {
            let view = |g: &Game| {
                g.card_view(
                    *g.battlefield
                        .iter()
                        .find(|&&c| g.obj(c).controller == side && g.obj(c).card.name == ally)
                        .unwrap(),
                )
            };
            let hit = active && (side == A || name == "Celestial Crusader");
            let current = view(g);
            let base = view(&control);
            assert_eq!(
                (
                    current.power.unwrap() - base.power.unwrap(),
                    current.toughness.unwrap() - base.toughness.unwrap()
                ),
                if hit { delta } else { (0, 0) },
                "{name}"
            );
            for k in &keys {
                assert_eq!(current.keywords.contains(k), hit, "{name}: {k:?}");
            }
        }
    };
    verify(&game, true);
    let src = if grave {
        game.player(A).graveyard[0]
    } else {
        game.battlefield[2]
    };
    if grave {
        game.players[0].graveyard.clear();
    } else {
        game.battlefield.retain(|&c| c != src);
    }
    std::sync::Arc::make_mut(&mut game.objects[src.0 as usize]).zone = mtg_engine::Zone::Exile;
    game.players[0].exile.push(src);
    resolve(&mut game);
    verify(&game, false);
}

// Distinguish conditional anthems from unconditional team-wide bonuses.
// Neither controller, source, nor counter identity can be inferred from Oracle text alone.
fn river_anthem(db: &mut mtg_engine::CardDb, name: &str) {
    use mtg_engine::card::{CounterKind, Keyword::*};
    let mark = matches!(name, "Fencer's Magemark" | "Guardian's Magemark");
    let hound = name == "Gate Hound";
    let combat = name == "Ferocity of the Wilds";
    let mut ours = vec![
        "Runeclaw Bear",
        "Island",
        "Island",
        "Mountain",
        "Plains",
        "Plains",
        "Plains",
    ];
    let hagra = name == "Hagra Constrictor";
    if !mark && !hagra {
        ours.push(name)
    }
    if hagra {
        ours.push("Swamp")
    }
    let hand = if mark || hagra {
        vec!["Boomerang", name]
    } else if hound {
        vec!["Boomerang", "Holy Strength"]
    } else {
        vec!["Boomerang"]
    };
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":name,
    "players":[{"battlefield":ours,"life":5,"hand":hand,"graveyard":vec!["Forest";7],"library":["Island"]},
               {"battlefield":["Runeclaw Bear"],"library":["Forest"]}],
    "start":{"active":0,"turn":5,"phase":"main1"}})).unwrap()).unwrap();
    let ally = g.battlefield[0];
    let foe = *g.battlefield.last().unwrap();
    let counters = matches!(
        name,
        "Dominion Supervisor" | "Drix Fatemaker" | "Hagra Constrictor"
    );
    if counters {
        if hagra {
            cast(&mut g, name, vec![]);
            resolve(&mut g);
        }
        for id in [ally, foe] {
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
                .counters
                .insert(CounterKind::P1P1, 1);
        }
        g.refresh();
    }
    if mark || hound {
        let target = if mark { ally } else { g.battlefield[7] };
        cast(
            &mut g,
            if mark { name } else { "Holy Strength" },
            vec![Target::Object(target)],
        );
        resolve(&mut g);
    }
    let src = if mark || hagra {
        *g.battlefield.last().unwrap()
    } else {
        g.battlefield[7]
    };
    if combat {
        for _ in 0..24 {
            if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                break;
            }
            let (p, a) = scenario::default_answer(&g).unwrap();
            g.submit(p, a).unwrap();
        }
        g.submit(
            A,
            Action::DeclareAttackers {
                attackers: vec![(ally, Target::Player(PlayerId(1)))],
            },
        )
        .unwrap();
    }
    for active in [true, false] {
        if !active {
            cast(&mut g, "Boomerang", vec![Target::Object(src)]);
            resolve(&mut g);
            assert!(!g.battlefield.contains(&src));
        }
        for id in [ally, foe] {
            let own = id == ally;
            let base = if counters { 3 } else { 2 };
            let (delta, key) = match name {
                "Dominion Supervisor" | "Drix Fatemaker" => ((0, 0), Some(Trample)),
                "Hagra Constrictor" => ((0, 0), Some(Menace)),
                "Fencer's Magemark" => ((1, 1), Some(FirstStrike)),
                "Guardian's Magemark" | "Gideon's Resolve" => ((1, 1), None),
                "Gate Hound" => ((0, 0), Some(Vigilance)),
                "Gavony Ironwright" => ((1, 4), None),
                "Homicidal Seclusion" => ((3, 1), Some(Lifelink)),
                "Meishin, the Mind Cage" | "Mindwhisker" => ((-1, 0), None),
                "Ferocity of the Wilds" => ((1, 0), Some(Trample)),
                _ => panic!("missing group {name}"),
            };
            let hit = active
                && match name {
                    "Meishin, the Mind Cage" => true,
                    "Mindwhisker" => !own,
                    _ => own,
                };
            check(&g, id, (base, base), if hit { delta } else { (0, 0) }, name);
            if let Some(key) = key {
                assert_eq!(
                    g.card_view(id).keywords.contains(&key),
                    hit,
                    "{name} {key:?}"
                );
            }
        }
    }
}

// Separate edge cases for conditional effects and permissions that cannot be
// represented by the generic single-clause parser above.
#[allow(dead_code, unused_imports)]
mod boundaries208 {
    pub(super) fn verify_210(db: &mut mtg_engine::CardDb, n: &str, keywords: bool) -> bool {
        let legend = match n {
            "Adventurers' Guildhouse" => "Ayumi, the Last Visitor",
            "Cathedral of Serra" => "Hawkeye, Clint Barton",
            "Mountain Stronghold" => "Marhault Elsdragon",
            "Seafarer's Quay" | "Unholy Citadel" => "Riven Turnbull",
            "Zinnia, Valley's Voice" => {
                let mut g = board(db);
                let card = put(&mut g, db, A, n, Hand);
                cast(&mut g, card, vec![]);
                let source = find(&g, A, n);
                if keywords {
                    let spell = put(&mut g, db, A, "Runeclaw Bear", Hand);
                    let paid = Action::Cast {
                        card: spell,
                        choices: Choices {
                            optional_costs: vec![0],
                            ..Default::default()
                        },
                    };
                    assert!(g.check_action(A, &paid).is_ok());
                    let mut trial = g.clone();
                    act(&mut trial, paid.clone());
                    pass(&mut trial);
                    let copies = tokens(&trial, A);
                    assert_eq!(copies.len(), 1);
                    assert_eq!(trial.obj(copies[0]).card.name, "Runeclaw Bear");
                    assert_eq!(pt(&trial, copies[0]), (1, 1));
                    g.dev(DevOp::Remove { card: source }).unwrap();
                    g.refresh();
                    assert!(g.check_action(A, &paid).is_err());
                    cast(&mut g, spell, vec![]);
                    assert!(tokens(&g, A).is_empty());
                } else {
                    assert_eq!(pt(&g, source), (2, 3));
                    put(&mut g, db, B, "Fugitive Wizard", Battlefield);
                    assert_eq!(pt(&g, source), (2, 3));
                    let friend = put(&mut g, db, A, "Fugitive Wizard", Battlefield);
                    assert_eq!(pt(&g, source), (3, 3));
                    g.dev(DevOp::Remove { card: friend }).unwrap();
                    g.refresh();
                    assert_eq!(pt(&g, source), (2, 3));
                }
                return true;
            }
            _ => return false,
        };
        let mut g = board(db);
        let ally = put(&mut g, db, A, legend, Battlefield);
        let rival = put(&mut g, db, B, legend, Battlefield);
        let wrong = put(
            &mut g,
            db,
            A,
            if legend == "Hawkeye, Clint Barton" {
                "Riven Turnbull"
            } else {
                "Hawkeye, Clint Barton"
            },
            Battlefield,
        );
        let nonlegend = put(
            &mut g,
            db,
            A,
            match n {
                "Adventurers' Guildhouse" => "Runeclaw Bear",
                "Cathedral of Serra" => "Savannah Lions",
                "Mountain Stronghold" => "Goblin Piker",
                "Seafarer's Quay" => "Wind Drake",
                _ => "Walking Corpse",
            },
            Battlefield,
        );
        let bands = |g: &Game, id| {
            g.chars(id)
                .keywords
                .iter()
                .any(|k| matches!(k, Keyword::BandsWithOther(_)))
        };
        assert!(!bands(&g, ally));
        let src = put(&mut g, db, A, n, Battlefield);
        assert!(bands(&g, ally));
        for id in [rival, wrong, nonlegend] {
            assert!(!bands(&g, id));
        }
        g.dev(DevOp::Remove { card: src }).unwrap();
        g.refresh();
        assert!(!bands(&g, ally));
        true
    }
    fn verify_209(db: &mut mtg_engine::CardDb, n: &str) -> bool {
        use Keyword::*;
        if !matches!(
            n,
            "Cultist of the Absolute"
                | "Kaheera, the Orphanguard"
                | "Long-Forgotten Gohei"
                | "Mirror Box"
                | "Graywater's Fixer"
                | "Masked Gorgon"
                | "Tannuk, Steadfast Second"
                | "Blast-Furnace Hellkite"
        ) {
            return false;
        }
        let mut g = board(db);
        let bear = find(&g, A, "Runeclaw Bear");
        let foe = find(&g, B, "Rumbling Baloth");
        let src = put(&mut g, db, A, n, Hand);
        cast(&mut g, src, vec![]);
        let id = find(&g, A, n);
        match n {
            "Kaheera, the Orphanguard" | "Long-Forgotten Gohei" => {
                let cat = n.starts_with("Kaheera");
                let host = if cat {
                    "Savannah Lions"
                } else {
                    "Accursed Spirit"
                };
                let h = put(&mut g, db, A, host, Hand);
                let k = put(&mut g, db, B, host, Battlefield);
                cast(&mut g, h, vec![]);
                let j = find(&g, A, host);
                let orig = pt(&g, k);
                assert_eq!(pt(&g, j), (orig.0 + 1, orig.1 + 1));
                assert_eq!(kw(&g, j, Vigilance), cat);
                assert!(!kw(&g, k, Vigilance));
                del(&mut g, id);
                assert_eq!(pt(&g, j), orig);
                assert!(!kw(&g, j, Vigilance));
            }
            "Cultist of the Absolute" => {
                let c = g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
                cast(&mut g, c, vec![]);
                let h = find(&g, A, "Isamaru, Hound of Konda");
                assert_eq!(pt(&g, h), (5, 5));
                assert!(kw(&g, h, Flying) && kw(&g, h, Deathtouch) && !kw(&g, bear, Flying));
                del(&mut g, id);
                assert_eq!(pt(&g, h), (2, 2));
                assert!(!kw(&g, h, Flying) && !kw(&g, h, Deathtouch));
                assert!(!g.chars(h).keywords.iter().any(|k| matches!(k, Ward(_))));
            }
            "Mirror Box" => {
                let j = add(&mut g, A, bear, Battlefield);
                let k = add(&mut g, B, bear, Battlefield);
                assert_eq!(pt(&g, j), (3, 3));
                assert_eq!(pt(&g, k), (2, 2));
                del(&mut g, id);
                assert_eq!(pt(&g, j), (2, 2));
                assert_eq!(pt(&g, bear), (2, 2));
            }
            "Graywater's Fixer" => {
                let j = put(&mut g, db, A, "Royal Assassin", Graveyard);
                let k = add(&mut g, A, bear, Graveyard);
                let active = |g: &Game, x| {
                    g.legal_actions_of_card(A, x)
                        .iter()
                        .any(|a| matches!(a, Action::Activate { .. }))
                };
                assert!(active(&g, j) && !active(&g, k));
                del(&mut g, id);
                assert!(!active(&g, j));
            }
            "Masked Gorgon" => {
                let j = put(&mut g, db, B, "Savannah Lions", Battlefield);
                let k = put(&mut g, db, B, "Walking Corpse", Battlefield);
                assert!(!g.can_block(id, j) && !g.can_block(id, foe) && g.can_block(id, k));
                let h = put(&mut g, db, A, "Korozda Gorgon", Battlefield);
                assert!(!g.can_block(h, j));
                del(&mut g, id);
                assert!(g.can_block(h, j));
            }
            "Tannuk, Steadfast Second" => {
                let h = add(&mut g, A, bear, Hand);
                cast(&mut g, h, vec![]);
                let k = *g
                    .battlefield
                    .iter()
                    .find(|&&x| x != bear && g.obj(x).card.name == "Runeclaw Bear")
                    .unwrap();
                assert!(g.attack_candidates().contains(&k) && kw(&g, k, Haste));
                assert!(!kw(&g, foe, Haste));
                del(&mut g, id);
                assert!(!g.attack_candidates().contains(&k) && !kw(&g, k, Haste));
            }
            "Blast-Furnace Hellkite" => {
                assert!(!kw(&g, bear, DoubleStrike));
                attack(&mut g, &[bear], B);
                assert!(kw(&g, bear, DoubleStrike));
                del(&mut g, id);
                assert!(!kw(&g, bear, DoubleStrike));
            }
            _ => unreachable!(),
        }
        true
    }
    pub(super) fn verify(db: &mut mtg_engine::CardDb, n: &str) -> bool {
        if verify_209(db, n) {
            return true;
        }
        if !matches!(
            n,
            "Ascendant Evincar"
                | "Bayek of Siwa"
                | "Caged Sun"
                | "Curse of Death's Hold"
                | "Dormant Sliver"
                | "Dregscape Sliver"
                | "Gauntlet of Might"
                | "Grand Architect"
                | "Guildpact Greenwalker"
                | "Ivory Guardians"
                | "Lumen-Class Frigate"
                | "Neyali, Suns' Vanguard"
                | "Reaper King"
                | "Scion of Draco"
                | "Sedge Sliver"
                | "Sedris, the Traitor King"
                | "Solemn Doomguide"
                | "Soraya the Falconer"
                | "Sunken City"
                | "Tesak, Judith's Hellhound"
                | "The Fire Crystal"
                | "Timber Protector"
                | "Undead Warchief"
                | "Vanguard of the Restless"
                | "Verdeloth the Ancient"
                | "We Ride at Dawn"
                | "Young Deathclaws"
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
        use Keyword::*;
        let mut g = board(db);
        let bear = find(&g, A, "Runeclaw Bear");
        let mine = find(&g, A, "Memnite");
        let foe = find(&g, B, "Rumbling Baloth");
        let drake = find(&g, B, "Wind Drake");
        let src = put(&mut g, db, A, n, Hand);
        let target = if n == "Curse of Death's Hold" {
            vec![Player(B)]
        } else {
            vec![]
        };
        cast(&mut g, src, target);
        let id = find(&g, A, n);
        match n {
            "Bayek of Siwa" | "The Fire Crystal" | "Tesak, Judith's Hellhound" => {
                let bayek = n == "Bayek of Siwa";
                let key = if bayek { DoubleStrike } else { Haste };
                if n.starts_with("Tesak") {
                    counters(&mut g, mine, CounterKind::P1P1, 1);
                }
                assert!(kw(&g, mine, key.clone()));
                assert_eq!(kw(&g, bear, key.clone()), n == "The Fire Crystal");
                assert!(!kw(&g, foe, key.clone()));
                del(&mut g, id);
                assert!(!kw(&g, mine, key.clone()) && !kw(&g, bear, key));
            }
            "Scion of Draco" => {
                let mut tests = vec![];
                for (host, key) in [
                    ("Walking Corpse", Lifelink),
                    ("Savannah Lions", Vigilance),
                    ("Goblin Piker", FirstStrike),
                    ("Fugitive Wizard", Hexproof),
                    ("Runeclaw Bear", Trample),
                ] {
                    let j = put(&mut g, db, A, host, Battlefield);
                    assert!(kw(&g, j, key.clone()));
                    tests.push((j, key));
                }
                assert!(!kw(&g, foe, Trample) && !kw(&g, drake, Hexproof));
                del(&mut g, id);
                for (j, k) in tests {
                    assert!(!kw(&g, j, k));
                }
            }
            "Dregscape Sliver"
            | "Sedris, the Traitor King"
            | "Solemn Doomguide"
            | "Young Deathclaws" => {
                let h = match n {
                    "Dregscape Sliver" => "Sentinel Sliver",
                    "Solemn Doomguide" => "Fugitive Wizard",
                    _ => "Walking Corpse",
                };
                let j = put(&mut g, db, A, h, Graveyard);
                let alt = add(&mut g, A, bear, Graveyard);
                let has = |t: &Game, x| {
                    t.legal_actions_of_card(A, x)
                        .iter()
                        .any(|a| matches!(a, Action::Activate { .. }))
                };
                assert!(has(&g, j));
                assert_eq!(
                    has(&g, alt),
                    matches!(n, "Sedris, the Traitor King" | "Young Deathclaws")
                );
                del(&mut g, id);
                assert!(!has(&g, j) && !has(&g, alt));
            }
            "Dormant Sliver" => {
                let j = put(&mut g, db, A, "Sentinel Sliver", Battlefield);
                let k = put(&mut g, db, B, "Sentinel Sliver", Battlefield);
                assert!(kw(&g, j, Defender) && kw(&g, k, Defender) && !kw(&g, bear, Defender));
                del(&mut g, id);
                assert!(!kw(&g, j, Defender) && !kw(&g, k, Defender));
            }
            "Ivory Guardians" => {
                let red = put(&mut g, db, B, "Goblin Piker", Battlefield);
                let j = add(&mut g, A, id, Battlefield);
                assert_eq!(pt(&g, j), (5, 5));
                del(&mut g, id);
                assert_eq!(pt(&g, j), (4, 4));
                del(&mut g, red);
                assert_eq!(pt(&g, j), (3, 3));
            }
            "Ascendant Evincar" => {
                let k = put(&mut g, db, B, "Walking Corpse", Battlefield);
                assert_eq!(pt(&g, k), (3, 3));
                assert_eq!(pt(&g, bear), (1, 1));
                assert_eq!(pt(&g, foe), (3, 3));
                del(&mut g, id);
                assert_eq!(pt(&g, k), (2, 2));
                assert_eq!(pt(&g, bear), (2, 2));
                assert_eq!(pt(&g, foe), (4, 4));
            }
            "Curse of Death's Hold" => {
                let j = add(&mut g, B, foe, Battlefield);
                assert_eq!(pt(&g, bear), (2, 2));
                assert_eq!(pt(&g, j), (3, 3));
                assert_eq!(pt(&g, drake), (1, 1));
                del(&mut g, id);
                assert_eq!(pt(&g, j), (4, 4));
                assert_eq!(pt(&g, drake), (2, 2));
            }
            "Lumen-Class Frigate" => {
                counters(&mut g, id, CounterKind::Named("CHARGE".into()), 2);
                assert_eq!(pt(&g, bear), (3, 3));
                let j = add(&mut g, A, bear, Battlefield);
                assert_eq!(pt(&g, j), (3, 3));
                assert_eq!(pt(&g, foe), (4, 4));
                del(&mut g, id);
                assert_eq!(pt(&g, j), (2, 2));
                assert_eq!(pt(&g, bear), (2, 2));
            }
            "Caged Sun" => {
                let hosts = [
                    "Savannah Lions",
                    "Fugitive Wizard",
                    "Walking Corpse",
                    "Goblin Piker",
                    "Runeclaw Bear",
                ];
                let mut cards = vec![];
                for h in hosts {
                    cards.push(put(&mut g, db, A, h, Battlefield));
                }
                let old: Vec<_> = cards.iter().map(|&x| pt(&g, x)).collect();
                del(&mut g, id);
                assert_eq!(
                    cards
                        .iter()
                        .zip(old)
                        .filter(|(&j, b)| pt(&g, j) == (b.0 - 1, b.1 - 1))
                        .count(),
                    1
                );
            }
            "Neyali, Suns' Vanguard" => {
                g.dev(DevOp::Token {
                    owner: A,
                    def: g.obj(bear).card.clone(),
                    count: 2,
                })
                .unwrap();
                next(&mut g);
                next(&mut g);
                let ts = tokens(&g, A);
                attack(&mut g, &[ts[0]], B);
                assert!(kw(&g, ts[0], DoubleStrike) && !kw(&g, ts[1], DoubleStrike));
                del(&mut g, id);
                assert!(!kw(&g, ts[0], DoubleStrike));
            }
            "Vanguard of the Restless" => {
                let j = put(&mut g, db, A, "Accursed Spirit", Battlefield);
                assert_eq!(pt(&g, j), (3, 2));
                let c = g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
                cast(&mut g, c, vec![]);
                assert_eq!(pt(&g, j), (4, 3));
                del(&mut g, id);
                assert_eq!(pt(&g, j), (3, 2));
            }
            "We Ride at Dawn" => {
                let j = put(&mut g, db, A, "Savannah Lions", Battlefield);
                let k = put(&mut g, db, A, "Isamaru, Hound of Konda", Hand);
                let a = Action::Cast {
                    card: k,
                    choices: Choices {
                        tap_to_pay: vec![j],
                        ..Default::default()
                    },
                };
                let mut off = g.clone();
                del(&mut off, id);
                assert!(off.submit(A, a.clone()).is_err());
                act(&mut g, a);
                pass(&mut g);
                assert!(g.obj(j).tapped);
            }
            "Guildpact Greenwalker" => {
                let k = put(&mut g, db, A, "Watchwolf", Battlefield);
                let old = g.chars(k).keywords.clone();
                del(&mut g, id);
                assert!(old.iter().any(|q| format!("{q:?}").starts_with("Ward")));
                assert!(!g
                    .chars(k)
                    .keywords
                    .iter()
                    .any(|q| format!("{q:?}").starts_with("Ward")));
            }
            _ => {
                let (h, base, boost, global) = match n {
                    "Timber Protector" => ("Treefolk Seedlings", None, (1, 1), false),
                    "Undead Warchief" => ("Walking Corpse", Some((2, 2)), (2, 1), false),
                    "Sedge Sliver" => ("Sentinel Sliver", Some((2, 2)), (1, 1), false),
                    "Grand Architect" => ("Fugitive Wizard", Some((1, 1)), (1, 1), false),
                    "Sunken City" => ("Fugitive Wizard", Some((1, 1)), (1, 1), true),
                    "Gauntlet of Might" => ("Goblin Piker", Some((2, 1)), (1, 1), true),
                    "Soraya the Falconer" => ("Storm Crow", Some((1, 2)), (1, 1), true),
                    "Reaper King" => ("Scarecrow", None, (1, 1), false),
                    "Verdeloth the Ancient" => ("Treefolk Seedlings", None, (1, 1), true),
                    _ => unreachable!(),
                };
                let j = put(&mut g, db, A, h, Battlefield);
                let k = put(&mut g, db, B, h, Battlefield);
                let old = pt(&g, j);
                let opp = pt(&g, k);
                del(&mut g, id);
                if let Some(base) = base {
                    assert_eq!(pt(&g, j), base);
                }
                let x = pt(&g, j);
                let y = pt(&g, k);
                assert_eq!(old, (x.0 + boost.0, x.1 + boost.1));
                assert_eq!(
                    opp,
                    if global {
                        (y.0 + boost.0, y.1 + boost.1)
                    } else {
                        y
                    }
                );
            }
        }
    }
}

// These effects depend on choices, zones, counters, or the attacking state,
// which the simple printed-word matcher does not model.
fn field_anthem(name: &str, keyword: bool) -> bool {
    let covered = if keyword {
        matches!(
            name,
            "Chronicle of Victory"
                | "Cinnamon, Seasoned Steed"
                | "Cover of Darkness"
                | "Gideon's Memorial"
                | "Heliod, God of the Sun"
                | "Iroas, God of Victory"
                | "K-9, Mark I"
                | "Oviya, Automech Artisan"
                | "Radiant Destiny"
                | "Sliver Gravemother"
                | "Solitary Defiance"
                | "Steely Resolve"
                | "Uncivil Unrest"
                | "Varolz, the Scar-Striped"
        )
    } else {
        matches!(
            name,
            "Brass Herald"
                | "Chronicle of Victory"
                | "Door of Destinies"
                | "Engineered Plague"
                | "Etchings of the Chosen"
                | "Goblin Shrine"
                | "Hall of Triumph"
                | "Heraldic Banner"
                | "Icon of Ancestry"
                | "Inspiring Leader"
                | "Instruments of War"
                | "Jodah, the Unifier"
                | "Kemba, Kha Enduring"
                | "Legion's Initiative"
                | "M.O.D.O.K."
                | "Mad Auntie"
                | "Obelisk of Urd"
                | "Patchwork Banner"
                | "Plague Engineer"
                | "Radiant Destiny"
                | "Rally the Ranks"
                | "Renewed Solidarity"
                | "Shared Triumph"
                | "Skeleton Crew"
                | "Vanquisher's Banner"
        )
    };
    if !covered {
        return false;
    }
    if matches!(
        name,
        "Cinnamon, Seasoned Steed"
            | "Gideon's Memorial"
            | "Heliod, God of the Sun"
            | "K-9, Mark I"
            | "Legion's Initiative"
            | "M.O.D.O.K."
            | "Oviya, Automech Artisan"
            | "Skeleton Crew"
            | "Varolz, the Scar-Striped"
    ) {
        field_scope_change(name);
    }
    crate::field_tests::verify(name);
    true
}

fn field_scope_change(name: &str) {
    use mtg_engine::card::Keyword::*;
    use mtg_engine::DevOp;
    let mut db = catalog_db(&[
        "Name:Field Snack\nManaCost:R W\nTypes:Artifact Creature Food Skeleton\nPT:3/3",
        "Name:Field Scout\nManaCost:R\nTypes:Legendary Creature Pirate\nPT:3/3",
    ]);
    let mut g = scenario::build(&mut db, &serde_json::from_value(json!({
        "name":name, "players":[
            {"hand":["Boomerang"], "graveyard":["Runeclaw Bear"],
             "battlefield":[name,"Field Snack","Field Scout","Island","Island","Forest","Forest"],
             "library":["Forest"]},
            {"battlefield":["Field Snack"], "library":["Mountain"]}
        ],"start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap()).unwrap();
    let (src, snack, scout, foe) = (
        g.battlefield[0],
        g.battlefield[1],
        g.battlefield[2],
        g.battlefield[7],
    );
    let ward = |g: &Game, id| {
        g.card_view(id)
            .keywords
            .iter()
            .any(|k| matches!(k, Ward(_)))
    };
    let mut sample = snack;
    match name {
        "Oviya, Automech Artisan" => {
            assert!(!g.card_view(snack).keywords.contains(&Trample));
            for _ in 0..16 {
                if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                    break;
                }
                let (p, a) = scenario::default_answer(&g).unwrap();
                g.submit(p, a).unwrap();
            }
            g.submit(
                A,
                Action::DeclareAttackers {
                    attackers: vec![(snack, Target::Player(PlayerId(1)))],
                },
            )
            .unwrap();
        }
        "Gideon's Memorial" => {
            g.dev(DevOp::Token {
                owner: A,
                def: db.token("w_1_1_soldier").unwrap(),
                count: 1,
            })
            .unwrap();
            g.refresh();
            sample = *g.battlefield.iter().find(|&&id| g.obj(id).token).unwrap();
        }
        "K-9, Mark I" => {
            let mut tapped = g.clone();
            tapped
                .dev(DevOp::Tap {
                    card: src,
                    tapped: true,
                })
                .unwrap();
            tapped.refresh();
            assert!(!ward(&tapped, scout));
        }
        _ => {}
    }
    for present in [true, false] {
        let body = |id| {
            (
                g.card_view(id).power.unwrap(),
                g.card_view(id).toughness.unwrap(),
            )
        };
        let has = |id, k| g.card_view(id).keywords.contains(&k);
        let bonus = i32::from(present);
        match name {
            "Cinnamon, Seasoned Steed" => {
                assert_eq!(has(snack, Horsemanship), present);
                assert!(!has(scout, Horsemanship) && !has(foe, Horsemanship));
            }
            "Gideon's Memorial" => {
                assert_eq!(body(sample), (1 + bonus, 1));
                assert_eq!(has(sample, Vigilance), present);
                assert!(!has(snack, Vigilance));
            }
            "Heliod, God of the Sun" => {
                assert_eq!(has(snack, Vigilance), present);
                assert!(!has(foe, Vigilance));
            }
            "K-9, Mark I" => {
                assert_eq!(ward(&g, scout), present);
                assert!(!ward(&g, snack));
            }
            "Legion's Initiative" => {
                assert_eq!(body(snack), (3 + bonus, 3 + bonus));
                assert_eq!(body(scout), (3 + bonus, 3));
                assert_eq!(body(foe), (3, 3));
            }
            "M.O.D.O.K." => {
                assert_eq!(body(snack), (3, 3));
                assert_eq!(body(foe), (3 - bonus, 3 - bonus));
            }
            "Oviya, Automech Artisan" => {
                assert_eq!(has(snack, Trample), present);
                assert!(!has(scout, Trample));
            }
            "Skeleton Crew" => {
                assert_eq!(body(snack), (3 + bonus, 3 + bonus));
                assert_eq!(body(scout), body(snack));
                assert_eq!(body(foe), (3, 3));
            }
            "Varolz, the Scar-Striped" => {
                let bear = g.player(A).graveyard[0];
                let scavenge = g
                    .legal_actions_of_card(A, bear)
                    .into_iter()
                    .any(|a| matches!(a, Action::Activate { .. }));
                assert_eq!(scavenge, present);
            }
            _ => unreachable!("{name}"),
        }
        if present {
            cast(&mut g, "Boomerang", vec![Target::Object(src)]);
            resolve(&mut g);
            assert!(!g.battlefield.contains(&src));
        }
    }
}
