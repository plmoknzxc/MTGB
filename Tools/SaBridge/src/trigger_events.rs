//! Event fixtures use real actions after casting the printed creature.
use super::*;
use mtg_engine::card::Keyword;

fn find(g: &Game, name: &str) -> ObjectId {
    *g.battlefield.iter().find(|&&id| g.obj(id).card.name==name).unwrap()
}

pub(super) fn shock(g: &mut Game, name: &str) {
    let id=find(g,name);
    if g.pending().player()==Some(A) {advance(g,A,Action::Pass);}
    advance(g,B,Action::cast(g.player(B).hand[0],vec![Target::Object(id)]));
    advance(g,B,Action::Pass);
    advance(g,A,Action::Pass);
    assert!(g.player(A).graveyard.iter().any(|&i| g.obj(i).card.name==name));
}

fn idle(g: &mut Game) {
    let p=g.pending().player().unwrap();
    let action=match g.pending(){
        Decision::Priority{..}=>Action::Pass,
        Decision::DeclareAttackers{..}=>Action::DeclareAttackers{attackers:vec![]},
        Decision::DeclareBlockers{..}=>Action::DeclareBlockers{blocks:vec![]},
        _=>panic!("unexpected decision {:?}",g.pending())
    };
    advance(g,p,action);
}

pub(super) fn raid(g:&mut Game){
    for _ in 0..16 {
        if matches!(g.pending(), Decision::DeclareAttackers{..}) {break;}
        idle(g);
    }
    let id=find(g,"Storm Crow");
    advance(g,A,Action::DeclareAttackers{attackers:vec![(id,Target::Player(B))]});
    for _ in 0..32 {
        if g.step==Step::Main2 {break;}
        idle(g);
    }
    assert_eq!(g.step,Step::Main2);
    assert_eq!(g.player(B).life,29);
}

pub(super) fn attack(g:&mut Game, source:ObjectId, ai:bool){
    for _ in 0..96{
        if g.active==A && matches!(g.pending(),Decision::DeclareAttackers{..}) && g.attack_candidates().contains(&source){break;}
        idle(g);
    }
    let action=if ai { practice::bot(g,A) } else {
        Action::DeclareAttackers{attackers:vec![source,find(g,"Storm Crow"),find(g,"Rumbling Baloth")].into_iter().map(|id|(id,Target::Player(B))).collect()}
    };
    assert!(matches!(&action,Action::DeclareAttackers{attackers} if attackers.len()==3 && attackers.iter().any(|&(id,_)|id==source)),"{action:?}");
    advance(g,A,action);
}

pub(super) fn check(g:&Game,row:&Value,source:ObjectId){
    let n=row["name"].as_str().unwrap();
    let crow=||find(g,if n=="Moonshaker Cavalry" {"Runeclaw Bear"} else {"Storm Crow"});
    match n{
        "Deadeye Tormentor"=>assert!(g.player(B).hand.is_empty() && g.player(B).graveyard.iter().any(|&i|g.obj(i).card.name=="Runeclaw Bear")),
        "Chimney Imp"=>assert_eq!(g.obj(*g.player(B).library.last().unwrap()).card.name,"Runeclaw Bear"),
        "Nulltread Gargantuan"=>assert_eq!(g.obj(*g.player(A).library.last().unwrap()).card.name,"Storm Crow"),
        "Moldgraf Millipede"|"Siegfried, Famed Swordsman"=>assert_eq!(g.player(A).graveyard.iter().filter(|&&i|g.obj(i).card.name=="Island").count(),3),
        "Moonshaker Cavalry"|"Kor Bladewhirl"|"Beregond of the Guard"|"Fangren Pathcutter"|"Pathbreaker Ibex"|"Goring Ceratops"=>{
            let kw=match n{
                "Moonshaker Cavalry"=>Keyword::Flying,
                "Kor Bladewhirl"=>Keyword::FirstStrike,
                "Beregond of the Guard"=>Keyword::Vigilance,
                "Goring Ceratops"=>Keyword::DoubleStrike,
                _=>Keyword::Trample
            };
            assert!(g.card_view(crow()).keywords.contains(&kw));
            assert!(g.card_view(source).keywords.contains(&kw));
        },
        _=>()
    }
}
