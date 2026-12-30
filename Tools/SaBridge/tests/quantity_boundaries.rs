// Supplemental boundary cases that require asymmetrical players, zones or permanents.
// Also usable with the isolated diagnostic catalog; diagnostics never admit a card.
use mtg_engine::{scenario, Action, Decision, Game, PlayerId, Target};
use serde_json::json;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn game(hand: &[&str], mine: &[&str], other: &[&str], field: &[&str]) -> Game {
    let mut db = mtgb_sa::catalog_db(&[]);
    let st=serde_json::from_value(json!({"name":"amount boundaries","players":[
        {"hand":hand,"battlefield":mine,"library":vec!["Forest";20],"graveyard":["Runeclaw Bear"]},
        {"hand":other,"battlefield":field,"library":vec!["Island";20],"graveyard":["Runeclaw Bear","Ornithopter","Memnite"]}
    ],"start":{"turn":5,"active":0,"phase":"main1"}})).unwrap();
    scenario::build(&mut db, &st).unwrap()
}
fn resolve(g: &mut Game) {
    for _ in 0..40 {
        if g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }) {
            return;
        }
        let (p, a) = scenario::default_answer(g).unwrap();
        g.submit(p, a).unwrap();
    }
    panic!("stalled {:?}", g.pending());
}
#[test]
fn enchanted_creature_uses_its_controllers_graveyard() {
    for (side, x) in [(A, 1), (B, 3)] {
        let mut g = game(
            &["Death's Approach"],
            &["Swamp", "Gigantosaurus"],
            &[],
            &["Gigantosaurus"],
        );
        let host = *g
            .battlefield
            .iter()
            .find(|&&i| g.obj(i).controller == side && g.obj(i).card.name == "Gigantosaurus")
            .unwrap();
        g.submit(
            A,
            Action::cast(g.player(A).hand[0], vec![Target::Object(host)]),
        )
        .unwrap();
        resolve(&mut g);
        assert_eq!(g.card_view(host).power, Some(10 - x));
        assert_eq!(g.card_view(host).toughness, Some(10 - x));
    }
}
#[test]
fn historic_includes_legends_but_artifacts_alone_do_not() {
    for (spell, count) in [("Traverse Eternity", 7), ("One with the Machine", 3)] {
        let mut g = game(
            &[spell],
            &[
                "Island",
                "Island",
                "Island",
                "Island",
                "Barktooth Warbeard",
                "Darksteel Ingot",
            ],
            &[],
            &[],
        );
        g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
            .unwrap();
        resolve(&mut g);
        assert_eq!(g.player(A).hand.len(), count, "{spell}");
    }
}
#[test]
fn pump_uses_devotion_at_resolution() {
    let mut g = game(
        &["Aspect of Hydra"],
        &["Forest", "Runeclaw Bear", "Llanowar Elves"],
        &["Unsummon"],
        &["Island"],
    );
    let id = |n: &str| {
        *g.battlefield
            .iter()
            .find(|&&i| g.obj(i).card.name == n)
            .unwrap()
    };
    let (host, elf) = (id("Runeclaw Bear"), id("Llanowar Elves"));
    g.submit(
        A,
        Action::cast(g.player(A).hand[0], vec![Target::Object(host)]),
    )
    .unwrap();
    g.submit(A, Action::Pass).unwrap();
    g.submit(
        B,
        Action::cast(g.player(B).hand[0], vec![Target::Object(elf)]),
    )
    .unwrap();
    resolve(&mut g);
    assert_eq!(g.card_view(host).power, Some(3));
    assert_eq!(g.card_view(host).toughness, Some(3));
}
