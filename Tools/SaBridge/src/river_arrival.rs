include!("river_permanent.rs");

const ROCK: &str = "Memnite";

fn kill(g: &mut Game, id: ObjectId) {
    advance(g, |s| quiet(s) && s.pending().player() == Some(B));
    let m = g.player(B).hand[0];
    submit(g, Action::cast(m, vec![Target::Object(id)]));
    advance(g, quiet);
    assert!(!g.battlefield.contains(&id));
}

pub(super) fn resolved(g: &Game, r: &Value) {
    use Keyword::*;
    let n = name(r);
    let i = idx(r);
    let a = g.player(A);
    let b = g.player(B);
    let id = || find(g, n);
    let bear = || find(g, BEAR);
    let elf = "Llanowar Elves";
    let mut h = g.clone();
    let hand = |n| count(g, &a.hand, n);
    let grave = |n| count(g, &b.graveyard, n);
    let plus = |x| {
        g.obj(x)
            .counters
            .get(&CounterKind::P1P1)
            .copied()
            .unwrap_or(0)
    };
    let pump = |x: i32| assert_eq!(stats(g, bear()), (2 + x, 2 + x));
    let foe = "Rumbling Baloth";

    let spell = |h: &mut Game, name: &str| {
        let c = *h
            .player(A)
            .hand
            .iter()
            .find(|&&o| h.obj(o).card.name == name)
            .unwrap();
        submit(h, Action::cast(c, vec![]));
        advance(h, quiet);
    };
    let tokens = |h: &Game, t: &str| {
        h.battlefield
            .iter()
            .filter(|&&c| h.obj(c).token && h.characteristics(c).types.has_subtype(t))
            .count()
    };
    let other = |h: &mut Game| advance(h, |s| s.active == B && s.step == Step::Main1 && quiet(s));
    let energy = || {
        assert_eq!(
            a.counters.get(&CounterKind::Named("ENERGY".into())),
            Some(&2)
        )
    };

    let attack_bonus = |h: &mut Game| {
        attack(h, id());
        assert_eq!(stats(h, bear()), (4, 4))
    };
    let dropped = |h: &mut Game| {
        let card = h.player(A).hand[0];
        submit(h, Action::PlayLand { card, back: false });
        advance(h, quiet)
    };
    let tapped = |n| assert!(g.obj(find(g, n)).tapped);
    match i {
        7099 => assert_eq!(plus(bear()), 1),
        7100 | 7158 => {
            assert_eq!(b.life, 38);
            assert_eq!(a.life, if i == 7100 { 39 } else { 40 });
        }
        7101 => assert_eq!(grave("Storm Crow"), 1),
        7102 => {
            assert_eq!(a.hand.len(), 3);
            other(&mut h);
            assert_eq!(h.player(A).life, 34)
        }
        7103 => {
            assert_eq!(plus(id()), 1);
            assert_eq!(hand(ROCK), 1);
            assert_eq!(count(g, &a.graveyard, ROCK), 1)
        }
        7104 => tapped(BEAR),
        7105 | 7109 => {
            pump(1);
            assert_eq!(plus(bear()), 1);
            assert!(kw(g, bear(), Trample))
        }
        7106 => assert_eq!(hand("Plains"), 1),
        7107 => {
            assert_eq!(stats(g, bear()), (3, 2));
            assert!(kw(g, bear(), Haste));
            other(&mut h);
            assert_eq!(stats(&h, bear()), (2, 2));
            assert!(!kw(&h, bear(), Haste))
        }
        7108 => assert_eq!(grave(elf), 1),
        7110 => {
            for host in [bear(), find(g, ROCK)] {
                assert!(kw(g, host, Vigilance));
                assert_eq!(stats(g, host).0, if host == bear() { 4 } else { 3 })
            }
            other(&mut h);
            assert_eq!(
                kw(&h, bear(), Vigilance),
                g.obj(id()).attached_to == Some(bear())
            )
        }
        7111 | 7142 => {
            if i == 7111 {
                pump(1)
            } else {
                assert!(kw(g, bear(), Trample))
            }
            other(&mut h);
            assert_eq!(stats(&h, bear()), (2, 2));
            assert!(!kw(&h, bear(), Trample))
        }
        7112 => {
            tapped(elf);
            tapped(foe);
            assert!(!g.obj(id()).tapped)
        }
        7113 | 7127 => {
            assert!(a.hand.is_empty());
            if i == 7127 {
                pump(1)
            };
            search(n, i == 7113);
        }
        7114 => {
            dropped(&mut h);
            assert!(h.obj(find(g, elf)).tapped)
        }
        7115 => {
            assert_eq!(a.hand.len(), 1);
            let text = practice::printing(n)
                .script
                .split("Spellbook$ ")
                .nth(1)
                .unwrap()
                .lines()
                .next()
                .unwrap();
            assert!(text.split(',').any(|x| x == g.obj(a.hand[0]).card.name));
            for option in text.split(',') {
                assert_eq!(
                    &g.outside_card_def(id(), option).expect(option).name,
                    option
                );
            }
        }
        7116 | 7165 | 7168 => {
            let c = find(g, if i == 7116 { "Raging Goblin" } else { elf });
            assert!(g.obj(c).tapped);
            other(&mut h);
            assert!(h.obj(c).tapped)
        }
        7117 => {
            assert!(!a.exile.is_empty());
            assert_eq!(a.library.len() + a.exile.len(), 20);
            other(&mut h);
            advance(&mut h, |s| {
                s.active == A && s.step == Step::Main1 && quiet(s)
            });
            assert_eq!(h.player(A).exile.len() + 1, a.exile.len())
        }
        7118 => {
            assert!(kw(g, id(), Lifelink));
            assert!(kw(g, a.hand[0], Lifelink));
            spell(&mut h, foe);
            assert!(kw(&h, find(&h, foe), Lifelink));
            attack(&mut h, id());
            assert_eq!(h.player(A).hand.len(), 1);
            assert!(kw(&h, h.player(A).hand[0], Lifelink));
        }
        7119 => {
            dropped(&mut h);
            assert_eq!(tokens(&h, "Robot"), 1);
            let robot = *h.battlefield.iter().find(|&&c| h.obj(c).token).unwrap();
            assert_eq!(stats(&h, robot), (2, 2))
        }
        7120 => {
            assert!(!g.is_creature(id()));
            spell(&mut h, "Ornithopter");
            assert_eq!(stats(&h, id()), (4, 4));
            other(&mut h);
            assert!(!h.is_creature(id()))
        }
        7121 | 7145 => {
            pump(if i == 7121 { 2 } else { 1 });
            other(&mut h);
            assert_eq!(stats(&h, bear()), (2, 2))
        }
        7122 | 7143 => {
            tapped(elf);
            let c = find(g, elf);
            assert!(!g.obj(c).counters.is_empty());
            other(&mut h);
            assert!(h.obj(c).tapped);
            assert!(h.obj(c).counters.is_empty());
        }
        7123 => {
            assert_eq!(hand("Plains"), 1);
            assert_eq!(count(g, &a.graveyard, "Forest"), 1)
        }
        7124 => {
            assert_eq!(plus(bear()), 1);
            assert_eq!(plus(id()), 1)
        }
        7125 => {
            assert_eq!(hand("Shock"), 1);
            specialize_gale(r)
        }
        7126 => assert_eq!(g.obj(*a.library.last().unwrap()).card.name, "Hill Giant"),
        7128 => {
            assert!(kw(g, bear(), Trample) && kw(g, bear(), Indestructible));
            assert_eq!(stats(g, bear()), (4, 2));
            other(&mut h);
            assert!(!kw(&h, bear(), Trample) && !kw(&h, bear(), Indestructible))
        }
        7129 => {
            tapped(n);
            assert_eq!(plus(bear()), 2)
        }
        7130 => {
            assert_eq!(grave("Plains"), 2);
            kill(&mut h, id());
            assert_eq!(count(&h, &h.player(B).graveyard, elf), 1)
        }
        7131 => {
            assert_eq!(a.exile.len(), 2);
            kill(&mut h, id());
            assert!(h.player(A).exile.is_empty());
            assert_eq!(count(&h, &h.player(A).graveyard, BEAR), 1)
        }
        7132 => {
            assert_eq!(b.life, 39);
            spell(&mut h, "Glorious Anthem");
            assert_eq!(h.player(B).life, 38)
        }
        7133 => assert_eq!(hand(ROCK), 1),
        7134 => {
            pump(1);
            attack(&mut h, id());
            assert_eq!(
                h.obj(find(g, ROCK)).counters.get(&CounterKind::P1P1),
                Some(&1)
            )
        }
        7135 => {
            assert_eq!(plus(bear()), 1);
            attack_bonus(&mut h)
        }
        7136 => {
            assert_eq!(grave("Plains"), 2);
            assert_eq!(g.obj(*a.library.last().unwrap()).card.name, "Shock");
            assert_eq!(a.graveyard.len(), 1)
        }
        7137 => {
            assert_eq!(tokens(g, "Rabbit"), 2);
            for &c in &g.battlefield {
                if g.obj(c).token {
                    assert_eq!(stats(g, c), (1, 1))
                }
            }
        }
        7138 => {
            assert_eq!(plus(id()), 2);
            assert_eq!(a.graveyard.len(), 1)
        }
        7139 => {
            energy();
            attack(&mut h, id());
            assert!(kw(&h, id(), FirstStrike));
            advance(&mut h, |x| x.step == Step::Main2);
            assert_eq!(h.obj(id()).counters.get(&CounterKind::P1P1), Some(&1));
        }
        7140 | 7156 => {
            let c = find(g, "Changeling Outcast");
            let key = || if i == 7140 { FirstStrike } else { Lifelink };
            assert!(kw(g, c, key()));
            other(&mut h);
            assert!(!kw(&h, c, key()))
        }
        7141 => {
            let c = find(g, "Walking Corpse");
            assert_eq!(hand("Plains"), 1);
            assert!(g.cant_block(c));
            other(&mut h);
            advance(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. }) || s.step == Step::Main2
            });
            assert!(h
                .submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(c, Target::Player(A))]
                    }
                )
                .is_err())
        }
        7144 => {
            assert_eq!(plus(id()), 2);
            attack(&mut h, id());
            assert_eq!(h.obj(id()).counters.get(&CounterKind::P1P1), Some(&4));
        }
        7146 => {
            let c = find(g, "Changeling Outcast");
            assert_eq!(stats(g, c), (3, 3));
            declare(&mut h, c);
            advance(&mut h, |s| s.step == Step::Main2);
            assert_eq!(h.player(A).hand.len(), 1)
        }
        7147 => assert_eq!(a.pool.counts(), [1, 1, 1, 1, 1, 0]),
        7148 | 7160 | 7163 | 7166 | 7170 => {
            assert_eq!(g.obj(id()).attached_to, Some(bear()));
            match i {
                7148 => {
                    assert!(kw(g, bear(), FirstStrike));
                    other(&mut h);
                    assert!(!kw(&h, bear(), FirstStrike))
                }
                7160 => pump(2),
                7163 => assert!(kw(g, bear(), Flying)),
                7166 => {
                    assert!(kw(g, bear(), Reach));
                    assert_eq!(stats(g, bear()), (4, 3))
                }
                _ => assert_eq!(stats(g, bear()), (4, 2)),
            }
        }
        7149 => assert_eq!(hand("Kavu Climber"), 2),
        7150 => {
            assert_eq!(plus(id()), 1);
            assert_eq!(plus(find(g, "Changeling Outcast")), 1)
        }
        7151 => {
            assert!(!g.obj(find(g, elf)).tapped);
            spell(&mut h, "Glorious Anthem");
            assert!(h.obj(find(g, elf)).tapped)
        }
        7152 => {
            let (p, t) = stats(g, id());
            spell(&mut h, ROCK);
            assert_eq!(stats(&h, id()), (p + 1, t + 1));
            other(&mut h);
            assert_eq!(stats(&h, id()), (p, t))
        }
        7153 => assert_eq!(
            g.obj(*a.library.last().unwrap()).card.name,
            "Goldmeadow Harrier"
        ),
        7154 => assert_eq!(a.life, 43),
        7155 => {
            assert_eq!(g.obj(b.library[0]).card.name, BEAR);
            assert!(b.graveyard.is_empty())
        }
        7157 => {
            spell(&mut h, "Ornithopter");
            assert_eq!(h.player(A).life, 41);
            assert_eq!(stats(&h, find(&h, "Ornithopter")), (0, 3))
        }
        7159 => {
            assert_eq!(b.life, 35);
            assert_eq!(count(g, &a.graveyard, n), 1)
        }
        7161 => {
            assert_eq!(a.life, 41);
            assert_eq!(count(g, &b.exile, BEAR), 1)
        }
        7162 => {
            assert_eq!(plus(id()), 2);
            assert_eq!(a.life, 42)
        }
        7164 => assert_eq!(plus(bear()), 0),
        7167 => {
            assert_eq!(hand("Plains"), 1);
            assert_eq!(a.life, 39)
        }
        7169 => assert_eq!(b.graveyard.len(), 1),
        7171 => {
            assert_eq!(count(g, &a.graveyard, "Swamp"), 2);
            id();
        }
        7172 => {
            spell(&mut h, ROCK);
            assert_eq!(h.player(B).life, 39)
        }
        7173 => assert_eq!(count(g, &b.hand, elf), 1),
        7174 => assert_eq!(hand("Inspiring Statuary"), 1),
        7175 => {
            assert_eq!(b.graveyard.len(), 2);
            assert!(b.hand.is_empty())
        }
        _ => panic!("{n}"),
    }
}
fn search(n: &str, elspeth: bool) {
    let mut db = practice::catalog_db(&[]);
    let target = if elspeth {
        "Elspeth, Undaunted Hero"
    } else {
        "Gideon, Martial Paragon"
    };
    if db.script_text(target).is_none() {
        db.add_custom_card(&format!(
            "Name:{target}\nManaCost:4 W\nTypes:Legendary Planeswalker {}\nLoyalty:4",
            target.split(',').next().unwrap()
        ));
    }
    let spec=serde_json::from_value(serde_json::json!({"name":n,"players":[{"hand":[n],"battlefield":["Plains","Plains","Plains","Plains","Plains","Plains"],"library":[target,"Forest"]},{"library":["Island"]}],"start":{"turn":5,"active":0,"phase":"main1"}})).unwrap();
    let mut h = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    let card = h.player(A).hand[0];
    submit(&mut h, Action::cast(card, vec![]));
    advance(&mut h, quiet);
    assert_eq!(count(&h, &h.player(A).hand, target), 1);
}

// The front face is admitted once. Exercise all five paths without admitting variants separately.
fn specialize_gale(row: &Value) {
    let mut db = practice::catalog_db(&[]);
    let n = name(row);
    for (code, land) in ["W", "U", "B", "R", "G"]
        .into_iter()
        .zip(["Plains", "Island", "Swamp", "Mountain", "Forest"])
    {
        let mut fx = row["fixture"].clone();
        let a = &mut fx["players"][0];
        a["graveyard"] = json!([]);
        a["hand"] = json!([n, land]);
        a["battlefield"] = json!(["Island", "Island", "Island", "Island", "Island", "Island"]);
        let mut h =
            mtg_engine::scenario::build(&mut db, &serde_json::from_value(fx).unwrap()).unwrap();
        let card = h.player(A).hand[0];
        submit(&mut h, Action::cast(card, vec![]));
        advance(&mut h, quiet);
        let id = find(&h, n);
        let action = h
            .legal_actions_of_card(A, id)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))
            .unwrap();
        submit(&mut h, action);
        advance(&mut h, quiet);
        let face = practice::specialized(&h.obj(id).card.name).unwrap();
        assert_eq!(face.base, n);
        assert_eq!(face.state, format!("Specialize{code}"));
        assert!(face.zh.chars().any(|c| ('一'..='龥').contains(&c)));
        assert_eq!(count(&h, &h.player(A).graveyard, land), 1);
    }
}
