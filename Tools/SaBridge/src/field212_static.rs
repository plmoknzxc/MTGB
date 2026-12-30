include!("aurora_spell_common.rs");
use mtg_engine::{card::CardType, decision::Opt, mana::Color};
use Keyword::*;
type Db = mtg_engine::CardDb;
fn step(g: &mut Game, p: PlayerId, s: Step) {
    advance(g, None, |t| {
        quiet(t) && t.pending().player() == Some(p) && t.step == s
    })
}
fn block(g: &mut Game, blocker: ObjectId, attacker: ObjectId) {
    advance(g, None, |t| {
        matches!(t.pending(), Decision::DeclareBlockers { .. })
    });
    act(
        g,
        Action::DeclareBlockers {
            blocks: vec![(blocker, attacker)],
        },
    );
}
fn ready(g: &mut Game, id: ObjectId) {
    g.dev(DevOp::Tap {
        card: id,
        tapped: false,
    })
    .unwrap();
    g.refresh()
}
fn life(g: &mut Game, p: PlayerId, life: i32) {
    g.dev(DevOp::Life { player: p, life }).unwrap();
    g.refresh();
}
fn can_hit(g: &Game, source: ObjectId, t: Target) -> bool {
    g.legal_actions_of_card(g.pending().player().unwrap(),source).iter().any(|a|matches!(a,Action::Cast{choices,..}|Action::Activate{choices,..}if choices.targets.iter().flatten().any(|v|*v==t)))
}
fn cost(g: &Game, id: ObjectId) -> u32 {
    g.spell_cost(g.obj(id).owner, id, &Choices::default())
        .mana_value()
}
fn swings(g: &Game, id: ObjectId) -> bool {
    g.attack_candidates().contains(&id) && g.can_attack(id, Player(B))
}
fn subtype(g: &Game, id: ObjectId, kind: &str) -> bool {
    g.chars(id).types.has_subtype(kind)
}
fn has_act(g: &Game, id: ObjectId) -> bool {
    g.legal_actions_of_card(g.pending().player().unwrap(), id)
        .iter()
        .any(|a| matches!(a, Action::Activate { .. }))
}
fn set_counter(g: &mut Game, id: ObjectId, delta: i32) {
    g.dev(DevOp::Counters {
        card: id,
        kind: CounterKind::P1P1,
        delta,
    })
    .unwrap();
    g.refresh();
}
fn choose(g: &mut Game, src: ObjectId, kind: &str) {
    act(g, Action::cast(src, vec![]));
    advance(g, None, |t| {
        !matches!(t.pending(), Decision::Priority { .. }) || quiet(t)
    });
    let Decision::PickOptions { options, .. } = g.pending() else {
        panic!("expected type choice {:?}", g.pending())
    };
    let i = options
        .iter()
        .position(|v| match v {
            Opt::Subtype(s) => s == kind,
            Opt::Color(c) => *c == Color::G,
            _ => false,
        })
        .expect("no such type");
    act(g, Action::PickOptions { picks: vec![i] });
    pass(g);
}
fn yes(g: &mut Game) {
    advance(g, None, |t| {
        matches!(t.pending(), Decision::PickOptions { .. }) || quiet(t)
    });
    act(g, Action::yes(true));
    pass(g);
}
fn combat(g: &mut Game) {
    advance(g, None, |t| quiet(t) && t.step == Step::Main2)
}
fn spell(g: &mut Game, db: &mut Db, p: PlayerId, n: &str, t: Vec<Target>) {
    let s = put(g, db, p, n, Hand);
    cast(g, s, t)
}
fn turn_a(g: &mut Game) {
    let turn = g.turn;
    advance(g, None, |t| {
        t.turn > turn
            && t.is_turn_of(A)
            && t.step == Step::Main1
            && quiet(t)
            && t.pending().player() == Some(A)
    })
}
fn play_alt(g: &mut Game, id: ObjectId) {
    let a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a,Action::Cast{choices,..} if choices.alt.is_some()))
        .expect("no alternative spell");
    act(g, a);
    pass(g)
}
fn xspell(g: &mut Game, id: ObjectId, x: u32) {
    act(
        g,
        Action::Cast {
            card: id,
            choices: Choices {
                x,
                ..Default::default()
            },
        },
    );
    pass(g);
}
fn ac(g: &Game, p: PlayerId, id: ObjectId, index: usize, t: Vec<Target>) -> u32 {
    g.activation_cost(
        p,
        id,
        index,
        &Choices {
            targets: t.into_iter().map(|e| vec![e]).collect(),
            ..Default::default()
        },
    )
    .unwrap()
    .mana_value()
}
fn counters(g: &Game, id: ObjectId, k: &str) -> i32 {
    *g.obj(id)
        .counters
        .get(&CounterKind::Named(k.into()))
        .unwrap_or(&0)
}
fn charge(g: &mut Game, id: ObjectId, a: i32) {
    g.dev(DevOp::Counters {
        card: id,
        kind: CounterKind::Named("CHARGE".into()),
        delta: a,
    })
    .unwrap();
    g.refresh();
}
fn baseline(r: &Value, db: &mut Db, seats: usize) -> Game {
    let mut f = r["fixture"].clone();
    let name = r["name"].as_str().unwrap();
    let mut lands = vec![];
    for _ in 0..3 {
        lands.extend(["Forest", "Island", "Plains", "Mountain", "Swamp"]);
    }
    let mut a = lands.clone();
    a.extend(["Runeclaw Bear", "Memnite"]);
    let mut b = lands.clone();
    b.extend(["Rumbling Baloth", "Wind Drake", "Memnite"]);
    f["players"][0]["battlefield"] = serde_json::json!(a);
    f["players"][1]["battlefield"] = serde_json::json!(b);
    f["players"][0]["hand"] = serde_json::json!([name]);
    f["players"][0]["graveyard"] = serde_json::json!(["Walking Corpse", "Shock"]);
    f["players"][1]["graveyard"] = serde_json::json!(["Runeclaw Bear"]);
    for _ in 2..seats {
        f["players"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"life":40,"hand":["Forest"],"library":vec!["Island";20]}));
    }
    mtg_engine::scenario::build(db, &serde_json::from_value(f).unwrap()).unwrap()
}
pub(super) fn check(_g: Game, r: &Value, db: &mut Db) {
    for seats in [2, 4] {
        check_scenario(baseline(r, db, seats), r, db, seats);
    }
}
fn check_scenario(mut g: Game, r: &Value, db: &mut Db, seats: usize) {
    let n = r["name"].as_str().unwrap();
    let src = g.player(A).hand[0];
    let bear = find(&g, A, "Runeclaw Bear");
    let foe = find(&g, B, "Rumbling Baloth");
    let drake = find(&g, B, "Wind Drake");
    let mine = find(&g, A, "Memnite");
    let his = find(&g, B, "Memnite");
    let land = find(&g, A, "Forest");
    let white = "Savannah Lions";
    let blue = "Fugitive Wizard";
    let red = "Goblin Piker";
    let black = "Walking Corpse";
    macro_rules! playme {
        () => {{
            cast(&mut g, src, vec![]);
            find(&g, A, n)
        }};
    }
    macro_rules! enchant {
        ($id:expr) => {{
            cast(&mut g, src, vec![Object($id)]);
            let j = find(&g, A, n);
            assert_eq!(g.obj(j).attached_to, Some($id));
            j
        }};
    }
    macro_rules! equip {
        ($id:expr) => {{
            let j = playme!();
            activate(&mut g, j, &[Object($id)]);
            assert_eq!(g.obj(j).attached_to, Some($id));
            j
        }};
    }
    macro_rules! own {
        ($name:expr) => {
            put(&mut g, db, A, $name, Battlefield)
        };
    }
    macro_rules! top {
        ($nm:expr) => {{
            let id = put(&mut g, db, A, $nm, Library);
            assert_eq!(g.player(A).library.last(), Some(&id));
            id
        }};
    }
    macro_rules! hand {
        ($name:expr) => {
            put(&mut g, db, A, $name, Hand)
        };
    }
    match n {
        "Animate Wall" => {
            let j = own!("Wall of Wood");
            turn_a(&mut g);
            assert!(!swings(&g, j));
            enchant!(j);
            assert!(kw(&g, j, Defender) && swings(&g, j));
            attack(&mut g, &[j], B);
        }
        "Arsenal Thresher" => {
            let x = hand!("Memnite");
            let y = hand!("Sol Ring");
            let z = hand!(white);
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, None, |t| {
                quiet(t) || matches!(t.pending(), Decision::PickCards { .. })
            });
            let Decision::PickCards { options, .. } = g.pending() else {
                panic!("no reveal")
            };
            assert!(options.contains(&x) && options.contains(&y) && !options.contains(&z));
            act(&mut g, Action::PickCards { cards: vec![x, y] });
            pass(&mut g);
            let j = find(&g, A, n);
            assert_eq!(plus(&g, j), 2);
            assert_eq!(g.player(A).hand.len(), 3);
        }
        "Avatar of Might" => {
            assert_eq!(cost(&g, src), 8);
            setup(&mut g, db, "Memnite", B, 2);
            assert_eq!(cost(&g, src), 8);
            put(&mut g, db, B, white, Battlefield);
            assert_eq!(cost(&g, src), 2);
            let k = playme!();
            assert!(kw(&g, k, Trample));
        }
        "Bello, Bard of the Brambles" => {
            let k = own!("Jayemdae Tome");
            let weak = own!("Sol Ring");
            playme!();
            assert_eq!(pt(&g, k), (4, 4));
            assert!(
                kw(&g, k, Indestructible)
                    && kw(&g, k, Haste)
                    && subtype(&g, k, "Elemental")
                    && !g.chars(weak).is(CardType::Creature)
            );
            attack(&mut g, &[k], B);
            combat(&mut g);
            assert_eq!(g.player(A).hand.len(), 1);
            next(&mut g);
            assert!(!g.chars(k).is(CardType::Creature));
        }
        "Belt of Giant Strength" => {
            let j = equip!(bear);
            assert_eq!(pt(&g, bear), (10, 10));
            assert_eq!(ac(&g, A, j, 0, vec![Object(mine)]), 9);
        }
        "Blazing Torch" => {
            let j = equip!(bear);
            for card in [black, "Vampire Lacerator"] {
                let k = put(&mut g, db, B, card, Battlefield);
                assert!(!g.can_block(k, bear));
            }
            assert!(g.can_block(foe, bear));
            activate(&mut g, bear, &[Player(B)]);
            assert_eq!(g.player(B).life, 38);
            assert!(g.obj(bear).tapped);
            moved(&g, j, Graveyard);
        }
        "Blizzard" => {
            assert!(!casting(&g, A, src));
            own!("Snow-Covered Forest");
            let j = playme!();
            tap(&mut g, foe);
            tap(&mut g, drake);
            next(&mut g);
            assert!(g.obj(drake).tapped && !g.obj(foe).tapped);
            turn_a(&mut g);
            moved(&g, j, Graveyard);
        }
        "Blood Baron of Vizkopa" => {
            let j = playme!();
            assert_eq!(pt(&g, j), (4, 4));
            life(&mut g, B, 10);
            assert_eq!(pt(&g, j), (10, 10));
            assert!(kw(&g, j, Flying) && kw(&g, j, Lifelink));
            life(&mut g, A, 29);
            assert_eq!(pt(&g, j), (4, 4));
            assert!(!kw(&g, j, Flying));
        }
        "Brutal Suppression" => {
            let k = own!("Rebel Informer");
            playme!();
            let prev = g.battlefield.len();
            activate(&mut g, k, &[Object(k)]);
            moved(&g, k, Library);
            assert_eq!(g.battlefield.len(), prev - 2);
            assert_eq!(g.player(A).graveyard.len(), 3);
        }
        "Camel" => {
            let j = playme!();
            assert!(kw(&g, j, Banding));
            let s = put(&mut g, db, B, "Desert", Battlefield);
            let d = put(&mut g, db, B, "Desert", Battlefield);
            turn_a(&mut g);
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. })
            });
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(j, Player(B)), (bear, Player(B))],
                },
            );
            advance(&mut g, None, |t| {
                matches!(
                    t.pending(),
                    Decision::PickCards {
                        purpose: Purpose::Band,
                        ..
                    }
                )
            });
            act(&mut g, Action::PickCards { cards: vec![bear] });
            step(&mut g, B, Step::EndCombat);
            for (src, k) in [(s, bear), (d, j)] {
                let a=g.legal_actions_of_card(B,src).into_iter().find(|a|matches!(a,Action::Activate{choices,..} if choices.targets==vec![vec![Object(k)]])).expect("desert ping");
                act(&mut g, a);
                pass(&mut g);
                assert_eq!(g.obj(k).zone, Battlefield);
                assert_eq!(g.obj(k).damage, 0);
                if k == bear {
                    step(&mut g, B, Step::EndCombat);
                }
            }
        }
        "Cement Shoes" => {
            equip!(bear);
            assert_eq!(pt(&g, bear), (5, 5));
            assert!(!g.obj(bear).tapped);
            next(&mut g);
            assert!(g.obj(bear).tapped);
            turn_a(&mut g);
            assert!(g.obj(bear).tapped);
        }
        "Conqueror's Flail" => {
            equip!(bear);
            assert_eq!(pt(&g, bear), (3, 3));
            own!(red);
            assert_eq!(pt(&g, bear), (4, 4));
            let s = put(&mut g, db, B, "Shock", Hand);
            act(&mut g, Action::Pass);
            assert!(!casting(&g, B, s));
            next(&mut g);
            assert!(casting(&g, B, s));
        }
        "Constricting Sliver" => {
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Object(foe)), |t| {
                quiet(t) || matches!(t.pending(), Decision::PickOptions { .. })
            });
            if !quiet(&g) {
                act(&mut g, Action::yes(true));
                advance(&mut g, Some(Object(foe)), quiet);
            }
            let j = find(&g, A, n);
            let ex = moved(&g, foe, Exile);
            spell(&mut g, db, A, "Murder", vec![Object(j)]);
            moved(&g, ex, Battlefield);
        }
        "Cornered Market" => {
            own!("Reliquary Tower");
            playme!();
            for (card, allowed) in [
                ("Reliquary Tower", false),
                ("Forest", true),
                ("Rumbling Baloth", false),
                ("Runeclaw Bear", false),
                ("Walking Corpse", true),
            ] {
                let j = hand!(card);
                assert_eq!(casting(&g, A, j), allowed, "{card}");
            }
        }
        "Custody Battle" => {
            enchant!(bear);
            advance(&mut g, Some(Player(B)), |t| {
                t.turn > 5 && t.is_turn_of(A) && t.step == Step::Main1 && quiet(t)
            });
            assert_eq!(g.obj(bear).controller, B);
        }
        "Danny Pink" => {
            let j = playme!();
            turn_a(&mut g);
            let size = g.player(A).hand.len();
            attack(&mut g, &[j, bear], B);
            assert_eq!(plus(&g, bear), 1);
            assert_eq!(g.player(A).hand.len(), size + 1);
            spell(&mut g, db, A, "Battlegrowth", vec![Object(bear)]);
            assert_eq!(plus(&g, bear), 2);
            assert_eq!(g.player(A).hand.len(), size + 1);
        }
        "Darkblade Agent" => {
            let j = playme!();
            turn_a(&mut g);
            assert!(!kw(&g, j, Deathtouch));
            spell(&mut g, db, A, "Consider", vec![]);
            assert!(kw(&g, j, Deathtouch));
            let size = g.player(A).hand.len();
            attack(&mut g, &[j], B);
            combat(&mut g);
            assert_eq!(g.player(A).hand.len(), size + 1);
            next(&mut g);
            assert!(!kw(&g, j, Deathtouch));
        }
        "Delney, Streetwise Lookout" => {
            playme!();
            assert!(!g.can_block(foe, bear) && g.can_block(drake, bear));
            spell(&mut g, db, A, "Elvish Visionary", vec![]);
            assert_eq!(g.player(A).hand.len(), 2);
        }
        "Dismiss into Dream" => {
            playme!();
            assert!(subtype(&g, foe, "Illusion") && !subtype(&g, bear, "Illusion"));
            spell(&mut g, db, A, "Giant Growth", vec![Object(foe)]);
            moved(&g, foe, Graveyard);
        }
        "Earth Rumble Wrestlers" => {
            let j = playme!();
            assert!(kw(&g, j, Reach) && !kw(&g, j, Trample));
            let p = pt(&g, j).0;
            let k = hand!("Plains");
            play(&mut g, k);
            assert!(kw(&g, j, Trample) && pt(&g, j).0 == p + 1);
            next(&mut g);
            assert!(!kw(&g, j, Trample));
            own!("Dryad Arbor");
            assert!(kw(&g, j, Trample) && pt(&g, j).0 == p + 1);
        }
        "Eidolon of Countless Battles" => {
            let mut plain = g.clone();
            cast(&mut plain, src, vec![]);
            assert_eq!(pt(&plain, find(&plain, A, n)), (3, 3));
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: Choices {
                        bestow: true,
                        targets: vec![vec![Object(bear)]],
                        ..Default::default()
                    },
                },
            );
            pass(&mut g);
            let j = find(&g, A, n);
            assert_eq!(g.obj(j).attached_to, Some(bear));
            assert_eq!(pt(&g, bear), (5, 5));
            spell(&mut g, db, A, "Murder", vec![Object(bear)]);
            assert_eq!(pt(&g, j), (2, 2));
        }
        "Elemental Mastery" => {
            enchant!(bear);
            activate(&mut g, bear, &[]);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), 2);
            for id in ts {
                assert!(kw(&g, id, Haste) && subtype(&g, id, "Elemental"));
                assert_eq!(pt(&g, id), (1, 1));
            }
            next(&mut g);
            assert!(tokens(&g, A).is_empty());
        }
        "Emblazoned Golem" => {
            let mut fail = g.clone();
            assert!(fail
                .submit(
                    A,
                    Action::Cast {
                        card: src,
                        choices: Choices {
                            x: 6,
                            announced: vec![31],
                            kicked: true,
                            ..Default::default()
                        }
                    }
                )
                .is_err());
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: Choices {
                        x: 5,
                        announced: vec![31],
                        kicked: true,
                        ..Default::default()
                    },
                },
            );
            pass(&mut g);
            let j = find(&g, A, n);
            assert_eq!(plus(&g, j), 5);
        }
        "Fist of Suns" => {
            playme!();
            let k = hand!("Darksteel Colossus");
            play_alt(&mut g, k);
            find(&g, A, "Darksteel Colossus");
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&j| g.obj(j).controller == A && g.obj(j).tapped)
                    .count(),
                8
            );
        }
        "Fungus Sliver" => {
            let s = put(&mut g, db, B, "Armor Sliver", Battlefield);
            let j = playme!();
            for k in [s, j] {
                spell(&mut g, db, A, "Giant Growth", vec![Object(k)]);
                spell(&mut g, db, A, "Shock", vec![Object(k)]);
                assert_eq!(plus(&g, k), 1);
            }
        }
        "Gaddock Teeg" => {
            playme!();
            for (card, allowed) in [
                ("Wrath of God", false),
                ("Blaze", false),
                ("Divination", true),
                ("Rumbling Baloth", true),
            ] {
                let j = hand!(card);
                assert_eq!(casting(&g, A, j), allowed);
            }
        }
        "Ghalta the Immovable" => {
            let prev = cost(&g, src);
            let k = own!("Wall of Wood");
            turn_a(&mut g);
            assert_eq!(cost(&g, src), prev - 1);
            assert!(!swings(&g, k));
            playme!();
            attack(&mut g, &[k], B);
            combat(&mut g);
            assert_eq!(g.player(B).life, 37);
        }
        "Hama Pashar, Ruin Seeker" => {
            playme!();
            let size = g.player(A).hand.len();
            let k = hand!("Undermountain Adventurer");
            act(&mut g, Action::cast(k, vec![]));
            for _ in 0..2 {
                advance(&mut g, None, |t| {
                    matches!(t.pending(), Decision::PickCards { .. }) || quiet(t)
                });
                let Decision::PickCards { options, .. } = g.pending() else {
                    panic!("expected dungeon search {:?}", g.pending())
                };
                let card = options[0];
                act(&mut g, Action::PickCards { cards: vec![card] });
            }
            pass(&mut g);
            assert_eq!(g.player(A).hand.len(), size + 2);
        }
        "Hand to Hand" => {
            let k = own!("Jayemdae Tome");
            let a = hand!("Shock");
            playme!();
            assert!(casting(&g, A, a) && has_act(&g, k));
            step(&mut g, A, Step::BeginCombat);
            assert!(!casting(&g, A, a) && !has_act(&g, k));
            ready(&mut g, land);
            act(
                &mut g,
                Action::ActivateMana {
                    source: land,
                    index: 0,
                    color: None,
                },
            );
            assert!(g.obj(land).tapped);
        }
        "Hive Mind Coprocessor" => {
            playme!();
            attack(&mut g, &[bear, mine], B);
            advance(&mut g, None, |t| {
                t.step == Step::Main2
                    || matches!(
                        t.pending(),
                        Decision::PickOptions {
                            purpose: Purpose::PayCost,
                            ..
                        }
                    )
            });
            act(&mut g, Action::yes(true));
            combat(&mut g);
            assert_eq!(g.player(A).life, 39);
            assert_eq!(g.player(A).hand.len(), 1);
        }
        "Iroas, God of Victory" => {
            let j = playme!();
            assert!(kw(&g, j, Indestructible) && !g.chars(j).is(CardType::Creature));
            assert!(kw(&g, bear, Menace));
            setup(&mut g, db, white, A, 5);
            assert!(g.chars(j).is(CardType::Creature));
            attack(&mut g, &[bear], B);
            spell(&mut g, db, A, "Shock", vec![Object(bear)]);
            assert_eq!(g.obj(bear).damage, 0);
            assert_eq!(g.obj(bear).zone, Battlefield);
        }
        "Isshin, Two Heavens as One" => {
            playme!();
            let k = own!("Goblin Piker");
            let lord = own!("Accorder Paladin");
            turn_a(&mut g);
            attack(&mut g, &[k, lord], B);
            assert_eq!(pt(&g, k).0, 4);
        }
        "Joraga Warcaller" => {
            let e = own!("Elvish Warrior");
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: Choices {
                        times: 2,
                        ..Default::default()
                    },
                },
            );
            pass(&mut g);
            let j = find(&g, A, n);
            assert_eq!(plus(&g, j), 2);
            assert_eq!(pt(&g, j), (3, 3));
            assert_eq!(pt(&g, e), (4, 5));
            assert_eq!(pt(&g, bear), (2, 2));
        }
        "Katabatic Winds" => {
            let k = own!("Prodigal Pyromancer");
            spell(&mut g, db, A, "Flight", vec![Object(k)]);
            turn_a(&mut g);
            assert!(has_act(&g, k) && swings(&g, k));
            let j = playme!();
            assert!(!swings(&g, k) && g.cant_block(k) && !has_act(&g, k));
            turn_a(&mut g);
            assert_eq!(g.obj(j).zone, PhasedOut);
            assert!(swings(&g, k) && has_act(&g, k));
        }
        "Kira, Great Glass-Spinner" => {
            let j = playme!();
            assert!(kw(&g, j, Flying));
            for pow in [2, 5] {
                spell(&mut g, db, A, "Giant Growth", vec![Object(bear)]);
                assert_eq!(pt(&g, bear).0, pow);
            }
        }
        "Lens of Clarity" => {
            next(&mut g);
            let s = put(&mut g, db, B, "Brine Elemental", Hand);
            act(
                &mut g,
                Action::Cast {
                    card: s,
                    choices: Choices {
                        face_down: true,
                        ..Default::default()
                    },
                },
            );
            pass(&mut g);
            let k = moved(&g, g.obj(s).moved_to.unwrap(), Battlefield);
            assert!(g.is_face_down(k) && !g.knows(A, k));
            turn_a(&mut g);
            playme!();
            assert!(g.knows(A, k) && g.may_look_at_top(A, A) && !g.may_look_at_top(A, B));
            if seats == 4 {
                assert!(!g.knows(PlayerId(2), k));
            }
        }
        "Livewire Lash" => {
            equip!(bear);
            assert_eq!(pt(&g, bear), (4, 2));
            let s = hand!("Giant Growth");
            act(&mut g, Action::cast(s, vec![Object(bear)]));
            advance(&mut g, Some(Player(B)), quiet);
            assert_eq!(g.player(B).life, 38);
            assert_eq!(pt(&g, bear), (7, 5));
        }
        "Lobe Lobber" => {
            equip!(bear);
            for (i, result) in [4, 5].into_iter().enumerate() {
                ready(&mut g, bear);
                g.dev(DevOp::RigRoll { result }).unwrap();
                activate(&mut g, bear, &[Player(B)]);
                assert_eq!(g.player(B).life, 39 - i as i32);
                assert_eq!(g.obj(bear).tapped, result < 5);
            }
        }
        "Lupine Prototype" => {
            let j = playme!();
            assert!(g.player(A).hand.is_empty());
            assert!(g.can_block(j, foe));
            turn_a(&mut g);
            assert!(!swings(&g, j) && g.cant_block(j));
            let a = g.player(A).hand[0];
            play(&mut g, a);
            assert!(swings(&g, j) && !g.cant_block(j));
        }
        "Mephidross Vampire" => {
            let j = playme!();
            assert!(
                kw(&g, j, Flying) && subtype(&g, bear, "Vampire") && !subtype(&g, foe, "Vampire")
            );
            attack(&mut g, &[bear], B);
            block(&mut g, his, bear);
            combat(&mut g);
            assert_eq!(plus(&g, bear), 1);
        }
        "Mycosynth Lattice" => {
            playme!();
            for i in [bear, land, drake] {
                assert!(g.chars(i).is(CardType::Artifact) && g.chars(i).colors.is_empty());
            }
            let k = hand!("Serra Angel");
            assert!(g.chars(k).colors.is_empty());
            for i in g.battlefield.clone() {
                if g.obj(i).card.name == "Plains" {
                    tap(&mut g, i);
                }
            }
            play(&mut g, k);
            find(&g, A, "Serra Angel");
        }
        "Neriv, Heart of the Storm" => {
            let j = playme!();
            assert!(kw(&g, j, Flying));
            let k = own!("Raging Goblin");
            attack(&mut g, &[bear, k], B);
            combat(&mut g);
            assert_eq!(g.player(B).life, 36);
        }
        "Neverwinter Hydra" => {
            let mut single = g.clone();
            single.dev(DevOp::RigRoll { result: 6 }).unwrap();
            xspell(&mut single, src, 1);
            assert_eq!(plus(&single, find(&single, A, n)), 6);
            xspell(&mut g, src, 2);
            let j = find(&g, A, n);
            assert!(
                kw(&g, j, Trample) && g.card_view(j).keywords.iter().any(|v| matches!(v, Ward(_)))
            );
            assert!((2..=12).contains(&plus(&g, j)));
            assert_eq!(pt(&g, j), (plus(&g, j), plus(&g, j)));
        }
        "Opaline Sliver" => {
            playme!();
            let j = put(&mut g, db, B, "Armor Sliver", Battlefield);
            let s = hand!("Giant Growth");
            act(&mut g, Action::cast(s, vec![Object(j)]));
            yes(&mut g);
            assert_eq!(g.player(B).hand.len(), 3);
        }
        "Overwhelming Splendor" => {
            let k = put(&mut g, db, B, "Jayemdae Tome", Battlefield);
            cast(&mut g, src, vec![Player(B)]);
            assert_eq!(pt(&g, foe), (1, 1));
            assert!(!kw(&g, drake, Flying));
            assert_eq!(pt(&g, bear), (2, 2));
            next(&mut g);
            assert!(!has_act(&g, k));
            spell(&mut g, db, B, "Divination", vec![]);
            assert_eq!(g.player(B).hand.len(), 5);
        }
        "Phyrexian Censor" => {
            playme!();
            let k = hand!("Wind Drake");
            play(&mut g, k);
            assert!(g.obj(find(&g, A, "Wind Drake")).tapped);
            let a = hand!(red);
            let b = hand!("Phyrexian Walker");
            assert!(casting(&g, A, b) && !casting(&g, A, a));
            play(&mut g, b);
            assert!(!g.obj(find(&g, A, "Phyrexian Walker")).tapped);
        }
        "Predatory Urge" => {
            enchant!(bear);
            activate(&mut g, bear, &[Object(foe)]);
            moved(&g, bear, Graveyard);
            assert_eq!(g.obj(foe).damage, 2);
        }
        "Radagast of Rhosgobel" => {
            let j = playme!();
            next(&mut g);
            advance(&mut g, None, |t| {
                quiet(t) && t.pending().player() == Some(A)
            });
            let k = hand!("Hill Giant");
            assert_eq!(cost(&g, k), 2);
            play(&mut g, k);
            find(&g, A, "Hill Giant");
            let s = hand!("Hill Giant");
            assert_eq!(cost(&g, s), 4);
            assert!(!casting(&g, A, s));
        }
        "Rattleblaze Scarecrow" => {
            let j = playme!();
            assert!(!kw(&g, j, Haste));
            own!(red);
            assert!(kw(&g, j, Haste));
            own!(black);
            mana(&mut g, db, A);
            spell(&mut g, db, A, "Murder", vec![Object(j)]);
            let e = find(&g, A, n);
            assert_ne!(j, e);
            assert_eq!(pt(&g, e), (4, 2));
            spell(&mut g, db, A, "Murder", vec![Object(e)]);
            moved(&g, e, Graveyard);
            assert!(!g.battlefield.iter().any(|&i| g.obj(i).card.name == n));
        }
        "Retaliation" => {
            playme!();
            attack(&mut g, &[bear], B);
            assert_eq!(pt(&g, bear), (2, 2));
            block(&mut g, his, bear);
            combat(&mut g);
            assert_eq!(pt(&g, bear), (3, 3));
            next(&mut g);
            assert_eq!(pt(&g, bear), (2, 2));
        }
        "Riders of Gavony" => {
            choose(&mut g, src, "Drake");
            let j = find(&g, A, n);
            assert!(kw(&g, j, Vigilance));
            assert!(!g.can_block(drake, j) && g.can_block(foe, j) && g.can_block(drake, bear));
        }
        "Security Rhox" => {
            let alt = |g: &Game| {
                g.legal_actions_of_card(A, src)
                    .iter()
                    .any(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some()))
            };
            assert!(!alt(&g));
            g.dev(DevOp::Token {
                owner: A,
                def: db.token("c_a_treasure_sac").unwrap(),
                count: 2,
            })
            .unwrap();
            g.refresh();
            if !alt(&g) {
                for (k, c) in tokens(&g, A).into_iter().zip([Color::G, Color::R]) {
                    act(
                        &mut g,
                        Action::ActivateMana {
                            source: k,
                            index: 0,
                            color: Some(c),
                        },
                    );
                }
            }
            assert!(alt(&g));
            play_alt(&mut g, src);
            find(&g, A, n);
            assert!(tokens(&g, A).is_empty());
            assert!(!g.battlefield.iter().any(|&i| g.obj(i).tapped));
        }
        "Sigil of Distinction" => {
            xspell(&mut g, src, 4);
            let j = find(&g, A, n);
            for x in (0..4).rev() {
                activate(&mut g, j, &[Object(bear)]);
                assert_eq!(pt(&g, bear), (2 + x, 2 + x));
            }
            assert!(!has_act(&g, j));
        }
        "Sliver Gravemother" => {
            // Native encore also works without any static-granting permanent.
            let mut native = g.clone();
            let self_id = put(&mut native, db, A, n, Graveyard);
            activate(&mut native, self_id, &[]);
            moved(&native, self_id, Exile);
            let copies = tokens(&native, A);
            assert_eq!(copies.len(), seats - 1);
            assert!(copies.iter().all(|&i| native.obj(i).card.name == n && kw(&native, i, Haste)));
            next(&mut native);
            assert!(tokens(&native, A).is_empty());
            playme!();
            spell(&mut g, db, A, n, vec![]);
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).card.name == n)
                    .count(),
                2
            );
            let s = put(&mut g, db, A, "Armor Sliver", Graveyard);
            activate(&mut g, s, &[]);
            moved(&g, s, Exile);
            let ts = tokens(&g, A);
            assert_eq!(ts.len(), seats - 1);
            assert!(ts.iter().all(|&i| kw(&g, i, Haste)));
            next(&mut g);
            assert!(tokens(&g, A).is_empty());
        }
        "Spirit of the Labyrinth" => {
            playme!();
            spell(&mut g, db, A, "Divination", vec![]);
            assert_eq!(g.player(A).hand.len(), 1);
            next(&mut g);
            spell(&mut g, db, B, "Divination", vec![]);
            assert_eq!(g.player(B).hand.len(), 3);
        }
        "Stabilizer" => {
            let k = hand!("Tranquil Thicket");
            assert!(has_act(&g, k));
            playme!();
            assert!(casting(&g, A, k) && !has_act(&g, k));
        }
        "Suppression Field" => {
            let j = own!("Jayemdae Tome");
            assert_eq!(ac(&g, A, j, 0, vec![]), 4);
            playme!();
            assert_eq!(ac(&g, A, j, 0, vec![]), 6);
            activate(&mut g, j, &[]);
            assert_eq!(g.player(A).hand.len(), 1);
        }
        "Swans of Bryn Argoll" => {
            let j = playme!();
            next(&mut g);
            let old = g.player(B).hand.len();
            spell(&mut g, db, B, "Shock", vec![Object(j)]);
            assert_eq!(g.obj(j).damage, 0);
            assert_eq!(g.player(B).hand.len(), old + 2);
        }
        "Take Flight" => {
            enchant!(bear);
            assert_eq!(pt(&g, bear), (3, 2));
            assert!(kw(&g, bear, Flying));
            let old = g.player(A).hand.len();
            attack(&mut g, &[bear], B);
            assert_eq!(g.player(A).hand.len(), old + 1);
        }
        "The Tabernacle at Pendrell Vale" => {
            play(&mut g, src);
            next(&mut g);
            for i in [his, drake, foe] {
                moved(&g, i, Graveyard);
            }
            assert_eq!(g.obj(bear).zone, Battlefield);
            turn_a(&mut g);
            moved(&g, bear, Graveyard);
        }
        "Valgavoth, Terror Eater" => {
            let j = playme!();
            assert!(
                kw(&g, j, Flying)
                    && kw(&g, j, Lifelink)
                    && g.card_view(j).keywords.iter().any(|v| matches!(v, Ward(_)))
            );
            mana(&mut g, db, A);
            spell(&mut g, db, A, "Murder", vec![Object(foe)]);
            let k = moved(&g, foe, Exile);
            play(&mut g, k);
            find(&g, A, "Rumbling Baloth");
            assert_eq!(g.player(A).life, 36);
        }
        "Void Winnower" => {
            playme!();
            assert!(g.cant_block(his) && g.cant_block(foe) && !g.cant_block(drake));
            next(&mut g);
            for (card, allowed) in [
                ("Memnite", false),
                ("Runeclaw Bear", false),
                ("Wind Drake", true),
            ] {
                let j = put(&mut g, db, B, card, Hand);
                assert_eq!(casting(&g, B, j), allowed);
            }
        }
        "Wizard's Staff" => {
            let k = own!(blue);
            let j = equip!(k);
            assert_eq!(ac(&g, A, j, 1, vec![Object(k)]), 1);
            assert_eq!(ac(&g, A, j, 0, vec![Object(bear)]), 3);
            spell(&mut g, db, A, "Shock", vec![Player(B)]);
            assert_eq!(pt(&g, k), (3, 3));
            activate(&mut g, j, &[Object(bear)]);
            assert_eq!(g.obj(j).attached_to, Some(bear));
        }
        "Absorbing Man and Titania"
        | "Dictate of the Twin Gods"
        | "Fiendish Duo"
        | "Furnace of Rath"
        | "Gratuitous Violence" => {
            let global = matches!(n, "Dictate of the Twin Gods" | "Furnace of Rath");
            let rival = n == "Fiendish Duo";
            playme!();
            setup(&mut g, db, "Mountain", A, 3);
            spell(&mut g, db, A, "Shock", vec![Player(B)]);
            assert_eq!(g.player(B).life, if global || rival { 36 } else { 38 });
            spell(&mut g, db, A, "Shock", vec![Player(A)]);
            assert_eq!(g.player(A).life, if global { 36 } else { 38 });
            let l = g.player(B).life;
            attack(&mut g, &[bear], B);
            combat(&mut g);
            assert_eq!(g.player(B).life, l - 4);
            next(&mut g);
            attack(&mut g, &[foe], A);
            combat(&mut g);
            assert_eq!(g.player(A).life, if global { 28 } else { 34 });
        }
        "Bristlepack Sentry" | "Drowsing Tyrannodon" | "Spire Serpent" => {
            let j = playme!();
            turn_a(&mut g);
            assert!(kw(&g, j, Defender));
            assert!(!swings(&g, j), "before");
            if n == "Spire Serpent" {
                assert_eq!(pt(&g, j), (3, 5));
                own!("Memnite");
                assert!(!swings(&g, j));
                own!("Memnite");
                assert_eq!(pt(&g, j), (5, 7));
            } else {
                own!("Rumbling Baloth");
            }
            assert!(
                swings(&g, j),
                "after {:?} {:?} {:?}",
                g.attack_candidates(),
                g.obj(j).tapped,
                g.obj(j).controller
            );
            attack(&mut g, &[j], B);
        }
        "Armor Sliver" | "Barbed Sliver" | "Scuttling Sliver" | "Spectral Sliver"
        | "Victual Sliver" => {
            let j = playme!();
            let own = own!("Metallic Sliver");
            let other = put(&mut g, db, B, "Metallic Sliver", Battlefield);
            assert!(!has_act(&g, bear));
            assert!(has_act(&g, j));
            let original = pt(&g, own);
            let (x, y) = match n {
                "Armor Sliver" => (0, 1),
                "Barbed Sliver" => (1, 0),
                "Spectral Sliver" => (1, 1),
                _ => (0, 0),
            };
            if n == "Scuttling Sliver" {
                tap(&mut g, own);
            }
            activate(&mut g, own, &[]);
            if n == "Victual Sliver" {
                moved(&g, own, Graveyard);
                assert_eq!(g.player(A).life, 44);
            } else {
                assert!(!g.obj(own).tapped);
                assert_eq!(pt(&g, own), (original.0 + x, original.1 + y));
            }
            next(&mut g);
            assert_eq!(has_act(&g, other), n != "Scuttling Sliver");
            if x + y > 0 {
                assert_eq!(pt(&g, own), original);
            }
        }
        "An-Zerrin Ruins"
        | "Arcane Adaptation"
        | "Ashes of the Fallen"
        | "Cover of Darkness"
        | "Engineered Plague"
        | "Hall of Triumph"
        | "Instruments of War"
        | "Iona, Shield of Emeria"
        | "Metallic Mimic"
        | "Obelisk of Urd"
        | "Plague Engineer"
        | "Radiant Destiny"
        | "Rally the Ranks"
        | "Realmwalker"
        | "Shared Triumph"
        | "Steely Resolve"
        | "Urza's Incubator"
        | "Xenograft" => {
            let their = put(&mut g, db, B, "Runeclaw Bear", Battlefield);
            let spare = hand!("Runeclaw Bear");
            let dead = put(&mut g, db, A, "Runeclaw Bear", Graveyard);
            choose(
                &mut g,
                src,
                if matches!(n, "Arcane Adaptation" | "Xenograft" | "Ashes of the Fallen") {
                    "Angel"
                } else {
                    "Bear"
                },
            );
            let j = find(&g, A, n);
            match n {
                "An-Zerrin Ruins" => {
                    tap(&mut g, bear);
                    tap(&mut g, their);
                    tap(&mut g, foe);
                    turn_a(&mut g);
                    assert!(g.obj(bear).tapped && g.obj(their).tapped && !g.obj(foe).tapped);
                }
                "Arcane Adaptation" | "Xenograft" | "Ashes of the Fallen" => {
                    for (id, on) in [
                        (bear, n != "Ashes of the Fallen"),
                        (spare, n == "Arcane Adaptation"),
                        (dead, n != "Xenograft"),
                        (their, false),
                        (land, false),
                    ] {
                        assert_eq!(subtype(&g, id, "Angel"), on);
                        if id != land {
                            assert!(subtype(&g, id, "Bear"));
                        }
                    }
                }
                "Steely Resolve" | "Cover of Darkness" => {
                    let k = if n == "Steely Resolve" { Shroud } else { Fear };
                    assert!(kw(&g, bear, k.clone()) && kw(&g, their, k.clone()) && !kw(&g, foe, k));
                }
                "Metallic Mimic" => {
                    assert!(subtype(&g, j, "Bear"));
                    cast(&mut g, spare, vec![]);
                    let child = find(&g, A, "Runeclaw Bear");
                    let child = *g
                        .battlefield
                        .iter()
                        .find(|&&i| {
                            g.obj(i).controller == A
                                && i != child
                                && g.obj(i).card.name == "Runeclaw Bear"
                        })
                        .unwrap();
                    assert_eq!(plus(&g, child), 1);
                    assert_eq!(plus(&g, bear), 0);
                }
                "Urza's Incubator" => {
                    assert_eq!(cost(&g, spare), 1);
                    let z = hand!("Rumbling Baloth");
                    assert_eq!(cost(&g, z), 4);
                    let y = put(&mut g, db, B, "Runeclaw Bear", Hand);
                    assert_eq!(cost(&g, y), 1);
                }
                "Iona, Shield of Emeria" => {
                    assert!(casting(&g, A, spare));
                    next(&mut g);
                    let x = put(&mut g, db, B, "Runeclaw Bear", Hand);
                    assert!(!casting(&g, B, x));
                    let y = put(&mut g, db, B, black, Hand);
                    assert!(casting(&g, B, y));
                }
                "Realmwalker" => {
                    assert!(kw(&g, j, Changeling));
                    let x = put(&mut g, db, A, "Runeclaw Bear", Library);
                    assert!(casting(&g, A, x));
                    let y = put(&mut g, db, A, "Rumbling Baloth", Library);
                    assert!(!casting(&g, A, y));
                }
                _ => {
                    let (x, y) = match n {
                        "Engineered Plague" => (1, 1),
                        "Plague Engineer" => (2, 1),
                        "Shared Triumph" => (3, 3),
                        "Obelisk of Urd" => (4, 2),
                        _ => (3, 2),
                    };
                    assert_eq!(pt(&g, bear), (x, x));
                    assert_eq!(pt(&g, their), (y, y));
                    assert_eq!(pt(&g, foe), (4, 4));
                    if n == "Radiant Destiny" {
                        assert!(kw(&g, bear, Vigilance));
                    }
                }
            }
        }
        "Deviant Glee"
        | "Midnight Covenant"
        | "Oblivion Crown"
        | "Pursuit of Flight"
        | "Talons of Falkenrath" => {
            let (x, y, u, v, k) = match n {
                "Deviant Glee" => (2, 1, 0, 0, Some(Trample)),
                "Pursuit of Flight" => (2, 2, 0, 0, Some(Flying)),
                "Talons of Falkenrath" => (0, 0, 2, 0, None),
                _ => (0, 0, 1, 1, None),
            };
            let discard = if n == "Oblivion Crown" {
                Some(hand!("Forest"))
            } else {
                None
            };
            enchant!(bear);
            assert_eq!(pt(&g, bear), (2 + x, 2 + y));
            assert!(!has_act(&g, mine));
            activate(&mut g, bear, &[]);
            assert_eq!(pt(&g, bear), (2 + x + u, 2 + y + v));
            if let Some(d) = discard {
                moved(&g, d, Graveyard);
            }
            if let Some(ability) = k.clone() {
                assert!(kw(&g, bear, ability));
            }
            next(&mut g);
            assert_eq!(pt(&g, bear), (2 + x, 2 + y));
            if let Some(ability) = k {
                assert!(!kw(&g, bear, ability));
            }
        }
        "Footfall Crater" | "Forbidden Lore" | "Foul Presence" | "Hostile Realm"
        | "Malicious Intent" | "Racecourse Fury" | "Skygames" | "Verdant Field" => {
            let host = if matches!(n, "Foul Presence" | "Malicious Intent") {
                bear
            } else {
                land
            };
            enchant!(host);
            ready(&mut g, host);
            let target = if matches!(n, "Hostile Realm" | "Malicious Intent") {
                foe
            } else {
                mine
            };
            assert!(can_hit(&g, host, Object(target)));
            if n == "Foul Presence" {
                assert_eq!(pt(&g, bear), (1, 1));
            }
            activate(&mut g, host, &[Object(target)]);
            assert!(g.obj(host).tapped);
            match n {
                "Footfall Crater" => assert!(kw(&g, mine, Trample) && kw(&g, mine, Haste)),
                "Racecourse Fury" => assert!(kw(&g, mine, Haste)),
                "Skygames" => assert!(kw(&g, mine, Flying)),
                "Forbidden Lore" => assert_eq!(pt(&g, mine), (3, 2)),
                "Verdant Field" => assert_eq!(pt(&g, mine), (2, 2)),
                "Foul Presence" => {
                    moved(&g, mine, Graveyard);
                    return;
                }
                _ => assert!(!g.can_block(foe, bear)),
            }
            next(&mut g);
            assert!(
                !g.cant_block(foe)
                    && !kw(&g, mine, Flying)
                    && !kw(&g, mine, Haste)
                    && !kw(&g, mine, Trample)
            );
            assert_eq!(pt(&g, mine), (1, 1));
        }
        "Phantom Centaur" | "Phantom Flock" | "Phantom Wurm" | "Ugin's Conjurant" => {
            let total = if n == "Phantom Wurm" { 4 } else { 3 };
            if n == "Ugin's Conjurant" {
                xspell(&mut g, src, 3);
            } else {
                playme!();
            }
            let j = find(&g, A, n);
            assert_eq!(plus(&g, j), total);
            shock(&mut g, db, j);
            assert_eq!(
                plus(&g, j),
                if n == "Ugin's Conjurant" {
                    1
                } else {
                    total - 1
                }
            );
            assert_eq!(g.obj(j).damage, 0);
            shock(&mut g, db, j);
            if n == "Ugin's Conjurant" {
                moved(&g, j, Graveyard);
            } else {
                assert_eq!(plus(&g, j), total - 2);
                assert_eq!(g.obj(j).damage, 0);
            }
        }
        "Leafdrake Roost" | "Spawning Grounds" | "Tarmogoyf Nest" => {
            enchant!(land);
            ready(&mut g, land);
            activate(&mut g, land, &[]);
            assert!(g.obj(land).tapped);
            let t = tokens(&g, A);
            assert_eq!(t.len(), 1);
            let id = t[0];
            match n {
                "Leafdrake Roost" => {
                    assert!(kw(&g, id, Flying) && subtype(&g, id, "Drake"));
                    assert_eq!(pt(&g, id), (2, 2));
                }
                "Spawning Grounds" => {
                    assert!(kw(&g, id, Trample) && subtype(&g, id, "Beast"));
                    assert_eq!(pt(&g, id), (5, 5));
                }
                _ => {
                    assert_eq!(pt(&g, id), (2, 3));
                    put(&mut g, db, B, "Forest", Graveyard);
                    assert_eq!(pt(&g, id), (3, 4));
                }
            }
        }
        "Charging Tuskodon" | "Deathcoil Wurm" | "Lone Wolf" | "Pride of Lions" | "Spinebiter"
        | "Thorn Elemental" | "Wolf Pack" => {
            let j = playme!();
            turn_a(&mut g);
            let p = pt(&g, j).0;
            attack(&mut g, &[j], B);
            block(&mut g, his, j);
            if n == "Charging Tuskodon" {
                assert!(kw(&g, j, Trample));
                combat(&mut g);
                assert_eq!(g.player(B).life, 40 - 2 * (p - 1));
                moved(&g, his, Graveyard);
            } else {
                advance(&mut g, None, |t| {
                    matches!(t.pending(), Decision::PickOptions { .. }) || t.step == Step::Main2
                });
                let mut normal = g.clone();
                act(&mut normal, Action::yes(false));
                combat(&mut normal);
                assert_eq!((normal.player(B).life, normal.poison(B)), (40, 0));
                moved(&normal, his, Graveyard);
                act(&mut g, Action::yes(true));
                combat(&mut g);
                assert_eq!(g.obj(his).zone, Battlefield);
                assert_eq!(
                    (g.player(B).life, g.poison(B)),
                    if n == "Spinebiter" {
                        (40, p)
                    } else {
                        (40 - p, 0)
                    }
                );
            }
        }
        "Nahiri's Binding"
        | "Planar Disruption"
        | "Suppression Bonds"
        | "Compulsory Rest"
        | "Pillory of the Sleepless"
        | "Clawing Torment"
        | "Relic Bane" => {
            let k = match n {
                "Relic Bane" => mine,
                "Clawing Torment" => bear,
                _ => own!("Prodigal Pyromancer"),
            };
            turn_a(&mut g);
            assert!(swings(&g, k) && g.can_block(k, foe));
            let was = has_act(&g, k);
            enchant!(k);
            if n == "Clawing Torment" {
                assert_eq!(pt(&g, k), (1, 1));
                assert!(swings(&g, k) && g.cant_block(k));
            } else if n != "Relic Bane" {
                assert!(!swings(&g, k) && (g.cant_block(k) || !g.can_block(k, foe)));
            }
            match n {
                "Clawing Torment" | "Pillory of the Sleepless" | "Relic Bane" => {
                    turn_a(&mut g);
                    assert_eq!(g.player(A).life, if n == "Relic Bane" { 38 } else { 39 });
                }
                "Compulsory Rest" => {
                    activate(&mut g, k, &[]);
                    moved(&g, k, Graveyard);
                    assert_eq!(g.player(A).life, 42);
                }
                _ => assert!(was && !has_act(&g, k)),
            }
        }
        "In Too Deep" | "Sugar Coat" => {
            let k = own!("Wind Drake");
            let shock = hand!("Shock");
            if n == "Sugar Coat" {
                step(&mut g, A, Step::BeginCombat);
            }
            assert!(casting(&g, A, src));
            act(&mut g, Action::cast(src, vec![Object(k)]));
            assert_eq!(casting(&g, A, shock), n == "Sugar Coat");
            pass(&mut g);
            assert!(
                g.chars(k).is(CardType::Artifact)
                    && !g.chars(k).is(CardType::Creature)
                    && !kw(&g, k, Flying)
            );
            assert!(subtype(
                &g,
                k,
                if n == "Sugar Coat" { "Food" } else { "Clue" }
            ));
            activate(&mut g, k, &[]);
            moved(&g, k, Graveyard);
            assert_eq!(
                (g.player(A).life, g.player(A).hand.len()),
                if n == "Sugar Coat" { (43, 1) } else { (40, 2) }
            );
        }
        "Combat Research"
        | "Helm of the Ghastlord"
        | "Scourge of the Nobilis"
        | "Steel of the Godhead" => {
            let k = own!(match n {
                "Combat Research" => "Isamaru, Hound of Konda",
                "Helm of the Ghastlord" => "Wasp Lancer",
                "Scourge of the Nobilis" => "Boros Recruit",
                _ => "Azorius Guildmage",
            });
            turn_a(&mut g);
            let (p, t) = pt(&g, k);
            enchant!(k);
            let delta = if n == "Combat Research" { 1 } else { 2 };
            assert_eq!(pt(&g, k), (p + delta, t + delta));
            let old = g.player(A).hand.len();
            match n {
                "Combat Research" => {
                    assert!(g.card_view(k).keywords.iter().any(|v| matches!(v, Ward(_))))
                }
                "Helm of the Ghastlord" => {}
                "Scourge of the Nobilis" => {
                    activate(&mut g, k, &[]);
                    assert_eq!(pt(&g, k).0, p + 3);
                }
                _ => assert!(!g.can_block(drake, k)),
            }
            attack(&mut g, &[k], B);
            combat(&mut g);
            if n == "Combat Research" || n == "Helm of the Ghastlord" {
                assert_eq!(g.player(A).hand.len(), old + 1);
                assert_eq!(
                    g.player(B).hand.len(),
                    if n == "Combat Research" { 3 } else { 2 }
                );
            } else {
                assert!(kw(&g, k, Lifelink));
                assert_eq!(g.player(A).life, 40 + pt(&g, k).0);
            }
        }
        "Colossal Dreadmask" | "Kaldra Compleat" | "Red Mage's Rapier" | "Thief's Knife" => {
            let j = playme!();
            let k = tokens(&g, A)[0];
            assert_eq!(g.obj(j).attached_to, Some(k));
            assert!(subtype(
                &g,
                k,
                if matches!(n, "Colossal Dreadmask" | "Kaldra Compleat") {
                    "Germ"
                } else {
                    "Hero"
                }
            ));
            match n {
                "Colossal Dreadmask" => {
                    assert_eq!(pt(&g, k), (6, 6));
                    assert!(kw(&g, k, Trample));
                }
                "Kaldra Compleat" => {
                    assert_eq!(pt(&g, k), (5, 5));
                    assert!(kw(&g, j, Indestructible));
                    for v in [FirstStrike, Trample, Indestructible, Haste] {
                        assert!(kw(&g, k, v));
                    }
                    spell(&mut g, db, A, "Giant Growth", vec![Object(foe)]);
                    attack(&mut g, &[k], B);
                    block(&mut g, foe, k);
                    combat(&mut g);
                    moved(&g, foe, Exile);
                }
                "Red Mage's Rapier" => {
                    assert!(subtype(&g, k, "Wizard"));
                    spell(&mut g, db, A, "Shock", vec![Player(B)]);
                    assert_eq!(pt(&g, k), (3, 1));
                    next(&mut g);
                    assert_eq!(pt(&g, k), (1, 1));
                    turn_a(&mut g);
                }
                _ => {
                    assert!(subtype(&g, k, "Rogue"));
                    assert_eq!(pt(&g, k), (2, 2));
                    turn_a(&mut g);
                    attack(&mut g, &[k], B);
                    combat(&mut g);
                    assert_eq!(g.player(A).hand.len(), 2);
                }
            }
            mana(&mut g, db, A);
            activate(&mut g, j, &[Object(bear)]);
            assert_eq!(g.obj(j).attached_to, Some(bear));
        }
        "Bartel Runeaxe"
        | "Fiendslayer Paladin"
        | "Karplusan Strider"
        | "Shanna, Sisay's Legacy"
        | "Kopala, Warden of Waves" => {
            let k = put(&mut g, db, B, "Prodigal Pyromancer", Battlefield);
            let j = playme!();
            if matches!(n, "Fiendslayer Paladin" | "Shanna, Sisay\x27s Legacy") {
                next(&mut g);
                assert_eq!(g.pending().player(), Some(B));
            }
            match n {
                "Bartel Runeaxe" => {
                    assert!(kw(&g, j, Vigilance));
                    let aura = hand!("Pacifism");
                    assert!(can_hit(&g, aura, Object(bear)) && !can_hit(&g, aura, Object(j)));
                    let bolt = hand!("Shock");
                    assert!(can_hit(&g, bolt, Object(j)));
                }
                "Karplusan Strider" | "Fiendslayer Paladin" => {
                    let pal = n.starts_with("Fiend");
                    if pal {
                        assert!(kw(&g, j, FirstStrike) && kw(&g, j, Lifelink));
                    }
                    if !pal {
                        next(&mut g);
                    }
                    for (card, allowed) in
                        [("Doom Blade", false), ("Unsummon", pal), ("Shock", !pal)]
                    {
                        let t = put(&mut g, db, B, card, Hand);
                        assert!(
                            can_hit(&g, t, Object(bear)),
                            "{card} {seats} {:?}",
                            g.legal_actions_of_card(B, t)
                        );
                        assert_eq!(can_hit(&g, t, Object(j)), allowed);
                    }
                }
                "Shanna, Sisay's Legacy" => {
                    assert_eq!(pt(&g, j), (3, 3));
                    own!(blue);
                    assert_eq!(pt(&g, j), (4, 4));
                    assert!(
                        can_hit(&g, k, Object(bear)) && !can_hit(&g, k, Object(j)),
                        "{seats} {:?}",
                        g.legal_actions_of_card(B, k)
                    );
                }
                _ => {
                    next(&mut g);
                    let s = put(&mut g, db, B, "Shock", Hand);
                    for (id, tax) in [(bear, 0), (j, 2)] {
                        assert_eq!(
                            g.spell_cost(
                                B,
                                s,
                                &Choices {
                                    targets: vec![vec![Object(id)]],
                                    ..Default::default()
                                }
                            )
                            .mana_value(),
                            1 + tax
                        );
                        assert_eq!(ac(&g, B, k, 0, vec![Object(id)]), tax);
                    }
                }
            }
        }
        "Dryad Militant" | "Wheel of Sun and Moon" => {
            if n == "Dryad Militant" {
                playme!();
            } else {
                cast(&mut g, src, vec![Player(A)]);
            }
            let s = hand!("Divination");
            cast(&mut g, s, vec![]);
            spell(&mut g, db, A, "Shock", vec![Object(mine)]);
            let dest = if n == "Dryad Militant" {
                Exile
            } else {
                Library
            };
            let result = moved(&g, g.obj(s).moved_to.unwrap(), dest);
            if dest == Library {
                let k = moved(&g, mine, Library);
                assert!(
                    g.player(A).library[..3].contains(&k)
                        && g.player(A).library[..3].contains(&result)
                );
            } else {
                moved(&g, mine, Graveyard);
            }
        }
        "Tidal Barracuda" | "Voice of Victory" => {
            let j = playme!();
            let s = put(&mut g, db, B, "Shock", Hand);
            let t = hand!(white);
            step(&mut g, A, Step::BeginCombat);
            assert_eq!(casting(&g, A, t), n == "Tidal Barracuda");
            act(&mut g, Action::Pass);
            assert!(!casting(&g, B, s));
            if n == "Voice of Victory" {
                turn_a(&mut g);
                attack(&mut g, &[j], B);
                let ks = tokens(&g, A);
                assert_eq!(ks.len(), 2);
                assert!(ks
                    .iter()
                    .all(|&i| g.obj(i).tapped && subtype(&g, i, "Warrior") && pt(&g, i) == (1, 1)));
                combat(&mut g);
                assert_eq!(g.player(B).life, 38 - pt(&g, j).0);
                next(&mut g);
                assert!(tokens(&g, A).is_empty());
            } else {
                next(&mut g);
                advance(&mut g, None, |t| {
                    quiet(t) && t.pending().player() == Some(A)
                });
                assert!(casting(&g, A, t));
            }
        }
        "Assemble the Players"
        | "Augur of Autumn"
        | "Benjamin Sisko, Besieged"
        | "Captain Pike, Fullness of Time"
        | "Elsha of the Infinite"
        | "Elven Chorus"
        | "Errant and Giada"
        | "Falco Spara, Pactweaver"
        | "Future Sight"
        | "Garruk's Horde"
        | "Into the Pit"
        | "Johann, Apprentice Sorcerer"
        | "Korlessa, Scale Singer"
        | "Magus of the Future"
        | "Mikey & Don, Party Planners"
        | "Oracle of Mul Daya"
        | "Oura, the Imitator"
        | "Sigarda, Font of Blessings"
        | "Skill Borrower"
        | "Summoning Materia"
        | "The Lunar Whale"
        | "The Reality Chip"
        | "Vizier of the Menagerie"
        | "Zefram Cochrane, Warp Pioneer" => {
            let j = playme!();
            let no = top!("Rumbling Baloth");
            let reveal = matches!(
                n,
                "Benjamin Sisko, Besieged"
                    | "Future Sight"
                    | "Garruk's Horde"
                    | "Magus of the Future"
                    | "Oracle of Mul Daya"
                    | "Skill Borrower"
            );
            assert_eq!(g.may_look_at_top(A, A), n != "Oura, the Imitator");
            assert_eq!(g.may_look_at_top(A, B), reveal);
            let land_ok = matches!(
                n,
                "Augur of Autumn"
                    | "Benjamin Sisko, Besieged"
                    | "Captain Pike, Fullness of Time"
                    | "Future Sight"
                    | "Magus of the Future"
                    | "Oracle of Mul Daya"
                    | "Mikey & Don, Party Planners"
            );
            if land_ok {
                mana(&mut g, db, A);
                let l = top!("Plains");
                play(&mut g, l);
                moved(&g, l, Battlefield);
            }
            match n {
                "Captain Pike, Fullness of Time" | "Oracle of Mul Daya" => {
                    assert!(!casting(&g, A, no));
                    if n.starts_with("Captain") {
                        assert_eq!(pt(&g, j), (5, 5));
                        own!("Reliquary Tower");
                        assert_eq!(pt(&g, j), (6, 6));
                    } else {
                        let l = top!("Forest");
                        play(&mut g, l);
                        moved(&g, l, Battlefield);
                        let m = top!("Island");
                        assert!(!casting(&g, A, m));
                    }
                }
                "Assemble the Players"
                | "Johann, Apprentice Sorcerer"
                | "Zefram Cochrane, Warp Pioneer" => {
                    assert!(!casting(&g, A, no));
                    let card = match n {
                        "Assemble the Players" => "Wind Drake",
                        "Johann, Apprentice Sorcerer" => "Divination",
                        _ => "Exploration Broodship",
                    };
                    let k = top!(card);
                    play(&mut g, k);
                    if n.starts_with("Zefram") {
                        assert_eq!(counters(&g, find(&g, A, card), "CHARGE"), 2);
                    } else if n.starts_with("Johann") {
                        assert_eq!(g.player(A).hand.len(), 2);
                    } else {
                        find(&g, A, card);
                    }
                    let l = top!(card);
                    assert!(!casting(&g, A, l));
                }
                "Elsha of the Infinite" => {
                    assert!(!casting(&g, A, no));
                    step(&mut g, A, Step::BeginCombat);
                    let k = top!("Divination");
                    let p = pt(&g, j).0;
                    play(&mut g, k);
                    assert_eq!(g.player(A).hand.len(), 2);
                    assert_eq!(pt(&g, j).0, p + 1);
                }
                "Skill Borrower" => {
                    assert!(!has_act(&g, j));
                    let _ = top!("Jayemdae Tome");
                    turn_a(&mut g);
                    let _ = top!("Jayemdae Tome");
                    activate(&mut g, j, &[]);
                    assert_eq!(g.player(A).hand.len(), 2);
                    assert!(!has_act(&g, j));
                }
                "Errant and Giada"
                | "Oura, the Imitator"
                | "Sigarda, Font of Blessings"
                | "Korlessa, Scale Singer"
                | "Mikey & Don, Party Planners" => {
                    assert!(!casting(&g, A, no));
                    let card = match n {
                        "Errant and Giada" => {
                            assert!(kw(&g, j, Flash) && kw(&g, j, Flying));
                            "Wind Drake"
                        }
                        "Oura, the Imitator" => {
                            assert!(kw(&g, j, Flash) && kw(&g, j, Flying) && kw(&g, j, Lifelink));
                            step(&mut g, A, Step::BeginCombat);
                            "Cloud Sprite"
                        }
                        "Sigarda, Font of Blessings" => {
                            assert!(
                                kw(&g, j, Flying) && kw(&g, bear, Hexproof) && !kw(&g, j, Hexproof)
                            );
                            "Serra Angel"
                        }
                        "Korlessa, Scale Singer" => "Dragon Hatchling",
                        _ => {
                            assert!(g.card_view(j).keywords.iter().any(|v| matches!(v, Ward(_))));
                            "Giant Turtle"
                        }
                    };
                    let k = top!(card);
                    assert!(g.may_look_at_top(A, A));
                    play(&mut g, k);
                    let host = find(&g, A, card);
                    if n.starts_with("Mikey") {
                        assert_eq!(plus(&g, host), 1);
                    }
                    if n.starts_with("Sigarda") {
                        let y = top!(blue);
                        play(&mut g, y);
                    }
                    if n.starts_with("Errant") {
                        let y = top!("Ashcoat Bear");
                        play(&mut g, y);
                    }
                    if n.starts_with("Oura") {
                        let y = top!("Giant Growth");
                        assert!(casting(&g, A, y) && g.may_look_at_top(A, A));
                    }
                }
                "Into the Pit" | "Falco Spara, Pactweaver" => {
                    let y = top!(blue);
                    if n.starts_with("Falco") {
                        assert!(kw(&g, j, Flying) && kw(&g, j, Trample));
                        assert_eq!(counters(&g, j, "SHIELD"), 1);
                    }
                    let old = g.battlefield.len();
                    play(&mut g, y);
                    find(&g, A, blue);
                    if n.starts_with("Falco") {
                        assert_eq!(counters(&g, j, "SHIELD"), 0);
                        assert!(!casting(&g, A, no));
                    } else {
                        assert_eq!(g.battlefield.len(), old);
                        assert!(
                            g.obj(bear).zone != Battlefield
                                || g.obj(mine).zone != Battlefield
                                || g.obj(j).zone != Battlefield
                        );
                    }
                }
                "Summoning Materia" | "The Reality Chip" | "The Lunar Whale" => {
                    assert!(!casting(&g, A, no));
                    if n.starts_with("The Lunar") {
                        turn_a(&mut g);
                        activate(&mut g, j, &[]);
                        assert!(g.chars(j).is(CardType::Creature) && kw(&g, j, Flying));
                        attack(&mut g, &[j], B);
                        combat(&mut g);
                    } else {
                        activate(&mut g, j, &[Object(bear)]);
                        assert_eq!(g.obj(j).attached_to, Some(bear));
                        if n.starts_with("Summoning") {
                            assert!(kw(&g, bear, Vigilance) && pt(&g, bear) == (4, 4));
                            assert_eq!(g.mana_abilities_of(bear).len(), 1);
                        } else {
                            assert!(!g.chars(j).is(CardType::Creature));
                        }
                    }
                    let k = top!(blue);
                    play(&mut g, k);
                    find(&g, A, blue);
                    if !n.starts_with("Summoning") {
                        let m = top!("Island");
                        play(&mut g, m);
                        moved(&g, m, Battlefield);
                    }
                }
                _ => {
                    if n == "Augur of Autumn" {
                        assert!(!casting(&g, A, no));
                        own!("Hill Giant");
                    }
                    if n == "Elven Chorus" {
                        assert_eq!(g.mana_abilities_of(bear).len(), 1);
                        act(
                            &mut g,
                            Action::ActivateMana {
                                source: bear,
                                index: 0,
                                color: Some(Color::U),
                            },
                        );
                        assert!(g.obj(bear).tapped);
                    }
                    if n == "Garruk's Horde" {
                        assert!(kw(&g, j, Trample));
                    }
                    if n == "Vizier of the Menagerie" {
                        for i in g.battlefield.clone() {
                            if g.obj(i).controller == A && g.obj(i).card.name == "Forest" {
                                tap(&mut g, i);
                            }
                        }
                    }
                    if n == "Garruk\x27s Horde" {
                        setup(&mut g, db, "Forest", A, 4);
                    }
                    assert!(
                        casting(&g, A, no),
                        "top {:?} no {no:?}",
                        g.player(A).library.last()
                    );
                    play(&mut g, no);
                    find(&g, A, "Rumbling Baloth");
                    let y = top!("Divination");
                    if matches!(n, "Future Sight" | "Magus of the Future") {
                        play(&mut g, y);
                        assert_eq!(g.player(A).hand.len(), 2);
                    } else {
                        assert!(!casting(&g, A, y));
                    }
                }
            }
        }
        "Kess, Dissident Mage" | "Lier, Disciple of the Drowned" => {
            let j = playme!();
            let k = put(&mut g, db, A, "Divination", Graveyard);
            let s = g.player(A).graveyard[1];
            assert!(casting(&g, A, s));
            let a = g
                .legal_actions_of_card(A, k)
                .into_iter()
                .find(|v| matches!(v, Action::Cast { .. }))
                .unwrap();
            act(&mut g, a);
            if n.starts_with("Lier") {
                let cs = put(&mut g, db, B, "Counterspell", Hand);
                act(&mut g, Action::Pass);
                let st = g.obj(k).moved_to.unwrap();
                cast(&mut g, cs, vec![Object(st)]);
            } else {
                assert!(kw(&g, j, Flying));
                pass(&mut g);
            }
            assert_eq!(g.player(A).hand.len(), 2);
            moved(&g, g.obj(k).moved_to.unwrap(), Exile);
            assert_eq!(casting(&g, A, s), n.starts_with("Lier"));
        }
        "D-7 Battle Cruiser" | "Exploration Broodship" | "I.K.S. Negh'Var, Imperial Flagship" => {
            let j = playme!();
            assert!(!g.chars(j).is(CardType::Creature));
            if n.starts_with("I.K.S.") {
                let w = own!("Elvish Warrior");
                assert!(kw(&g, w, Vigilance) && !kw(&g, bear, Vigilance));
            }
            activate(&mut g, j, &[]);
            let x = counters(&g, j, "CHARGE");
            assert!(x == 1 || x == 2);
            let limit = if n.starts_with("I.K.S.") { 10 } else { 8 };
            charge(&mut g, j, limit - 1 - x);
            assert!(!g.chars(j).is(CardType::Creature));
            if n == "Exploration Broodship" {
                for _ in 0..2 {
                    let l = hand!("Forest");
                    play(&mut g, l);
                }
                assert!(!casting(&g, A, g.player(A).graveyard[0]));
            }
            charge(&mut g, j, 1);
            assert!(g.chars(j).is(CardType::Creature) && kw(&g, j, Flying));
            match n {
                "D-7 Battle Cruiser" => {
                    step(&mut g, A, Step::BeginCombat);
                    let k = tokens(&g, A)[0];
                    assert!(kw(&g, k, Haste) && pt(&g, k) == (2, 1) && subtype(&g, k, "Klingon"));
                    next(&mut g);
                    assert!(tokens(&g, A).is_empty());
                }
                "Exploration Broodship" => {
                    let old = g.battlefield.len();
                    let k = g.player(A).graveyard[0];
                    play(&mut g, k);
                    find(&g, A, black);
                    assert_eq!(g.battlefield.len(), old);
                    let y = put(&mut g, db, A, blue, Graveyard);
                    assert!(!casting(&g, A, y));
                }
                _ => assert!(kw(&g, j, Vigilance)),
            }
        }
        "Acolyte of Bahamut"
        | "Candlekeep Sage"
        | "Cloakwood Hermit"
        | "Feywild Visitor"
        | "Folk Hero"
        | "Inspiring Leader"
        | "Passionate Archaeologist"
        | "Street Urchin"
        | "Tavern Brawler" => {
            playme!();
            let leader = "Isamaru, Hound of Konda";
            let id = g.add_commander(A, db.get(leader).unwrap());
            g.refresh();
            play(&mut g, id);
            let j = find(&g, A, leader);
            assert!(g.is_commander(j));
            match n {
                "Acolyte of Bahamut" => {
                    let d = hand!("Shivan Dragon");
                    assert_eq!(cost(&g, d), 4);
                    play(&mut g, d);
                    let e = hand!("Shivan Dragon");
                    assert_eq!(cost(&g, e), 6);
                }
                "Candlekeep Sage" => {
                    assert_eq!(g.player(A).hand.len(), 1);
                    spell(&mut g, db, A, "Shock", vec![Object(j)]);
                    assert_eq!(g.player(A).hand.len(), 2);
                }
                "Cloakwood Hermit" => {
                    spell(&mut g, db, A, "Shock", vec![Object(bear)]);
                    step(&mut g, A, Step::End);
                    let ts = tokens(&g, A);
                    assert_eq!(ts.len(), 2);
                    assert!(ts.iter().all(|&i| subtype(&g, i, "Squirrel")
                        && pt(&g, i) == (1, 1)
                        && g.obj(i).tapped));
                }
                "Feywild Visitor" => {
                    attack(&mut g, &[bear, mine], B);
                    combat(&mut g);
                    let ts = tokens(&g, A);
                    assert_eq!(ts.len(), 1);
                    let i = ts[0];
                    assert!(
                        kw(&g, i, Flying)
                            && subtype(&g, i, "Faerie")
                            && subtype(&g, i, "Dragon")
                            && pt(&g, i) == (1, 1)
                    );
                }
                "Folk Hero" => {
                    mana(&mut g, db, A);
                    spell(&mut g, db, A, "Savannah Lions", vec![]);
                    assert_eq!(g.player(A).hand.len(), 0);
                    for _ in 0..2 {
                        spell(&mut g, db, A, "Alpine Watchdog", vec![]);
                        assert_eq!(g.player(A).hand.len(), 1);
                    }
                }
                "Inspiring Leader" => {
                    spell(&mut g, db, A, "Raise the Alarm", vec![]);
                    let ts = tokens(&g, A);
                    assert_eq!(ts.len(), 2);
                    assert!(ts.iter().all(|&i| pt(&g, i) == (3, 3)));
                    assert_eq!(pt(&g, bear), (2, 2));
                }
                "Passionate Archaeologist" | "Tavern Brawler" => {
                    if n.starts_with("Passionate") {
                        spell(&mut g, db, A, "Tavern Brawler", vec![]);
                    }
                    let k = top!("Wind Drake");
                    turn_a(&mut g);
                    let e = moved(&g, k, Exile);
                    assert_eq!(pt(&g, j), (5, 2));
                    assert!(casting(&g, A, e));
                    play(&mut g, e);
                    find(&g, A, "Wind Drake");
                    assert_eq!(
                        g.player(B).life,
                        if n.starts_with("Passionate") { 37 } else { 40 }
                    );
                    next(&mut g);
                    assert_eq!(pt(&g, j), (2, 2));
                }
                _ => {
                    activate(&mut g, j, &[Player(B)]);
                    assert_eq!(g.player(B).life, 39);
                    assert!(g.obj(mine).zone == Gone || g.obj(bear).zone == Gone);
                    assert_eq!(g.obj(j).zone, Battlefield);
                }
            }
        }
        "Allosaurus Rider"
        | "Force of Virtue"
        | "Rushwood Legate"
        | "Skyshroud Cutter"
        | "Zahid, Djinn of the Lamp"
        | "Lashknife" => {
            let mut extras = vec![];
            match n {
                "Allosaurus Rider" => {
                    extras.push(hand!("Runeclaw Bear"));
                    extras.push(hand!("Giant Growth"));
                }
                "Force of Virtue" => {
                    extras.push(hand!(white));
                    next(&mut g);
                    advance(&mut g, None, |t| {
                        quiet(t) && t.pending().player() == Some(A)
                    });
                }
                _ => {}
            }
            let a=g.legal_actions_of_card(A,src).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.alt.is_some()&&(n!="Lashknife"||choices.targets==vec![vec![Object(bear)]]))).expect("alternate cost");
            act(&mut g, a);
            pass(&mut g);
            let j = find(&g, A, n);
            for k in extras {
                moved(&g, k, Exile);
            }
            match n {
                "Allosaurus Rider" => {
                    assert_eq!(pt(&g, j), (16, 16));
                    let l = hand!("Forest");
                    play(&mut g, l);
                    assert_eq!(pt(&g, j), (17, 17));
                }
                "Force of Virtue" => {
                    assert!(kw(&g, j, Flash));
                    assert_eq!(pt(&g, bear), (3, 3));
                    assert_eq!(pt(&g, foe), (4, 4));
                }
                "Lashknife" => {
                    assert!(kw(&g, bear, FirstStrike) && (g.obj(bear).tapped || g.obj(mine).tapped))
                }
                "Skyshroud Cutter" => {
                    for p in 1..seats {
                        assert_eq!(g.player(PlayerId(p as _)).life, 45);
                    }
                }
                "Zahid, Djinn of the Lamp" => {
                    assert!(kw(&g, j, Flying) && g.obj(mine).tapped);
                }
                _ => {}
            }
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&k| g.obj(k).controller == A
                        && g.obj(k).tapped
                        && g.chars(k).is(CardType::Land))
                    .count(),
                if n.starts_with("Zahid") { 4 } else { 0 }
            );
        }
        "Conspiracy Unraveler" | "Darksteel Monolith" | "Vision, Spectral Synthezoid" => {
            let j = playme!();
            let card = if n == "Darksteel Monolith" {
                "Darksteel Colossus"
            } else {
                "Divination"
            };
            if n == "Conspiracy Unraveler" {
                let _ = put(&mut g, db, A, "Darksteel Colossus", Graveyard);
            }
            let k = hand!(card);
            let lands = |g: &Game| {
                g.battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).controller == A && g.obj(i).tapped)
                    .count()
            };
            let count = lands(&g);
            play_alt(&mut g, k);
            assert_eq!(lands(&g), count);
            if n == "Darksteel Monolith" {
                assert!(kw(&g, j, Indestructible));
                find(&g, A, card);
            } else {
                assert!(kw(&g, j, Flying));
                assert_eq!(g.player(A).hand.len(), 2);
            }
            if n.starts_with("Conspiracy") {
                assert!(g
                    .player(A)
                    .exile
                    .iter()
                    .any(|&i| g.obj(i).card.name == "Darksteel Colossus"));
            }
            let second = hand!(card);
            assert!(!g
                .legal_actions_of_card(A, second)
                .iter()
                .any(|a| matches!(a,Action::Cast{choices,..}if choices.alt.is_some())));
        }
        "Cunning Nightbonder" | "Thryx, the Sudden Storm" => {
            let j = playme!();
            assert!(kw(&g, j, Flash));
            let (card, goal) = if n.starts_with("Thryx") {
                assert!(kw(&g, j, Flying));
                ("Serra Angel", 4)
            } else {
                ("Ashcoat Bear", 1)
            };
            let k = hand!(card);
            assert_eq!(cost(&g, k), goal);
            act(&mut g, Action::cast(k, vec![]));
            let st = g.obj(k).moved_to.unwrap();
            act(&mut g, Action::Pass);
            spell(&mut g, db, B, "Counterspell", vec![Object(st)]);
            find(&g, A, card);
        }
        "Demonic Embrace" | "Scourge of Nel Toth" | "Worldheart Phoenix" => {
            let k = put(&mut g, db, A, n, Graveyard);
            if n == "Demonic Embrace" {
                let a=g.legal_actions_of_card(A,k).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.targets==vec![vec![Object(bear)]])).unwrap();
                act(&mut g, a);
                pass(&mut g);
                assert_eq!(g.player(A).life, 37);
                moved(&g, src, Graveyard);
                assert!(subtype(&g, bear, "Demon") && kw(&g, bear, Flying));
                assert_eq!(pt(&g, bear), (5, 3));
            } else {
                play(&mut g, k);
                let j = find(&g, A, n);
                assert!(kw(&g, j, Flying));
                if n.starts_with("Worldheart") {
                    assert_eq!(plus(&g, j), 2);
                } else {
                    moved(&g, mine, Graveyard);
                    moved(&g, bear, Graveyard);
                }
            }
        }
        "Flaring Flame-Kin" | "Fledgling Dragon" | "Treacherous Werewolf" | "Vigilant Sentry" => {
            let j = playme!();
            turn_a(&mut g);
            let (p, t) = pt(&g, j);
            if n.starts_with("Flaring") {
                spell(&mut g, db, A, "Flight", vec![Object(j)]);
                assert!(kw(&g, j, Trample));
            } else {
                assert_eq!(g.player(A).graveyard.len(), 2);
                for _ in 0..4 {
                    put(&mut g, db, A, black, Graveyard);
                }
                assert_eq!(pt(&g, j), (p, t));
                put(&mut g, db, A, black, Graveyard);
            }
            let delta = match n {
                "Fledgling Dragon" => 3,
                "Vigilant Sentry" => 1,
                _ => 2,
            };
            assert_eq!(pt(&g, j), (p + delta, t + delta));
            match n {
                "Vigilant Sentry" => {
                    attack(&mut g, &[bear], B);
                    activate(&mut g, j, &[Object(bear)]);
                    assert_eq!(pt(&g, bear), (5, 5));
                }
                "Treacherous Werewolf" => {
                    spell(&mut g, db, A, "Murder", vec![Object(j)]);
                    assert_eq!(g.player(A).life, 36);
                }
                _ => {
                    if n.starts_with("Fledgling") {
                        assert!(kw(&g, j, Flying));
                    }
                    activate(&mut g, j, &[]);
                    assert_eq!(pt(&g, j).0, p + delta + 1);
                }
            }
        }
        "Necrotic Ooze" | "Robaran Mercenaries" | "Trazyn the Infinite" => {
            let j = playme!();
            turn_a(&mut g);
            assert!(!has_act(&g, j));
            match n {
                "Necrotic Ooze" => {
                    put(&mut g, db, B, "Prodigal Pyromancer", Graveyard);
                }
                "Trazyn the Infinite" => {
                    assert!(kw(&g, j, Deathtouch));
                    put(&mut g, db, A, "Rod of Ruin", Graveyard);
                }
                _ => {
                    assert!(kw(&g, j, Vigilance));
                    own!("Kumano, Master Yamabushi");
                }
            }
            activate(&mut g, j, &[Player(B)]);
            assert_eq!(g.player(B).life, 39);
        }
        "Activated Sleeper" | "Auton Soldier" => {
            let lord = own!("Isamaru, Hound of Konda");
            let host = if n.starts_with("Activated") {
                step(&mut g, A, Step::BeginCombat);
                assert!(casting(&g, A, src));
                spell(&mut g, db, A, "Shock", vec![Object(lord)]);
                moved(&g, lord, Graveyard)
            } else {
                lord
            };
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, None, |t| {
                quiet(t) || !matches!(t.pending(), Decision::Priority { .. })
            });
            if matches!(g.pending(), Decision::PickOptions { .. }) {
                act(&mut g, Action::yes(true));
            }
            if let Decision::PickCards { options, .. } = g.pending() {
                assert!(options.contains(&host));
                if n.starts_with("Activated") {
                    assert_eq!(options.len(), 1);
                }
            }
            advance(&mut g, Some(Object(host)), quiet);
            let j = moved(&g, g.obj(src).moved_to.unwrap(), Battlefield);
            assert!(subtype(&g, j, "Dog") && pt(&g, j) == (2, 2));
            if n.starts_with("Activated") {
                assert!(subtype(&g, j, "Phyrexian"));
            } else {
                assert!(g.chars(j).is(CardType::Artifact) && kw(&g, j, Myriad));
                assert!(g.chars(j).types.supertypes.is_empty());
                turn_a(&mut g);
                attack(&mut g, &[j], B);
                assert_eq!(tokens(&g, A).len(), seats - 2);
                combat(&mut g);
                assert!(tokens(&g, A).is_empty());
            }
        }
        "Anhelo, the Painter" | "Djinn Illuminatus" => {
            let k = playme!();
            let s = hand!("Divination");
            if n.starts_with("Anhelo") {
                assert!(kw(&g, k, Deathtouch));
                let a=g.legal_actions_of_card(A,s).into_iter().find(|a|matches!(a,Action::Cast{choices,..}if !choices.optional_costs.is_empty()||choices.sacrifice.contains(&bear)||!choices.cost_picks.is_empty())).expect("no casualty");
                act(&mut g, a);
                pass(&mut g);
                moved(&g, bear, Graveyard);
                assert_eq!(g.player(A).hand.len(), 4);
                let y = hand!("Divination");
                own!("Rumbling Baloth");
                assert!(!g.legal_actions_of_card(A,y).iter().any(|a|matches!(a,Action::Cast{choices,..}if !choices.optional_costs.is_empty()||!choices.sacrifice.is_empty())));
            } else {
                assert!(kw(&g, k, Flying));
                mana(&mut g, db, A);
                act(
                    &mut g,
                    Action::Cast {
                        card: s,
                        choices: Choices {
                            times: 2,
                            ..Default::default()
                        },
                    },
                );
                pass(&mut g);
                assert_eq!(g.player(A).hand.len(), 6);
            }
        }
        "Flowering Lumberknot" | "Galvanic Alchemist" | "Stonewright" => {
            let j = if n.starts_with("Flowering") {
                let k = playme!();
                turn_a(&mut g);
                assert!(!swings(&g, k) && g.cant_block(k));
                k
            } else {
                bear
            };
            let s = if j != bear { hand!("Stonewright") } else { src };
            act(&mut g, Action::cast(s, vec![]));
            advance(&mut g, None, |t| {
                quiet(t) || !matches!(t.pending(), Decision::Priority { .. })
            });
            if matches!(g.pending(), Decision::PickOptions { .. }) {
                act(&mut g, Action::yes(true));
            }
            advance(&mut g, Some(Object(j)), quiet);
            let pair = g.paired_with(j).expect("unpaired");
            assert_eq!(g.paired_with(pair), Some(j));
            if j != bear {
                assert!(swings(&g, j) && !g.cant_block(j));
                spell(&mut g, db, A, "Shock", vec![Object(pair)]);
                assert!(!swings(&g, j));
            } else {
                for k in [j, pair] {
                    let p = pt(&g, k).0;
                    if n.starts_with("Galvanic") {
                        tap(&mut g, k);
                        activate(&mut g, k, &[]);
                        assert!(!g.obj(k).tapped);
                    } else {
                        activate(&mut g, k, &[]);
                        assert_eq!(pt(&g, k).0, p + 1);
                    }
                }
            }
        }
        "Spider-Punk" | "Uncivil Unrest" => {
            let j = playme!();
            let spider = n.starts_with("Spider");
            if spider {
                assert!(kw(&g, j, Haste) || plus(&g, j) == 1);
            }
            let k = hand!("Giant Spider");
            act(&mut g, Action::cast(k, vec![]));
            if spider {
                act(&mut g, Action::Pass);
                let st = g.obj(k).moved_to.unwrap();
                let s = put(&mut g, db, B, "Counterspell", Hand);
                act(&mut g, Action::cast(s, vec![Object(st)]));
            }
            advance(&mut g, None, |t| {
                quiet(t) || matches!(t.pending(), Decision::PickOptions { .. })
            });
            if !quiet(&g) {
                act(&mut g, Action::yes(true));
                pass(&mut g);
            }
            let s = find(&g, A, "Giant Spider");
            assert!(kw(&g, s, Haste) || plus(&g, s) == 1);
            if spider {
                spell(&mut g, db, A, "Fog", vec![]);
                attack(&mut g, &[bear], B);
                combat(&mut g);
                assert_eq!(g.player(B).life, 38);
            } else {
                set_counter(&mut g, bear, 1);
                attack(&mut g, &[bear, mine], B);
                combat(&mut g);
                assert_eq!(g.player(B).life, 33);
            }
        }
        _ => panic!("pending static scenario: {n}"),
    }
}
