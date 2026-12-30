use super::*;

fn setup_land(db:&mut CardDb,p:&Printing, own:&[&str], theirs:&[&str], play:bool)->Game {
    let mut fields=own.to_vec();
    if !play {fields.push(p.name);}
    let hand=if play {vec![p.name]} else {vec![]};
    let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,
        "players":[{"battlefield":fields,"hand":hand,"library":["Island","Island"]},
            {"battlefield":theirs,"library":["Island","Island"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
    if play {
        let a=g.legal_actions_of_card(A,g.player(A).hand[0]).into_iter()
            .find(|a|matches!(a,Action::PlayLand{back:false,..})).unwrap();
        g.submit(A,a).unwrap();
        assert!(g.stack.is_empty());
    }
    g
}

fn actions(g:&Game, id:ObjectId, index:usize)->Vec<Action>{
    g.legal_mana_actions(A,&|x|x==id).into_iter()
        .filter(|a|matches!(a,Action::ActivateMana{index:i,..} if *i==index)).collect()
}

fn special_recipients(p:&Printing,i:usize,op:&str) {
    // No spare untapped sources after making the mana. Check both spending
    // contexts so Spell restrictions do not leak into activated abilities.
    let probes:&[(&str,&str,bool,bool)]=match op {
        "devoid"=>&[("Creature Eldrazi","\nK:Devoid",true,false),("Creature Eldrazi","",false,false)],
        "eldrazi"=>&[("Creature Eldrazi","",true,true),("Creature Eldrazi","\nColors:red",false,false),("Creature Elf","",false,false)],
        "party"=>&[("Creature Cleric","",true,true),("Creature Rogue","",true,true),("Creature Warrior","",true,true),
                    ("Creature Wizard","",true,true),("Creature Human","",false,false)],
        "seven"=>&[("Artifact","",true,false),("Artifact","\nColors:red",false,false)],
        "castle"=>&[("Creature Elf","",true,true),("Artifact","",false,false)],
        "legendLife"|"legendPair"=>&[("Legendary Artifact","",true,false),("Artifact","",false,false)],
        _=>return
    };
    for &(ty,extra,cast_ok,activate_ok) in probes {
        let mut card=format!("Name:Recipient\nManaCost:1\nTypes:{ty}");
        if ty.starts_with("Creature"){card.push_str("\nPT:1/1");}
        card.push_str(extra);
        card.push_str("\nA:AB$ GainLife | Cost$ 1 | LifeAmount$ 1 | SpellDescription$ You gain 1 life.");
        let mut db=CardDb::from_texts([p.script,&card,"Name:Seed\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ G"]);
        let mut fields=vec![p.name,"Recipient"];
        fields.extend(vec!["Seed";match op {"castle"=>4,"legendPair"=>1,"seven"=>6,_=>0}]);
        let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,
            "players":[{"battlefield":fields,"hand":["Recipient"]},{}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let ability=actions(&g,g.battlefield[0],i).into_iter().find(|a|
            op!="legendPair" || matches!(a,Action::ActivateMana{color:Some(_),..})).unwrap();
        g.submit(A,ability).unwrap();
        if op=="seven" {
            for id in g.battlefield.clone().into_iter().skip(2) {
                std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped=true;
            }
        }
        let before=g.player(A).pool.counts();
        let mut cast=g.clone();
        let spell=Action::cast(cast.player(A).hand[0],vec![]);
        assert_eq!(cast.submit(A,spell).is_ok(),cast_ok,"{} cast {ty} {extra}",p.name);
        assert_eq!(cast.stack.len(),usize::from(cast_ok));
        if !cast_ok {assert_eq!(cast.player(A).pool.counts(),before);}
        let id=g.battlefield[1];
        let activate=Action::Activate{source:id,index:0,choices:Default::default()};
        assert_eq!(g.submit(A,activate).is_ok(),activate_ok,"{} activate {ty} {extra}",p.name);
        assert_eq!(g.stack.len(),usize::from(activate_ok));
        if !activate_ok {assert_eq!(g.player(A).pool.counts(),before);}
    }
}

fn check_indestructible(p:&Printing) {
    for (ability,survives) in [("Destroy",true),("ChangeZone | Origin$ Battlefield | Destination$ Hand",false)] {
        let spell=format!("Name:Test Removal\nManaCost:0\nTypes:Instant\nA:SP$ {ability} | ValidTgts$ Artifact");
        let mut db=CardDb::from_texts([p.script,&spell]);
        let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,
            "players":[{"hand":["Test Removal"]},{"battlefield":[p.name]}],
            "start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let id=g.battlefield[0];
        g.submit(A,Action::cast(g.player(A).hand[0],vec![Target::Object(id)])).unwrap();
        g.submit(A,Action::Pass).unwrap();
        g.submit(B,Action::Pass).unwrap();
        assert!(g.stack.is_empty() && g.player(B).graveyard.is_empty());
        assert_eq!(g.battlefield.contains(&id),survives,"{}",p.name);
        if !survives {assert_eq!(g.obj(g.player(B).hand[0]).card.name,p.name);}
    }
}

fn recipients(p:&Printing,i:usize,op:&str) {
    special_recipients(p,i,op);
    let yes:&[&str]=match op {
        "artifact"=> &["Artifact"],
        "creature"=> &["Creature Human"],
        "multi"=> &["Creature Human"],
        "knight"=> &["Creature Knight","Artifact Equipment"],
        "lessonLand"=> &["Sorcery Lesson","Enchantment Shrine"],
        _=>return
    };
    for &kind in yes.iter().chain(["Enchantment"].iter()) {
        let legal=kind!="Enchantment";
        let mut def=format!("Name:Recipient\nManaCost:1\nTypes:{kind}");
        if kind.starts_with("Creature"){def.push_str("\nPT:1/1");}
        if op=="multi" && legal {def.push_str("\nColors:red,green");}
        if kind=="Sorcery Lesson" {def.push_str("\nA:SP$ GainLife | LifeAmount$ 1");}
        let mut db=CardDb::from_texts([p.script,&def]);
        let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[
            {"battlefield":[p.name],"hand":["Recipient"]},{}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let a=actions(&g,g.battlefield[0],i).remove(0);
        g.submit(A,a).unwrap();
        let spell=g.player(A).hand[0];
        let cast=Action::cast(spell,vec![]);
        assert_eq!(g.check_action(A,&cast).is_ok(),legal,"{} {kind}",p.name);
        let before=g.player(A).pool.counts();
        assert_eq!(g.submit(A,cast).is_ok(),legal,"{} {kind}",p.name);
        assert_eq!(g.stack.len(),usize::from(legal));
        if !legal {assert_eq!(g.player(A).pool.counts(),before);}
    }
}

fn basic(c:u8)->&'static str {
    match c {b'W'=>"Plains",b'U'=>"Island",b'B'=>"Swamp",b'R'=>"Mountain",b'G'=>"Forest",_=>unreachable!()}
}

pub fn verify(db:&mut CardDb,p:&Printing) {
    let c=p.chain.unwrap();
    let entry=setup_land(db,p,&[],&[],true);
    let source=find(&entry,p.name,A);
    let tapped=!matches!(c.target,"normal"|"citadel"|"charged");
    assert_eq!(entry.obj(source).tapped,tapped,"{} entry",p.name);
    if matches!(c.target,"bridge"|"citadel"){check_indestructible(p);}
    if c.target=="forest" || c.target=="stadium" {
        let tests=if c.target=="forest" {vec![("Forest",false),("Mountain",true)]}
            else {vec![("Savannah Lions",false),("Merfolk of the Pearl Trident",false),("Typhoid Rats",false),
                ("Grizzly Bears",true),("Mountain",true)]};
        for (own,expect) in tests {
            let g=setup_land(db,p,&[own],&[if c.target=="forest" {"Forest"} else {"Savannah Lions"}],true);
            assert_eq!(g.obj(find(&g,p.name,A)).tapped,expect,"{} {own}",p.name);
        }
    }
    if tapped {assert!(entry.legal_mana_actions(A,&|s|s==source).is_empty());}
    if c.target=="threshold" {
        for (mine,theirs) in [(8,0),(0,7),(0,8)] {
            let g=setup_land(db,p,&vec!["Forest";mine],&vec!["Island";theirs],true);
            assert_eq!(g.obj(find(&g,p.name,A)).tapped,theirs<8,"{}",p.name);
        }
    }
    let mut all_outputs=vec![];
    let mut wanted=vec![];
    for (i,op) in c.cost.split(',').enumerate(){
        let (out,fuel,_)=c.ops[i];
        let helper=match op {
            "Swamp"|"Plains"|"Island"=>op,
            "industry"=>"Memnite",
            "assist"|"sacrifice"=>BEAR,
            "early"|"castle"=>"Forest",
            "hybrid"=>basic(out.as_bytes()[0]),
            _=>"Mountain"
        };
        let needed=if matches!(op,"industry"|"Swamp"|"Island"|"Plains"|"early"|"assist"|"sacrifice"){1}else{fuel as usize};
        let needed=if op=="seven"{6}else{needed};
        if op=="castle" {
            let wrong=setup_land(db,p,&["Forest","Mountain","Mountain","Mountain"],&[],false);
            assert!(actions(&wrong,find(&wrong,p.name,A),i).is_empty());
        }
        if needed>0 {
            let short=setup_land(db,p,&vec![helper;needed-1],&[helper],false);
            assert!(actions(&short,find(&short,p.name,A),i).is_empty(),"{} unavailable {op}",p.name);
        }
        if op=="early" {assert!(!actions(&entry,source,i).is_empty());}
        if op=="hybrid" {
            // Both halves of the hybrid cost must be usable by the automatic
            // payment planner, including the split-colour result.
            for symbols in out.split('/') {
                let cost=symbols.chars().map(|x|x.to_string()).collect::<Vec<_>>().join(" ");
                let spell=format!("Name:Probe\nManaCost:{cost}\nTypes:Artifact");
                for color in out.split('/').nth(1).unwrap().chars() {
                    let seed=format!("Name:Seed\nTypes:Land\nA:AB$ Mana | Cost$ T | Produced$ {color}");
                    let mut local=CardDb::from_texts([p.script,&spell,&seed]);
                    let mut g=scenario::build(&mut local,&serde_json::from_value(json!({
                        "name":p.name,"players":[{"battlefield":[p.name,"Seed"],"hand":["Probe"]},{}],
                        "start":{"turn":4,"active":0,"phase":"main1"}
                    })).unwrap()).unwrap();
                    g.submit(A,Action::cast(g.player(A).hand[0],vec![])).unwrap();
                    assert_eq!(g.stack.len(),1);
                    assert!(g.battlefield.iter().all(|&id|g.obj(id).tapped));
                    assert_eq!(g.player(A).pool.counts(),[0;6]);
                }
            }
            for v in b"WUBRG" {
                let g=setup_land(db,p,&[basic(*v)],&[],false);
                let offered=actions(&g,find(&g,p.name,A),i);
                assert_eq!(offered.len(),if out.as_bytes().contains(v){3}else{0},"{} filter {:?}",p.name,*v as char);
            }
        }
        let g=setup_land(db,p,&vec![helper;needed],&[],c.target=="charged");
        let id=find(&g,p.name,A);
        let mut expected=if out=="*" {"WUBRG".chars().map(|c|c.to_string()).collect::<Vec<_>>()}
            else {out.split('/').map(str::to_owned).collect()};
        if op=="legendPair" {
            expected="WUBRG".chars().enumerate().flat_map(|(i,a)|
                "WUBRG".chars().skip(i).map(move |b|format!("{a}{b}"))).collect();
        }
        let mut expanded=vec![];
        for a in actions(&g,id,i) {
            if op=="legendPair" && matches!(a,Action::ActivateMana{color:None,..}) {
                for x in 0..5 {for y in x+1..5 {
                    let mut pair=vec![0;5];pair[x]=1;pair[y]=1;
                    expanded.push((a.clone(),pair));
                }}
            } else {expanded.push((a,vec![1,1]));}
        }
        for (a,amounts) in expanded {
            let mut paid=g.clone();
            paid.submit(A,a).unwrap();
            if matches!(paid.pending(),Decision::Allocate{..}) {
                assert!(matches!(op,"hybrid"|"legendPair"));
                paid.submit(A,Action::Allocate{amounts}).unwrap();
            }
            assert_eq!(paid.pending(),Decision::Priority{player:A});
            let player=paid.player(A);
            let pool=player.pool.counts();
            let output=expected.iter().position(|s| {
                let mut want=[0;6];
                for sym in s.chars(){want["WUBRGC".find(sym).unwrap()]+=1;}
                pool==want
            });
            if c.target=="threshold" {
                all_outputs.push(pool);
            } else {
                expected.remove(output.unwrap_or_else(||panic!("{} {op} got {pool:?}, expected {expected:?}",p.name)));
            }
            assert_eq!(player.life,20-match op {"industry"|"devoid"=>1,"legendLife"=>2,_=>0});
            if c.target=="charged" {
                let charge=CounterKind::Named("CHARGE".into());
                assert_eq!(g.obj(id).counters.get(&charge),Some(&1));
                assert_eq!(paid.obj(id).counters.get(&charge).copied().unwrap_or(0),i32::from(op!="charge"));
            }
            if matches!(op,"self"|"sacrifice"){
                assert_eq!(player.graveyard.len(),1);
                assert_eq!(paid.obj(player.graveyard[0]).card.name,if op=="self"{p.name}else{BEAR});
            }
            if op!="self"{assert!(paid.obj(id).tapped);}
            if op=="assist" || fuel>0 {
                assert!(paid.battlefield.iter().all(|&k|paid.obj(k).tapped));
            }
        }
        if c.target=="threshold" {
            let mut counts=[0;6];
            counts["WUBRGC".find(out).unwrap()]=1;
            wanted.push(counts);
        } else {assert!(expected.is_empty(),"{} missing {expected:?}",p.name);}
        recipients(p,i,op);
    }
    wanted.sort();all_outputs.sort();
    assert_eq!(wanted,all_outputs);
}
