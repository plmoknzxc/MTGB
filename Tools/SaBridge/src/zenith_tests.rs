use super::*;
const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);
use mtg_engine::decision::Purpose;
use mtg_engine::{ObjectId, Step};
fn prepare_priority(g: &mut Game, row: &Value) {
    use mtg_engine::Target;
    let b = PlayerId(1);
    match row["setup"].as_str() {
        Some(tag @ ("response" | "shock")) => {
            let t = if tag == "shock" {
                vec![Target::Player(A)]
            } else {
                vec![]
            };
            let t = if row["name"] == "Teferi's Response" {
                vec![Target::Object(*g.battlefield.iter().find(|&&x| g.obj(x).controller == A && g.obj(x).card.name == "Forest").unwrap())]
            } else { t };
            g.submit(b, Action::cast(g.player(b).hand[0], t)).unwrap();
            if g.pending().player() == Some(b) {
                g.submit(b, Action::Pass).unwrap();
            }
            assert_eq!(g.pending().player(), Some(A));
            assert_eq!(g.stack.len(), 1);
        }
        Some("ability") => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| {
                    g.obj(id).controller == b && g.obj(id).card.name == "Prodigal Sorcerer"
                })
                .unwrap();
            let action = g
                .legal_actions_of_card(b, id)
                .into_iter()
                .find(|a| {
                    matches!(a,
                Action::Activate { choices, .. } if choices.targets.iter().flatten()
                    .copied().eq([Target::Player(A)]))
                })
                .expect("opposing targeted ability");
            g.submit(b, action).unwrap();
            if g.pending().player() == Some(b) {
                g.submit(b, Action::Pass).unwrap();
            }
            assert_eq!(g.pending().player(), Some(A));
            assert_eq!(g.stack.len(), 1);
        }
        Some(tag @ ("attack" | "blocked")) => {
            crate::four_seats::prepare_attack(g, A, B, tag == "blocked");
        }
        Some("combat") => {
            let id = *g
                .battlefield
                .iter()
                .find(|&&id| g.obj(id).controller == b && g.obj(id).card.name == if row["name"] == "Gideon's Defeat" { "Elite Vanguard" } else { "Rumbling Baloth" })
                .unwrap();
            for _ in 0..10 {
                if matches!(g.pending(), Decision::DeclareAttackers { .. }) {
                    break;
                }
                g.submit(g.pending().player().unwrap(), Action::Pass)
                    .unwrap();
            }
            g.submit(
                b,
                Action::DeclareAttackers {
                    attackers: vec![(id, Target::Player(A))],
                },
            )
            .unwrap();
            if g.pending().player() == Some(b) {
                g.submit(b, Action::Pass).unwrap();
            }
            assert_eq!(g.pending().player(), Some(A));
        }
        None => {}
        Some(_) => panic!("unknown preflight setup"),
    }
}

#[path = "mesa213_spell.rs"]
mod mesa_spell;
#[path = "mesa213_static.rs"]
mod mesa_static;
#[path = "mesa213_trigger.rs"]
mod mesa_trigger;
#[path = "peak215_spell.rs"]
mod peak_spell;
#[path = "peak215_static.rs"]
mod peak_static;
#[path = "peak215_trigger.rs"]
mod peak_trigger;
#[path = "crest217_spell.rs"]
mod spire_spell;
#[path = "crest217_static.rs"]
mod spire_static;
#[path = "crest217_regen.rs"]
mod spire_regen;
#[path = "orbit219_saga.rs"]
mod atlas_saga;
#[path = "atlas_vault.rs"]
mod atlas_vault;
// The adventure scenarios also exercise the client's action menu. The
// catalog-only test crate shares the trigger fixtures but has no wire module.
macro_rules! wire_trigger_tests {
    () => {
        #[path = "orbit219_adventure.rs"]
        pub(crate) mod adventure;
        #[path = "atlas_front.rs"]
        pub(crate) mod atlas_front;
        #[path = "atlas_activated.rs"]
        pub(crate) mod atlas_activated;
    };
}
#[path = "crest217_trigger.rs"]
mod spire_trigger;
#[path = "field212_spell.rs"]
mod field_spell;
#[path = "field212_static.rs"]
mod field_static;
#[path = "field212_trigger.rs"]
mod field_trigger;
#[path = "ridge_extra.rs"]
mod ridge_extra;
#[path = "ridge_secondary.rs"]
mod ridge_secondary;
#[path = "zenith_active.rs"]
mod active;
#[path = "zenith_static.rs"]
mod passive;
#[path = "zenith_spell.rs"]
mod spell;
#[path = "zenith_trigger.rs"]
mod trigger;
#[path = "horizon_token.rs"]
mod token;
#[path = "horizon_growth.rs"]
mod growth;
#[path = "horizon_attack.rs"]
mod attack;
#[test]
fn zenith_resolution() {
    validate_batch(include_str!("../zenith_cases.jsonl"), "ZENITH", "zenith_tests::zenith_resolution");
}

#[test]
fn mesa_resolution() {
    validate_batch(include_str!("../mesa_cases.jsonl"), "MESA", "zenith_tests::mesa_resolution");
}

#[test]
fn peak_resolution() {
    validate_batch(include_str!("../peak_cases.jsonl"), "PEAK", "zenith_tests::peak_resolution");
}

#[path = "eclipse_moon.rs"]
mod eclipse_moon;
#[path = "eclipse_dawn.rs"]
mod eclipse_dawn;
#[path = "eclipse_dusk.rs"]
mod eclipse_dusk;
#[test]
fn eclipse_resolution() {
    validate_batch(include_str!("../eclipse_cases.jsonl"), "ECLIPSE", "zenith_tests::eclipse_resolution");
}
#[path = "alchemy_moon.rs"]
mod alchemy_moon;
#[path = "alchemy_dawn.rs"]
mod alchemy_dawn;
#[path = "alchemy_dusk.rs"]
mod alchemy_dusk;
#[test]
fn alchemy_resolution() {
    validate_batch(include_str!("../alchemy_cases.jsonl"), "ALCHEMY", "zenith_tests::alchemy_resolution");
}
#[path = "aligned.rs"]
mod aligned;
#[test]
fn aligned_resolution() {
    validate_batch(include_str!("../aligned_cases.jsonl"), "ALIGNED", "zenith_tests::aligned_resolution");
}

#[path = "merge_meld.rs"]
mod merge_meld;
#[path = "merge_flip.rs"]
mod merge_flip;
#[path = "merge_mutate.rs"]
mod merge_mutate;
#[test]
fn merge_resolution() {
    validate_batch(include_str!("../merge_cases.jsonl"), "MERGE", "zenith_tests::merge_resolution");
}

#[path = "mosaic_levels.rs"]
mod mosaic_levels;
#[path = "mosaic_split.rs"]
mod mosaic_split;
#[path = "mosaic_prepare.rs"]
mod mosaic_prepare;
#[test]
fn mosaic_resolution() {
    validate_batch(include_str!("../mosaic_cases.jsonl"), "MOSAIC", "zenith_tests::mosaic_resolution");
}

#[path = "terra_perm.rs"]
mod terra_perm;
#[path = "terra_spell.rs"]
mod terra_spell;
#[path = "terra_walker.rs"]
mod terra_walker;

#[test]
fn terra_resolution() {
    validate_batch(include_str!("../terra_cases.jsonl"), "TERRA", "zenith_tests::terra_resolution");
}

#[test]
fn atlas_resolution() {
    // A printing-only replay of the pre-Atlas catalog must contain no Atlas cards.
    if option_env!("MTGB_SA_BATCH") == Some("219") {
        let names: std::collections::HashSet<_> = mtgb_sa::CARDS.iter().map(|p| p.name).collect();
        for line in include_str!("../atlas_cases.jsonl").lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            assert!(!names.contains(row["name"].as_str().unwrap()));
        }
        return;
    }
    atlas_vault::check(&mut practice::catalog_db(&[]));
    validate_batch(include_str!("../atlas_cases.jsonl"), "ATLAS", "zenith_tests::atlas_resolution");
}

#[test]
fn spire_resolution() {
    validate_batch(include_str!("../spire_cases.jsonl"), "SPIRE", "zenith_tests::spire_resolution");
}

#[test]
fn field_resolution() {
    validate_batch(include_str!("../field_cases.jsonl"), "FIELD", "zenith_tests::field_resolution");
}

#[test]
fn vale_resolution() {
    validate_batch(include_str!("../vale_cases.jsonl"), "VALE", "zenith_tests::vale_resolution");
}

#[test]
fn ridge_resolution() {
    validate_batch(include_str!("../ridge_cases.jsonl"), "RIDGE", "zenith_tests::ridge_resolution");
}

#[test]
fn alpine_resolution() {
    validate_batch(include_str!("../alpine_cases.jsonl"), "ALPINE", "zenith_tests::alpine_resolution");
}

#[test]
fn summit_resolution() {
    validate_batch(include_str!("../summit_cases.jsonl"), "SUMMIT", "zenith_tests::summit_resolution");
}

#[test]
fn horizon_resolution() {
    validate_batch(include_str!("../horizon_cases.jsonl"), "HORIZON", "zenith_tests::horizon_resolution");
}

// Check the unmodified effect fixture as well. Allow the bot to play
// a land or use other resources before casting the featured spell.
fn check_sequence(mut g: Game) {
    let card = g.player(A).hand[0];
    let mut cast = false;
    for _ in 0..100 {
        let who = g.pending().player().expect("game ended before cast");
        let priority = g.cast_window().is_none() && matches!(g.pending(), Decision::Priority { .. });
        if priority && g.stack.is_empty() && cast {
            assert!(!g.player(A).hand.contains(&card));
            return;
        }
        let action = if priority && (!g.stack.is_empty() || who != A) {
            Action::Pass
        } else {
            practice::bot(&g, who)
        };
        if priority && g.stack.is_empty() && who == A {
            assert!(!matches!(action, Action::Pass), "bot declined available cast");
        }
        cast |= matches!(action, Action::Cast {card:id,..} | Action::PlayLand {card:id,..} if id==card);
        g.submit(who,action).unwrap();
    }
    panic!("bot did not complete cast");
}

fn validate_batch(data: &str, tag: &str, case: &str) {
    let mut db = practice::catalog_db(&[]);
    let mut setup = practice::catalog_db(&[]);
    super::leap_tests::run_cases(
        &mut db,
        data,
        data.lines().count(),
        tag,
        case,
        |mut g, row, frames, replies| {
            if tag == "SPIRE" && matches!(row["name"].as_str(), Some("Knight of the Holy Nimbus" | "Clergy of the Holy Nimbus" | "Mossbridge Troll")) {
                spire_regen::check(g.clone(), row, &mut setup);
            }
            match row["part"].as_str().unwrap() {
                "trigger" if tag == "ALIGNED" => aligned::check(g.clone(), row, &mut setup),
                "trigger" if tag == "MERGE" => match row["family"].as_str() {
                    Some("meld") => merge_meld::check(g.clone(),row,&mut setup),
                    Some("flip") => merge_flip::check(g.clone(),row,&mut setup),
                    Some("mutate") => merge_mutate::check(g.clone(),row,&mut setup),
                    _ => panic!("unknown merge family"),
                },
                "trigger" if tag == "ALCHEMY" => match row["family"].as_str() {
                    Some("moon") => alchemy_moon::check(g.clone(),row,&mut setup),
                    Some("dawn") => alchemy_dawn::check(g.clone(),row,&mut setup),
                    Some("dusk") => alchemy_dusk::check(g.clone(),row,&mut setup),
                    _ => panic!("unknown rebalance family"),
                },
                "trigger" if tag == "ECLIPSE" => match row["family"].as_str() {
                    Some("moon") => eclipse_moon::check(g.clone(),row,&mut setup),
                    Some("dawn") => eclipse_dawn::check(g.clone(),row,&mut setup),
                    Some("dusk") => eclipse_dusk::check(g.clone(),row,&mut setup),
                    _ => panic!("unknown double-faced family"),
                },
                "trigger" if tag == "MOSAIC" => match row["group"].as_str() {
                    Some("class" | "leveler" | "case" | "prototype") => mosaic_levels::check(g.clone(),row,&mut setup),
                    Some("split") => mosaic_split::check(g.clone(),row,&mut setup),
                    Some("prepare") => mosaic_prepare::check(g.clone(),row,&mut setup),
                    _ => panic!("unknown multi-face family"),
                },
                "trigger" if tag == "TERRA" => match row["category"].as_str() {
                    Some("perm") => terra_perm::check(g.clone(), row, &mut setup),
                    Some("spell") => terra_spell::check(g.clone(), row, &mut setup),
                    Some("walker") => terra_walker::check(g.clone(), row, &mut setup),
                    _ => panic!("unknown Terra family"),
                },
                "trigger" if tag == "ATLAS" => match row["category"].as_str() {
                    Some("adventure") => spire_trigger::adventure::check(g.clone(), row, &mut setup),
                    Some("saga") => atlas_saga::check(g.clone(), row, &mut setup),
                    _ => panic!("unknown atlas family"),
                },
                "spell" if tag=="MESA" => mesa_spell::check(g.clone(), row, &mut setup),
                "trigger" if tag=="MESA" => mesa_trigger::check(g.clone(), row, &mut setup),
                "static" if tag=="MESA" => mesa_static::check(g.clone(), row, &mut setup),
                "active" if tag=="MESA" => active::mesa213::check(g.clone(), row, &mut setup),
                "spell" if tag=="PEAK" => peak_spell::check(g.clone(), row, &mut setup),
                "trigger" if tag=="PEAK" => peak_trigger::check(g.clone(), row, &mut setup),
                "static" if tag=="PEAK" => peak_static::check(g.clone(), row, &mut setup),
                "active" if tag=="PEAK" => active::peak215::check(g.clone(), row, &mut setup),
                "spell" if tag=="SPIRE" => spire_spell::check(g.clone(), row, &mut setup),
                "trigger" if tag=="SPIRE" => spire_trigger::check(g.clone(), row, &mut setup),
                "static" if tag=="SPIRE" => spire_static::check(g.clone(), row, &mut setup),
                "active" if tag=="SPIRE" => active::crest217::check(g.clone(), row, &mut setup),
                "spell" if tag=="FIELD" => field_spell::check(g.clone(), row, &mut setup),
                "static" if tag=="FIELD" => field_static::check(g.clone(), row, &mut setup),
                "trigger" if tag=="FIELD" => field_trigger::check(g.clone(), row, &mut setup),
                "active" => active::check(g.clone(), row, &mut setup),
                "spell" => spell::check(g.clone(), row, &mut setup),
                "static" => passive::check(g.clone(), row, &mut setup),
                "trigger" => trigger::check(g.clone(), row, &mut setup),
                _ => panic!("unknown effect lane"),
            }
            if row["token"] == true {
                token::check(&mut setup, row["name"].as_str().unwrap());
            }
            if row["growth"] == true {
                growth::check(&mut setup, row["name"].as_str().unwrap());
            }
            if row["attack"] == true {
                attack::check(&mut setup, row["name"].as_str().unwrap());
            }
            if let Some(need) = row["crew"].as_u64() {
                trigger::check_crew(&mut setup, row["name"].as_str().unwrap(), need as usize);
            }
            if tag == "RIDGE" {
                ridge_extra::check(g.clone(), row, &mut setup);
                ridge_secondary::check(g.clone(), row, &mut setup);
            }
            if tag == "MOSAIC" && row["competing_actions"] == true {
                check_sequence(g.clone());
            }
            if !row["play_fixture"].is_null() {
                let spec = serde_json::from_value(row["play_fixture"].clone()).unwrap();
                g = mtg_engine::scenario::build(&mut setup, &spec).unwrap();
            }
            if tag == "TERRA" || row["tap_foe"] == true || row["pre_aura"] == true || matches!(row["name"].as_str(),Some("For the Common Good" | "Glyph of Destruction" | "Glyph of Life")) {
                crate::four_seats::prepare_target(&mut g, row, A, B);
            }
            if !row["play_fixture"].is_null() && practice::needs_card_library(row["name"].as_str().unwrap()) {
                g.set_card_library(practice::test_library());
            }
            crate::four_seats::mesa_prepare(&mut g, &mut setup, row, A, B);
            prepare_priority(&mut g, row);
            if row["name"] == "Vault 21: House Gambit" {
                atlas_vault::check_ai(g.clone());
            } else if let Some(land) = match row["name"].as_str() {
                Some("Intervention Pact") => Some("Plains"),
                Some("Pact of Negation") => Some("Island"),
                Some("Summoner's Pact") => Some("Forest"),
                _ => None,
            } {
                // The original one-of-each fixture cannot pay the double pip.
                // Keep it for the client and require the bot to decline it.
                assert!(matches!(practice::bot(&g, A), Action::Pass));
                // Hold the land count constant and change only the missing color.
                let mut fixture = row["fixture"].clone();
                let field = fixture["players"][0]["battlefield"].as_array_mut().unwrap();
                let mountain = field.iter().position(|c| c == "Mountain").unwrap();
                field[mountain] = Value::from(land);
                let spec = serde_json::from_value(fixture).unwrap();
                let mut funded = mtg_engine::scenario::build(&mut setup, &spec).unwrap();
                prepare_priority(&mut funded, row);
                super::lunar_tests::ai(funded);
            } else if row["name"]=="One with Death" {
                assert!(matches!(practice::bot(&g,A), Action::Pass), "AI cast a losing spell");
            } else if row["name"].as_str().is_some_and(crate::practice::suspend_only) {
                let mut bot = g.clone();
                let id = bot.player(A).hand[0];
                let a = practice::bot(&bot,A);
                assert!(matches!(a,Action::Activate{source,..} if source==id));
                bot.submit(A,a).unwrap();
                assert!(bot.obj(id).moved_to.is_some_and(|x| bot.obj(x).zone == mtg_engine::Zone::Exile));
            } else if tag == "ALIGNED" && row["name"] == "Bind" {
                let mut bot = g.clone();
                let card = bot.player(A).hand[0];
                let action = practice::bot(&bot, A);
                assert!(matches!(action, Action::Cast {card:id, ..} if id == card));
                bot.submit(A, action).unwrap();
                for _ in 0..24 {
                    if bot.stack.is_empty() { break; }
                    let who = bot.pending().player().unwrap();
                    bot.submit(who, Action::Pass).unwrap();
                }
                assert!(bot.stack.is_empty());
                assert_eq!(bot.player(A).life, g.player(A).life);
                assert_eq!(bot.player(A).library.len()+1, g.player(A).library.len());
            } else if matches!(tag, "ECLIPSE" | "ALCHEMY" | "MERGE" | "ALIGNED") {
                check_sequence(g.clone());
            } else {
                super::lunar_tests::ai(g.clone());
            }
            super::wave_tests::drive(
                g,
                row,
                frames,
                replies,
                |game, row, menu, _| {
                    // Repeatable optional copies and damage loops have no natural upper bound.
                    if matches!(row["name"].as_str(), Some("Chain of Smog" | "Kindle the Carnage" | "Game of Chaos" | "Trade Secrets" | "Dance with Calamity" | "Forbidden Ritual" | "Lim-Dûl's Vault"))
                        && (matches!(game.pending(), Decision::PickOptions{purpose: Purpose::Optional,..})
                        || row["name"] == "Lim-Dûl's Vault" && matches!(game.pending(), Decision::PickOptions{purpose:Purpose::PayCost,..})) {
                        return menu.choices.iter().position(|c|matches!(&c.answer, Answer::Submit(a) if a == &Action::yes(false)));
                    }
                    None
                },
                |s, _| {
                    assert!(s.cast_window().is_none() && s.stack.is_empty());
                },
            );
        },
    );
}
