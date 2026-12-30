use super::*;

const HELPER:&str="Mana Helper";
const RECIPIENT:&str="Mana Recipient";
fn build(p:&Printing, op:&str, fuel:i32, enough:bool)->Game {
    let helper="Name:Mana Helper\nManaCost:B G\nTypes:Legendary Artifact Creature Elf Goblin Druid Dragon\nPT:4/4";
    let mut fields=vec![if op=="discard" {"Swamp"} else {"Mountain"};fuel as usize];
    let mut hand=vec![];
    if op=="guide" {hand.push(p.name)} else {fields.push(p.name)}
    if enough {
        if matches!(op,"tap"|"permanent"|"legend"|"druid"|"pair"|"elves"|"goblin"|"scrap"|"sacrifice"|"cleric"|"ferocious"|"dragon") {
            fields.push(HELPER);
        }
        if op=="elves" {fields.push("Mana Elf");}
        if matches!(op,"empty"|"exilehand"|"apprentice"|"discard"){hand.push(HELPER);}
        if op=="double"{fields.push("Mountain");}
    }
    let mut db=CardDb::from_texts([p.script,helper,"Name:Mana Elf\nManaCost:G\nTypes:Creature Elf\nPT:1/1",
        "Name:Mountain\nTypes:Basic Land Mountain","Name:Swamp\nTypes:Basic Land Swamp"]);
    scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":fields,"hand":hand,"library":[HELPER,HELPER]},{"library":[HELPER,HELPER]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap()).unwrap()
}
fn source(g:&Game,p:&Printing,op:&str)->ObjectId{
    if op=="guide" {g.player(A).hand[0]} else {find(g,p.name,A)}
}
fn actions(g:&Game,id:ObjectId,i:usize)->Vec<Action>{
    g.legal_mana_actions(A,&|s|s==id).into_iter().filter(|a|matches!(a,Action::ActivateMana{index,..} if *index==i)).collect()
}
fn restrictions(p:&Printing,op:&str,i:usize,price:i32) {
    let allowed=match op {
        "inst"=>"Instant","enchant"=>"Enchantment","artifact"=>"Artifact","colorless"=>"Artifact",
        "cleric"=>"Creature Cleric","mount"=>"Creature Mount","lesson"=>"Sorcery Lesson",
        "legendary"=>"Legendary Artifact","activate"|"upkeep"|"commander"|"morph"|"facedown"|
        "foreign"|"x"|"turnup"|"kicked"|"powerup"=>"",_=>return
    };
    for typ in ["Creature Human",allowed] {
        if typ.is_empty(){continue}
        let mut def=format!("Name:{RECIPIENT}\nManaCost:1\nTypes:{typ}");
        if typ.starts_with("Creature"){def.push_str("\nPT:1/2\nColors:red");}
        if typ.starts_with("Instant")||typ.starts_with("Sorcery"){
            def.push_str("\nA:SP$ GainLife | LifeAmount$ 1");
        }
        let mut db=CardDb::from_texts([p.script,&def,"Name:Mountain\nTypes:Basic Land Mountain","Name:Helper\nManaCost:0\nTypes:Creature Elf\nPT:1/2"]);
        let mut fields=vec![p.name];
        if price>0{fields.push("Mountain");}
        if op=="cleric"{fields.push("Helper");}
        let mut g=scenario::build(&mut db,&serde_json::from_value(json!({"name":p.name,"players":[{"battlefield":fields,"hand":[RECIPIENT]},{}],"start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let id=find(&g,p.name,A);
        let a=actions(&g,id,i).remove(0);
        g.submit(A,a).unwrap();
        let cast=Action::cast(g.player(A).hand[0],vec![]);
        assert_eq!(g.check_action(A,&cast).is_ok(),typ==allowed,"{op} recipient {typ}");
        if typ==allowed{g.submit(A,cast).unwrap();assert_eq!(g.stack.len(),1);}
    }
}

pub fn verify(_db:&mut CardDb,p:&Printing) {
    let c=p.chain.unwrap();
    for (i,op) in c.cost.split(',').enumerate() {
        let (out,fuel,tap)=c.ops[i];
        let mut g=build(p,op,fuel,true);
        let id=source(&g,p,op);
        if op=="double" {
            let land=find(&g,"Mountain",A);
            let a=g.legal_mana_actions(A,&|x|x==land).remove(0);
            g.submit(A,a).unwrap();
            for _ in 0..3 {
                let a=g.legal_mana_actions(A,&|x|g.obj(x).card.name=="Mountain" && !g.obj(x).tapped).remove(0);
                g.submit(A,a).unwrap();
            }
        }
        if fuel>0 || matches!(op,"tap"|"permanent"|"legend"|"pair"|"elves"|"cleric"|"sacrifice"|"ferocious"|"dragon"|"discard"|"apprentice"|"exilehand") {
            let short=build(p,op,(fuel-1).max(0),false);
            assert!(actions(&short,source(&short,p,op),i).is_empty(),"{op} unavailable");
        }
        let mut expected:Vec<_>=if out.starts_with('*') {
            "WUBRG".chars().map(|x|x.to_string().repeat(out[1..].parse().unwrap_or(1))).collect()
        }else {out.split('/').map(str::to_owned).collect()};
        if op=="double"{expected=vec!["RR".into()];}
        for a in actions(&g,id,i) {
            let mut paid=g.clone();
            paid.submit(A,a).unwrap();
            if op=="lesson" && matches!(paid.pending(),Decision::Allocate{..}) {
                paid.submit(A,Action::Allocate{amounts:vec![1,1,0,0,0]}).unwrap();
                assert_eq!(paid.player(A).pool.counts(),[1,1,0,0,0,0]);
                continue;
            }
            if let Decision::PickCards{options,min,..}=paid.pending() {
                let mut cards:Vec<_>=options.iter().copied().filter(|&s|paid.obj(s).card.name==HELPER).collect();
                cards.extend(options.iter().copied().filter(|&s|paid.obj(s).card.name!=HELPER));
                cards.truncate(min);
                paid.submit(A,Action::PickCards{cards}).unwrap();
            }
            assert_eq!(paid.pending(),Decision::Priority{player:A});
            let own=paid.player(A);
            let pool=own.pool.counts();
            let pos=expected.iter().position(|s| {
                let mut want=[0;6];
                for sym in s.chars(){want["WUBRGC".find(sym).unwrap()]+=1;}
                pool==want
            }).unwrap_or_else(||panic!("{} {op}: {pool:?} expected {expected:?}",p.name));
            expected.remove(pos);
            assert_eq!(own.life,20-i32::from(matches!(op,"life"|"foreign")));
            if tap==1 && paid.battlefield.contains(&id){assert!(paid.obj(id).tapped);}
            match op {
                "wall"=>{assert_eq!(stats(&paid,id)[1],4);assert!(actions(&paid,id,i).is_empty());},
                "life"=>assert!(actions(&paid,id,i).is_empty()),
                "exile"|"guide"|"exilehand"=>assert_eq!(own.exile.len(),1),
                "return"=>assert_eq!(paid.obj(own.hand[0]).card.name,p.name),
                "discard"|"mill"|"sacrifice"|"scrap"|"goblin"|"cleric"|"self"|"haste"|"commander"=>{
                    assert_eq!(own.graveyard.len(),1);
                    assert_eq!(paid.obj(own.graveyard[0]).card.name,if matches!(op,"self"|"haste"|"commander"){p.name}else{HELPER});
                },
                "empty"|"apprentice"=>{assert!(own.hand.is_empty());assert_eq!(own.graveyard.len(),2);},
                "pair"|"elves"|"tap"|"druid"|"legend"|"permanent"=>{
                    assert!(paid.obj(find(&paid,HELPER,A)).tapped);
                    if op=="pair" || op=="elves"{assert!(paid.obj(id).tapped);}
                },
                _=>{}
            }
        }
        assert!(expected.is_empty(),"{} {op} missing {expected:?}",p.name);
        restrictions(p,op,i,fuel);
    }
}
