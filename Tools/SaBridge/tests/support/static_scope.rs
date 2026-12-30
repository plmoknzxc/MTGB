use mtg_engine::{scenario, Action, CardDb, Decision, Game, ObjectId, PlayerId, Target};
use mtgb_sa::{catalog_db, Printing};
use serde_json::json;

impl Scope {
    pub fn personal(&self, db: &mut CardDb, p: &Printing) {
        let n = p.name;
        let pt = p
            .script
            .lines()
            .find_map(|l| l.strip_prefix("PT:"))
            .unwrap()
            .split_once('/')
            .unwrap();
        let base = (pt.0.parse::<i32>().unwrap(), pt.1.parse::<i32>().unwrap());
        let filter = self.filter;
        let threshold = match filter {
            "Hand7" | "Grave7" => 7,
            "Opp8" => 8,
            "Spell2" => 2,
            "Spell3" => 3,
            "Permanent4" => 4,
            _ => 2,
        };
        for amount in 0..=threshold + 1 {
            let mut own = vec![n];
            let mut opp = vec![];
            let mut hand = vec![];
            let mut gy = vec![];
            let mut their_gy = vec![];
            let hits = match filter {
                "Always" => 1,
                "Untapped" => i32::from(amount == 0),
                "TappedLands" => {
                    own.extend(vec!["Island"; amount]);
                    opp.push("Island");
                    i32::from(amount == 0)
                }
                "Plains" | "Merfolk" | "Timberpack Wolf" | "Artifact" | "Goblin" | "Giant"
                | "Mountain" | "Wastes" | "Squirrel" | "Enchantment" | "Legendary" => {
                    let card = match filter {
                        "Merfolk" => "Scope Merfolk",
                        "Artifact" => "Scope Relic",
                        "Goblin" => "Scope Goblin",
                        "Giant" => "Scope Giant",
                        "Squirrel" => "Scope Squirrel",
                        "Enchantment" => "Scope Shrine",
                        "Legendary" => "Scope Legendary",
                        _ => filter,
                    };
                    own.push("Scope Other");
                    if filter == "Legendary" && amount > 1 {
                        continue;
                    }
                    own.extend(vec![card; amount]);
                    opp.push(card);
                    match filter {
                        "Squirrel" | "Enchantment" => amount as i32 + 1,
                        "Plains" | "Merfolk" => i32::from(amount > 0),
                        _ => amount as i32,
                    }
                }
                "OppCreature" => {
                    own.push("Scope Other");
                    opp.push("Scope Relic");
                    opp.extend(vec!["Scope Other"; amount]);
                    amount as i32
                }
                "Hand" | "Hand0" | "Hand1" | "Hand7" => {
                    hand = vec!["Island"; amount];
                    match filter {
                        "Hand" => amount as i32,
                        "Hand0" => i32::from(amount == 0),
                        "Hand1" => i32::from(amount <= 1),
                        _ => i32::from(amount >= 7),
                    }
                }
                "Spell2" | "Spell3" | "Grave7" | "Permanent4" | "Empty" => {
                    their_gy = vec!["Scope Other"; 8];
                    if filter == "Permanent4" {
                        gy.push("Shock");
                    }
                    if filter.starts_with("Spell") {
                        gy.push("Scope Other");
                    }
                    for i in 0..amount {
                        gy.push(if filter.starts_with("Spell") {
                            if i % 2 == 0 {
                                "Shock"
                            } else {
                                "Wrath of God"
                            }
                        } else if i % 2 == 0 {
                            "Scope Other"
                        } else {
                            "Swamp"
                        });
                    }
                    if filter == "Empty" {
                        i32::from(amount == 0)
                    } else {
                        i32::from(amount >= threshold)
                    }
                }
                "Opp8" | "OppDead" => {
                    gy = vec!["Scope Other"; 8];
                    if filter == "OppDead" {
                        their_gy.push("Swamp");
                    }
                    their_gy.extend(vec!["Scope Other"; amount]);
                    if filter == "Opp8" {
                        i32::from(amount >= 8)
                    } else {
                        amount as i32
                    }
                }
                _ => panic!("{filter}"),
            };
            let state = json!({"name":n,"players":[
                {"battlefield":own,"hand":hand,"graveyard":gy,"library":["Swamp"]},
                {"battlefield":opp,"graveyard":their_gy,"library":["Island"]}],
                "start":{"turn":4,"active":0,"phase":"main1"}});
            let mut g = scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap();
            let id = find(&g, n, A);
            if filter == "Untapped" && amount != 0 {
                while !matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                    pass(&mut g);
                }
                g.submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(id, Target::Player(B))],
                    },
                )
                .unwrap();
                assert!(g.obj(id).tapped);
            }
            let v = g.card_view(id);
            assert_eq!(
                (v.power, v.toughness),
                (
                    Some(base.0 + hits * self.delta.0),
                    Some(base.1 + hits * self.delta.1)
                ),
                "{n} {amount}"
            );
            if self.effect != "-" {
                assert_eq!(key(&g, id, self.effect), hits > 0, "{n} {amount}");
            }
            if self.effect.starts_with("Block") {
                let count = match self.effect {
                    "Block2" => 2,
                    "Block8" => 8,
                    "BlockAny" => 10,
                    _ => unreachable!(),
                };
                let state = json!({"name":n,"players":[{"battlefield":vec!["Scope Other";count+1],"library":["Swamp"]},
                    {"battlefield":[n],"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}});
                let mut game =
                    scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap();
                while !matches!(game.pending(), Decision::DeclareAttackers { .. }) {
                    pass(&mut game);
                }
                let blocker = find(&game, n, B);
                let pairs: Vec<_> = game
                    .battlefield
                    .iter()
                    .filter(|&&i| i != blocker)
                    .map(|&i| (blocker, i))
                    .collect();
                game.submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: pairs
                            .iter()
                            .map(|&(_, id)| (id, Target::Player(B)))
                            .collect(),
                    },
                )
                .unwrap();
                while !matches!(game.pending(), Decision::DeclareBlockers { .. }) {
                    pass(&mut game);
                }
                if self.effect != "BlockAny" {
                    assert!(
                        game.submit(
                            B,
                            Action::DeclareBlockers {
                                blocks: pairs.clone()
                            }
                        )
                        .is_err(),
                        "{n}"
                    );
                }
                game.submit(
                    B,
                    Action::DeclareBlockers {
                        blocks: if self.effect == "BlockAny" {
                            pairs
                        } else {
                            pairs[..count].to_vec()
                        },
                    },
                )
                .unwrap();
                break;
            }
        }
    }
}
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

pub struct Scope {
    pub side: &'static str,
    filter: &'static str,
    effect: &'static str,
    delta: (i32, i32),
}

pub fn scope(name: &str) -> Option<Scope> {
    let row = include_str!("../../scope_cases.tsv")
        .lines()
        .skip(1)
        .find(|r| r.split('\t').next() == Some(name))?;
    let f: Vec<_> = row.split('\t').collect();
    Some(Scope {
        side: f[1],
        filter: f[2],
        effect: f[3],
        delta: (f[4].parse().unwrap(), f[5].parse().unwrap()),
    })
}

pub fn db() -> CardDb {
    let mut scripts=vec![
        "Name:Scope Reset\nManaCost:0\nTypes:Instant\nA:SP$ ChangeZoneAll | ChangeType$ Card.namedCrystalline Sliver | Origin$ Battlefield | Destination$ Hand | SpellDescription$ Return Crystalline Sliver.".to_owned(),
        "Name:Scope Counter\nManaCost:0\nTypes:Instant\nA:SP$ PutCounter | ValidTgts$ Creature | CounterType$ P1P1 | CounterNum$ 1 | SpellDescription$ Put a +1/+1 counter on target creature.".to_owned(),
        "Name:Scope Relic\nManaCost:1\nTypes:Artifact".into(),
        "Name:Scope Shrine\nManaCost:1\nTypes:Enchantment".into(),
    ];
    for t in [
        "Sliver",
        "Merfolk",
        "Goblin",
        "Elemental",
        "Giant",
        "Warrior",
        "Human",
        "Skeleton",
        "Zombie",
        "Knight",
        "Squirrel",
        "Fungus",
        "Saproling",
        "Soldier",
        "Spirit",
        "Wall",
        "Warlock",
        "Eldrazi Spawn",
        "Eldrazi",
        "Spawn",
        "Pirate",
        "Other",
        "White",
        "Green",
        "Black",
        "Multi",
        "Machine",
        "Legendary",
        "Vehicle",
        "Flying",
        "Islandwalk",
        "Vigilance",
    ] {
        let (cost, types, kw) = match t {
            "Vehicle" => ("1", "Artifact Vehicle", ""),
            "Machine" => ("1", "Artifact Creature Golem", ""),
            "Legendary" => ("R", "Legendary Creature Dragon", ""),
            "Black" => ("B", "Creature Bear", ""),
            "Green" => ("G", "Creature Bear", ""),
            "White" => ("W", "Creature Bear", ""),
            "Multi" => ("W G", "Creature Bear", ""),
            "Flying" => ("U", "Creature Bird", "\nK:Flying"),
            "Vigilance" => ("R", "Creature Bear", "\nK:Vigilance"),
            "Islandwalk" => ("U", "Creature Fish", "\nK:Landwalk:Island"),
            "Other" => ("R", "Creature Bear", ""),
            _ => ("R", "", ""),
        };
        let ty = if types.is_empty() {
            format!("Creature {t}")
        } else {
            types.into()
        };
        scripts.push(format!(
            "Name:Scope {t}\nManaCost:{cost}\nTypes:{ty}\nPT:5/5{kw}"
        ));
    }
    catalog_db(&scripts.iter().map(String::as_str).collect::<Vec<_>>())
}

fn key(g: &Game, id: ObjectId, k: &str) -> bool {
    let keys = format!("{:?}", g.characteristics(id).keywords);
    match k {
        "-" => true,
        "BlockAny" => g.tail_block_capacity(id).is_none(),
        "Block2" => g.tail_block_capacity(id) == Some(2),
        "Block8" => g.tail_block_capacity(id) == Some(8),
        "Five" => g.characteristics(id).colors.len() == 5,
        "Colorless" => g.characteristics(id).colors.is_empty(),
        "Black" => format!("{:?}", g.characteristics(id).colors) == "[B]",
        "Humility" => g.characteristics(id).abilities_removed && keys == "[]",
        "Ground" => !keys.contains("Flying") && !keys.contains("Landwalk"),
        "ProtB" => keys.contains("Protection(B)"),
        "ProtR" => keys.contains("Protection(R)"),
        "WardLife" => keys.contains("Ward(") && keys.contains("Life") && keys.contains("2"),
        "Ward1" => keys.contains("Ward(") && keys.contains("generic: 1,"),
        "Poisonous1" => keys.contains("Poisonous(1)"),
        "Frenzy1" => keys.contains("Frenzy(1)"),
        "Absorb1" => keys.contains("Absorb(1)"),
        _ if k.ends_with("walk") => {
            keys.contains(&format!("Landwalk(\"{}\")", k.trim_end_matches("walk")))
        }
        _ => keys.contains(k),
    }
}
fn pass(g: &mut Game) {
    let Decision::Priority { player } = g.pending() else {
        panic!("{:?}", g.pending())
    };
    g.submit(player, Action::Pass).unwrap();
}
fn cast(g: &mut Game, n: &str, t: Option<ObjectId>) {
    let id = *g
        .player(A)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .unwrap();
    g.submit(
        A,
        Action::cast(id, t.into_iter().map(Target::Object).collect()),
    )
    .unwrap_or_else(|e| panic!("{n}: {e}"));
    pass(g);
    pass(g);
}
fn find(g: &Game, n: &str, owner: PlayerId) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == n && g.obj(id).owner == owner)
        .unwrap_or_else(|| panic!("{n}"))
}

impl Scope {
    pub fn group(&self, db: &mut CardDb, p: &Printing) {
        let n = p.name;
        // Select positives and near-misses independently of the SA selector.
        let (yes, no): (&[&str], &[&str]) = match self.filter {
            "Eldrazi Spawn" => (&["Eldrazi Spawn"], &["Eldrazi", "Spawn"]),
            "Goblin,Elemental" => (&["Goblin", "Elemental"], &["Other"]),
            "Skeleton,Zombie" => (&["Skeleton", "Zombie"], &["Other"]),
            "Fungus,Saproling" => (&["Fungus", "Saproling"], &["Other"]),
            "Artifact,Enchantment" => (&["Relic", "Machine", "Shrine"], &["Other"]),
            "Artifact" => (&["Relic", "Machine"], &["Shrine", "Other"]),
            "Machine" => (&["Machine"], &["Relic", "Other"]),
            "Vehicle" => (&["Vehicle"], &["Machine", "Other"]),
            "Historic" => (&["Machine", "Legendary"], &["Relic", "Other"]),
            "Multi" => (&["Multi"], &["Green", "White"]),
            "Creature" => (&["Other", "Flying"], &["Relic"]),
            "AirIsland" => (&["Flying", "Islandwalk"], &["Vigilance"]),
            "Vanilla" => (&["Other"], &["Flying", "Vigilance"]),
            "Land" => (&["Island"], &["Relic", "Other"]),
            "Counter" => (&["Other"], &["Flying"]),
            "Tapped" => (&["Other"], &["Flying"]),
            "Untapped" => (&["Flying"], &["Other"]),
            "Attack" => (&["Other"], &["Flying"]),
            "PirateAttack" => (&["Pirate"], &["Other"]),
            _ => (std::slice::from_ref(&self.filter), &["Other"]),
        };
        let name = |tag: &str| {
            if tag == "Island" {
                tag.to_owned()
            } else {
                format!("Scope {tag}")
            }
        };
        let samples = yes.iter().chain(no).map(|s| name(s)).collect::<Vec<_>>();
        let mut own = samples.clone();
        for sym in p.script.lines().nth(1).unwrap()[9..].split_whitespace() {
            own.extend(vec![
                match sym {
                    "W" => "Plains",
                    "U" => "Island",
                    "B" => "Swamp",
                    "R" => "Mountain",
                    _ => "Forest",
                }
                .to_owned();
                sym.parse().unwrap_or(1)
            ]);
        }
        own.extend(["Island".into(), "Island".into()]);
        let state = json!({"name":n,"players":[{"hand":[n,"Boomerang","Scope Reset","Scope Counter","Scope Counter"],"battlefield":own,"library":["Forest"]},
            {"battlefield":samples,"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}});
        let mut g = scenario::build(db, &serde_json::from_value(state).unwrap()).unwrap();
        let mut checks = vec![];
        for player in [A, B] {
            for (i, s) in samples.iter().enumerate() {
                let id = find(&g, s, player);
                if s == "Scope Other" {
                    if self.filter == "Counter" {
                        cast(&mut g, "Scope Counter", Some(id));
                    }
                    if matches!(self.filter, "Tapped" | "Untapped") {
                        std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
                    }
                }
                let hit =
                    i < yes.len() && (self.side == "all" || (self.side == "own") == (player == A));
                checks.push((id, hit));
            }
        }
        let original = g.clone();
        cast(&mut g, n, None);
        let src = find(&g, n, A);
        let attacking = matches!(self.filter, "Attack" | "PirateAttack");
        let mut combat = g.clone();
        if attacking {
            while !matches!(combat.pending(), Decision::DeclareAttackers { .. }) {
                pass(&mut combat);
            }
            let mut attackers = vec![(checks[0].0, Target::Player(B))];
            if self.filter == "PirateAttack" {
                attackers.push((checks[1].0, Target::Player(B)));
            }
            combat
                .submit(A, Action::DeclareAttackers { attackers })
                .unwrap();
        }
        let mut removed = g.clone();
        if n == "Crystalline Sliver" {
            cast(&mut removed, "Scope Reset", None);
        } else {
            cast(&mut removed, "Boomerang", Some(src));
        }
        assert!(!removed.battlefield.contains(&src), "{n}");
        for (id, hit) in checks {
            let base = original.characteristics(id);
            for (game, enabled) in [(&g, hit && !attacking), (&combat, hit), (&removed, false)] {
                let ch = game.characteristics(id);
                let desc = format!("{n} on {} {:?}", base.name, game.obj(id).owner);
                let delta = if enabled { self.delta } else { (0, 0) };
                let expected = if enabled && self.effect == "Humility" {
                    (Some(1), Some(1))
                } else {
                    (
                        base.power.map(|x| x + delta.0),
                        base.toughness.map(|y| y + delta.1),
                    )
                };
                assert_eq!((ch.power, ch.toughness), expected, "{desc}");
                if enabled {
                    assert!(
                        key(game, id, self.effect),
                        "{desc} {:?} {:?}",
                        ch.keywords,
                        ch.colors
                    );
                } else {
                    assert_eq!(ch.keywords, base.keywords, "{desc}");
                    assert_eq!(ch.colors, base.colors, "{desc}");
                    assert_eq!(
                        game.tail_block_capacity(id),
                        original.tail_block_capacity(id),
                        "{desc}"
                    );
                }
            }
        }
    }
}
