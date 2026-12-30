use super::*;

pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    let chain = p.chain.unwrap();
    let spec = p.token.unwrap();
    assert_eq!(chain.target, spec.key);
    let mut lands = Vec::new();
    let tap = chain.cost.ends_with(" T");
    for sym in chain.cost.split_whitespace() {
        match sym {
            "T" => (),
            "G" => lands.push("Forest"),
            "R" => lands.push("Mountain"),
            "W" => lands.push("Plains"),
            n => lands.extend(vec!["Island"; n.parse().unwrap()]),
        }
    }
    let create = |db: &mut CardDb, pool: &[&str]| {
        let mut field = vec![p.name];
        field.extend_from_slice(pool);
        events99::fixture99(db, p, field, vec![], vec!["Island"; 10])
    };
    let action = |s: &Game| s.legal_actions_of_card(A, find(s, p.name, A))
        .into_iter().find(|a| matches!(a, Action::Activate { .. }));
    let poor = create(db, &lands[1..]);
    assert!(action(&poor).is_none());
    let mut g = create(db, &lands.repeat(2));
    let source = find(&g, p.name, A);
    let activate = action(&g).unwrap();
    g.submit(A, activate).unwrap();
    assert_eq!(g.obj(source).tapped, tap);
    assert!(!g.battlefield.iter().any(|&id| g.obj(id).token));
    assert_eq!(action(&g).is_some(), !tap);
    if !tap {
        let again = action(&g).unwrap();
        g.submit(A, again).unwrap();
        assert!(action(&g).is_none());
    }
    for count in 1..=if tap { 1 } else { 2 } {
        resolve(&mut g);
        let tokens: Vec<_> = g.battlefield.iter().copied().filter(|&id| g.obj(id).token).collect();
        assert_eq!(tokens.len(), count);
        for id in tokens {
            let c = g.card_view(id);
            assert_eq!(g.obj(id).controller, A);
            assert!(!c.tapped && !g.attack_candidates().contains(&id));
            assert_eq!(c.name, &spec.script.lines().next().unwrap()[5..]);
            assert!(spec.script.lines().any(|l| l == format!("PT:{}/{}", c.power.unwrap(), c.toughness.unwrap())));
            assert_eq!(g.obj(id).card.types.has(mtg_engine::card::CardType::Artifact),
                p.script.contains("artifact creature token"));
            for key in ["Flying", "Changeling"] {
                assert_eq!(c.keywords.iter().any(|k| format!("{k:?}") == key),
                    spec.script.contains(&format!("K:{key}")));
            }
        }
    }
    advance(&mut g, |s| s.active == A && s.step == Step::Main1 && !s.obj(source).tapped &&
        s.battlefield.iter().any(|&id| s.obj(id).token && s.attack_candidates().contains(&id)));
    assert!(action(&g).is_some());
}
