use super::*;

pub fn fabricate(g:&mut Game,p:&Printing,pick:usize) {
    let src=find(g,p.name,A);
    let amount=p.chain.unwrap().ops[0].1 as usize;
    let verify=|game:&Game,count:usize| {
        let tokens:Vec<_>=game.battlefield.iter().copied().filter(|&id|game.obj(id).token).collect();
        assert_eq!(tokens.len(),count,"{}",p.name);
        for id in tokens {
            assert_eq!(game.obj(id).controller,A);
            assert_eq!(stats(game,id),[1,1,0]);
            assert_eq!(game.obj(id).card.name,"Servo Token");
            assert!(game.obj(id).def.colors.is_empty());
            assert!(!game.obj(id).tapped);
        }
    };
    assert_eq!(g.stack.len(),1);
    assert_eq!(g.stack[0].source,src);
    verify(g,0);
    if pick==0 {
        let mut removed=g.clone();
        removed.submit(A,Action::Pass).unwrap();
        play(&mut removed,B,Some(src));
        resolve(&mut removed);
        assert!(!removed.battlefield.contains(&src));
        resolve(&mut removed);
        verify(&removed,amount);
    }
    resolve(g);
    assert!(matches!(g.pending(),Decision::PickOptions{min:1,max:1,..}),"{:?}",g.pending());
    g.submit(A,Action::PickOptions{picks:vec![pick]}).unwrap();
    verify(g,amount*pick);
}

pub fn modes(db: &mut CardDb, p: &Printing, entry: &Game, id: ObjectId) {
    let ops=p.chain.unwrap().ops;
    let cost=if p.script.contains("Cost$ 1 G |") {2} else {usize::from(p.script.contains("Cost$ 1"))};
    if p.script.contains("PT:") {
        assert!(entry.legal_mana_actions(A,&|x| x==id).is_empty(), "sick or unfunded {}",p.name);
    }
    for lands in 0..=cost {
        let mut fields=vec![p.name];
        fields.extend(vec!["Forest"; lands]);
        let mut g=scenario::build(db,&serde_json::from_value(json!({"name":p.name,
            "players":[{"battlefield":fields,"library":["Island"]},{"library":["Island"]}],
            "start":{"turn":5,"active":0,"phase":"main1"}})).unwrap()).unwrap();
        let src=find(&g,p.name,A);
        for _ in 0..lands {
            let a=g.legal_mana_actions(A,&|x| x!=src).remove(0);
            g.submit(A,a).unwrap();
        }
        let mut expected=vec![];
        for (i,&(out,tap,sac)) in ops.iter().enumerate() {
            if i+1==ops.len() && lands<cost {continue}
            for color in if out=="Any" {"WUBRG"} else {out}.chars() {
                let mut pool=[0;6];
                if i+1<ops.len() {pool[4]=lands as u32}
                pool["WUBRGC".find(color).unwrap()]+=1;
                expected.push((i,pool,tap==1,sac==1));
            }
        }
        for a in g.legal_mana_actions(A,&|x| x==src) {
            let Action::ActivateMana{index,..}=a else {panic!()};
            let mut branch=g.clone();
            branch.submit(A,a).unwrap();
            let sac=!branch.battlefield.contains(&src);
            let actual=(index,branch.player(A).pool.counts(),!sac && branch.obj(src).tapped,sac);
            let pos=expected.iter().position(|v|v==&actual).unwrap_or_else(||panic!("{} {lands} {actual:?} vs {expected:?}",p.name));
            expected.remove(pos);
            assert_eq!(branch.player(A).graveyard.len(),usize::from(sac));
            assert!(branch.stack.is_empty() && branch.player(A).life==20);
            if index==0 && ops.last().unwrap().2==1 {
                let mut next=branch.legal_mana_actions(A,&|x| x==src);
                assert_eq!(next.len(),1);
                branch.submit(A,next.remove(0)).unwrap();
                assert!(!branch.battlefield.contains(&src));
                assert_eq!(branch.player(A).pool.counts(),actual.1.map(|n|n*2));
            }
        }
        assert!(expected.is_empty(),"{} {lands} missing {expected:?}",p.name);
    }
}
