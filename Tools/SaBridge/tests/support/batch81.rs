use super::*;

pub(super) fn crew(db: &mut CardDb, p: &Printing) {
    let need = p.chain.unwrap().ops[0].1 as usize;
    let mut mine = vec!["Memnite"; need + 1];
    mine.extend([p.name, "Forest"]);
    let mut g = scenario::build(db,&serde_json::from_value(json!({
        "name":p.name,"players":[{"battlefield":mine,"library":["Forest"]},
        {"battlefield":[GIANT],"library":["Island"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let id = find(&g, p.name, A);
    assert!(!g.is_creature(id));
    assert_eq!(g.crew_need(id), Some(need as u32));
    let pilots:Vec<_> = g.battlefield.iter().copied().filter(|&o|g.obj(o).card.name=="Memnite").collect();
    let example = g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
    let payment = |tap:Vec<ObjectId>| {
        let mut a=example.clone();
        if let Action::Activate{choices,..}=&mut a { choices.tap=tap; }
        a
    };
    assert!(g.check_action(A,&payment(pilots[..need-1].to_vec())).is_err());
    assert!(g.check_action(A,&payment(vec![find(&g,GIANT,B)])).is_err());
    assert!(g.check_action(A,&payment(vec![find(&g,"Forest",A)])).is_err());
    let mut extra=g.clone();
    extra.submit(A,payment(pilots.clone())).unwrap();
    assert!(pilots.iter().all(|&o|extra.obj(o).tapped));
    let mana = p.script.contains("A:AB$ Mana");
    let count = if !mana {0} else if p.script.contains("Produced$ Any") {5} else {1};
    let mana_actions = |g:&Game| g.legal_mana_actions(A,&|o|o==id);
    assert_eq!(mana_actions(&g).len(),if p.script.contains("IsPresent$"){0}else{count});
    let exact=payment(pilots[..need].to_vec());
    g.submit(A,exact.clone()).unwrap();
    assert!(!g.is_creature(id) && !g.obj(id).tapped);
    for (i,&o) in pilots.iter().enumerate() {assert_eq!(g.obj(o).tapped,i<need);}
    assert!(g.check_action(A,&exact).is_err());
    resolve(&mut g);
    assert!(g.is_creature(id));
    let (power,toughness)=g.obj(id).card.pt.unwrap();
    assert_eq!(stats(&g,id),[power,toughness,0]);
    assert_eq!(mana_actions(&g).len(),count);
    for a in mana_actions(&g) {
        let mut copy=g.clone();
        copy.submit(A,a).unwrap();
        assert!(copy.obj(id).tapped);
    }
    if p.script.contains("RestrictValid$") { batch79::restriction(p); }
    advance(&mut g,|s|s.turn>4 && matches!(s.pending(),Decision::Priority{..}));
    assert!(!g.is_creature(id));
    if p.script.contains("K:Cycling:") {
        let lands=if p.script.contains("K:Cycling:R") {vec!["Mountain"]}else{vec!["Forest";2]};
        let mut game=scenario::build(db,&serde_json::from_value(json!({"name":p.name,
            "players":[{"battlefield":lands,"hand":[p.name],"library":["Island"]},{}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let card=game.player(A).hand[0];
        let cycle=game.legal_actions_of_card(A,card).into_iter().find(|a|matches!(a,Action::Activate{..})).unwrap();
        game.submit(A,cycle).unwrap();
        assert!(game.player(A).hand.is_empty());
        assert_eq!(game.obj(game.player(A).graveyard[0]).card.name,p.name);
        resolve(&mut game);
        assert_eq!(game.obj(game.player(A).hand[0]).card.name,"Island");
    }
}
