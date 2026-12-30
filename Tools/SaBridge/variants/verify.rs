use mtgb_sa::variants as materials;
mod unusual;
mod supplement;
mod astral;
use materials::{Kind, MATERIALS};
use serde_json::Value;
mod vanguard;
mod attraction;
mod conspiracy;
mod host;
use mtg_engine::{Action, Decision, Game, ObjectId, PlayerId, Target};
const A:PlayerId=PlayerId(0);
const B:PlayerId=PlayerId(1);
mod planar;
mod scheme;

#[test]
fn dedicated_zones() {
    let mut db = mtgb_sa::catalog_db(&[]);
    let rows=include_str!(concat!(env!("MTGB_SA_CARDS"),".materials")).lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).collect::<Vec<_>>();
    assert_eq!(rows.len(),491);
    let mut keys=std::collections::HashSet::new();
    for r in &rows {
        let kind: Kind=serde_json::from_value(r["kind"].clone()).unwrap();
        for key in r["printings"].as_array().unwrap() {
            let key = key.as_str().unwrap();
            assert!(keys.insert(key));
            assert_eq!(MATERIALS.label(key, kind).unwrap(),r["zh"].as_str().unwrap());
            let wrong=if kind==Kind::Host {Kind::Plane} else {Kind::Host};
            assert!(MATERIALS.resolve(&mut db,key,wrong).is_err());
            let def=MATERIALS.resolve(&mut db,key,kind).unwrap_or_else(|e|panic!("{key}: {e}"));
            assert_eq!(def.name,r["name"].as_str().unwrap());
        }
    }
    assert_eq!(keys.len(),705);
    let mut misses=vec![];
    for r in &rows {
        let name=r["name"].as_str().unwrap();
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
            assert_eq!(db.get(name).unwrap().name,name);
            match r["kind"].as_str().unwrap(){
                "Vanguard"=>for n in [2,4]{vanguard::check(&mut db,r,n);},
                "Scheme"=>{
                    let mut record=r.clone();
                    record["scheme"]=record["index"].clone();
                    scheme::check_table(&record,&mut db,2);
                    scheme::check(&record,&mut db);
                },
                "Plane"|"Phenomenon"=>{
                    let i=r["index"].as_u64().unwrap() as usize;
                    planar::check_table(i,name,&mut db,2);
                    planar::check(i,name,&mut db);
                },
                "Conspiracy"=>{conspiracy::check_table(r,&mut db,2);conspiracy::check(r,&mut db);},
                "Attraction"|"Contraption"=>{
                    let i=r["index"].as_u64().unwrap() as usize;
                    attraction::check_table(i,name,&mut db,2);
                    attraction::check(i,name,&mut db);
                },
                "Host"=>{
                    let printing = mtgb_sa::CARDS.iter().find(|p| p.name == name).expect(name);
                    assert_eq!(printing.script, r["script"].as_str().unwrap(), "{name}");
                    let fixture = serde_json::from_value(r["fixture"].clone()).unwrap();
                    let g = mtg_engine::scenario::build(&mut db,&fixture).unwrap();
                    host::check(g,r,&mut db);
                },
                _=>panic!("unknown auxiliary type"),
            }
        })).is_err(){misses.push(name);}else{
            if r["kind"]=="Host" && std::env::var_os("MTGB_SA_EVIDENCE").is_some() {
                eprintln!("MTGB_CASE\tvariant_effects::dedicated_zones\t{name}");
            }
            eprintln!("VARIANT\t{}\t{}",r["kind"],name);}
    }
    assert!(misses.is_empty(),"{misses:?}");
}
#[test]
fn table_effects() {
    let mut db = mtgb_sa::catalog_db(&[]);
    db.add_custom_card(mtgb_sa::STICKERS.0[0].1);
    let astro=include_str!("astral.jsonl").lines().map(|l|serde_json::from_str::<Value>(l).unwrap()).collect::<Vec<_>>();
    let extra=include_str!("overrides.jsonl").lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).collect::<Vec<_>>();
    let rows=include_str!("unusual_cases.jsonl").lines().map(|l| serde_json::from_str::<Value>(l).unwrap()).collect::<Vec<_>>();
    for r in rows.iter().chain(&extra).chain(&astro) {
        let n=r["name"].as_str().unwrap();
        let actual = mtgb_sa::CARDS.iter().find(|p|p.name == n).expect(n);
        assert_eq!(actual.script, r["script"].as_str().unwrap(), "{n}");
    }
    let mut failed=vec![];
    for r in rows.iter().chain(&extra).chain(&astro) {
        let n=r["name"].as_str().unwrap();
        let index=r["unusual"].as_u64();
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            db.get(n).unwrap();
            if index.is_some(){unusual::check(r,&mut db);}
            else if astro.iter().any(|row| row["name"] == n) {astral::check(r,&mut db);}
            else {supplement::check(r["id"].as_u64().unwrap() as usize,n,&mut db);}
        })).is_err(){failed.push(n);} else {
            eprintln!("PASS_TABLE\t{n}");
            if std::env::var_os("MTGB_SA_EVIDENCE").is_some() {
                eprintln!("MTGB_CASE\tvariant_effects::table_effects\t{n}");
            }
        }
    }
    assert!(failed.is_empty(),"{failed:?}");
}

fn observe_table(g: &mtg_engine::Game) { assert!(matches!(g.players.len(), 2 | 4)); }
