//! Per-card scenarios bound to real client callbacks and an independent bot run.
use super::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

#[path = "lunar_active.rs"]
mod active;
#[path = "lunar_static.rs"]
mod passive;
#[path = "lunar_spell.rs"]
mod spell;
#[path = "lunar_trigger.rs"]
mod trigger;

pub(super) fn ai(mut g: Game) {
    let id = g.player(A).hand.first().copied().unwrap_or_else(||g.player(A).graveyard[0]);
    let subgame = g.obj(id).card.name == "Shahrazad";
    let act = practice::bot(&g, A);
    assert!(
        matches!(act,Action::Cast{card,..}|Action::PlayLand{card,..} if card==id),
        "AI: {act:?}"
    );
    g.submit(A, act).unwrap();
    for _ in 0..100 {
        if g.cast_window().is_none()
            && g.stack.is_empty()
            && (!subgame || g.player(A).graveyard.iter().any(|&x|g.obj(x).card.name=="Shahrazad"))
            && matches!(g.pending(), Decision::Priority { .. })
        {
            assert!(!g.player(A).hand.contains(&id) && !g.player(A).graveyard.contains(&id));
            return;
        }
        let who = g.pending().player().expect("game over");
        let action =
            if g.cast_window().is_none() && matches!(g.pending(), Decision::Priority { .. }) {
                Action::Pass
            } else {
                practice::bot(&g, who)
            };
        g.submit(who, action).unwrap();
    }
    panic!("AI decision limit");
}

#[test]
fn lunar_resolution() {
    let mut db = practice::catalog_db(&[]);
    let data = include_str!("../lunar_cases.jsonl");
    super::leap_tests::run_cases(
        &mut db,
        data,
        data.lines().count(),
        "LUNAR",
        "lunar_tests::lunar_resolution",
        |g, row, frames, replies| {
            match row["lane"].as_str().unwrap() {
                "active" => active::run(g.clone(), row, |h, a| {
                    let id = match a {
                        Action::Activate { source, .. } | Action::ActivateMana { source, .. } => {
                            source
                        }
                        _ => unreachable!(),
                    };
                    super::stride_tests::tap::replay(h, row, h.obj(id).zone, a, frames, replies)
                }),
                "trigger" => trigger::check(g.clone(), row),
                "static" => passive::check(g.clone(), row),
                "spell" => spell::check(g.clone(), row),
                _ => panic!("unknown scenario type"),
            }
            ai(g.clone());
            let start = frames.len();
            super::wave_tests::drive(
                g,
                row,
                frames,
                replies,
                |_, row, menu, _| {
                    // Select a targeted mode, including the follow-up target click.
                    if matches!(row["name"].as_str(), Some("Ivory Charm" | "Recuperate"))
                        && menu.message == "选择施放模式"
                    {
                        return Some(menu.choices.iter().position(|c| c.key == "choice:1").unwrap());
                    }
                    None
                },
                |s, _| {
                    assert!(s.cast_window().is_none() && s.stack.is_empty());
                },
            );
            let name = row["name"].as_str().unwrap();
            if row["lane"] == "spell" && practice::printing(name).script.contains("A:SP$ Charm ") {
                let path = &frames[start..];
                let mode = path.iter().position(|f| f["result"]["operation"] == "mode")
                    .expect("modal spell must display the mode picker");
                let request = &path[mode]["result"]["view"]["request"];
                assert_eq!(request["message"], "选择施放模式");
                let choices = request["options"].as_array().unwrap().iter()
                    .filter(|o| o["id"].as_str().unwrap().starts_with("choice:")).count();
                assert_eq!(choices, if name == "Ivory Charm" { 3 } else { 2 });
                assert_eq!(path[mode]["result"]["option"], "choice:1");
                assert!(path[mode + 1..].iter().any(|f| f["result"]["operation"] == "target"));
            }
        },
    );
}
