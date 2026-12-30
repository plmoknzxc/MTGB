mod support;

use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId};
use serde_json::json;
use mtgb_sa::*;
const A: PlayerId = PlayerId(0);

fn land(c: &str) -> &'static str {
    match c {
        "W" => "Plains",
        "U" => "Island",
        "B" => "Swamp",
        "R" => "Mountain",
        "G" => "Forest",
        _ => panic!("unknown {c}"),
    }
}
fn setup(db: &mut CardDb, board: &[&str], hand: &[&str]) -> Game {
    let s = serde_json::from_value(json!({"name":"mana choices","players":[
    {"battlefield":board,"hand":hand,"library":vec!["Forest";8]},
    {"library":["Island","Island"]}],"start":{"turn":2,"active":0,"phase":"main1"}}))
    .unwrap();
    scenario::build(db, &s).unwrap()
}

// Threshold and blue mana must both be available before tapping and sacrificing the source.
fn coliseum(db: &mut CardDb, name: &str) {
    for (grave, island) in [(6, true), (7, false), (7, true)] {
        let mut field = vec![name];
        if island { field.push("Island"); }
        let spec = serde_json::from_value(json!({"name":name,"players":[
            {"battlefield":field, "graveyard":vec!["Forest";grave], "library":["Island","Swamp","Mountain","Plains"]},
            {}],"start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
        let mut g = scenario::build(db, &spec).unwrap();
        let id = g.battlefield[0];
        let draw = |g:&Game| g.legal_actions_of_card(A,id).into_iter().find(|a|
            matches!(a,Action::Activate{choices,..}if choices.targets.iter().flatten().copied().eq([mtg_engine::Target::Player(A)])));
        let a = draw(&g);
        assert_eq!(a.is_some(), grave == 7 && island);
        let mut tapped = g.clone();
        tapped.submit(A, g.legal_mana_actions(A, &|s|s==id)[0].clone()).unwrap();
        assert_eq!(tapped.player(A).life, 19);
        assert!(draw(&tapped).is_none());
        let Some(a) = a else { continue };
        assert!(tapped.submit(A, a.clone()).is_err());
        g.submit(A,a).unwrap();
        assert_eq!(g.stack.len(),1);
        assert_eq!(g.battlefield.len(),1);
        assert!(g.obj(g.battlefield[0]).tapped);
        assert!(g.player(A).graveyard.iter().any(|&c|g.obj(c).moved_from==Some(id)));
        let library = g.player(A).library.clone();
        for _ in 0..10 {
            if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}) {break;}
            let (p,a)=scenario::default_answer(&g).unwrap();
            g.submit(p,a).unwrap();
        }
        assert!(g.player(A).hand.is_empty());
        assert_eq!(g.player(A).library, library[..1]);
        assert_eq!(g.player(A).graveyard.len(), grave+4);
        for &drawn in &library[1..] {
            let hand=g.obj(drawn).moved_to.unwrap();
            assert!(g.player(A).graveyard.iter().any(|&c|g.obj(c).moved_from==Some(hand)));
        }
    }
}

#[test]
fn mana_source_cannot_fund_its_own_tap_and_sacrifice() {
    let mut db = catalog_db(&[]);
    let mut count = 0;
    for p in CARDS
        .iter()
        .filter(|p| p.script.contains("A:AB$ Mana ") && p.script.lines().any(|l|l.starts_with("A:AB$ Draw ") && l.contains(" T Sac<1/CARDNAME>")))
    {
        let rule = p
            .script
            .split("Oracle:")
            .nth(1)
            .unwrap()
            .split("\\n")
            .last()
            .unwrap()
            .trim();
        if p.name == "Cephalid Coliseum" {
            coliseum(&mut db, p.name);
            support::record(p.name);
            count += 1;
            continue;
        }
        if p.name == "Blitzball" {
            // A legendary combat hit is required before the tap/sacrifice is legal.
            crate::mesa_tests::verify(p.name);
            support::record(p.name);
            count+=1;
            continue;
        }
        if p.name == "Starting Column" {
            // A zero-mana, max-speed activation with a mandatory discard after the draw.
            assert_eq!(p.draw_activation, Some((rule, 2)));
            crate::field_tests::verify(p.name);
            support::record(p.name);
            count += 1;
            continue;
        }
        let cost = rule.split(',').next().unwrap();
        let draws = if p.name=="Cryptic Caves" || rule.ends_with("Draw a card.") {
            1
        } else if rule.contains("Draw two cards.") || rule.ends_with("You draw two cards and you lose 2 life.") {
            2
        } else {
            3
        };
        // Seven identical Forests have one distinct name. The sacrificed
        // Locus/Sphere is counted once. An empty board has neither card type.
        let draws = match p.name {
            "All-Fates Scroll" | "The Forgotten Place" => {
                assert!(p.draw_activation.is_none());
                1
            }
            "Roadside Reliquary" => {
                assert_eq!(p.draw_activation,Some((cost,1)));
                0
            }
            _ => {
                assert_eq!(p.draw_activation, Some((cost, draws)), "{}", p.name);
                draws
            }
        };
        let variants = if cost.contains('/') {
            vec![0, 1, 2]
        } else {
            vec![0]
        };
        for variant in variants {
            let mut board = vec![p.name];
            if p.name=="Cryptic Caves" {board.extend(["Forest";3]);}
            for (i, sym) in cost.trim_matches(['{', '}']).split("}{").enumerate() {
                if let Ok(n) = sym.parse::<usize>() {
                    board.extend(vec!["Forest"; n]);
                } else {
                    board.push(land(
                        sym.split('/')
                            .nth(if variant == 2 { i % 2 } else { variant })
                            .unwrap(),
                    ));
                }
            }
            for short in [true, false] {
                let mut g = setup(&mut db, &board[..board.len() - usize::from(short)], &[]);
                let source = *g
                    .battlefield
                    .iter()
                    .find(|&&id| g.obj(id).def.name == p.name)
                    .unwrap();
                let activate = |g: &Game| {
                    g.legal_actions_of_card(A, source)
                        .into_iter()
                        .find(|a| matches!(a,Action::Activate{source:s,..} if *s==source))
                };
                let draw = activate(&g);
                assert_eq!(draw.is_some(), !short, "{} {board:?} {short}", p.name);
                let mana = g.legal_mana_actions(A, &|s| s == source);
                let mut tapped = g.clone();
                tapped.submit(A, mana[0].clone()).unwrap();
                assert!(activate(&tapped).is_none(), "{}", p.name);
                let Some(action) = draw else { continue };
                assert!(tapped.submit(A, action.clone()).is_err());
                g.submit(A, action).unwrap();
                assert_eq!(g.stack.len(), 1);
                assert!(g.player(A).hand.is_empty());
                assert_eq!(g.obj(g.player(A).graveyard[0]).moved_from, Some(source));
                assert!(!g.battlefield.contains(&source));
                assert!(
                    g.battlefield.iter().filter(|&&id| !g.obj(id).tapped).count()==if p.name=="Cryptic Caves"{3}else{0},
                    "{}",
                    p.name
                );
                for _ in 0..2 {
                    let Decision::Priority { player } = g.pending() else {
                        panic!("{} {:?}", p.name, g.pending())
                    };
                    g.submit(player, Action::Pass).unwrap();
                }
                let loss = if rule.ends_with("you lose 2 life.") { 2 } else if rule.contains("gain 2 life"){ -2 }else{ 0 };
                assert_eq!(g.player(A).life, 20 - loss, "{}", p.name);
                assert_eq!(g.player(A).hand.len(), draws, "{}", p.name);
                assert!(g.stack.is_empty());
                assert_eq!(g.pending(), Decision::Priority { player: A });
                count += 1;
            }
        }
        support::record(p.name);
    }
    assert!(count >= 40);
    println!("{count} exact, insufficient and already-tapped payments");
}

#[test]
fn draw_modes_distinguish_tapping_from_sacrificing() {
    let mut db = catalog_db(&[]);
    for (name, board, taps) in [
        ("Desolate Lighthouse", vec!["Island","Mountain","Forest"], true),
        ("Heart Warden", vec!["Forest","Forest"], false),
    ] {
        let mut field=board.clone();
        field.push(name);
        let mut g=setup(&mut db,&field,&[]);
        let source=*g.battlefield.last().unwrap();
        assert_eq!(g.obj(source).card.name,name);
        let draw=|g:&Game|g.legal_actions_of_card(A,source).into_iter().find(|a|matches!(a,Action::Activate{..}));
        let mut tapped=g.clone();
        let mana=tapped.legal_mana_actions(A,&|o|o==source).remove(0);
        tapped.submit(A,mana).unwrap();
        assert_eq!(draw(&tapped).is_some(),!taps);
        g.submit(A,draw(&g).unwrap()).unwrap();
        assert_eq!(g.battlefield.contains(&source),taps);
        if taps{assert!(g.obj(source).tapped);}
        for _ in 0..10{
            if g.stack.is_empty() && matches!(g.pending(),Decision::Priority{..}){break;}
            let (who,action)=scenario::default_answer(&g).unwrap();
            g.submit(who,action).unwrap();
        }
        assert!(g.stack.is_empty());
        assert_eq!(g.player(A).library.len(),7);
        assert_eq!(g.player(A).hand.len(),usize::from(!taps));
        assert_eq!(g.player(A).graveyard.len(),1);
    }
}

#[test]
fn automatic_mana_damage_and_life_payment() {
    let mut db = catalog_db(&[]);
    for (s, spell, lost) in [
        ("Shivan Reef", "Thought Scour", 1),
        ("Fiery Islet", "Thought Scour", 1),
        ("Talisman of Creativity", "Thought Scour", 1),
        ("Mana Confluence", "Thought Scour", 1),
        ("Tarnished Citadel", "Thought Scour", 3),
        ("Ancient Tomb", "Mind Stone", 2),
        ("Shivan Reef", "Sol Ring", 0),
        ("Tarnished Citadel", "Sol Ring", 0),
    ] {
        for spare in [true, false] {
            let mut board = vec![s];
            if spare {
                board.extend(["Island", "Island"]);
            }
            let mut g = setup(&mut db, &board, &[spell]);
            let source = g.player(A).hand[0];
            let cast = g
                .legal_actions_of_card(A, source)
                .into_iter()
                .find(|a| matches!(a, Action::Cast { .. }))
                .unwrap();
            g.submit(A, cast).unwrap();
            assert_eq!(
                g.player(A).life,
                if spare { 20 } else { 20 - lost },
                "{s} {spell} spare={spare}"
            );
            assert_eq!(g.stack.len(), 1);
        }
    }
}
