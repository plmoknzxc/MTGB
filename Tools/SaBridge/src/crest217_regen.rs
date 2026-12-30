#![allow(unused)]
include!("aurora_spell_common.rs");
pub(super) fn check(g: Game, row: &Value, db: &mut mtg_engine::CardDb) {
    let n = row["name"].as_str().unwrap();
    test(g, n, db, A, B);
    for i in 0..4 {
        let p = PlayerId(i);
        let seat = json!({"life":40,"hand":[],"library":vec!["Forest";32]});
        let spec=serde_json::from_value(json!({"name":"four","players":vec![seat;4],"start":{"turn":5,"active":i,"phase":"main1"}})).unwrap();
        let mut g = mtg_engine::scenario::build(db, &spec).unwrap();
        g.set_commander_rules(mtg_engine::seat::CommanderRules::COMMANDER);
        assert_eq!(g.opponents(p).len(), 3);
        test(g, n, db, p, PlayerId((i + 2) % 4));
    }
}
fn test(mut g: Game, n: &str, db: &mut mtg_engine::CardDb, p: PlayerId, q: PlayerId) {
    mana(&mut g, db, p);
    mana(&mut g, db, p);
    let victim = put(&mut g, db, q, n, Battlefield);
    for _ in 0..2 {
        let id = put(&mut g, db, p, "Shivan Meteor", Hand);
        cast(&mut g, id, vec![Object(victim)]);
        assert!(g.obj(victim).moved_to.is_none());
        assert!(g.obj(victim).tapped);
        assert_eq!(g.obj(victim).damage, 0);
        assert_eq!(g.obj(victim).regen_shields, 0);
    }
    if n.ends_with("Nimbus") {
        let deny = g
            .legal_actions_of_card(p, victim)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        act(&mut g, deny);
        pass(&mut g);
        setup(&mut g, db, "Mountain", p, 1);
        let id = put(&mut g, db, p, "Shock", Hand);
        cast(&mut g, id, vec![Object(victim)]);
        moved(&g, victim, Graveyard);
    }
}
