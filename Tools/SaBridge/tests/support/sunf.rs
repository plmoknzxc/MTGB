use mtg_engine::{decision::Purpose, scenario, Action, Decision, DevOp, PlayerId, Zone};
use serde_json::json;
const A: PlayerId = PlayerId(0);
#[test]
fn all_sheets_both_table_sizes() {
    // Independent test source gives enough tickets to expose every selector.
    let source="Name:Sticker Probe\nManaCost:0\nTypes:Artifact\nT:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ Tix | TriggerDescription$ Gain tickets and apply a sticker.\nSVar:Tix:DB$ PutCounter | Defined$ You | CounterType$ TICKET | CounterNum$ 8 | SubAbility$ Apply\nSVar:Apply:DB$ PutSticker | Choices$ Permanent.nonLand+YouOwn | Optional$ True\n";
    let mut db = crate::catalog_db(&[
        source,
        "Name:Host Bear\nManaCost:1 G\nTypes:Creature Bear\nPT:2/2\n",
    ]);
    let sheets = crate::sticker_sheets().unwrap();
    assert_eq!(sheets.len(), 48);
    for seats in [2, 4] {
        let mut players = vec![
            json!({"library":["Host Bear","Host Bear"],"battlefield":["Host Bear"],"life":20});
            seats
        ];
        players[0]["hand"] = json!(["Sticker Probe"]);
        let data =
            json!({"name":"sheet","players":players,"start":{"turn":3,"active":0,"phase":"main1"}});
        let initial = scenario::build(&mut db, &serde_json::from_value(data).unwrap()).unwrap();
        let host = initial
            .battlefield
            .iter()
            .copied()
            .find(|&id| initial.obj(id).owner == A)
            .unwrap();
        for sheet in &sheets {
            let name = &sheet.name;
            assert_eq!(sheet.seat.sticker_sheet.len(), 10);
            for i in 0..10 {
                let mut g = initial.clone();
                g.set_sticker_sheets(A, vec![sheet.clone()]);
                g.submit(A, Action::cast(g.player(A).hand[0], vec![]))
                    .unwrap();
                let mut chosen = false;
                for _ in 0..64 {
                    let p = g.pending().player().unwrap();
                    let act = match g.pending() {
                        Decision::Priority { .. } if g.stack.is_empty() => break,
                        Decision::PickOptions {
                            purpose: Purpose::Optional,
                            ..
                        } => Action::yes(true),
                        Decision::PickCards {
                            purpose: Purpose::ChooseStickerTarget,
                            options,
                            ..
                        } => {
                            assert!(
                                options.contains(&host)
                                    && options.iter().all(|&id| g.obj(id).owner == A)
                            );
                            Action::PickCards { cards: vec![host] }
                        }
                        Decision::PickOptions {
                            purpose: Purpose::ChooseSticker,
                            options,
                            ..
                        } => {
                            assert_eq!(options.len(), 10);
                            chosen = true;
                            Action::PickOptions { picks: vec![i] }
                        }
                        _ => scenario::default_answer(&g).unwrap().1,
                    };
                    g.submit(p, act).unwrap();
                }
                assert!(chosen && g.stack.is_empty(), "{name} {i}");
                let s = &sheet.seat.sticker_sheet[i];
                assert_eq!(g.stickers_on(host).len(), 1);
                assert_eq!(g.stickers_on(host)[0].entry_idx, i);
                assert_eq!(g.tickets_of(A), 8 - s.tickets);
                assert_eq!(g.tickets_of(PlayerId(1)), 0);
                assert!(g.seat.sticker_sheets[&A][0][i].used);
                let v = g.card_view(host);
                if let Some((a, b)) = s.pt {
                    assert_eq!((v.power, v.toughness), (Some(a), Some(b)), "{name} {i}");
                }
                for k in &s.keywords {
                    assert!(v.keywords.contains(k), "{name} {i} {k:?}");
                }
                g.dev(DevOp::Move {
                    card: host,
                    zone: Zone::Graveyard,
                    bottom: false,
                })
                .unwrap();
                let id = *g.player(A).graveyard.last().unwrap();
                assert_eq!(g.stickers_on(id).len(), 1);
                g.dev(DevOp::Move {
                    card: id,
                    zone: Zone::Hand,
                    bottom: false,
                })
                .unwrap();
                assert!(g.stickers_on(*g.player(A).hand.last().unwrap()).is_empty());
                assert!(!g.seat.sticker_sheets[&A][0][i].used);
            }
            assert!(crate::CARDS.iter().all(|p| p.name != name.as_str()));
        }
    }
}
