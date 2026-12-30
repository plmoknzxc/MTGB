//! Display metadata for audited hand abilities. Legality, costs,
//! zone changes and search candidates always come from the engine.
// Dual landcyclers have exactly two activated abilities, in keyword order.
// Keep the full script for cards with other abilities (e.g. unearth).
pub fn option(script: &str, index: usize) -> &str {
    let mut lines = script.lines().filter(|s| s.starts_with("K:TypeCycling:"));
    match (lines.next(), lines.next(), index) {
        (Some(first), Some(_), 0) => first,
        (Some(_), Some(second), 1) => second,
        _ => script,
    }
}

pub fn filter(script: &str) -> Option<&str> {
    let kind = script
        .lines()
        .find_map(|s| s.strip_prefix("K:TypeCycling:"))?
        .split_once(':')?
        .0;
    Some(if kind == "Basic" { "Land.Basic" } else { kind })
}

pub fn available(script: &str) -> bool {
    script.contains("\nK:Cycling:") || script.contains("\nK:TypeCycling:")
}

pub fn description(script: &str) -> String {
    if filter(script).is_some() {
        crate::practice::search_text(script)
    } else {
        "抓一张牌。".into()
    }
}

pub fn label(script: &str) -> String {
    let (prefix, cost) = script
        .lines()
        .find_map(|line| {
            if let Some(cost) = line.strip_prefix("K:Cycling:") {
                return Some(("循环", cost));
            }
            let (kind, cost) = line.strip_prefix("K:TypeCycling:")?.split_once(':')?;
            let tag = match kind {
                "Basic" => "基本地循环",
                "Land.Artifact" => "神器地循环",
                "Plains" => "平原循环",
                "Island" => "海岛循环",
                "Swamp" => "沼泽循环",
                "Mountain" => "山脉循环",
                "Forest" => "树林循环",
                _ => "类别循环",
            };
            Some((tag, cost.split(':').next()?))
        })
        .expect("validated cycling keyword");
    let payment = if cost == "PayLife<2>" {
        "支付2点生命，".into()
    } else {
        let symbols = cost
            .split_whitespace()
            .map(|m| format!("{{{m}}}"))
            .collect::<String>();
        format!("{symbols}: ")
    };
    format!("{prefix} {payment}弃掉此牌：{}", description(script))
}
