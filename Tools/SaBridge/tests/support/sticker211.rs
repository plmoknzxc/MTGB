use mtg_engine::{
    card::Keyword,
    decision::{Opt, Purpose},
    scenario, Action, Decision, DevOp, Game, ObjectId, PlayerId, Zone,
};

const A: PlayerId = PlayerId(0);

// The scenario builder has no sticker draft. Supply a real, paid sticker via
// the setup API, then choose both its recipient and the sticker in-game.
pub fn attach(g: &mut Game, c: ObjectId, host: ObjectId, pt: bool) -> ObjectId {
    let sheets = mtgb_sa::sticker_sheets().unwrap();
    assert_eq!(sheets.len(), 48);
    let sheet = sheets
        .into_iter()
        .find(|s| s.name == "Jetpack Death Seltzer")
        .unwrap();
    let label = if pt {
        "[P/T 3TK] 2/7"
    } else {
        "[Ability 2TK] 践踏"
    };
    g.set_sticker_sheets(A, vec![sheet]);
    let name = g.obj(c).card.name.clone();
    g.submit(A, Action::cast(c, vec![])).unwrap();
    let mut steps = 0;
    for _ in 0..72 {
        let p = g.pending().player().unwrap();
        let action = match g.pending() {
            Decision::Priority { .. } if g.stack.is_empty() => break,
            Decision::PickOptions {
                purpose: Purpose::Optional,
                ..
            } => {
                assert_eq!(steps, 0);
                steps += 1;
                Action::yes(true)
            }
            Decision::PickCards {
                purpose: Purpose::ChooseStickerTarget,
                options,
                ..
            } => {
                assert_eq!(steps, 1);
                assert!(options.contains(&host));
                steps += 1;
                Action::PickCards { cards: vec![host] }
            }
            Decision::PickOptions {
                purpose: Purpose::ChooseSticker,
                options,
                ..
            } => {
                assert_eq!(steps, 2);
                let pick = options
                    .iter()
                    .position(|o| matches!(o, Opt::Text(s) if s == label))
                    .unwrap();
                steps += 1;
                Action::PickOptions { picks: vec![pick] }
            }
            _ => scenario::default_answer(g).unwrap().1,
        };
        g.submit(p, action).unwrap();
    }
    assert_eq!(steps, 3);
    assert!(g.stack.is_empty());
    assert_eq!(g.stickers_on(host).len(), 1);
    assert_eq!(g.tickets_of(A), 0);
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).card.name == name)
        .unwrap()
}

pub fn copy_ability(g: &mut Game, c: ObjectId, host: ObjectId) {
    let id = attach(g, c, host, false);
    let trample = |g: &Game, obj| g.card_view(obj).keywords.contains(&Keyword::Trample);
    assert!(trample(g, host) && trample(g, id));
    assert!(g.stickers_on(id).is_empty());
    g.dev(DevOp::Move {
        card: host,
        zone: Zone::Graveyard,
        bottom: false,
    })
    .unwrap();
    let grave = *g.player(A).graveyard.last().unwrap();
    assert_eq!(g.stickers_on(grave).len(), 1);
    assert!(trample(g, id));
    g.dev(DevOp::Move {
        card: grave,
        zone: Zone::Exile,
        bottom: false,
    })
    .unwrap();
    assert!(!trample(g, id));
}
