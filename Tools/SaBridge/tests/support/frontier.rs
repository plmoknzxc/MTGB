use super::*;
use std::sync::Arc;
const WHITE: &str = "Trial White";
const GREEN: &str = "Trial Green";
const BLACK: &str = "Trial Black";
const PAY: &str = "Trial Payment";
const SNOW: &str = "Snow-Covered Forest";
const GATE: &str = "Trial Gate";
fn auto(g: &mut Game) {
    let (seat, a) = scenario::default_answer(g).unwrap();
    g.submit(seat, a).unwrap();
}
fn hand(g: &Game, seat: PlayerId, n: &str) -> ObjectId {
    *g.player(seat)
        .hand
        .iter()
        .find(|&&id| g.obj(id).card.name == n)
        .unwrap()
}
fn cast(g: &mut Game, seat: PlayerId, n: &str, t: Option<ObjectId>) {
    let id = hand(g, seat, n);
    g.submit(
        seat,
        Action::cast(id, t.map(Target::Object).into_iter().collect()),
    )
    .unwrap();
    resolve(g);
}
fn get_priority(g: &mut Game) {
    if matches!(g.pending(), Decision::Priority { player: B }) {
        auto(g)
    }
    assert!(
        matches!(g.pending(), Decision::Priority { player: A }),
        "{:?}",
        g.pending()
    );
}
pub(super) fn verify(db: &mut CardDb, p: &Printing, i: u16) {
    let c = p.chain.unwrap();
    let mut mine = vec![
        WHITE, GREEN, PAY, BEAR, "Forest", SNOW, "Plains", "Island", "Swamp", "Mountain",
    ];
    let mut theirs = vec![WHITE, GREEN, BLACK, RIDER, "Forest", SNOW, GATE];
    let mut cards = vec![PAY];
    let mut grave = vec![BLACK, RELIC, "Forest", RITE, GAIN, BEAR, CANTRIP, BLACK];
    let mut other_hand = vec![BEAR, "Trial Flash"];
    let death = matches!(i, 3 | 16 | 17 | 24 | 33 | 34);
    let entry = c.event == "target_enter" && !death && i != 5;
    let attack = c.event == "combat_batch";
    let spell = c.event == "target_spell";
    if i == 108 {
        grave.push(p.name)
    } else if entry || spell {
        cards.push(p.name)
    } else {
        mine.push(p.name)
    }
    if matches!(i, 1 | 6 | 7 | 13 | 14) {
        theirs.retain(|&n| n != "Forest" && n != SNOW);
    }
    if death {
        cards = vec![if i == 24 { "Zone Exile" } else { KILL }]
    }
    match i {
        5 => cards.push(RELIC),
        29 => cards.push("Limited Damage"),
        30 => mine.extend([RIDER, RELIC]),
        42 | 44 | 46 | 48 | 49 | 51 | 106 | 151 => cards.push("Holy Strength"),
        52 => mine.push("Zone Legend"),
        99 => mine.push("Trial Saga"),
        135 => mine.extend([GATE, GATE]),
        136 => cards.push(BEAR),
        138 => mine.push("Trial Chandra"),
        150 => cards.push(CANTRIP),
        _ => {}
    }
    if i == 49 {
        *cards.last_mut().unwrap() = "Trial Land Aura"
    }
    if i == 32 {
        mine.retain(|&n| n != "Forest" && n != SNOW);
        mine.extend(["Mountain"; 5]);
    }
    if i == 113 {
        other_hand.clear()
    }
    if i == 97 {
        cards.push("Limited Damage")
    }
    if i == 126 {
        grave.push(BEAR)
    }
    if i == 164 || i == 158 || i == 178 || i == 181 || i == 186 || i == 187 || i == 189 {
        mine.retain(|&n| ![WHITE, GREEN, BEAR].contains(&n));
    }
    if i == 178 {
        mine.push(BEAR)
    }
    if matches!(i, 140..=144) {
        mine.push("Helper Dinosaur")
    }
    if i == 37 || i == 200 {
        mine.push(RIDER)
    }
    if i == 198 {
        mine.retain(|&n| n == PAY || ![WHITE, GREEN, BEAR].contains(&n))
    }

    if i == 114 || i == 109 {
        mine.push("Forest")
    }

    if i == 4 {
        grave = vec![BLACK, BEAR]
    }
    if i == 190 {
        grave = vec![BLACK, BEAR]
    }
    mine.extend(["Mountain", "Forest", "Plains", "Swamp", "Island", "Forest"]);
    if i == 94 {
        theirs.push("Island")
    }
    if i == 134 {
        theirs.retain(|&n| n != BLACK)
    }
    if i == 185 {
        mine.push(GATE)
    }
    if i == 82 {
        mine.push("Wastes")
    }
    if i == 152 {
        mine.push(WHITE)
    }
    if matches!(i, 41 | 47) {
        cards.push(BEAR)
    }
    if i == 122 {
        mine.retain(|&n| n != p.name);
        cards.push(p.name)
    }
    if i == 131 {
        cards.push("Module Growth")
    }
    if i == 174 {
        other_hand.push("Shock");
        theirs.push("Mountain")
    }
    if i == 89 {
        theirs.push("Limited Goblin")
    }
    let active = if i == 113 { B } else { A };
    let phase = if i == 109 || i == 114 {
        "upkeep"
    } else {
        "main1"
    };
    let mut g = scenario::build(
        db,
        &serde_json::from_value(json!({"name":p.name,"players":[
 {"battlefield":mine,"hand":cards,"graveyard":grave,"library":vec!["Forest";30]},
 {"battlefield":theirs,"hand":other_hand,"life":25,"library":vec!["Island";30]}],
 "start":{"turn":4,"active":active.0,"phase":phase}}))
        .unwrap(),
    )
    .unwrap();
    let w = find(&g, WHITE, B);
    let gr = find(&g, GREEN, B);
    let pay = find(&g, PAY, A);
    let mut dest = match i {
        3 | 6 | 7 | 14 | 16 | 20 | 29 | 33 | 34 | 40 | 41 | 43 | 45 | 47 | 60 | 69 | 83 | 86
        | 87 | 89 | 95 | 97 | 102 | 104 | 112 | 114 | 135 | 139 | 153 | 155 | 156 | 176 | 177
        | 178 | 184 | 188 => gr,
        35 | 36 | 53 | 77 | 149 | 162 | 173 => find(&g, GREEN, A),
        54 | 59 | 61 | 105 | 111 => find(&g, WHITE, A),
        63 => find(&g, BLACK, B),
        99 => find(&g, "Trial Saga", A),
        138 | 181 | 186 | 189 | 191 | 195 => gr,
        140..=144 => find(&g, "Helper Dinosaur", A),
        17 | 24 | 37 | 108 | 109 | 131 | 146 | 147 => pay,
        64 => *g
            .player(A)
            .graveyard
            .iter()
            .find(|&&id| g.obj(id).card.name == CANTRIP)
            .unwrap(),
        _ => w,
    };
    match i {
        3 => dest = w,
        6 | 7 => dest = find(&g, GATE, B),
        16 => {
            Arc::make_mut(&mut g.objects[pay.0 as usize])
                .counters
                .insert(CounterKind::M1M1, 1);
        }
        40 | 114 => dest = find(&g, RIDER, B),
        41 | 47 => {
            let k = hand(&g, A, BEAR);
            cast(&mut g, A, BEAR, None);
            dest = g.obj(g.obj(k).moved_to.unwrap()).moved_to.unwrap();
        }
        42 | 44 | 46 | 48 | 49 | 51 | 106 | 151 => {
            let host = if i == 49 {
                find(&g, "Forest", A)
            } else if matches!(i, 46 | 106) {
                pay
            } else {
                gr
            };
            let aura = if i == 49 {
                "Trial Land Aura"
            } else {
                "Holy Strength"
            };
            cast(&mut g, A, aura, Some(host));
            dest = if matches!(i, 42 | 46 | 49 | 151) {
                find(&g, aura, A)
            } else {
                host
            };
        }
        43 | 87 | 153 => {
            let o = Arc::make_mut(&mut g.objects[gr.0 as usize]);
            if i == 153 {
                o.form.face_down = true
            } else {
                o.token = true
            }
        }
        89 => dest = find(&g, "Limited Goblin", B),
        94 => {
            auto(&mut g);
            let k = hand(&g, B, "Trial Flash");
            g.submit(B, Action::cast(k, vec![])).unwrap();
            auto(&mut g);
            dest = g.obj(k).moved_to.unwrap();
        }
        96 => {
            g.track.sacrificed.push((A, pay));
        }
        97 | 29 => cast(&mut g, A, "Limited Damage", Some(gr)),
        111 | 170 | 171 | 182 => {
            let o = Arc::make_mut(&mut g.objects[pay.0 as usize]);
            o.counters.insert(
                match i {
                    170 => CounterKind::M1M1,
                    171 => CounterKind::Named("TIME".into()),
                    _ => CounterKind::P1P1,
                },
                1,
            );
            if i == 111 {
                dest = pay;
                o.counters.insert(CounterKind::Named("LORE".into()), 2);
            }
        }
        133 | 164 => Arc::make_mut(&mut g.objects[pay.0 as usize]).token = true,
        136 => cast(&mut g, A, BEAR, None),
        150 => {
            g.submit(A, Action::cast(hand(&g, A, CANTRIP), vec![]))
                .unwrap();
        }

        _ => {}
    }
    if i == 122 {
        cast(&mut g, A, p.name, None)
    }
    if i == 112 {
        dest = w
    }
    let mut source = if entry || spell {
        hand(&g, A, p.name)
    } else if i == 108 {
        *g.player(A).graveyard.last().unwrap()
    } else {
        find(&g, p.name, A)
    };
    if i == 111 {
        let new = stats(&g, pay);
        assert!(new[2] == 1);
    }
    if i == 131 {
        cast(&mut g, A, "Module Growth", Some(source));
    }
    if i == 5 {
        cast(&mut g, A, RELIC, None)
    }
    if entry {
        cast(&mut g, A, p.name, None);
        source = find(&g, p.name, A);
        if matches!(i, 19 | 31) {
            dest = source
        }
    }
    if death {
        cast(
            &mut g,
            A,
            if i == 24 { "Zone Exile" } else { KILL },
            Some(if i == 16 { pay } else { source }),
        )
    }
    if attack
        || matches!(
            i,
            52 | 53 | 59 | 113 | 115 | 116 | 121 | 128 | 154 | 161 | 165 | 183 | 200
        )
    {
        let attacker = match i {
            52 => find(&g, "Zone Legend", A),
            53 => find(&g, GREEN, A),
            59 | 154 | 161 | 165 | 183 => find(&g, WHITE, A),
            100 => find(&g, WHITE, A),
            106 => pay,
            113 => gr,
            115 => pay,
            200 => find(&g, RIDER, A),
            _ => source,
        };

        advance(&mut g, |g| {
            matches!(g.pending(), Decision::DeclareAttackers { .. })
        });
        let mut attackers = vec![(attacker, Target::Player(if active == A { B } else { A }))];
        if matches!(i, 105 | 123) {
            attackers.push((find(&g, WHITE, A), Target::Player(B)))
        }
        g.submit(active, Action::DeclareAttackers { attackers })
            .unwrap();
        if matches!(i, 52 | 116 | 128 | 165) {
            advance(&mut g, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            g.submit(
                B,
                Action::DeclareBlockers {
                    blocks: if i == 165 {
                        vec![]
                    } else {
                        vec![(gr, attacker)]
                    },
                },
            )
            .unwrap();
        }
        if matches!(
            i,
            53 | 59 | 100 | 106 | 113 | 115 | 154 | 161 | 165 | 183 | 200
        ) {
            dest = attacker
        }
        if i == 52 {
            dest = gr
        }
    }
    if matches!(i,5|8..=12|30|32|56|58|66|68|70|72|78|101|103|107|116|118|122..=130|132..=134|136|150|157|158|164|166|167|170..=172|175)
    {
        dest = source;
    }
    let player_target = matches!(i, 88 | 91 | 121 | 180 | 182 | 187 | 190);
    let before = g.clone();
    if spell || c.event == "target_activate" {
        get_priority(&mut g);
        let acts = g.legal_actions_of_card(A, source);
        let mut a = acts
            .iter()
            .find(|a| {
                matches!(a,Action::Cast{..} if spell) || matches!(a,Action::Activate{..} if !spell)
            })
            .unwrap_or_else(|| panic!("no legal action {acts:?}"))
            .clone();
        let choices = match &mut a {
            Action::Cast { choices, .. } | Action::Activate { choices, .. } => choices,
            _ => unreachable!(),
        };
        if p.script.contains("ValidTgts$") || i == 37 {
            let target = if player_target || i == 92 {
                Target::Player(B)
            } else {
                Target::Object(dest)
            };
            choices.targets = vec![vec![target]];
        }
        if matches!(i, 148 | 158 | 164 | 178 | 181 | 184 | 186 | 187 | 189 | 200) {
            choices.sacrifice.clear();
            choices.cost_picks = vec![vec![pay]];
        }
        if let Some((pool, count)) = g.cost_pick_pool(A, &a, 0) {
            assert!(pool.len() >= count);
            let mut invalid = a.clone();
            if let Action::Cast { choices, .. } | Action::Activate { choices, .. } = &mut invalid {
                choices.sacrifice.clear();
                choices.discard.clear();
                choices.cost_picks = vec![vec![]];
            }
            assert!(g.clone().submit(A, invalid).is_err(), "short cost {i}");
        }
        g.submit(A, a).unwrap();
    }
    let snapshot = g.clone();
    let mut decisions = vec![];
    for _ in 0..24 {
        if matches!(g.pending(), Decision::Priority { .. }) && g.stack.is_empty() {
            break;
        }
        if i == 94 && g.stack.len() == 1 {
            break;
        }
        if !matches!(g.pending(), Decision::Priority { .. }) {
            decisions.push(format!("{:?}", g.pending()));
        }
        match g.pending() {
            Decision::PickTargets {
                player, options, ..
            } => {
                if i == 98 {
                    assert_eq!(player, B)
                }
                if matches!(i, 21 | 22 | 25) {
                    let mut all = g.clone();
                    let max = match i {
                        22 => 2,
                        _ => 3,
                    };
                    let picked = options.iter().copied().take(max).collect::<Vec<_>>();
                    assert_eq!(picked.len(), max);
                    all.submit(
                        player,
                        Action::PickTargets {
                            targets: picked.clone(),
                        },
                    )
                    .unwrap();
                    for _ in 0..12 {
                        if matches!(all.pending(), Decision::Priority { .. })
                            && all.stack.is_empty()
                        {
                            break;
                        }
                        auto(&mut all);
                    }
                    for target in picked {
                        if let Target::Object(id) = target {
                            assert_eq!(stats(&all, id)[2], 1, "distributed target {i}");
                        }
                    }
                }
                assert!(options.contains(&Target::Object(dest)), "{options:?}");
                g.submit(
                    player,
                    Action::PickTargets {
                        targets: vec![Target::Object(dest)],
                    },
                )
                .unwrap();
            }
            Decision::PickOptions { player, .. }
                if matches!(i, 1 | 6 | 7 | 10 | 13 | 14 | 15 | 125) =>
            {
                g.submit(player, Action::PickOptions { picks: vec![1] })
                    .unwrap();
            }
            _ => auto(&mut g),
        }
    }
    let old = stats(&before, dest);
    let new = stats(&g, dest);
    let delta = (new[0] - old[0], new[1] - old[1]);
    let kw = format!("{:?}", g.card_view(dest).keywords);
    let after = g.clone();
    let count = |n: &str| {
        after
            .obj(dest)
            .counters
            .get(&CounterKind::Named(n.into()))
            .copied()
            .unwrap_or(0)
    };
    let life = |seat| before.player(seat).life - after.player(seat).life;
    let dmg = g.obj(dest).damage - before.obj(dest).damage;
    let info=format!("id={i} delta={delta:?} kw={kw} dmg={dmg} life={:?} counters={:?} choices={decisions:?} stack={}",(life(A),life(B)),g.obj(dest).counters,snapshot.stack.len());
    for &(op, x, y) in c.ops {
        let ok = match op {
            "Destroy" => !g.battlefield.contains(&dest),
            "Pump" => delta == (x, y),
            "DealDamage" => match i {
                15 => life(A) == 3,
                89 => life(B) == 2 && !g.battlefield.contains(&dest),
                137 | 185 | 198 => life(B) == x,
                _ if player_target || i == 92 => life(B) == x,
                _ => dmg == x,
            },
            "PutCounter" => delta == (x, y) && new[2] - old[2] == x.max(0),

            "Spore" => count("SPORE") == 1,
            "Lore" => count("LORE") == 1,
            "Shield" => count("SHIELD") == 1,
            "Stun" => count("STUN") == 1,
            "Support2" | "Support3" => new[2] - old[2] == 1,
            "Distribute3" => new[2] - old[2] == 3,
            "Energy3" => {
                g.player(A)
                    .counters
                    .get(&CounterKind::Named("ENERGY".into()))
                    == Some(&3)
            }
            "P1P2" => delta == (1, 2),
            "P2P2" => delta == (2, 2),
            "ExistingCounter" => count("LORE") == 3 && new[2] == 2,
            "ArmorChoice" => matches!(delta, (0, 1) | (1, 0)),
            "ArtifactMana" => delta == (3, 3),
            "TargetMana" => {
                if i == 149 {
                    delta == (0, 3)
                } else {
                    delta == (3, 0)
                }
            }
            "Bolster1" | "Bolster2" | "Bolster3" | "Bolster4" => {
                new[2] - old[2] == op[7..].parse::<i32>().unwrap()
            }
            "SpellMana" => life(B) == 3,
            "SacrificeCount" => dmg == 1,
            "MarkedDamage" => dmg == 2,
            "SacrificePower" => {
                if i == 187 {
                    life(B) == 5
                } else {
                    dmg == if i == 188 { 3 } else { 5 }
                }
            }
            "ChosenPower" => dmg == 5,
            "ChromaRed" | "HalfPower" => dmg == 2,
            "DiscardMana" => dmg == 3,
            "TapPower" => dmg == 5,
            "TypeCount" => delta == (8, 8),
            "SacPowerPump" => delta == (5, 5),
            "DiscardManaPump" => delta == (3, 3),
            "CantBlock" => kw.contains("CantBlock") && !g.can_block(dest, source),
            "Alone" => delta == (1, 1),
            "Choice" => ["Flying", "Deathtouch", "Lifelink"]
                .iter()
                .any(|k| kw.contains(k)),
            "MustBlock" => !g.required_blocks(&[w], &[dest]).is_empty(),
            "Protection" if i == 174 => {
                auto(&mut g);
                let hit = hand(&g, B, "Shock");
                g.clone()
                    .submit(B, Action::cast(hit, vec![Target::Player(B)]))
                    .is_ok()
                    && g.clone()
                        .submit(B, Action::cast(hit, vec![Target::Player(A)]))
                        .is_err()
            }
            "SkipUntap" => {
                advance(&mut g, |g| g.turn == 6);
                g.obj(source).tapped
            }
            "PreventCombat" => {
                advance(&mut g, |g| g.step == Step::Main2);
                g.player(B).life == before.player(B).life
            }
            "Flashback" => g
                .legal_actions_of_card(A, dest)
                .iter()
                .any(|a| matches!(a, Action::Cast { .. })),
            _ => kw.contains(&op.replace(' ', "")),
        };
        assert!(ok, "{op}: {info}");
    }
}
