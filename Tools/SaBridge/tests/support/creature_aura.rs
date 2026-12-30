use super::*;

pub struct Case {
    name: &'static str,
    pt: (i32, i32),
    keys: &'static str,
    mode: &'static str,
}

pub fn case(name: &str) -> Option<Case> {
    let extra = match name {
        "Trollhide" => Some(("Trollhide", (2,2), "regen")),
        "Savage Silhouette" => Some(("Savage Silhouette", (2,2), "regen")),
        "Molting Snakeskin" => Some(("Molting Snakeskin", (2,0), "regen")),
        "Arachnus Web" => Some(("Arachnus Web", (0,0), "arrest")),
        _ => None
    };
    if let Some((name, pt, mode)) = extra {return Some(Case{name,pt,mode,keys:""});}
    let line = include_str!("../../aura_cases.tsv")
        .lines()
        .skip(1)
        .find(|line| line.split('\t').next() == Some(name))?;
    let fields: Vec<_> = line.split('\t').collect();
    Some(Case {
        name: fields[0],
        pt: (fields[1].parse().unwrap(), fields[2].parse().unwrap()),
        keys: fields[3],
        mode: fields[4],
    })
}

fn normalize(key: String) -> String {
    if key.starts_with("protectionfrom(") && key.contains("type(creature)") {
        return "protectioncreature".into();
    }
    if key.starts_with("protectionfrom(") && key.contains("[multicolor]") {
        return "protectionmulticolor".into();
    }
    if key.starts_with("ward(") && key.contains("generic: 1,") {
        return "ward1".into();
    }
    if let Some(land) = key
        .strip_prefix("landwalk(\"")
        .and_then(|s| s.strip_suffix("\")"))
    {
        return format!("{land}walk");
    }
    match key.as_str() {
        "protection(r)" => "protectionred".into(),
        "protection(b)" => "protectionblack".into(),
        "protection(g)" => "protectiongreen".into(),
        "protection(u)" => "protectionblue".into(),
        "allmustblock(none)" => "lure".into(),
        "poisonous(3)" => "poisonous3".into(),
        _ => key,
    }
}

impl Case {
    pub fn entry_life(&self) -> i32 {
        match self.mode {
            "pacify_gain" => 2,
            "favor_loss" => -1,
            "favor_gain" => 3,
            _ => 0,
        }
    }

    pub fn strip(&self) -> bool {
        matches!(
            self.mode,
            "freeze" | "Bird" | "Frog" | "Fish" | "Coward" | "Citizen" | "strip"
        )
    }

    pub fn check(&self, g: &Game, id: ObjectId, hosts: [ObjectId; 2], good: bool) {
        use mtg_engine::mana::Color::*;
        let name = self.name;
        let ch = g.characteristics(id);
        let set = self.strip() || matches!(self.mode, "set" | "base");
        let base = if set { 0 } else { 5 };
        assert_eq!(
            (ch.power, ch.toughness),
            (Some(base + self.pt.0), Some(base + self.pt.1)),
            "{name}"
        );
        assert_eq!(ch.abilities_removed, self.strip(), "{name}");
        let expected: BTreeSet<_> = self
            .keys
            .split(',')
            .filter(|k| !k.is_empty())
            .map(str::to_owned)
            .collect();
        let actual: BTreeSet<_> = keywords(g, id).into_iter().map(normalize).collect();
        assert_eq!(actual, expected, "{name}");
        assert_eq!(
            good,
            !self.strip()
                && self.pt.0 >= 0
                && self.pt.1 >= 0
                && !matches!(self.mode, "base" | "steal" | "noattack" | "pacify" | "pacify_gain" | "arrest")
                && !expected.contains("defender"),
            "{name}"
        );
        let owner = if id == hosts[0] { A } else { super::B };
        assert_eq!(
            g.obj(id).controller,
            if self.mode == "steal" { A } else { owner },
            "{name}"
        );
        assert_eq!(g.obj(id).owner, owner);
        let colors = match self.mode {
            "Frog" | "Fish" => vec![U],
            "Citizen" => vec![G, W],
            "freeze" => vec![G, U],
            "Zombie" => vec![G, B],
            "black" => vec![B],
            _ => vec![G],
        };
        assert_eq!(ch.colors, colors, "{name}");
        match self.mode {
            "Knight" | "Giant" | "Zombie" => {
                assert!(ch.types.has_subtype("Bear") && ch.types.has_subtype(self.mode))
            }
            "Frog" | "Fish" | "Bird" | "Citizen" | "Coward" => {
                assert_eq!(ch.types.subtypes, [self.mode])
            }
            "freeze" => assert!(ch.types.has_subtype("Bird") && ch.types.has_subtype("Wall")),
            "any" => assert_eq!(g.tail_block_capacity(id), None),
            "extra" => assert_eq!(g.tail_block_capacity(id), Some(2)),
            "legend" => assert!(format!("{:?}", ch.types.supertypes).contains("Legendary")),
            _ => {}
        }
        if self.mode == "Citizen" {
            assert_eq!(g.card_view(id).name, "Legitimate Businessperson");
        }
        if matches!(self.mode, "pacify" | "pacify_gain" | "arrest") {
            // SA filters out sidelined blockers before checking individual pairings.
            assert!(g.cant_block(id), "{name}");
            if id == hosts[1] {
                let mut combat = g.clone();
                for _ in 0..24 {
                    match combat.pending() {
                        Decision::DeclareAttackers { .. } => combat.submit(A, Action::DeclareAttackers {
                            attackers: vec![(hosts[0], Target::Player(super::B))]
                        }).unwrap(),
                        Decision::DeclareBlockers { candidates, .. } => {
                            assert!(!candidates.contains(&id), "{name}");
                            assert!(combat.submit(super::B, Action::DeclareBlockers {
                                blocks: vec![(id, hosts[0])]
                            }).is_err(), "{name}");
                            return;
                        }
                        _ => { pass(&mut combat); continue; }
                    };
                }
                panic!("{name}: no blocker decision");
            }
        }
        if id == hosts[0] {
            assert_eq!(
                g.attack_candidates().contains(&id),
                !expected.contains("defender") && !matches!(self.mode, "noattack" | "pacify" | "pacify_gain" | "arrest"),
                "{name}"
            );
            if self.mode == "unblockable" {
                assert!(!g.can_block(hosts[1], id));
            }
            if self.mode == "arrest" {
                assert!(!g.legal_actions_of_card(A, id).iter().any(|a| matches!(a, Action::Activate { .. })));
            }
            if self.mode == "noblock" {
                assert!(!g.can_block(id, hosts[1]), "{name}");
            }
            if expected.contains("protectioncreature") || expected.contains("protectiongreen") {
                assert!(!g.can_block(hosts[1], id));
            }
        }
    }
}
