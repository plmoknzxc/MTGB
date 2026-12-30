//! End-to-end checks of registration, engine decisions and the actor's wire view.
use super::*;
const A: PlayerId = PlayerId(0);
fn deck(n: usize) -> Value {
    json!({"cards":[{"setCode":"10E","collectorNumber":"364","count":n}]})
}
fn setup(decks: Vec<Value>, limited: bool) -> Result<(Game, practice::Printings), String> {
    let decks = decks
        .into_iter()
        .map(serde_json::from_value::<Deck>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    practice::start(
        &decks,
        97,
        A,
        20,
        limited,
        if limited { "draft" } else { "none" },
    )
}
fn frame(g: &Game, ids: &practice::Printings) -> Vec<Value> {
    views(
        g,
        ids,
        &LibraryMemory::default(),
        "none",
        1,
        true,
        &Selection::default(),
    )
}

#[test]
fn agenda_is_private_until_the_real_reveal_action() {
    let mut owner = deck(60);
    owner["vanguards"] = json!([{"setCode":"PVAN","collectorNumber":"404","count":1}]);
    owner["conspiracies"] = json!(["CNS/3"]);
    owner["conspiracyNames"] = json!([{"names":["Plains"]}]);
    let (mut g, ids) = setup(vec![owner, deck(60)], false).unwrap();
    assert_eq!(g.player(A).life, 21);
    assert_eq!(g.player(A).hand.len(), 8);
    let agenda = g
        .command_cards_of(A)
        .into_iter()
        .find(|&id| g.agenda_hidden(id))
        .unwrap();
    let mut v = frame(&g, &ids);
    let hidden = |v: &Value| {
        v["players"][0]["commandCards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == agenda.0 + 1)
            .unwrap()
            .clone()
    };
    assert_eq!(hidden(&v[0])["knownFacePrintingKey"], "CNS/3");
    assert_eq!(hidden(&v[0])["namedCards"], json!(["Plains"]));
    let other = hidden(&v[1]);
    assert_eq!(other["faceDown"], true);
    assert_eq!(other["printingKey"], "");
    assert_eq!(other["namedCards"], json!([]));
    assert!(!other.to_string().contains("Brago"));
    while let Decision::Mulligan { player, .. } = g.pending() {
        g.submit(
            player,
            Action::Mulligan {
                keep: true,
                bottom: vec![],
            },
        )
        .unwrap();
    }
    assert_eq!(g.pending(), Decision::Priority { player: A });
    let menu = practice::menu(&g, &Selection::default(), false).unwrap();
    project_command_actions(&mut v[0], &menu);
    assert!(v[0]["playableCommand"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == agenda.0 + 1));
    let action = menu
        .choices
        .into_iter()
        .find(|c| c.key == format!("card:{}", agenda.0 + 1))
        .unwrap()
        .answer;
    let Answer::Submit(reveal) = action else {
        panic!("missing agenda special action")
    };
    assert!(g.clone().submit(PlayerId(1), reveal.clone()).is_err());
    g.submit(A, reveal).unwrap();
    assert!(!g.agenda_hidden(agenda));
    for v in frame(&g, &ids) {
        assert_eq!(hidden(&v)["printingKey"], "CNS/3");
        assert_eq!(hidden(&v)["namedCards"], json!(["Plains"]));
    }
}

#[test]
fn mode_deck_limits_checked_before_play() {
    let mut invalid = deck(60);
    invalid["vanguards"] = json!(["CNS/3"]);
    assert!(setup(vec![invalid, deck(60)], false).is_err());
    let mut invalid = deck(60);
    invalid["conspiracies"] = json!(["CNS/3"]);
    assert!(setup(vec![invalid, deck(60)], false).is_err());
    let mut invalid = deck(60);
    invalid["conspiracies"] = json!(["CN2/11"]);
    invalid["conspiracyNames"] = json!([{"names":["Plains","Plains"]}]);
    assert!(setup(vec![invalid, deck(60)], false).is_err());
    let mut reduced = deck(35);
    assert!(setup(vec![reduced.clone(), deck(40)], true).is_err());
    reduced["conspiracies"] = json!(["CNS/1"]);
    assert!(setup(vec![reduced, deck(40)], true).is_ok());
    let mut invalid = deck(60);
    invalid["planes"] = json!(vec!["HOP/OHOP1"; 40]);
    assert!(setup(vec![invalid, deck(60)], false).is_err());
}

#[test]
fn archenemy_team_and_first_player_do_not_depend_on_seat_one() {
    let mut decks = vec![deck(60); 4];
    let stack = [
        "OARC/8★",
        "DSC/353",
        "OE01/16★",
        "OARC/2★",
        "OARC/1★",
        "OARC/3★",
        "OE01/1★",
        "OE01/2★",
        "DSC/328",
        "OE01/3★",
    ];
    decks[2]["schemes"] = json!(stack.repeat(2));
    let (g, ids) = setup(decks.clone(), false).unwrap();
    assert_eq!(g.first_player, PlayerId(2));
    assert_eq!(g.player(PlayerId(2)).life, 40);
    assert_eq!(g.player(PlayerId(3)).life, 20);
    assert!(g.same_team(A, PlayerId(1)));
    assert!(!g.same_team(A, PlayerId(2)));
    for v in frame(&g, &ids) {
        assert_eq!(v["archenemySeat"], 3);
        assert_eq!(v["players"][2]["schemeDeckCount"], 20);
        assert!(!v.to_string().contains("OARC/"));
    }
    decks[0]["schemes"] = json!(stack.repeat(2));
    assert!(setup(decks, false).is_err());
}

#[test]
fn independent_planar_decks_roll_only_via_the_engine_action() {
    let mut d = deck(60);
    d["planes"] = json!([
        "PC2/OPC29",
        "PC2/OPC211",
        "HOP/OHOP4",
        "WHO/570",
        "PUNK/PLA011",
        "DCI/42",
        "PC2/OPC213",
        "MOC/49",
        "HOP/OHOP9",
        "MOC/142"
    ]);
    let (mut g, ids) = setup(vec![d.clone(), d], false).unwrap();
    for _ in 0..50 {
        let (player, action) = match g.pending() {
            Decision::Priority { player: A } if g.step == Step::Main1 && g.stack.is_empty() => {
                break
            }
            Decision::Priority { player } => (player, Action::Pass),
            Decision::Mulligan { player, .. } => (
                player,
                Action::Mulligan {
                    keep: true,
                    bottom: vec![],
                },
            ),
            _ => mtg_engine::scenario::default_answer(&g).unwrap(),
        };
        g.submit(player, action).unwrap();
    }
    let views = frame(&g, &ids);
    assert_eq!(views[0]["planarCards"], views[1]["planarCards"]);
    assert_eq!(views[0]["planarDeckCounts"], json!([9, 10]));
    assert_eq!(views[0]["planarShared"], false);
    assert_eq!(views[0]["planarDieCost"], 0);
    let key = format!("card:{}", views[0]["planarDieId"]);
    let menu = practice::menu(&g, &Selection::default(), false).unwrap();
    let Answer::Submit(roll) = menu
        .choices
        .into_iter()
        .find(|c| c.key == key)
        .unwrap()
        .answer
    else {
        panic!("missing planar roll")
    };
    g.submit(A, roll).unwrap();
    assert_eq!(g.planar_rolls_this_turn(), 1);
    for v in frame(&g, &ids) {
        assert_eq!(v["planarDieCost"], 1);
        assert_eq!(v["planarLastRoll"][0], 1);
    }
}
