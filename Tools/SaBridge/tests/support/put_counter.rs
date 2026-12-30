use mtg_engine::{card::CounterKind, Game, ObjectId};

// Derive the expected result independently from the printed English rule.
pub fn verify(g: &Game, id: ObjectId, (p, t): (i32, i32), rule: &str, name: &str) -> i32 {
    let mut words = rule.split_once("put ").unwrap().1.split_whitespace();
    let n = match words.next().unwrap() {
        "a" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        _ => panic!("{rule}"),
    };
    let (kind, delta) = match words.next().unwrap() {
        "+1/+1" => (CounterKind::P1P1, n),
        "-1/-1" => (CounterKind::M1M1, -n),
        _ => panic!("{rule}"),
    };
    assert_eq!(g.battlefield.contains(&id), t + delta > 0, "{name}");
    if t + delta > 0 {
        let v = g.card_view(id);
        assert_eq!(g.obj(id).counters.get(&kind), Some(&n), "{name}");
        assert_eq!(
            (v.power, v.toughness),
            (Some(p + delta), Some(t + delta)),
            "{name}"
        );
    } else {
        assert!(
            g.player(g.obj(id).owner)
                .graveyard
                .iter()
                .any(|&c| g.obj(c).moved_from == Some(id)),
            "{name}"
        );
    }
    delta
}
