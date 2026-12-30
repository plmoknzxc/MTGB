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
    match n {
        "Abandoned Sarcophagus" => {
            let c = gy!("Krosan Tusker");
            assert!(!can!(c));
            playme!();
            assert!(can!(c));
            play(&mut g, c);
            let j = find(&g, A, "Krosan Tusker");
            spell(&mut g, db, A, "Murder", vec![Object(j)]);
            moved(&g, j, Exile);
        }
        "Abomination of Llanowar" => {
            let j = playme!();
            body!(j, 1, 1);
            gy!("Llanowar Elves");
            body!(j, 2, 2);
            own!("Elvish Mystic");
            body!(j, 3, 3);
            has!(j, Vigilance, Menace);
        }
        "Adaptive Automaton" => {
            choose(&mut g, src, "Bear");
            let j = find(&g, A, n);
            assert!(subtype(&g, j, "Bear"));
            body!(j, 2, 2);
            body!(bear, 3, 3);
            body!(mine, 1, 1);
        }
        "Agent of the Iron Throne" => {
            playme!();
            leader!();
            let life = lifeof!(B);
            shoot!(mine);
            assert_eq!(lifeof!(B), life - 1);
            if seats == 4 {
                assert_eq!(lifeof!(PlayerId(3)), 39);
            }
        }
        "Alien Symbiosis" => {
            enchant!(bear);
            body!(bear, 3, 3);
            has!(bear, Menace);
            assert!(subtype(&g, bear, "Symbiote"));
        }
        "Aluren" => {
            playme!();
            let x = hand!("Walking Corpse");
            let y = hand!("Rumbling Baloth");
            assert!(g.legal_actions_of_card(A, x).len() > g.legal_actions_of_card(A, y).len());
        }
        "Ancient Greenwarden" => {
            let a = gy!("Forest");
            playme!();
            assert!(can!(a));
            play(&mut g, a);
            moved(&g, a, Battlefield);
        }
        "Angrath's Marauders" => {
            playme!();
            let l = lifeof!(B);
            hit!(B);
            assert_eq!(lifeof!(B), l - 4);
            own!("Mountain");
            shoot!(foe);
            assert!(!inplay!(foe));
        }
        "Anti-Magic Aura" => {
            enchant!(bear);
            let x = hand!("Shock");
            let y = hand!("Holy Strength");
            assert!(!target!(x, bear) && !target!(y, bear) && target!(x, mine) && target!(y, mine));
        }
        "Arc Spitter" => {
            equip!(bear);
            assert!(!has_act(&g, bear));
            attack(&mut g, &[bear], B);
            block(&mut g, foe, bear);
            activate(&mut g, bear, &[Object(foe)]);
            assert_eq!(g.obj(foe).damage, 1);
        }
        "Archon of Valor's Reach" => {
            playme!();
            let a = hand!("Memnite");
            let b = hand!("Walking Corpse");
            assert!(!can!(a) && can!(b));
        }
        "Arcus Acolyte" => {
            playme!();
            assert!(has_act(&g, bear));
            activate(&mut g, bear, &[]);
            assert_eq!(plus(&g, bear), 1);
            assert!(g.obj(bear).tapped);
        }
        "Artifact Ward" => {
            enchant!(bear);
            assert!(!g.can_block(his, bear) && g.can_block(foe, bear));
        }
        "Aspect of Wolf" => {
            enchant!(bear);
            body!(bear, 3, 4);
            own!("Forest");
            body!(bear, 4, 4);
        }
        "Aura Gnarlid" => {
            let j = playme!();
            body!(j, 2, 2);
            spell(&mut g, db, A, "Holy Strength", vec![Object(bear)]);
            body!(j, 3, 3);
            assert!(!g.can_block(drake, j) && g.can_block(foe, j));
        }
        "Awaken the Ancient" => {
            let x = find(&g, A, "Mountain");
            enchant!(x);
            body!(x, 7, 7);
            assert!(subtype(&g, x, "Giant"));
            has!(x, Haste);
        }
        "Backstreet Bruiser" => {
            let j = playme!();
            enable!(j);
            up!(mine, 1);
            assert!(!swings(&g, j));
            up!(bear, 1);
            assert!(swings(&g, j));
        }
        "Banner of Kinship" => {
            own!("Grizzly Bears");
            choose(&mut g, src, "Bear");
            body!(bear, 4, 4);
            body!(mine, 1, 1);
        }
        "Basal Sliver" => {
            let j = own!("Muscle Sliver");
            assert!(g.mana_abilities_of(j).is_empty());
            playme!();
            assert_eq!(g.mana_abilities_of(j).len(), 1);
        }
        "Bloatfly Swarm" => {
            let j = playme!();
            assert_eq!(plus(&g, j), 5);
            shoot!(j);
            assert_eq!(plus(&g, j), 3);
            assert_eq!(g.obj(j).damage, 0);
        }
        "Blood Scrivener" => {
            playme!();
            let l = lifeof!(A);
            assert!(g.player(A).hand.is_empty());
            turn_a(&mut g);
            assert_eq!((g.player(A).hand.len(), lifeof!(A)), (2, l - 1));
        }
        "Bloodfire Enforcers" => {
            let j = playme!();
            lacks!(j, FirstStrike, Trample);
            gy!("Divination");
            has!(j, FirstStrike, Trample);
        }
        "Blue Mage's Cane" => {
            let j = playme!();
            let z = tokens(&g, A)[0];
            assert_eq!(g.obj(j).attached_to, Some(z));
            body!(z, 1, 3);
            assert!(subtype(&g, z, "Wizard"));
        }
        "Blue, Loyal Raptor" => {
            let j = playme!();
            up!(j, 1);
            let x = enters!("Colossal Dreadmaw");
            assert_eq!(plus(&g, x), 1);
        }
        "Bound in Gold" => {
            let x = own!("Llanowar Elves");
            enable!(x);
            enchant!(x);
            assert!(!swings(&g, x));
            assert!(g.cant_block(x));
            assert!(!g.mana_abilities_of(x).is_empty());
        }
        "Bramblewood Paragon" => {
            playme!();
            let x = enters!("Elvish Warrior");
            assert_eq!(plus(&g, x), 1);
            has!(x, Trample);
            lacks!(bear, Trample);
        }
        "Cairn Wanderer" => {
            let j = playme!();
            lacks!(j, Flying);
            putat!(B, "Wind Drake", Graveyard);
            has!(j, Flying);
        }
        "Calamity Bearer" => {
            playme!();
            let x = own!("Hill Giant");
            enable!(x);
            let l = lifeof!(B);
            swing!(x);
            assert_eq!(lifeof!(B), l - 6);
        }
        "Callidus Assassin" => {
            let j = copyas!(foe);
            assert!(g.obj(j).tapped);
            body!(j, 4, 4);
        }
        "Canker Abomination" => {
            let j = playme!();
            body!(j, 3, 3);
        }
        "Caustic Tar" => {
            enchant!(land);
            ready(&mut g, land);
            let l = lifeof!(B);
            activate(&mut g, land, &[Player(B)]);
            assert_eq!(lifeof!(B), l - 3);
        }
        "Celestial Dawn" => {
            playme!();
            assert!(subtype(&g, land, "Plains") && !subtype(&g, land, "Forest"));
            assert!(!subtype(&g, find(&g, B, "Forest"), "Plains"));
        }
        "Ceremonial Knife" => {
            equip!(bear);
            body!(bear, 3, 2);
            swing!(bear);
            assert!(tokens(&g, A).into_iter().any(|x| subtype(&g, x, "Blood")));
        }
        "Chameleon, Master of Disguise" => {
            let j = copyas!(bear);
            assert_eq!(g.chars(j).name, n);
            body!(j, 2, 2);
        }
        "Chittering Illuminator" => {
            let j = top!("Walking Corpse");
            assert!(!can!(j));
            playme!();
            assert!(can!(j));
            play(&mut g, j);
            find(&g, A, black);
        }
        "Claim of Erebos" => {
            enchant!(bear);
            let l = lifeof!(B);
            activate(&mut g, bear, &[Player(B)]);
            assert_eq!(lifeof!(B), l - 2);
        }
        "Clan Crafter" => {
            playme!();
            let c = leader!();
            activate(&mut g, c, &[]);
            assert_eq!(plus(&g, c), 1);
            assert_eq!(handsize!(), 1);
        }
        "Cloud Key" => {
            playme!();
            let a = hand!("Myr Enforcer");
            let b = hand!("Rumbling Baloth");
            let c = hand!("Divination");
            let d = hand!("Cancel");
            let e = hand!("Glorious Anthem");
            assert_eq!(due!(a) + due!(b) + due!(c) + due!(d) + due!(e), 17);
        }
        "Coalition Honor Guard" => {
            let j = playme!();
            step(&mut g, B, Step::Main1);
            let a = putat!(B, "Shock", Hand);
            assert!(target!(a, j) && !target!(a, bear));
        }
        "Collective Inferno" => {
            choose(&mut g, src, "Bear");
            let l = lifeof!(B);
            swing!(bear);
            assert_eq!(lifeof!(B), l - 4);
        }
        "Conspicuous Snoop" => {
            let a = top!(red);
            assert!(!can!(a));
            playme!();
            assert!(can!(a));
            play(&mut g, a);
            find(&g, A, red);
        }
        "Convincing Mirage" => {
            enchant!(land);
            assert!(!subtype(&g, land, "Forest"));
            assert!(
                subtype(&g, land, "Plains")
                    || subtype(&g, land, "Swamp")
                    || subtype(&g, land, "Mountain")
                    || subtype(&g, land, "Island")
            );
        }
        "Copycrook" => {
            let j = copyas!(foe);
            body!(j, 4, 4);
            enable!(j);
            let a = hand!(black);
            swing!(j);
            assert!(handsize!() == 1 && !g.player(A).hand.contains(&a));
        }
        "Cowed by Wisdom" => {
            enchant!(foe);
            hand!(red);
            hand!(red);
            assert_eq!(g.attack_tax(foe, Player(A)).mana_value(), 2);
            assert_eq!(g.block_tax(&[(foe, bear)]).mana_value(), 2);
        }
        "Crawlspace" => {
            playme!();
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. }) && t.is_turn_of(B)
            });
            assert!(g
                .submit(
                    B,
                    Action::DeclareAttackers {
                        attackers: vec![(his, Player(A)), (foe, Player(A)), (drake, Player(A))]
                    }
                )
                .is_err());
        }
        "Creeping Crystal Coating" => {
            enchant!(bear);
            body!(bear, 2, 5);
            swing!(bear);
            tok!("Food");
        }
        "Criminal Past" => {
            playme!();
            let j = leader!();
            has!(j, Menace);
            body!(j, 3, 2);
            gy!(red);
            body!(j, 4, 2);
        }
        "Curious Inquiry" => {
            enchant!(bear);
            body!(bear, 3, 3);
            swing!(bear);
            tok!("Clue");
        }
        "Curse of Bloodletting" => {
            curse!();
            let l = lifeof!(B);
            hit!(B);
            assert_eq!(lifeof!(B), l - 4);
        }
        "Curse of Conformity" => {
            curse!();
            body!(foe, 3, 3);
            body!(his, 3, 3);
            assert!(!subtype(&g, foe, "Beast"));
            body!(bear, 2, 2);
        }
        "Darkheart Sliver" => {
            let j = own!("Muscle Sliver");
            playme!();
            let l = lifeof!(A);
            activate(&mut g, j, &[]);
            moved(&g, j, Graveyard);
            assert_eq!(lifeof!(A), l + 3);
        }
        "Deceptive Frostkite" => {
            let x = own!("Rumbling Baloth");
            let j = copyas!(x);
            body!(j, 4, 4);
            assert!(subtype(&g, j, "Dragon") && subtype(&g, j, "Beast"));
        }
        "Deconstruction Hammer" => {
            let j = equip!(bear);
            body!(bear, 3, 3);
            activate(&mut g, bear, &[Object(his)]);
            moved(&g, his, Graveyard);
            moved(&g, j, Graveyard);
        }
        "Diamond Pick-Axe" => {
            let j = equip!(bear);
            body!(bear, 3, 3);
            smash!(j);
            assert!(inplay!(j));
            swing!(bear);
            tok!("Treasure");
        }
        "Disguise Agent" => {
            playme!();
            let c = g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
            g.refresh();
            assert!(acts!(c).any(|a| matches!(a,Action::Cast{choices,..}if choices.face_down)));
        }
        "Displaced Dinosaurs" => {
            playme!();
            let x = enters!("Ornithopter");
            body!(x, 7, 7);
            assert!(subtype(&g, x, "Dinosaur"));
        }
        "Dog Umbra" => {
            enchant!(foe);
            assert!(g.cant_block(foe));
            step(&mut g, B, Step::Main1);
            assert!(!g.attack_candidates().contains(&foe));
        }
        "Dracogenesis" => {
            playme!();
            let x = hand!("Shivan Dragon");
            play_alt(&mut g, x);
            find(&g, A, "Shivan Dragon");
        }
        "Dragon Cultist" => {
            playme!();
            leader!();
            let x = own!("Colossal Dreadmaw");
            enable!(x);
            swing!(x);
            step(&mut g, A, Step::End);
            tok!("Dragon");
        }
        "Dragon Man, Reformed Robot" => {
            let j = playme!();
            assert_eq!(size!(j), 1);
            gy!("Divination");
            assert_eq!(size!(j), 3);
            own!("Gilded Lotus");
            assert_eq!(size!(j), 5);
        }
        "Dragon Throne of Tarkir" => {
            equip!(bear);
            has!(bear, Defender);
            activate(&mut g, bear, &[]);
            body!(mine, 3, 3);
            has!(mine, Trample);
            turn_a(&mut g);
            body!(mine, 1, 1);
        }
        "Dragonfire Blade" => {
            let j = playme!();
            assert_eq!(ac(&g, A, j, 0, vec![Object(bear)]), 3);
            activate(&mut g, j, &[Object(bear)]);
            body!(bear, 4, 4);
        }
        "Dralnu's Pet" => {
            hand!("Rumbling Baloth");
            let a = acts!(src)
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.kicked))
                .unwrap();
            act(&mut g, a);
            pass(&mut g);
            let j = find(&g, A, n);
            has!(j, Flying);
            assert_eq!(plus(&g, j), 4);
        }
        "Drana and Linvala" => {
            let x = addfoe!("Prodigal Sorcerer");
            let j = playme!();
            enable!(j);
            assert!(has_act(&g, j));
            step(&mut g, B, Step::Main1);
            assert!(!has_act(&g, x));
        }
        "Dread Slag" => {
            let j = playme!();
            body!(j, 9, 9);
            hand!(red);
            body!(j, 5, 5);
        }
        "Dream Halls" => {
            playme!();
            hand!("Shock");
            let x = hand!(red);
            play_alt(&mut g, x);
            find(&g, A, red);
            assert_eq!(handsize!(), 0);
        }
        "Dream Leash" => {
            assert!(!target!(src, foe));
            tap(&mut g, foe);
            enchant!(foe);
            find(&g, A, "Rumbling Baloth");
        }
        "Dungeon Delver" => {
            playme!();
            leader!();
            let k = hand!("Undermountain Adventurer");
            act(&mut g, Action::cast(k, vec![]));
            for _ in 0..2 {
                advance(&mut g, None, |t| {
                    matches!(t.pending(), Decision::PickCards { .. }) || quiet(t)
                });
                let Decision::PickCards { options, .. } = g.pending() else {
                    panic!("missing room search")
                };
                let c = options[0];
                act(&mut g, Action::PickCards { cards: vec![c] });
            }
            pass(&mut g);
            assert_eq!(handsize!(), 2);
        }
        "Ekthi, Contaminator Priest" => {
            playme!();
            let x = own!("Phyrexian Rager");
            body!(x, 3, 3);
            let j = enters!("Bonesplitter");
            assert!(g.obj(j).attached_to.is_some());
            tok!("Germ");
        }
        "Ekundu Cyclops" => {
            let x = playme!();
            enable!(x);
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(bear, Player(B))]
                    }
                )
                .is_err());
        }
        "Eldrazi Conscription" => {
            enchant!(bear);
            body!(bear, 12, 12);
            has!(bear, Trample);
            let k = g.battlefield.len();
            swing!(bear);
            assert_eq!(g.battlefield.len(), k - 2);
        }
        "Endless Scream" => {
            act(
                &mut g,
                Action::Cast {
                    card: src,
                    choices: Choices {
                        x: 3,
                        targets: vec![vec![Object(bear)]],
                        ..Default::default()
                    },
                },
            );
            pass(&mut g);
            body!(bear, 5, 2);
        }
        "Endless Whispers" => {
            playme!();
            let x = hand!("Shock");
            act(&mut g, Action::cast(x, vec![Object(bear)]));
            advance(&mut g, None, |s| {
                s.stack.is_empty()
                    || matches!(s.pending(), Decision::PickTargets { .. })
                    || s.obj(bear).moved_to.is_some()
            });
            assert!(
                matches!(g.pending(), Decision::PickTargets { .. })
                    || g.stack.iter().any(|item| item
                        .targets
                        .iter()
                        .flatten()
                        .any(|t| *t == Player(B)))
            );
            advance(&mut g, Some(Player(B)), quiet);
            advance(&mut g, None, |s| s.step == Step::End);
            assert_eq!(g.stack.last().unwrap().controller, B);
            advance(&mut g, None, quiet);
            let c = at!(bear, Battlefield);
            assert_eq!(g.obj(c).controller, B);
        }
        "Enduring Sliver" => {
            playme!();
            let j = own!("Muscle Sliver");
            enable!(j);
            activate(&mut g, j, &[]);
            assert_eq!(plus(&g, j), 1);
        }
        "Enthralling Hold" => {
            assert!(!target!(src, foe));
            tap(&mut g, foe);
            enchant!(foe);
            find(&g, A, "Rumbling Baloth");
        }
        "Eruth, Tormented Prophet" => {
            playme!();
            let x = top!("Forest");
            let y = top!(red);
            turn_a(&mut g);
            let x = at!(x, Exile);
            let y = at!(y, Exile);
            assert!(can!(x) && can!(y));
            assert_eq!(handsize!(), 0);
        }
        "Escaped Shapeshifter" => {
            let j = playme!();
            has!(j, Flying);
            exile!(drake);
            lacks!(j, Flying);
        }
        "Essence of the Wild" => {
            playme!();
            let x = hand!(red);
            cast(&mut g, x, vec![]);
            let j = at!(x, Battlefield);
            body!(j, 6, 6);
            assert_eq!(g.chars(j).name, n);
        }
        "Evanescent Intellect" => {
            enchant!(bear);
            let l = g.player(B).library.len();
            activate(&mut g, bear, &[Player(B)]);
            assert_eq!(g.player(B).library.len(), l - 3);
        }
        "Excalibur, Sword of Eden" => {
            let a = due!(src);
            let j = leader!();
            assert_eq!(due!(src), a - 1);
            equip!(j);
            body!(j, 12, 2);
            has!(j, Vigilance);
        }
        "Expedition Lookout" => {
            let j = playme!();
            enable!(j);
            assert!(!swings(&g, j));
            for _ in 0..7 {
                putat!(B, "Island", Graveyard);
            }
            assert!(swings(&g, j) && !g.can_block(foe, j));
        }
        "Exquisite Archangel" => {
            let j = playme!();
            life(&mut g, A, 1);
            hit!(A);
            moved(&g, j, Exile);
            assert_eq!(lifeof!(A), 20);
        }
        "Ezri Dax, Newly Joined" => {
            shoot!(bear);
            let x = moved(&g, bear, Graveyard);
            let j = copyas!(x);
            assert!(subtype(&g, j, "Bear") && subtype(&g, j, "Trill"));
        }
        "Fblthp, Lost on the Range" => {
            let x = top!(red);
            assert!(acts!(x).next().is_none());
            playme!();
            let a = acts!(x).next().unwrap();
            act(&mut g, a);
            pass(&mut g);
            moved(&g, x, Exile);
        }
        "Fearsome Temper" => {
            enchant!(bear);
            body!(bear, 4, 4);
            activate(&mut g, bear, &[Object(foe)]);
            assert!(!g.can_block(foe, bear) && g.can_block(drake, bear));
        }
        "Fiery Emancipation" => {
            playme!();
            own!("Mountain");
            let l = lifeof!(B);
            hit!(B);
            assert_eq!(lifeof!(B), l - 6);
        }
        "Fire Servant" => {
            playme!();
            let l = lifeof!(B);
            hit!(B);
            assert_eq!(lifeof!(B), l - 4);
        }
        "Fires of Invention" => {
            playme!();
            let j = hand!(red);
            play_alt(&mut g, j);
            find(&g, A, red);
            let k = hand!(blue);
            assert!(!can!(k));
        }
        "Firewake Sliver" => {
            let j = own!("Muscle Sliver");
            let x = playme!();
            has!(j, Haste);
            let p = size!(x);
            activate(&mut g, j, &[Object(x)]);
            moved(&g, j, Graveyard);
            assert_eq!(size!(x), p + 1);
        }
        "Flaming Fist" => {
            playme!();
            let x = leader!();
            enable!(x);
            attack(&mut g, &[x], B);
            assert!(
                kw(&g, x, DoubleStrike),
                "{:?} {:?}",
                g.chars(x).keywords,
                g.chars(find(&g, A, n)).keywords
            );
            turn_a(&mut g);
            lacks!(x, DoubleStrike);
        }
        "Flowering Field" => {
            enchant!(land);
            ready(&mut g, land);
            activate(&mut g, land, &[Player(B)]);
            let l = lifeof!(B);
            hit!(B);
            assert_eq!(lifeof!(B), l - 1);
        }
        "Fly" => {
            enchant!(bear);
            has!(bear, Flying);
            swing!(bear);
            assert!(g.seat.dungeons.contains_key(&A));
        }
        "Gate Smasher" => {
            let x = own!("Rumbling Baloth");
            let j = playme!();
            if target!(j, bear) {
                activate(&mut g, j, &[Object(bear)]);
                assert_ne!(g.obj(j).attached_to, Some(bear));
            }
            activate(&mut g, j, &[Object(x)]);
            body!(x, 7, 4);
            has!(x, Trample);
        }
        "Gauntlets of Light" => {
            enchant!(bear);
            tap(&mut g, bear);
            activate(&mut g, bear, &[]);
            assert!(!g.obj(bear).tapped);
            let l = lifeof!(B);
            swing!(bear);
            assert_eq!(lifeof!(B), l - 4);
        }
        "Geist of the Lonely Vigil" => {
            let j = playme!();
            enable!(j);
            assert!(!swings(&g, j));
            gy!("Forest");
            gy!("Memnite");
            assert!(swings(&g, j));
        }
        "Ghosts of the Innocent" => {
            playme!();
            let l = lifeof!(B);
            hit!(B);
            assert_eq!(lifeof!(B), l - 1);
        }
        "Gleam of Authority" => {
            enchant!(bear);
            has!(bear, Vigilance);
            activate(&mut g, bear, &[]);
            assert_eq!(plus(&g, mine), 1);
            body!(bear, 3, 3);
        }
        "Goblin Boarders" => {
            swing!(bear);
            let j = playme!();
            assert_eq!(plus(&g, j), 1);
        }
        "Goblin Brawler" => {
            let j = playme!();
            let x = own!("Bonesplitter");
            assert!(target!(x, bear));
            if target!(x, j) {
                activate(&mut g, x, &[Object(j)]);
                assert_ne!(g.obj(x).attached_to, Some(j));
            }
        }
        "Goldnight Castigator" => {
            let j = playme!();
            let l = lifeof!(A);
            hit!(A);
            assert_eq!(lifeof!(A), l - 4);
            own!("Mountain");
            shoot!(j);
            assert_eq!(g.obj(j).damage, 4);
        }
        "Grand Abolisher" => {
            let x = putat!(B, "Shock", Hand);
            playme!();
            act(&mut g, Action::Pass);
            assert!(!casting(&g, B, x));
            step(&mut g, B, Step::Main1);
            assert!(g.is_turn_of(B));
            let x = putat!(B, "Shock", Hand);
            assert!(casting(&g, B, x));
        }
        "Grasp of the Hieromancer" => {
            enchant!(bear);
            body!(bear, 3, 3);
            attack(&mut g, &[bear], B);
            assert!([foe, drake, his].iter().any(|&c| g.obj(c).tapped));
        }
        "Graven Dominator" => {
            playme!();
            body!(bear, 1, 1);
            body!(foe, 1, 1);
            turn_a(&mut g);
            body!(foe, 4, 4);
        }
        "Grifter's Blade" => {
            let j = playme!();
            let x = g.obj(j).attached_to.unwrap();
            assert_eq!(size!(x), if x == bear { 3 } else { 2 });
        }
        "Grumgully, the Generous" => {
            playme!();
            let x = enters!(red);
            assert_eq!(plus(&g, x), 1);
            let y = enters!(blue);
            assert_eq!(plus(&g, y), 0);
        }
        "Haktos the Unscarred" => {
            let j = playme!();
            let x = hand!("Shock");
            assert!(!target!(x, j) && target!(x, foe));
            let count = ["Lightning Strike", "Murder", "Flame Slash"]
                .into_iter()
                .filter(|&k| {
                    let x = hand!(k);
                    target!(x, j)
                })
                .count();
            assert!(count <= 1);
        }
        "Hardy Outlander" => {
            playme!();
            let j = leader!();
            enable!(j);
            life(&mut g, B, 50);
            attack(&mut g, &[j], B);
            assert_eq!(size!(mine) + size!(bear), 5);
        }
        "Haunting Apparition" => {
            let j = playme!();
            body!(j, 2, 2);
            putat!(B, "Grizzly Bears", Graveyard);
            assert_eq!(size!(j), 3);
        }
        "Heart of Kiran" => {
            let j = playme!();
            assert!(!g.chars(j).is(CardType::Creature));
            activate(&mut g, j, &[]);
            assert!(g.chars(j).is(CardType::Creature));
            body!(j, 4, 4);
        }
        "Heartseeker" => {
            let j = equip!(bear);
            body!(bear, 4, 3);
            activate(&mut g, bear, &[Object(foe)]);
            moved(&g, foe, Graveyard);
            assert_eq!(g.obj(j).attached_to, None);
        }
        "Hinata, Dawn-Crowned" => {
            playme!();
            let x = hand!("Lightning Strike");
            let c = Choices {
                targets: vec![vec![Object(foe)]],
                ..Default::default()
            };
            assert!(target!(x, foe));
            assert_eq!(g.spell_cost(A, x, &c).mana_value(), 1);
            let y = putat!(B, "Lightning Strike", Hand);
            assert_eq!(g.spell_cost(B, y, &c).mana_value(), 3);
        }
        "Hot Springs" => {
            enchant!(land);
            ready(&mut g, land);
            activate(&mut g, land, &[Player(B)]);
            let l = lifeof!(B);
            hit!(B);
            assert_eq!(lifeof!(B), l - 1);
        }
        "Hugh, First of Many" => {
            playme!();
            let x = hand!("Memnite");
            let a = acts!(x)
                .find(|a| matches!(a,Action::Cast{choices,..}if choices.times>0))
                .unwrap();
            act(&mut g, a);
            pass(&mut g);
            assert!(!tokens(&g, A).is_empty());
        }
        "Hum of the Radix" => {
            playme!();
            let x = hand!("Memnite");
            assert_eq!(due!(x), 1);
            own!("Ornithopter");
            assert_eq!(due!(x), 2);
        }
        "Hunter's Axe" => {
            equip!(bear);
            body!(bear, 4, 2);
            attack(&mut g, &[bear], B);
            assert!(kw(&g, bear, Trample) || kw(&g, bear, Deathtouch));
        }
        "Iconic Shield" => {
            equip!(bear);
            body!(bear, 3, 4);
            attack(&mut g, &[bear, mine], B);
            has!(mine, Indestructible);
        }
        "Idolized" => {
            enchant!(bear);
            attack(&mut g, &[bear], B);
            body!(bear, 5, 5);
        }
        "Illusion Spinners" => {
            let j = playme!();
            has!(j, Hexproof);
            tap(&mut g, j);
            lacks!(j, Hexproof);
        }
        "Immerwolf" => {
            let x = own!("Timber Wolves");
            playme!();
            body!(x, 2, 2);
            body!(bear, 2, 2);
        }
        "Immobilizing Ink" => {
            enchant!(bear);
            tap(&mut g, bear);
            turn_a(&mut g);
            assert!(g.obj(bear).tapped);
            activate(&mut g, bear, &[]);
            assert!(!g.obj(bear).tapped);
        }
        "Imperiosaur" => {
            for id in g.battlefield.clone() {
                tap(&mut g, id);
            }
            for _ in 0..5 {
                own!("Savannah");
            }
            assert!(!can!(src));
            for _ in 0..4 {
                own!("Forest");
            }
            assert!(can!(src));
            playme!();
        }
        "Imperious Mindbreaker" => {
            let x = paired!();
            enable!(x);
            let l = gylen!(B);
            swing!(x);
            assert_eq!(gylen!(B), l + 4);
        }
        "Imposter Mech" => {
            let j = copyas!(foe);
            assert!(subtype(&g, j, "Vehicle") && !g.chars(j).is(CardType::Creature));
            activate(&mut g, j, &[]);
            body!(j, 4, 4);
        }
        "Intercessor's Arrest" => {
            let x = own!("Prodigal Sorcerer");
            enable!(x);
            assert!(has_act(&g, x));
            enchant!(x);
            assert!(!swings(&g, x) && !has_act(&g, x));
        }
        "Invocation of Saint Traft" => {
            enchant!(bear);
            attack(&mut g, &[bear], B);
            tok!("Angel");
            let j = tokens(&g, A)[0];
            body!(j, 4, 4);
            has!(j, Flying);
            assert!(g.obj(j).tapped);
        }
        "Iroh, Grand Lotus" => {
            playme!();
            let a = gy!("Divination");
            assert!(can!(a));
            play(&mut g, a);
            at!(a, Exile);
            assert_eq!(handsize!(), 2);
        }
        "Jodah, Archmage Eternal" => {
            playme!();
            let x = hand!("Colossal Dreadmaw");
            play_alt(&mut g, x);
            find(&g, A, "Colossal Dreadmaw");
        }
        "K'Vort-Class Raider" => {
            let j = playme!();
            has!(j, Hexproof);
            has!(bear, Hexproof);
            step(&mut g, B, Step::Main1);
            lacks!(bear, Hexproof);
        }
        "Karsus Depthguard" => {
            let j = playme!();
            enable!(j);
            assert!(!swings(&g, j));
            up!(j, 5);
            assert!(swings(&g, j));
        }
        "Kentaro, the Smiling Cat" => {
            playme!();
            let x = hand!("Samurai of the Pale Curtain");
            play_alt(&mut g, x);
            find(&g, A, "Samurai of the Pale Curtain");
        }
        "Kirtar's Desire" => {
            enchant!(foe);
            assert!(!g.cant_block(foe));
            for _ in 0..5 {
                gy!("Forest");
            }
            assert!(g.cant_block(foe));
        }
        "Kosei, Penitent Warlord" => {
            let j = playme!();
            enable!(j);
            spell(&mut g, db, A, "Holy Strength", vec![Object(j)]);
            equipother!(j, "Bonesplitter");
            up!(j, 1);
            let p = size!(j);
            swing!(j);
            assert_eq!(handsize!(), p as usize);
        }
        "Lavamancer's Skill" => {
            let j = own!(blue);
            enable!(j);
            enchant!(j);
            assert!(
                acts!(j)
                    .filter(|a| matches!(a, Action::Activate { .. }))
                    .count()
                    >= 2
            );
        }
        "Leonin Bola" => {
            let j = equip!(bear);
            activate(&mut g, bear, &[Object(foe)]);
            assert!(g.obj(foe).tapped && g.obj(j).attached_to.is_none());
        }
        "Leyline Immersion" => {
            let x = leader!();
            enable!(x);
            enchant!(x);
            assert!(!g.mana_abilities_of(x).is_empty());
        }
        "Leyline of Mutation" => {
            playme!();
            let x = hand!("Colossal Dreadmaw");
            play_alt(&mut g, x);
            find(&g, A, "Colossal Dreadmaw");
        }
        "Leyline of Transformation" => {
            choose(&mut g, src, "Bear");
            assert!(subtype(&g, mine, "Bear") && !subtype(&g, foe, "Bear"));
        }
        "Leyline of the Void" => {
            playme!();
            shoot!(his);
            moved(&g, his, Exile);
            shoot!(mine);
            moved(&g, mine, Graveyard);
        }
        "Library of Leng" => {
            playme!();
            hand!(red);
            spell(&mut g, db, A, "Mind Rot", vec![Player(A)]);
            assert_eq!(handsize!(), 0);
            assert_eq!(g.obj(*g.player(A).library.last().unwrap()).card.name, red);
        }
        "Lich's Mirror" => {
            playme!();
            life(&mut g, A, 1);
            hit!(A);
            assert_eq!(lifeof!(A), 20);
            assert_eq!(handsize!(), 7);
            assert!(g.battlefield.iter().all(|&x| g.obj(x).owner != A));
        }
        "Lifecraft Engine" => {
            choose(&mut g, src, "Bear");
            body!(bear, 3, 3);
            body!(mine, 1, 1);
        }
        "Light of Promise" => {
            enchant!(bear);
            spell(&mut g, db, A, "Life Goes On", vec![]);
            assert_eq!(plus(&g, bear), 4);
        }
        "Llanowar Elite" => {
            let j = kick!();
            assert_eq!(plus(&g, j), 5);
            has!(j, Trample);
        }
        "Loathsome Chimera" => {
            gy!("Forest");
            let j = gy!(n);
            assert!(can!(j));
            play(&mut g, j);
            assert_eq!(plus(&g, find(&g, A, n)), 1);
        }
        "Lost Order of Jarkeld" => {
            let j = playme!();
            body!(j, 4, 4);
            addfoe!(red);
            body!(j, 5, 5);
        }
        "Lunarch Mantle" => {
            enchant!(bear);
            body!(bear, 4, 4);
            activate(&mut g, bear, &[]);
            has!(bear, Flying);
        }
        "Magma Sliver" => {
            let j = own!("Muscle Sliver");
            enable!(j);
            let x = playme!();
            let p = size!(x);
            activate(&mut g, j, &[Object(x)]);
            assert_eq!(size!(x), p + 2);
        }
        "Malleable Impostor" => {
            let j = copyas!(foe);
            body!(j, 4, 4);
            assert!(subtype(&g, j, "Faerie"));
        }
        "Manascape Refractor" => {
            let j = playme!();
            assert!(g.obj(j).tapped);
            ready(&mut g, j);
            assert!(
                g.mana_abilities_of(j).len() >= 5,
                "{:?}",
                g.mana_abilities_of(j).len()
            );
        }
        "Manriki-Gusari" => {
            let x = addfoe!("Bonesplitter");
            equip!(bear);
            body!(bear, 3, 4);
            activate(&mut g, bear, &[Object(x)]);
            moved(&g, x, Graveyard);
        }
        "Mark of Sakiko" => {
            enchant!(bear);
            swing!(bear);
            assert_eq!(g.player(A).pool.count(Color::G.index()), 2);
        }
        "Mechan Shieldmate" => {
            let j = playme!();
            enable!(j);
            assert!(swings(&g, j));
            turn_a(&mut g);
            assert!(!swings(&g, j));
            enters!("Ornithopter");
            assert!(swings(&g, j));
        }
        "Meddling Mage" => {
            let c = hand!("Shock");
            naming!("Shock");
            assert!(!can!(c));
        }
        "Mindlash Sliver" => {
            let j = own!("Muscle Sliver");
            playme!();
            hand!(red);
            putat!(B, blue, Hand);
            let l = g.player(B).hand.len();
            activate(&mut g, j, &[]);
            assert_eq!(handsize!(), 0);
            assert_eq!(g.player(B).hand.len(), l - 1);
        }
        "Mirage Phalanx" => {
            paired!();
            step(&mut g, A, Step::BeginCombat);
            assert_eq!(tokens(&g, A).len(), 2);
        }
        "Mishra, Tamer of Mak Fawa" => {
            playme!();
            let x = gy!("Ornithopter");
            activate(&mut g, x, &[]);
            let j = moved(&g, x, Battlefield);
            has!(j, Haste);
        }
        "Mnemonic Sliver" => {
            let j = own!("Muscle Sliver");
            playme!();
            activate(&mut g, j, &[]);
            moved(&g, j, Graveyard);
            assert_eq!(handsize!(), 1);
        }
        "Monstrous War-Leech" => {
            let l = gylen!(A);
            let j = kick!();
            assert_eq!(gylen!(A), l + 4);
            gy!("Colossal Dreadmaw");
            assert!(size!(j) >= 6);
        }
        "Morophon, the Boundless" => {
            choose(&mut g, src, "Bear");
            body!(bear, 3, 3);
            let x = hand!("Grizzly Bears");
            assert_eq!(due!(x), 1);
        }
        "Muldrotha, the Gravetide" => {
            playme!();
            let x = gy!(red);
            let y = gy!(blue);
            assert!(can!(x) && can!(y));
            play(&mut g, x);
            assert!(!can!(y));
            let a = gy!("Forest");
            assert!(can!(a));
        }
        "Multiversal Passage" => {
            play(&mut g, src);
            let j = find(&g, A, n);
            assert!(["Plains", "Island", "Swamp", "Mountain", "Forest"]
                .iter()
                .any(|k| subtype(&g, j, k)));
            assert!(g.obj(j).tapped || lifeof!(A) == 38);
        }
        "Myr Superion" => {
            assert!(g.check_action(A, &Action::cast(src, vec![])).is_err());
            for _ in 0..2 {
                let x = own!("Llanowar Elves");
                enable!(x);
            }
            assert!(can!(src));
            playme!();
        }
        "Mysterious Pathlighter" => {
            db.add_custom_card("Name:Adventuring Fae\nManaCost:1 U\nTypes:Creature Faerie\nPT:2/2\nAlternateMode:Adventure\nOracle:\nALTERNATE\nName:Journey\nManaCost:U\nTypes:Instant Adventure\nA:SP$ Draw | NumCards$ 1\nOracle:Draw a card.");
            playme!();
            let x = enters!("Adventuring Fae");
            assert_eq!(plus(&g, x), 1);
        }
        "Mystic Might" => {
            enchant!(land);
            ready(&mut g, land);
            activate(&mut g, land, &[Object(bear)]);
            body!(bear, 4, 4);
        }
        "Naban, Dean of Iteration" => {
            playme!();
            enters!("Sea Gate Oracle");
            assert_eq!(handsize!(), 2);
        }
        "Necromancer's Magemark" => {
            enchant!(bear);
            body!(bear, 3, 3);
            spell(&mut g, db, A, "Murder", vec![Object(bear)]);
            moved(&g, bear, Hand);
        }
        "Necrotic Sliver" => {
            let j = own!("Muscle Sliver");
            playme!();
            activate(&mut g, j, &[Object(foe)]);
            moved(&g, j, Graveyard);
            moved(&g, foe, Graveyard);
        }
        "Nevermore" => {
            let c = hand!("Shock");
            naming!("Shock");
            assert!(!can!(c));
        }
        "Nightwhorl Hermit" => {
            let j = playme!();
            threshold!();
            body!(j, 2, 4);
            assert!(!g.can_block(drake, j));
        }
        "Noxious Field" => {
            enchant!(land);
            ready(&mut g, land);
            let l = lifeof!(B);
            activate(&mut g, land, &[]);
            assert_eq!(lifeof!(B), l - 1);
            assert_eq!(g.obj(foe).damage, 1);
            moved(&g, mine, Graveyard);
        }
        "Nyxathid" => {
            let j = playme!();
            let p = size!(j);
            putat!(B, red, Hand);
            assert_eq!(size!(j), p - 1);
        }
        "Nyxborn Hydra" => {
            xspell(&mut g, src, 3);
            let j = find(&g, A, n);
            assert_eq!(plus(&g, j), 3);
            has!(j, Reach, Trample);
        }
        "O-Naginata" => {
            let x = own!("Rumbling Baloth");
            let j = playme!();
            if target!(j, bear) {
                activate(&mut g, j, &[Object(bear)]);
                assert_ne!(g.obj(j).attached_to, Some(bear));
            }
            activate(&mut g, j, &[Object(x)]);
            body!(x, 7, 4);
            has!(x, Trample);
        }
        "Obosh, the Preypiercer" => {
            playme!();
            let l = lifeof!(B);
            hit!(B);
            assert_eq!(lifeof!(B), l - 4);
            swing!(bear);
            assert_eq!(lifeof!(B), l - 6);
        }
        "Ogre Jailbreaker" => {
            let j = playme!();
            enable!(j);
            assert!(!swings(&g, j));
            own!("Simic Guildgate");
            assert!(swings(&g, j));
        }
        "Omnath, Locus of Mana" => {
            let j = playme!();
            ready(&mut g, land);
            act(
                &mut g,
                Action::ActivateMana {
                    source: land,
                    index: 0,
                    color: None,
                },
            );
            step(&mut g, A, Step::BeginCombat);
            body!(j, 2, 2);
        }
        "One with the Multiverse" => {
            let x = top!(red);
            assert!(!can!(x));
            playme!();
            assert!(can!(x));
            play_alt(&mut g, x);
            find(&g, A, red);
        }
        "Oracle's Insight" => {
            enchant!(bear);
            activate(&mut g, bear, &[]);
            assert_eq!(handsize!(), 1);
        }
        "Otarian Juggernaut" => {
            let x = addfoe!("Wall of Wood");
            let j = playme!();
            let p = size!(j);
            assert!(!g.can_block(x, j));
            threshold!();
            assert_eq!(size!(j), p + 3);
        }
        "Overlaid Terrain" => {
            playme!();
            moved(&g, land, Graveyard);
            let x = own!("Forest");
            assert!(g.mana_abilities_of(x).len() >= 2);
        }
        "Pallimud" => {
            let f = find(&g, B, "Forest");
            tap(&mut g, f);
            let j = playme!();
            body!(j, 1, 3);
        }
        "Panharmonicon" => {
            playme!();
            enters!("Elvish Visionary");
            assert_eq!(handsize!(), 2);
        }
        "Phantasmal Image" => {
            let j = copyas!(foe);
            assert!(subtype(&g, j, "Illusion"));
            shoot!(j);
            moved(&g, j, Graveyard);
        }
        "Phantasmal Terrain" => {
            enchant!(land);
            assert!(!subtype(&g, land, "Forest"));
            assert!(
                subtype(&g, land, "Plains")
                    || subtype(&g, land, "Swamp")
                    || subtype(&g, land, "Mountain")
                    || subtype(&g, land, "Island")
            );
        }
        "Phyrexian Revoker" => {
            let x = own!("Prodigal Sorcerer");
            enable!(x);
            assert!(has_act(&g, x));
            naming!("Prodigal Sorcerer");
            assert!(!has_act(&g, x));
        }
        "Pirate Hat" => {
            equip!(bear);
            body!(bear, 3, 3);
            let l = gylen!(A);
            swing!(bear);
            assert_eq!(gylen!(A), l + 1);
        }
        "Pirated Copy" => {
            let j = copyas!(foe);
            assert!(subtype(&g, j, "Pirate"));
            enable!(j);
            swing!(j);
            assert!(handsize!() >= 1);
        }
        "Piston-Fist Cyclops" => {
            let j = playme!();
            enable!(j);
            assert!(!swings(&g, j));
            hit!(B);
            assert!(swings(&g, j));
        }
        "Popular Entertainer" => {
            playme!();
            leader!();
            swing!(bear);
            step(&mut g, B, Step::Main1);
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
        }
        "Possessed Aven" => {
            let x = addfoe!("Wind Drake");
            let j = grow!();
            activate(&mut g, j, &[Object(x)]);
            moved(&g, x, Graveyard);
        }
        "Possessed Barbarian" => {
            let x = addfoe!("Goblin Piker");
            let j = grow!();
            activate(&mut g, j, &[Object(x)]);
            moved(&g, x, Graveyard);
        }
        "Possessed Centaur" => {
            let x = addfoe!("Rumbling Baloth");
            let j = grow!();
            activate(&mut g, j, &[Object(x)]);
            moved(&g, x, Graveyard);
        }
        "Possessed Nomad" => {
            let x = addfoe!("Savannah Lions");
            let j = grow!();
            activate(&mut g, j, &[Object(x)]);
            moved(&g, x, Graveyard);
        }
        "Prison Barricade" => {
            let j = kick!();
            enable!(j);
            assert_eq!(plus(&g, j), 1);
            assert!(swings(&g, j));
        }
        "Pyromancer's Gauntlet" => {
            playme!();
            let l = lifeof!(B);
            hit!(B);
            assert_eq!(lifeof!(B), l - 4);
        }
        "Qal Sisma Behemoth" => {
            let j = playme!();
            assert_eq!(g.attack_tax(j, Player(B)).mana_value(), 2);
            assert_eq!(g.block_tax(&[(j, foe)]).mana_value(), 2);
        }
        "Rakdos, Lord of Riots" => {
            assert!(!can!(src));
            hit!(B);
            assert!(can!(src));
            playme!();
            let x = hand!("Rumbling Baloth");
            assert_eq!(due!(x), 2);
        }
        "Realmwright" => {
            playme!();
            assert!(["Plains", "Island", "Swamp", "Mountain", "Forest"]
                .iter()
                .any(|k| subtype(&g, land, k) && subtype(&g, find(&g, A, "Island"), k)));
        }
        "Reborn Hero" => {
            let j = playme!();
            threshold!();
            let c = hand!("Murder");
            act(&mut g, Action::cast(c, vec![Object(j)]));
            for _ in 0..2 {
                advance(&mut g, None, |t| {
                    matches!(t.pending(), Decision::PickOptions { .. }) || quiet(t)
                });
                if !quiet(&g) {
                    act(&mut g, Action::yes(true));
                }
            }
            pass(&mut g);
            assert_ne!(find(&g, A, n), j);
        }
        "Revoke Privileges" => {
            enchant!(bear);
            assert!(!swings(&g, bear) && g.cant_block(bear));
        }
        "Rigging Runner" => {
            swing!(bear);
            let j = playme!();
            assert_eq!(plus(&g, j), 1);
        }
        "Risen Executioner" => {
            let j = playme!();
            assert!(!g.can_block(j, foe));
            let z = own!(black);
            body!(z, 3, 3);
            mana(&mut g, db, A);
            spell(&mut g, db, A, "Murder", vec![Object(j)]);
            let c = moved(&g, j, Graveyard);
            mana(&mut g, db, A);
            assert!(can!(c));
            play(&mut g, c);
            find(&g, A, n);
        }
        "Roaming Throne" => {
            choose(&mut g, src, "Elf");
            enters!("Elvish Visionary");
            assert_eq!(handsize!(), 2);
        }
        "Rooftop Storm" => {
            playme!();
            let x = hand!(black);
            play_alt(&mut g, x);
            find(&g, A, black);
        }
        "Rootwater Shaman" => {
            let x = hand!("Holy Strength");
            playme!();
            step(&mut g, A, Step::BeginCombat);
            cast(&mut g, x, vec![Object(bear)]);
            body!(bear, 3, 4);
        }
        "Runed Halo" => {
            naming!("Shock");
            let x = hand!("Shock");
            assert!(can_hit(&g, x, Player(B)));
            assert!(!can_hit(&g, x, Player(A)));
        }
        "Sadistic Obsession" => {
            enchant!(bear);
            activate(&mut g, bear, &[Object(foe)]);
            body!(foe, 3, 3);
        }
        "Sage's Nouliths" => {
            let j = playme!();
            let x = g.obj(j).attached_to.unwrap();
            enable!(x);
            assert!(subtype(&g, x, "Cleric"));
            body!(x, 2, 1);
            attack(&mut g, &[x], B);
            assert!(!g.obj(x).tapped);
        }
        "Sanctum Prelate" => {
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, None, |t| {
                !matches!(t.pending(), Decision::Priority { .. }) || quiet(t)
            });
            act(&mut g, Action::PickNumber { n: 1 });
            pass(&mut g);
            let x = hand!("Shock");
            let y = hand!(blue);
            assert!(!can!(x) && can!(y));
        }
        "Sawhorn Nemesis" => {
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, None, |t| {
                !matches!(t.pending(), Decision::Priority { .. }) || quiet(t)
            });
            if let Decision::PickOptions { options, .. } = g.pending() {
                let i = options
                    .iter()
                    .position(|o| matches!(o,Opt::Player(p) if *p==B))
                    .unwrap();
                act(&mut g, Action::PickOptions { picks: vec![i] });
            }
            advance(&mut g, Some(Player(B)), quiet);
            let l = lifeof!(B);
            hit!(B);
            assert_eq!(lifeof!(B), l - 4);
        }
        "Screeching Sliver" => {
            let j = own!("Muscle Sliver");
            enable!(j);
            playme!();
            let l = gylen!(B);
            activate(&mut g, j, &[Player(B)]);
            assert_eq!(gylen!(B), l + 1);
        }
        "Sephara, Sky's Blade" => {
            let j = own!("Wind Drake");
            playme!();
            has!(j, Indestructible);
            lacks!(bear, Indestructible);
        }
        "Serpent of the Pass" => {
            let x = due!(src);
            gy!("Divination");
            assert_eq!(due!(src), x - 1);
            gy!("Forest");
            assert_eq!(due!(src), x - 1);
        }
        "Serra's Emissary" => {
            playme!();
            let mut count = 0;
            for n1 in ["Shock", "Holy Strength", "Murder"] {
                let x = hand!(n1);
                if !target!(x, bear) {
                    count += 1;
                }
            }
            assert!(count > 0);
        }
        "Shipwreck Sentry" => {
            let j = playme!();
            enable!(j);
            assert!(!swings(&g, j));
            enters!("Ornithopter");
            assert!(swings(&g, j));
        }
        "Siege Behemoth" => {
            let x = playme!();
            enable!(x);
            let l = lifeof!(B);
            attack(&mut g, &[x], B);
            block(&mut g, foe, x);
            combat(&mut g);
            assert_eq!(lifeof!(B), l - 7);
        }
        "Sigarda, Host of Herons" => {
            playme!();
            step(&mut g, B, Step::Main1);
            spell(&mut g, db, B, "Diabolic Edict", vec![Player(A)]);
            assert!(inplay!(bear) && inplay!(mine) && inplay!(find(&g, A, n)));
        }
        "Silver-Fur Master" => {
            let x = own!("Changeling Outcast");
            playme!();
            body!(x, 2, 2);
        }
        "Sinking Feeling" => {
            enchant!(bear);
            tap(&mut g, bear);
            activate(&mut g, bear, &[]);
            assert!(!g.obj(bear).tapped);
            body!(bear, 1, 1);
        }
        "Skyseer's Chariot" => {
            let x = own!("Jayemdae Tome");
            naming!("Jayemdae Tome");
            assert_eq!(ac(&g, A, x, 0, vec![]), 6);
        }
        "Sliv-Mizzet, Hivemind" => {
            let x = own!("Muscle Sliver");
            enable!(x);
            playme!();
            has!(x, Flying);
            activate(&mut g, x, &[]);
            assert_eq!(handsize!(), 1);
        }
        "Slumbering Trudge" => {
            xspell(&mut g, src, 1);
            let j = find(&g, A, n);
            assert!(g.obj(j).tapped);
            assert_eq!(g.obj(j).counters.values().sum::<i32>(), 2);
        }
        "So Tiny" => {
            enchant!(bear);
            body!(bear, 0, 2);
            threshold!();
            body!(bear, -4, 2);
        }
        "Splinter Twin" => {
            enchant!(bear);
            activate(&mut g, bear, &[]);
            let x = tokens(&g, A)[0];
            body!(x, 2, 2);
            has!(x, Haste);
            step(&mut g, A, Step::End);
            assert!(!inplay!(x));
        }
        "Standard Bearer" => {
            let j = playme!();
            step(&mut g, B, Step::Main1);
            let a = putat!(B, "Shock", Hand);
            assert!(target!(a, j) && !target!(a, bear));
        }
        "Starfield Vocalist" => {
            playme!();
            enters!("Elvish Visionary");
            assert_eq!(handsize!(), 2);
        }
        "Starfleet Spanner Jockey" => {
            let j = playme!();
            enable!(j);
            assert!(!swings(&g, j));
            hit!(B);
            assert!(swings(&g, j));
        }
        "Stern Mentor" => {
            let j = paired!();
            enable!(j);
            let l = gylen!(B);
            activate(&mut g, j, &[Player(B)]);
            assert_eq!(gylen!(B), l + 2);
        }
        "Storm Entity" => {
            hit!(B);
            let j = playme!();
            assert_eq!(plus(&g, j), 1);
        }
        "Stormsurge Kraken" => {
            let j = playme!();
            let p = size!(j);
            leader!();
            assert_eq!(size!(j), p + 2);
        }
        "Strong Back" => {
            enchant!(bear);
            let j = own!("Bonesplitter");
            assert_eq!(ac(&g, A, j, 0, vec![Object(bear)]), 0);
            assert_eq!(ac(&g, A, j, 0, vec![Object(mine)]), 1);
        }
        "Sunbond" => {
            enchant!(bear);
            spell(&mut g, db, A, "Life Goes On", vec![]);
            assert_eq!(plus(&g, bear), 4);
        }
        "Sunfire Torch" => {
            let j = equip!(bear);
            body!(bear, 3, 2);
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. })
            });
            act(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(bear, Player(B))],
                },
            );
            yes(&mut g);
            assert!(!inplay!(j));
        }
        "Sunken Field" => {
            enchant!(land);
            ready(&mut g, land);
            let x = hand!("Memnite");
            act(&mut g, Action::cast(x, vec![]));
            advance(&mut g, None, |s| {
                !s.stack.is_empty()
                    && matches!(s.pending(), Decision::Priority { .. })
                    && s.pending().player() == Some(A)
                    && s.cast_window().is_none()
            });
            assert!(has_act(&g, land), "{:?}", g.legal_actions_of_card(A, land));
            let t = g.stack.last().unwrap().source;
            activate(&mut g, land, &[Object(t)]);
            assert!(g.obj(land).tapped);
            at!(x, Graveyard);
        }
        "Swirl the Mists" => {
            choose(&mut g, src, "Green");
            let j = own!("Black Knight");
            let x = hand!("Giant Growth");
            let y = hand!("Holy Strength");
            assert!(!target!(x, j) && target!(y, j));
        }
        "Sylvan Advocate" => {
            let j = playme!();
            body!(j, 4, 5);
            has!(j, Vigilance);
        }
        "Tajuru Preserver" => {
            playme!();
            step(&mut g, B, Step::Main1);
            spell(&mut g, db, B, "Diabolic Edict", vec![Player(A)]);
            assert!(inplay!(bear) && inplay!(mine) && inplay!(find(&g, A, n)));
        }
        "Tandem Lookout" => {
            let j = paired!();
            enable!(j);
            swing!(j);
            assert_eq!(handsize!(), 1);
        }
        "Taunting Sliver" => {
            playme!();
            enters!("Muscle Sliver");
            step(&mut g, B, Step::Main1);
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .submit(B, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
        }
        "Teferi, Mage of Zhalfir" => {
            playme!();
            let x = hand!(red);
            step(&mut g, A, Step::BeginCombat);
            assert!(can!(x));
            let y = putat!(B, "Shock", Hand);
            act(&mut g, Action::Pass);
            assert!(!casting(&g, B, y));
        }
        "The Reaver Cleaver" => {
            equip!(bear);
            has!(bear, Trample);
            swing!(bear);
            assert_eq!(tokens(&g, A).len(), 3);
            tok!("Treasure");
        }
        "Thorncaster Sliver" => {
            let x = own!("Muscle Sliver");
            enable!(x);
            playme!();
            let l = lifeof!(A) + lifeof!(B);
            attack(&mut g, &[x], B);
            assert!(
                lifeof!(A) + lifeof!(B) < l
                    || g.battlefield.iter().any(|&c| g.obj(c).damage > 0)
                    || !inplay!(mine)
            );
        }
        "Thunderbond Vanguard" => {
            let j = playme!();
            body!(j, 3, 3);
            spell(&mut g, db, A, "Raise the Alarm", vec![]);
            body!(j, 5, 5);
            assert!(tokens(&g, A).iter().all(|&x| g.chars(x).name == n));
        }
        "Tidewalker" => {
            let j = playme!();
            body!(j, 3, 3);
            turn_a(&mut g);
            body!(j, 2, 2);
        }
        "Timely Ward" => {
            let j = leader!();
            step(&mut g, A, Step::BeginCombat);
            assert!(!target!(src, bear));
            enchant!(j);
            has!(j, Indestructible);
        }
        "Tithe Taker" => {
            playme!();
            let x = putat!(B, "Shock", Hand);
            let y = addfoe!("Jayemdae Tome");
            assert_eq!(due!(x), 2);
            assert_eq!(ac(&g, B, y, 0, vec![]), 5);
        }
        "Tomik, Distinguished Advokist" => {
            playme!();
            step(&mut g, B, Step::Main1);
            let x = putat!(B, "Stone Rain", Hand);
            assert!(!target!(x, land));
        }
        "Tonberry" => {
            let j = playme!();
            assert!(g.obj(j).tapped);
            has!(j, FirstStrike, Deathtouch);
            step(&mut g, B, Step::Main1);
            lacks!(j, FirstStrike, Deathtouch);
        }
        "Trusty Boomerang" => {
            let j = equip!(bear);
            activate(&mut g, bear, &[Object(foe)]);
            assert!(g.obj(foe).tapped);
            moved(&g, j, Hand);
        }
        "Twinflame Tyrant" => {
            playme!();
            let l = lifeof!(B);
            hit!(B);
            assert_eq!(lifeof!(B), l - 4);
        }
        "Tyrant's Familiar" => {
            let j = playme!();
            let p = size!(j);
            leader!();
            assert_eq!(size!(j), p + 2);
            attack(&mut g, &[j], B);
            assert!([foe, drake, his].iter().any(|&x| !inplay!(x)));
        }
        "Ulamog's Despoiler" => {
            putat!(B, red, Exile);
            putat!(B, blue, Exile);
            act(&mut g, Action::cast(src, vec![]));
            advance(&mut g, None, |t| {
                !matches!(t.pending(), Decision::Priority { .. }) || quiet(t)
            });
            if let Decision::PickCards { options, .. } = g.pending() {
                let cards = options.clone();
                act(&mut g, Action::PickCards { cards });
            } else {
                act(&mut g, Action::yes(true));
            }
            advance(&mut g, None, |t| {
                quiet(t) || matches!(t.pending(), Decision::PickCards { .. })
            });
            if let Decision::PickCards { options, .. } = g.pending() {
                let cards = options.clone();
                act(&mut g, Action::PickCards { cards });
            }
            pass(&mut g);
            let j = find(&g, A, n);
            assert_eq!(plus(&g, j), 4);
        }
        "Umbral Mantle" => {
            equip!(bear);
            tap(&mut g, bear);
            activate(&mut g, bear, &[]);
            assert!(!g.obj(bear).tapped);
            body!(bear, 4, 4);
        }
        "Umori, the Collector" => {
            playme!();
            let mut sum = 0;
            for c in [
                "Rumbling Baloth",
                "Divination",
                "Cancel",
                "Glorious Anthem",
                "Jayemdae Tome",
                "Jace Beleren",
            ] {
                let j = hand!(c);
                sum += due!(j);
            }
            assert_eq!(sum, 19);
        }
        "Unbreathing Horde" => {
            own!(black);
            let j = playme!();
            assert_eq!(plus(&g, j), 2);
            shoot!(j);
            assert!(inplay!(j));
            assert_eq!(plus(&g, j), 1);
        }
        "Underworld Connections" => {
            enchant!(land);
            ready(&mut g, land);
            let l = lifeof!(A);
            activate(&mut g, land, &[]);
            assert_eq!(handsize!(), 1);
            assert_eq!(lifeof!(A), l - 1);
        }
        "Valley Flamecaller" => {
            let x = own!("Changeling Outcast");
            enable!(x);
            playme!();
            let l = lifeof!(B);
            swing!(x);
            assert_eq!(lifeof!(B), l - 2);
        }
        "Vampire Nocturnus" => {
            let j = playme!();
            top!("Forest");
            let p = size!(j);
            lacks!(j, Flying);
            top!(black);
            assert_eq!(size!(j), p + 2);
            has!(j, Flying);
        }
        "Verge Rangers" => {
            playme!();
            let k = top!("Mountain");
            assert!(!can!(k));
            addfoe!("Forest");
            assert!(can!(k));
        }
        "Villainous Ogre" => {
            let j = playme!();
            assert!(!has_act(&g, j));
            own!("Rune-Scarred Demon");
            assert!(has_act(&g, j));
        }
        "Voltaic Whip" => {
            equip!(bear);
            let l = lifeof!(A);
            swing!(bear);
            assert_eq!(handsize!(), 1);
            assert_eq!(lifeof!(A), l - 1);
        }
        "Voq, Torchbearer" => {
            let x = gy!("Rumbling Baloth");
            let j = copyas!(x);
            assert!(subtype(&g, j, "Klingon") && subtype(&g, j, "Spy"));
        }
        "Voracious Typhon" => {
            gy!("Forest");
            gy!("Forest");
            let j = gy!(n);
            assert!(can!(j));
            play(&mut g, j);
            assert_eq!(plus(&g, find(&g, A, n)), 3);
        }
        "Waxen Shapethief" => {
            let j = copyas!(bear);
            body!(j, 2, 2);
            assert!(subtype(&g, j, "Bear"));
        }
        "Web-Shooters" => {
            equip!(bear);
            has!(bear, Reach);
            attack(&mut g, &[bear], B);
            assert!([foe, drake, his].iter().any(|&x| g.obj(x).tapped));
        }
        "White Mage's Staff" => {
            let j = playme!();
            let x = g.obj(j).attached_to.unwrap();
            enable!(x);
            body!(x, 2, 2);
            let l = lifeof!(A);
            swing!(x);
            assert_eq!(lifeof!(A), l + 1);
        }
        "Wingrattle Scarecrow" => {
            let j = playme!();
            lacks!(j, Flying);
            own!(blue);
            has!(j, Flying);
            own!(black);
            has!(j, Persist);
        }
        "Witches' Eye" => {
            equip!(bear);
            let a = acts!(bear)
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            act(&mut g, a);
            advance(&mut g, None, |t| {
                matches!(t.pending(), Decision::Arrange { .. }) || quiet(t)
            });
            assert!(!quiet(&g));
            pass(&mut g);
        }
        "Wolfhunter's Quiver" => {
            equip!(bear);
            activate(&mut g, bear, &[Object(foe)]);
            assert_eq!(g.obj(foe).damage, 1);
        }
        "Wrecking Ball Arm" => {
            equip!(bear);
            body!(bear, 7, 7);
            assert!(!g.can_block(drake, bear) && g.can_block(foe, bear));
        }
        "Wulfgar of Icewind Dale" => {
            let j = playme!();
            enable!(j);
            let p = size!(j);
            attack(&mut g, &[j], B);
            assert_eq!(size!(j), p + 2);
        }
        "Yarok, the Desecrated" => {
            playme!();
            enters!("Elvish Visionary");
            assert_eq!(handsize!(), 2);
        }
        "Yawgmoth's Agenda" => {
            let c = gy!(red);
            playme!();
            let x = gy!("Forest");
            assert!(can!(x) && !can!(c));
            turn_a(&mut g);
            assert!(can!(c));
            play(&mut g, c);
            find(&g, A, red);
        }
        "Zombie Master" => {
            let x = own!(black);
            playme!();
            assert!(has_act(&g, x));
            assert!(!g.can_block(foe, x));
        }
        _ => panic!("missing static scenario {n}"),
    }
}
