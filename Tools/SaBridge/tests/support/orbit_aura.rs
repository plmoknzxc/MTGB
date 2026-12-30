//! Noncreature and controller-sensitive Auras. Cast against real legal hosts,
//! inspect the attached effect, then exile the host and check state-based loss.
use super::{A, B};
use mtg_engine::card::{CardType, Keyword, Supertype};
use mtg_engine::{scenario, Action, CardDb, Decision, Game, Step, Target};
use serde_json::json;

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..96 {
        if done(g) {
            return;
        }
        let (who, a) = scenario::default_answer(g).unwrap();
        g.submit(who, a).unwrap();
    }
    panic!("pending {:?}", g.pending())
}

fn settled(g: &Game) -> bool {
    g.stack.is_empty() && matches!(g.pending(), Decision::Priority { player: A })
}

pub(super) fn verify(db: &mut CardDb, name: &str, script: &str) -> bool {
    let restriction = script
        .lines()
        .find_map(|l| l.strip_prefix("K:Enchant:"))
        .unwrap()
        .split(':')
        .next()
        .unwrap();
    let host = match restriction {
        "Permanent" => "Test Host",
        "Artifact" | "Artifact.YouCtrl" => "Darksteel Ingot",
        "Enchantment" => "Module Rite",
        "Creature,Enchantment" | "Creature,Land" => "Test Host",
        "Creature" if name == "Fractured Loyalty" => "Test Host",
        _ => return false,
    };
    let own = restriction == "Artifact.YouCtrl" || name=="Curator's Ward";
    let mut board = vec![host, "Test Hidden"];
    for land in ["Island", "Mountain", "Forest", "Swamp", "Plains"] {
        board.extend([land; 4]);
    }
    if name == "Animate Artifact" {
        board.push("Ornithopter");
    }
    let spec=serde_json::from_value(json!({"name":name,"players":[
        {"battlefield":board,"hand":[name,"Module Evict","Shock"],"library":["Forest","Island","Swamp"]},
        {"battlefield":[host,"Test Host"],"library":["Island","Forest","Swamp"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &spec).unwrap();
    let src = g.player(A).hand[0];
    let evict = g.player(A).hand[1];
    let shock = g.player(A).hand[2];
    let mine = g.battlefield[0];
    let theirs = g.battlefield[board.len()];
    let enchanted = if own { mine } else { theirs };
    let cast = |id| Action::cast(src, vec![Target::Object(id)]);
    assert!(
        g.check_action(A, &cast(g.battlefield[1])).is_err(),
        "{name} shroud"
    );
    assert_eq!(
        g.check_action(A, &cast(g.battlefield[2])).is_ok(),
        matches!(restriction,"Permanent"|"Creature,Land"),
        "{name} land"
    );
    assert_eq!(
        g.check_action(A, &cast(theirs)).is_ok(),
        restriction!="Artifact.YouCtrl",
        "{name} enemy"
    );
    if name == "Animate Artifact" {
        let existing = g.battlefield[board.len() - 1];
        let mut h = g.clone();
        h.submit(A, cast(existing)).unwrap();
        advance(&mut h, settled);
        let unchanged = h.card_view(existing);
        assert_eq!((unchanged.power, unchanged.toughness), (Some(0), Some(2)));
    }
    if name == "Inertia Bubble" {
        g.dev(mtg_engine::DevOp::Tap {
            card: enchanted,
            tapped: true,
        })
        .unwrap();
    }
    g.submit(A, cast(enchanted))
        .unwrap_or_else(|e| panic!("{name} {e:?}"));
    advance(&mut g, settled);
    let aura = *g
        .battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .expect(name);
    assert_eq!(g.obj(aura).attached_to, Some(enchanted));
    let v = g.card_view(enchanted);
    match name {
        "Enchantmentize" => assert!(!g.is_creature(enchanted)),
        "Nature's Embrace" => assert_eq!((v.power,v.toughness),(Some(7),Some(7))),
        "Curator's Ward"=>assert!(v.keywords.contains(&Keyword::Hexproof)),
        "Song of the Dryads"=>assert!(g.characteristics(enchanted).types.has_subtype("Forest")&&!g.is_creature(enchanted)),
        "Frenzied Fugue"=>assert_eq!(g.obj(enchanted).controller,A),
        "Elemental Resonance"=>{
            let mut h=g.clone();
            advance(&mut h, |s| s.active==B && s.step==Step::Main1 && s.stack.is_empty());
            advance(&mut h, |s| s.active==A && s.step==Step::Main1 && s.stack.is_empty());
            assert_eq!(h.player(A).pool.total(),5);
        }
        "Reality Acid"=>assert_eq!(g.obj(aura).counters[&mtg_engine::card::CounterKind::Named("TIME".into())],3),
        "Gremlin Infestation"=>{
            let mut h=g.clone();
            advance(&mut h, |s| s.step==Step::End && s.stack.is_empty());
            assert_eq!(h.player(B).life,18);
        }
        "Stasis Cocoon"=>assert!(g.legal_actions_of_card(B,enchanted).is_empty()),
        "Animate Artifact" => assert_eq!((v.power, v.toughness), (Some(3), Some(3))),
        "Mightstone's Animation" => assert_eq!(
            (v.power, v.toughness, g.player(A).hand.len()),
            (Some(4), Some(4), 3)
        ),
        "Fractured Loyalty" => {
            g.submit(A, Action::cast(shock, vec![Target::Object(enchanted)]))
                .unwrap();
            advance(&mut g, settled);
            assert_eq!(
                (g.obj(enchanted).controller, g.obj(enchanted).damage),
                (A, 2)
            );
        }
        "In Bolas's Clutches"
        | "Confiscate"
        | "Lay Claim"
        | "Steal Artifact"
        | "Steal Enchantment"
        | "Take Possession" => {
            assert_eq!(g.obj(enchanted).controller, A);
            if name == "In Bolas's Clutches" {
                assert!(g
                    .characteristics(enchanted)
                    .types
                    .has_supertype(Supertype::Legendary))
            }
        }
        "Indestructibility" => assert!(v.keywords.contains(&Keyword::Indestructible)),
        "One with the Stars" => assert!(
            !g.is_creature(enchanted)
                && g.characteristics(enchanted)
                    .types
                    .has(CardType::Enchantment)
        ),
        "Hardlight Containment" => {
            assert!(v
                .keywords
                .iter()
                .any(|k| matches!(k,Keyword::Ward(cost) if cost.mana.generic==1)));
            assert_eq!(g.player(B).exile.len(), 1);
        }
        "Power Taint" | "Warp Artifact" | "Inertia Bubble" => {
            let mut h = g.clone();
            advance(&mut h, |s| {
                s.active == B && s.step == Step::Main1 && s.stack.is_empty()
            });
            match name {
                "Inertia Bubble" => assert!(h.obj(enchanted).tapped),
                "Power Taint" => assert_eq!(h.player(B).life, 18),
                _ => assert_eq!(h.player(B).life, 19),
            }
        }
        _ => panic!("no attachment assertion for {name}"),
    }
    g.submit(A, Action::cast(evict, vec![Target::Object(enchanted)]))
        .unwrap();
    advance(&mut g, settled);
    assert!(!g.battlefield.contains(&enchanted) && !g.battlefield.contains(&aura));
    assert!(g
        .player(A)
        .graveyard
        .iter()
        .any(|&o| g.obj(o).card.name == name));
    if name == "Hardlight Containment" {
        assert!(g.player(B).exile.is_empty());
        assert!(g
            .battlefield
            .iter()
            .any(|&o| g.obj(o).controller == B && g.obj(o).card.name == "Test Host"));
    }
    true
}
