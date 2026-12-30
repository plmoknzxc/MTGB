mod support;

use mtg_engine::{
    scenario, Action, CardDb, Choices, Decision, Game, ObjectId, PlayerId, Step, Target, Zone,
};
use mtgb_sa::catalog_db;
use serde_json::json;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const CRYPT: &str = "Tormod's Crypt";
const KEEPER: &str = "Tormod's Cryptkeeper";
const JAR: &str = "Welding Jar";

fn game(db: &mut CardDb, players: serde_json::Value) -> Game {
    let fixture = serde_json::from_value(json!({
        "name":"Activated abilities with sacrifice costs", "players":players,
        "start":{"turn":4,"active":0,"phase":"main1"}
    }))
    .unwrap();
    scenario::build(db, &fixture).unwrap()
}

fn resolve(g: &mut Game) {
    let depth = g.stack.len();
    for _ in 0..2 {
        let Decision::Priority { player } = g.pending() else {
            panic!("{:?}", g.pending())
        };
        g.submit(player, Action::Pass).unwrap();
    }
    assert_eq!(g.stack.len() + 1, depth);
}

fn activate(source: ObjectId, target: Target) -> Action {
    Action::Activate {
        source,
        index: 0,
        choices: Choices::targets(vec![vec![target]]),
    }
}

fn sacrifice(g: &mut Game, source: ObjectId, target: Target) -> ObjectId {
    let ability = activate(source, target);
    assert!(g.legal_actions_of_card(A, source).contains(&ability));
    g.submit(A, ability.clone()).unwrap();
    let item = g.stack.last().unwrap();
    assert_eq!(item.source, source);
    assert_eq!(item.targets, vec![vec![target]]);
    assert!(!g.battlefield.contains(&source));
    let grave = g.obj(source).moved_to.unwrap();
    assert!(g.player(A).graveyard.contains(&grave));
    assert!(g.check_action(A, &ability).is_err());
    grave
}

#[test]
fn crypt_exiles_only_the_target_graveyard_as_it_exists_on_resolution() {
    let mut db = catalog_db(&[]);
    for name in [CRYPT, KEEPER] {
        for target in [A, B] {
            let mut g = game(
                &mut db,
                json!([
                    {"hand":["Shock"],"battlefield":[name,"Mountain"],"graveyard":["Grizzly Bears"]},
                    {"hand":["Shock"],"battlefield":["Mountain"],"graveyard":["Forest","Opt"]}
                ]),
            );
            let source = g.battlefield[0];
            assert!(g
                .check_action(A, &activate(source, Target::Object(source)))
                .is_err());
            let mut tapped = g.clone();
            std::sync::Arc::make_mut(&mut tapped.objects[source.0 as usize]).tapped = true;
            assert!(tapped
                .check_action(A, &activate(source, Target::Player(target)))
                .is_err());
            let paid = sacrifice(&mut g, source, Target::Player(target));
            // The response is in the graveyard by the time the lower stack item resolves.
            if target == B {
                g.submit(A, Action::Pass).unwrap();
            }
            let other = if target == A { B } else { A };
            let response = g.player(target).hand[0];
            g.submit(target, Action::cast(response, vec![Target::Player(other)]))
                .unwrap();
            resolve(&mut g);
            let affected = g.player(target).graveyard.clone();
            let untouched = g.player(other).graveyard.clone();
            assert_eq!(affected.len(), 3);
            assert!(affected.iter().any(|&id| g.obj(id).def.name == "Shock"));
            assert_eq!(affected.contains(&paid), target == A);
            resolve(&mut g);
            assert!(g.player(target).graveyard.is_empty());
            assert_eq!(g.player(other).graveyard, untouched);
            for id in affected {
                assert_eq!(g.obj(g.obj(id).moved_to.unwrap()).zone, Zone::Exile);
            }
        }
        support::record(name);
    }
}

#[test]
fn only_the_creature_has_to_wait_to_tap_after_entering() {
    let mut db = catalog_db(&[]);
    for name in [CRYPT, KEEPER] {
        let mut g = game(
            &mut db,
            json!([
                {"hand":[name],"battlefield":["Forest","Forest","Forest"],"library":["Forest","Forest"]},
                {"library":["Island","Island"]}
            ]),
        );
        g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
            .unwrap();
        resolve(&mut g);
        let id = *g
            .battlefield
            .iter()
            .find(|&&s| g.obj(s).def.name == name)
            .unwrap();
        let target = Target::Player(B);
        if name == KEEPER {
            assert!(!g.obj(id).tapped);
            assert!(g.check_action(A, &activate(id, target)).is_err());
            assert!(g.legal_actions_of_card(A, id).is_empty());
            for _ in 0..120 {
                if g.turn == 6 && g.step == Step::Main1 {
                    break;
                }
                let (who, action) = scenario::default_answer(&g).unwrap();
                g.submit(who, action).unwrap();
            }
            assert_eq!((g.turn, g.step), (6, Step::Main1));
        }
        // Even a player with an empty graveyard is a legal target.
        assert!(g.player(B).graveyard.is_empty());
        sacrifice(&mut g, id, target);
        resolve(&mut g);
        assert_eq!(g.player(A).graveyard.len(), 1);
    }
}

#[test]
fn jar_can_target_itself_but_the_sacrificed_card_is_a_new_object() {
    let mut db = catalog_db(&[]);
    let mut g = game(
        &mut db,
        json!([{"battlefield":[JAR,"Grizzly Bears"]},{"battlefield":[CRYPT]}]),
    );
    let jar = g.battlefield[0];
    assert!(g
        .check_action(A, &activate(jar, Target::Object(g.battlefield[1])))
        .is_err());
    assert!(g
        .check_action(A, &activate(jar, Target::Player(A)))
        .is_err());
    let grave = sacrifice(&mut g, jar, Target::Object(jar));
    resolve(&mut g);
    assert_eq!(g.obj(grave).regen_shields, 0);
    assert_eq!(g.obj(g.battlefield[1]).regen_shields, 0);
    assert_eq!(g.player(A).graveyard, vec![grave]);
}

#[test]
fn jar_replaces_one_destruction_including_lethal_damage_but_not_exile() {
    let mut db = catalog_db(&[]);
    for (name, spell) in [
        (CRYPT, "Shatter"),
        (KEEPER, "Shock"),
        (KEEPER, "Revoke Existence"),
    ] {
        let mut g = game(
            &mut db,
            json!([
                {"battlefield":[JAR,"Mountain","Plains","Mountain","Mountain"],"hand":[spell,"Shatter"]},
                {"battlefield":[name]}
            ]),
        );
        let jar = g.battlefield[0];
        let id = *g.battlefield.last().unwrap();
        let target = Target::Object(id);
        g.submit(A, Action::cast(g.player(A).hand[0], vec![target]))
            .unwrap();
        sacrifice(&mut g, jar, target);
        assert_eq!(g.obj(id).regen_shields, 0);
        resolve(&mut g);
        assert_eq!(g.obj(id).regen_shields, 1);
        assert!(!g.obj(id).tapped);
        resolve(&mut g);
        if spell == "Revoke Existence" {
            assert_eq!(g.obj(g.obj(id).moved_to.unwrap()).zone, Zone::Exile);
            continue;
        }
        assert!(g.battlefield.contains(&id));
        assert!(g.obj(id).tapped);
        assert_eq!((g.obj(id).regen_shields, g.obj(id).damage), (0, 0));
        g.submit(A, Action::cast(g.player(A).hand[0], vec![target]))
            .unwrap();
        resolve(&mut g);
        assert!(g.player(B).graveyard.contains(&g.obj(id).moved_to.unwrap()));
    }
    support::record(JAR);
}
