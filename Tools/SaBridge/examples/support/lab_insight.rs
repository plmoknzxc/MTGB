//! Reviving Vapors. Choose a specific library object, independently price its
//! printed cost, then check the resulting life gain and opponent triggers.
use super::*;
use mtg_engine::{decision::Purpose, Zone};

fn face_cost(script: &str) -> i32 {
    let cost = script
        .lines()
        .find_map(|line| line.strip_prefix("ManaCost:"))
        .expect("missing printed cost");
    if cost == "no cost" {
        return 0;
    }
    cost.split_whitespace()
        .map(|s| match s {
            "X" => 0,
            "2W" | "2U" | "2B" | "2R" | "2G" => 2,
            _ if s.chars().all(|c| "WUBRGPSC".contains(c)) => 1,
            _ => s.parse::<i32>().expect("unknown mana symbol"),
        })
        .sum()
}

fn printed_value(name: &str) -> i32 {
    let p = practice::printing(name);
    let front = p.face_script(false);
    let mut value = face_cost(front);
    // Rooms and other split cards combine both halves outside the stack.
    // Adventures, transforming cards and modal double faces use the front.
    if front.lines().any(|l| l == "AlternateMode:Split") {
        assert!(p.script.contains("\nALTERNATE\n"));
        value += face_cost(p.face_script(true));
    }
    value
}

fn pick(g: &mut Game, actor: PlayerId, top: &[ObjectId], slot: usize, row: &mut Value) -> Vec<u8> {
    let Decision::PickCards {
        player,
        options,
        min: 1,
        max: 1,
        purpose: Purpose::Dig,
        ..
    } = g.pending()
    else {
        panic!(
            "expected a mandatory choice of one revealed card: {:?}",
            g.pending()
        )
    };
    assert_eq!(player, actor);
    assert_eq!(options, top);
    let id = top[slot];
    let menu = practice::menu(g, &Selection::default(), false).unwrap();
    assert_eq!(menu.choices.len(), top.len());
    for (&card, choice) in top.iter().zip(&menu.choices) {
        assert_eq!(choice.key, format!("card:{}", card.0 + 1));
        assert!(matches!(choice.answer, Answer::Toggle(i) if i == card));
    }
    let sel = Selection {
        cards: vec![id],
        ..Default::default()
    };
    let confirm = practice::menu(g, &sel, false).unwrap();
    assert_eq!(confirm.choices.len(), 2);
    assert!(confirm
        .choices
        .iter()
        .any(|c| matches!(c.answer, Answer::Toggle(i) if i == id)));
    let ok = confirm
        .choices
        .into_iter()
        .find(|c| matches!(c.answer, Answer::Submit(_)))
        .unwrap();
    let Answer::Submit(action @ Action::PickCards { .. }) = ok.answer else {
        panic!("missing confirmation")
    };
    assert!(matches!(&action, Action::PickCards { cards } if cards == &[id]));
    row["paths"]
        .as_array_mut()
        .unwrap()
        .push(json!([menu.choices[slot].key, ok.key]));

    // Reject an empty selection, two cards, the unrevealed fourth card and
    // attempts to submit the correct card on behalf of another seat.
    for cards in [vec![], top[..2].to_vec(), vec![g.player(actor).library[0]]] {
        assert!(g
            .clone()
            .submit(actor, Action::PickCards { cards })
            .is_err());
    }
    let blocked = g
        .players
        .iter()
        .filter(|p| p.id != actor && g.clone().submit(p.id, action.clone()).is_err())
        .map(|p| p.id.0)
        .collect();
    send(g, action);
    blocked
}

pub(super) fn check(
    db: &mut CardDb,
    seats: usize,
    spec: &Value,
    row: &mut Value,
) -> (Value, Value) {
    let cards = spec["cards"].as_array().unwrap();
    let [focus, spell, left, right] = std::array::from_fn(|i| cards[i].as_str().unwrap());
    assert_eq!(spell, "Reviving Vapors");
    let params = &spec["params"];
    let seat = |key: &str| params[key].as_u64().unwrap() as usize % seats;
    let caster = seat("caster");
    let actor = PlayerId(caster as u8);
    let active = seat("active");
    let slot = params["pick"].as_u64().unwrap() as usize;
    let mut library = vec![left, right];
    library.insert(slot, focus);
    library.push("Island");
    let mut players = vec![json!({"life":20, "library":["Island"]}); seats];
    players[caster] =
        json!({"life":20,"hand":[spell],"library":library,"battlefield":spec["extras"]});
    let sc = serde_json::from_value(json!({"name":"insight","players":players,
            "start":{"turn":5,"active":active,"phase":"main1"}}))
    .unwrap();
    let mut g: Game = scenario::build(db, &sc).unwrap().into();
    let permanents = g.battlefield.clone();
    let mut gain = printed_value(focus);
    let mut drain = 0;
    for n in spec["extras"].as_array().unwrap() {
        match n.as_str().unwrap() {
            "Cliffhaven Vampire"
            | "Dina, Soul Steeper"
            | "Epicure of Blood"
            | "Marauding Blight-Priest"
            | "Starscape Cleric" => drain += 1,
            "Boon Reflection" | "Rhox Faithmender" => gain *= 2,
            _ => panic!("unknown life gain role {n}"),
        }
    }
    let mut life = vec![20 - if gain > 0 { drain } else { 0 }; seats];
    life[caster] = 20 + gain;
    let mut yard = vec![left, right, spell];
    yard.sort_unstable();
    let others: Vec<_> = (0..seats).filter(|&i| i != caster).collect();
    let expected = json!({
        "caster":caster, "revealed":library[..3], "blocked":others, "life":life,
        "hand":[focus], "graveyard":yard, "library":["Island"],
        "drawn":vec![0;seats], "priority":active
    });

    let original = g.player(actor).library.clone();
    let top: Vec<_> = original.iter().rev().copied().take(3).collect();
    let revealed: Vec<_> = top.iter().map(|&id| g.obj(id).card.name.clone()).collect();
    assert_eq!(revealed, library[..3]);
    for color in 0..2 {
        g.players[caster]
            .pool
            .add_n(Mana::new(color, None, ManaVia::Effect), 2);
    }
    let source = player_spell(&mut g, actor, spell, &[], row);
    assert_eq!(g.stack.len(), 1);
    assert_eq!(g.stack[0].controller, actor);
    row["stage"] = json!("resolve Vapors");
    for _ in 0..seats {
        assert!(matches!(g.pending(), Decision::Priority { .. }));
        send(&mut g, Action::Pass);
    }
    assert_eq!(g.player(actor).library, original);
    assert!(g
        .players
        .iter()
        .all(|p| p.life == 20 && p.hand.is_empty() && p.graveyard.is_empty()));
    row["stage"] = json!("choose revealed card");
    let blocked = pick(&mut g, actor, &top, slot, row);
    row["stage"] = json!("life gain and triggers");
    settle(&mut g);
    assert_eq!(g.battlefield, permanents);
    let p = g.player(actor);
    assert_eq!(p.library, original[..1]);
    for id in top.iter().copied().chain([source]) {
        let moved = g.obj(id).moved_to.expect("missing zone transition");
        let object = g.obj(moved);
        assert_eq!(object.card.name, g.obj(id).card.name);
        assert_eq!(object.owner, actor);
        if id == top[slot] {
            assert_eq!(object.zone, Zone::Hand);
            assert_eq!(p.hand, [moved]);
        } else {
            assert_eq!(object.zone, Zone::Graveyard);
            assert!(p.graveyard.contains(&moved));
        }
    }
    for other in &g.players {
        assert!(other.exile.is_empty());
        if other.id != actor {
            assert!(other.hand.is_empty() && other.graveyard.is_empty());
            assert_eq!(other.library.len(), 1);
            assert_eq!(g.obj(other.library[0]).owner, other.id);
        }
    }
    let names = |ids: &[ObjectId]| -> Vec<_> {
        let mut result: Vec<_> = ids.iter().map(|&id| g.obj(id).card.name.as_str()).collect();
        result.sort_unstable();
        result
    };
    let actual = json!({
        "caster":g.obj(source).controller.0, "revealed":revealed, "blocked":blocked,
        "life":g.players.iter().map(|p|p.life).collect::<Vec<_>>(),
        "hand":names(&p.hand), "graveyard":names(&p.graveyard), "library":names(&p.library),
        "drawn":g.players.iter().map(|p|g.cards_drawn_this_turn(p.id)).collect::<Vec<_>>(),
        "priority":g.pending().player().unwrap().0
    });
    row["stage"] = json!("insight outcome");
    (expected, actual)
}
