//! Batch 189. Spell resolutions from legal casts, plus an independent full AI pass.
use super::*;
use mtg_engine::card::Keyword;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
const BEAR: &str = "Runeclaw Bear";
const BIG: &str = "Rumbling Baloth";
const CROW: &str = "Storm Crow";
const WIZ: &str = "Fugitive Wizard";
fn id(row: &Value) -> u64 {
    row["case"].as_u64().unwrap()
}

pub(super) fn prepare(g: &mut Game, row: &Value) {
    if row["counter"] == true {
        let source = g.player(B).hand[0];
        g.submit(B, Action::cast(source, vec![])).unwrap();
        g.submit(B, Action::Pass).unwrap();
        assert_eq!(g.stack.len(), 1);
    }
    if matches!(
        id(row),
        7 | 17 | 24 | 26 | 51 | 55 | 61 | 65 | 67 | 145 | 165 | 176
    ) {
        for c in g.battlefield.clone() {
            if g.is_creature(c) {
                std::sync::Arc::make_mut(&mut g.objects[c.0 as usize]).tapped = true;
            }
        }
    }
    assert!(matches!(g.pending(), Decision::Priority { player: A }));
}

pub(super) fn check(mut g: Game, row: &Value) {
    prepare(&mut g, row);
    let source = g.player(A).hand[0];
    if matches!(id(row), 9 | 25 | 89) {
        let ch = g.characteristics(source);
        for kind in ["Human", "Goblin", "Sliver"] {
            assert!(mtg_engine::filter::valid::has_subtype(&ch, kind))
        }
        assert!(!mtg_engine::filter::valid::has_subtype(&ch, "Island"))
    }
    if matches!(id(row), 3 | 16 | 41 | 63 | 93 | 114 | 123 | 152) {
        let mut cycle = g.clone();
        let depth = cycle.stack.len();
        let act = cycle
            .legal_actions_of_card(A, source)
            .into_iter()
            .find(|a| matches!(a,Action::Activate{source:id,..} if *id==source))
            .expect("cycling");
        cycle.submit(A, act).unwrap();
        assert_eq!(cycle.stack.len(), depth + 1);
        assert!(cycle.player(A).hand.is_empty());
        assert!(cycle
            .player(A)
            .graveyard
            .iter()
            .any(|&c| cycle.obj(c).card.name == g.obj(source).card.name));
        for _ in 0..14 {
            if cycle.stack.len() == depth && matches!(cycle.pending(), Decision::Priority { .. }) {
                break;
            }
            let player = cycle.pending().player().unwrap();
            let act = match cycle.pending() {
                Decision::PickCards { options, .. } => Action::PickCards {
                    cards: vec![*options
                        .iter()
                        .find(|&&c| cycle.obj(c).card.name == "Forest")
                        .unwrap()],
                },
                Decision::Priority { .. } => Action::Pass,
                _ => practice::bot(&cycle, player),
            };
            cycle.submit(player, act).unwrap();
        }
        assert_eq!(cycle.player(A).hand.len(), 1);
        assert_eq!(cycle.player(A).library.len(), 13);
        assert_eq!(cycle.obj(cycle.player(A).hand[0]).card.name, "Forest");
    }
    if id(row) == 62 {
        goryo_boundaries(row["name"].as_str().unwrap());
    }
    let ai = practice::bot(&g, A);
    assert!(
        matches!(ai,Action::Cast{card,..} if card==source),
        "AI {} {ai:?}",
        id(row)
    );
    g.submit(A, ai).unwrap();
    assert!(g.stack.len() > usize::from(row["counter"] == true));
    for _ in 0..80 {
        let player = g.pending().player().unwrap();
        let action = if matches!(g.pending(), Decision::Priority { .. }) {
            if g.stack.is_empty() {
                assert!(!g.player(A).hand.contains(&source));
                return;
            }
            Action::Pass
        } else {
            practice::bot(&g, player)
        };
        g.submit(player, action).unwrap();
    }
    panic!("AI stalled")
}

pub(super) fn pick(g: &Game, row: &Value, m: &practice::Menu, sel: &Selection) -> Option<usize> {
    let s = id(row);
    let key = |k: &str| m.choices.iter().position(|c| c.key == k);
    if sel.cast_path.is_some() {
        if m.kind == "dialog" {
            return key("choice:3")
                .or_else(|| key("choice:0"))
                .or_else(|| key("ok"));
        }
    }
    if sel.variable.is_some() && sel.aiming.is_none() {
        if let Some(i) = m.choices.iter().position(|c| c.label == "3") {
            return Some(i);
        }
    }
    if matches!(g.pending(), Decision::Allocate { .. }) {
        return m
            .choices
            .iter()
            .position(|c| matches!(c.answer, Answer::Submit(_)));
    }
    if let Decision::PickCards { max, .. } = g.pending() {
        if sel.cards.len() < max {
            return m
                .choices
                .iter()
                .position(|c| matches!(c.answer,Answer::Toggle(i) if !sel.cards.contains(&i)));
        }
    }
    if let Decision::Arrange {
        purpose: Purpose::Scry | Purpose::Surveil,
        ..
    } = g.pending()
    {
        return m
            .choices
            .iter()
            .position(|c| matches!(c.answer,Answer::Arrange(i,1)if !sel.piles[1].contains(&i)));
    }
    if m.kind == "InputSelectTargets" {
        let group = sel.cast_path.as_ref().map_or(0, |p| p.groups.len());
        if matches!(
            (s, group),
            (21 | 84 | 102 | 105 | 121 | 155, 0) | (122 | 158, 1)
        ) && key("player:1").is_some()
        {
            return key("player:1");
        }
        if key("player:2").is_some() {
            return key("player:2");
        }
        if let Some(i) = m.choices.iter().position(|c| c.key.starts_with("stack:")) {
            return Some(i);
        }
        let want_a = group == 0
            && matches!(
                s,
                4 | 5 | 18 | 43 | 53 | 70 | 75 | 78 | 83 | 99 | 129 | 157 | 159 | 169
            )
            || group == 1 && matches!(s, 112 | 173);
        if matches!(s, 37)
            && sel
                .cast_path
                .as_ref()
                .is_some_and(|p| !p.current.is_empty())
        {
            return key("ok");
        }
        if matches!(s, 72 | 135) && group == 1 {
            return m
                .choices
                .iter()
                .position(|c| {
                    c.key
                        .strip_prefix("card:")
                        .and_then(|v| v.parse::<u32>().ok())
                        .is_some_and(|i| g.obj(ObjectId(i - 1)).card.name == WIZ)
                })
                .or_else(|| key("ok"));
        }
        if let Some(i) = m.choices.iter().position(|c| match c.answer {
            Answer::PickNewTarget(t) => !sel.new_targets.contains(&t),
            _ => false,
        }) {
            return Some(i);
        }
        if !sel.new_targets.is_empty() && key("ok").is_some() {
            return key("ok");
        }
        if let Some((_, i)) = m
            .choices
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let raw = c.key.strip_prefix("card:")?.parse::<u32>().ok()?;
                let obj = ObjectId(raw - 1);
                Some((
                    ((g.obj(obj).controller == A) != want_a, !g.is_creature(obj)),
                    i,
                ))
            })
            .min()
        {
            return Some(i);
        }
    }
    None
}

pub(super) fn resolved(g: &Game, row: &Value) {
    let s = id(row);
    let n = row["name"].as_str().unwrap();
    let a = g.player(A);
    let b = g.player(B);
    let count =
        |v: &[ObjectId], name: &str| v.iter().filter(|&&c| g.obj(c).card.name == name).count();
    let pt = |name: &str, p: i32, t: i32| {
        let obj = *g
            .battlefield
            .iter()
            .find(|&&c| g.obj(c).card.name == name)
            .expect(name);
        let v = g.card_view(obj);
        assert_eq!((v.power, v.toughness), (Some(p), Some(t)), "{name}")
    };
    let find = |name: &str| {
        *g.battlefield
            .iter()
            .find(|&&c| g.obj(c).card.name == name)
            .expect(name)
    };
    let obj = |name: &str| g.obj(find(name));
    let kw = |name: &str, k: Keyword| {
        assert!(
            g.card_view(find(name)).keywords.contains(&k),
            "{name} {k:?}"
        )
    };
    let token = |player: PlayerId, num: usize, p: i32, t: i32| {
        let mut k = 0;
        for &c in &g.battlefield {
            if g.obj(c).token && g.obj(c).controller == player {
                k += 1;
                let v = g.card_view(c);
                assert_eq!((v.power, v.toughness), (Some(p), Some(t)));
            }
        }
        assert_eq!(k, num)
    };
    if matches!(s, 23 | 38 | 45 | 49 | 82 | 175) {
        assert!(obj("Memnite").tapped);
    }
    let draw = |k: usize| assert_eq!(a.hand.len(), k);
    let life = |ours, theirs| assert_eq!((a.life, b.life), (ours, theirs));
    let gone = |name: &str| assert_eq!(count(&b.graveyard, name), 1, "{name}");
    let exile = |name: &str| assert_eq!(count(&b.exile, name), 1);
    if let Some(expected) = match s {
        69 | 141 => Some("Clue"),
        70 => Some("Treasure"),
        167 => Some("Powerstone"),
        _ => None,
    } {
        let t = g
            .battlefield
            .iter()
            .copied()
            .find(|&c| g.obj(c).token && g.obj(c).controller == A)
            .expect("artifact token");
        assert!(g.characteristics(t).types.has_subtype(expected));
        assert_eq!(g.obj(t).tapped, s == 167);
    }
    let zone = match s {
        11 | 19 | 30 | 39 | 44 | 52 | 60 | 77 | 96 | 147 => &a.exile,
        117 if count(&a.hand, n) == 1 => &a.hand,
        148 => &a.hand,
        _ => &a.graveyard,
    };
    assert_eq!(count(zone, n), 1, "{n} disposition");
    if row["counter"] == true && s != 73 {
        gone(BEAR);
        assert_eq!(count(&g.battlefield, BEAR), usize::from(s == 173));
    }
    match s {
        0 => {
            exile(CROW);
            assert_eq!(b.library.len(), 13);
        }
        1 | 48 => gone(CROW),
        2 => {
            draw(0);
            assert_eq!((a.library.len(), count(&a.graveyard, "Forest")), (13, 1));
        }
        3 | 35 | 93 | 108 | 120 | 140 | 142 | 143 | 172 => gone(CROW),
        4 | 5 | 18 | 43 | 70 | 75 | 99 | 159 => {
            gone(CROW);
            let (p, t) = match s {
                4 => (7, 7),
                5 => (5, 5),
                18 | 159 => (5, 6),
                43 => (5, 4),
                70 => (4, 4),
                75 => (6, 6),
                99 => (4, 14),
                _ => unreachable!(),
            };
            pt(BIG, p, t);
            if s == 70 {
                assert_eq!(g.battlefield.iter().filter(|&&c| g.obj(c).token).count(), 1)
            }
        }
        6 => assert_eq!(b.graveyard.len(), 1),
        7 | 24 | 26 | 55 | 61 | 65 | 67 | 145 | 165 => {
            assert!(!obj(BEAR).tapped);
            let p = if matches!(s, 145 | 165) { 3 } else { 2 };
            pt(BEAR, p, p);
            if matches!(s, 24 | 26 | 65) {
                draw(1)
            }
            if matches!(s, 55 | 65) {
                assert!(!obj(WIZ).tapped)
            }
            if s == 67 {
                kw(BEAR, Keyword::FirstStrike)
            }
        }
        8 => {
            assert_eq!(a.library.len(), 12);
            assert_eq!(count(&g.battlefield, CROW), 2)
        }
        9 => pt(BIG, 7, 1),
        10 | 36 | 46 | 132 | 62 => {
            let mut end = g.clone();
            let target = if s == 62 { BIG } else { BEAR };
            if s == 62 {
                pt(BIG, 4, 4)
            } else {
                assert_eq!(count(&a.exile, target), 1)
            }
            for _ in 0..48 {
                if end.step == Step::End
                    && end.stack.is_empty()
                    && matches!(end.pending(), Decision::Priority { .. })
                {
                    break;
                }
                let (player, act) = mtg_engine::scenario::default_answer(&end).unwrap();
                end.submit(player, act).unwrap();
            }
            assert_eq!(end.step, Step::End);
            if s == 62 {
                assert_eq!(
                    end.player(A)
                        .graveyard
                        .iter()
                        .filter(|&&c| end.obj(c).card.name == BIG)
                        .count(),
                    1
                );
                assert!(!end.battlefield.iter().any(|&c| end.obj(c).card.name == BIG))
            } else {
                let c = end
                    .battlefield
                    .iter()
                    .find(|&&v| end.obj(v).card.name == BEAR)
                    .unwrap();
                assert_eq!(
                    end.card_view(*c).power,
                    Some(if matches!(s, 10 | 36) { 3 } else { 2 })
                )
            }
        }
        11 | 71 => token(A, 1, 2, 2),
        12 => {
            life(28, 28);
            gone(CROW)
        }
        13 => pt(BEAR, 5, 5),
        14 => pt(BIG, 5, 5),
        15 => {
            exile(CROW);
            token(B, 1, 4, 4)
        }
        16 | 59 | 68 | 76 | 128 | 177 => assert!(b.hand.is_empty()),
        17 | 51 | 176 => {
            assert_eq!(obj(CROW).controller, A);
            assert!(!obj(CROW).tapped);
            kw(CROW, Keyword::Haste);
            if s == 176 {
                pt(CROW, 4, 2)
            }
        }
        19 | 90 | 150 | 174 => {
            assert_eq!(count(&a.graveyard, BIG), 1);
            draw(if matches!(s, 19 | 174) { 1 } else { 2 });
            if s == 150 {
                life(32, 30)
            }
            if s == 174 {
                life(30, 27)
            }
        }
        20 => {
            gone(CROW);
            life(30, 28)
        }
        21 => {
            life(35, 25);
            draw(5)
        }
        22 => life(30, 28),
        23 | 45 | 74 | 175 | 81 => {
            draw(if s == 175 { 2 } else { 3 });
            assert_eq!(a.library.len(), 11);
            if s == 81 {
                life(33, 30)
            }
        }
        25 => {
            pt(BEAR, 4, 2);
            pt(WIZ, 3, 1)
        }
        27 => token(A, 1, 14, 14),
        28 => {
            gone(CROW);
            assert!(obj("Island").tapped)
        }
        29 => {
            gone(CROW);
            assert_eq!(b.library.len(), 11)
        }
        30 | 52 => assert!(!g.card_view(find(BEAR)).keywords.is_empty()),
        31 | 37 => life(30, 27),
        32 => {
            assert_eq!(
                (b.graveyard.len(), b.hand.len(), b.library.len()),
                (2, 2, 12)
            )
        }
        33 | 101 => {
            gone("Island");
            draw(1);
            assert_eq!(b.library.len(), 13)
        }
        34 => {
            assert_eq!(count(&a.graveyard, CROW), 3);
            pt(BEAR, 5, 5)
        }
        38 => token(A, 3, 1, 1),
        39 | 69 | 80 | 116 | 121 | 125 | 141 | 146 | 156 | 170 => {
            assert!(obj(CROW).tapped);
            if matches!(s, 80 | 121 | 141 | 156 | 170) {
                assert!(obj("Memnite").tapped)
            }
            if matches!(s, 69 | 141) {
                assert_eq!(g.battlefield.iter().filter(|&&c| g.obj(c).token).count(), 1)
            }
            if matches!(s, 80 | 116 | 146 | 156) {
                draw(1)
            }
            if s == 121 {
                draw(2)
            }
            if s == 116 {
                assert_eq!(b.library.len(), 12)
            }
            if matches!(s, 121 | 125 | 156) {
                assert_eq!(
                    obj(CROW).counters.values().sum::<i32>(),
                    if s == 125 { 3 } else { 1 }
                )
            }
        }
        40 | 58 => {
            draw(0);
            assert_eq!((a.library.len(), a.graveyard.len()), (13, 2))
        }
        41 | 152 => assert_eq!(b.exile.len(), 3),
        42 => {
            gone(WIZ);
            life(30, 29)
        }
        44 => assert_eq!(a.library.len(), 13),
        47 => life(33, 27),
        49 => {
            gone(CROW);
            life(33, 30)
        }
        50 => draw(2),
        53 | 78 | 83 | 129 | 157 => {
            let p = match s {
                53 => 4,
                157 => 5,
                _ => 3,
            };
            pt(BEAR, p, p);
            if matches!(s, 78 | 83) {
                gone(WIZ)
            } else if s == 129 {
                pt(CROW, 0, 1)
            } else {
                gone(CROW)
            }
        }
        54 | 163 => {
            assert_eq!(
                count(&a.graveyard, if s == 54 { "Divination" } else { BIG }),
                1
            );
            draw(1)
        }
        56 => assert_eq!(count(&a.hand, BIG), 1),
        57 => {
            gone(CROW);
            assert_eq!(a.library.len(), 10)
        }
        60 => {
            pt(BEAR, 4, 4);
            kw(BEAR, Keyword::Flying)
        }
        63 => {
            pt(BIG, 4, 4);
            kw(BIG, Keyword::Haste)
        }
        64 => draw(3),
        66 => life(30, 24),
        72 | 135 => {
            pt(BEAR, 4, if s == 72 { 2 } else { 4 });
            if s == 72 {
                kw(BEAR, Keyword::FirstStrike);
                pt(WIZ, 1, 3)
            } else {
                pt(WIZ, 2, 2)
            }
        }
        73 => {
            draw(2);
            assert_eq!(b.hand.len(), 2)
        }
        77 => {
            draw(1);
            assert_eq!(a.library.len(), 13)
        }
        79 => gone(CROW),
        82 => token(A, 1, 1, 1),
        84 => {
            draw(5);
            life(35, 25)
        }
        85 => assert_eq!((b.hand.len(), b.graveyard.len()), (0, 2)),
        86 => {
            draw(1);
            life(30, 27)
        }
        87 => {
            assert_eq!(a.library.len(), 17);
            life(32, 30)
        }
        88 => {
            draw(3);
            life(33, 30)
        }
        89 => {
            pt(BEAR, 4, 4);
            kw(BEAR, Keyword::Flying)
        }
        91 => {
            assert_eq!(count(&b.hand, CROW), 1);
            assert_eq!(count(&a.hand, BIG), 1)
        }
        92 => {
            assert_eq!(b.exile.len(), 1);
            pt(BEAR, 3, 3)
        }
        94 => assert_eq!((b.graveyard.len(), b.hand.len(), b.life), (2, 2, 28)),
        95 => pt(CROW, 0, 2),
        96 => {
            assert_eq!(count(&a.graveyard, "Divination"), 1);
            life(30, 22);
            draw(8)
        }
        97 => pt(BEAR, 11, 11),
        98 => {
            assert_eq!(b.hand.len(), 2);
            draw(1)
        }
        100 => assert_eq!(b.hand.len(), 2),
        102 | 105 => {
            draw(2);
            pt(BEAR, 3, 3);
            if s == 105 {
                life(28, 30)
            }
        }
        103 => pt(BEAR, 4, 4),
        104 => gone(CROW),
        106 | 134 => {
            gone(CROW);
            life(30, 28);
            if s == 106 {
                draw(1)
            }
        }
        107 => {
            pt(BEAR, 3, 3);
            kw(BEAR, Keyword::Vigilance)
        }
        109 => {
            assert_eq!(count(&a.graveyard, "Savannah Lions"), 1);
            draw(4);
            assert_eq!(a.graveyard.len(), 5)
        }
        110 => kw(CROW, Keyword::CantBlock),
        111 => {
            draw(1);
            assert_eq!(b.hand.len(), 1)
        }
        112 => {
            gone("Memnite");
            pt(BEAR, 3, 3)
        }
        113 => {
            token(A, 2, 1, 1);
            assert!(obj(CROW).tapped)
        }
        114 => {
            life(33, 33);
            exile(CROW)
        }
        115 => token(A, 1, 3, 3),
        117 => {
            life(30, 28);
            draw(1)
        }
        118 => {
            life(32, 28);
            token(A, 2, 1, 1)
        }
        119 => {
            life(32, 28);
            draw(2)
        }
        122 => {
            pt(BEAR, 4, 2);
            kw(BEAR, Keyword::Menace)
        }
        123 => gone("Hissing Miasma"),
        124 => pt(CROW, -3, 2),
        126 | 144 | 166 => {
            gone("Island");
            gone(CROW)
        }
        127 => life(30, 28),
        130 => {
            gone(CROW);
            draw(1)
        }
        131 => token(
            A,
            1,
            row["cost"].as_i64().unwrap() as i32,
            row["cost"].as_i64().unwrap() as i32,
        ),
        133 => assert_eq!(b.hand.len(), 1),
        136 => {
            gone(CROW);
            draw(1);
            assert_eq!(count(&a.hand, BIG), 0)
        }
        137 => token(A, 1, 2, 2),
        138 | 153 | 180 => {
            draw(1);
            assert_eq!(
                a.library.len(),
                match s {
                    138 => 10,
                    153 => 12,
                    _ => 9,
                }
            );
            if s == 153 {
                life(32, 30)
            }
        }
        139 => {
            assert!(b.hand.is_empty());
            assert_eq!(count(&b.graveyard, "Forest"), 1)
        }
        147 => pt(BIG, 4, 4),
        148 => assert_eq!(b.graveyard.len(), 1),
        149 => life(33, 27),
        151 => assert_eq!(a.library.len(), 15),
        154 => {
            pt(BEAR, 4, 4);
            assert_eq!(b.hand.len(), 1)
        }
        155 => {
            life(32, 30);
            pt(BEAR, 3, 3);
            assert_eq!(a.library.len(), 13)
        }
        158 => {
            draw(2);
            assert_eq!(b.hand.len(), 2)
        }
        160 => {
            gone(CROW);
            assert_eq!(g.card_view(a.hand[0]).power, Some(7))
        }
        161 => pt(BEAR, 5, 5),
        162 => {
            assert_eq!(count(&b.exile, BIG), 1);
            token(A, 1, 2, 2);
            life(32, 30)
        }
        164 => {
            draw(1);
            assert_eq!(a.library.len(), 10)
        }
        167 => {
            draw(1);
            assert!(g
                .battlefield
                .iter()
                .any(|&c| g.obj(c).token && g.obj(c).tapped))
        }
        168 => {
            assert_eq!(b.graveyard.len(), 2);
            life(30, 28)
        }
        169 => {
            pt(BEAR, 4, 4);
            assert!(obj(CROW).tapped)
        }
        171 => gone(CROW),
        173 => pt(BEAR, 4, 4),
        178 => {
            assert!(obj(CROW).tapped);
            life(30, 27)
        }
        179 => {
            draw(1);
            pt(BEAR, 3, 2)
        }
        181 => gone("Island"),
        _ => panic!("missing resolution {s}"),
    }
}

// Verify that the delayed sacrifice refers to the original permanent only,
// and is still controlled by the caster when the trigger resolves.
fn goryo_boundaries(name: &str) {
    let mut db = practice::catalog_db(&[]);
    let spec=serde_json::from_value(serde_json::json!({
 "name":"delayed sacrifice", "start":{"turn":5,"active":0,"phase":"main1"},
 "players":[
 {"hand":[name,"Cloudshift"], "graveyard":[BIG], "battlefield":["Swamp","Swamp","Swamp","Plains"], "library":["Forest","Island"]},
 {"hand":["Word of Seizing"],"battlefield":["Mountain","Mountain","Mountain","Mountain","Mountain"], "library":["Forest","Island"]}
 ]})).unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &spec).unwrap();
    let settle = |game: &mut Game, until_end: bool| {
        for _ in 0..64 {
            if (!until_end || game.step == Step::End)
                && game.stack.is_empty()
                && matches!(game.pending(), Decision::Priority { .. })
            {
                return;
            }
            let (who, action) = mtg_engine::scenario::default_answer(game).unwrap();
            game.submit(who, action).unwrap();
        }
        panic!("stalled delayed sacrifice")
    };
    g.submit(
        A,
        Action::cast(
            g.player(A).hand[0],
            vec![Target::Object(g.player(A).graveyard[0])],
        ),
    )
    .unwrap();
    settle(&mut g, false);
    let find = |game: &Game| {
        *game
            .battlefield
            .iter()
            .find(|&&id| game.obj(id).card.name == BIG)
            .expect("reanimated permanent")
    };
    let original = find(&g);
    for who in [A, B] {
        let mut test = g.clone();
        if who == B {
            test.submit(A, Action::Pass).unwrap();
        }
        test.submit(
            who,
            Action::cast(test.player(who).hand[0], vec![Target::Object(original)]),
        )
        .unwrap();
        settle(&mut test, false);
        let moved = find(&test);
        assert_eq!(moved == original, who == B);
        assert_eq!(test.obj(moved).controller, who);
        settle(&mut test, true);
        assert_eq!(find(&test), moved);
        assert_eq!(test.obj(moved).controller, who);
        assert!(!test
            .player(A)
            .graveyard
            .iter()
            .any(|&c| test.obj(c).card.name == BIG));
    }
}
