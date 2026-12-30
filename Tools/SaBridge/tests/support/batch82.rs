use super::*;
use mtg_engine::CardDb;

pub(super) fn formation(db: &mut CardDb, p: &Printing) {
    let mentor = p.chain.unwrap().target=="Mentor";
    let rule = if mentor {"Pair"} else {p.chain.unwrap().ops[0].0};
    let seat = PlayerId(0);
    let other = PlayerId(1);
    let field = [p.name, "Gigantosaurus", "Memnite"];
    let build = |db: &mut CardDb, active| {
        scenario::build(
            db,
            &serde_json::from_value(json!({
        "name":p.name,"players":[{"battlefield":field,"library":["Forest"]},
            {"battlefield":["Memnite","Memnite"],"library":["Island"]}],
        "start":{"turn":4,"active":active,"phase":"main1"}}))
            .unwrap(),
        )
        .unwrap()
    };
    for active in [0, 1] {
        let mut g = build(db, active);
        let find = |s| {
            *g.battlefield
                .iter()
                .find(|&&o| g.obj(o).controller == seat && g.obj(o).card.name == s)
                .unwrap()
        };
        let id = find(p.name);
        let big = find("Gigantosaurus");
        let small = find("Memnite");
        let enemies: Vec<_> = g
            .battlefield
            .iter()
            .copied()
            .filter(|&o| g.obj(o).controller == other)
            .collect();
        while !matches!(g.pending(), Decision::DeclareAttackers { .. }) {
            let (who, a) = scenario::default_answer(&g).unwrap();
            g.submit(who, a).unwrap();
            assert_eq!(g.turn, 4);
        }
        let attack = |ids: &[mtg_engine::ObjectId], t| Action::DeclareAttackers {
            attackers: ids.iter().map(|&o| (o, Target::Player(t))).collect(),
        };
        let restrict = rule != "Block";

        if active == 0 {
            assert_eq!(
                g.clone().submit(seat, attack(&[id], other)).is_err(),
                restrict
            );
            assert_eq!(
                g.clone().submit(seat, attack(&[id, small], other)).is_err(),
                matches!(rule, "Color" | "Triple" | "Bigger")
            );
            assert_eq!(
                g.clone().submit(seat, attack(&[id, big], other)).is_err(),
                rule == "Triple"
            );
            let team = if restrict {
                vec![id, big, small]
            } else {
                vec![id]
            };
            g.submit(seat, attack(&team, other)).unwrap();
            assert_eq!(g.obj(id).tapped, !p.script.contains("K:Vigilance"));
            while g.step != mtg_engine::Step::Main2 {
                let (who, a) = scenario::default_answer(&g).unwrap();
                let a = if matches!(a, Action::DeclareBlockers { .. }) {
                    Action::DeclareBlockers { blocks: vec![] }
                } else {
                    a
                };
                g.submit(who, a).unwrap();
                assert_eq!(g.turn, 4);
            }
            assert_eq!(
                g.player(other).life,
                20 - g.card_view(id).power.unwrap() - if mentor { 12 } else if restrict { 11 } else { 0 }
            );
            continue;
        } else {
            g.submit(other, attack(&enemies[..1], seat)).unwrap();
        }
        while !matches!(g.pending(), Decision::DeclareBlockers { .. }) {
            let (who, a) = scenario::default_answer(&g).unwrap();
            g.submit(who, a).unwrap();
            assert_eq!(g.turn, 4);
        }
        let block = |b: &[mtg_engine::ObjectId], target| Action::DeclareBlockers {
            blocks: b.iter().map(|&o| (o, target)).collect(),
        };
        let a = enemies[0];
        assert_eq!(
            g.clone().submit(seat, block(&[id], a)).is_err(),
            matches!(rule, "Block" | "Pair" | "Bigger" | "Triple")
        );
        assert_eq!(
            g.clone().submit(seat, block(&[id, small], a)).is_err(),
            matches!(rule, "Bigger" | "Triple")
        );
        assert_eq!(
            g.clone().submit(seat, block(&[id, big], a)).is_err(),
            rule == "Triple"
        );
        g.submit(seat, block(&[id, big, small], a)).unwrap();
    }
}
