use mtg_engine::{scenario, Action, CardDb, Decision, Game, PlayerId, Target};
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
fn resolve(g: &mut Game, accept: bool) {
    for _ in 0..55 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            return;
        }
        let (p, mut a) = scenario::default_answer(g).unwrap();
        match g.pending() {
            Decision::PickTargets { options, min, .. } => {
                let unrelated = g.player(A).exile[0];
                assert!(!options.contains(&Target::Object(unrelated)));
                a = Action::PickTargets {
                    targets: options
                        .into_iter()
                        .take(if accept { 1 } else { min })
                        .collect(),
                };
            }
            Decision::PickOptions { .. } => {
                a = Action::PickOptions {
                    picks: vec![usize::from(!accept)],
                }
            }
            _ => {}
        }
        g.submit(p, a).unwrap();
    }
    panic!()
}
fn test(s: &str, land: &str, expected: &str, expensive: bool) {
    let name = s.lines().next().unwrap().trim_start_matches("Name:");
    let mut db = CardDb::from_texts([
        s,
        if expensive {
            "Name:Bear\nManaCost:3 G\nTypes:Creature Bear\nPT:2/2"
        } else {
            "Name:Bear\nManaCost:1 G\nTypes:Creature Bear\nPT:2/2"
        },
        "Name:Ping\nManaCost:R\nTypes:Instant\nA:SP$ GainLife | LifeAmount$ 1",
        &format!("Name:{land}\nTypes:Basic Land {land}"),
        "Name:Fuel\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ B",
    ]);

    let mut field = vec![name];
    field.extend(vec!["Fuel"; 10]);
    let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":name,"players":[{"exile":["Bear"],"battlefield":field,"hand":[land],"library":["Bear","Bear"]},{"graveyard":["Bear","Ping"],"library":["Bear","Bear"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let src = g.battlefield[0];
    let actions = |g: &Game| g.legal_actions_of_card(A, src);
    for _ in 0..2 {
        let gy = g.player(B).graveyard[0];
        let act=actions(&g).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets==vec![vec![Target::Object(gy)]])).unwrap_or_else(||panic!("{:?}",actions(&g)));
        g.submit(A, act).unwrap();
        resolve(&mut g, true);
    }
    assert_eq!(g.player(B).exile.len(), 2);
    let spec = actions(&g)
        .into_iter()
        .find(|a| matches!(a,Action::Activate{choices,..} if choices.targets.is_empty()))
        .unwrap();
    if land == "Island" {
        let mut none = g.clone();
        none.submit(A, spec.clone()).unwrap();
        resolve(&mut none, false);
        assert!(none.player(A).hand.is_empty());
    }
    if land == "Plains" {
        let mut no = g.clone();
        no.submit(A, spec.clone()).unwrap();
        resolve(&mut no, false);
        assert_eq!(no.player(A).hand.len(), 1);
        assert_eq!(no.obj(no.player(A).hand[0]).card.name, "Bear");
    }
    g.submit(A, spec).unwrap();
    resolve(&mut g, true);
    assert_eq!(g.obj(src).card.name, expected);
    assert_eq!(
        (g.card_view(src).power, g.card_view(src).toughness),
        (Some(3), Some(4))
    );
    assert_eq!(g.player(B).exile.len(), 2);
    assert_eq!(
        g.player(A).hand.len(),
        match land {
            "Plains" if !expensive => 0,
            "Island" => 2,
            _ => 1,
        }
    );
    for id in g.player(A).hand.clone() {
        assert!(g
            .characteristics(id)
            .keywords
            .contains(&mtg_engine::card::Keyword::Prismatic));
        // The only lands available produce black, while the copies cost green and red.
        g.submit(A, Action::cast(id, vec![])).unwrap();
        resolve(&mut g, true);
    }
    let copy = *g
        .battlefield
        .iter()
        .find(|&&o| g.obj(o).card.name == "Bear")
        .unwrap();
    let v = g.card_view(copy);
    let stats = match land {
        "Forest" => (4, 4),
        "Mountain" => (3, 2),
        _ => (2, 2),
    };
    assert_eq!((v.power.unwrap(), v.toughness.unwrap()), stats);
    assert!(g
        .characteristics(copy)
        .keywords
        .contains(&mtg_engine::card::Keyword::Prismatic));
    assert_eq!(
        g.characteristics(copy)
            .keywords
            .contains(&mtg_engine::card::Keyword::Haste),
        land == "Mountain"
    );
    assert_eq!(
        (g.player(A).life, g.player(B).life),
        match land {
            "Swamp" => (22, 18),
            "Island" => (21, 20),
            _ => (20, 20),
        }
    );
}
pub(super) fn verify(p: &mtgb_sa::Printing) {
    for (i, land) in ["Plains", "Island", "Swamp", "Mountain", "Forest"]
        .iter()
        .enumerate()
    {
        let face = mtgb_sa::SPECIALIZED
            .iter()
            .filter(|f| f.base == p.name)
            .nth(i)
            .unwrap();
        test(p.script, land, face.name, false);
        if i == 0 {
            test(p.script, land, face.name, true);
        }
    }
}
