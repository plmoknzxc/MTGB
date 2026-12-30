//! Positive and negative controls for granted abilities and overlapping bonuses.
use super::*;
fn settle(g: &mut Game) {
    for _ in 0..60 {
        if matches!(g.pending(), Decision::Priority { player: A }) && g.stack.is_empty() {
            return;
        }
        let (who, a) = scenario::default_answer(g).unwrap();
        g.submit(who, a).unwrap();
    }
    panic!("unsettled anthem {:?}", g.pending())
}
pub(super) fn verify(n: &str) -> bool {
    if !matches!(
        n,
        "Samut, Voice of Dissent"
            | "Ruination Guide"
            | "Thistledown Liege"
            | "Invigorating Hot Spring"
            | "Glory to the Empire!"
            | "Bria, Riptide Rogue"
            | "Matt Murdock, Justice Seeker"
    ) {
        return false;
    }
    let mut db = catalog_db(&[
        "Name:Lunar Ally\nManaCost:W U\nTypes:Creature Soldier\nPT:2/2",
        "Name:Lunar Other\nManaCost:2\nTypes:Creature Construct\nPT:2/2",
    ]);
    let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":n,"players":[
        {"battlefield":[n,"Lunar Ally","Lunar Other","Forest","Forest","Island","Island","Island"],"hand":["Battlegrowth","Boomerang"]},
        {"battlefield":["Lunar Ally","Lunar Other"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    let (src, x, y, u, v) = (
        g.battlefield[0],
        g.battlefield[1],
        g.battlefield[2],
        g.battlefield[8],
        g.battlefield[9],
    );
    let has = |g: &Game, c, k: &str| {
        g.card_view(c)
            .keywords
            .iter()
            .any(|kw| format!("{kw:?}").starts_with(k))
    };
    if matches!(
        n,
        "Matt Murdock, Justice Seeker" | "Invigorating Hot Spring"
    ) {
        let grant = if n.starts_with("Matt") {
            "Ward"
        } else {
            "Haste"
        };
        assert!(!has(&g, x, grant));
        cast(&mut g, "Battlegrowth", vec![Target::Object(x)]);
        settle(&mut g);
        assert!(has(&g, x, grant) && !has(&g, y, grant) && !has(&g, u, grant));
        cast(&mut g, "Boomerang", vec![Target::Object(src)]);
        settle(&mut g);
        assert!(!has(&g, x, grant));
        return true;
    }
    let grant = match n {
        "Samut, Voice of Dissent" => Some("Haste"),
        "Glory to the Empire!" => Some("Melee"),
        "Bria, Riptide Rogue" => Some("Prowess"),
        _ => None,
    };
    for enabled in [true, false] {
        for c in [x, y, u, v] {
            if let Some(k) = grant {
                assert_eq!(has(&g, c, k), enabled && (c == x || c == y), "{n} {c:?}")
            }
            // Casting Boomerang triggers the granted prowess before Bria leaves.
            let bonus = if !enabled && n == "Bria, Riptide Rogue" && (c == x || c == y) {
                (1, 1)
            } else if !enabled {
                (0, 0)
            } else if n == "Thistledown Liege" && c == x {
                (2, 2)
            } else if n == "Ruination Guide" && c == y {
                (1, 0)
            } else {
                (0, 0)
            };
            check(&g, c, (2, 2), bonus, n);
        }
        if enabled {
            cast(&mut g, "Boomerang", vec![Target::Object(src)]);
            settle(&mut g);
            assert!(!g.battlefield.contains(&src))
        }
    }
    true
}
