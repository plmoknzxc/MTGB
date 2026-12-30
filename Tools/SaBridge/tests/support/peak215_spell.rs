use mtg_engine::{scenario, Action, CardDb, Decision, PlayerId};
use serde_json::json;

// Hogaak cannot spend mana. Pay each hybrid symbol by convoking a creature
// of the chosen colour, and pay the five generic mana exclusively by delve.
pub fn hogaak(db: &mut CardDb, name: &str) {
    let a = PlayerId(0);
    for colors in [
        ["Walking Corpse", "Walking Corpse"],
        ["Walking Corpse", "Runeclaw Bear"],
        ["Runeclaw Bear", "Runeclaw Bear"],
        ["Runeclaw Bear", "Memnite"],
    ] {
        let spec = serde_json::from_value(json!({"name":name, "players":[
            {"battlefield":[colors[0],colors[1],"Forest","Swamp"],"hand":[name],
             "graveyard":vec!["Island";5],"library":["Plains"]},
            {"library":["Mountain"]}], "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
        let g = scenario::build(db, &spec).unwrap();
        let card = g.player(a).hand[0];
        let workers = g.battlefield[..2].to_vec();
        let legal = g.legal_actions_of_card(a, card);
        if colors[1] == "Memnite" {
            assert!(legal.is_empty(), "a colourless helper cannot pay the second hybrid symbol");
            continue;
        }
        let Action::Cast { mut choices, .. } = legal[0].clone() else { panic!() };
        assert_eq!(g.cast_delve_room(a, card, &choices), Some(5));
        let candidates = g.cast_tap_to_pay_candidates(a, card, &choices);
        assert_eq!(candidates.len(), 2);
        assert!(workers.iter().all(|id| candidates.contains(id)));
        choices.delve = Some(g.player(a).graveyard.clone());
        choices.tap_to_pay = workers.clone();
        let mut short = choices.clone();
        short.delve.as_mut().unwrap().pop();
        assert!(g.check_action(a, &Action::Cast { card, choices: short }).is_err());
        let mut duplicate = choices.clone();
        duplicate.tap_to_pay[1] = workers[0];
        assert!(g.check_action(a, &Action::Cast { card, choices: duplicate }).is_err());
        let mut poor = g.clone();
        std::sync::Arc::make_mut(&mut poor.objects[workers[0].0 as usize]).tapped = true;
        assert!(poor.legal_actions_of_card(a, card).is_empty());
        for action in [legal[0].clone(), Action::Cast { card, choices }] {
            let mut trial = g.clone();
            let Action::Cast { choices, .. } = &action else { panic!() };
            let preview = trial.cast_payment_sources(a, card, choices).unwrap();
            assert_eq!(preview.len(), 2);
            assert!(workers.iter().all(|id| preview.contains(id)));
            trial.submit(a, action).unwrap();
            assert_eq!(trial.stack.len(), 1);
            assert_eq!(trial.player(a).exile.len(), 5);
            assert!(trial.player(a).graveyard.is_empty());
            assert!(workers.iter().all(|&i| trial.obj(i).tapped));
            assert!(trial.battlefield[2..].iter().all(|&i| !trial.obj(i).tapped));
            for _ in 0..2 {
                let Decision::Priority { player } = trial.pending() else { panic!() };
                trial.submit(player, Action::Pass).unwrap();
            }
            let body = *trial.battlefield.last().unwrap();
            assert_eq!(trial.obj(body).card.name, name);
            assert_eq!(trial.card_view(body).power, Some(8));
        }
    }
}
