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

macro_rules! exert {($focus:expr)=>{{
 let j=playme!();enable!(j);tap(&mut g,bear);
 advance(&mut g,None,|t|matches!(t.pending(),Decision::DeclareAttackers{..}));
 act(&mut g,Action::DeclareAttackers{attackers:vec![(j,Player(B))]});
 for _ in 0..20 {
 if quiet(&g) {break}
 let a=match g.pending(){Decision::PickOptions{..}=>Action::yes(true), Decision::PickTargets{options,..} if options.contains(&$focus)=>Action::PickTargets{targets:vec![$focus]}, Decision::PickCards{options,..} if options.iter().any(|&x|Object(x)==$focus)=>Action::PickCards{cards:options.into_iter().filter(|&x|Object(x)==$focus).collect()},_=>mtg_engine::scenario::default_answer(&g).unwrap().1};
 act(&mut g,a);
 }
 j
}}}
macro_rules! limit {($k:expr)=>{{
 let c=own!("Wind Drake"); enable!(c); playme!();
 advance(&mut g,None,|g|matches!(g.pending(),Decision::DeclareAttackers{..}));
 let ids=g.attack_candidates();let df=g.attack_defenders(A);let a=[bear,mine,c].map(|x|(x,Player(B)));
 assert!(g.check_attackers(&ids,&df,&a[..$k]).is_ok());assert!(g.check_attackers(&ids,&df,&a[..$k+1]).is_err());
}}}
macro_rules! job {()=>{{let j=playme!();let t=g.obj(j).attached_to.unwrap();assert!(tokens(&g,A).contains(&t)&&subtype(&g,t,"Hero"));t}}}
macro_rules! foe_turn {()=>{step(&mut g,B,Step::Main1)}}
macro_rules! foehand {($x:expr)=>{putat!(B,$x,Hand)}}
macro_rules! avail {($x:expr)=>{has_act(&g,$x)}}
macro_rules! wait {()=>{advance(&mut g,None,|t|quiet(t)|| !matches!(t.pending(),Decision::Priority{..}))}}
macro_rules! yesno {($x:expr)=>{{wait!();act(&mut g,Action::yes($x));}}}
macro_rules! shockable {($x:expr)=>{{let sh=hand!("Shock");target!(sh,$x)}}}
macro_rules! dies {($x:expr)=>{spell(&mut g,db,A,"Murder",vec![Object($x)])}}
macro_rules! other {($x:expr)=>{{let o=putat!(B,$x,Hand);cast(&mut g,o,vec![]);find(&g,B,$x)}}}
macro_rules! empty {()=>{{g.players[0].library.clear();g.refresh();}}}
macro_rules! crew {()=>{{let j=playme!();let v=own!("Renegade Freighter");tap(&mut g,bear);tap(&mut g,mine);activate(&mut g,v,&[]);assert!(g.obj(j).tapped&&g.chars(v).is(CardType::Creature));}}}
macro_rules! cage {()=>{{let c=gy!("Think Twice");assert!(can!(c));playme!();assert!(!can!(c));let j=g.player(A).graveyard[0];spell(&mut g,db,A,"Reanimate",vec![Object(j)]);assert!(g.player(A).graveyard.contains(&j));}}}
macro_rules! incoming {($x:expr,$p:expr)=>{{let c=$x;playme!();foe_turn!();advance(&mut g,None,|t|matches!(t.pending(),Decision::DeclareAttackers{..}));act(&mut g,Action::DeclareAttackers{attackers:vec![(c,Player(A))]});combat(&mut g);assert_eq!(lifeof!(A),$p);}}}
macro_rules! draw2 {()=>{spell(&mut g,db,A,"Divination",vec![])}}
macro_rules! opt_attack {($target:expr)=>{{advance(&mut g,None,|t|matches!(t.pending(),Decision::DeclareAttackers{..}));act(&mut g,Action::DeclareAttackers{attackers:vec![(bear,Player(B))]});for _ in 0..16 {if quiet(&g){break};let a=match g.pending(){Decision::PickOptions{..}=>Action::yes(true),Decision::PickTargets{options,..} if options.contains(&$target)=>Action::PickTargets{targets:vec![$target]},_=>mtg_engine::scenario::default_answer(&g).unwrap().1};act(&mut g,a);}}}}

    match n {
        "Abundance" => {playme!();top!("Island");top!("Shock");let h=handsize!();let hand_id=hand!("Divination");act(&mut g,Action::cast(hand_id,vec![]));yesno!(true);pass(&mut g);assert!(g.player(A).hand.iter().any(|&x|g.obj(x).card.name=="Island"));assert!(handsize!()>h);}
        "Aeve, Progenitor Ooze" => {enters!("Memnite");playme!();let t=tokens(&g,A);assert_eq!(t.len(),1);assert_eq!(g.battlefield.iter().filter(|&&j|g.obj(j).card.name==n).map(|&x|plus(&g,x)).sum::<i32>(),1);}
        "Agent of the Shadow Thieves" => {let c=leader!();enable!(c);playme!();attack(&mut g,&[c],B);has!(c,Indestructible,Deathtouch);assert_eq!(plus(&g,c),1);}
        "Ahn-Crop Champion" => {exert!(Object(foe));assert!(!g.obj(bear).tapped);}
        "Ahn-Crop Crasher" => {let c=exert!(Object(foe));has!(c,Haste);assert!(!g.can_block(foe,c));}
        "Alhammarret, High Arbiter" => {let c=foehand!(black);playme!();foe_turn!();assert!(!casting(&g,B,c));}
        "Alpine Moon" => {let c=addfoe!("Darksteel Citadel");has!(c,Indestructible);naming!("Darksteel Citadel");lacks!(c,Indestructible);}
        "Anointed Peacekeeper" => {let c=foehand!("Runeclaw Bear");act(&mut g,Action::cast(src,vec![]));wait!();if seats>2{act(&mut g,Action::PickOptions{picks:vec![0]});wait!();}act(&mut g,Action::NameCard{name:"Runeclaw Bear".into()});pass(&mut g);assert_eq!(due!(c),4);}
        "Astrologian's Planisphere" => {let t=job!();assert!(subtype(&g,t,"Wizard"));hit!(B);assert_eq!(plus(&g,t),1);}
        "Awesome Presence" => {enchant!(bear);attack(&mut g,&[bear],B);assert_eq!(g.block_tax(&[(foe,bear)]).mana_value(),3);}
        "Bear Umbra" => {let c=enchant!(bear);body!(bear,4,4);tap(&mut g,land);attack(&mut g,&[bear],B);assert!(!g.obj(land).tapped);dies!(bear);assert!(inplay!(bear)&&!inplay!(c));}
        "Benevolent Unicorn" => {playme!();hit!(B);assert_eq!(lifeof!(B),39);shoot!(bear);assert!(inplay!(bear));}
        "Black Mage's Rod" => {let c=job!();body!(c,2,1);assert!(subtype(&g,c,"Wizard"));hit!(A);for i in 1..seats {assert_eq!(lifeof!(PlayerId(i as u8)),39);}}
        "Blinding Powder" => {let j=equip!(bear);attack(&mut g,&[bear],B);activate(&mut g,bear,&[]);assert_eq!(g.obj(j).attached_to,None);block(&mut g,foe,bear);combat(&mut g);assert!(inplay!(bear));}
        "Boot Nipper" => {let j=playme!();assert!(kw(&g,j,Deathtouch)^kw(&g,j,Lifelink));}
        "Brothers Yamazaki" => {let a=playme!();let src2=hand!(n);play(&mut g,src2);let b=at!(src2,Battlefield);assert!(inplay!(a)&&a!=at!(src2,Battlefield));body!(a,4,3);has!(b,Haste);}
        "Bruenor Battlehammer" => {playme!();let c=own!("Bonesplitter");let ct=ac(&g,A,c,0,vec![Object(bear)]);assert_eq!(ct,0);activate(&mut g,c,&[Object(bear)]);body!(bear,6,2);}
        "Burden of Proof" => {enchant!(bear);body!(bear,1,1);}
        "Camato Scout" => {let j=playme!();assert!(g.chars(j).keywords.iter().any(|k|matches!(k,Landwalk(s)if ["Island","Plains","Swamp","Forest","Mountain"].contains(&s.as_str()))));}
        "Cautery Sliver" => {let j=playme!();activate(&mut g,j,&[Player(B)]);assert_eq!(lifeof!(B),39);assert!(!inplay!(j));}
        "Caverns of Despair" => {limit!(2);}
        "Chamber of Manipulation" => {ready(&mut g,land);enchant!(land);ready(&mut g,land);hand!("Plains");activate(&mut g,land,&[Object(foe)]);assert_eq!(g.obj(foe).controller,A);next(&mut g);assert_eq!(g.obj(foe).controller,B);}
        "Champion of Rhonas" => {let c=hand!(red);exert!(Object(c));at!(c,Battlefield);}
        "Cho-Arrim Legate" => {addfoe!("Swamp");play_alt(&mut g,src);at!(src,Battlefield);}
        "Cid, Timeless Artificer" => {playme!();body!(mine,2,2);gy!(n);body!(mine,3,3);}
        "City on Fire" => {playme!();own!("Mountain");hit!(B);assert_eq!(lifeof!(B),34);}
        "Cloudspire Captain" => {let c=own!("Renegade Freighter");playme!();activate(&mut g,c,&[]);body!(c,5,4);}
        "Cloudsteel Kirin" => {let j=equip!(bear);has!(bear,Flying);assert!(!g.chars(j).is(CardType::Creature));life(&mut g,A,1);hit!(A);assert!(lifeof!(A)<1&&quiet(&g));}
        "Coalition Flag" => {enchant!(bear);assert!(subtype(&g,bear,"Flagbearer"));let c=foehand!("Shock");foe_turn!();assert!(target!(c,bear)&&!target!(c,mine));}
        "Combat Celebrant" => {exert!(Object(foe));assert!(!g.obj(bear).tapped);advance(&mut g,None,|t|matches!(t.pending(),Decision::DeclareAttackers{..}));assert_eq!(g.turn,5);}
        "Conformer Shuriken" => {equip!(bear);advance(&mut g,None,|t|matches!(t.pending(),Decision::DeclareAttackers{..}));act(&mut g,Action::DeclareAttackers{attackers:vec![(bear,Player(B))]});advance(&mut g,Some(Object(foe)),quiet);assert!(g.obj(foe).tapped);body!(bear,4,4);}
        "Consecrate Land" => {enchant!(land);has!(land,Indestructible);let c=hand!("Wild Growth");if target!(c,land){cast(&mut g,c,vec![Object(land)]);at!(c,Graveyard);}}
        "Conspiracy" => {choose(&mut g,src,"Elf");assert!(subtype(&g,bear,"Elf")&&!subtype(&g,bear,"Bear"));assert!(subtype(&g,mine,"Elf")&&!subtype(&g,foe,"Elf"));}
        "Corrupted Shapeshifter" => {let j=playme!();assert!(match pt(&g,j){(3,3)=>kw(&g,j,Flying),(2,5)=>kw(&g,j,Vigilance),(0,12)=>kw(&g,j,Defender),_=>false});}
        "Council of the Absolute" => {let c=hand!("Divination");let d=foehand!("Divination");naming!("Divination");assert_eq!(due!(c),1);foe_turn!();assert!(!casting(&g,B,d));}
        "Cursed Rack" => {playme!();assert_eq!((1..seats).filter(|&p|g.hand_size_limit(PlayerId(p as u8))==Some(4)).count(),1);}
        "Damping Engine" => {let c=hand!(red);let d=hand!("Forest");let e=hand!("Darksteel Ingot");let f=hand!("Glorious Anthem");let j=playme!();assert!(can!(c)&&can!(d));for _ in 0..3{own!("Memnite");}assert!(!can!(c)&&!can!(d)&&!can!(e)&&!can!(f));let h=hand!("Divination");assert!(can!(h));let n=g.battlefield.len();activate(&mut g,j,&[]);assert_eq!(g.battlefield.len(),n-1);assert!(inplay!(j));assert!(can!(c)&&can!(d)&&can!(e)&&can!(f));next(&mut g);step(&mut g,A,Step::Main1);assert!(!can!(c)&&!can!(d));}
        "Dan Lewis" => {let c=own!("Darksteel Ingot");let d=putat!(B,"Darksteel Ingot",Battlefield);let j=playme!();assert!(subtype(&g,c,"Equipment"));assert!(!subtype(&g,d,"Equipment")&&!subtype(&g,mine,"Equipment"));activate(&mut g,c,&[Object(bear)]);assert_eq!(g.obj(c).attached_to,Some(bear));body!(bear,3,2);activate(&mut g,c,&[Object(mine)]);body!(bear,2,2);body!(mine,2,1);exile!(j);assert!(!subtype(&g,c,"Equipment"));body!(mine,1,1);}
        "Daunting Defender" => {let c=own!("Dawning Purist");playme!();shoot!(c);assert!(inplay!(c));}
        "Dauntless Dourbark" => {let j=playme!();body!(j,4,4);lacks!(j,Trample);own!(n);body!(j,5,5);has!(j,Trample);}
        "Devoted Crop-Mate" => {let c=g.player(A).graveyard[0];exert!(Object(c));at!(c,Battlefield);}
        "Diligent Zookeeper" => {playme!();body!(bear,3,3);body!(foe,4,4);}
        "Dionus, Elvish Archdruid" => {let c=own!("Llanowar Elves");enable!(c);playme!();attack(&mut g,&[c],B);assert!(!g.obj(c).tapped);body!(c,2,2);}
        "Disruptor Flute" => {let c=hand!("Bonesplitter");let j=own!("Bonesplitter");naming!("Bonesplitter");assert_eq!(due!(c),4);assert!(!avail!(j));}
        "Divine Presence" => {playme!();spell(&mut g,db,A,"Flame Slash",vec![Object(foe)]);assert!(inplay!(foe));assert_eq!(g.obj(foe).damage,3);hit!(B);assert_eq!(lifeof!(B),38);let c=own!("Rumbling Baloth");enable!(c);swing!(c);assert_eq!(lifeof!(B),35);}
        "Doc Aurlock, Grizzled Genius" => {let c=gy!("Chainer's Edict");let v=Choices{flashback:true,..Default::default()};let p=g.spell_cost(A,c,&v).mana_value();playme!();assert_eq!(g.spell_cost(A,c,&v).mana_value()+2,p);}
        "Doc Ock, Sinister Scientist" => {let j=playme!();let t=size!(j);assert_ne!(t,8);for _ in 0..6 {gy!("Forest");}body!(j,8,8);lacks!(j,Hexproof);own!(n);has!(j,Hexproof);}
        "Dodecapod" => {let c=foehand!("Mind Rot");foe_turn!();cast(&mut g,c,vec![Player(A)]);let j=at!(src,Battlefield);assert_eq!(plus(&g,j),2);}
        "Domesticated Mammoth" => {g.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(mtgb_sa::catalog_db(&[]))));let j=playme!();enable!(j);assert!(g.battlefield.iter().any(|&x|g.obj(x).token && g.obj(x).card.name=="Pacifism" && g.obj(x).attached_to==Some(j)));assert!(!swings(&g,j)&&!g.obj(j).tapped&&g.sidelined(j));}
        "Dominion Saboteur" => {up!(bear,2);let j=copyas!(bear);body!(j,4,4);assert_eq!(plus(&g,j),2);}
        "Dragon Hunter" => {let c=addfoe!("Shivan Dragon");let j=playme!();assert!(g.can_block(j,c)&&!g.can_block(j,drake));}
        "Dual Casting" => {enchant!(bear);let c=hand!("Shock");act(&mut g,Action::cast(c,vec![Player(B)]));let a=acts!(bear).find(|a|matches!(a,Action::Activate{..})).unwrap();act(&mut g,a);advance(&mut g,Some(Player(B)),quiet);assert_eq!(lifeof!(B),36);}
        "Dueling Grounds" => {limit!(1);}
        "Duskwalker" => {let j=kick!();assert_eq!(plus(&g,j),2);has!(j,Fear);}
        "Emberhorn Minotaur" => {let j=exert!(Object(foe));body!(j,5,4);has!(j,Menace);}
        "Eon Hub" => {playme!();advance(&mut g,None,|t|t.turn==6&&quiet(t));assert_eq!(g.step,Step::Draw);}
        "Equinox" => {enchant!(land);ready(&mut g,land);let c=foehand!("Stone Rain");foe_turn!();act(&mut g,Action::cast(c,vec![Object(land)]));advance(&mut g,None,|t|t.pending().player()==Some(A));let a=acts!(land).find(|a|matches!(a,Action::Activate{..})).unwrap();act(&mut g,a);pass(&mut g);assert!(inplay!(land));}
        "Evil Twin" => {let j=copyas!(foe);enable!(j);activate(&mut g,j,&[Object(foe)]);assert!(!inplay!(foe));}
        "Extraction Integrant" => {playme!();has!(mine,Menace);attack(&mut g,&[mine],B);advance(&mut g,None,|t|matches!(t.pending(),Decision::DeclareBlockers{..}));act(&mut g,Action::DeclareBlockers{blocks:vec![(foe,mine),(drake,mine)]});pass(&mut g);body!(foe,3,3);body!(drake,1,1);}
        "Far Traveler" => {leader!();playme!();tap(&mut g,bear);advance(&mut g,Some(Object(bear)),|t|t.turn>5);assert_ne!(bear,find(&g,A,"Runeclaw Bear"));}
        "Felix Five-Boots" => {let c=own!("Thieving Magpie");enable!(c);playme!();swing!(c);assert_eq!(handsize!(),2);}
        "Ferocious Tigorilla" => {let j=playme!();assert!(kw(&g,j,Trample)^kw(&g,j,Menace));}
        "Firestorm Phoenix" => {let j=playme!();dies!(j);let h=at!(j,Hand);assert!(!can!(h));turn_a(&mut g);assert!(can!(h));}
        "Flycatcher Giraffid" => {let j=playme!();assert!(kw(&g,j,Vigilance)^kw(&g,j,Reach));}
        "Frenetic Sliver" => {let c=own!("Muscle Sliver");playme!();activate(&mut g,c,&[]);assert!(!inplay!(c));let v=g.obj(c).moved_to.unwrap();assert!(matches!(g.obj(v).zone,Exile|Graveyard));}
        "Gandalf the White" => {playme!();enters!("Filigree Familiar");assert_eq!(lifeof!(A),44);let c=hand!("Memnite");foe_turn!();step(&mut g,A,Step::Main1);assert!(can!(c));}
        "Ghired, Mirror of the Wilds" => {playme!();spell(&mut g,db,A,"Raise the Alarm",vec![]);let t=tokens(&g,A);activate(&mut g,bear,&[Object(t[0])]);assert_eq!(tokens(&g,A).len(),3);}
        "Ghostly Touch" => {enchant!(bear);advance(&mut g,None,|t|matches!(t.pending(),Decision::DeclareAttackers{..}));act(&mut g,Action::DeclareAttackers{attackers:vec![(bear,Player(B))]});advance(&mut g,Some(Object(foe)),quiet);assert!(g.obj(foe).tapped);}
        "Giant Ox" => {crew!();}
        "Gideon's Intervention" => {naming!("Shock");let c=foehand!("Shock");hit!(A);assert_eq!(lifeof!(A),40);foe_turn!();assert!(!casting(&g,B,c));}
        "Gisela, Blade of Goldnight" => {playme!();hit!(A);assert_eq!(lifeof!(A),39);own!("Mountain");hit!(B);assert_eq!(lifeof!(B),36);}
        "Glowcap Lantern" => {equip!(bear);let c=top!("Forest");attack(&mut g,&[bear],B);at!(c,Hand);}
        "Goddric, Cloaked Reveler" => {let c=playme!();lacks!(c,Flying);enters!("Memnite");has!(c,Flying);assert!(subtype(&g,c,"Dragon"));body!(c,4,4);activate(&mut g,c,&[]);body!(c,5,4);}
        "Graaz, Unstoppable Juggernaut" => {playme!();body!(bear,5,3);assert!(subtype(&g,bear,"Juggernaut")&&g.must_attack(bear));let c=addfoe!("Wall of Air");assert!(!g.can_block(c,bear));}
        "Grafdigger's Cage" => {cage!();}
        "Guardian Seraph" => {playme!();let c=foehand!("Shock");foe_turn!();cast(&mut g,c,vec![Player(A)]);assert_eq!(lifeof!(A),39);}
        "Guild Artisan" => {let j=leader!();enable!(j);playme!();attack(&mut g,&[j],B);assert_eq!(tokens(&g,A).len(),2);tok!("Treasure");}
        "Gust Walker" => {let j=exert!(Object(foe));body!(j,3,3);has!(j,Flying);}
        "Haunted One" => {let j=leader!();enable!(j);playme!();attack(&mut g,&[j],B);body!(j,4,2);has!(j,Undying);}
        "Hawkeye, Young Avenger" => {let j=playme!();hit!(B);assert_eq!(lifeof!(B),38-size!(j));}
        "Heat Wave" => {playme!();attack(&mut g,&[bear],B);assert!(!g.can_block(drake,bear));block(&mut g,foe,bear);combat(&mut g);assert_eq!(lifeof!(B),39);}
        "Helica Glider" => {let j=playme!();assert!(kw(&g,j,Flying)^kw(&g,j,FirstStrike));}
        "Henzie \"Toolbox\" Torre" => {playme!();let c=hand!("Rumbling Baloth");play_alt(&mut g,c);let j=at!(c,Battlefield);has!(j,Haste);next(&mut g);assert!(!inplay!(j));assert_eq!(handsize!(),1);}
        "Herald of Eternal Dawn" => {playme!();life(&mut g,A,1);hit!(A);assert_eq!(lifeof!(A),-1);}
        "Hipparion" => {let j=playme!();assert_eq!(g.block_tax(&[(j,foe)]).mana_value(),1);assert_eq!(g.block_tax(&[(j,drake)]).mana_value(),0);}
        "Hogaak, Arisen Necropolis" => {assert!(!can!(src));threshold!();own!(black);let c=gy!(n);play(&mut g,c);let j=at!(c,Battlefield);has!(j,Trample);assert!(g.obj(bear).tapped);}
        "Hollow Warrior" => {let j=playme!();enable!(j);attack(&mut g,&[j],B);assert!(g.obj(mine).tapped||g.obj(bear).tapped);}
        "Hooded Brawler" => {let j=exert!(Object(foe));body!(j,5,4);}
        "Hotshot Mechanic" => {crew!();}
        "Hullbreacher" => {playme!();let c=foehand!("Divination");foe_turn!();cast(&mut g,c,vec![]);assert_eq!(tokens(&g,A).len(),2);tok!("Treasure");}
        "Hyperion, Supreme Hero" => {playme!();hit!(A);assert_eq!(lifeof!(A),39);}
        "Impatient Iguana" => {let j=playme!();has!(j,Haste);assert!(swings(&g,j));let mut start=Game::new(seats,215);for p in 0..seats{let p=PlayerId(p as u8);for _ in 0..12{start.create_card(p,db.get("Forest").unwrap(),Library);}let first=if p==A||p==B{n}else{"Forest"};start.create_card(p,db.get(first).unwrap(),Library);start.set_fixed_opening_hand(p,vec![first.to_owned()]);}start.start(A,7);let card=match start.pending(){Decision::PickCards{player:B,purpose:Purpose::OpeningHand,options,min:0,max:1,..}=>options[0],d=>panic!("Unexpected opening choice {d:?}")};assert_eq!(start.obj(card).card.name,n);let mut decline=start.clone();let skipped=decline.submit(B,Action::PickCards{cards:vec![]}).unwrap();assert!(!skipped.iter().any(|e|matches!(e,mtg_engine::Event::Revealed{..})));assert_eq!((decline.first_player,decline.active),(A,A));let shown=start.submit(B,Action::PickCards{cards:vec![card]}).unwrap();assert!(shown.iter().any(|e|matches!(e,mtg_engine::Event::Revealed{player:B,cards}if cards==&[card])));assert_eq!((start.first_player,start.active),(B,B));assert_eq!(start.obj(card).zone,Hand);assert_eq!(start.pending().player(),Some(B));}
        "Infantry Shield" => {equip!(bear);has!(bear,Menace);attack(&mut g,&[bear],B);assert_eq!(tokens(&g,A).len(),2);combat(&mut g);next(&mut g);assert!(tokens(&g,A).is_empty());}
        "Inquisitor's Flail" => {equip!(bear);swing!(bear);assert_eq!(lifeof!(B),36);}
        "Island Sanctuary" => {playme!();advance(&mut g,None,|t|t.turn>5&&t.active==A&&!matches!(t.pending(),Decision::Priority{..}));act(&mut g,Action::yes(true));foe_turn!();assert!(!g.can_attack(foe,Player(A))&&g.can_attack(drake,Player(A)));}
        "Judoon Enforcers" => {playme!();foe_turn!();advance(&mut g,None,|g|matches!(g.pending(),Decision::DeclareAttackers{..}));let ids=g.attack_candidates();let df=g.attack_defenders(B);assert!(g.check_attackers(&ids,&df,&[(foe,Player(A)),(drake,Player(A))]).is_err());}
        "Karn, Argent Defender" => {playme!();enters!("Filigree Familiar");assert_eq!(lifeof!(A),40);}
        "Kavu Titan" => {let j=kick!();assert_eq!(plus(&g,j),3);has!(j,Trample);}
        "Konda's Banner" => {let j=leader!();let k=equip!(j);if target!(k,bear){activate(&mut g,k,&[Object(bear)]);}assert_eq!(g.obj(k).attached_to,Some(j));body!(j,4,4);}
        "Kunoros, Hound of Athreos" => {cage!();}
        "Kyren Legate" => {play_alt(&mut g,src);let j=at!(src,Battlefield);has!(j,Haste);}
        "Laboratory Maniac" => {playme!();empty!();let c=hand!("Divination");act(&mut g,Action::cast(c,vec![]));advance(&mut g,None,|t|t.pending().player().is_none());assert!(matches!(g.pending(),Decision::GameOver{winners}if winners==vec![A]));}
        "Lavabrink Venturer" => {let c=playme!();let x=hand!("Shock");let y=hand!("Giant Growth");assert_eq!(target!(x,c),target!(y,c));let z=hand!("Doom Blade");assert_ne!(target!(x,c),target!(z,c));}
        "Living Conundrum" => {let j=playme!();body!(j,2,5);has!(j,Hexproof);lacks!(j,Flying,Vigilance);empty!();body!(j,10,10);let c=hand!("Divination");let h=handsize!();play(&mut g,c);at!(c,Graveyard);assert_eq!(handsize!(),h-1);body!(j,10,10);has!(j,Flying,Vigilance);let d=top!("Island");body!(j,2,5);let c=hand!("Divination");play(&mut g,c);at!(d,Hand);body!(j,10,10);}
        "Lost in Memories" => {enchant!(bear);body!(bear,3,3);swing!(bear);let c=g.player(A).graveyard[1];assert!(can!(c));play(&mut g,c);at!(c,Exile);}
        "Loxodon Smiter" => {let c=foehand!("Mind Rot");foe_turn!();cast(&mut g,c,vec![Player(A)]);at!(src,Battlefield);}
        "Magma Pummeler" => {xspell(&mut g,src,3);let c=find(&g,A,n);assert_eq!(plus(&g,c),3);own!("Mountain");let s=hand!("Shock");act(&mut g,Action::cast(s,vec![Object(c)]));advance(&mut g,Some(Player(B)),quiet);assert_eq!(plus(&g,c),1);assert_eq!(lifeof!(B),38);}
        "Mechanized Warfare" => {playme!();hit!(B);assert_eq!(lifeof!(B),37);}
        "Medic's Kitesail" => {equip!(bear);body!(bear,3,2);has!(bear,Flying);attack(&mut g,&[bear],B);assert_eq!(lifeof!(A),41);}
        "Mindwhip Sliver" => {let c=own!("Muscle Sliver");playme!();activate(&mut g,c,&[Player(B)]);assert_eq!(g.player(B).hand.len(),1);assert!(!inplay!(c));}
        "Minion of the Wastes" => {let mut high=g.clone();life(&mut high,A,81);act(&mut high,Action::cast(src,vec![]));advance(&mut high,None,|t|quiet(t)||!matches!(t.pending(),Decision::Priority{..}));assert!(matches!(high.pending(),Decision::PickNumber{player:A,min:0,max:81,..}),"{:?}",high.pending());act(&mut high,Action::PickNumber{n:72});pass(&mut high);let big=find(&high,A,n);assert_eq!(pt(&high,big),(72,72));assert_eq!(high.player(A).life,9);act(&mut g,Action::cast(src,vec![]));wait!();assert!(matches!(g.pending(),Decision::PickNumber{player:A,min:0,max:40,..}),"{:?}",g.pending());let mut zero=g.clone();act(&mut zero,Action::PickNumber{n:0});pass(&mut zero);assert_eq!(zero.player(A).life,40);assert!(zero.player(A).graveyard.iter().any(|&i|zero.obj(i).card.name==n));act(&mut g,Action::PickNumber{n:6});pass(&mut g);let j=find(&g,A,n);body!(j,6,6);has!(j,Trample);assert_eq!(lifeof!(A),34);}
        "Mocking Doppelganger" => {let j=copyas!(foe);body!(j,4,4);foe_turn!();assert!(g.must_attack(foe));}
        "Mockingbird" => {let j=copyas!(mine);body!(j,1,1);has!(j,Flying);assert!(subtype(&g,j,"Bird"));}
        "Mr. Spock, Science Officer" => {playme!();spell(&mut g,db,A,"Divination",vec![]);assert_eq!(handsize!(),4);}
        "Mul Daya Channelers" => {let c=playme!();top!(red);body!(c,5,5);top!("Island");body!(c,2,2);enable!(c);assert!(!g.mana_abilities_of(c).is_empty());}
        "Nazgûl Battle-Mace" => {equip!(bear);has!(bear,Menace,Deathtouch);attack(&mut g,&[bear],B);assert!(g.battlefield.iter().filter(|&&x|g.obj(x).controller==B).count()<18);}
        "Nef-Crop Entangler" => {let c=exert!(Object(foe));body!(c,3,3);has!(c,Trample);}
        "Notion Thief" => {playme!();let c=foehand!("Divination");foe_turn!();cast(&mut g,c,vec![]);assert_eq!(handsize!(),2);}
        "Oathsworn Knight" => {let c=playme!();assert_eq!(plus(&g,c),4);shoot!(c);assert_eq!(plus(&g,c),3);enable!(c);assert!(g.must_attack(c));}
        "Obstinate Familiar" => {playme!();let c=hand!("Divination");act(&mut g,Action::cast(c,vec![]));yesno!(true);yesno!(true);pass(&mut g);assert_eq!(handsize!(),0);}
        "Octopus Umbra" => {let j=enchant!(bear);body!(bear,8,8);opt_attack!(Object(foe));assert!([foe,his,drake].iter().any(|&x|g.obj(x).tapped));dies!(bear);assert!(!inplay!(j)&&inplay!(bear));}
        "Oketra's Avenger" => {let c=exert!(Object(foe));block(&mut g,foe,c);combat(&mut g);assert!(inplay!(c));}
        "Okina Nightwatch" => {let c=playme!();let z=size!(c);for _ in 0..3{hand!("Forest");}assert_eq!(size!(c),z+3);}
        "Opposition Agent" => {playme!();let c=foehand!("Demonic Tutor");foe_turn!();act(&mut g,Action::cast(c,vec![]));wait!();assert_eq!(g.pending().player(),Some(A));let x=*g.player(B).library.last().unwrap();advance(&mut g,Some(Object(x)),quiet);at!(x,Exile);}
        "Oppressive Rays" => {enchant!(bear);assert_eq!(g.attack_tax(bear,Player(B)).mana_value(),3);assert_eq!(g.block_tax(&[(bear,foe)]).mana_value(),3);}
        "Orbs of Warding" => {playme!();let c=foehand!("Shock");foe_turn!();assert!(!can_hit(&g,c,Player(A)));advance(&mut g,None,|t|matches!(t.pending(),Decision::DeclareAttackers{..}));act(&mut g,Action::DeclareAttackers{attackers:vec![(foe,Player(A))]});combat(&mut g);assert_eq!(lifeof!(A),37);}
        "Orzhov Pontiff" => {let j=playme!();assert!(size!(bear)==3||size!(foe)==3);dies!(j);at!(j,Exile);}
        "Phenax, God of Deception" => {let j=playme!();assert!(!g.chars(j).is(CardType::Creature));activate(&mut g,bear,&[Player(B)]);assert_eq!(g.player(B).library.len(),23);}
        "Plated Pegasus" => {playme!();hit!(B);assert_eq!(lifeof!(B),39);}
        "Pramikon, Sky Rampart" => {playme!();advance(&mut g,None,|t|matches!(t.pending(),Decision::DeclareAttackers{..}));let ids=g.attack_candidates();let df=g.attack_defenders(A);assert_eq!((1..seats).filter(|&p|g.check_attackers(&ids,&df,&[(bear,Player(PlayerId(p as u8)))]).is_ok()).count(),1);}
        "Protection of the Hekma" => {playme!();let c=foehand!("Shock");foe_turn!();cast(&mut g,c,vec![Player(A)]);assert_eq!(lifeof!(A),39);}
        "Proud Wildbonder" => {let j=playme!();enable!(j);attack(&mut g,&[j],B);block(&mut g,foe,j);combat(&mut g);assert_eq!(lifeof!(B),40-size!(j));}
        "Qasali Ambusher" => {foe_turn!();advance(&mut g,None,|t|matches!(t.pending(),Decision::DeclareAttackers{..}));act(&mut g,Action::DeclareAttackers{attackers:vec![(foe,Player(A))]});advance(&mut g,None,|t|quiet(t)&&t.pending().player()==Some(A));let pool=g.player(A).pool.counts().clone();play(&mut g,src);assert_eq!(g.player(A).pool.counts(),pool);at!(src,Battlefield);}
        "Rayami, First of the Fallen" => {let j=playme!();lacks!(j,Flying);shoot!(drake);at!(drake,Exile);has!(j,Flying);}
        "Razor Boomerang" => {let c=equip!(bear);activate(&mut g,bear,&[Player(B)]);at!(c,Hand);assert_eq!(lifeof!(B),39);}
        "Rem Karolus, Stalwart Slayer" => {playme!();hit!(A);hit!(B);assert_eq!((lifeof!(A),lifeof!(B)),(40,37));}
        "Rhet-Crop Spearmaster" => {let c=exert!(Object(foe));body!(c,4,1);has!(c,FirstStrike);}
        "Rime Transfusion" => {own!("Snow-Covered Island");enchant!(bear);body!(bear,4,3);activate(&mut g,bear,&[]);assert!(!g.can_block(foe,bear));}
        "Rock Jockey" => {let c=hand!("Forest");playme!();assert!(acts!(c).next().is_none());}
        "Sages of the Anima" => {playme!();for _ in 0..2{top!(red);top!(black);top!("Island");}spell(&mut g,db,A,"Divination",vec![]);assert_eq!(handsize!(),4);}
        "Samite Blessing" => {enchant!(bear);activate(&mut g,bear,&[Object(bear)]);assert!(g.obj(bear).tapped);}
        "Sanctuary Blade" => {equip!(bear);body!(bear,4,2);assert!(format!("{:?}",g.chars(bear).keywords).contains("Protection"));}
        "Sandstorm Crasher" => {exert!(Object(bear));assert_eq!(tokens(&g,A).len(),1);tok!("Bear");next(&mut g);assert!(tokens(&g,A).is_empty());}
        "Saprazzan Legate" => {play_alt(&mut g,src);let c=at!(src,Battlefield);has!(c,Flying);}
        "Scarlet Spider, Ben Reilly" => {tap(&mut g,bear);play_alt(&mut g,src);let j=at!(src,Battlefield);assert_eq!(plus(&g,j),2);at!(bear,Hand);}
        "Scheming Fence" => {let c=own!("Prodigal Sorcerer");enable!(c);act(&mut g,Action::cast(src,vec![]));advance(&mut g,Some(Object(c)),quiet);assert!(!avail!(c));let j=find(&g,A,n);enable!(j);activate(&mut g,j,&[Player(B)]);assert_eq!(lifeof!(B),39);}
        "Screaming Shield" => {equip!(bear);body!(bear,2,5);activate(&mut g,bear,&[Player(B)]);assert_eq!(g.player(B).library.len(),22);}
        "Seal of the Guildpact" => {playme!();let mut total=0;for c in ["Benalish Knight","Wind Drake","Walking Corpse","Goblin Piker","Runeclaw Bear"]{let x=hand!(c);let before=if c=="Wind Drake"||c=="Benalish Knight"{3}else{2};let cut=before-due!(x);assert!(cut<=1);total+=cut;}assert_eq!(total,2);let pair=hand!("Cloudblazer");assert_eq!(due!(pair),3);}
        "Security Bypass" => {enchant!(bear);top!("Wind Drake");attack(&mut g,&[bear],B);assert!(!g.can_block(foe,bear));combat(&mut g);assert_eq!(plus(&g,bear),1);}
        "Sharkey, Tyrant of the Shire" => {let c=addfoe!("Rogue's Passage");let j=playme!();enable!(j);assert!(target!(j,bear));foe_turn!();assert!(!target!(c,foe));}
        "Shield of the Avatar" => {equip!(bear);shoot!(bear);assert!(inplay!(bear));}
        "Shield of the Realm" => {equip!(bear);shoot!(bear);assert!(inplay!(bear));}
        "Shimmer" => {choose(&mut g,src,"Forest");has!(land,Phasing);}
        "Silent Arbiter" => {limit!(1);}
        "Sixth Sense" => {enchant!(bear);swing!(bear);assert_eq!(handsize!(),1);}
        "Sliver Weftwinder" => {let c=hand!("Muscle Sliver");playme!();assert!(handsize!()>1);play_alt(&mut g,c);at!(c,Battlefield);}
        "Spare Dagger" => {let j=equip!(bear);body!(bear,3,2);opt_attack!(Player(B));assert!(!inplay!(j));}
        "Sphere of Duty" => {incoming!(foe,38);}
        "Sphere of Grace" => {incoming!(addfoe!(black),40);}
        "Sphere of Law" => {playme!();hit!(A);assert_eq!(lifeof!(A),40);}
        "Sphere of Purity" => {incoming!(his,40);}
        "Sphere of Reason" => {incoming!(drake,40);}
        "Sphere of Truth" => {incoming!(addfoe!("Savannah Lions"),40);}
        "Supplementation Node" => {playme!();swing!(mine);assert_eq!(plus(&g,mine),1);}
        "Sword Coast Sailor" => {let c=leader!();enable!(c);playme!();attack(&mut g,&[c],B);assert!(!g.can_block(foe,c));}
        "Tah-Crop Elite" => {let j=exert!(Object(foe));body!(bear,3,3);has!(j,Flying);}
        "Tale of Katara and Toph" => {playme!();attack(&mut g,&[bear],B);assert_eq!(plus(&g,bear),1);}
        "Tapestry Warden" => {let c=own!("Horned Turtle");enable!(c);playme!();swing!(c);assert_eq!(lifeof!(B),36);}
        "Teferi's Ageless Insight" => {playme!();draw2!();assert_eq!(handsize!(),4);}
        "Temple Altisaur" => {let c=own!("Raptor Hatchling");up!(c,1);playme!();shoot!(c);assert!(inplay!(c));}
        "Teysa Karlov" => {let c=own!("Doomed Traveler");playme!();shoot!(c);assert_eq!(tokens(&g,A).len(),2);for j in tokens(&g,A){has!(j,Vigilance,Lifelink);}}
        "Thor, Asgard's Avenger" => {playme!();own!("Mountain");hit!(B);assert_eq!(lifeof!(B),37);}
        "Thought Reflection" => {playme!();own!("Island");draw2!();assert_eq!(handsize!(),4);}
        "Thran Portal" => {play(&mut g,src);let j=find(&g,A,n);assert!(g.obj(j).tapped);assert!(["Plains","Swamp","Forest","Island","Mountain"].iter().any(|s|subtype(&g,j,s)));ready(&mut g,j);let a=g.legal_mana_actions(A,&|id|id==j).into_iter().next().unwrap();act(&mut g,a);pass(&mut g);assert_eq!(lifeof!(A),39);}
        "Timber Paladin" => {let c=playme!();for k in 0..3{spell(&mut g,db,A,"Pacifism",vec![Object(c)]);let v=[3,5,10][k];body!(c,v,v);}has!(c,Vigilance,Trample);}
        "Tizerus Charger" => {threshold!();let c=gy!(n);play(&mut g,c);let j=at!(c,Battlefield);assert!(kw(&g,j,Flying)^ (plus(&g,j)==1));assert_eq!(gylen!(A),2);}
        "Tomorrow, Azami's Familiar" => {playme!();top!("Plains");top!("Mountain");top!("Forest");draw2!();assert_eq!(handsize!(),2);assert_eq!(g.player(A).library.len(),26);assert!(g.player(A).library[2..4].iter().all(|&j|matches!(g.obj(j).card.name.as_str(),"Forest"|"Plains"|"Mountain")));}
        "Torbran, Thane of Red Fell" => {playme!();own!("Mountain");hit!(B);assert_eq!(lifeof!(B),36);}
        "Traveling Chocobo" => {own!("Soul Warden");playme!();let c=top!("Birds of Paradise");let l=lifeof!(A);play(&mut g,c);at!(c,Battlefield);assert_eq!(lifeof!(A),l+2);let m=top!("Memnite");assert!(!can!(m));enters!("Memnite");assert_eq!(lifeof!(A),l+3);own!("Kazandu Nectarpot");let d=top!("Island");let l=lifeof!(A);play(&mut g,d);at!(d,Battlefield);assert_eq!(lifeof!(A),l+2);}
        "Treacherous Link" => {enchant!(bear);shoot!(bear);assert!(inplay!(bear));assert_eq!(lifeof!(A),38);}
        "Tribal Golem" => {let c=playme!();lacks!(c,Trample,Flying,Haste);own!("Rumbling Baloth");own!(red);own!(blue);own!(black);has!(c,Trample,Flying,Haste);assert!(avail!(c));}
        "Trickster's Elk" => {let a=acts!(src).find(|a|matches!(a,Action::Cast{choices,..}if choices.bestow&&choices.targets.iter().flatten().any(|&x|x==Object(drake)))).unwrap();act(&mut g,a);pass(&mut g);body!(drake,3,3);lacks!(drake,Flying);assert!(subtype(&g,drake,"Elk"));}
        "Type-03 Borg Vessel" => {let c=playme!();let v=hand!("Bonesplitter");assert_eq!(due!(v),0);charge(&mut g,c,7);has!(c,Flying);play(&mut g,v);tok!("Borg");}
        "Uba Mask" => {playme!();let x=top!(red);draw2!();let c=at!(x,Exile);assert!(can!(c));play(&mut g,c);at!(c,Battlefield);}
        "Unable to Scream" => {enchant!(drake);body!(drake,0,2);lacks!(drake,Flying);assert!(subtype(&g,drake,"Toy")&&g.chars(drake).is(CardType::Artifact));}
        "Urborg Lhurgoyf" => {let c=kick!();assert!(gylen!(A)>=5);let p=g.player(A).graveyard.iter().filter(|&&j|g.chars(j).is(CardType::Creature)).count() as i32;body!(c,p,p+1);}
        "Urza's Armor" => {playme!();hit!(A);assert_eq!(lifeof!(A),39);}
        "Valko Indorian" => {let c=own!("Phyrexian Walker");playme!();has!(c,Menace,Lifelink);lacks!(bear,Menace,Lifelink);}
        "Verdant Embrace" => {enchant!(bear);body!(bear,5,5);foe_turn!();tok!("Saproling");turn_a(&mut g);assert_eq!(tokens(&g,A).len(),seats);}
        "Veteran Soldier" => {let c=leader!();enable!(c);playme!();attack(&mut g,&[c],B);assert_eq!(tokens(&g,A).len(),seats-1);tok!("Soldier");}
        "Vizier of Many Faces" => {let c=copyas!(foe);body!(c,4,4);dies!(c);let h=at!(c,Graveyard);turn_a(&mut g);let a=acts!(h).find(|a|matches!(a,Action::Activate{..})).unwrap();act(&mut g,a);advance(&mut g,Some(Object(foe)),quiet);assert!(tokens(&g,A).iter().any(|&j|subtype(&g,j,"Zombie")));}
        "Vnwxt, Verbose Host" => {playme!();assert_eq!(g.hand_size_limit(A),None);for _ in 0..3{hit!(B);turn_a(&mut g);}let h=handsize!();draw2!();assert_eq!(handsize!(),h+4);}
        "Voidpouncer" => {own!("Wastes");let j=kick!();assert_eq!(plus(&g,j),2);has!(j,Haste,Trample);}
        "Voidstone Gargoyle" => {let c=own!("Bonesplitter");let d=hand!("Bonesplitter");naming!("Bonesplitter");assert!(!avail!(c)&&!can!(d));}
        "Vortex Runner" => {let c=playme!();body!(c,3,3);enable!(c);attack(&mut g,&[c],B);assert!(!g.can_block(foe,c));}
        "Well Rested" => {enchant!(bear);tap(&mut g,bear);turn_a(&mut g);assert_eq!(plus(&g,bear),2);assert_eq!(lifeof!(A),42);assert_eq!(handsize!(),2);}
        "Wilt-Leaf Liege" => {let c=foehand!("Mind Rot");foe_turn!();cast(&mut g,c,vec![Player(A)]);at!(src,Battlefield);body!(bear,3,3);}
        "Wood Elemental" => {act(&mut g,Action::cast(src,vec![]));yesno!(true);wait!();let cards=g.battlefield.iter().copied().filter(|&x|subtype(&g,x,"Forest")&&!g.obj(x).tapped&&g.obj(x).controller==A).collect::<Vec<_>>();let t=cards.len()as i32;assert!(t>0);act(&mut g,Action::PickCards{cards});pass(&mut g);let j=find(&g,A,n);body!(j,t,t);}
        _=>panic!("missing static scenario {n}"),
    }
}
