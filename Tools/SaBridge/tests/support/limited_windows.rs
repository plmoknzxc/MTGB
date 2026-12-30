use super::*;
use mtg_engine::decision::Purpose;

fn choose(g: &mut Game, effect: impl Fn(&Game, bool)) {
    assert!(matches!(g.pending(), Decision::PickOptions { player:A, purpose:Purpose::Optional, .. }));
    for take in [false,true] {
        let mut t = g.clone();
        t.submit(A,Action::PickOptions { picks: vec![usize::from(!take)] }).unwrap();
        effect(&t,take);
    }
}

fn mana(g: &mut Game, seat: PlayerId, src: ObjectId) {
    let action = g.legal_mana_actions(seat,&|id| id==src).into_iter()
        .find(|a| matches!(a,Action::ActivateMana{..})).unwrap();
    g.submit(seat,action).unwrap();
}

fn effect_source(db:&mut CardDb, p:&Printing, seat:PlayerId, hand:&str, land:&str) -> Game {
    scenario::build(db,&serde_json::from_value(json!({
        "name":p.name,"players":[
            {"battlefield":[p.name,land],"hand":[hand],"library":["Forest","Forest","Forest"]},
            {"battlefield":[land],"hand":[hand],"library":["Island","Island","Island"]}],
        "start":{"turn":4,"active":seat.0,"phase":"main1"}
    })).unwrap()).unwrap()
}

fn tutor(db:&mut CardDb,p:&Printing) {
    let library=["Forest","Mana Confluence",BEAR,RELIC,RITE,GAIN,TAP,"Holy Strength",
                 "Bonesplitter","Teferi, Hero of Dominaria","Isamaru, Hound of Konda"];
    let plain = p.chain.unwrap().target=="Tutor";
    let expected:&[usize]=match p.name {
        "Demonic Tutor"|"Diabolic Tutor"=>&[0,1,2,3,4,5,6,7,8,9,10],
        "Lay of the Land"=>&[0],"Sylvan Scrying"=>&[0,1],
        "Eladamri's Call"=>&[2,10],"Fabricate"=>&[3,8],
        "Idyllic Tutor"=>&[4,7],"Solve the Equation"=>&[5,6],
        "Steelshaper's Gift"=>&[8],"Call the Gatewatch"=>&[9],
        "Time of Need"=>&[10],"Open the Armory"=>&[7,8],
        _=>panic!("unknown library filter")
    };
    let mut g=scenario::build(db,&serde_json::from_value(json!({
        "name":p.name,"players":[
            {"battlefield":["Forest","Plains","Plains","Swamp","Swamp","Island","Island"],
             "hand":[p.name],"library":library},
            {"library":["Island"]}],"start":{"turn":3,"active":0,"phase":"main1"}
    })).unwrap()).unwrap();
    play(&mut g,A,None);
    resolve(&mut g);
    let Decision::PickCards {player:A, purpose:Purpose::Search, options,min,max:1,..}=g.pending()
        else {panic!("{:?}",g.pending())};
    // SA b49fb2d allows failure on any hidden search. The room enforces
    // the one-card minimum for unrestricted tutors, tested on both workers.
    assert_eq!(min,0);
    assert_eq!(options.len(),expected.len());
    for (i,n) in library.iter().enumerate() {
        assert_eq!(options.iter().any(|&id|g.obj(id).card.name==*n),expected.contains(&i),"{n}");
    }
    let skip=Action::PickCards{cards:vec![]};
    if !plain {
        let mut failed=g.clone();
        failed.submit(A,skip).unwrap();
        assert_eq!(failed.player(A).library.len(),library.len());
        assert!(failed.player(A).hand.is_empty());
    }
    for id in options {
        let mut t=g.clone();
        t.submit(A,Action::PickCards{cards:vec![id]}).unwrap();
        assert!(t.stack.is_empty());
        assert_eq!(t.player(A).library.len(),library.len()-1);
        assert_eq!(t.player(A).hand.len(),1);
        assert_eq!(t.obj(t.player(A).hand[0]).moved_from,Some(id));
    }
}

pub(super) fn verify(db:&mut CardDb,p:&Printing) {
    let case=p.chain.unwrap().target;
    if matches!(case,"Falcon"|"DeathMana"|"Haven"|"HalfMill"|"Specter"|"Slag"|"Reckon"|"Gnaw"|"RingBlack"|"VoidStalker"|"Captain"|"InvokeAngel"|"FlyerCost"|"Bless"|"Primadox"|"Benediction"|"ManaSliver"|"Sleep"|"Giant"|"Clone"|"Wall"|"GhoulBack"|"Boar"|"Fight"|"RingWhite"|"Apostle"|"Birth"|"Hauler"|"Maulhorn"|"WildGuess"|"Fortify"|"Clay"|"Odric"|"Garruk"|"Witch"|"Execute"|"Fury"|"Krenko"|"Clock"|"Court"|"Shade"|"Raider"|"Wurm"|"Wishes"|"StaffRed"|"StaffBlue"|"StaffGreen"|"StaffWhite"|"PreventSource"|"Seraph"|"Newt"){return classic::verify(db,p);}
    if matches!(case,"SmallBlock"|"StealCounter"|"RingBlue"|"TripleTap"|"AttackTap"|"TapAura"|"SplitThree"|"EndBeast"|"MultiDryad"|"GreenFlash"|"CatAttach"|"EnterTapped"|"StaffBlack"|"PermanentLife"|"ForestWolf"|"ForceLarge"|"IslandSlip"|"HandExile"|"PowerSap"|"SacRegen"|"ColorTeam"|"DeadReturn"|"EquipCurse"){return opponents::verify(db,p);}
    if matches!(case,"ShellLock"|"ArcticBoost"|"ShelterAll"|"AirStomp"|"Bottle"|"ServantSwitch"|"SpyReveal"|"OrderTop"|"EdictSingle"|"JaceMemory"|"QuickenNext"|"EdictEach"|"SelfStrike"|"ExileBurn"|"ReanimateOwn"|"DrawDiscardOwn"|"ThiefDraw"|"PaidDraw"|"HandLoss"|"RallyUntap"){return rochester::verify(db,p);}
    if matches!(case,"Islands5"|"TapRuin"|"LureAttack"|"Retarget"|"Pox"|"CombatDraw"|"ColorBurn"|"DiscardZombie"|"CopySpell"|"AttackXR"){return second_pair::verify(db,p);}
    if matches!(case,"NoBlock"|"Vampire"|"Crown"|"Shift"|"SelfUntap"|"Ghoul"|"XEntry"|"Veil"|"Collapse"|"ElfMana"|"Explore"|"MustSwing"|"TapIn"|"LootTap"|"PreventNext"|"Loot"|"Rat"|"NeedsIsland"|"SlipTarget"|"SoloBlock"|"PingBoth"|"Slip"|"EntryMana"|"Cradle"|"DoubleLoot"|"EndBounce"|"BounceSelf"|"AttackSurveil"|"OptionalLoot"|"DeathReturn"|"DrainDamage"|"FrostTap"|"DisableBlock"|"Connive"|"SnowSlip"|"SnowLoot"|"Bazaar"|"PhyrexianSlip"){return second_pair::verify(db,p);}
    if matches!(case,"Ring"|"Angel"|"FreezeTwo"|"Freeze"|"Throw"|"Tunneler"|"Bypass"|"DamageMill"|
        "HandPick"|"Prevent"|"Shield"|"RegenAura"|"Web"|"Satchel"|"CatchUp") {return pick_two::verify(db,p);}
    if matches!(case,"Tutor"|"RevealTutor") {return tutor(db,p);}
    if case=="ColorLife" {
        let (spell,land)=match p.name {
            "Angel's Feather"=>("Eager Cadet","Plains"), "Kraken's Eye"=>("Fugitive Wizard","Island"),
            "Demon's Horn"=>("Typhoid Rats","Swamp"),"Dragon's Claw"=>("Raging Goblin","Mountain"),
            "Wurm's Tooth"=>("Llanowar Elves","Forest"), _=>unreachable!()
        };
        for actor in [A,B] {
            let mut other=effect_source(db,p,actor,"Memnite",land);
            play(&mut other,actor,None);
            assert_eq!(other.stack.len(),1);
            let mut g=effect_source(db,p,actor,spell,land);
            play(&mut g,actor,None);
            assert_eq!(g.stack.len(),2);
            resolve(&mut g);
            choose(&mut g,|t,take|{
                assert_eq!(t.player(A).life,20+i32::from(take));
                assert_eq!(t.player(B).life,20);
                assert_eq!(t.stack.len(),1);
            });
        }
        return;
    }
    if case=="Seeker" || case=="Barbs" {
        for actor in [A,B] {
            let mut g=effect_source(db,p,actor,"Memnite","Island");
            if case=="Seeker" {
                play(&mut g,actor,None);
                resolve(&mut g);
                if actor==A {assert!(g.stack.is_empty()); continue;}
                resolve(&mut g);
                choose(&mut g,|t,take| {
                    assert_eq!(t.player(B).life,20-i32::from(take));
                    assert_eq!(t.player(A).life,20);
                });
            } else {
                let land=find(&g,"Island",actor);
                mana(&mut g,actor,land);
                assert_eq!(g.stack.len(),1);
                resolve(&mut g);
                for s in [A,B] {assert_eq!(g.player(s).life,20-i32::from(s==actor));}
            }
        }
        return;
    }
    if case=="DrawMill" {
        for actor in [A,B] {
            let mut g=effect_source(db,p,actor,CANTRIP,"Island");
            play(&mut g,actor,None);
            resolve(&mut g);
            if actor==B {assert!(g.stack.is_empty());continue;}
            let Decision::PickTargets{options,..}=g.pending() else {panic!("{:?}",g.pending())};
            for who in [A,B] {
                assert!(options.contains(&Target::Player(who)));
                let mut t=g.clone();
                t.submit(A,Action::PickTargets{targets:vec![Target::Player(who)]}).unwrap();
                resolve(&mut t);
                choose(&mut t,|game,take|for seat in [A,B] {
                    let amt=usize::from(take && seat==who);
                    assert_eq!(game.player(seat).library.len()+amt,g.player(seat).library.len());
                    assert_eq!(game.player(seat).graveyard.len(),g.player(seat).graveyard.len()+amt);
                });
            }
        }
        return;
    }
    if case=="ArborUntap" {
        let mut g=effect_source(db,p,A,"Memnite","Forest");
        let elf=find(&g,p.name,A);
        let forest=find(&g,"Forest",A);
        mana(&mut g,A,forest);
        let actions=g.legal_actions_of_card(A,elf);
        assert_eq!(actions.len(),2);
        let a=actions.into_iter().find(|a|matches!(a,Action::Activate{choices,..}
            if choices.targets.iter().flatten().any(|t| *t==Target::Object(forest)))).unwrap();
        g.submit(A,a).unwrap();
        assert!(g.obj(elf).tapped && g.obj(forest).tapped);
        resolve(&mut g);
        assert!(!g.obj(forest).tapped && g.obj(elf).tapped);
        return;
    }
    let mut g=setup(db,p,A,p.name,true);
    let target=find(&g,RIDER,B);
    let src=g.player(A).hand[0];
    match case {
        "Harvest"|"ForestCount"=>{
            for extras in [0,3] {
                let fields=[vec!["Island";4],vec!["Forest";extras],vec!["Forest"]].concat();
                let mut t=scenario::build(db,&serde_json::from_value(json!({
                    "name":p.name,"players":[
                        {"battlefield":fields,"hand":[p.name],"library":["Forest"]},
                        {"battlefield":["Forest","Forest","Island"],"library":["Island"]}],
                    "start":{"turn":4,"active":0,"phase":"main1"}
                })).unwrap()).unwrap();
                play(&mut t,A,None);
                resolve(&mut t);
                assert_eq!(t.player(A).life,20+extras as i32+if case=="Harvest"{5}else{3});
                assert_eq!(t.player(B).life,20);
            }
        }
        "Extra"|"ExtraTarget"=>{
            let turns=if p.name=="Time Stretch"{2}else{1};
            let targeted=case=="ExtraTarget";
            assert_eq!(g.check_action(A,&Action::cast(src,vec![Target::Player(B)])).is_ok(),targeted);
            for recipient in [A,B] {
                if !targeted && recipient==B {continue;}
                let mut t=g.clone();
                t.submit(A,Action::cast(src, if targeted{vec![Target::Player(recipient)]}else{vec![]})).unwrap();
                resolve(&mut t);
                for step in 1..=turns+2 {
                    advance(&mut t, |s| s.turn==4+step && s.step==Step::Main1);
                    assert_eq!(t.active,if step<=turns {recipient} else if step==turns+1 {B}else{A});
                }
            }
        }
        "Stonehorn"=>{
            play(&mut g,A,None);
            resolve(&mut g);
            if let Decision::PickTargets{options,..}=g.pending(){
                assert_eq!(options,vec![Target::Player(B)]);
                g.submit(A,Action::PickTargets{targets:options}).unwrap();
            }
            resolve(&mut g);
            let mut attacks=vec![];
            for _ in 0..180 {
                if g.turn==8 {break;}
                if matches!(g.pending(),Decision::DeclareAttackers{..}) { attacks.push(g.turn); }
                let (actor,a)=scenario::default_answer(&g).unwrap();
                g.submit(actor,a).unwrap();
            }
            assert_eq!(attacks,vec![4,6,7]);
        }
        "Borrow"|"BurnBoth"=>{
            let recoil=matches!(p.name,"Char"|"Psionic Blast");
            assert_eq!(g.check_action(A,&Action::cast(src,vec![Target::Player(B)])).is_ok(),recoil);
            if recoil {
                let mut face=g.clone();
                face.submit(A,Action::cast(src,vec![Target::Player(B)])).unwrap();
                resolve(&mut face);
                assert_eq!((face.player(A).life,face.player(B).life),(18,16));
            }
            std::sync::Arc::make_mut(&mut g.objects[target.0 as usize]).tapped=true;
            play(&mut g,A,Some(target));
            let mut gone=g.clone();
            gone.submit(A,Action::Pass).unwrap();
            play(&mut gone,B,Some(target));
            resolve(&mut gone);
            if !gone.stack.is_empty(){resolve(&mut gone);}
            assert_eq!((gone.player(A).life,gone.player(B).life),(20,20));
            assert!(!gone.battlefield.contains(&target));
            resolve(&mut g);
            if case=="Borrow" {
                assert_eq!(g.obj(target).controller,A);
                assert!(!g.obj(target).tapped);
                advance(&mut g,|s|matches!(s.pending(),Decision::DeclareAttackers{..}));
                assert!(g.attack_candidates().contains(&target));
                assert_eq!(format!("{:?}",g.card_view(target).keywords).contains("Trample"),p.name=="Traitorous Blood");
                advance(&mut g,|s|s.turn==5 && s.step==Step::Main1);
                assert_eq!(g.obj(target).controller,B);
                assert!(!format!("{:?}",g.card_view(target).keywords).contains("Haste"));
            } else {
                let first=p.name=="First Volley";
                assert_eq!(g.card_view(target).damage,if first{1}else{4});
                assert_eq!(g.player(A).life,if recoil{18}else{20});
                assert_eq!(g.player(B).life,if recoil{20}else if first{19}else{18});
            }
        }
        _=>panic!("unknown Limited window {case}")
    }
}
