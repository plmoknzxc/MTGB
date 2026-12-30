use super::*;

const WHITE: &str = "Window White";
const BLACK: &str = "Window Black";
const ELF: &str = "Window Elf";
const TAP_SOURCE: &str = "Window Tapper";

fn fragile(db: &mut CardDb, p: &Printing) {
    for actor in [A, B] {
        let g = scenario::build(db, &serde_json::from_value(json!({
            "name":p.name, "players":[
                {"battlefield":[p.name, BEAR, TAP_SOURCE], "hand":[TAP], "library":["Forest"]},
                {"battlefield":[TAP_SOURCE], "hand":[TAP], "library":["Island"]}],
            "start":{"turn":4,"active":actor.0,"phase":"main1"}
        })).unwrap()).unwrap();
        let victim = find(&g, p.name, A);
        let other = find(&g, BEAR, A);
        let source = find(&g, TAP_SOURCE, actor);
        let mut control = g.clone();
        play(&mut control, actor, Some(other));
        assert_eq!(control.stack.len(), 1);
        resolve(&mut control);
        assert!(control.obj(other).tapped && control.battlefield.contains(&victim));
        for ability in [false, true] {
            let mut s = g.clone();
            if ability {
                let tap = s.legal_actions_of_card(actor, source).into_iter()
                    .find(|a| matches!(a, Action::Activate { choices, .. }
                        if choices.targets.iter().flatten().any(|t| *t == Target::Object(victim)))).unwrap();
                s.submit(actor, tap).unwrap();
            } else {
                play(&mut s, actor, Some(victim));
            }
            assert_eq!(s.stack.len(), 2);
            assert!(s.battlefield.contains(&victim));
            resolve(&mut s);
            assert_eq!(s.stack.len(), 1);
            assert!(!s.battlefield.contains(&victim));
            assert!(s.player(A).graveyard.iter().any(|&id| s.obj(id).card.name == p.name));
            resolve(&mut s);
            assert!(s.stack.is_empty() && !s.obj(other).tapped);
        }
    }
}

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let (mode, dx, dy) = p.chain.unwrap().ops[0];
    if mode == "fragile" {
        return fragile(db, p);
    }
    let mut own = vec![WHITE, BLACK, ELF, RIDER, "Module Generic"];
    own.extend(events99::mana(p));
    let mut g = scenario::build(db, &serde_json::from_value(json!({
        "name":p.name, "players":[
            {"battlefield":own, "hand":[p.name], "library":["Forest","Island"]},
            {"battlefield":[WHITE, BLACK, ELF, RIDER], "library":["Forest","Island"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap()).unwrap();
    let first = find(&g, WHITE, A);
    let second = find(&g, BLACK, A);
    let guard = find(&g, BLACK, B);
    let small = find(&g, "Module Generic", A);
    let targets: Vec<_> = [A,B].into_iter().flat_map(|side|
        [WHITE,BLACK,ELF,RIDER].into_iter().map(move |name| (side,name)))
        .map(|(side,name)| {
            let id = find(&g,name,side);
            (side,name,id,stats(&g,id))
        }).collect();
    if matches!(mode, "attacking" | "blocking" | "fog") {
        advance(&mut g, |s| matches!(s.pending(), Decision::DeclareAttackers { .. }));
        g.submit(A, Action::DeclareAttackers { attackers: vec![
            (first, Target::Player(B)), (second, Target::Player(B))] }).unwrap();
        advance(&mut g, |s| matches!(s.pending(), Decision::DeclareBlockers { .. }));
        g.submit(B, Action::DeclareBlockers { blocks: vec![(guard, first)] }).unwrap();
    }
    let before = g.clone();
    play(&mut g, A, None);
    assert_eq!(g.stack.len(), 1);
    resolve(&mut g);
    assert!(g.stack.is_empty());
    for &(side, name, id, [x,y,_]) in &targets {
        let affected = match mode {
            "fog" => false,
            "attacking" => id == first || id == second,
            "blocking" => id == guard,
            "White+YouCtrl" => side == A && name == WHITE,
            "White" => name == WHITE,
            "Black" => name == BLACK,
            "nonBlack" => name != BLACK,
            "nonWhite" => name != WHITE,
            "nonArtifact" => name != RIDER,
            "nonElf" => name != ELF,
            _ => panic!("unverified scope {mode}"),
        };
        let expected = if affected { [x + dx, y + dy, 0] } else { [x,y,0] };
        assert_eq!(stats(&g,id), expected, "{} {side:?} {name}",p.name);
    }
    if dy < 0 {
        assert!(!g.battlefield.contains(&small));
        assert_eq!(g.player(A).graveyard.len(), 2);
    }
    if mode == "fog" {
        for (mut s, damage) in [(before, 3), (g.clone(), 0)] {
            advance(&mut s, |s| s.step == Step::Main2);
            assert_eq!(s.player(B).life, 20 - damage);
            assert_eq!(s.obj(first).damage, damage);
            assert_eq!(s.obj(guard).damage, damage);
        }
    }
    advance(&mut g, |s| s.active == B && s.step == Step::Main1);
    for (_,_,id,prior) in targets {
        if g.battlefield.contains(&id) { assert_eq!(stats(&g,id), prior); }
    }
}
