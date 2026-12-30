//! Let the target's controller respond before a removal spell resolves.
//! Check both stack depths, state-based actions and end-of-turn cleanup.
use super::*;
use mtg_engine::{card::Keyword, Zone};
type Name = &'static str;

#[derive(Clone, Copy)]
enum Hit {
    Burn(i32, bool),
    Destroy,
    Bounce,
    Exile,
    Shrink(i32, i32),
    Minus(i32),
}
#[derive(Clone, Copy)]
struct Trick {
    name: Name,
    p: i32,
    t: i32,
    keywords: Name,
    permanent: bool,
}
#[derive(Clone, Copy)]
pub struct Case {
    source: Name,
    hit: Hit,
    trick: Trick,
    host: Name,
    power: i32,
    toughness: i32,
}

fn field(l: Name, key: &str) -> Option<Name> {
    l.split(" | ").find_map(|v| v.strip_prefix(key))
}
fn parse_card(
    n: Name,
    s: Name,
    hits: &mut Vec<(Name, Hit)>,
    tricks: &mut Vec<Trick>,
) -> Option<()> {
    let lines: Vec<_> = s.lines().collect();
    if lines.len() != 5 || !matches!(lines[2], "Types:Instant" | "Types:Sorcery") {
        return None;
    }
    let line = lines[3];
    let ty = field(line, "ValidTgts$ ")?;
    if !matches!(
        ty,
        "Any"
            | "Creature"
            | "Creature.YouCtrl"
            | "Creature,Planeswalker"
            | "Creature.YouDontCtrl"
            | "Creature.OppCtrl"
            | "Permanent"
    ) {
        return None;
    }
    if !line.split(" | ").skip(1).all(|v| {
        matches!(
            v.split('$').next().unwrap().trim(),
            "ValidTgts"
                | "SpellDescription"
                | "TgtPrompt"
                | "NumAtt"
                | "NumDef"
                | "KW"
                | "IsCurse"
                | "CounterType"
                | "CounterNum"
                | "Origin"
                | "Destination"
                | "NumDmg"
                | "ReplaceDyingDefined"
                | "NoRegen"
                | "NoPrevention"
        )
    }) {
        return None;
    }
    let instant = lines[2] == "Types:Instant";
    let friendly = matches!(ty, "Creature" | "Creature.YouCtrl");
    let enemy = ty != "Creature.YouCtrl";
    let hit = match line.split(" | ").next()? {
        "A:SP$ DealDamage" if enemy => Hit::Burn(
            field(line, "NumDmg$ ")?.parse().ok()?,
            field(line, "ReplaceDyingDefined$ ") == Some("Targeted"),
        ),
        "A:SP$ Destroy" if enemy => Hit::Destroy,
        "A:SP$ ChangeZone" if enemy && field(line, "Origin$ ") == Some("Battlefield") => {
            match field(line, "Destination$ ")? {
                "Hand" => Hit::Bounce,
                "Exile" => Hit::Exile,
                _ => return None,
            }
        }
        "A:SP$ Pump" => {
            let p = field(line, "NumAtt$ ").unwrap_or("0").parse().ok()?;
            let t = field(line, "NumDef$ ").unwrap_or("0").parse().ok()?;
            let keywords = field(line, "KW$ ").unwrap_or("");
            if t < 0 && enemy && keywords.is_empty() && !line.contains("ReplaceDyingDefined") {
                Hit::Shrink(p, t)
            } else {
                if instant
                    && friendly
                    && p >= 0
                    && t >= 0
                    && !line.contains("ReplaceDyingDefined")
                    && (keywords.is_empty()
                        || keywords.split(" & ").all(|k| {
                            matches!(
                                k,
                                "Trample"
                                    | "First Strike"
                                    | "Indestructible"
                                    | "Hexproof"
                                    | "Lifelink"
                                    | "Reach"
                                    | "Flying"
                                    | "Deathtouch"
                                    | "Double Strike"
                                    | "Haste"
                                    | "Fear"
                                    | "Infect"
                            )
                        }))
                {
                    tricks.push(Trick {
                        name: n,
                        p,
                        t,
                        keywords,
                        permanent: false,
                    });
                }
                return None;
            }
        }
        "A:SP$ PutCounter" => {
            let v = field(line, "CounterNum$ ")?.parse().ok()?;
            match field(line, "CounterType$ ")? {
                "P1P1" if instant && friendly => {
                    tricks.push(Trick {
                        name: n,
                        p: v,
                        t: v,
                        keywords: "",
                        permanent: true,
                    });
                    return None;
                }
                "M1M1" if enemy => Hit::Minus(v),
                _ => return None,
            }
        }
        _ => return None,
    };
    hits.push((n, hit));
    Some(())
}

pub fn matrix() -> Vec<Case> {
    let mut out = vec![];
    let mut hits = vec![];
    let mut tricks = vec![];
    let mut hosts = vec![];
    for c in practice::CARDS {
        let _ = parse_card(c.name, c.script, &mut hits, &mut tricks);
        let mut lines = c.script.lines();
        if !lines
            .nth(2)
            .is_some_and(|l| l.starts_with("Types:Creature "))
        {
            continue;
        }
        let Some((p, t)) = lines
            .next()
            .and_then(|l| l.strip_prefix("PT:"))
            .and_then(|l| l.split_once('/'))
        else {
            continue;
        };
        if lines.next().is_some() {
            continue;
        }
        if let (Ok(p), Ok(t)) = (p.parse::<i32>(), t.parse::<i32>()) {
            if t > 0 && t <= 10 {
                hosts.push((c.name, p, t));
            }
        }
    }
    assert!(!hosts.is_empty() && hits.len() > 20 && tricks.len() > 40);
    // One independently selected vanilla body per pair. Keeping the role in
    // the key makes a changed fixture visible when replaying a saved failure.
    for (source, hit) in hits {
        for &trick in &tricks {
            let h = source
                .bytes()
                .chain(trick.name.bytes())
                .fold(0u64, |a, c| a.wrapping_mul(31).wrapping_add(c.into()));
            let (host, power, toughness) = hosts[(h % hosts.len() as u64) as usize];
            out.push(Case {
                source,
                hit,
                trick,
                host,
                power,
                toughness,
            });
        }
    }
    out
}

impl Case {
    pub fn family(&self) -> &'static str {
        match self.hit {
            Hit::Burn(_, true) => "respond-burn-exile",
            Hit::Burn(..) => "respond-burn",
            Hit::Destroy => "respond-destroy",
            Hit::Bounce => "respond-bounce",
            Hit::Exile => "respond-exile",
            Hit::Shrink(..) => "respond-shrink",
            Hit::Minus(..) => "respond-minus",
        }
    }
    pub fn key(&self, seats: usize) -> String {
        format!(
            "{seats}|{}|{}|{}|{}",
            self.family(),
            self.source,
            self.trick.name,
            self.host
        )
    }
    pub fn check(self, db: &mut CardDb, seats: usize, row: &mut Value) {
        let b = PlayerId((seats - 1) as u8);
        let mut players = vec![json!({"life":20,"library":["Island","Island","Island"]}); seats];
        players[0]["hand"] = json!([self.source]);
        players[seats - 1]["hand"] = json!([self.trick.name]);
        players[seats - 1]["battlefield"] = json!([self.host]);
        let sc=serde_json::from_value(json!({"name":"respond","players":players,"start":{"turn":5,"active":0,"phase":"main1"}})).unwrap();
        let mut g: Game = scenario::build(db, &sc).unwrap().into();
        for j in [0, seats - 1] {
            for color in 0..6 {
                g.players[j]
                    .pool
                    .add_n(Mana::new(color, None, ManaVia::Effect), 8);
            }
        }
        let id = g.battlefield[0];
        let target = [Target::Object(id)];
        let spell = player_spell(&mut g, A, self.source, &target, row);
        let t = self.trick;
        let response = player_spell(&mut g, b, t.name, &target, row);
        row["stage"] = json!("resolve response");
        assert_eq!(g.stack.len(), 2);
        for _ in 0..seats {
            send(&mut g, Action::Pass);
        }
        assert_eq!(g.stack.len(), 1);
        assert_eq!(g.stack[0].source, spell);
        assert!(g
            .player(b)
            .graveyard
            .contains(&g.obj(response).moved_to.unwrap()));
        let mut p = self.power + t.p;
        let mut hp = self.toughness + t.t;
        let view = g.card_view(id);
        assert_eq!((view.power, view.toughness), (Some(p), Some(hp)));
        let has = |kw| t.keywords.split(" & ").any(|k| k == kw);
        for kw in t.keywords.split(" & ").filter(|s| !s.is_empty()) {
            assert!(
                view.keywords.contains(&Keyword::parse_simple(kw).unwrap()),
                "missing {kw}"
            );
        }
        let mut damage = 0;
        let mut counters = if t.permanent { t.t } else { 0 };
        let mut dest = Zone::Battlefield;
        if !has("Hexproof") {
            match self.hit {
                Hit::Burn(num, exile) => {
                    damage = num;
                    if damage >= hp && !has("Indestructible") {
                        dest = if exile { Zone::Exile } else { Zone::Graveyard };
                    }
                }
                Hit::Destroy if !has("Indestructible") => dest = Zone::Graveyard,
                Hit::Bounce => dest = Zone::Hand,
                Hit::Exile => dest = Zone::Exile,
                Hit::Shrink(a, d) => {
                    p += a;
                    hp += d;
                }
                Hit::Minus(n) => {
                    p -= n;
                    hp -= n;
                    counters -= n;
                }
                _ => (),
            }
            if hp <= 0 {
                dest = Zone::Graveyard;
            }
        }
        row["stage"] = json!("resolve original");
        settle(&mut g);
        assert!(g
            .player(A)
            .graveyard
            .contains(&g.obj(spell).moved_to.unwrap()));
        row["outcome"] = json!(if has("Hexproof") {
            "illegal-target"
        } else if dest != Zone::Battlefield {
            "removed"
        } else {
            "survived"
        });
        if dest != Zone::Battlefield {
            let next = g.obj(id).moved_to.expect("target did not move");
            assert_eq!(g.obj(next).zone, dest);
            assert_eq!(g.obj(next).owner, b);
            return;
        }
        assert!(g.battlefield.contains(&id));
        let view = g.card_view(id);
        assert_eq!((view.power, view.toughness), (Some(p), Some(hp)));
        assert_eq!(g.obj(id).damage, damage);
        row["stage"] = json!("cleanup");
        let start = g.turn;
        for _ in 0..90 {
            if g.turn != start {
                break;
            }
            let a = match g.pending() {
                Decision::Priority { .. } => Action::Pass,
                Decision::DeclareAttackers { .. } => practice::bot(&g, A),
                d => panic!("unexpected during cleanup: {d:?}"),
            };
            send(&mut g, a);
        }
        assert_ne!(g.turn, start);
        if self.toughness + counters <= 0 {
            let next = g.obj(id).moved_to.expect("died when pump expired");
            assert_eq!(g.obj(next).zone, Zone::Graveyard);
            row["outcome"] = json!("died-at-cleanup");
        } else {
            let end = g.card_view(id);
            assert_eq!(
                (end.power, end.toughness),
                (Some(self.power + counters), Some(self.toughness + counters))
            );
            assert!(end.keywords.is_empty());
            assert_eq!(g.obj(id).damage, 0);
        }
    }
}
