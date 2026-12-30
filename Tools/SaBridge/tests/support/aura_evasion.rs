use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Target};
use serde_json::json;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

pub(super) fn check(db: &mut CardDb, name: &str, declare: bool) {
    let state = serde_json::from_value(json!({
        "name": name, "players":[
            {"battlefield":["Memnite","Savannah Lions","Island","Island","Island","Island"],
             "hand":[name], "library":["Forest"]},
            {"battlefield":["Walking Corpse"], "library":["Forest"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap();
    let mut g = scenario::build(db, &state).unwrap();
    let find = |n: &str| *g.battlefield.iter().find(|&&id| g.obj(id).card.name == n).unwrap();
    let host = find("Memnite");
    let other = find("Savannah Lions");
    let enemy = find("Walking Corpse");
    assert!(g.can_block(enemy, host));
    g.submit(A, Action::cast(g.player(A).hand[0], vec![Target::Object(host)])).unwrap();
    let pass = |g: &mut Game| {
        let Decision::Priority { player } = g.pending() else { panic!("{name}: {:?}", g.pending()) };
        g.submit(player, Action::Pass).unwrap();
    };
    pass(&mut g);
    pass(&mut g);
    if !declare {
        assert!(!g.can_block(enemy, host), "{name}");
        assert!(g.can_block(host, enemy) && g.can_block(enemy, other), "{name}");
        return;
    }
    for _ in 0..24 {
        match g.pending() {
            Decision::DeclareAttackers { .. } => {
                g.submit(A, Action::DeclareAttackers {
                    attackers: vec![(host, Target::Player(B)), (other, Target::Player(B))]
                }).unwrap();
            }
            Decision::DeclareBlockers { .. } => {
                assert!(g.clone().submit(B, Action::DeclareBlockers {
                    blocks: vec![(enemy, host)]
                }).is_err(), "{name}");
                g.submit(B, Action::DeclareBlockers { blocks: vec![(enemy, other)] }).unwrap();
                return;
            }
            _ => pass(&mut g),
        }
    }
    panic!("{name}: no blocking decision");
}
