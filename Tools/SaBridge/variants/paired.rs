//! Run real auxiliary effects using the release card library and the same
//! scenarios as verify.rs. The Python supervisor owns replay and the roster.
use materials::{Kind, MATERIALS};
use mtgb_sa::variants as materials;
use serde_json::{json, Value};
use std::{
    cell::Cell,
    io::{self, BufRead, Write},
};
#[cfg(attractions)]
mod attraction;
#[cfg(agendas)]
mod conspiracy;
#[cfg(planes)]
mod planar;
#[cfg(schemes)]
mod scheme;
#[cfg(vanguards)]
mod vanguard;

thread_local! {
    static TABLES: Cell<(usize,usize)> = const {Cell::new((0,0))};
    static PANIC: std::cell::RefCell<String> = const {std::cell::RefCell::new(String::new())};
}

fn observe_table(g: &mtg_engine::Game) {
    TABLES.with(|t| {
        let (expected, count) = t.get();
        assert_eq!(g.players.len(), expected, "wrong actual table size");
        t.set((expected, count + 1));
    })
}

fn main() {
    let prior = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        PANIC.with(|p| *p.borrow_mut() = format!("{info}"));
        prior(info);
    }));
    let mut db = mtgb_sa::catalog_db(&[]);
    // Reject a stale release rlib even when a card keeps its printed name.
    let scripts: std::collections::HashMap<_, _> = mtgb_sa::variant_printings()
        .iter()
        .map(|(k, p)| (*k, p.script))
        .collect();
    let mut rows: Vec<Value> = include_str!(concat!(env!("MTGB_SA_CARDS"), ".materials"))
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    for r in &mut rows {
        if r["kind"] == "Host" {
            continue;
        }
        let kind: Kind = serde_json::from_value(r["kind"].clone()).unwrap();
        for k in r["printings"].as_array().unwrap() {
            assert_eq!(scripts[k.as_str().unwrap()], r["script"].as_str().unwrap());
            let actual = MATERIALS
                .resolve(&mut db, k.as_str().unwrap(), kind)
                .unwrap();
            assert_eq!(actual.name, r["name"].as_str().unwrap());
        }
        if r["kind"] == "Scheme" {
            r["scheme"] = r["index"].clone();
        }
    }
    for line in io::stdin().lock().lines() {
        let mut item: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let row = rows.iter().find(|r| r["name"] == item["name"]).unwrap();
        let name = row["name"].as_str().unwrap();
        #[cfg(any(planes, attractions))]
        let i = row["index"].as_u64().unwrap() as usize;
        let n = item["seats"].as_u64().unwrap() as usize;
        assert!(matches!(n, 2 | 4));
        assert_eq!(row["kind"], item["kind"]);
        assert_eq!(row["index"], item["index"]);
        assert_eq!(row["sha256"], item["sha256"]);
        TABLES.with(|t| t.set((n, 0)));
        PANIC.with(|p| p.borrow_mut().clear());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            assert_eq!(db.get(name).unwrap().name, name);
            match row["kind"].as_str().unwrap() {
                #[cfg(planes)]
                "Plane" | "Phenomenon" => planar::check_table(i, name, &mut db, n),
                #[cfg(schemes)]
                "Scheme" => scheme::check_table(row, &mut db, n),
                #[cfg(vanguards)]
                "Vanguard" => vanguard::check(&mut db, row, n),
                #[cfg(agendas)]
                "Conspiracy" => conspiracy::check_table(row, &mut db, n),
                #[cfg(attractions)]
                "Attraction" | "Contraption" => attraction::check_table(i, name, &mut db, n),
                _ => panic!("family not compiled"),
            }
            assert!(TABLES.with(|t| t.get().1) > 0, "table not observed");
        }));
        item["passed"] = json!(result.is_ok());
        item["tables"] = json!(TABLES.with(|t| t.get().1));
        if result.is_err() {
            item["error"] =
                json!(PANIC.with(|p| p.borrow().chars().take(1200).collect::<String>()));
        }
        println!("{item}");
        io::stdout().flush().unwrap();
    }
}
