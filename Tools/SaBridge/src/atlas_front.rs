//! Check battlefield text independently of the Adventure/Omen resolution.
use super::*;

pub(crate) fn check(t: &mut Test, db: &mut mtg_engine::CardDb, n: &str, id: ObjectId, four: bool) {
    match n {
        "Pegasus Guardian" => {
            t.end();
            let horse=t.token("Pegasus",1,1);
            t.has(horse,"Flying");
            return;
        }
        "Thranduil, Sindarin Liege" => {
            let land=t.add(db,A,F,Hand);
            t.land(land);
            let elf=t.token("Elf",2,2);
            let kill=t.add(db,A,"Murder",Hand);
            t.spell(kill,O(id));
            t.pt(elf,1,1);
            return;
        }
        "Gingerbread Hunter" => {
            let food=t.tokens("Food",1)[0];
            let hp=t.hp(A);
            t.act(food);
            assert_eq!(t.hp(A),hp+3);
            return;
        }
        _=>{}
    }
    if !matches!(n, "Accident-Prone Apprentice" | "Albiorix, Goose Tyrant" | "An Unexpected Party" | "Aquatic Alchemist" | "Blessed Hippogriff" | "Decadent Dragon" | "Frolicking Familiar" | "Gandalf, Goblins' Bane" | "Glamdring, Foe-hammer" | "Great Ugly-Looking Goblin" | "Hildibrand Manderville" | "Horn of Valhalla" | "Intrepid Trufflesnout" | "Karvanista, Loyal Lupari" | "Kellan, Daring Traveler" | "Kellan, Inquisitive Prodigy" | "Kellan, the Fae-Blooded" | "My Precious" | "Ondu Knotmaster" | "Picnic Ruiner" | "Pollen-Shield Hare" | "Questing Druid" | "Reaper of Night" | "Runescale Stormbrood" | "Sapphire Dragon" | "Steady Tortoise" | "Tempest Hart" | "The Arkenstone" | "Two-Handed Axe") {return;}
    if n=="Pollen-Shield Hare" { t.next(); }
    if n=="My Precious" { t.add(db,A,"Benalish Knight",Battlefield); }
    let bear = t.find(A, BEAR);
    let knight = t.find(A, "Benalish Knight");
    t.aim = O(bear);
    let cast_shock = |t: &mut Test, db: &mut mtg_engine::CardDb| {
        let card = t.add(db,A,SH,Hand);
        t.spell(card, P(B));
    };
    match n {
        "Accident-Prone Apprentice" | "Aquatic Alchemist" | "Frolicking Familiar" |
        "Gandalf, Goblins' Bane" | "Runescale Stormbrood" | "Questing Druid" | "Tempest Hart" => {
            t.next();
            let p=t.pow(id);
            let vanilla=t.add(db,A,BEAR,Hand);
            t.cast(vanilla);
            assert_eq!(t.pow(id),p);
            let life=t.hp(B);
            cast_shock(t,db);
            let delta=match n {
                "Tempest Hart"=>0,
                "Aquatic Alchemist"|"Runescale Stormbrood"=>2,
                _=>1,
            };
            assert_eq!(t.pow(id),p+delta,"{n}");
            if n=="Gandalf, Goblins' Bane" {
                assert_eq!(t.hp(B),life-3);
                if four {for i in [2,3]{assert_eq!(t.hp(PlayerId(i)),39);}}
            }
            if n=="Tempest Hart"{
                let angel=t.add(db,A,"Serra Angel",Hand);
                t.cast(angel);
                t.ctr(id,1);
            }else if n=="Aquatic Alchemist" {
                cast_shock(t,db);
                assert_eq!(t.pow(id),p+2);
            }else if n=="Questing Druid"{t.ctr(id,1);}
            t.phase(B,Step::Main1);
            assert_eq!(t.pow(id),p+if matches!(n,"Accident-Prone Apprentice"|"Questing Druid"|"Tempest Hart"){1}else{0});
        }
        "Albiorix, Goose Tyrant" => {
            let food=t.tokens("Food",1)[0];
            let before=t.pow(id);
            t.act(food);
            t.phase(B,Step::Main1);
            assert_eq!(t.pow(id),before+1);
        }
        "Ondu Knotmaster" => {
            assert!(t.pow(bear)>2);
            let kill=t.add(db,A,"Murder",Hand);
            t.spell(kill,O(bear));
            t.check(t.last(bear),Graveyard);
            t.ctr(id,2);
        }
        "An Unexpected Party" => {
            t.pt(bear,4,4);
            t.pt(knight,2,2);
            t.pt(t.find(B,BAL),4,4);
            let removal=t.add(db,A,"Disenchant",Hand);
            t.spell(removal,O(id));
            t.pt(bear,2,2);
        }
        "Hildibrand Manderville"|"Pollen-Shield Hare" => {
            let token=if n=="Hildibrand Manderville" { t.token("Zombie",3,3) }
            else {
                let make=t.add(db,A,"Call of the Conclave",Hand);
                t.cast(make);
                t.token("Centaur",4,4)
            };
            let p=t.pow(token);
            t.pt(bear,2,2);
            let kill=t.add(db,A,"Murder",Hand);
            t.spell(kill,O(id));
            assert_eq!(t.pow(token),p-1);
        }
        "Kellan, the Fae-Blooded" => {
            let axe=t.find(A,"Bonesplitter");
            t.pt(bear,2,2);
            t.equip(axe,id);
            t.pt(bear,3,2);
            t.pt(id,4,2);
            t.equip(axe,knight);
            t.pt(bear,2,2);
        }
        "The Arkenstone" => {
            t.pt(bear,3,3);t.pt(t.find(B,BAL),4,4);
            let hand=t.hand(A);t.end();
            assert_eq!(t.hand(A),hand+1);
            let remove=t.add(db,A,"Disenchant",Hand);
            t.spell(remove,O(id));
            t.pt(bear,2,2);
        }
        "Great Ugly-Looking Goblin" => {
            let army=t.tokens("Army",1)[0];
            t.has(army,"Menace");
            assert!(!t.kw(bear,"Menace"));
            let kill=t.add(db,A,"Murder",Hand);
            t.spell(kill,O(id));
            assert!(!t.kw(army,"Menace"));
        }
        "Glamdring, Foe-hammer"|"My Precious"|"Two-Handed Axe"|"Horn of Valhalla" => {
            t.next();
            let life=t.hp(A);
            t.equip(id,knight);
            t.equip(id,bear);
            if n=="My Precious" {
                t.has(bear,"Hexproof");
                assert!(!t.kw(knight,"Hexproof"));
                assert_eq!(t.hp(A),life-4);
            }else if n=="Horn of Valhalla" {t.pt(bear,6,6);t.pt(knight,2,2);}
            else if n=="Two-Handed Axe" {
                t.attack(bear);t.pt(bear,4,2);
                t.next();t.pt(bear,2,2);
            } else {
                let removal=t.add(db,A,"Murder",Hand);
                let before=t.spell_mana();
                t.spell(removal,O(t.find(B,BAL)));
                assert_eq!(t.spell_mana()-before,2);
                t.next();
            }
            let kill=t.add(db,A,"Murder",Hand);
            t.spell(kill,O(bear));
            assert!(t.g.obj(id).attached_to.is_none());
        }
        "Steady Tortoise"|"Blessed Hippogriff"|"Decadent Dragon"|"Intrepid Trufflesnout"|
        "Karvanista, Loyal Lupari"|"Kellan, Daring Traveler"|"Kellan, Inquisitive Prodigy"|
        "Picnic Ruiner"|"Reaper of Night"|"Sapphire Dragon" => {
            if n=="Picnic Ruiner" { t.add(db,A,BAL,Battlefield); }
            t.next();
            let before=t.hand(A);
            let p=t.pow(id);
            let gear=t.find(A,"Bonesplitter");
            if n=="Kellan, Inquisitive Prodigy" {t.aim=O(gear);}
            if n=="Sapphire Dragon" {
                t.until(|g| matches!(g.pending(),Decision::DeclareAttackers{..}));
                t.submit(Action::DeclareAttackers{attackers:vec![(id,P(B))]});
                t.until(|g|matches!(g.pending(),Decision::Arrange{purpose:Purpose::Scry,..}) || ready(g));
                assert!(matches!(t.g.pending(),Decision::Arrange{purpose:Purpose::Scry,..}));
                t.until(ready);
                return;
            }
            if n=="Blessed Hippogriff" {t.group(&[id,bear]);}else{t.attack(id);}
            match n {
                "Blessed Hippogriff"=>{t.has(bear,"Flying");t.phase(B,Step::Main1);assert!(!t.kw(bear,"Flying"));},
                "Decadent Dragon"=>{t.tokens("Treasure",1);},
                "Intrepid Trufflesnout"=>{t.tokens("Food",1);},
                "Karvanista, Loyal Lupari"=>t.ctr(knight,1),
                "Kellan, Daring Traveler"=>assert_eq!(t.hand(A),before+1),
                "Kellan, Inquisitive Prodigy"=>{t.check(t.last(gear),Graveyard);assert_eq!(t.hand(A),before+1);},
                "Picnic Ruiner"=>t.has(id,"DoubleStrike"),
                "Reaper of Night"=>t.has(id,"Flying"),
                "Steady Tortoise"=>{t.phase(B,Step::Main1);assert_eq!(t.pow(id),p+1);},
                _=>unreachable!(),
            }
        }
        _=>{}
    }
}
