//! Auxiliary cards are bound by physical printing, never by user-provided scripts.
use mtg_engine::{card::CardDef, CardDb};
use serde::Deserialize;
use std::{collections::HashMap, sync::{Arc, LazyLock}};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Kind { Plane, Phenomenon, Scheme, Vanguard, Host, Conspiracy, Attraction, Contraption }

#[derive(Deserialize)]
struct Row {
    kind: Kind,
    name: String,
    zh: String,
    printings: Vec<String>,
    script: String,
    #[serde(default)]
    lights: HashMap<String, Vec<u8>>,
}

pub struct Catalog {
    rows: Vec<Row>,
    by_print: HashMap<String, usize>,
}

pub static MATERIALS: LazyLock<Catalog> = LazyLock::new(|| {
    let rows: Vec<Row> = include_str!(concat!(env!("MTGB_SA_CARDS"),".materials")).lines()
        .map(|s| serde_json::from_str(s).expect("invalid generated variant")).collect();
    let mut by_print = HashMap::new();
    for (idx, row) in rows.iter().enumerate() {
        for key in &row.printings {
            assert!(by_print.insert(key.clone(), idx).is_none());
        }
    }
    Catalog { rows, by_print }
});

impl Catalog {
    fn row(&self, key: &str, kind: Kind) -> Result<&Row, String> {
        self.by_print.get(key).map(|&i| &self.rows[i]).filter(|r| r.kind == kind)
            .ok_or_else(|| format!("该印刷版本不属于所选区域（{key}）"))
    }

    pub fn label(&self, key: &str, kind: Kind) -> Result<&str, String> {
        Ok(&self.row(key, kind)?.zh)
    }

    pub fn register(&self, db: &mut CardDb) -> Result<(), String> {
        let tokens: HashMap<String, String> = serde_json::from_str(include_str!("tokens.json"))
            .map_err(|e| e.to_string())?;
        for (k, v) in tokens { db.add_token_script(&k, &v); }
        for r in &self.rows {
            if db.add_custom_card(&r.script) != [r.name.as_str()] {
                return Err(format!("特殊牌名称不符（{}）", r.zh));
            }
        }
        Ok(())
    }

    pub fn resolve(&self, db: &mut CardDb, key: &str, kind: Kind) -> Result<Arc<CardDef>, String> {
        let r = self.row(key, kind)?;
        let mut def = db.get(&r.name)?;
        if kind == Kind::Attraction {
            Arc::make_mut(&mut def).seat.attraction_lights = r.lights.get(key)
                .ok_or_else(|| format!("缺少亮灯数字（{key}）"))?.clone();
        }
        Ok(def)
    }
}
