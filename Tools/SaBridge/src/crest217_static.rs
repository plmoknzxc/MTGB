#![allow(unused)]
include!("aurora_spell_common.rs");
use mtg_engine::{card::CardType, decision::Opt, mana::Color};
use Keyword::*;
type Db = mtg_engine::CardDb;
fn step(g: &mut Game, p: PlayerId, s: Step) {
    advance(g, None, |t| {
        quiet(t) && t.is_turn_of(p) && t.pending().player() == Some(p) && t.step == s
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
    macro_rules! body {
        ($x:expr,$a:expr,$b:expr) => {
            assert_eq!(pt(&g, $x), ($a, $b))
        };
    }
    macro_rules! has {($x:expr,$($k:expr),+)=>{$(assert!(kw(&g,$x,$k),"{n} {:?}",$k);)+}}
    macro_rules! lacks {($x:expr,$($k:expr),+)=>{$(assert!(!kw(&g,$x,$k),"{n} {:?}",$k);)+}}
    macro_rules! putat {
        ($p:expr,$card:expr,$z:expr) => {
            put(&mut g, db, $p, $card, $z)
        };
    }
    macro_rules! gy {
        ($card:expr) => {
            putat!(A, $card, Graveyard)
        };
    }
    macro_rules! addfoe {
        ($card:expr) => {
            putat!(B, $card, Battlefield)
        };
    }
    macro_rules! enters {
        ($name:expr) => {{
            let c = hand!($name);
            cast(&mut g, c, vec![]);
            find(&g, A, $name)
        }};
    }
    macro_rules! shoot {
        ($x:expr) => {
            spell(&mut g, db, A, "Shock", vec![Object($x)])
        };
    }
    macro_rules! hit {
        ($x:expr) => {
            spell(&mut g, db, A, "Shock", vec![Player($x)])
        };
    }
    macro_rules! exile {
        ($x:expr) => {
            spell(&mut g, db, A, "Swords to Plowshares", vec![Object($x)])
        };
    }
    macro_rules! smash {
        ($x:expr) => {
            spell(&mut g, db, A, "Disenchant", vec![Object($x)])
        };
    }
    macro_rules! up {
        ($x:expr,$c:expr) => {
            set_counter(&mut g, $x, $c)
        };
    }
    macro_rules! leader {
        () => {{
            let nm = "Isamaru, Hound of Konda";
            let c = g.add_commander(A, db.get(nm).unwrap());
            g.refresh();
            play(&mut g, c);
            let id = find(&g, A, nm);
            assert!(g.is_commander(id));
            id
        }};
    }
    macro_rules! swing {
        ($x:expr) => {{
            attack(&mut g, &[$x], B);
            step(&mut g, A, Step::Main2)
        }};
    }
    macro_rules! enable {
        ($x:expr) => {
            std::sync::Arc::make_mut(&mut g.objects[$x.0 as usize]).controlled_since = 0;
        };
    }
    macro_rules! lifeof {
        ($x:expr) => {
            g.player($x).life
        };
    }
    macro_rules! can {
        ($c:expr) => {
            casting(&g, A, $c)
        };
    }
    macro_rules! target {
        ($o:expr,$x:expr) => {
            can_hit(&g, $o, Object($x))
        };
    }
    macro_rules! inplay {
        ($c:expr) => {
            g.battlefield.contains(&$c)
        };
    }
    macro_rules! copyas {
        ($x:expr) => {{
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Object($x)), quiet);
            let j = moved(&g, g.obj(src).moved_to.unwrap(), Battlefield);
            assert!(
                g.copied_permanent(j).is_some()
                    || g.chars(j).name == g.obj($x).card.name
                    || subtype(&g, j, "Bear"),
                "{} {:?} {:?}",
                g.chars(j).name,
                pt(&g, j),
                g.copied_permanent(j)
            );
            j
        }};
    }
    macro_rules! tok {
        ($type:expr) => {
            assert!(tokens(&g, A).into_iter().any(|x| subtype(&g, x, $type)))
        };
    }
    macro_rules! curse {
        () => {
            cast(&mut g, src, vec![Player(B)])
        };
    }
    macro_rules! acts {
        ($id:expr) => {
            g.legal_actions_of_card(A, $id).into_iter()
        };
    }
    macro_rules! due {
        ($id:expr) => {
            cost(&g, $id)
        };
    }
    macro_rules! size {
        ($id:expr) => {
            pt(&g, $id).0
        };
    }
    macro_rules! handsize {
        () => {
            g.player(A).hand.len()
        };
    }
    macro_rules! kick {()=>{{let a=acts!(src).find(|a|matches!(a,Action::Cast{choices,..}if choices.kicked)).unwrap();act(&mut g,a);pass(&mut g);find(&g,A,n)}}}
    macro_rules! gylen {
        ($p:expr) => {
            g.player($p).graveyard.len()
        };
    }
    macro_rules! at {
        ($x:expr,$z:expr) => {{
            let mut k = $x;
            while let Some(j) = g.obj(k).moved_to {
                k = j;
            }
            assert_eq!(g.obj(k).zone, $z);
            k
        }};
    }
    macro_rules! equipother {
        ($id:expr,$name:expr) => {{
            let c = own!($name);
            activate(&mut g, c, &[Object($id)]);
            c
        }};
    }
    macro_rules! threshold {
        () => {
            for _ in 0..5 {
                gy!("Forest");
            }
        };
    }
    macro_rules! grow {
        () => {{
            let j = playme!();
            enable!(j);
            let p = size!(j);
            assert!(!has_act(&g, j));
            threshold!();
            assert_eq!(size!(j), p + 1);
            j
        }};
    }
    macro_rules! naming {
        ($x:expr) => {{
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, None, |t| {
                !matches!(t.pending(), Decision::Priority { .. }) || quiet(t)
            });
            act(&mut g, Action::NameCard { name: $x.into() });
            pass(&mut g);
        }};
    }
    macro_rules! paired {
        () => {{
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, None, |t| {
                quiet(t) || !matches!(t.pending(), Decision::Priority { .. })
            });
            if matches!(g.pending(), Decision::PickOptions { .. }) {
                act(&mut g, Action::yes(true));
            }
            advance(&mut g, Some(Object(bear)), quiet);
            let j = find(&g, A, n);
            assert_eq!(g.paired_with(j), Some(bear));
            j
        }};
    }

    macro_rules! exert {
        ($focus:expr) => {{
            let j = playme!();
            enable!(j);
            tap(&mut g, bear);
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. })
            });
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(j, Player(B))],
                },
            );
            for _ in 0..20 {
                if quiet(&g) {
                    break;
                }
                let a = match g.pending() {
                    Decision::PickOptions { .. } => Action::yes(true),
                    Decision::PickTargets { options, .. } if options.contains(&$focus) => {
                        Action::PickTargets {
                            targets: vec![$focus],
                        }
                    }
                    Decision::PickCards { options, .. }
                        if options.iter().any(|&x| Object(x) == $focus) =>
                    {
                        Action::PickCards {
                            cards: options
                                .into_iter()
                                .filter(|&x| Object(x) == $focus)
                                .collect(),
                        }
                    }
                    _ => mtg_engine::scenario::default_answer(&g).unwrap().1,
                };
                act(&mut g, a);
            }
            j
        }};
    }
    macro_rules! limit {
        ($k:expr) => {{
            let c = own!("Wind Drake");
            enable!(c);
            playme!();
            advance(&mut g, None, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            let ids = g.attack_candidates();
            let df = g.attack_defenders(A);
            let a = [bear, mine, c].map(|x| (x, Player(B)));
            assert!(g.check_attackers(&ids, &df, &a[..$k]).is_ok());
            assert!(g.check_attackers(&ids, &df, &a[..$k + 1]).is_err());
        }};
    }
    macro_rules! job {
        () => {{
            let j = playme!();
            let t = g.obj(j).attached_to.unwrap();
            assert!(tokens(&g, A).contains(&t) && subtype(&g, t, "Hero"));
            t
        }};
    }
    macro_rules! foe_turn {
        () => {
            step(&mut g, B, Step::Main1)
        };
    }
    macro_rules! foehand {
        ($x:expr) => {
            putat!(B, $x, Hand)
        };
    }
    macro_rules! avail {
        ($x:expr) => {
            has_act(&g, $x)
        };
    }
    macro_rules! wait {
        () => {
            advance(&mut g, None, |t| {
                quiet(t) || !matches!(t.pending(), Decision::Priority { .. })
            })
        };
    }
    macro_rules! yesno {
        ($x:expr) => {{
            wait!();
            act(&mut g, Action::yes($x));
        }};
    }
    macro_rules! shockable {
        ($x:expr) => {{
            let sh = hand!("Shock");
            target!(sh, $x)
        }};
    }
    macro_rules! dies {
        ($x:expr) => {
            spell(&mut g, db, A, "Murder", vec![Object($x)])
        };
    }
    macro_rules! other {
        ($x:expr) => {{
            let o = putat!(B, $x, Hand);
            cast(&mut g, o, vec![]);
            find(&g, B, $x)
        }};
    }
    macro_rules! empty {
        () => {{
            g.players[0].library.clear();
            g.refresh();
        }};
    }
    macro_rules! crew {
        () => {{
            let j = playme!();
            let v = own!("Renegade Freighter");
            tap(&mut g, bear);
            tap(&mut g, mine);
            activate(&mut g, v, &[]);
            assert!(g.obj(j).tapped && g.chars(v).is(CardType::Creature));
        }};
    }
    macro_rules! cage {
        () => {{
            let c = gy!("Think Twice");
            assert!(can!(c));
            playme!();
            assert!(!can!(c));
            let j = g.player(A).graveyard[0];
            spell(&mut g, db, A, "Reanimate", vec![Object(j)]);
            assert!(g.player(A).graveyard.contains(&j));
        }};
    }
    macro_rules! incoming {
        ($x:expr,$p:expr) => {{
            let c = $x;
            playme!();
            foe_turn!();
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. })
            });
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(c, Player(A))],
                },
            );
            combat(&mut g);
            assert_eq!(lifeof!(A), $p);
        }};
    }
    macro_rules! draw2 {
        () => {
            spell(&mut g, db, A, "Divination", vec![])
        };
    }
    macro_rules! opt_attack {
        ($target:expr) => {{
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. })
            });
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(bear, Player(B))],
                },
            );
            for _ in 0..16 {
                if quiet(&g) {
                    break;
                };
                let a = match g.pending() {
                    Decision::PickOptions { .. } => Action::yes(true),
                    Decision::PickTargets { options, .. } if options.contains(&$target) => {
                        Action::PickTargets {
                            targets: vec![$target],
                        }
                    }
                    _ => mtg_engine::scenario::default_answer(&g).unwrap().1,
                };
                act(&mut g, a);
            }
        }};
    }

    macro_rules! send {
        ($name:expr) => {
            spell(&mut g, db, A, $name, vec![])
        };
    }
    macro_rules! gain {
        ($amount:expr) => {{
            playme!();
            enters!("Lone Missionary");
            assert_eq!(lifeof!(A), 40 + $amount);
        }};
    }
    macro_rules! boost {
        ($id:expr,$x:expr) => {{
            spell(&mut g, db, A, "Battlegrowth", vec![Object($id)]);
            assert_eq!(plus(&g, $id), $x);
        }};
    }
    macro_rules! alarm {
        ($n:expr) => {{
            playme!();
            send!("Raise the Alarm");
            assert_eq!(tokens(&g, A).len(), $n);
        }};
    }
    macro_rules! defend {
        ($id:expr) => {{
            let j = $id;
            hit!(A);
            assert_eq!(lifeof!(A), 40);
            assert_eq!(g.obj(j).damage, 2);
        }};
    }

    match n {
        "Abyssal Persecutor" => {
            playme!();
            life(&mut g, B, 1);
            hit!(B);
            assert!(lifeof!(B) < 1 && quiet(&g));
        }
        "Academy Manufactor" => {
            playme!();
            enters!("Thraben Inspector");
            tok!("Food");
            tok!("Treasure");
            tok!("Clue");
        }
        "Adrix and Nev, Twincasters"
        | "Anointed Procession"
        | "Doubling Season"
        | "Exalted Sunborn"
        | "Parallel Lives"
        | "Primal Vigor" => {
            alarm!(4);
        }
        "Alhammarret's Archive" | "Boon Reflection" | "Rhox Faithmender" => {
            gain!(8);
        }
        "Ali from Cairo" | "Fortune Thief" | "Sustaining Spirit" | "Worship" => {
            playme!();
            life(&mut g, A, 1);
            hit!(A);
            assert_eq!(lifeof!(A), 1);
        }
        "Alms Collector" => {
            playme!();
            foe_turn!();
            let (a, b) = (handsize!(), g.player(B).hand.len());
            spell(&mut g, db, B, "Divination", vec![]);
            assert_eq!((handsize!(), g.player(B).hand.len()), (a + 1, b + 1));
        }
        "Anavolver" | "Cetavolver" | "Degavolver" | "Necravolver" | "Rakavolver" => {
            let j = kick!();
            assert!(plus(&g, j) > 0);
        }
        "Anep, Vizier of Hazoret" => {
            let l = g.player(A).library.len();
            exert!(Object(foe));
            assert_eq!(g.player(A).library.len() + 2, l);
        }
        "Angel of Jubilation" => {
            playme!();
            body!(bear, 3, 3);
            body!(mine, 2, 2);
            let j = own!(black);
            body!(j, 2, 2);
        }
        "Angel of Vitality" | "Honor Troll" | "Leyline of Hope" => {
            gain!(5);
        }
        "Animal Friend" => {
            enchant!(bear);
            swing!(bear);
            tok!("Squirrel");
        }
        "Anya, Merciless Angel" => {
            let j = playme!();
            let p = size!(j);
            life(&mut g, B, 5);
            assert_eq!(size!(j), p + 3);
            has!(j, Indestructible);
        }
        "Archangel of Tithes" => {
            playme!();
            foe_turn!();
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. })
            });
            assert_eq!(g.attack_tax(foe, Player(A)).mana_value(), 1);
        }
        "Archelos, Lagoon Mystic" => {
            let j = playme!();
            tap(&mut g, j);
            let c = enters!(red);
            assert!(g.obj(c).tapped);
        }
        "Aura Flux" => {
            own!("Curiosity");
            playme!();
            turn_a(&mut g);
            assert!(!g
                .battlefield
                .iter()
                .any(|&x| g.obj(x).card.name == "Curiosity"));
        }
        "Bard, King of Dale" => {
            playme!();
            draw2!();
            assert_eq!(handsize!(), 4);
        }
        "Bilbo, Fellow Conspirator" => {
            playme!();
            enters!("Gilded Goose");
            tok!("Food");
            tok!("Treasure");
        }
        "Bio-Asset Allocator" => {
            playme!();
            swing!(mine);
            assert_eq!(lifeof!(B), 38);
            assert_eq!(lifeof!(A), 41);
        }
        "Bitter Feud" => {
            playme!();
            hit!(B);
            assert_eq!(lifeof!(B), 36);
        }
        "Bitterblade Warrior" => {
            let j = exert!(Object(foe));
            body!(j, 3, 2);
            has!(j, Deathtouch);
        }
        "Blightbeetle" => {
            playme!();
            mana(&mut g, db, A);
            boost!(foe, 0);
            boost!(bear, 1);
        }
        "Bloodletter of Aclazotz" => {
            playme!();
            hit!(B);
            assert_eq!(lifeof!(B), 36);
        }
        "Bloodspatter Vampire" => {
            playme!();
            foe_turn!();
            other!("Thraben Inspector");
            assert!(tokens(&g, B).into_iter().any(|x| subtype(&g, x, "Blood")));
        }
        "Bludgeon Brawl" => {
            let j = own!("Sol Ring");
            playme!();
            assert!(subtype(&g, j, "Equipment"));
        }
        "Branching Evolution"
        | "Corpsejack Menace"
        | "Hardened Scales"
        | "Lae'zel, Vlaakith's Champion"
        | "Loading Zone"
        | "Pir, Imaginative Rascal"
        | "Winding Constrictor" => {
            playme!();
            boost!(bear, 2);
        }
        "Bruvac the Grandiloquent" => {
            playme!();
            let k = gylen!(B);
            spell(&mut g, db, A, "Tome Scour", vec![Player(B)]);
            assert_eq!(gylen!(B), k + 10);
        }
        "Chains of Mephistopheles" => {
            playme!();
            draw2!();
            assert_eq!(handsize!(), 0);
        }
        "Clergy of the Holy Nimbus" => {
            let j = playme!();
            assert!(!has_act(&g, j) && !g.obj(j).tapped);
            dies!(j);
            assert!(inplay!(j) && g.obj(j).tapped);
            foe_turn!();
            let cancel = g
                .legal_actions_of_card(B, j)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            act(&mut g, cancel);
            pass(&mut g);
            spell(&mut g, db, B, "Murder", vec![Object(j)]);
            at!(j, Graveyard);
        }
        "Clockwork Droid" => {
            let j = exert!(Object(foe));
            assert!(!g.can_block(foe, j));
        }
        "Colossal Clone Master"
        | "Sakashima of a Thousand Faces"
        | "Sakashima the Impostor"
        | "Spark Double"
        | "Vesuvan Doppelganger"
        | "Vesuvan Shapeshifter"
        | "Wall of Stolen Identity" => {
            let j = copyas!(bear);
            assert!(subtype(&g, j, "Bear"));
        }
        "Damping Sphere" => {
            playme!();
            let j = hand!("Memnite");
            assert_eq!(due!(j), 1);
        }
        "Darksteel Angel" | "Phyrexian Unlife" | "Platinum Angel" => {
            playme!();
            life(&mut g, A, 1);
            hit!(A);
            assert!(lifeof!(A) < 1 && quiet(&g));
        }
        "Dementia Sliver" => {
            let j = own!("Metallic Sliver");
            enable!(j);
            playme!();
            assert!(avail!(j));
        }
        "Descendant of Kiyomaro" => {
            let j = playme!();
            let p = size!(j);
            for _ in 0..4 {
                hand!(red);
            }
            assert_eq!(size!(j), p + 1);
        }
        "Divine Visitation" => {
            alarm!(2);
            tok!("Angel");
            for x in tokens(&g, A) {
                body!(x, 4, 4);
                has!(x, Flying, Vigilance);
            }
        }
        "Donatello, the Brains" => {
            alarm!(3);
            tok!("Mutagen");
        }
        "Dr. Joseph M'Benga" => {
            playme!();
            up!(bear, 1);
            has!(bear, Hexproof);
            lacks!(mine, Hexproof);
        }
        "Draconic Visitor" => {
            playme!();
            enters!("Thraben Inspector");
            tok!("Dragon");
        }
        "Draugr Necromancer" => {
            playme!();
            dies!(foe);
            at!(foe, Exile);
        }
        "Elenda, Saint of Dusk" => {
            let theirs = put(&mut g, db, B, n, Battlefield);
            g.refresh();
            let j = playme!();
            for (kind, allowed) in [("Instant", false), ("Sorcery", true)] {
                let name = format!("Elenda probe {kind}");
                db.add_custom_card(&format!("Name:{name}\nManaCost:0\nTypes:{kind}\nA:SP$ ChangeZone | Origin$ Battlefield | Destination$ Hand | ValidTgts$ Creature"));
                let spell = put(&mut g, db, A, &name, Hand);
                g.refresh();
                for (target, expected) in [(j, true), (theirs, allowed)] {
                    let shown = g.legal_actions_of_card(A,spell).iter().any(|a| matches!(a, Action::Cast{choices,..} if choices.targets == vec![vec![Object(target)]]));
                    assert_eq!(
                        shown, expected,
                        "{kind} should target {target:?}: {expected}"
                    );
                    assert_eq!(
                        g.clone()
                            .submit(A, Action::cast(spell, vec![Object(target)]))
                            .is_ok(),
                        expected
                    );
                }
            }
            life(&mut g, A, 25);
            has!(j, Menace);
            body!(j, 5, 5);
        }
        "Elesh Norn, Mother of Machines" => {
            playme!();
            enters!("Lone Missionary");
            assert_eq!(lifeof!(A), 48);
        }
        "Eligeth, Crossroads Augur" => {
            playme!();
            send!("Opt");
            assert_eq!(handsize!(), 2);
        }
        "Embermaw Hellion" | "Sulfuric Vapors" => {
            playme!();
            hit!(B);
            assert_eq!(lifeof!(B), 37);
        }
        "Empyrial Archangel" | "Palisade Giant" => {
            let j = playme!();
            defend!(j);
        }
        "Fated Firepower" => {
            xspell(&mut g, src, 2);
            own!("Mountain");
            hit!(B);
            assert_eq!(lifeof!(B), 36);
        }
        "Flitwing, Lyev Detective" => {
            playme!();
            let c = hand!("Raise the Alarm");
            act(&mut g, Action::cast(c, vec![]));
            yes(&mut g);
            tok!("Clue");
        }
        "Forbidden Crypt" => {
            playme!();
            let y = gylen!(A);
            draw2!();
            assert_eq!(gylen!(A) + 2, y);
        }
        "Gandalf of the Secret Fire" => {
            playme!();
            foe_turn!();
            advance(&mut g, None, |t| {
                quiet(t) && t.pending().player() == Some(A)
            });
            let j = hand!("Shock");
            cast(&mut g, j, vec![Player(B)]);
            at!(j, Exile);
        }
        "Glory-Bound Initiate" => {
            let j = exert!(Object(foe));
            body!(j, 4, 4);
            has!(j, Lifelink);
        }
        "Glorybringer" => {
            exert!(Object(foe));
            at!(foe, Graveyard);
        }
        "Goblin Goon" => {
            let j = playme!();
            enable!(j);
            step(&mut g, A, Step::BeginCombat);
            assert!(!swings(&g, j));
            if seats == 4 {
                assert!(g.can_attack(j, Player(PlayerId(2))));
            }
        }
        "Mogg Toady" | "Monstrous Hound" => {
            let j = playme!();
            enable!(j);
            step(&mut g, A, Step::BeginCombat);
            assert!(!swings(&g, j));
        }
        "Guardian Beast" => {
            let j = own!("Sol Ring");
            playme!();
            smash!(j);
            assert!(inplay!(j));
        }
        "Halving Season" => {
            playme!();
            foe_turn!();
            spell(&mut g, db, B, "Raise the Alarm", vec![]);
            assert_eq!(tokens(&g, B).len(), 1);
        }
        "Hankyu" | "Shuriken" | "Sorcerer's Wand" | "Swashbuckler's Whip" => {
            equip!(bear);
            assert!(avail!(bear));
        }
        "Heliod's Punishment" => {
            enchant!(drake);
            lacks!(drake, Flying);
        }
        "Hold for Ransom" => {
            enchant!(bear);
            assert!(avail!(bear));
            assert!(!swings(&g, bear));
        }
        "Ixidron" => {
            playme!();
            body!(foe, 2, 2);
            lacks!(drake, Flying);
        }
        "Khenra Scrapper" => {
            let j = exert!(Object(foe));
            body!(j, 4, 3);
        }
        "Kruphix, God of Horizons" => {
            let j = playme!();
            assert!(!g.chars(j).is(CardType::Creature));
        }
        "Leonardo, Sewer Samurai" => {
            let c = gy!("Memnite");
            playme!();
            assert!(can!(c));
        }
        "Lt. Cmdr. Geordi La Forge" | "Optimization Annex" => {
            playme!();
            let c = own!("Coretapper");
            enable!(c);
            activate(&mut g, c, &[Object(mine)]);
            assert_eq!(counters(&g, mine, "CHARGE"), 2);
        }
        "Luxior, Giada's Gift" => {
            equip!(bear);
            up!(bear, 2);
            body!(bear, 6, 6);
        }
        "Lydari Elephant" => {
            let j = playme!();
            let (p, t) = pt(&g, j);
            assert!((3..=7).contains(&p) && (3..=7).contains(&t));
        }
        "Master Chef" => {
            playme!();
            leader!();
            let j = enters!(red);
            assert_eq!(plus(&g, j), 1);
        }
        "Mauhúr, Uruk-hai Captain" => {
            playme!();
            let j = own!(red);
            boost!(j, 2);
        }
        "Melira, Sylvok Outcast" => {
            playme!();
            spell(&mut g, db, A, "Scar", vec![Object(bear)]);
            body!(bear, 2, 2);
        }
        "Mistform Sliver" => {
            let j = own!("Metallic Sliver");
            playme!();
            assert!(avail!(j));
        }
        "Mm'menon, the Right Hand" => {
            let j = top!("Memnite");
            playme!();
            assert!(can!(j));
        }
        "Molten Sentry" => {
            let j = playme!();
            assert!(matches!(pt(&g, j), (5, 2) | (2, 5)));
        }
        "Mowu, Loyal Companion" => {
            let j = playme!();
            boost!(j, 2);
        }
        "Nadu, Winged Wisdom" => {
            playme!();
            let a = g.player(A).library.len();
            spell(&mut g, db, A, "Giant Growth", vec![Object(bear)]);
            assert!(g.player(A).library.len() < a);
        }
        "Pariah" => {
            enchant!(foe);
            defend!(foe);
        }
        "Pariah's Shield" => {
            equip!(bear);
            hit!(A);
            assert_eq!(lifeof!(A), 40);
            at!(bear, Graveyard);
        }
        "Plague Drone" | "Tainted Remedy" => {
            playme!();
            foe_turn!();
            other!("Lone Missionary");
            assert_eq!(lifeof!(B), 36);
        }
        "Queen Allenal of Ruadach" => {
            let j = playme!();
            body!(j, 3, 3);
            send!("Raise the Alarm");
            assert_eq!(tokens(&g, A).len(), 3);
        }
        "Rain of Gore" => {
            gain!(-4);
        }
        "Rhonas's Stalwart" => {
            let j = exert!(Object(foe));
            body!(j, 3, 3);
        }
        "Shameless Charlatan" => {
            playme!();
            let j = leader!();
            assert!(avail!(j));
        }
        "Shared Fate" => {
            playme!();
            let l = g.player(B).library.len();
            draw2!();
            assert!(g.player(B).library.len() < l);
            assert_eq!(handsize!(), 0);
        }
        "Sorcerous Spyglass" => {
            foehand!("Prodigal Sorcerer");
            act(&mut g, Action::cast(src, vec![]));
            wait!();
            if seats > 2 {
                act(&mut g, Action::PickOptions { picks: vec![0] });
                wait!();
            }
            act(
                &mut g,
                Action::NameCard {
                    name: "Prodigal Sorcerer".into(),
                },
            );
            pass(&mut g);
            let j = own!("Prodigal Sorcerer");
            enable!(j);
            assert!(!avail!(j));
        }
        "Soulless Jailer" => {
            playme!();
            let j = g.player(A).graveyard[0];
            spell(&mut g, db, A, "Reanimate", vec![Object(j)]);
            at!(j, Graveyard);
        }
        "Stormforged Armor" => {
            g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(
                mtgb_sa::catalog_db(&[]),
            )));
            equip!(bear);
            attack(&mut g, &[bear], B);
            find(&g, A, "Ball Lightning");
        }
        "Stranglehold" => {
            playme!();
            foe_turn!();
            let a = g.player(B).hand.len();
            spell(&mut g, db, B, "Demonic Tutor", vec![]);
            assert_eq!(g.player(B).hand.len(), a);
        }
        "Stridehangar Automaton" => {
            playme!();
            enters!("Thraben Inspector");
            tok!("Thopter");
        }
        "Syr Joshua and Syr Saxon" => {
            playme!();
            let j = own!(n);
            pass(&mut g);
            assert!(inplay!(j));
            assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).card.name == n)
                    .count(),
                2
            );
        }
        "The Dominion Bracelet" | "Trickster's Talisman" => {
            equip!(bear);
            body!(bear, 3, 3);
        }
        "The Sword of Kahless" => {
            equip!(bear);
            body!(bear, 4, 4);
        }
        "Thief of Blood" => {
            up!(bear, 3);
            let j = playme!();
            assert_eq!(plus(&g, bear), 0);
            assert_eq!(plus(&g, j), 3);
        }
        "Thunderous Velocipede" => {
            playme!();
            let j = enters!(red);
            assert_eq!(plus(&g, j), 1);
        }
        "Trinisphere" => {
            playme!();
            let j = hand!("Memnite");
            assert_eq!(due!(j), 3);
        }
        "Ugin's Nexus" => {
            playme!();
            spell(&mut g, db, A, "Time Warp", vec![Player(A)]);
            next(&mut g);
            assert!(g.is_turn_of(B));
        }
        "Vedalken Squirrel-Whacker" => {
            let j = playme!();
            let (p, t) = pt(&g, j);
            assert!((1..=6).contains(&p) && (1..=6).contains(&t));
        }
        "Vizier of Remedies" => {
            playme!();
            spell(&mut g, db, A, "Scar", vec![Object(bear)]);
            body!(bear, 2, 2);
        }
        "Ward of Bones" => {
            let j = foehand!(red);
            addfoe!(red);
            playme!();
            foe_turn!();
            assert!(!casting(&g, B, j));
        }
        "Weathered Runestone" => {
            playme!();
            let j = g.player(A).graveyard[0];
            spell(&mut g, db, A, "Reanimate", vec![Object(j)]);
            at!(j, Graveyard);
        }
        "Xorn" => {
            playme!();
            hand!("Forest");
            let j = hand!("Big Score");
            play(&mut g, j);
            assert_eq!(tokens(&g, A).len(), 3);
        }
        "Zurgo, Thunder's Decree" => {
            let j = playme!();
            enable!(j);
            swing!(j);
            assert_eq!(tokens(&g, A).len(), 2);
            next(&mut g);
            assert_eq!(tokens(&g, A).len(), 2);
        }
        "Arachne, Psionic Weaver" => {
            let s = hand!("Shock");
            let x = hand!("Memnite");
            tap(&mut g, bear);
            play_alt(&mut g, src);
            at!(bear, Hand);
            assert!(inplay!(find(&g, A, n)));
        }
        "Ashling's Prerogative" => {
            playme!();
            let j = enters!(red);
            let k = enters!("Llanowar Elves");
            assert_ne!(kw(&g, j, Haste), kw(&g, k, Haste));
        }
        "Averna, the Chaos Bloom" => {
            playme!();
            top!("Memnite");
            let c = top!("Forest");
            let a = hand!("Bloodbraid Elf");
            act(&mut g, Action::cast(a, vec![]));
            yesno!(true);
            wait!();
            let ex = at!(c, Exile);
            act(&mut g, Action::PickCards { cards: vec![ex] });
            pass(&mut g);
            let land = at!(c, Battlefield);
            assert!(g.obj(land).tapped);
        }
        "Battletide Alchemist" => {
            playme!();
            let a = hand!("Shock");
            act(&mut g, Action::cast(a, vec![Player(A)]));
            yes(&mut g);
            assert_eq!(lifeof!(A), 39);
        }
        "Bigger on the Inside" => {
            enchant!(mine);
            assert!(avail!(mine));
        }
        "Breathstealer's Crypt" => {
            playme!();
            let c = top!("Memnite");
            draw2!();
            assert!(
                g.player(A)
                    .graveyard
                    .iter()
                    .any(|&x| g.obj(x).card.name == "Memnite")
                    || lifeof!(A) < 40
            );
        }
        "Clash of Realities" => {
            playme!();
            own!("Will-o'-the-Wisp");
            let c = hand!("Memnite");
            act(&mut g, Action::cast(c, vec![]));
            yes(&mut g);
            assert!(g
                .battlefield
                .iter()
                .all(|&i| g.obj(i).card.name != "Will-o'-the-Wisp"));
        }
        "Cosmos Charger" => {
            let c = hand!("Behold the Multiverse");
            playme!();
            foe_turn!();
            advance(&mut g, None, |t| {
                quiet(t) && t.pending().player() == Some(A)
            });
            assert!(acts!(c).next().is_some());
        }
        "Deification" => {
            let j = enters!("Jace Beleren");
            own!("Plains");
            choose(&mut g, src, "Jace");
            has!(j, Hexproof);
        }
        "Dragon's Disciple" | "Scaleguard Sentinels" => {
            own!("Shivan Dragon");
            let j = playme!();
            assert_eq!(plus(&g, j), 1);
        }
        "Esix, Fractal Bloom" => {
            playme!();
            let a = hand!("Raise the Alarm");
            act(&mut g, Action::cast(a, vec![]));
            yesno!(true);
            advance(&mut g, Some(Object(bear)), quiet);
            tok!("Bear");
        }
        "Frankenstein's Monster" => {
            xspell(&mut g, src, 1);
            let j = find(&g, A, n);
            assert!(size!(j) > 0);
            assert_eq!(gylen!(A), 1);
        }
        "Harsh Judgment" => {
            act(&mut g, Action::cast(src, vec![]));
            wait!();
            let Decision::PickOptions { options, .. } = g.pending() else {
                panic!()
            };
            act(
                &mut g,
                Action::PickOptions {
                    picks: vec![options
                        .iter()
                        .position(|o| matches!(o, Opt::Color(Color::R)))
                        .unwrap()],
                },
            );
            pass(&mut g);
            foe_turn!();
            spell(&mut g, db, B, "Shock", vec![Player(A)]);
            assert_eq!((lifeof!(A), lifeof!(B)), (40, 38));
        }
        "Hierophant Bio-Titan" => {
            let j = playme!();
            enable!(j);
            attack(&mut g, &[j], B);
            assert!(!g.can_block(his, j));
            assert!(g.can_block(foe, j));
        }
        "Horizon Stone" | "Ozai, the Phoenix King" => {
            playme!();
            let j = own!("Forest");
            let a = g
                .legal_mana_actions(A, &|id| id == j)
                .into_iter()
                .next()
                .unwrap();
            act(&mut g, a);
            step(&mut g, A, Step::BeginCombat);
            assert_eq!(g.player(A).pool.total(), 1);
        }
        "Hundred-Battle Veteran" => {
            let j = gy!(n);
            assert!(can!(j));
            play(&mut g, j);
            let k = find(&g, A, n);
            assert_eq!(counters(&g, k, "FINALITY"), 1);
        }
        "Hydradoodle" => {
            xspell(&mut g, src, 1);
            let j = find(&g, A, n);
            assert!((1..=6).contains(&plus(&g, j)));
        }
        "Illusionary Terrain" | "Naked Singularity" | "Reality Twist" | "Ritual of Subdual" => {
            let j = playme!();
            turn_a(&mut g);
            assert!(!inplay!(j) || counters(&g, j, "AGE") == 1);
        }
        "Infernal Darkness" | "Mana Reflection" | "Nyxbloom Ancient" | "Pulse of Llanowar" => {
            playme!();
            let j = own!("Forest");
            let v = g.legal_mana_actions(A, &|id| id == j);
            if n == "Pulse of Llanowar" {
                assert!(v.len() > 1)
            }
            act(&mut g, v[0].clone());
            pass(&mut g);
            let pool = &g.player(A).pool;
            match n {
                "Mana Reflection" => assert_eq!(pool.total(), 2),
                "Nyxbloom Ancient" => assert_eq!(pool.total(), 3),
                "Infernal Darkness" => assert_eq!(pool.count(2), 1),
                _ => assert_eq!(pool.total(), 1),
            }
        }
        "Land Equilibrium" => {
            let j = foehand!("Island");
            playme!();
            foe_turn!();
            let a = gylen!(B);
            let mut fewer = g.clone();
            put(&mut fewer, db, A, "Forest", Battlefield);
            play(&mut fewer, j);
            assert_eq!(fewer.player(B).graveyard.len(), a);
            play(&mut g, j);
            assert_eq!(gylen!(B), a + 1);
        }
        "Lilah, Undefeated Slickshot" => {
            let j = playme!();
            let c = hand!("Lightning Helix");
            cast(&mut g, c, vec![Player(B)]);
            at!(c, Exile);
            assert!(size!(j) > 2);
        }
        "Martyrs of Korlis" => {
            let j = playme!();
            let k = own!("Walking Ballista");
            up!(k, 2);
            activate(&mut g, k, &[Player(A)]);
            assert_eq!(lifeof!(A), 40);
            assert_eq!(g.obj(j).damage, 1);
        }
        "Mesmeric Sliver" => {
            let j = hand!("Metallic Sliver");
            playme!();
            act(&mut g, Action::cast(j, vec![]));
            wait!();
            assert!(!quiet(&g));
        }
        "Mirror Shield" => {
            equip!(bear);
            body!(bear, 2, 4);
            has!(bear, Hexproof);
        }
        "Mirrormind Crown" => {
            equip!(bear);
            let a = hand!("Raise the Alarm");
            act(&mut g, Action::cast(a, vec![]));
            yes(&mut g);
            tok!("Bear");
        }
        "Multiclass Baldric" => {
            own!("Mother of Runes");
            equip!(bear);
            has!(bear, Lifelink);
        }
        "Nameless Race" => {
            addfoe!("Serra Angel");
            act(&mut g, Action::cast(src, vec![]));
            wait!();
            assert!(!quiet(&g));
        }
        "Nettlevine Blight" => {
            enchant!(bear);
            step(&mut g, A, Step::End);
            at!(bear, Graveyard);
        }
        "Noble Heritage" => {
            playme!();
            let c = g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            g.refresh();
            act(&mut g, Action::cast(c, vec![]));
            yes(&mut g);
            let j = find(&g, A, "Isamaru, Hound of Konda");
            assert!(plus(&g, j) == 2 || plus(&g, bear) == 2 || plus(&g, mine) == 2);
        }
        "Noctis, Prince of Lucis" => {
            let j = gy!("Memnite");
            playme!();
            assert!(can!(j));
            play(&mut g, j);
            assert_eq!(lifeof!(A), 37);
        }
        "Null Chamber" => {
            let c = hand!("Shock");
            let d = hand!("Wind Drake");
            act(&mut g, Action::cast(src, vec![]));
            wait!();
            for _ in 0..2 {
                if matches!(g.pending(), Decision::NameCard { .. }) {
                    break;
                }
                act(&mut g, Action::PickOptions { picks: vec![0] });
                wait!();
            }
            act(
                &mut g,
                Action::NameCard {
                    name: "Wind Drake".into(),
                },
            );
            wait!();
            act(
                &mut g,
                Action::NameCard {
                    name: "Shock".into(),
                },
            );
            pass(&mut g);
            assert!(!can!(c) && !can!(d));
        }
        "Pavel Chekov, First Posting" => {
            playme!();
            let j = hand!("Divination");
            act(&mut g, Action::cast(j, vec![]));
            yesno!(true);
            wait!();
            assert!(!quiet(&g));
        }
        "Pixie Guide" => {
            playme!();
            let c = hand!("Hydradoodle");
            xspell(&mut g, c, 1);
            let j = find(&g, A, "Hydradoodle");
            assert!(plus(&g, j) > 0);
        }
        "Psychic Paper" => {
            equip!(bear);
            assert!(!g.can_block(foe, bear));
        }
        "Reed Richards, Smartest Man" => {
            playme!();
            draw2!();
            assert_eq!(handsize!(), 5);
        }
        "Regal Sliver" => {
            playme!();
            let j = enters!("Metallic Sliver");
            body!(j, 2, 2);
        }
        "Scion of Halaster" => {
            playme!();
            leader!();
            let j = hand!("Divination");
            act(&mut g, Action::cast(j, vec![]));
            wait!();
            assert!(!quiet(&g));
        }
        "Scotty, Miracle Worker" => {
            playme!();
            let c = gy!("Shock");
            assert!(can!(c));
            play_alt(&mut g, c);
            at!(c, Exile);
        }
        "Skyway Robber" => {
            let c = gy!(n);
            threshold!();
            assert!(can!(c));
            play(&mut g, c);
            at!(c, Battlefield);
        }
        "Snowblind" => {
            addfoe!("Snow-Covered Forest");
            enchant!(foe);
            body!(foe, 3, 3);
        }
        "Soulflayer" => {
            let ids = (0..4).map(|_| gy!("Wind Drake")).collect();
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: Choices {
                        delve: Some(ids),
                        ..Default::default()
                    },
                },
            );
            pass(&mut g);
            let j = find(&g, A, n);
            has!(j, Flying);
        }
        "Squadron Carrier" => {
            let j = playme!();
            assert!(avail!(j));
        }
        "Streetwise Negotiator" => {
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Object(bear)), quiet);
            assert_eq!(plus(&g, bear), 1);
        }
        "Sulu, Heroic Helmsman" => {
            let j = playme!();
            enable!(j);
            let v = own!("Aradara Express");
            tap(&mut g, bear);
            tap(&mut g, mine);
            activate(&mut g, v, &[]);
            assert!(g.obj(j).tapped && g.chars(v).is(CardType::Creature));
        }
        "Superior Spider-Man" => {
            let c = gy!("Wind Drake");
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, Some(Object(c)), quiet);
            let j = find(&g, A, n);
            has!(j, Flying);
        }
        "Teroh's Vanguard" => {
            threshold!();
            playme!();
            let c = hand!("Murder");
            assert!(!target!(c, bear));
        }
        "The Masamune" => {
            equip!(bear);
            lacks!(bear, FirstStrike);
            attack(&mut g, &[bear], B);
            has!(bear, FirstStrike);
        }
        "The Master, Multiplied" => {
            let j = playme!();
            enable!(j);
            attack(&mut g, &[j], B);
            assert_eq!(tokens(&g, A).len(), seats - 2);
        }
        "The Mimeoplasm" => {
            let c = gy!("Wind Drake");
            let other = gy!("Rumbling Baloth");
            act(&mut g, Action::cast(src, vec![]));
            yesno!(true);
            wait!();
            act(
                &mut g,
                Action::PickCards {
                    cards: vec![c, other],
                },
            );
            wait!();
            let e = at!(c, Exile);
            at!(other, Exile);
            act(&mut g, Action::PickCards { cards: vec![e] });
            pass(&mut g);
            let j = at!(src, Battlefield);
            assert_eq!(g.card_view(j).name, "Wind Drake");
            assert!(kw(&g, j, Flying));
            assert_eq!(plus(&g, j), 4);
            body!(j, 6, 6);
        }
        "U.S.S. Prometheus, Prototype" => {
            let j = playme!();
            charge(&mut g, j, 4);
            has!(j, Flying);
        }
        "Unpredictable Cyclone" => {
            playme!();
            let c = hand!("Street Wraith");
            top!("Memnite");
            activate(&mut g, c, &[]);
            assert_eq!(handsize!(), 0);
        }
        "Veteran Bodyguard" | "Weathered Bodyguards" => {
            let j = playme!();
            foe_turn!();
            attack(&mut g, &[his], A);
            step(&mut g, B, Step::Main2);
            assert_eq!(lifeof!(A), 40);
            assert_eq!(g.obj(j).damage, 1);
        }
        "Zur's Weirding" => {
            playme!();
            let c = hand!("Divination");
            act(&mut g, Action::cast(c, vec![]));
            let mut found = 0;
            for _ in 0..16 {
                if quiet(&g) {
                    break;
                }
                let p = g.pending().player().unwrap();
                let es = g.submit(p, Action::Pass).unwrap();
                found += es
                    .iter()
                    .filter(|e| matches!(e, mtg_engine::Event::Revealed { player: A, .. }))
                    .count();
            }
            assert_eq!(found, 2);
        }
        "Vorinclex, Monstrous Raider" => {
            playme!();
            mana(&mut g, db, A);
            boost!(bear, 2);
            boost!(foe, 2);
            spell(&mut g, db, A, "Caress of Phyrexia", vec![Player(B)]);
            assert_eq!(g.player(B).counters.values().sum::<i32>(), 6);
            mana(&mut g, db, B);
            foe_turn!();
            spell(&mut g, db, B, "Battlegrowth", vec![Object(mine)]);
            assert_eq!(plus(&g, mine), 0);
            spell(&mut g, db, B, "Battlegrowth", vec![Object(his)]);
            assert_eq!(plus(&g, his), 0);
            spell(&mut g, db, B, "Caress of Phyrexia", vec![Player(A)]);
            assert_eq!(g.player(A).counters.values().sum::<i32>(), 1);
        }
        _ => panic!("missing case {n}"),
    }
}
