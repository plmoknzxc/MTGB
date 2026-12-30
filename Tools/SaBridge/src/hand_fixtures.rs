//! Prerequisites that need an actual prior action in both table sizes.
use super::*;

pub(super) fn prepare(
    g: &mut Game,
    _db: &mut CardDb,
    row: &Value,
    viewer: PlayerId,
    other: PlayerId,
) {
    let Some(setup) = row["hand_setup"].as_str() else {
        return;
    };
    let ready = |s: &Game| matches!(s.pending(), Decision::Priority { player } if player == viewer);
    let foe_creature = |s: &Game| {
        *s.battlefield
            .iter()
            .find(|&&id| s.obj(id).controller == other && s.is_creature(id))
            .expect("missing opposing creature")
    };
    match setup {
        "blockers" => {
            advance(g, |s| {
                s.active == other && matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            let attacker = foe_creature(g);
            g.submit(
                other,
                Action::DeclareAttackers {
                    attackers: vec![(attacker, Target::Player(viewer))],
                },
            )
            .unwrap();
            advance(
                g,
                |s| matches!(s.pending(), Decision::DeclareBlockers { player, .. } if player == viewer),
            );
            let blocks: Vec<_> = g
                .battlefield
                .iter()
                .filter(|&&id| g.obj(id).controller == viewer && g.is_creature(id))
                .map(|&id| (id, attacker))
                .collect();
            assert!(!blocks.is_empty());
            g.submit(viewer, Action::DeclareBlockers { blocks })
                .unwrap();
            advance(g, ready);
            assert_eq!(g.step, mtg_engine::Step::DeclareBlockers);
        }
        "precast" | "wound" => {
            let helper = g.player(viewer).hand[1];
            let mut targets = vec![];
            if setup == "wound" {
                targets.push(Target::Object(foe_creature(g)));
            }
            g.submit(viewer, Action::cast(helper, targets)).unwrap();
            advance(g, |s| ready(s) && s.stack.is_empty());
            if setup == "wound" {
                assert_eq!(g.obj(foe_creature(g)).damage, 2);
            }
        }
        "flashback" | "artifact_ability" => {
            advance(g, |s| {
                s.active == other
                    && s.step == mtg_engine::Step::Main1
                    && matches!(s.pending(), Decision::Priority { player } if player == other)
            });
            let flashback = setup == "flashback";
            let id = if flashback {
                g.player(other).graveyard[0]
            } else {
                *g.battlefield
                    .iter()
                    .find(|&&id| {
                        g.obj(id).controller == other && g.obj(id).card.name == "Hedron Archive"
                    })
                    .unwrap()
            };
            let action = g
                .legal_actions_of_card(other, id)
                .into_iter()
                .find(|a| {
                    if flashback {
                        matches!(a, Action::Cast { .. })
                    } else {
                        matches!(a, Action::Activate { .. })
                    }
                })
                .expect("no flashback or artifact activation");
            g.submit(other, action).unwrap();
            advance(g, ready);
            assert_eq!(g.stack.len(), 1, "response requires a live stack item");
        }
        _ => panic!("unknown hand setup {setup}"),
    }
}
