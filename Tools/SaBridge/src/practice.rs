use crate::cycling;
#[path = "prepare_bridge.rs"]
pub(crate) mod prepare_bridge;
#[path = "terra_ai.rs"]
mod terra_ai;
#[path = "mutate_bridge.rs"]
pub(crate) mod mutate_bridge;
#[path = "cast_path.rs"]
pub mod cast_path;
#[path = "split_bridge.rs"]
pub(crate) mod split_bridge;
#[path = "entry_choice.rs"]
pub mod entry_choice;
#[path = "dungeon_bridge.rs"]
pub(crate) mod dungeon;
#[path = "entry_followup.rs"]
pub mod entry_followup;
#[path = "search_groups.rs"]
mod search_groups;
#[path = "table_live.rs"]
pub(crate) mod table_live;
#[path = "modes_live.rs"]
pub(crate) mod modes_live;
#[path = "expedition.rs"]
pub(crate) mod expedition;
#[path = "puzzle.rs"]
pub(crate) mod puzzle;
fn install_names(game:&mut Game) {
    let mut index = mtg_engine::interact::NameIndex::default();
    let headers = include_str!(env!("MTGB_SA_NAME_INDEX"));
    index
        .faces
        .extend(mtg_engine::interact::NameFacts::from_script(headers));
    for printing in CARDS {
        for (name, facts) in mtg_engine::interact::NameFacts::from_script(printing.script) {
            index.faces.entry(name).or_insert(facts);
        }
    }
    game.set_name_index(std::sync::Arc::new(index));
}

use mtg_engine::card::ManaProduce;
use mtg_engine::decision::{Opt, Pile, Purpose};
use mtg_engine::scenario::default_answer;
use mtg_engine::{Action, Decision, Game, ObjectId, PlayerId, Target, Zone};
use serde::Deserialize;

use std::{collections::HashMap, sync::LazyLock};

pub use mtgb_sa::*;
const ROWS: &str = include_str!(env!("MTGB_SA_PRINTINGS"));
static INDEX: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    ROWS.lines()
        .map(|row| row.split_once('\t').expect("invalid printing row"))
        .collect()
});

// The single-threaded Linux launcher forks before ever reading a player's deck.
// Taking the template in a child leaves the parent's pristine copy untouched.
#[cfg(target_os = "linux")]
thread_local! {
    static INITIAL_DB: std::cell::RefCell<Option<mtg_engine::CardDb>> = const { std::cell::RefCell::new(None) };
}

#[cfg(target_os = "linux")]
pub(super) fn prepare_host() {
    LazyLock::force(&INDEX);
    INITIAL_DB.with(|db| db.replace(Some(catalog_db(&[]))));
}

pub fn check_catalog() -> Result<(), String> {
    if INDEX.len() != ROWS.lines().count() || INDEX.is_empty() {
        return Err("duplicate or empty SA printing table".into());
    }
    let mut db = catalog_db(&[]);
    for p in CARDS {
        if db.get(p.name)?.name != p.name || printing(p.name).zh.is_empty() {
            return Err(format!("invalid script for {}", p.name));
        }
    }
    for (key, name) in INDEX.iter() {
        if !key.contains('/') || printing(name).name != *name {
            return Err(format!("invalid printing {key}"));
        }
    }
    println!("SA: {} scripts, {} printings", CARDS.len(), INDEX.len());
    Ok(())
}

// SA creates a new object on every zone change. Follow its physical card back
// to the original deck entry instead of picking an arbitrary set by name.
#[derive(Clone, Default)]
pub struct Printings {
    cards: HashMap<ObjectId, &'static str>,
    auxiliary: Vec<(std::sync::Arc<mtg_engine::CardDef>, &'static str)>,
    // Only original registered cards can affect a temporary series pool.
    pub room_ante: bool,
    pub registered: Vec<(ObjectId,PlayerId,bool)>,
    pub named_copies: HashMap<ObjectId, &'static str>,
    pub tokens: HashMap<ObjectId, (&'static str, TokenSpec)>,
}
impl Printings {
    // Never guess the printing of an unregistered, dynamically created object.
    pub(crate) fn audit_key(&self, original: ObjectId) -> Option<&'static str> {
        self.cards.get(&original).copied()
    }
    #[cfg(test)]
    pub fn set_fixture(&mut self,id:ObjectId,key:&str) {
        self.cards.insert(id,*INDEX.get_key_value(key).unwrap().0);
    }
    pub fn key(&self, game: &Game, mut id: ObjectId) -> &'static str {
        if game.pizza_card(id){return "";}
        if let Some(source) = prepare_bridge::host(game,id) { id = source; }
        // The synthetic command source of a back-face ability is named
        // after that face (e.g. Tamiyo, Seasoned Scholar). Use the exact
        // originating permanent's printing, not the name of the back face.
        let host = game.effect_host(id);
        if host != id && matches!(game.obj(host).zone, mtg_engine::Zone::Battlefield | mtg_engine::Zone::Gone)
            && !game.obj(host).form.face_down && game.obj(host).def.name == game.obj(id).card.name
        {
            id = host;
        }
        while let Some(previous) = game.obj(id).moved_from {
            id = previous;
        }
        if let Some(&key) = self.cards.get(&id) { return key; }
        if let Some((_, key)) = self.auxiliary.iter().find(|(def, _)| std::sync::Arc::ptr_eq(def, &game.obj(id).def)) {
            return key;
        }
        #[cfg(test)]
        if game.obj(id).card.name=="Vivien Reid" { return "FDN/234"; }
        #[cfg(test)]
        if game.obj(id).card.name=="Atmospheric Greenhouse" { return "EOE/171"; }
        #[cfg(test)]
        if let Some((key, _))=pulse_prerequisites::lookup(&game.obj(id).card.name) { return key; }
        // Conjured cards have no physical deck entry. Choose a stable printing
        // among admitted faces only, independent of hash map iteration order.
        let name = &game.obj(id).card.name;
        INDEX.iter().filter_map(|(&key,&n)| (n==name).then_some(key)).min()
            .or_else(||GENERATED.iter().find(|(_,p)|p.name==name).map(|(key,_)|*key))
            .or_else(||variant_printings().iter().find(|(_,p)|p.name==name).map(|(key,_)|*key))
            .expect("generated card must have a verified printing")
    }
    pub fn record_copy(&mut self, game: &Game, original: ObjectId, copy: ObjectId) {
        let key = self.key(game, original);
        self.cards.insert(copy, key);
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    set_code: String,
    collector_number: String,
    count: usize,
}
#[derive(Deserialize)]
pub struct Deck {
    #[serde(default, deserialize_with="table_live::aux_deck")]
    planes: Vec<String>,
    #[serde(default, deserialize_with="table_live::aux_deck")]
    schemes: Vec<String>,
    #[serde(default, deserialize_with="table_live::aux_deck")]
    vanguards: Vec<String>,
    #[serde(default, deserialize_with="table_live::aux_deck")]
    conspiracies: Vec<String>,
    #[serde(default, rename="conspiracyNames")]
    conspiracy_names: Vec<modes_live::Agenda>,
    #[serde(default, alias = "attractionDeck", deserialize_with="table_live::aux_deck")]
    attractions: Vec<String>,
    #[serde(default, alias = "contraptionDeck", deserialize_with="table_live::aux_deck")]
    contraptions: Vec<String>,
    #[serde(default, rename = "commanderColors")]
    commander_colors: Option<String>,
    #[serde(default, rename = "draftSetup")]
    draft: Option<Registration>,
    #[serde(default, rename = "crypticSpiresColors")]
    spires: Option<String>,
    #[serde(default, rename = "mainOrder")]
    main_order: Option<Vec<String>>,
    cards: Vec<Entry>,
    sideboard: Option<Vec<Entry>>,
    companion: Option<Entry>,
    commanders: Option<Vec<Entry>>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Registration {
    seat: usize,
    notes: Vec<DraftNote>,
    chimera: Vec<String>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct DraftNote {
    name: String,
    guessed: bool,
    numbers: Vec<i32>,
    players: Vec<u8>,
    colors: Vec<String>,
    names: Vec<String>,
    types: Vec<String>,
    removed: Vec<String>,
}

fn registered_color(mark: &str) -> Result<mtg_engine::mana::Color, String> {
    use mtg_engine::mana::Color::*;
    match mark {
        "W" => Ok(W), "U" => Ok(U), "B" => Ok(B), "R" => Ok(R), "G" => Ok(G),
        _ => Err("无效的登记颜色".into()),
    }
}

pub(crate) fn prepare_stickers(name: &str, def: &mut std::sync::Arc<mtg_engine::CardDef>) -> Result<bool, String> {
    if !printing(name).script.contains("$ PutSticker") {
        return Ok(false);
    }
    // A sheet is not a game object. SA looks up token definitions on the
    // source of an ability and then on other objects, never on the sheet.
    // Attach the four required token scripts to the physical sticker source.
    let def = std::sync::Arc::make_mut(def);
    for sheet in sticker_sheets()? {
        def.tokens.extend(sheet.tokens.clone());
    }
    Ok(true)
}

pub(crate) fn needs_card_library(name: &str) -> bool {
    let script = printing(name).script;
    script.contains("$ MakeCard") || script.contains("$ Draft")
        || script.contains("$ AssembleContraption") || script.contains("AnySupportedCard")
        || is_table_card(name)
}
pub fn start(
    decks: &[Deck],
    seed: u64,
    first: PlayerId,
    life: i32,
    limited: bool,
    format: &str,
) -> Result<(Game, Printings), String> {
    start_table(decks, seed, first, life, limited, format, false, false, false, "")
}

// DeckCopyOrder stores the first draw first. SA pops from the back.
// Queue the actual object IDs per printing; names can share many printings.
fn apply_saved_order(game: &mut Game, decks: &[Deck], ids: &Printings) -> Result<(), String> {
    const INVALID: &str = "保存的牌序与主牌的印刷版本或张数不符";
    for (seat, deck) in decks.iter().enumerate() {
        let library = &mut game.players[seat].library;
        let Some(order) = deck.main_order.as_deref().filter(|order| !order.is_empty()) else {
            library.reverse();
            continue;
        };
        if order.len() != library.len() || order.len() > 500 { return Err(INVALID.into()); }
        let mut copies = HashMap::<String,Vec<ObjectId>>::new();
        for &id in library.iter().rev() {
            let key = ids.cards.get(&id).ok_or(INVALID)?;
            copies.entry(key.to_ascii_uppercase()).or_default().push(id);
        }
        for (slot,key) in library.iter_mut().rev().zip(order) {
            *slot = copies.get_mut(&key.to_ascii_uppercase()).and_then(Vec::pop).ok_or(INVALID)?;
        }
    }
    game.preserve_library_order();
    Ok(())
}

pub fn start_table(
    decks: &[Deck],
    seed: u64,
    first: PlayerId,
    life: i32,
    limited: bool,
    format: &str,
    giant: bool,
    no_shuffle: bool,
    use_ante: bool,
    party: &str,
) -> Result<(Game, Printings), String> {
    start_session(decks,seed,first,life,limited,format,giant,no_shuffle,use_ante,party,None,SessionOptions::default())
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionOptions {
    pub audit_library: bool,
    pub physical_shuffle: bool,
    pub skip_deck_check: bool,
    pub commander_draft: bool,
    pub minimum_main_deck_size: Option<usize>,
    pub maximum_sideboard_size: Option<usize>,
}

pub fn start_session(
    decks: &[Deck],
    seed: u64,
    first: PlayerId,
    life: i32,
    limited: bool,
    format: &str,
    giant: bool,
    no_shuffle: bool,
    use_ante: bool,
    party: &str,
    expedition: Option<&expedition::Expedition>,
    options: SessionOptions,
) -> Result<(Game, Printings), String> {
    if expedition.is_some() != (format=="expedition") || expedition.is_some() &&
        (decks.len()!=2 || giant || limited || use_ante || !party.is_empty() ||
        decks.iter().any(|d|modes_live::enabled(d) || !d.attractions.is_empty() || !d.contraptions.is_empty() ||
            d.companion.is_some() || d.sideboard.as_ref().is_some_and(|v|!v.is_empty()))) {
        return Err("远征开局设置不适用".into());
    }
    use mtg_engine::seat::CommanderRules;
    let commander_draft = options.commander_draft;
    if commander_draft && (format != "commander" || !(3..=5).contains(&decks.len()) || limited || giant ||
        options.skip_deck_check || use_ante || !party.is_empty() || life != 40 ||
        decks.iter().any(|d| d.sideboard.as_ref().is_some_and(|v| !v.is_empty()))) {
        return Err("指挥官轮抓每桌需要三至五名牌手、40 点生命和已登记的主牌与主将".into());
    }
    if giant && (limited || matches!(format, "duelcommander" | "brawl") || life != if format == "commander" { 60 } else { 30 }) {
        return Err("双头巨人赛制或起始生命不符".into());
    }
    let rules = match format {
        "commander" | "expedition" => Some(CommanderRules::COMMANDER),
        "duelcommander" => Some(CommanderRules::DUEL),
        "brawl" => Some(CommanderRules::BRAWL),
        _ => None,
    };
    let seats = if giant { 4 } else { modes_live::seats(format,decks) };
    if format == "commander" && seats != 4 && (!party.is_empty() || decks.iter().any(modes_live::enabled)) {
        return Err("指挥官活动及附加玩法需要四名牌手".into());
    }
    if decks.len() != seats || first.0 as usize >= seats {
        return Err("赛制与席位不匹配".into());
    }
    #[cfg(target_os = "linux")]
    let mut db = INITIAL_DB.with(|db| db.take()).unwrap_or_else(|| catalog_db(&[]));
    #[cfg(not(target_os = "linux"))]
    let mut db = catalog_db(&[]);
    let mut printings = Printings::default();
    let mut game = Game::new(seats, seed);
    game.configure_library(options.physical_shuffle, options.audit_library);
    // Relax only the construction checks selected by the local/LAN host.
    // Never relax the wire budget, printing checks or limited-pool registration.
    let unchecked = options.skip_deck_check && !limited && expedition.is_none() && !use_ante;
    let main_floor = if unchecked { 0 } else if expedition.is_some() { 1 }
        else if limited { 7 } else { options.minimum_main_deck_size.unwrap_or(7).clamp(1, 7) };
    let side_limit = options.maximum_sideboard_size.unwrap_or(15).min(30);
    if let Some(rules) = rules {
        let expected_life = if party=="god-of-mischief" {60} else {rules.starting_life};
        if expedition.is_none() && !giant && expected_life != life && !(matches!(format, "duelcommander" | "brawl") && party.is_empty()) { return Err("指挥官起始生命不符".into()); }
        game.set_commander_rules(rules);
        if format == "brawl" { game.set_free_mulligans(1); }
    }
    if limited { game.set_min_deck_size(40); }
    if commander_draft { game.set_min_deck_size(60); }
    if giant { game.set_two_headed_giant(); }
    // SA records each player's starting life during Game::start.
    for player in &mut game.players {
        player.life = life;
    }
    let mut needs_name_index = decks.iter().any(|d|!d.conspiracies.is_empty());
    let mut needs_pool = decks.iter().any(modes_live::enabled);
    let mut needs_stickers = false;
    let mut table = table_live::Setup::default();
    if use_ante {
        if format != "none" || seats != 2 || giant || limited { return Err("赌注只适用于无赛制双人房".into()); }
        table.enable_ante();
        printings.room_ante = true;
    }
    // Allocate the two libraries first. Adding a sideboard must not shift the
    // second player's opening library IDs or affect either player's shuffle.
    // The host checks the opened pool. Mirror OnlineMessageGuard's per-seat
    // total here, without imposing the constructed sideboard limit on Limited.
    let mut remaining = vec![500usize; seats];
    let mut chimeras = vec![None; seats];
    let mut exiles = vec![Vec::new(); seats];
    for (seat, deck) in decks.iter().enumerate() {
        let Some(draft) = deck.draft.as_ref().filter(|d| d.seat != 0) else { continue };
        if !limited || !matches!(format,"draft" | "cube" | "rochester" | "rochester-cube" | "omniscience-draft")
            || draft.seat > 8 || (1..3).contains(&draft.chimera.len()) {
            return Err("无效的轮抓登记".into());
        }
        exiles[seat] = draft.chimera.clone();
        for n in &draft.notes {
            let mut note = mtg_engine::deck_notes::DeckNote {
                guessed: n.guessed,
                numbers: n.numbers.clone(),
                names: n.names.clone(),
                types: n.types.clone(),
                colors: n.colors.iter().map(|s| registered_color(s)).collect::<Result<_, _>>()?,
                ..Default::default()
            };
            for &player in &n.players {
                if !(1..=seats as u8).contains(&player) { return Err("无效的轮抓对手".into()); }
                note.players.push(player - 1);
            }
            for key in &n.removed {
                use mtg_engine::card::Keyword::*;
                let name = INDEX.get(key.as_str()).ok_or("轮抓移出牌不在 SA 牌库中")?;
                let card = table_live::physical(&mut db,key,name)?;
                if !card.types.has(mtg_engine::card::CardType::Creature) { continue; }
                for kw in &card.keywords {
                    let tag = match kw {
                        Flying => "Flying", FirstStrike => "First Strike", DoubleStrike => "Double Strike",
                        Deathtouch => "Deathtouch", Haste => "Haste", Hexproof => "Hexproof",
                        Indestructible => "Indestructible", Lifelink => "Lifelink", Menace => "Menace",
                        Reach => "Reach", Vigilance => "Vigilance", _ => continue,
                    };
                    note.keywords.push(tag.into());
                }
            }
            game.set_deck_note(PlayerId(seat as u8), &n.name, note);
        }
    }
    // Two WUBRG letters per physical Spires, main first, then sideboard.
    // A name-based deck note cannot distinguish two copies owned by one seat.
    let mut circles: Vec<_> = decks.iter().map(|d| d.spires.as_deref().unwrap_or("").bytes()).collect();
    for zone in [Zone::Library, Zone::Sideboard] {
        for (seat, deck) in decks.iter().enumerate() {
            let limit = if zone == Zone::Library || limited || unchecked || expedition.is_some() {
                remaining[seat]
            } else {
                remaining[seat].min(side_limit)
            };
            let entries = if zone == Zone::Library {
                &deck.cards[..]
            } else {
                deck.sideboard.as_deref().unwrap_or_default()
            };
            let mut size = 0;
            for e in entries {
                if e.count == 0 || e.count > limit - size {
                    return Err("无效的主牌或备牌数量".into());
                }
                let requested = format!("{}/{}", e.set_code.trim(), e.collector_number.trim());
                let (&key, &name) = INDEX
                    .get_key_value(requested.as_str())
                    .ok_or("这张印刷尚未接入 SA")?;
                let mut def = table_live::physical(&mut db,key,name)?;
                // A sideboard in Constructed or Sealed is not a pool of cards
                // this player drafted. Only a draft can supply this setup cost.
                if matches!(name, "Arcane Savant" | "Caller of the Untamed")
                    && !(limited && matches!(format, "draft" | "cube" | "rochester" | "rochester-cube" | "omniscience-draft")) {
                    std::sync::Arc::make_mut(&mut def).ext.opening_deck.clear();
                }
                table.observe(name, zone);
                needs_name_index |= name == "Pithing Needle" || name == "Look at Me, I'm the DCI";
                needs_pool |= needs_card_library(name);
                needs_stickers |= prepare_stickers(name, &mut def)?;
                for _ in 0..e.count {
                    let mut physical = def.clone();
                    if name == "Cryptic Spires" && (zone == Zone::Library || circles[seat].len() != 0) {
                        use mtg_engine::mana::Color;
                        let mut next = || match circles[seat].next() {
                            Some(b'W') => Ok(Color::W), Some(b'U') => Ok(Color::U),
                            Some(b'B') => Ok(Color::B), Some(b'R') => Ok(Color::R),
                            Some(b'G') => Ok(Color::G), _ => Err("请为隐密尖峰选择两种颜色"),
                        };
                        let (a, b) = (next()?, next()?);
                        if a == b { return Err("隐密尖峰需要两种不同的颜色".into()); }
                        let ability = std::sync::Arc::make_mut(&mut physical).mana_abilities.iter_mut()
                            .find(|m| matches!(m.produce, ManaProduce::Circled))
                            .ok_or("隐密尖峰的产费异能缺失")?;
                        ability.produce = ManaProduce::OneOf(vec![a, b]);
                    }
                    // Selection is registered with the limited deck before either player draws.
                    if name == "Volatile Chimera" {
                        std::sync::Arc::make_mut(&mut physical).triggers.clear();
                    }
                    let exile = (zone == Zone::Sideboard).then(|| exiles[seat].iter().position(|v| v == key)).flatten();
                    let id = game.create_card(PlayerId(seat as u8), physical, if exile.is_some() { Zone::Exile } else { zone });
                    if zone == Zone::Library && name == "Volatile Chimera" { chimeras[seat] = Some(id); }
                    if let Some(i) = exile {
                        if !game.obj(id).card.types.has(mtg_engine::card::CardType::Creature) {
                            return Err("只能放逐抓到的生物牌".into());
                        }
                        exiles[seat].swap_remove(i);
                        game.track.exiled_with.insert(id, chimeras[seat].ok_or("主牌没有无常盖美拉")?);
                    }
                    if use_ante {
                        printings.registered.push((id, PlayerId(seat as u8), zone == Zone::Sideboard));
                    }
                    printings.cards.insert(id, key);
                }
                size += e.count;
            }
            remaining[seat] -= size;
            if zone == Zone::Library && size < main_floor {
                return Err("起手不足七张".into());
            }
        }
    }
    if exiles.iter().any(|v| !v.is_empty()) { return Err("放逐的牌不在备牌中".into()); }
    if circles.iter().any(|c| c.len() != 0) { return Err("隐密尖峰选色数量不符".into()); }
    for (seat, deck) in decks.iter().enumerate() {
        let leaders = deck.commanders.as_deref().unwrap_or_default();
        if rules.is_none() {
            if !leaders.is_empty() { return Err("该赛制不可注册主将".into()); }
            continue;
        }
        if format == "brawl" && leaders.len() != 1 && !unchecked { return Err("争锋须指定一位主将".into()); }
        let total = deck.cards.iter().map(|e| e.count).sum::<usize>() + leaders.len();
        if commander_draft && (!(1..=2).contains(&leaders.len()) || total < 60) {
            return Err("指挥官轮抓须有一至两位主将，主牌与主将合计至少60张".into());
        }
        if leaders.len() > 2 || leaders.len() > remaining[seat] || (!unchecked && (leaders.is_empty() ||
            (!commander_draft && expedition.is_none() && total != 100))) {
            return Err("主牌与主将合计须为100张".into());
        }
        let mut names = std::collections::HashSet::new();
        let marks = deck.commander_colors.as_deref().unwrap_or("");
        if !marks.is_empty() && (!marks.is_ascii() || marks.len() != leaders.len()) { return Err("主将选色数量不符".into()); }
        for (i, e) in leaders.iter().enumerate() {
            let requested = format!("{}/{}", e.set_code.trim(), e.collector_number.trim());
            let (&key, &name) = INDEX.get_key_value(requested.as_str()).ok_or("主将印刷尚未接入 SA")?;
            if e.count != 1 || (!commander_draft && !names.insert(name)) { return Err("主将数量或重复注册错误".into()); }
            // Partner legality and deck identity are checked by the host before dispatch.
            // A commander can conjure from the card library even when no deck card does.
            needs_pool |= needs_card_library(name);
            let mut def = table_live::physical(&mut db,key,name)?;
            table.observe(name, Zone::Command);
            needs_stickers |= prepare_stickers(name, &mut def)?;
            // SA already applies the registered color in every zone. The legacy
            // NewGame trigger would independently ask again at first upkeep.
            if name == "The Prismatic Piper" { std::sync::Arc::make_mut(&mut def).triggers.clear(); }
            let id = game.add_commander(PlayerId(seat as u8), def);
            if !marks.is_empty() {
                let mark = &marks[i..i+1];
                if matches!(name, "The Prismatic Piper" | "Faceless One" | "Clara Oswald") {
                    game.seat.commander_colors.insert(id, registered_color(mark)?);
                } else if mark != "-" { return Err("此主将不能指定颜色".into()); }
            }
            printings.cards.insert(id, key);
        }
    }
    table.install(&mut game, &mut db, &mut printings, decks, limited)?;
    if needs_name_index {install_names(&mut game);}
    modes_live::install(&mut game,&mut db,&mut printings,decks,limited,life)?;
    if let Some(battle)=expedition {
        game.set_min_deck_size(1);
        battle.install(&mut game,&mut db,&mut printings)?;
    }
    if needs_pool {
        game.set_card_library(std::sync::Arc::new(mtg_engine::db::CardLibrary::new(db)));
    }
    let omni = format == "omniscience-draft";
    if omni {
        for seat in 0..seats {
            game.install_draft_emblem(PlayerId(seat as u8)).map_err(|e| format!("全知全能徽记 {e:?}"))?;
        }
    }
    match party {
        "" => {}
        "heart-of-the-mountain" if format == "commander" && !giant && seats == 4 => {
            game.install_arkenstone().map_err(|e| format!("山中之心 {e:?}"))?;
        }
        "final-fantasy-quests" if format == "commander" && !giant && seats == 4 => {
            let tokens: Vec<_> = mtgb_sa::token_specs()
                .filter(|t|matches!(t.key, "c_1_1_hero" | "c_a_treasure_sac" | "c_a_food_sac"))
                .map(|t|(t.key, t.script)).collect();
            game.install_quests(&tokens).map_err(|e| format!("英雄任务 {e:?}"))?;
        }
        "nauctis-grand-marine-preview" if format == "commander" && !giant && seats == 4 => {
            let shark = mtgb_sa::token_specs().find(|t|t.key=="r_3_3_shark").ok_or("缺少鲨鱼模板")?;
            game.install_nauctis(shark.script).map_err(|e| format!("广袤海域 {e:?}"))?;
        }
        "rings-of-power" if format == "commander" && !giant && seats == 4 => {
            let tokens: Vec<_> = mtgb_sa::token_specs()
                .filter(|t|matches!(t.key, "c_a_treasure_sac" | "c_a_food_sac" | "r_2_2_human_knight" | "b_3_3_wraith_menace"))
                .map(|t|(t.key, t.script)).collect();
            game.install_rings(&tokens).map_err(|e| format!("力量之戒 {e:?}"))?;
        }
        "thunder-junction-bounties" if format=="commander" && !giant && seats==4 => {
            let tokens:Vec<_>=mtgb_sa::token_specs()
                .filter(|t| matches!(t.key,"c_a_treasure_sac"|"r_1_1_mercenary_pump_sorcery"))
                .map(|t|(t.key,t.script)).collect();
            game.install_frontier(&tokens).map_err(|e| format!("光雷驿悬赏 {e:?}"))?;
        }
        "tarkir-dragonstorm" if format=="commander" && !giant && seats==4 => {
            let tokens:Vec<_>=mtgb_sa::token_specs()
                .filter(|t| matches!(t.key,"r_4_4_dragon_flying"|"w_x_x_spirit"|"r_1_1_warrior"))
                .map(|t|(t.key,t.script)).collect();
            game.install_clans(&tokens).map_err(|e|format!("鞑契龙暴 {e:?}"))?;
        }
        "mystery-pizza" if format=="commander" && !giant && seats==4 => {
            let ninja=mtgb_sa::token_specs().find(|s|s.key=="b_1_1_ninja").ok_or("缺少忍者衍生物")?;
            game.install_pizza(ninja.script).map_err(|e|format!("神秘披萨 {e:?}"))?;
        }
        "ixalan-inner-sun" if format=="commander" && !giant && seats==4 => {
            let tokens:Vec<_>=mtgb_sa::token_specs().filter(|s|matches!(s.key,"c_a_treasure_sac"|"u_1_1_merfolk_hexproof"|"g_3_3_dinosaur_trample")).map(|s|(s.key,s.script)).collect();
            game.install_ixalan(&tokens).map_err(|e|format!("寻找内阳奇密理 {e:?}"))?;
        }
        "god-of-mischief" if format=="commander" && !giant && seats==4 => {
            game.install_loki(first).map_err(|e|format!("洛基的诡计 {e:?}"))?;
        }
        _ => return Err("未知或不兼容的指挥官活动".into()),
    }
    if no_shuffle { apply_saved_order(&mut game,decks,&printings)?; }
    game.start(first, if omni { 3 } else { 7 });
    if needs_stickers {
        // Give every seat a seeded three-sheet draw, including opponents
        // who gain control of a sticker effect. Do not alter opening hands.
        let sheets = sticker_sheets()?;
        for seat in 0..seats {
            game.set_sticker_sheets(PlayerId(seat as u8), sheets.clone());
        }
    }
    if !modes_live::before_companions(&game) {
        register_companions(&mut game,&printings,decks)?;
    }
    Ok((game, printings))
}

pub(crate) fn register_companions(game:&mut Game,printings:&Printings,decks:&[Deck])->Result<(),String>{
    // Only the registered companion may be revealed. Never offer a card
    // simply because a copy is in the sideboard (including a Limited pool).
    while let Decision::PickCards{player,purpose:Purpose::Companion,options,..}=game.pending(){
        let registered=decks[player.0 as usize].companion.as_ref()
            .filter(|e|!e.set_code.is_empty()).map(|e|format!("{}/{}",e.set_code,e.collector_number));
        let cards=options.into_iter().find(|&id|Some(printings.key(&game,id))==registered.as_deref())
            .into_iter().collect();
        game.submit(player,Action::PickCards{cards}).map_err(|e|e.to_string())?;
    }
    for (seat,d) in decks.iter().enumerate(){
        if let Some(e)=d.companion.as_ref().filter(|e|!e.set_code.is_empty()){
            let key=format!("{}/{}",e.set_code,e.collector_number);
            if e.count!=1 || !game.companion_of(PlayerId(seat as u8))
                .is_some_and(|id|printings.key(&game,id)==key){
                return Err("行侣不在备牌中或不满足组牌条件".into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
pub static TEST_SHIP:Printing=include!("../tests/support/entry_ship.rs");
#[cfg(test)]
#[path = "../tests/support/pulse_prerequisites.rs"]
mod pulse_prerequisites;
// Support permanent for the Vivien subtype gate. No loyalty abilities are exercised.
#[cfg(test)]
pub static TEST_VIVIEN: Printing = Printing {
    name: "Vivien Reid", zh:"薇薇安瑞德", script:"Name:Vivien Reid\nManaCost:3 G G\nTypes:Legendary Planeswalker Vivien\nLoyalty:5",
    chain:None, aura:None, damage:"", activation:None, modal:None, removal:"", pump:None,
    token:None, draw_activation:None, mana_risk:None, payment:"", alternate:false, copy_rules:"",
    target_text:"", self_trigger:"",
};
static PIZZA:Printing=Printing{
    name:"神秘披萨",zh:"神秘披萨",script:mtg_engine::PIZZA_FACE,
    chain:None,aura:None,damage:"",activation:None,modal:None,removal:"",pump:None,
    token:None,draw_activation:None,mana_risk:None,payment:"",alternate:false,copy_rules:"",
    target_text:"",self_trigger:"",
};
#[track_caller]
pub fn printing(name: &str) -> &'static Printing {
    let Some(p) = try_printing(name) else { panic!("unregistered SA card {name}") };
    p
}
pub(crate) fn try_printing(name: &str) -> Option<&'static Printing> {
    if name==PIZZA.name{return Some(&PIZZA);}
    if let Some(p)=expedition::face(name){return Some(p);}
    if let Ok(i)=CARDS.binary_search_by_key(&name, |p| p.name){return Some(&CARDS[i]);}
    #[cfg(test)]
    if name=="Vivien Reid" { return Some(&TEST_VIVIEN); }
    #[cfg(test)]
    if name=="Atmospheric Greenhouse" { return Some(&TEST_SHIP); }
    #[cfg(test)]
    if let Some((_, p))=pulse_prerequisites::lookup(name) { return Some(p); }
    if let Some((_,p))=GENERATED.iter().find(|(_,p)|p.name==name) {return Some(p);}
    if let Some((_,p))=variant_printings().iter().find(|(_,p)|p.name==name) {return Some(p);}
    if let Some(face)=specialized(name) {return try_printing(face.base);}
    // A copied face may carry its own printed name.
    if let Some(p) = CARDS.iter().find(|p| reverse(p, "ReverseName").is_some() &&
        p.face_script(true).lines().next().and_then(|s|s.strip_prefix("Name:")) == Some(name)) {
        return Some(p);
    }
    // A copy of a modal back face can have that face's own name.
    CARDS.iter().find(|p|p.modal.is_some_and(|face|face.name==name))
        .or_else(||prepare_bridge::by_name(name))
}
pub fn printing_by_key(key: &str) -> &'static Printing {
    if let Some(&name) = INDEX.get(key) { return printing(name); }
    variant_printings().iter().chain(GENERATED.iter()).find(|(k,_)|*k==key)
        .map(|(_,p)|p).expect("unregistered SA printing")
}
// Empower starts from the generic "Token" template. SA names the permanent
// after the planeswalker subtype as it enters, before any menu is built.
pub(crate) fn token_object_name(spec: &mtgb_sa::TokenSpec) -> Option<&'static str> {
    match spec.key {
        "u_empower" => Some("Jace Token"),
        _ => spec.script.lines().next()?.strip_prefix("Name:"),
    }
}

// TokenSpec.rule can describe the spell creating the token, not its ability.
pub(crate) fn targeted_token_text(spec: &TokenSpec) -> &'static str {
    match spec.key {
        "c_a_meteorite" => "当此衍生物进战场时，它对任意一个目标造成2点伤害。",
        "br_6_6_dragon_flying_menace_gainctrl" => "获得目标由受到战斗伤害的牌手操控之神器的操控权。",
        _ => spec.keywords,
    }
}

// Use the generated object's script. Distinct tokens can share a name, and
// the permanent responsible for making one can change its abilities or leave.
pub(crate) fn token_by_script(script: &str) -> Option<&'static TokenSpec> {
    static SPECS: LazyLock<HashMap<&str, TokenSpec>> = LazyLock::new(|| {
        mtgb_sa::token_specs().map(|t| (t.script, t)).collect()
    });
    SPECS.get(script)
}

pub(crate) fn token_by_key(key: &str) -> Option<TokenSpec> {
    static SPECS: LazyLock<HashMap<&str, TokenSpec>> = LazyLock::new(|| {
        mtgb_sa::token_specs().map(|t| (t.key, t)).collect()
    });
    SPECS.get(key).copied()
}

// A token can be gone before we choose its trigger's targets.
fn token_trigger_text(g: &Game, id: ObjectId) -> &'static str {
    let obj = g.obj(id);
    let script = obj.card.source.as_deref().unwrap_or_default();
    if let Some(rule) = token_by_script(script).map(targeted_token_text).filter(|s| !s.is_empty()) {
        return rule;
    }
    // Token copies can carry a printed card's actual ability.
    if let Ok(i) = CARDS.binary_search_by_key(&obj.card.name.as_str(), |p| p.name) {
        let p = &CARDS[i];
        if p.script == script && !p.self_trigger.is_empty() {
            return p.self_trigger;
        }
    }
    "请为此衍生物的触发式异能选择目标。"
}
pub(crate) fn reverse(p: &Printing, key: &str) -> Option<&'static str> {
    p.chain?.trigger_texts.iter().find_map(|(k, v)| (*k == key).then_some(*v))
}

fn object_name(g: &Game, id: ObjectId) -> &'static str {
    if let Some(name) = g.party_name(id) { return name; }
    if g.agenda_hidden(id) { return "隐藏议程"; }
    if g.obj(id).zone == Zone::Battlefield && g.obj(id).form.face_down {
        return "面朝下的生物";
    }
    if let Some(top)=g.merged_cards(id).first().filter(|p|!p.token && mutate_bridge::mutated(g,id)) {return printing(&top.def.name).zh;}
    let name = &g.obj(id).card.name;
    if let Some(face)=prepare_bridge::face(g,id) { return face.zh; }
    if let Some(title) = dungeon::title(name) { return title; }
    if name.is_empty() && g.obj(id).token { return "无名衍生物"; }
    if name == OKO_EMBLEM {return "仙灵领主瓯柯的徽记";}
    if name == BEAST_EMBLEM { return BEAST_NAME; }
    if name == HERO_EMBLEM {
        return EMBLEM_NAME;
    }
    if g.obj(id).token {
        if let Some(spec) = g.obj(id).card.source.as_deref().and_then(token_by_script) {
            return spec.zh;
        }
        static NAMES: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
            mtgb_sa::token_specs()
                .filter_map(|t| Some((token_object_name(&t)?, t.zh)))
                .collect()
        });
        if let Some(zh) = NAMES.get(name.as_str()) {
            return zh;
        }
    }
    if let Some(face)=specialized(name){return face.zh;}
    let p = if g.obj(id).token {
        // A token copy may represent a printed card, but a generated token
        // with a dynamic name need not have a deck printing at all.
        let Some(p) = try_printing(name) else { return "衍生物" };
        p
    } else {
        printing(name)
    };
    if split_bridge::split(g,id) {
        return split_bridge::display_name(g,id,p);
    }
    if g.shows_back(id) || p.name != name {
        if let Some(label) = reverse(p, "ReverseName") { return label; }
    }
    if let Some(back) = p.modal {
        if g.obj(id).def.name == back.name {
            return back.zh;
        }
    }
    p.zh
}
fn label(g: &Game, id: ObjectId) -> String {
    if g.obj(id).card.name == HERO_EMBLEM {
        return EMBLEM_NAME.into();
    }
    format!("{} #{}", object_name(g, id), id.0 + 1)
}

pub const RETURN_LAND: &str = "将一块由你操控的地移回其拥有者手上。";

// SA uses Search for untargeted battlefield choices too. The pending
// candidates, not a card's historical validation profile, identify the zone.
pub(super) fn battlefield_search(g: &Game, options: &[ObjectId]) -> bool {
    !options.is_empty() && options.iter().all(|&id| g.obj(id).zone == Zone::Battlefield)
}

#[cfg(test)]
#[path = "search_regression.rs"]
mod search_regression;

pub fn land_choice(g:&Game,id:ObjectId)->bool {
    matches!(g.obj(id).card.name.as_str(),"Noggle Bridgebreaker"|"Kazandu Stomper"|"Tazeem Raptor"|"Wormfang Newt"|"Wormfang Turtle")
}

pub fn bounce_source(g: &Game, id: ObjectId) -> bool {
    static LANDS: LazyLock<std::collections::HashSet<&str>> = LazyLock::new(|| {
        CARDS
            .iter()
            .filter(|p| p.returns_land())
            .map(|p| p.name)
            .collect()
    });
    LANDS.contains(g.obj(id).card.name.as_str())
}

// Only the catalogued single, mandatory self-entry triggers. Never derive
// the outcome from this display metadata. SA resolves the actual trigger.
pub fn entry_effect(script: &str) -> Option<(&str, usize)> {
    let trigger = script.lines().find(|s| {
        s.starts_with("T:Mode$ ChangesZone ")
            && s.contains("Destination$ Battlefield")
            && s.contains(" | ValidCard$ Card.Self | ")
    })?;
    let key = trigger
        .split(" | ")
        .find_map(|f| f.strip_prefix("Execute$ "))?;
    // Tapped dual lands also have an ETBTapped replacement SVar.
    let line = script.lines().find_map(|s| {
        s.strip_prefix("SVar:")?
            .strip_prefix(key)?
            .strip_prefix(":DB$ ")
    })?;
    let effect = line.split_whitespace().next()?;
    if key == "TrigBounce" && effect == "ChangeZone" && line.contains("ChangeType$ Land.YouCtrl") {
        return Some(("ReturnLand", 1));
    }
    let amount = line.rsplit_once("$ ")?.1.parse().ok()?;
    Some((effect, amount))
}

// b49fb2d defaults all library searches to optional. A search for any
// card must find one if the library isn't empty, including a private tutor.
pub fn required_search(g:&Game, id:ObjectId) -> bool {
    let obj=g.obj(id);
    matches!(obj.card.name.as_str(),"Takenuma, Abandoned Mire"|"Ring of Three Wishes"|"Shimian Specter"|"Obscura Confluence") || (!obj.token
        && CARDS.binary_search_by_key(&obj.card.name.as_str(),|p|p.name)
            .is_ok_and(|i| CARDS[i].chain.is_some_and(|c|c.target=="Tutor" || (c.event=="search_wave" && c.target=="any"))))
}

pub fn search_filter(script: &str) -> Option<&str> {
    if !script.contains("Origin$ Library | Destination$ Battlefield") {
        return cycling::filter(script);
    }
    script
        .split(" | ")
        .find_map(|s| s.strip_prefix("ChangeType$ "))
}

pub fn search_text(script: &str) -> String {
    let types = search_filter(script).unwrap_or_default();
    let noun = match types {
        "Land.Basic" => "基本地".to_string(),
        "Land.Artifact" => "神器地".to_string(),
        "Land.Snow" => "雪境地".to_string(),
        _ => types
            .split(',')
            .map(|s| match s.trim_start_matches("Land.") {
                "Plains" => "平原",
                "Island" => "海岛",
                "Swamp" => "沼泽",
                "Mountain" => "山脉",
                "Forest" => "树林",
                _ => "地",
            })
            .collect::<Vec<_>>()
            .join("或"),
    };
    if cycling::filter(script).is_some() {
        return format!("从你的牌库中搜寻一张{noun}牌，展示并置于手上，然后洗牌。");
    }
    let count = if script.contains("ChangeNum$ 2") {
        "至多两张"
    } else {
        "一张"
    };
    let tapped = if script.contains(" | Tapped$ True") {
        "横置"
    } else {
        ""
    };
    format!("搜寻{count}{noun}牌，{tapped}放进战场，然后洗牌。")
}

#[derive(Clone)]
pub enum Answer {
    LokiPick(Option<usize>),
    CastPath(cast_path::Path),
    HandMenu(Option<ObjectId>),
    Acknowledge,
    ChooseAmount(Action),
    AimAmount(Action),
    TriggerTile(ObjectId),
    OrderTriggers,
    Aim(ObjectId, bool),
    AimSecond(ObjectId, ObjectId),
    PickNewTarget(Target),
    SpliceTarget(Option<Target>),
    AimLoyalty(ObjectId,usize),
    Pay(Action),
    PermanentMenu(Option<ObjectId>),
    UndoMana,
    MixedMana(Action, Vec<i32>),
    BeginBottom,
    Powder(bool),
    Arrange(ObjectId, usize),
    ResetArrange,
    Attacker(ObjectId, Option<Target>),
    Team(Vec<(ObjectId, Target)>),
    Submit(Action),
    Toggle(ObjectId),
    Block(ObjectId, ObjectId),
    SetAmounts(Vec<i32>),
}
pub struct Choice {
    pub key: String,
    pub label: String,
    pub answer: Answer,
}
#[derive(Clone, Default)]
pub struct Selection {
    pub loki_pick: Option<usize>,
    pub cast_path: Option<cast_path::Path>,
    pub hand_menu: Option<ObjectId>,
    pub variable: Option<Action>,
    pub extra_mana: Vec<Action>,
    pub splice: Option<Action>,
    pub splice_targets: Option<Vec<Target>>,
    pub aiming: Option<(ObjectId, bool)>,
    pub first_target: Option<ObjectId>,
    pub loyalty_index: Option<usize>,
    pub new_targets: Vec<Target>,
    pub payment: Option<Action>,
    pub permanent: Option<ObjectId>,
    pub keeping: bool,
    pub powder: Option<bool>,
    pub attackers: Vec<(ObjectId, Target)>,
    pub cards: Vec<ObjectId>,
    pub piles: [Vec<ObjectId>; 2],
    pub blocks: Vec<(ObjectId, ObjectId)>,
    pub amounts: Option<Vec<i32>>,
}
pub struct Menu {
    pub kind: &'static str,
    pub bottom: usize,
    pub tap_limit: Option<usize>,
    pub message: String,
    pub choices: Vec<Choice>,
}
impl Menu {
    fn push(&mut self, key: impl Into<String>, label: impl Into<String>, answer: Answer) {
        self.choices.push(Choice {
            key: key.into(),
            label: label.into(),
            answer,
        });
    }
    fn card_choices(&mut self, g: &Game, options: &[ObjectId], sel: &Selection, max: usize) {
        let group = search_groups::SearchGroup::current(g);
        for &id in options {
            let chosen = sel.cards.contains(&id);
            // Already selected objects remain available for undo, including
            // when the chosen name or mana value excludes another copy.
            if chosen || (sel.cards.len() < max
                && group.as_ref().is_none_or(|rule| rule.can_add(g, &sel.cards, id))) {
                self.push(
                    format!("card:{}", id.0 + 1),
                    object_name(g, id),
                    Answer::Toggle(id),
                );
            }
        }
    }
}
pub const HIGH_NOON: &str = "{4}{R}，牺牲此结界：它对任意一个目标造成5点伤害。";

fn pair_spell(p: &Printing) -> bool {
    matches!(p.name,"Pounce"|"Cracked Earth Technique"|"Skyshroud Ambush") || p.chain.is_some_and(|c| matches!(c.event,"target_spell"|"limited_window") && matches!(c.target, "Fight" | "OptionalFight" | "Bite"))
}

// Keep the engine's two target groups intact, including an explicitly empty
// second group for Bridgeworks Battle. Nothing is submitted on the first click.
fn aim_pair(g: &Game, player: PlayerId, card: ObjectId, first: Option<ObjectId>, m: &mut Menu) -> Result<(), String> {
    let p = printing(&g.obj(card).card.name);
    let effect = if p.name=="Skyshroud Ambush" { "Fight" } else { p.chain.ok_or("缺少双目标咒语信息")?.target };
    m.kind = "InputSelectTargets";
    m.message = match (first, effect) {
        (None, _) if p.name=="Cracked Earth Technique" => "御土 3 · 选择第一个由你操控的地。",
        (Some(_), _) if p.name=="Cracked Earth Technique" => "御土 3 · 选择第二个由你操控的地，可以与第一个相同。",
        (None, _) => "选择一个由你操控的生物。",
        (_, "OptionalFight") => "选择一个不由你操控的生物与之互斗，或跳过互斗。",
        (_, "Bite") => "选择一个不由你操控的生物或鹏洛客。",
        _ => "选择一个不由你操控的生物与之互斗。",
    }.into();
    for action in g.legal_actions_of_card(player, card) {
        let Action::Cast { choices, .. } = &action else {continue};
        let [left, right] = choices.targets.as_slice() else {return Err("双目标咒语缺少目标组".into())};
        let [Target::Object(own)] = left.as_slice() else {return Err("缺少己方生物目标".into())};
        let (key, label, answer) = if let Some(chosen) = first {
            if chosen != *own {continue;}
            let (key, label) = match right.as_slice() {
                [] if effect == "OptionalFight" => ("ok".into(), "跳过互斗".into()),
                [target] => target_option(g, player, *target)?,
                _ => return Err("无效的第二目标".into()),
            };
            (key, label, Answer::Submit(action))
        } else {
            let (key, label) = target_option(g, player, Target::Object(*own))?;
            (key, label, Answer::AimSecond(card, *own))
        };
        if !m.choices.iter().any(|c| c.key == key) {
            m.push(key, label, answer);
        }
    }
    m.push("cancel","取消",Answer::HandMenu(None));
    Ok(())
}

fn pair_score(g:&Game, action:&Action, effect:&str) -> i32 {
    let Action::Cast{choices,..}=action else {return 0};
    let [first,second]=choices.targets.as_slice() else {return 0};
    let [Target::Object(ours)]=first.as_slice() else {return 0};
    let Some(Target::Object(theirs))=second.first() else {return 0};
    let unit=g.card_view(*ours);
    let enemy=g.card_view(*theirs);
    let bonus=if effect=="OptionalFight"{2}else{0};
    let power=unit.power.unwrap_or_default()+bonus;
    let lethal=power >= enemy.toughness.unwrap_or_else(||loyalty(g,*theirs))-g.obj(*theirs).damage;
    let survives=effect=="Bite" || unit.toughness.unwrap_or_default()+bonus-g.obj(*ours).damage>enemy.power.unwrap_or_default();
    if power<=0 || !lethal {0} else if survives {10+enemy.power.unwrap_or_default().max(0)} else {2}
}

fn single_target(action: &Action) -> Option<Target> {
    let choices = match action {
        Action::Cast { choices, .. } | Action::Activate { choices, .. } => choices,
        _ => return None,
    };
    let mut targets = choices.targets.iter().flatten();
    let first = *targets.next()?;
    targets.next().is_none().then_some(first)
}

fn target_option(g: &Game, player: PlayerId, target: Target) -> Result<(String, String), String> {
    Ok(match target {
        Target::Player(p) => (
            format!("player:{}", p.0 + 1),
            if p == player { "你".into() } else if g.players.len() == 2 { "对手".into() }
            else { format!("席位 {}", p.0 + 1) },
        ),
        Target::Object(id) => {
            let area = if g.stack_index_of(id).is_some() {
                "stack"
            } else if g.battlefield.contains(&id) || matches!(g.obj(id).zone,Zone::Graveyard|Zone::Exile) || g.virtual_ante().contains(&id) || modes_live::active(g,id) {
                "card"
            } else {
                return Err("目标不在战场或堆叠中".into());
            };
            (
                format!("{area}:{}", id.0 + 1),
                object_name(g, id).to_string(),
            )
        }
    })
}

pub const BATTLE_CRY:&str="战嚎：每个其他攻击生物得+1/+0直到回合结束。";
fn squad(g:&Game,id:ObjectId)->bool{
    let p = printing(&g.obj(id).card.name);
    p.chain.is_some_and(|c|matches!(c.target,"Squad"|"GraveSquad"|"MiracleSquad"))
        || p.name == "Gary Clone" || expedition::squad(g,id)
}

pub fn replicate(g: &Game, id: ObjectId) -> bool {
    let obj = g.obj(id);
    matches!(obj.card.name.as_str(), "Shattering Spree" | "Changing Loyalty" | "Gigadrowse" | "Pyromatics" | "Train of Thought" | "Vacuumelt")
        // A copied ability can point at a stack object with a token's card
        // definition but no token flag or registered deck printing.
        || obj.card.source.as_deref()
            .or_else(|| if obj.token { None } else { try_printing(&obj.card.name).map(|p| p.script) })
            .is_some_and(|script| script.lines().any(|line| line == "K:Replicate:1"))
}

pub fn variable_cost(g: &Game, id: ObjectId) -> bool {
    if split_bridge::split(g,id) {
        return split_bridge::has_x(g,id,split_bridge::current(g,id));
    }
    printing(&g.obj(id).card.name)
        .script
        .lines().nth(1).and_then(|line|line.strip_prefix("ManaCost:"))
        .is_some_and(|cost|cost.split_whitespace().next()==Some("X"))
}

// The admitted spells have one X, no additional costs, and target eligibility
// independent of X. SA's glance and even its wide enumeration sample X values.
// Recheck the cast itself so the numeric dock contains every affordable value.
fn spell_range(g: &Game, card: ObjectId) -> Option<mtgb_sa::Chain> {
    let name = g.obj(card).card.name.as_str();
    let i = CARDS.binary_search_by_key(&name, |p| p.name).ok()?;
    CARDS[i].chain.and_then(|mut c| {
        if c.event=="range_spell" {return Some(c);}
        if c.event!="pairs167" || c.target!="spell" {return None;}
        c.ops = match c.ops[0] {
            ("return",_,_) => &[("Range",0,2),("Recover",0,0)],
            ("exile",3,_) => &[("Range",0,3),("Exile",0,0)],
            ("bounce",2,_) if name=="Essence Fracture" => &[("Range",2,2),("Remove",0,0)],
            ("exile"|"bounce",2,_) => &[("Range",0,2),("Remove",0,0)],
            ("convoke",2,1) => &[("Range",1,2),("Pump",2,1)],
            ("convoke",2,0) => &[("Range",0,2),("Pump",2,0)],
            _=>return None,
        };
        Some(c)
    })
}

// The controller gets exactly one chance to cast the transformed card as the
// defeat trigger resolves. It is not ordinary priority in the exile tray.
pub(crate) fn defeated_siege(g: &Game) -> Option<ObjectId> {
    let w = g.cast_window()?;
    let obj = g.obj(w.card);
    (w.face == Some(0) && obj.zone == Zone::Exile && obj.card.types.has_subtype("Siege"))
        .then_some(w.card)
}

fn siege_cast(g: &Game, player: PlayerId, id: ObjectId) -> Option<Action> {
    g.legal_actions_of_card(player, id).into_iter().find(|a| {
        matches!(a, Action::Cast { card, choices } if *card == id && choices.face == Some(0))
    })
}

// The creature choice is made on resolution, after creating the copy.
// Only the player who draws and the opponent's permanent are targets.
fn maelstrom_targets(g: &Game, player: PlayerId, action: &Action, picked: &[Target],
                     m: &mut Menu) -> Result<(), String> {
    let Action::Cast { card, choices } = action else { return Err("缺少背面咒语".into()) };
    if choices.targets.len() != 2 || !matches!(picked, [] | [Target::Player(_)]) {
        return Err("背面咒语的目标组不正确".into());
    }
    m.kind = "InputSelectTargets";
    m.message = if picked.is_empty() {
        "选择抓两张牌的目标牌手。"
    } else {
        "选择要消灭的、由对手操控的目标永久物。"
    }.into();
    let mut offer = |target: Target, targets: Vec<Vec<Target>>, last: bool| -> Result<(), String> {
        let mut cast = choices.clone();
        cast.targets = targets;
        let a = Action::Cast { card: *card, choices: cast };
        if g.check_action(player, &a).is_ok() {
            let (key, label) = target_option(g, player, target)?;
            m.push(key, label, if last { Answer::Submit(a) } else { Answer::PickNewTarget(target) });
        }
        Ok(())
    };
    if let [draw] = picked {
        for &id in &g.battlefield {
            if g.obj(id).controller != player {
                let target = Target::Object(id);
                offer(target, vec![vec![*draw], vec![target]], true)?;
            }
        }
    } else {
        for seat in &g.players {
            let target = Target::Player(seat.id);
            let mut groups = choices.targets.clone();
            groups[0] = vec![target];
            offer(target, groups, false)?;
        }
    }
    m.push("cancel", "取消", Answer::HandMenu(None));
    Ok(())
}

fn fixed_multi_target(g:&Game, card:ObjectId)->bool {
    if batch_target_group(g,card) && !variable_cost(g,card) {return true}
    spell_range(g, card).is_some() ||
    matches!(g.obj(card).card.name.as_str(),
        "Predictive Preparations"|"Winterthorn Blessing"|"Nightbird's Clutches"|
        "Feeling of Dread"|"Travel Preparations"|"Abandon the Post"|"Temporal Tribulation"|"Frost Breath"|"Decision Paralysis"|"Downpour"|"Flames of the Firebrand"|"Arc Lightning")
}

pub fn reveals_hand(g:&Game, id:ObjectId)->bool {
    let obj=g.obj(id);
    // Copies of hand-disruption spells have token identities. Only recognize
    // the copy that is actually resolving a reveal-and-discard decision.
    let resolving_copy = obj.token && g.resolving.as_ref()
        .is_some_and(|r| r.item.source == id && r.item.is_spell())
        && !g.pending_revealed().is_empty();
    (!obj.token || resolving_copy) && (matches!(obj.card.name.as_str(),"Pelakka Predation"|"Ingenious Thief") ||
        CARDS.binary_search_by_key(&obj.card.name.as_str(),|p|p.name)
            .is_ok_and(|i| CARDS[i].chain.is_some_and(|c|matches!(c.target,"HandPick"|"SpyReveal"|"HandExile"|"Specter"))))
}

fn clan_target(g:&Game, card:ObjectId)->Option<usize>{
    if !g.clan_board(card){return None;}
    match g.clan_side(g.obj(card).owner){Some(0|4)=>Some(3), Some(2)=>Some(4), _=>None}
}
pub(crate) fn loyalty_damage_limit(g: &Game, action: &Action) -> Option<usize> {
    let Action::Activate { source, index, .. } = action else { return None };
    match (g.obj(*source).card.name.as_str(), *index) {
        ("Jeska, Thrice Reborn", 1) => Some(3),
        ("Chandra, Hope's Beacon", 2) => Some(2),
        _ => None,
    }
}

pub fn activation_range(g:&Game, card:ObjectId)->bool {
    if g.pizza_card(card){return true;}
    if g.clan_board(card){return clan_target(g,card).is_some();}
    if g.frontier_board(card) {return true;}
    matches!(g.obj(card).card.name.as_str(),"Cauldron of Souls"|"Conjurer's Bauble"|"Mogg Mob"|"A-Bretagard Stronghold")
}

fn aim_activation(g:&Game, player:PlayerId, card:ObjectId, sel:&Selection, m:&mut Menu)->Result<(),String>{
    let action=g.legal_actions_of_card(player,card).into_iter()
        .find(|a|matches!(a,Action::Activate{index,..} if (!g.pizza_card(card)||single_target(a).is_some()) && (!g.frontier_board(card)||*index==4) && (!g.clan_board(card)||Some(*index)==clan_target(g,card)))).ok_or("没有可用的启动式异能")?;
    let with=|targets:Vec<Target>| {
        let mut candidate=action.clone();
        if let Action::Activate{choices,..}=&mut candidate {choices.targets=vec![targets];}
        candidate
    };
    m.kind="InputSelectTargets";
    m.message=match g.obj(card).card.name.as_str(){
        "神秘披萨"=>"选择一个由你操控的生物佩带神秘披萨。",
        "鞑契龙暴"=>match g.clan_side(player){
            Some(0)=>"选择一个目标生物，力量与防御力加倍并获得践踏。",
            Some(4)=>"选择一至三个己方生物。选两个时，第一个得两个指示物，第二个得一个。",
            _=>"可选择自己坟墓场中一张生物牌，放逐并派出其龙复制品。",
        },
        "光雷驿悬赏"=>"抢劫酒馆：选择至多等同于酒馆赏金数量的目标永久物，将其重置。",
        "Cauldron of Souls"=>"选择任意数量的目标生物。",
        "A-Bretagard Stronghold"=>"选择一个或两个由你操控的目标生物，分配两个+1/+1指示物。",
        "Conjurer's Bauble"=>"选择至多一张你坟墓场中的目标牌。",
        _=>"选择一至三个不同目标，再分配共3点伤害。",
    }.into();
    let pool=if clan_target(g,card)==Some(4) || g.obj(card).card.name=="Conjurer's Bauble" {&g.player(player).graveyard}else{&g.battlefield};
    for t in g.players.iter().map(|p| Target::Player(p.id)).chain(pool.iter().copied().map(Target::Object)){
        let mut next=sel.new_targets.clone();
        next.push(t);
        if sel.new_targets.contains(&t) || g.check_action(player,&with(next)).is_ok(){
            let (key,label)=target_option(g,player,t)?;
            m.push(key,label,Answer::PickNewTarget(t));
        }
    }
    let final_action=with(sel.new_targets.clone());
    if g.check_action(player,&final_action).is_ok(){
        m.push("ok",format!("确认目标（{}）",sel.new_targets.len()),Answer::Submit(final_action));
    }
    m.push("cancel","取消",Answer::HandMenu(None));
    Ok(())
}

fn variable_targets(g:&Game, card:ObjectId)->bool {
    fixed_multi_target(g,card) || matches!(g.obj(card).card.name.as_str(),"Agadeem's Awakening"|"Shatterskull Smashing"|"Jaya's Immolating Inferno")
}

fn batch_target_group(g:&Game, card:ObjectId)->bool {
    matches!(g.obj(card).card.name.as_str(),
        "A-Incriminate"|"A-Split the Spoils"|"Victimize"|"Visions of Duplicity"|"Aphetto Dredging"|"Brought Back"|"Footbottom Feast"|"Gravepurge"|"Reinforcements"|"Scheming Symmetry"|"Defend the Celestus"|"Decompose"|"Elven Rite"|
        "Ignite Disorder"|"Misinformation"|"Plow Under"|"Press the Advantage"|"Protection Magic"|
        "Splendid Agony"|"Aerial Volley"|"Allied Assault"|"Boulderfall"|"Cauldron Haze"|
        "Deft Dismissal"|"Fire at Will"|"Peace and Quiet"|"Rebuking Ceremony"|"Roil's Retribution"|
        "Macabre Waltz"|"Reckless Spite"|"Biogenic Upgrade"|"Tandem Tactics"|"Urborg Uprising"|
        "Wicked Pact"|"Wrap in Flames"|"Repel the Darkness"|"Restock"|"Expose Evil"|
        "Second Breakfast"|"Involuntary Cooldown"|"Leo's Guidance"|"Mourner's Surprise"|
        "Mutant Chain Reaction"|"Proctor's Gaze"|"Pull from the Grave"|"Rat Out"|"Sea God's Revenge"|
        "Serene Remembrance"|"Spider Food"|"Stress Dream"|"Shoulder to Shoulder"|"Jaya's Immolating Inferno")
}

// Test each selected prefix against the rules, including the existence of a
// distinct legal partner for spells that require exactly two targets.
fn choose_group(g:&Game, player:PlayerId, action:&Action, sel:&Selection, m:&mut Menu)->Result<(),String>{
    let Action::Cast{card,choices}=action else{return Err("缺少来源".into())};
    let p=printing(&g.obj(*card).card.name);
    let pair=p.script.contains("TargetMin$ 2");
    let mut pool=Vec::new();
    if p.script.contains("TgtZone$ Graveyard"){
        for seat in &g.players {pool.extend(seat.graveyard.iter().copied().map(Target::Object));}
    }else{
        pool.extend(g.players.iter().map(|v|Target::Player(v.id)));
        pool.extend(g.battlefield.iter().copied().map(Target::Object));
    }
    let cast=|extra:&[Target]|{
        let mut c=choices.clone();
        c.targets=vec![sel.new_targets.iter().chain(extra).copied().collect()];
        Action::Cast{card:*card,choices:c}
    };
    m.kind="InputSelectTargets";
    m.message=p.self_trigger.into();
    for &target in &pool {
        if sel.new_targets.contains(&target){continue}
        let legal=if pair && sel.new_targets.is_empty(){
            pool.iter().any(|&t|t!=target && g.check_action(player,&cast(&[target,t])).is_ok())
        }else{g.check_action(player,&cast(&[target])).is_ok()};
        if legal{
            let (key,label)=target_option(g,player,target)?;
            m.push(key,label,Answer::PickNewTarget(target));
        }
    }
    let a=cast(&[]);
    if g.check_action(player,&a).is_ok(){
        m.push("ok",format!("确认目标（{}）",sel.new_targets.len()),Answer::Submit(a));
    }
    m.push("cancel","取消",Answer::HandMenu(None));
    Ok(())
}

// Validate each target extension since SA samples X values and target combinations.
fn select_variable_targets(g:&Game, player:PlayerId, action:&Action, sel:&Selection, m:&mut Menu)->Result<(),String>{
    let Action::Cast{card,choices}=action else{return Err("缺少咒语".into())};
    if batch_target_group(g,*card){return choose_group(g,player,action,sel,m)}
    let range = spell_range(g, *card);
    let grave = range.is_some_and(|c| c.ops[1].0 == "Recover") || g.obj(*card).card.name=="Agadeem's Awakening";
    let pool=if grave {&g.player(player).graveyard}else{&g.battlefield};
    if matches!(g.obj(*card).card.name.as_str(), "Flames of the Firebrand" | "Arc Lightning") {
        let cast=|targets:Vec<Target>|{
            let mut c=choices.clone();
            c.targets=vec![targets];
            Action::Cast{card:*card,choices:c}
        };
        m.kind="InputSelectTargets";
        m.message="选择一至三个不同目标，再分配共3点伤害。".into();
        if sel.new_targets.len()<3 {
            for target in g.players.iter().map(|p|Target::Player(p.id))
                .chain(g.battlefield.iter().copied().map(Target::Object)) {
                if sel.new_targets.contains(&target) { continue; }
                let mut targets=sel.new_targets.clone();
                targets.push(target);
                if g.check_action(player,&cast(targets)).is_ok() {
                    let (id,label)=target_option(g,player,target)?;
                    m.push(id,label,Answer::PickNewTarget(target));
                }
            }
        }
        let a=cast(sel.new_targets.clone());
        if !sel.new_targets.is_empty() && g.check_action(player,&a).is_ok(){
            m.push("ok",format!("确认目标（{}）",sel.new_targets.len()),Answer::Submit(a));
        }
        m.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    let max=if let Some(c) = range { c.ops[0].2 as usize } else if g.obj(*card).card.name=="Downpour" {3} else if fixed_multi_target(g,*card) {2} else if grave {pool.len().min(choices.x as usize+1)}else{2.min(choices.x as usize)};
    let winter=g.obj(*card).card.name=="Winterthorn Blessing";
    let mandatory_pair = range.is_some_and(|c| c.ops[0].1 == 2) || g.obj(*card).card.name=="Temporal Tribulation";
    let cast=|extra:&[ObjectId]| {
        let mut c=choices.clone();
        c.targets=vec![vec![];if winter {2} else {1}];
        for &id in sel.cards.iter().chain(extra) {
            let group=usize::from(winter && g.obj(id).controller!=player);
            c.targets[group].push(Target::Object(id));
        }
        Action::Cast{card:*card,choices:c}
    };
    // With two mandatory targets a legal first choice must have a legal partner.
    let valid:Vec<_>=pool.iter().copied().filter(|&id|sel.cards.contains(&id)
        || (sel.cards.len()<max && if mandatory_pair && sel.cards.is_empty() {
            pool.iter().any(|&other|other!=id && g.check_action(player,&cast(&[id,other])).is_ok())
        } else {g.check_action(player,&cast(&[id])).is_ok()})).collect();
    m.kind="InputSelectCardsFromList";
    m.message=if fixed_multi_target(g,*card) {printing(&g.obj(*card).card.name).self_trigger.into()} else if grave {format!("选择法术力值各不相同且不大于 {} 的生物牌。",choices.x)}
        else {format!("选择至多 {max} 个目标生物或鹏洛客（X = {}）。",choices.x)};
    m.tap_limit=Some(max);
    m.card_choices(g,&valid,sel,max);
    if g.check_action(player,&cast(&[])).is_ok(){
        m.push("ok","确认目标",Answer::Submit(cast(&[])));
    }
    m.push("cancel","取消",Answer::HandMenu(None));
    Ok(())
}

fn choose_amount(
    g: &Game,
    player: PlayerId,
    template: &Action,
    m: &mut Menu,
) -> Result<(), String> {
    if let Action::Activate {source,index,..}=template {
        let p=printing(&g.obj(*source).card.name);
        let kind=p.chain.ok_or("缺少异能费用")?.target;
        m.kind="dialog";
        m.message=format!("{} · {}",p.zh,p.chain.unwrap().cost);
        // AI enumeration samples payments. Rebuild the human choices using
        // the entire legal pool, including X above that sample.
        for x in u32::from(kind=="spend_weft").. {
            let mut action=Action::Activate{source:*source,index:*index,choices:Default::default()};
            if let Action::Activate{choices,..}=&mut action {choices.x=x;}
            let select=kind!="spend_basket" && x!=0;
            if select {
                let (pool,n)=g.cost_pick_pool(player,&action,0).ok_or("缺少可选费用")?;
                if pool.len()<n {break;}
                if let Action::Activate{choices,..}=&mut action {choices.cost_picks=vec![pool[..n].to_vec()];}
            }
            if g.check_action(player,&action).is_err(){break;}
            let label=match kind {
                "spend_weft"=>format!("放逐 {x} 张 · 派出 {0}/{0}",2*x),
                "spend_evangel"=>format!("另牺牲 {x} 个 · 派出 {} 个",1+x),
                _=>format!("X = {x}"),
            };
            m.push(format!("choice:{x}"),label,if select {Answer::Pay(action)}else{Answer::Submit(action)});
        }
        if m.choices.is_empty(){return Err("没有可支付的费用".into())}
        m.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    let Action::Cast { card, choices } = template else {
        return Err("缺少 X 费用咒语".into());
    };
    m.kind = "dialog";
    let copies = replicate(g, *card);
    let name = printing(&g.obj(*card).card.name).zh;
    // X must match an eligible target. The legal values need not be contiguous.
    if matches!(g.obj(*card).card.name.as_str(),"Detonate"|"Stolen by the Fae"|"Disembowel") {
        m.message=format!("{name}：选择与目标法术力值相等的 X");
        let mut legal=std::collections::BTreeMap::new();
        for &id in &g.battlefield {
            let mut c=choices.clone();
            c.x=g.mana_value_of(id);
            c.targets=vec![vec![Target::Object(id)]];
            let x=c.x;
            let action=Action::Cast{card:*card,choices:c};
            if g.check_action(player,&action).is_ok(){legal.insert(x,action);}
        }
        for (x,action) in legal{m.push(format!("choice:{x}"),x.to_string(),Answer::AimAmount(action));}
        m.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    let exile_x = g.obj(*card).card.name == "Skeletal Scrying";
    let sacrifice_x = matches!(g.obj(*card).card.name.as_str(), "Corpse Cobble" | "Midlife Upgrade")
        || (g.obj(*card).card.name == "Firecat Blitz" && choices.flashback);
    if squad(g,*card) {
        let chain=printing(&g.obj(*card).card.name).chain.filter(|c|matches!(c.target,"Squad"|"GraveSquad"|"MiracleSquad"));
        let grave=chain.is_some_and(|c|c.target=="GraveSquad");
        let cost = if g.obj(*card).card.name == "Gary Clone" { "2" } else { chain.map_or("2", |c| c.cost) };
        let price=if grave {"从你的坟墓场放逐四张牌".to_string()} else {format!("支付{}",cost_symbols(cost))};
        m.message=format!("{name}：选择小队次数，每次{price}。");
        for times in 0..=999u32 {
            let mut c=choices.clone();
            c.times=times;
            c.cost_picks.clear();
            if grave && times>0 {
                let n=4*times as usize;
                let yard=&g.player(player).graveyard;
                if yard.len()<n{break}
                c.cost_picks=vec![yard[..n].to_vec()];
            }
            let action=Action::Cast{card:*card,choices:c};
            if g.check_action(player,&action).is_err(){break}
            let answer=if grave && times>0 {Answer::Pay(action)}else{Answer::Submit(action)};
            m.push(format!("choice:{times}"), times.to_string(),answer);
        }
        if m.choices.is_empty(){return Err("无法支付小队费用".into())}
        m.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    m.message = if exile_x {format!("{name}：选择 X，从你的坟墓场放逐 X 张牌")} else if sacrifice_x {
        let kind = match g.obj(*card).card.name.as_str() { "Corpse Cobble"=>"生物", "Midlife Upgrade"=>"机巧", _=>"山脉" };
        format!("{name}：选择牺牲的{kind}数量")
    } else if g.obj(*card).card.name=="Shattering Spree" {
        format!("{name}：选择复制次数（每次支付{{R}}）")
    } else if g.obj(*card).card.name=="Changing Loyalty" {
        format!("{name}：选择复制次数（每次支付{{2}}）")
    } else if g.obj(*card).card.name=="Gigadrowse" {
        format!("{name}：选择复制次数（每次支付{{U}}）")
    } else if g.obj(*card).card.name=="Pyromatics" {
        format!("{name}：选择复制次数（每次支付{{1}}{{R}}）")
    } else if g.obj(*card).card.name=="Vacuumelt" {
        format!("{name}：选择复制次数（每次支付{{2}}{{U}}）")
    } else if g.obj(*card).card.name=="Train of Thought" {
        format!("{name}：选择复制次数（每次支付{{1}}{{U}}）")
    } else if copies {
        format!("{name}：选择复制次数（每次支付1点法术力）")
    } else {
        format!("{name}：选择 X 的值")
    };
    let target_lower_bound = matches!(g.obj(*card).card.name.as_str(),"Dominate"|"Killing Glare"|"Molder"|"Gang Up");
    let min_x = u32::from(matches!(g.obj(*card).card.name.as_str(),"Salvaged Imitations" | "Ornate Imitations"));
    let max_x = if g.obj(*card).card.name=="Devastating Dreams" {g.player(player).hand.len().saturating_sub(1) as u32} else {999};
    for x in min_x..=max_x {
        let mut c = choices.clone();
        if variable_targets(g,*card) {c.targets=vec![vec![]];}
        if copies {
            c.times = x;
        } else {
            c.x = x;
        }
        if sacrifice_x || exile_x {
            c.sacrifice.clear();
            c.cost_picks.clear();
        }
        let mut action = Action::Cast {
            card: *card,
            choices: c,
        };
        if (sacrifice_x || exile_x) && x > 0 {
            let Some((mut pool,n)) = g.cost_pick_pool(player,&action,0) else { break; };
            if pool.len() < n || n != x as usize { break; }
            // Use already tapped lands first when checking affordability.
            // Confirm uses the actual selection instead of this witness.
            pool.sort_by_key(|&id| !g.obj(id).tapped);
            if let Action::Cast { choices, .. } = &mut action {
                choices.cost_picks = vec![pool[..n].to_vec()];
            }
        }
        if target_lower_bound {
            // X can have a lower bound imposed by the cheapest legal creature.
            let mut valid=false;
            for &id in &g.battlefield {
                if let Action::Cast{choices,..}=&mut action {
                    choices.targets=vec![vec![Target::Object(id)]];
                }
                if g.check_action(player,&action).is_ok() {valid=true;break;}
            }
            if !valid && g.obj(*card).card.name=="Molder" {
                if g.battlefield.iter().any(|&id|g.obj(id).def.mana_cost.mana_value()>x) {continue}
                break;
            }
            if !valid && m.choices.is_empty() && x<choices.x {continue}
            if !valid {break}
        }
        if g.check_action(player, &action).is_err() {
            break;
        }
        let answer = if (sacrifice_x || exile_x) && x > 0 {
            Answer::Pay(action)
        } else if variable_targets(g,*card) || single_target(template).is_some() {
            Answer::AimAmount(action)
        } else {
            Answer::Submit(action)
        };
        m.push(format!("choice:{x}"), x.to_string(), answer);
    }
    if m.choices.is_empty() {
        return Err("没有能支付的 X 值".into());
    }
    if copies && m.choices.len() == 1 && single_target(template).is_some() {
        m.choices.clear();
        return aim_amount(g, player, template, m);
    }
    m.push("cancel", "取消", Answer::HandMenu(None));
    Ok(())
}

fn aim_amount(g: &Game, player: PlayerId, template: &Action, m: &mut Menu) -> Result<(), String> {
    let Action::Cast { card, choices } = template else {
        return Err("缺少 X 费用来源".into());
    };
    m.kind = "InputSelectTargets";
    let copies = replicate(g, *card);
    let candidates: Vec<_> = if g.obj(*card).card.name=="Shattering Spree" {
        m.message=format!("选择目标神器（复制 {} 次）",choices.times);
        g.battlefield.iter().copied().map(Target::Object).collect()
    } else if matches!(g.obj(*card).card.name.as_str(),"Changing Loyalty"|"Vacuumelt") {
        m.message=format!("选择目标生物（复制 {} 次）", choices.times);
        g.battlefield.iter().copied().map(Target::Object).collect()
    } else if g.obj(*card).card.name=="Gigadrowse" {
        m.message=format!("选择目标永久物（复制 {} 次）", choices.times);
        g.battlefield.iter().copied().map(Target::Object).collect()
    } else if g.obj(*card).card.name=="Pyromatics" {
        m.message=format!("选择任意一个目标（复制 {} 次）", choices.times);
        g.battlefield.iter().copied().map(Target::Object)
            .chain(g.alive().into_iter().map(Target::Player)).collect()
    } else if copies {
        m.message = format!(
            "选择要反击的触发式异能或无色咒语（复制 {} 次）",
            choices.times
        );
        (0..g.stack.len())
            .rev()
            .filter_map(|i| g.stack_item_object(i))
            .map(Target::Object)
            .collect()
    } else {
        m.message = if g.obj(*card).card.name == "Dismember" {
            "选择目标生物。它得-5/-5直到回合结束。".into()
        } else {
            format!("选择目标（X = {}）", choices.x)
        };
        g.battlefield
            .iter()
            .copied()
            .map(Target::Object)
            .chain(g.alive().into_iter().map(Target::Player))
            .collect()
    };
    for target in candidates {
        let mut c = choices.clone();
        c.targets[0][0] = target;
        let action = Action::Cast {
            card: *card,
            choices: c,
        };
        if g.check_action(player, &action).is_ok() {
            let (key, text) = target_option(g, player, target)?;
            m.push(key, text, Answer::Submit(action));
        }
    }
    m.push("cancel", "取消", Answer::HandMenu(None));
    Ok(())
}

pub fn energy_confirmation(g: &Game) -> bool {
    matches!(g.pending(),Decision::PickOptions{source:Some(id), purpose:Purpose::PayCost,
        min:1,max:1,options,..} if g.obj(id).card.name=="Wrath of the Skies" && options==[Opt::Yes,Opt::No])
}

fn frontier(p:&Printing)->bool {
    p.chain.is_some_and(|c| c.target.starts_with("Frontier"))
}
fn frontier_card(g:&Game,id:ObjectId)->bool {
    !g.obj(id).token && CARDS.binary_search_by_key(&g.obj(id).card.name.as_str(),|p|p.name)
        .is_ok_and(|i|frontier(&CARDS[i]))
}

fn chain_pick_cost(p: &Printing) -> Option<&'static str> {
    if p.chain.is_some_and(|c| c.event == "play_entry") {
        match p.name {
            "Mind Slash" => return Some("牺牲一个生物"),
            "Clickslither" => return Some("牺牲一个鬼怪"),
            "Oona's Prowler" | "Pulsating Illusion" | "Songbird, Sonic Screamer"
            | "Iron-Shield Elf" => return Some("弃一张牌"),
            _ => {}
        }
    }
    if matches!(p.name, "Dream Trawler" | "Prognostic Sphinx") {
        return Some("弃一张牌");
    }
    if let Some(c) = p.chain.filter(|c| c.event=="token_event" && (c.target.starts_with("payment_") || matches!(c.target,"unit_elves"|"unit_harrier"|"spend_spark"|"spend_weft"|"spend_evangel"))) {
        return Some(c.cost);
    }
    if let Some(c)=p.chain.filter(|c|matches!(c.target,"Clock"|"Apostle")){return Some(c.cost);}
    let c = p.chain.filter(|c| c.event == "target_activate" || matches!(c.target,"DiscardZombie"|"SacRegen"|"Gnaw"))?;
    let raw = p.script.split_once(" | Cost$ ")?.1.split(" | ").next()?;
    // Random discards are paid by the engine and have no user-selectable pool.
    let choose_discard = raw.split("Discard<").skip(1)
        .any(|part| part.split('/').nth(1).is_some_and(|kind| !kind.starts_with("Random")));
    (choose_discard || raw.contains("tapXType<") ||
        raw.contains("Sac<") && !raw.contains("Sac<1/CARDNAME")).then_some(c.cost)
}

fn component_cost(p: &Printing) -> Option<&'static str> {
    let chain = p.chain.filter(|c| c.event == "scenarios171")?;
    chain.trigger_texts.iter().find(|(key, _)| *key == "AdditionalCost").map(|v| v.1)
}

fn cast_answer(g: &Game, action: Action, aimed: bool) -> Answer {
    if let Action::Activate { source, .. } = &action {
        if !g.obj(*source).token
            && {
                let p = printing(&g.obj(*source).card.name);
                if frontier(p) {
                    g.cost_pick_pool(g.pending().player().unwrap(),&action,0).is_some()
                } else { p.activation.is_some_and(|s| s.choose_sacrifice) || chain_pick_cost(p).is_some()
                    || (p.chain.is_some_and(|c|c.target=="Specialize") && !aimed && specialized(&g.obj(*source).card.name).is_none())
                    || (g.card_view(*source).face_down && p.chain.is_some_and(|c|c.target=="Morph" && (c.cost.starts_with("Discard")||c.cost.starts_with("Return"))))
                    || (g.obj(*source).zone == Zone::Battlefield && p.chain.is_some_and(|c|
                        c.target=="Crew" || c.event=="play_entry" && g.crew_need(*source).is_some()
                        && matches!(&action, Action::Activate { choices, .. } if !choices.tap.is_empty()))) }
            }
        {
            return Answer::Pay(action);
        }
    }
    if let Action::Cast { card, choices } = &action {
        use mtg_engine::decision::AltCast;
        let grave_permit = g.obj(*card).zone == Zone::Graveyard
            && matches!(choices.alt, Some(AltCast::Permitted | AltCast::PermitCost));
        if g.obj(*card).card.name=="Press into Service" {return Answer::Aim(*card,false)}
        if fixed_multi_target(g,*card) { return Answer::AimAmount(action); }
        if variable_targets(g,*card){return Answer::ChooseAmount(action);}
        // A cast from the graveyard (e.g. flashback) bypasses hand routing.
        // Never submit the first enumerated assignment as the player's choice.
        if !aimed && !g.obj(*card).token {
            let p = printing(&g.obj(*card).card.name);
            let grouped = choices.targets.len() > 1
                || choices.targets.first().is_some_and(|slot| slot.len() != 1 || p.script.contains("TargetMax$"));
            // A window can already specify a different face. In particular
            // an X on the front of a defeated Siege is not a choice on its
            // free back face. Explicit target groups still need the picker.
            let front_choice = choices.face.is_none() && g.obj(*card).zone != Zone::Hand
                && cast_path::handles(p);
            // A granted cast need not have a printed graveyard ability.
            // Keep its permission through targeting instead of aiming an activation.
            if (grave_permit && !choices.targets.is_empty())
                || (!pair_spell(p) && (grouped || front_choice)) {
                return Answer::CastPath(cast_path::Path::for_cast(g,*card,choices));
            }
        }
        if grave_permit && g.cost_pick_pool(g.pending().player().unwrap(), &action, 0).is_some() {
            return Answer::Pay(action);
        }
        let alt = choices.alt.is_some();
        if !aimed && (!g.obj(*card).token && pair_spell(printing(&g.obj(*card).card.name)) || single_target(&action).is_some()) {
            return Answer::Aim(*card, alt);
        }
        let p = printing(&g.obj(*card).card.name);
        if alt && g.obj(*card).zone == Zone::Graveyard
            && (g.ixalan_offer(*card) || recast_discard(p) || matches!(p.name, "Transporter Malfunction" | "Wild Ride" | "Energize")) {
            return Answer::Pay(action);
        }
        if alt && g.obj(*card).zone==Zone::Graveyard && p.script.contains("\nK:Escape:") {
            // Enumeration includes one example of each cost. Prompt for the
            // actual objects, preserving earlier groups only on confirmation.
            let mut pending=action;
            if let Action::Cast { choices, .. }=&mut pending {
                choices.cost_picks.clear();
            }
            return Answer::Pay(pending);
        }
        // A printed flashback cost may have no bearing on the hand cast.
        // Ask SA about this particular cast, including any additional cost.
        if p.chain.is_some_and(|c| c.event == "flashback_spell") {
            return if g.cost_pick_pool(g.pending().player().unwrap(), &action, 0).is_some() {
                Answer::Pay(action)
            } else {
                Answer::Submit(action)
            };
        }
        // The enumerated action carries a sample payment, never the player's choice.
        if p.chain.is_some_and(|c|c.target=="spell201") &&
            g.cost_pick_pool(g.pending().player().unwrap(),&action,0).is_some() {
            return Answer::Pay(action);
        }
        if component_cost(p).is_some() {
            return Answer::Pay(action);
        }
        if (p.script.contains("\nK:Casualty:") || p.script.contains("\nK:Bargain\n")) && !choices.optional_costs.is_empty() {
            return Answer::Pay(action);
        }
        if matches!(p.name,"Gleeful Sabotage"|"Barkshell Blessing"|"Burn Trail"|"Disturbing Plot"|"Memory Sluice"|"Ghastly Discovery") && !choices.optional_costs.is_empty(){return Answer::Pay(action);}
        if (frontier(p) || matches!(p.name,"Altar of Bone"|"Blood for Bones"|"Lethal Sting"|"Tinker"|"Heartfire"|"Merciless Resolve") || p.chain.is_some_and(|c| c.event=="token_event" && c.target.starts_with("payment_")))
            && g.cost_pick_pool(g.pending().player().unwrap(),&action,0).is_some() {
            return Answer::Pay(action);
        }
        if p.chain.is_some_and(|c|c.event=="scenarios171") && p.script.contains("A:SP$ Destroy | Cost$ Sac<1/Creature>") { return Answer::Pay(action); }
        if p.name=="Wild Guess" || p.name=="Kazuul's Fury" || p.chain.is_some_and(|c|c.target=="Throw") { return Answer::Pay(action); }
        if alt && p.chain.is_some_and(|c|c.target=="WebSlinging"){ return Answer::Pay(action); }
        if p.chain.is_some_and(|c|c.event=="branches103" && (c.target=="Ritual" || c.target=="Kicker" && choices.kicked)){
            return Answer::Pay(action);
        }
        if tap_payment(p).is_some()
            && !g
                .cast_tap_to_pay_candidates(g.obj(*card).owner, *card, choices)
                .is_empty()
        {
            return Answer::Pay(action);
        }
        if p.script.contains("\nK:Delve\n") && !g.player(g.obj(*card).owner).graveyard.is_empty() {
            return Answer::Pay(action);
        }
        if !p.payment.is_empty() && (!p.alternate || alt)
            && (!p.alternate || g.cost_pick_pool(g.pending().player().unwrap(), &action, 0).is_some()) {
            return Answer::Pay(action);
        }
        // Legal-action enumeration includes one sample payment even for
        // spells catalogued by their effect (e.g. creating a Map). The
        // sample must not silently choose a permanent for the caster.
        if !choices.sacrifice.is_empty() || !choices.cost_picks.is_empty() {
            let player = g.pending().player().unwrap();
            if g.cost_pick_parts(player, &action).iter().any(|part|
                matches!(part, mtg_engine::card::CostPart::Sacrifice { .. }))
                && g.cost_pick_pool(player, &action, 0).is_some_and(|(_, n)| n > 0)
            {
                return Answer::Pay(action);
            }
        }
    }
    Answer::Submit(action)
}

pub fn delve_range(g: &Game, player: PlayerId, action: &Action) -> Option<(usize, usize)> {
    let Action::Cast { card, choices } = action else {
        return None;
    };
    if !printing(&g.obj(*card).card.name)
        .script
        .contains("\nK:Delve\n")
    {
        return None;
    }
    let pool = &g.player(player).graveyard;
    let max = pool
        .len()
        .min(g.cast_delve_room(player, *card, choices)? as usize);
    // Only generic mana can be paid with delve. Ask SA to account for floating mana,
    // colours and all available sources instead of counting untapped lands.
    let min = (0..=max).find(|&n| {
        let mut c = choices.clone();
        c.delve = Some(pool[..n].to_vec());
        g.check_action(
            player,
            &Action::Cast {
                card: *card,
                choices: c,
            },
        )
        .is_ok()
    })?;
    Some((min, max))
}

fn tap_payment(p: &Printing) -> Option<&'static str> {
    if p.script.contains("\nK:Convoke\n") {
        Some("召集")
    } else if p.script.contains("\nK:Improvise\n") {
        Some("拼造")
    } else {
        None
    }
}

// The Bloodbile Swarm also grants the Blood ability to nontoken creatures.
// Match the cost of this activation, never another printed ability on that card.
pub fn blood_draw(g:&Game,action:&Action)->bool {
    use mtg_engine::card::cost::CostPart;
    let Action::Activate{source,index,..}=action else{return false};
    if g.obj(*source).token && g.obj(*source).card.name=="Blood Token"{return true}
    if !g.battlefield.iter().any(|&id|g.obj(id).card.name=="The Bloodbile Swarm")
        || !g.characteristics(*source).types.has_subtype("Blood"){return false}
    g.activated_of(*source).get(*index).is_some_and(|ab|ab.cost.tap &&
        ab.cost.parts.iter().any(|p|matches!(p,CostPart::Discard{n:1,..})) &&
        ab.cost.parts.iter().any(|p|matches!(p,CostPart::SacSelf)))
}

fn choose_cost(
    g: &Game,
    player: PlayerId,
    action: &Action,
    sel: &Selection,
    m: &mut Menu,
) -> Result<(), String> {
    if split_bridge::sacrifice(g,action).is_some() {
        return split_bridge::cost(g,player,action,sel,m);
    }
    let card = match action {
        Action::Cast { card, .. } | Action::Activate { source: card, .. } => *card,
        _ => return Err("缺少支付来源".into()),
    };
    use mtg_engine::decision::AltCast;
    let grave_permit = g.obj(card).zone == Zone::Graveyard
        && matches!(action, Action::Cast { choices, .. }
            if matches!(choices.alt, Some(AltCast::Permitted | AltCast::PermitCost)));
    if let Action::Cast { card, choices } = action {
        if !grave_permit && g.obj(*card).zone == Zone::Graveyard && choices.alt.is_some()
            && matches!(g.obj(*card).card.name.as_str(), "Transporter Malfunction" | "Wild Ride" | "Energize") {
            // Keep the target while the caster chooses the permanent paying this cost.
            let harmonize = g.obj(*card).card.name == "Wild Ride";
            let pay = |ids: &[ObjectId]| {
                let mut paid = choices.clone();
                if harmonize {
                    paid.tap = ids.to_vec();
                } else {
                    paid.cost_picks = vec![ids.to_vec()];
                }
                Action::Cast { card: *card, choices: paid }
            };
            let pool: Vec<_> = g.battlefield.iter().copied().filter(|&id|
                g.obj(id).controller == player && g.check_action(player, &pay(&[id])).is_ok()
            ).collect();
            let optional = harmonize && g.check_action(player, &pay(&[])).is_ok();
            m.kind = "InputSelectCardsFromList";
            if optional { m.tap_limit = Some(1); } else { m.bottom = 1; }
            m.message = if harmonize {
                "和鸣 {4}{R}：可横置一个由你操控的生物，其力量会抵减等量通用法术力。".into()
            } else if g.obj(*card).card.name == "Energize" {
                "传送 {3}{U}：将一个由你操控的生物移回其拥有者手上。".into()
            } else {
                "传送 {3}{R}{R}{R}：将一个由你操控的生物移回其拥有者手上。".into()
            };
            m.card_choices(g, &pool, sel, 1);
            if (optional && sel.cards.is_empty()) || (sel.cards.len() == 1 && pool.contains(&sel.cards[0])) {
                m.push("ok", if sel.cards.is_empty() { "全额支付" } else { "确认支付" }, Answer::Submit(pay(&sel.cards)));
            }
            m.push("cancel", "取消", Answer::HandMenu(None));
            return Ok(());
        }
        if choices.splice.iter().any(|&id| matches!(g.obj(id).card.name.as_str(),"Torrent of Stone"|"Hundred-Talon Strike")) {
            let index = choices.cost_picks.len();
            let (mut pool, n) = g.cost_pick_pool(player, action, index).ok_or("缺少通联费用")?;
            pool.retain(|id| !choices.cost_picks.iter().flatten().any(|used| used == id));
            m.kind = "InputSelectCardsFromList";
            m.message = if n==1 {"通联古咒：选择要横置的白色生物。".into()} else {format!("通联古咒：选择要牺牲的{n}座山脉。")};
            m.bottom = n;
            m.card_choices(g, &pool, sel, n);
            if sel.cards.len() == n {
                let mut paid = choices.clone();
                paid.cost_picks.push(sel.cards.clone());
                let cast = Action::Cast { card: *card, choices: paid };
                if g.cost_pick_pool(player, action, index + 1).is_some() {
                    m.push("ok", "下一步", Answer::Pay(cast));
                } else if g.check_action(player, &cast).is_ok() {
                    m.push("ok", "确认通联", Answer::Submit(cast));
                }
            }
            m.push("cancel", "取消", Answer::HandMenu(None));
            return Ok(());
        }
    }
    if blood_draw(g,action) {
        let (pool, n) = g.cost_pick_pool(player, action, 0).ok_or("缺少弃牌选项")?;
        if n != 1 || !pool.iter().all(|id| g.player(player).hand.contains(id)) {
            return Err("血滴的弃牌范围不正确".into());
        }
        m.kind = "InputSelectCardsFromList";
        m.message = "血滴 · 选择一张手牌弃掉，然后抓一张牌。".into();
        m.bottom = n;
        m.card_choices(g, &pool, sel, n);
        if sel.cards.len() == n {
            let mut paid = action.clone();
            if let Action::Activate { choices, .. } = &mut paid {
                choices.discard.clear();
                choices.cost_picks = vec![sel.cards.clone()];
            }
            if g.check_action(player, &paid).is_ok() {
                m.push("ok", "确认支付", Answer::Submit(paid));
            }
        }
        m.push("cancel", "取消", Answer::HandMenu(None));
        return Ok(());
    }
    let p = printing(&g.obj(card).card.name);
    if matches!(p.name,"Gleeful Sabotage"|"Barkshell Blessing"|"Burn Trail"|"Disturbing Plot"|"Memory Sluice"|"Ghastly Discovery") {
        // A creature tapped to conspire cannot also pay for the spell.
        let with=|ids:Vec<ObjectId>|{
            let mut paid=action.clone();
            if let Action::Cast{choices,..}=&mut paid {choices.tap=ids;}
            paid
        };
        let candidates:Vec<_>=g.battlefield.iter().copied().filter(|&id|
            g.obj(id).controller==player && !g.obj(id).tapped && g.is_creature(id)
        ).collect();
        let pool:Vec<_>=candidates.iter().copied().filter(|&id|{
            if sel.cards.contains(&id){return true;}
            match sel.cards.as_slice(){
                []=>candidates.iter().any(|&other|other!=id&&g.check_action(player,&with(vec![id,other])).is_ok()),
                [first]=>g.check_action(player,&with(vec![*first,id])).is_ok(),
                _=>false,
            }
        }).collect();
        m.kind="InputSelectCardsFromList";
        m.message="协力 · 横置两个由你操控、与此咒语有共通颜色的生物。".into();
        m.tap_limit=Some(2);
        m.card_choices(g,&pool,sel,2);
        let paid=with(sel.cards.clone());
        if sel.cards.len()==2 && g.check_action(player,&paid).is_ok(){
            m.push("ok","确认协力",Answer::Submit(paid));
        }
        m.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    if p.name=="Joraga Auxiliary" {
        let pool=g.battlefield.iter().copied().filter(|&id|{
            if id==card || !g.is_creature(id){return false}
            let mut probe=action.clone();
            if let Action::Activate{choices,..}=&mut probe{choices.targets=vec![vec![Target::Object(id)]]}
            g.check_action(player,&probe).is_ok()
        }).collect::<Vec<_>>();
        m.kind="InputSelectCardsFromList";
        m.message=p.self_trigger.into();
        m.tap_limit=Some(2);
        m.card_choices(g,&pool,sel,2);
        let mut paid=action.clone();
        if let Action::Activate{choices,..}=&mut paid{
            choices.targets=vec![sel.cards.iter().copied().map(Target::Object).collect()];
        }
        if g.check_action(player,&paid).is_ok(){m.push("ok","确认支援",Answer::Submit(paid));}
        m.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    let saddle = p.script.lines().find_map(|l| l.strip_prefix("K:Saddle:")?.parse::<u32>().ok());
    if let (Some(need), Action::Activate { .. }) = (g.crew_need(card).or(saddle), action) {
        // Glance supplies one example. Rebuild the exact payment the player
        // picked, including excess crew, and validate without tapping anything.
        let pool: Vec<_> = g.battlefield.iter().copied().filter(|&id| {
            id != card && g.obj(id).controller == player && !g.obj(id).tapped && g.is_creature(id)
        }).collect();
        m.kind = "InputSelectCardsFromList";
        m.tap_limit = Some(pool.len());
        m.card_choices(g, &pool, sel, pool.len());
        let mut paid = action.clone();
        if let Action::Activate { choices, .. } = &mut paid {
            choices.tap = sel.cards.clone();
        }
        let keyword=if saddle.is_some() {"乘驾"} else {"搭载"};
        m.message = format!("{} · {keyword}{}，请选择力量总和至少为{}的生物横置。", p.zh, need, need);
        if !sel.cards.is_empty() && g.clone().submit(player, paid.clone()).is_ok() {
            m.push("ok", format!("确认{keyword}"), Answer::Submit(paid));
        }
        m.push("cancel", "取消", Answer::PermanentMenu(None));
        return Ok(());
    }
    if let (Some(keyword), Action::Cast { choices, .. }) = (tap_payment(p), action) {
        let mut paid = choices.clone();
        paid.tap_to_pay = sel.cards.clone();
        let pool = g.cast_tap_to_pay_candidates(player, card, &paid);
        let mut options = sel.cards.clone();
        options.extend(pool);
        options.sort_unstable_by_key(|id| id.0);
        m.kind = "InputSelectCardsFromList";
        let cost = g.spell_cost(player, card, choices);
        let limit = if p.script.contains("\nK:Improvise\n") {
            cost.generic
        } else {
            cost.mana_value()
        };
        m.tap_limit = Some(options.len().min(limit as usize));
        m.card_choices(g, &options, sel, limit as usize);
        m.message = format!("{} · {keyword}，选择横置抵费的永久物", p.zh);
        let cast = Action::Cast {
            card,
            choices: paid,
        };
        // Preview the exact bridge payment, including the two-colour land
        // optimization. No mana or tentative taps reach the live game.
        let mut preview = g.clone();
        if crate::payment::submit(&mut preview, player, cast.clone()).is_ok() {
            let extra: Vec<_> = g
                .battlefield
                .iter()
                .copied()
                .filter(|&id| {
                    g.obj(id).controller == player
                        && !sel.cards.contains(&id)
                        && (!preview.is_on_battlefield(id)
                            || (!g.obj(id).tapped && preview.obj(id).tapped))
                })
                .collect();
            if !extra.is_empty() {
                let names = extra
                    .iter()
                    .take(3)
                    .map(|&id| object_name(g, id))
                    .collect::<Vec<_>>()
                    .join("、");
                m.message.push_str(&format!("\n自动支付：{names}"));
                if extra.len() > 3 {
                    m.message.push_str(&format!("等{}张牌", extra.len()));
                }
            }
            m.push("ok", "确认支付", Answer::Submit(cast));
        } else {
            m.message.push_str("\n无法支付剩余费用，请调整选择");
        }
        m.push("cancel", "取消", Answer::HandMenu(None));
        return Ok(());
    }
    if let Some((min, max)) = delve_range(g, player, action) {
        m.kind = "InputSelectCardsFromList";
        m.message = format!("{} · 掘穴，选择要从坟墓场放逐的牌", p.zh);
        m.bottom = min;
        m.card_choices(g, &g.player(player).graveyard, sel, max);
        let mut paid = action.clone();
        if let Action::Cast { choices, .. } = &mut paid {
            choices.delve = Some(sel.cards.clone());
        }
        if sel.cards.len() >= min && g.check_action(player, &paid).is_ok() {
            m.push("ok", "确认支付", Answer::Submit(paid));
        }
        m.push("cancel", "取消", Answer::HandMenu(None));
        return Ok(());
    }
    if let Action::Cast{card,choices}=action {
        if !grave_permit && (p.name=="Ruthless Disposal" || choices.alt.is_some() && g.obj(*card).zone==Zone::Graveyard && p.script.contains("\nK:Escape:")) {
            let index=choices.cost_picks.len();
            let (pool,n)=g.cost_pick_pool(player,action,index).ok_or("缺少逸脱费用")?;
            let more=g.cost_pick_pool(player,action,index+1).is_some();
            m.kind="InputSelectCardsFromList";
            m.message=if p.name=="Ruthless Disposal"{if more {"弃一张手牌".into()}else{"牺牲一个生物".into()}}else if more {
                format!("{} · 逸脱，选择一张由你操控的地放逐。",p.zh)
            } else {
                format!("{} · 逸脱，从你的坟墓场选择另外{n}张牌放逐。",p.zh)
            };
            m.bottom=n;
            m.card_choices(g,&pool,sel,n);
            if sel.cards.len()==n {
                let mut paid=choices.clone();
                paid.cost_picks.push(sel.cards.clone());
                let cast=Action::Cast{card:*card,choices:paid};
                if more {
                    m.push("ok","下一步",Answer::Pay(cast));
                } else if g.check_action(player,&cast).is_ok() {
                    m.push("ok","确认支付",Answer::Submit(cast));
                }
            }
            m.push("cancel","取消",Answer::HandMenu(None));
            return Ok(());
        }
    }
    if let Action::Activate{source,choices,..}=action {
        let p=printing(&g.obj(*source).card.name);
        if p.chain.is_some_and(|c|c.target=="spend_altar"){
            // Selections are provisional. Never charge life, tap or move a
            // card until both independent choices have been confirmed.
            let index=choices.cost_picks.len();
            let (pool,n)=g.cost_pick_pool(player,action,index).ok_or("缺少支付选项")?;
            m.kind="InputSelectCardsFromList";
            m.message=format!("{} · {}",p.zh,if index==0{"选择一张手牌弃掉"}else{"选择一个生物牺牲，并支付2点生命"});
            m.bottom=n;
            m.card_choices(g,&pool,sel,n);
            if sel.cards.len()==n{
                let mut paid=action.clone();
                if let Action::Activate{choices,..}=&mut paid {choices.cost_picks.push(sel.cards.clone());}
                if index==0 {m.push("ok","下一步",Answer::Pay(paid));}
                else if g.check_action(player,&paid).is_ok(){m.push("ok","确认支付",Answer::Submit(paid));}
            }
            m.push("cancel","取消",Answer::HandMenu(None));
            return Ok(());
        }
    }
    // A permission can add a cost to a spell that already has one. SA's
    // enumerated action carries a complete sample. Only a partial list can
    // have come from our own "next" button on a previous payment screen.
    let parts = g.cost_pick_parts(player, action);
    let mut paid = action.clone();
    let choices = match &mut paid {
        Action::Cast { choices, .. } | Action::Activate { choices, .. } => choices,
        _ => return Err("缺少支付来源".into()),
    };
    choices.sacrifice.clear();
    choices.discard.clear();
    if choices.cost_picks.len() >= parts.len() {
        choices.cost_picks.clear();
    }
    let index = choices.cost_picks.len();
    let (mut pool, n) = g.cost_pick_pool(player, action, index).ok_or("缺少费用选项")?;
    pool.retain(|id| !choices.cost_picks.iter().flatten().any(|used| used == id));
    if p.chain.is_some_and(|c| c.target=="payment_soil") {
        // One graveyard per payment. Exclude seats with fewer than two
        // candidates before the first click, then keep the selected owner.
        let mut counts = std::collections::HashMap::new();
        for &id in &pool { *counts.entry(g.obj(id).owner).or_insert(0usize) += 1; }
        pool.retain(|&id| counts[&g.obj(id).owner] >= n &&
            sel.cards.first().is_none_or(|&other| g.obj(other).owner==g.obj(id).owner));
    }
    m.kind = "InputSelectCardsFromList";
    use mtg_engine::card::CostPart;
    let cost = match action {
        _ if parts.len() > 1 || grave_permit => match &parts[index] {
            CostPart::ExileFromGrave { .. } => "从坟墓场选择要放逐的牌",
            CostPart::ExileFromHand { .. } => "从手牌中选择要放逐的牌",
            CostPart::Exile { .. } => "选择要放逐的永久物",
            CostPart::Sacrifice { .. } => "选择要牺牲的永久物",
            CostPart::Discard { .. } => "选择要弃掉的手牌",
            CostPart::Reveal { .. } => "选择要展示的手牌",
            CostPart::TapType { .. } => "选择要横置的永久物",
            CostPart::Return { .. } => "选择要移回手上的永久物",
            _ => "选择用于支付费用的牌",
        },
        Action::Cast {card,..} if g.ixalan_offer(*card) => "远古祖神，额外弃一张牌",
        Action::Cast { .. } if p.name=="Midlife Upgrade" => "选择要牺牲的机巧",
        Action::Activate { source,.. } if is_table_card(p.name) || modes_live::active(g,*source) => "选择用于支付启动费用的牌",
        Action::Activate { .. } if frontier(p)=>p.chain.unwrap().cost,
        Action::Cast { .. } if p.name=="Light 'Em Up" => "牺牲一个力量不小于2的生物",
        Action::Cast { .. } if p.name=="A Little Chat" => "牺牲一个力量不小于1的生物",
        Action::Cast { .. } if p.name=="Walk the Aeons" => "牺牲三个海岛",
        Action::Cast { .. } if p.name=="Chill Haunting" => "从你的坟墓场放逐所选数量的生物牌",
        Action::Cast { .. } if p.name=="Betrayer's Bargain" => "牺牲一个生物或结界",
        Action::Cast { .. } if p.script.contains("\nK:Bargain\n") => "加码，牺牲一个神器、结界或衍生物",
        Action::Cast { .. } if p.script.contains("\nK:Kicker:Behold<1/Dragon>") => "展示手上的一张龙牌或选择你操控的一个龙",
        Action::Cast { .. } if p.script.contains("\nK:Kicker:Sac<2/Land>") => "增幅，牺牲两个地",
        Action::Cast { .. } if p.script.contains("Sac<1/Creature.Green/") => "牺牲一个绿色生物",
        Action::Cast { .. } if matches!(p.name,"Altar of Bone"|"Blood for Bones") => "牺牲一个生物",
        Action::Cast { choices, .. } if p.chain.is_some_and(|c| c.event == "flashback_spell") => {
            p.chain.unwrap().trigger_texts.iter()
                .find(|(key, _)| *key == "AdditionalCost" || (choices.flashback && *key == "FlashbackCost"))
                .ok_or("缺少施放费用说明")?.1
        }
        Action::Cast { .. } if recast_discard(p) => if p.script.contains("\nK:Retrace") {
            "追溯，弃一张地牌" } else { "再起，弃一张牌" },
        Action::Cast { .. } if component_cost(p).is_some() => component_cost(p).unwrap(),
        Action::Cast { .. } if frontier(p) || matches!(p.name,"Skeletal Scrying"|"Lethal Sting"|"Tinker"|"Constant Mists"|"Gleeful Sabotage"|"Merciless Resolve"|"Heartfire")=>p.self_trigger,
        Action::Cast { .. } if p.chain.is_some_and(|c|c.event=="token_event" && c.target.starts_with("payment_")) => p.chain.unwrap().cost,
        Action::Activate{source,index,..} if expedition::ninjutsu(g,*source,*index) =>
            "将一个未受阻挡的攻击生物移回手上",
        Action::Activate { .. } => {
            p.activation
                .filter(|s| s.choose_sacrifice)
                .map(|s| s.cost)
                .or_else(|| chain_pick_cost(p))
                .or_else(||p.chain.filter(|c|c.target=="Specialize").map(|_|"精进：弃一张有颜色的牌或具有基本地类别的地牌，按所弃牌选择精进颜色。"))
                .or_else(||p.chain.filter(|c|c.target=="Ninjutsu").map(|_|"将一个未受阻挡的攻击生物移回手上"))
                .or_else(|| p.chain.filter(|c|c.target=="Morph").map(|c|match c.cost{
                    "Discard<1/Zombie>"=>"弃一张灵俑牌，将此生物翻回正面",
                    _=>"将一个鸟移回其拥有者手上，将此生物翻回正面",
                }))
                .ok_or("缺少启动费用")?
        }
        _ if p.chain.is_some_and(|c|c.event=="branches103" || c.event=="extra_payment" || matches!(c.target,"Behold"|"EitherWard") || c.target=="WebSlinging") => p.self_trigger,
        _ if p.name=="Wild Guess" => "弃一张牌",
        Action::Cast{..} if p.chain.is_some_and(|c|c.event=="scenarios171") && p.script.contains("A:SP$ Destroy | Cost$ Sac<1/Creature>") => "牺牲一个生物",
        _ if p.name=="Goblin Grenade" => "牺牲一个鬼怪",
        _ if p.name=="Kazuul's Fury" || p.chain.is_some_and(|c|c.target=="Throw") => "牺牲一个生物",
        _ if p.payment.is_empty() && matches!(parts.get(index), Some(CostPart::Sacrifice { .. })) =>
            "选择要牺牲的永久物",
        _ => p.payment,
    };
    m.message = if parts.len() > 1 {
        format!("{} · 费用 {}/{}，{cost}（{}张）", p.zh, index + 1, parts.len(), n)
    } else if matches!(action,Action::Cast{..}) && p.chain.is_some_and(|c|matches!(c.target,"spell200"|"spell201"|"spell202"))
        && p.script.contains("Discard<X/") {
        let kind=if p.script.contains("Discard<X/Creature>") {"生物牌"}
            else if p.script.contains("Discard<X/Land>") {"地牌"} else {"牌"};
        format!("{} · 选择并弃掉{n}张{kind}",p.zh)
    } else if p.chain.is_some_and(|c|c.target=="GraveSquad") {
        format!("小队：从你的坟墓场中选择{n}张牌放逐。")
    }else{format!("{} · {}", p.zh, cost)};
    m.bottom = n;
    m.card_choices(g, &pool, sel, n);
    if sel.cards.len() == n {
        choices.cost_picks.push(sel.cards.clone());
        if choices.cost_picks.len() < parts.len() {
            m.push("ok", "下一步", Answer::Pay(paid));
        } else if g.check_action(player, &paid).is_ok() {
            m.push("ok", "确认支付", Answer::Submit(paid));
        }
    }
    m.push("cancel", "取消", Answer::HandMenu(None));
    Ok(())
}

pub const SINK: &str = "Sink into Stupor";
pub const SINK_RULE: &str = "将目标由对手操控的咒语或非地永久物移回其拥有者手上。";

// Single-colour Phyrexian creatures with no other cast choices (see mechanism_reuse).
fn phyrexian_price(p: &Printing) -> Option<(u8, char, usize)> {
    if p.name=="Gitaxian Probe" {return Some((0,'U',1));}
    let mut units = p.script.lines().nth(1)?.strip_prefix("ManaCost:")?.split_whitespace();
    let generic = units.next()?.parse().ok()?;
    let symbol = units.next()?;
    let [color,b'P'] = symbol.as_bytes() else { return None; };
    let count = 1 + units.take_while(|s| *s == symbol).count();
    Some((generic, *color as char, count))
}

// Keep SA's exact action, including the chosen target and payment. No mutation
// until the human selects a legal option; cancelling just drops the preview.
pub fn cost_symbols(s:&str)->String{
    match s{
        "PayLife<5>"=>"支付5点生命".into(),
        "Discard<1/Zombie>"=>"弃一张灵俑牌".into(),
        "Return<1/Bird>"=>"将你操控的一个鸟移回其拥有者手上".into(),
        _=>s.split_whitespace().map(|x|if x=="RG"{"{R/G}".into()}else{format!("{{{x}}}")}).collect(),
    }
}

#[path="review_subtypes.rs"]
mod review_subtypes;

// Choose modes before their targets, retaining repetitions and their order.
// Check each target against SA rather than trusting its sampled legal actions.
fn arcanum(g:&Game,player:PlayerId,card:ObjectId,choices:&mtg_engine::decision::Choices,m:&mut Menu)->Result<(),String>{
    let used:usize=choices.modes.iter().map(|i|i+1).sum();
    let targeted=choices.modes.iter().filter(|&&i|i!=2).count();
    let act=|c|Action::Cast{card,choices:c};
    let labels=["1 · +1/+0 与死触","2 · 死去时横置返场","3 · 消灭力量不大于 3 的非灵俑生物"];
    if targeted>choices.targets.len() {
        m.kind="InputSelectTargets";
        let index=*choices.modes.iter().filter(|&&i|i!=2).nth(choices.targets.len()).unwrap();
        m.message=format!("{}，选择目标生物",labels[index]);
        for &id in &g.battlefield{
            let t=Target::Object(id);
            let mut c=choices.clone();
            c.targets.push(vec![t]);
            if g.check_action(player,&act(c.clone())).is_ok(){
                let (key,text)=target_option(g,player,t)?;
                m.push(key,text,Answer::ChooseAmount(act(c)));
            }
        }
    }else{
        m.kind="dialog";
        m.message=format!("海拉的秘法 · 已用 {used}/5 点，可重复选择");
        for (i,label) in labels.iter().enumerate(){
            if used+i+1>5 {continue}
            let mut c=choices.clone();
            c.modes.push(i);
            let legal=if i==2{g.check_action(player,&act(c.clone())).is_ok()}else{
                g.battlefield.iter().any(|&id|{let mut t=c.clone();t.targets.push(vec![Target::Object(id)]);g.check_action(player,&act(t)).is_ok()})
            };
            if legal {m.push(format!("choice:{i}"),*label,Answer::ChooseAmount(act(c)));}
        }
        let a=act(choices.clone());
        if g.check_action(player,&a).is_ok(){m.push("ok","确认施放",Answer::Submit(a));}
    }
    m.push("cancel","取消",Answer::HandMenu(None));
    Ok(())
}
// The reviewed two-mode cards have one target per mode. Preserve the mode
// (or optional buyback payment) when enumerating targets on the second click.
fn two_modes(p: &Printing) -> bool {
    p.chain.is_some_and(|c| c.event == "scenarios171")
        && p.script.contains("A:SP$ Charm | Choices$ DBDamage,DBDestroy")
}
fn buyback_three(p: &Printing) -> bool {
    p.chain.is_some_and(|c| c.event == "scenarios171") && p.script.contains("\nK:Buyback:3\n")
}
fn recast_discard(p: &Printing) -> bool {
    p.chain.is_some_and(|c| c.event == "scenarios171" || matches!(c.target,"cast191"|"spell193"|"spell194"|"spell195"|"spell196"|"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202"))
        && p.script.lines().any(|l| matches!(l, "K:Retrace" | "K:Jump-start"))
}

pub fn grave_spell(p: &Printing) -> bool {
    matches!(p.name, "Transporter Malfunction" | "Wild Ride" | "Energize" | "Glimpse of Freedom" | "Fruit of Tizerus" | "Inspiration from Beyond" | "Molten Note") || recast_discard(p) || p.chain.is_some_and(|c| c.event == "flashback_spell"
        || c.target == "cast191" && p.script.contains("K:Flashback:"))
}

pub const FORECAST:&str="预报 · {5}{W}，从手上展示此牌：将目标法术力值不大于1的生物牌从你的坟墓场移回战场。";
pub const TEAM_AVATAR_DAMAGE: &str = "{2}{W}，弃掉此牌：它对目标生物造成伤害，数量等同于由你操控的生物数量。";
pub const SAMURAI_PROTECT: &str = "牺牲此生物：另一个目标由你操控的生物获得不灭异能直到回合结束。";
fn hand_actions(g: &Game, player: PlayerId, id: ObjectId, menu: &mut Menu) -> Result<(), String> {
    let p = printing(&g.obj(id).card.name);
    menu.kind = "dialog";
    menu.message = "选择异能或施放方式".into();
    let actions = g.legal_actions_of_card(player, id);
    if p.name == "Creative Outburst" {
        if actions.iter().any(|a| matches!(a,Action::Cast{..})) {
            menu.push("choice:0","施放咒语",Answer::Aim(id,false));
        }
        if let Some(a)=actions.iter().find(|a|matches!(a,Action::Activate{..})){
            menu.push("choice:1","{U/R}{U/R}，弃掉此牌：派出一个珍宝衍生物。",Answer::Submit(a.clone()));
        }
        menu.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    if p.name == "Team Avatar" {
        if let Some(a) = actions.iter().find(|a| matches!(a, Action::Cast{..})) {
            menu.push("choice:0", "施放结界", Answer::Submit(a.clone()));
        }
        if actions.iter().any(|a| matches!(a, Action::Activate{..})) {
            menu.push("choice:1", TEAM_AVATAR_DAMAGE, Answer::Aim(id,false));
        }
        menu.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    if two_modes(p) || buyback_three(p) {
        let modal = two_modes(p);
        menu.message = if modal { "选择一种模式" } else { "是否支付购回费用？" }.into();
        for i in 0..=1 {
            let Some(a) = actions.iter().find(|a| match a {
                Action::Cast { choices, .. } if modal => choices.modes == [i],
                Action::Cast { choices, .. } => choices.optional_costs.len() == i,
                _ => false,
            }) else { continue };
            let text = if modal {
                p.self_trigger.lines().filter_map(|line| line.trim().strip_prefix('•')).nth(i)
                    .ok_or("缺少模式说明")?.trim()
            } else if i == 0 { "正常施放" } else { "购回 · 额外支付{3}" };
            let answer = if single_target(a).is_some() {
                Answer::Aim(id, i == 1)
            } else {
                Answer::Submit(a.clone())
            };
            menu.push(format!("choice:{i}"), text, answer);
        }
        menu.push("cancel", "取消", Answer::HandMenu(None));
        return Ok(());
    }
    if p.name=="Fortify" {
        menu.message="选择一种模式".into();
        for action in actions {
            if let Action::Cast{choices,..}=&action {
                let [mode]=choices.modes.as_slice() else{return Err("模式数量错误".into())};
                menu.push(format!("choice:{mode}"),if *mode==0{"由你操控的生物得+2/+0直到回合结束。"}else{"由你操控的生物得+0/+2直到回合结束。"},Answer::Submit(action));
            }
        }
        menu.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    if p.name == "Wasteland Viper" {
        if let Some(a) = actions.iter().find(|a| matches!(a, Action::Cast { .. })) {
            menu.push("choice:0", "施放生物", Answer::Submit(a.clone()));
        }
        if actions.iter().any(|a| matches!(a, Action::Activate { .. })) {
            menu.push("choice:1", p.self_trigger, Answer::Aim(id, false));
        }
        menu.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    if let Some(c) = p.chain.filter(|c| c.event=="bloodrush") {
        if let Some(cast) = actions.iter().find(|a| matches!(a,Action::Cast{..})) {
            menu.push("choice:0","施放生物",Answer::Submit(cast.clone()));
        }
        if actions.iter().any(|a| matches!(a,Action::Activate{..})) {
            menu.push("choice:1",format!("{}：{}",c.cost,p.self_trigger),Answer::Aim(id,false));
        }
        menu.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    if p.chain.is_some_and(|c|c.event=="channel") {
        if let Some(a)=actions.iter().find(|a|matches!(a,Action::PlayLand{..})) {
            menu.push("choice:0","使用地牌",Answer::Submit(a.clone()));
        }
        if let Some(a)=actions.iter().find(|a|matches!(a,Action::Activate{..})) {
            let answer=if single_target(a).is_some(){Answer::Aim(id,false)}else{cast_answer(g,a.clone(),true)};
            menu.push("choice:1",p.self_trigger,answer);
        }
        menu.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    if let Some(c)=p.chain.filter(|c|c.event=="extra_payment" || matches!(c.target,"Behold"|"EitherWard")){
        for alternate in 0..=1 {
            if let Some(a)=actions.iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.additional==alternate)) {
                let pay_mana=(alternate==1)!=matches!(c.target,"Exile"|"EitherWard");
                let (label,answer)=if pay_mana {
                    let mana=c.cost.split_whitespace().map(|s|format!("{{{s}}}")).collect::<String>();
                    (format!("额外支付{mana}"),Answer::Submit(a.clone()))
                }else{
                    (p.self_trigger.to_owned(),Answer::Pay(a.clone()))
                };
                menu.push(format!("choice:{alternate}"),label,answer);
            }
        }
        menu.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    if let Some((generic, color, count)) = phyrexian_price(p) {
        menu.message = "选择非瑞克西亚法术力的支付方式".into();
        for life in 0..=count {
            if let Some(a) = actions.iter().find(|a| matches!(a,Action::Cast { choices,.. }
                if choices.phyrexian_life as usize == life)) {
                let mana = if generic==0 {format!("{{{color}}}").repeat(count-life)}else{format!("{{{generic}}}{}", format!("{{{color}}}").repeat(count - life))};
                let extra = if life == 0 { String::new() }else if mana.is_empty(){format!("{} 点生命",life*2)}else { format!(" 和 {} 点生命", life*2) };
                let answer = if matches!(p.name,"Dismember"|"Gitaxian Probe") {
                    Answer::AimAmount(a.clone())
                } else {
                    Answer::Submit(a.clone())
                };
                menu.push(format!("choice:{}",menu.choices.len()),format!("支付 {mana}{extra}"),answer);
            }
        }
        if menu.choices.is_empty() { return Err("没有可用的支付方式".into()); }
        menu.push("cancel","取消",Answer::HandMenu(None));
        return Ok(());
    }
    if let Some(land) = p.modal {
        menu.message = "getAbilityToPlay".into();
        for back in [false, true] {
            let a = actions
                .iter()
                .find(|a| land.back_for(a) == back)
                .ok_or("所选牌面已不可用")?;
            menu.push(
                format!("choice:{}", usize::from(back)),
                if back { land.zh } else { p.zh },
                cast_answer(g, a.clone(), false),
            );
        }
        menu.push("cancel", "取消", Answer::HandMenu(None));
        return Ok(());
    }
    // Target variants belong to the next request, not to separate cast buttons.
    let assist=p.chain.is_some_and(|c|c.target=="Assist");
    let kicker = p.chain.is_some_and(|c| c.target=="Kicker");
    let morph = p.chain.is_some_and(|c| c.target == "Morph");
    for alt in [false, true] {
        if let Some(action) = actions.iter().find(|a| match a {
            Action::PlayLand { .. } => !alt,
            Action::Cast { choices, .. } => (if assist { choices.assist.is_some() } else if morph { choices.face_down } else if kicker { choices.kicked } else { choices.alt.is_some() }) == alt,
            _ => false,
        }) {
            let label = if alt && assist {
                "协力 · 请对手协助支付".to_owned()
            } else if alt && kicker && p.chain.unwrap().cost.starts_with("Return<") {
                p.self_trigger.to_owned()
            } else if alt && kicker {
                format!("增幅 {} · 额外支付",cost_symbols(p.chain.unwrap().cost))
            } else if matches!(action, Action::Cast { choices,.. } if choices.alt.map(mtg_engine::decision::AltCast::kind) == Some(mtg_engine::decision::AltCast::Blitz)) {
                let Action::Cast { choices,.. } = action else { unreachable!() };
                stride_hand::blitz_label(g,player,id,choices)
            } else if alt && morph {
                "面朝下施放 {3} · 2/2".to_owned()
            } else if alt && p.chain.is_some_and(|c|c.target=="WebSlinging") {
                format!("蛛丝摆荡 {} · {}",cost_symbols(p.chain.unwrap().cost),p.self_trigger)
            } else if alt && p.chain.is_some_and(|c|c.target=="Freerunning") {
                format!("自由奔跑 {}",cost_symbols(p.chain.unwrap().cost))
            } else if alt && p.chain.is_some_and(|c|c.event=="cast_timing") {
                let c=p.chain.unwrap();
                let label=match c.target{"Warp"=>"跃迁","Surge"=>"潮涌","Spectacle"=>"揭幕",_=>"替代费用"};
                format!("{label} {}",cost_symbols(c.cost))
            } else if alt && p.chain.is_some_and(|c|c.target=="Dash") {
                let mana = p.chain.unwrap().cost.split_whitespace().map(|s| format!("{{{s}}}")).collect::<String>();
                format!("掩袭 {mana}：获得敏捷，下一个结束步骤开始时移回手上。")
            } else if alt && p.chain.is_some_and(|c|c.target=="Prototype") {
                let c = p.chain.unwrap();
                let cost = c.cost.split_whitespace().map(|s|format!("{{{s}}}")).collect::<String>();
                format!("试作 {cost} · {}/{}", c.ops[0].1, c.ops[0].2)
            } else if alt {
                if matches!(&action, Action::Cast {choices,..} if choices.alt == Some(mtg_engine::decision::AltCast::PermitCost))
                    && g.mem.command.iter().any(|&e| g.obj(e).controller == player && g.obj(e).card.name == "全知全能徽记") {
                    "全知全能徽记 · 不支付法术力费用".into()
                } else if p.payment.is_empty() { "替代费用施放".into() }
                else { format!("替代费用：{}。", p.payment) }
            } else {
                p.zh.to_owned()
            };
            menu.push(
                format!("choice:{}", menu.choices.len()),
                label,
                cast_answer(g, action.clone(), false),
            );
        }
    }
    let mut special_added=false;
    for action in actions
        .into_iter()
        .filter(|a| matches!(a, Action::Activate { .. }))
    {
        let Action::Activate { index, .. } = &action else { unreachable!() };
        if expedition::ninjutsu(g,id,*index) && !p.script.contains("K:Ninjutsu:") {
            if !special_added {
                menu.push(format!("choice:{}",menu.choices.len()),"忍术 {3} · 将一个未受阻挡的攻击生物移回手上",Answer::Pay(action));
                special_added=true;
            }
            continue;
        }
        if let Some(c)=p.chain.filter(|c|matches!(c.target,"Ninjutsu"|"Reinforce")){
            if special_added{continue}
            special_added=true;
            let ninja=c.target=="Ninjutsu";
            let (label,answer)=if ninja{("忍术",Answer::Pay(action))}else{("补强",Answer::Aim(id,false))};
            if ninja && c.event=="pairs168" {
                if let Some((_,text))=c.trigger_texts.iter().find(|(key,_)| *key=="NINJUTSU"){
                    menu.push(format!("choice:{}",menu.choices.len()),(*text).to_string(),answer);
                    continue;
                }
            }
            menu.push(format!("choice:{}",menu.choices.len()),format!("{label} {} · {}",cost_symbols(c.cost),p.self_trigger),answer);
            continue;
        }
        menu.push(
            format!("choice:{}", menu.choices.len()),
            if p.chain.is_some_and(|c|c.target=="Transmute") || p.name=="Tolaria West" {
                format!("易质 {{1}}{{U}}{{U}} · {}",p.self_trigger)
            } else if let Some(c)=p.chain.filter(|c|c.event=="cast_timing" || c.target=="Foretell") {
                if c.target=="Foretell" { "预示 {2} · 面朝下放逐".into() }
                else {format!("预谋 {} · 放逐",cost_symbols(c.cost))}
            } else if let Some(c)=p.chain.filter(|c|c.target=="Suspend") {
                let mana=c.cost.split_whitespace().map(|s|format!("{{{s}}}")).collect::<String>();
                format!("延缓 {}—{mana}：将此牌放逐，其上有{}个计时指示物。",c.ops[0].1,c.ops[0].1)
            } else if let Some(text) = stride_hand::hand_ability(g,id,&action) { text }
            else if !p.self_trigger.is_empty() { p.self_trigger.to_owned() }
            else { format!("启动手牌异能 {}",index+1) },
            Answer::Submit(action),
        );
    }
    if p.chain.is_some_and(|c| c.event == "costed_mana" && c.cost == "guide") {
        for a in g.legal_mana_actions(player, &|src| src==id) {
            let symbol=p.chain.unwrap().ops[0].0;
            menu.push(format!("choice:{}",menu.choices.len()),format!("从手牌放逐此牌：加{{{symbol}}}。"),Answer::Submit(a));
        }
    }
    if menu.choices.is_empty() {
        return Err("手牌没有可用动作".into());
    }
    menu.push("cancel", "取消", Answer::HandMenu(None));
    Ok(())
}

pub fn targeted_spell_text(source: &Printing) -> Option<&'static str> {
    if source.chain.is_some_and(|c| matches!(c.event, "target_spell" | "flashback_spell" | "scenarios171") || matches!(c.target, "Borrow" | "BurnBoth" | "ExtraTarget" | "Freeze" | "Bypass" | "Throw" | "Shield" | "HandPick" | "Web" | "RegenAura")) {
        return Some(source.self_trigger);
    }
    if source.token.is_some() && source.script.contains("A:SP$ Counter ") {
        Some(source.token.unwrap().rule)
    } else if let Some((text, _)) = source.aura {
        Some(text)
    } else if !source.damage.is_empty() {
        Some(source.damage)
    } else if !source.removal.is_empty() {
        Some(source.removal)
    } else if source.name == SINK {
        Some(SINK_RULE)
    } else {
        None
    }
}

pub const SCAVENGE_AFTER_REINFORCE:&str="食腐：在目标生物上放四个+1/+1指示物。";
fn aim(g: &Game, player: PlayerId, card: ObjectId, alt: bool, m: &mut Menu) -> Result<(), String> {
    m.kind = "InputSelectTargets";
    m.message = "选择目标".into();
    if g.obj(card).token && matches!(g.obj(card).card.name.as_str(), "Map Token" | "Mutagen Token" | "Mercenary Token" | "Goldmeadow Harrier") {
        m.message = match g.obj(card).card.name.as_str() {
            "Mercenary Token" => "目标由你操控的生物得+1/+0直到回合结束。",
            "Goldmeadow Harrier" => "横置目标生物。",
            "Map Token" => "令目标由你操控的生物勘察。",
            "Mutagen Token" => "在目标生物上放置一个+1/+1指示物。",
            _ => return Err("缺少衍生物目标说明".into()),
        }.into();
        for action in g.legal_actions_of_card(player, card) {
            if let Action::Activate { .. } = &action {
                if let Some(target) = single_target(&action) {
                    let (key, text) = target_option(g, player, target)?;
                    m.push(key, text, Answer::Submit(action));
                }
            }
        }
        m.push("cancel", "取消", Answer::HandMenu(None));
        return Ok(());
    }
    if g.obj(card).zone == Zone::Hand && g.obj(card).card.name == "Proclamation of Rebirth" {
        m.message = FORECAST.into();
        for action in g.legal_actions_of_card(player,card) {
            if matches!(action,Action::Activate{..}) {
                let target=single_target(&action).ok_or("预报需要一个目标")?;
                let (key,text)=target_option(g,player,target)?;
                m.push(key,text,Answer::Submit(action));
            }
        }
        m.push("cancel","取消",Answer::HandMenu(None));
        return Ok(())
    }
    let grave = g.obj(card).zone == Zone::Graveyard;
    let reinforce=g.obj(card).zone==Zone::Hand && (alt && matches!(g.obj(card).card.name.as_str(),"Earthbrawn"|"Fowl Strike") || matches!(g.obj(card).card.name.as_str(),"Team Avatar"|"Wasteland Viper") ||
        printing(&g.obj(card).card.name).chain.is_some_and(|c|c.target=="Reinforce" || matches!(c.event,"channel"|"bloodrush")));
    // Returning to the graveyard to aim a spell must retain its Cast choices.
    let grave_cast = grave && grave_spell(printing(&g.obj(card).card.name));
    let activation = (grave && !grave_cast) || reinforce || g.obj(card).zone == Zone::Battlefield;
    if activation && matches!(g.obj(card).card.name.as_str(), RAVELER | HERO) {
        return walker(g, player, card, true, m);
    }
    let source = printing(&g.obj(card).card.name);
    if grave && source.chain.is_some_and(|c|c.target=="Reinforce") {
        m.message = SCAVENGE_AFTER_REINFORCE.into();
    } else if let Some(c) = source.chain.filter(|c| reinforce && c.event=="bloodrush") {
        m.message = format!("{}：{}",c.cost,source.self_trigger);
    } else if grave || reinforce {
        m.message = source.self_trigger.into();
    }
    if grave {
        if let Some(face)=specialized(&g.obj(card).card.name){
            m.message=face.rules.rsplit("\\n").next().unwrap().into();
        }
    }
    let pump = source.pump;
    if activation && matches!(source.name,"Ring of Evos Isle"|"Ring of Xathrid"|"Ring of Thune") {m.message="选择要佩带的生物".into();}
    if let Some(text) = targeted_spell_text(source) {
        m.message = text.into();
    }
    if let Some(spec) = pump {
        m.message = spec.text.into();
    }
    if let Some(spec) = source.activation.filter(|_| activation) {
        m.message = spec.text.into();
    }
    let chain = source.chain.filter(|c| activation && (c.event == "target_activate" || c.event=="pairs168" || (matches!(c.event,"single166"|"pairs167") && c.target == "activate") || matches!(c.target, "limit_keeper" | "ArborUntap" | "Tunneler" | "Crown" | "SlipTarget" | "PreventNext" | "PingBoth" | "LureAttack" | "Gnaw" | "VoidStalker" | "Hauler" | "Clock" | "RingWhite")));
    if let Some(c) = chain {
        m.message = if c.cost.is_empty() || matches!(c.event,"pairs167"|"pairs168") && source.self_trigger.contains('：'){source.self_trigger.into()}else{format!("{}：{}", c.cost, source.self_trigger)};
    }
    if activation && source.name==VICONIA {m.message=VICONIA_EXILE.into();}
    if activation && source.name=="Team Avatar" {m.message=TEAM_AVATAR_DAMAGE.into();}
    let wave_target = wave_target_text(source.name).or_else(||entry_activation_text(source)).filter(|_|activation);
    if let Some(text)=wave_target {m.message=text.into();}
    if activation && g.obj(card).card.name == VACUUM {
        m.message = VACUUM_EXILE.into();
    }
    for action in g.legal_actions_of_card(player, card) {
        let eligible = match &action {
            // A face-down spell has no targets. Its alt field may still be
            // empty, just like the face-up Aura (e.g. Gift of Doom).
            Action::Cast { choices, .. } if choices.face_down => false,
            Action::Cast { choices, .. } if two_modes(source) => !activation && choices.modes == [usize::from(alt)],
            Action::Cast { choices, .. } if source.script.contains("\nK:Bargain\n") => !activation && choices.optional_costs.len() == usize::from(alt),
            Action::Cast { choices, .. } if source.script.contains("\nK:Casualty:") || buyback_three(source) || matches!(source.name,"Brush with Death"|"Searing Touch"|"Verdant Touch"|"Barkshell Blessing"|"Burn Trail"|"Elvish Fury"|"Gleeful Sabotage"|"Memory Sluice"|"Disturbing Plot"|"Mind Games"|"Mind Peel"|"Flowstone Flood") => !activation && choices.optional_costs.len() == usize::from(alt),
            Action::Cast { choices, .. } if source.chain.is_some_and(|c|matches!(c.target,"cast191"|"spell194"|"spell195"|"spell196"|"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202")) && source.script.contains("K:Kicker:") => !activation && choices.kicked == alt,
            Action::Cast { choices, .. } => !activation && choices.alt.is_some() == alt,
            Action::Activate { index, .. } => {
                activation
                    && (matches!(source.name,"Ring of Evos Isle"|"Ring of Xathrid") && single_target(&action).is_some() || (grave || reinforce || source.activation.is_some() || chain.is_some()) && *index == 0
                        || grave && source.chain.is_some_and(|c|c.target=="Reinforce") && *index==1
                        || pump.is_some_and(|p| p.targeted && !p.cost.is_empty())
                        || g.obj(card).card.name == "High Noon"
                        || wave_target.is_some() && single_target(&action).is_some()
                        || (source.name==VICONIA && single_target(&action).is_some())
                        || (g.obj(card).card.name == VACUUM && *index == 0))
            }
            _ => false,
        };
        if !eligible {
            continue;
        }
        let target = single_target(&action).ok_or("施放方式与选目标请求不符")?;
        let (key, text) = target_option(g, player, target)?;
        if !m.choices.iter().any(|c| c.key == key) {
            m.push(key, text, cast_answer(g, action, true));
        }
    }
    // A temporary targeted ability may be absent from the printed card.
    // Only infer a source when the activation index is unambiguous.
    if activation && m.choices.is_empty() {
        let mut index = None;
        let mut granted = Vec::new();
        for action in g.legal_actions_of_card(player, card) {
            let Action::Activate { index: i, .. } = &action else { continue };
            let Some(target) = single_target(&action) else { continue };
            if index.replace(*i).is_some_and(|j| j != *i) {
                granted.clear();
                break;
            }
            if !granted.iter().any(|(t,_)| *t == target) { granted.push((target,action)); }
        }
        if expedition::charlatan(g,card) && !granted.is_empty() {
            m.message="选择另一个目标生物，此生物成为它的复制品。".into();
        }
        for (target, action) in granted {
            let (key, text) = target_option(g, player, target)?;
            m.push(key, text, cast_answer(g, action, true));
        }
    }
    m.push("cancel", "取消", Answer::HandMenu(None));
    Ok(())
}

pub const HERO: &str = "Teferi, Hero of Dominaria";
pub const HERO_EMBLEM: &str = "Emblem — Teferi, Hero of Dominaria";
pub const EMBLEM_NAME: &str = "多明纳里亚英雄泰菲力的徽记";
pub const DRAW_UNTAP: &str = "抓一张牌。在下一个结束步骤开始时，重置至多两个地。";
pub const UNTAP: &str = "重置至多两个地。";
pub const TUCK: &str = "将目标非地永久物放入其拥有者的牌库，从牌库顶数起第三张的位置。";
pub const EXILE: &str = "每当你抓一张牌时，放逐目标由对手操控的永久物。";
pub const ULTIMATE: &str = "你获得具有「每当你抓一张牌时，放逐目标由对手操控的永久物。」的徽记。";
pub const RAVELER: &str = "Teferi, Time Raveler";
pub const FLASH: &str = "直到你的下一个回合，你可以将法术咒语视同具有闪现异能地来施放。";
pub const BOUNCE: &str = "将至多一个目标神器、生物或结界移回其拥有者手上。抓一张牌。";

pub const COURT: &str = "Courtly Provocateur";
pub const OKO_EMBLEM:&str="Emblem — Oko Lord of the Fae";
pub const OKO_UPKEEP:&str="在你的维持开始时，将一张随机鹏洛客牌幻变进放逐区。本回合你可以不支付法术力费用施放它。";
pub const BEAST_EMBLEM: &str = "Emblem — Garruk, Caller of Beasts";
pub const BEAST_NAME: &str = "唤兽师贾路的徽记";
pub const BEAST_TRIGGER: &str = "每当你施放生物咒语时，你可以从你的牌库中搜寻一张生物牌，将之放进战场，然后洗牌。";
pub const GARRUK: &str = "Garruk, Caller of Beasts";
pub const MEMORY: &str = "Jace, Memory Adept";
pub const SERVANT: &str = "Water Servant";
pub fn entry_activation_text(p: &Printing) -> Option<&'static str> {
    (p.chain.is_some_and(|c| c.event == "play_entry")
        && p.script.contains("\nA:AB$ ") && !p.self_trigger.is_empty())
        .then_some(p.self_trigger)
}
pub fn wave_target_text(name:&str) -> Option<&'static str> {
    Some(match name {
        "Selfless Samurai" => SAMURAI_PROTECT,
        "Implement of Combustion" => "对目标牌手或鹏洛客造成1点伤害。",
        "Loran of the Third Path" => "你和目标对手各抓一张牌。",
        "Blood Cultist" | "Vampiric Dragon" => "对目标生物造成1点伤害。",
        "Decoction Module" => "将目标由你操控的生物移回其拥有者手上。",
        "Leaf-Leap Guide" => "将另一个目标由你操控的生物移回其拥有者手上。",
        "Reito Sentinel" => "将目标坟墓场中的牌置于其拥有者的牌库底。",
        "Magic Pot" => "放逐目标坟墓场中的牌。",
        "Retributive Wand" => "对任意一个目标造成1点伤害。",
        "Stone-Seeder Hierophant" => "重置目标地。",
        "Manhole Cover" => "目标牌手抓一张牌。",
        _ => return None,
    })
}
pub(crate) fn aligned_actions(name: &str) -> bool {
    matches!(name, "Liliana's Other Contract" | "Liliana's Undead Minion" |
        "Hawkins National Laboratory" | "The Heron Moon" | "Jace's Saga" |
        "Urza's Saga" | "Wrenn and One" | "Wisedrafter's Will")
}

pub fn ability_line(name: &str, index: usize) -> &'static str {
    if matches!(name, "Liliana's Other Contract" | "Liliana's Undead Minion") {
        return reverse(printing(name), "ReverseRules").and_then(|rules| rules.lines().nth(index + 1)).unwrap_or("");
    }
    if matches!(name, "Jace's Saga" | "Urza's Saga") {
        // Some translations include reminder text before the first chapter.
        return printing(name).self_trigger.lines().find(|line| line.starts_with("II — ")).unwrap_or("");
    }
    if aligned_actions(name) {
        let offset = usize::from(name != "Wrenn and One");
        return printing(name).self_trigger.lines().nth(index + offset).unwrap_or("");
    }
    if let Some(chain)=printing(name).chain.filter(|c|c.event=="scenarios171"){
        return chain.trigger_texts.iter().find(|(k,_)| k.parse::<usize>()==Ok(index))
            .map(|(_,label)|*label).unwrap_or("");
    }
    match (name,index) {
        ("Oko, Lord of the Fae"|"Quintorius, Fate Splitter"|"The Darkhold",i) => printing(name).self_trigger.lines().filter(|s|s.contains('：')).nth(i).unwrap_or(""),
        (COURT,0) => "{T}：目标生物本回合若能攻击，则必须攻击。",
        (COURT,1) => "{T}：目标生物本回合若能阻挡，则必须阻挡。",
        (GARRUK,0) => "+1：展示牌库顶五张牌。生物牌置于手上，其余以任意顺序置于牌库底。",
        (GARRUK,1) => "-3：你可以将一张绿色生物牌从手上放进战场。",
        (GARRUK,2) => "-7：获得徽记。每当你施放生物咒语时，你可以从牌库搜寻一张生物牌放进战场，然后洗牌。",
        (MEMORY,0) => "+1：抓一张牌。目标牌手磨一张牌。",
        (MEMORY,1) => "0：目标牌手磨十张牌。",
        (MEMORY,2) => "-7：任意数量的目标牌手各抓二十张牌。",
        (SERVANT,0) => "{U}：此生物得+1/-1直到回合结束。",
        ("Foundry Champion",0) => "{R}：此生物得+1/+0直到回合结束。",
        ("Foundry Champion",1) => "{W}：此生物得+0/+1直到回合结束。",
        (SERVANT,1) => "{U}：此生物得-1/+1直到回合结束。",
        _ => "",
    }
}

fn rochester_menu(g:&Game, player:PlayerId, id:ObjectId, sel:&Selection, m:&mut Menu) -> Result<(),String> {
    let name = g.obj(id).card.name.as_str();
    let actions = g.legal_actions_of_card(player,id);
    if let Some(index) = sel.loyalty_index {
        m.kind="InputSelectTargets";
        m.message=ability_line(name,index).into();
        if name=="Oko, Lord of the Fae" && index==0 {
            let mut action=actions.into_iter().find(|a|matches!(a,Action::Activate{index:0,..})).ok_or("异能已不可用")?;
            for target in std::iter::once(None).chain(g.battlefield.iter().map(|&id|Some(Target::Object(id)))) {
                if let Action::Activate{choices,..}=&mut action {choices.targets=vec![target.into_iter().collect()];}
                if g.check_action(player,&action).is_ok(){
                    if let Some(t)=target {let (key,text)=target_option(g,player,t)?;m.push(key,text,Answer::Submit(action.clone()));}
                    else {m.push("ok","不选择目标",Answer::Submit(action.clone()));}
                }
            }
        } else if index==2 && !printing(name).chain.is_some_and(|c|c.event=="scenarios171") {
            // Build the exact list rather than depending on SA's bounded action samples.
            let mut action = actions.into_iter().find(|a|matches!(a,Action::Activate{index:2,..})).ok_or("忠诚异能已不可用")?;
            let with = |a:&mut Action,targets:Vec<Target>| {
                if let Action::Activate{choices,..}=a { choices.targets=vec![targets]; }
            };
            for p in &g.players {
                let target=Target::Player(p.id);
                if sel.new_targets.contains(&target) { continue; }
                let mut trial=sel.new_targets.clone();
                trial.push(target);
                with(&mut action,trial);
                if g.check_action(player,&action).is_ok() {
                    let (key,label)=target_option(g,player,target)?;
                    m.push(key,label,Answer::PickNewTarget(target));
                }
            }
            with(&mut action,sel.new_targets.clone());
            if g.check_action(player,&action).is_ok(){
                m.push("ok",format!("确认目标（{}）",sel.new_targets.len()),Answer::Submit(action));
            }
        } else {
            for a in actions {
                if !matches!(&a,Action::Activate{index:i,..} if *i==index) { continue; }
                if let Some(target)=single_target(&a) {
                    let (key,label)=target_option(g,player,target)?;
                    m.push(key,label,Answer::Submit(a));
                }
            }
        }
    } else {
        m.kind="dialog";
        m.message="getAbilityToPlay".into();
        if aligned_actions(name) && g.legal_mana_actions(player, &|source| source == id).into_iter().next().is_some() {
            choose_mana(g,player,id,m)?;
            m.choices.retain(|option| option.key != "cancel");
            let offset = match name { "Wrenn and One" => 3, "Wisedrafter's Will" => 2, _ => 1 };
            for (i, option) in m.choices.iter_mut().enumerate() {
                option.key = format!("choice:{}", offset + i);
            }
            m.message = "getAbilityToPlay".into();
        }
        if printing(name).chain.is_some_and(|c|c.event=="scenarios171") && printing(name).script.contains("A:AB$ Mana ") {
            let offset=printing(name).script.lines().filter(|l|l.starts_with("A:AB$ ")&&!l.starts_with("A:AB$ Mana ")).count();
            choose_mana(g,player,id,m)?;
            m.choices.retain(|option|option.key!="cancel");
            for (i,option) in m.choices.iter_mut().enumerate(){option.key=format!("choice:{}",offset+i);}
            m.message="getAbilityToPlay".into();
        }
        for a in actions {
            if let Action::Activate{index,..}=&a {
                let key=format!("choice:{index}");
                if m.choices.iter().any(|o|o.key==key){continue;}
                let label=ability_line(name,*index);
                let answer=if ((aligned_actions(name) || printing(name).chain.is_some_and(|c|c.event=="scenarios171")) && single_target(&a).is_some()) || matches!(name,MEMORY|COURT) || name=="Oko, Lord of the Fae" && *index==0 { Answer::AimLoyalty(id,*index) } else { Answer::Submit(a) };
                m.push(key,label,answer);
            }
        }
    }
    m.push("cancel","取消",Answer::PermanentMenu(None));
    Ok(())
}

fn walker(
    g: &Game,
    player: PlayerId,
    id: ObjectId,
    aiming: bool,
    m: &mut Menu,
) -> Result<(), String> {
    let (plus_text, minus_text) = if g.obj(id).card.name == HERO {
        (DRAW_UNTAP, TUCK)
    } else {
        (FLASH, BOUNCE)
    };
    let mut ultimate = None;
    let mut plus = None;
    let mut draw = None;
    let mut targets = vec![];
    for a in g.legal_actions_of_card(player, id) {
        match a {
            Action::Activate { index: 2, .. } => ultimate = Some(a),
            Action::Activate { index: 0, .. } => plus = Some(a),
            Action::Activate { index: 1, .. } => match single_target(&a) {
                None => draw = Some(a),
                Some(t) => targets.push((t, a)),
            },
            _ => {}
        }
    }
    if aiming {
        m.kind = "InputSelectTargets";
        m.message = minus_text.into();
        for (target, a) in targets {
            let (key, label) = target_option(g, player, target)?;
            m.push(key, label, Answer::Submit(a));
        }
        if let Some(a) = draw {
            m.push("ok", "不选目标", Answer::Submit(a));
        }
    } else {
        m.kind = "dialog";
        m.message = "getAbilityToPlay".into();
        if let Some(a) = plus {
            m.push("choice:0", format!("+1: {plus_text}"), Answer::Submit(a));
        }
        if !targets.is_empty() {
            m.push(
                "choice:1",
                format!("-3: {minus_text}"),
                Answer::Aim(id, false),
            );
        } else if let Some(a) = draw {
            m.push("choice:1", format!("-3: {minus_text}"), Answer::Submit(a));
        }
        if let Some(a) = ultimate {
            m.push("choice:2", format!("-8: {ULTIMATE}"), Answer::Submit(a));
        }
    }
    m.push("cancel", "取消", Answer::PermanentMenu(None));
    Ok(())
}

pub fn defender_key(target: Target) -> (&'static str, u32) {
    match target {
        Target::Player(p) => ("player", p.0 as u32 + 1),
        Target::Object(id) => ("card", id.0 + 1),
    }
}

pub const VICONIA:&str="Viconia, Nightsinger's Disciple";
pub const VICONIA_EXILE:&str="{1}：将目标牌从坟墓场放逐。";
pub const VACUUM: &str = "Ghost Vacuum";
pub const VACUUM_EXILE: &str = "将目标牌从坟墓场放逐。";
pub const VACUUM_RELEASE: &str = "将所有以此神器放逐的生物牌在你操控下放进战场，且上面有一个飞行指示物。它们均为1/1精怪，且仍具有原本类别。";

fn vacuum_menu(g: &Game, player: PlayerId, id: ObjectId, m: &mut Menu) -> Result<(), String> {
    m.kind = "dialog";
    m.message = "getAbilityToPlay".into();
    let mut offered = [false; 2];
    for action in g.legal_actions_of_card(player, id) {
        let Action::Activate { index, .. } = action else {
            continue;
        };
        let slot = offered.get_mut(index).ok_or("未知的吸魂器异能")?;
        if *slot {
            continue;
        }
        *slot = true;
        let (text, answer) = if index == 0 {
            (format!("{{T}}: {VACUUM_EXILE}"), Answer::Aim(id, false))
        } else {
            (
                format!("{{6}}, {{T}}, 牺牲此神器: {VACUUM_RELEASE}只能于法术时机起动。"),
                Answer::Submit(action),
            )
        };
        m.push(format!("choice:{index}"), text, answer);
    }
    m.push("cancel", "取消", Answer::PermanentMenu(None));
    Ok(())
}

pub fn draw_text(n: usize) -> &'static str {
    match n {
        1 => "抓一张牌。",
        2 => "抓两张牌。",
        3 => "抓三张牌。",
        _ => unreachable!(),
    }
}

// Printed copies inherit the original mana menu, including costs. A copy
// of an ordinary token (or a nameless morph) may have no catalog entry.
fn mana_printing(g: &Game, id: ObjectId) -> Option<&'static Printing> {
    let o = g.obj(id);
    if !o.token {
        return Some(printing(&o.card.name));
    }
    g.copied_permanent(id)?;
    CARDS.binary_search_by_key(&o.card.name.as_str(), |p| p.name).ok().map(|i| &CARDS[i])
}

fn tap_mana_output(ability: &mtg_engine::card::ManaAbility, action: &Action) -> Option<String> {
    let Action::ActivateMana { color, .. } = action else { return None };
    if !ability.cost.tap || ability.cost.untap || !ability.cost.parts.is_empty()
        || ability.cost.mana != mtg_engine::mana::ManaCost::default()
    {
        return None;
    }
    let symbol = match (color, &ability.produce) {
        (Some(c), _) => format!("{{{c:?}}}"),
        (None, ManaProduce::Color(c)) => format!("{{{c:?}}}"),
        (None, ManaProduce::Colorless) => "{C}".to_owned(),
        _ => return None,
    };
    Some(symbol.repeat(ability.amount as usize))
}

fn choose_mana(g: &Game, player: PlayerId, id: ObjectId, m: &mut Menu) -> Result<(), String> {
    let abilities = g.mana_abilities_of(id);
    // SA prepends the intrinsic abilities of all current basic land types.
    // With Urborg or Yavimaya in play the printed modes move right. Only
    // rebase the labels, never the engine's index in the submitted action.
    let basic_count = |types: &[String]| types.iter().filter(|s|
        mtg_engine::mana::Color::of_basic_land_type(s).is_some()).count();
    let face = g.characteristics(id);
    let current = basic_count(&face.types.subtypes);
    let printed_end = current + if face.abilities_removed && !face.keep_mana {
        0
    } else {
        g.obj(id).def.mana_abilities.len()
    };
    let added = current.saturating_sub(basic_count(&g.obj(id).def.types.subtypes));
    m.kind = "dialog";
    let p = mana_printing(g, id);
    let risk = p.and_then(|p| active_mana_risk(g, player, id, p));
    let draw = p.filter(|p| !p.chain.is_some_and(|c|c.event=="scenarios171")).and_then(|p| p.draw_activation).and_then(|(cost, n)| {
        let a = g
            .legal_actions_of_card(player, id)
            .into_iter()
            .find(|a| matches!(a, Action::Activate { .. }))?;
        Some((cost, n, a))
    });
    let extra_cost = p.and_then(|p| p.chain)
        .filter(|c| c.event=="nonland" && c.target=="Mana" && c.cost!="T")
        .map(|c| c.cost.split_whitespace().map(|s| match s {
            "Sac<1/CARDNAME>" => "牺牲此牌".to_owned(),
            "PayLife<1>" => "支付1点生命".to_owned(),
            "PayLife<2>" => "支付2点生命".to_owned(),
            _ => format!("{{{s}}}"),
        }).collect::<Vec<_>>().join("，"));
    let vehicle = p.is_some_and(|p| p.chain.is_some_and(|c| c.target=="Crew"
        || c.event=="play_entry" && g.crew_need(id).is_some()));
    // An eternalized copy still has both mana abilities. Keep the four-mana
    // choice in an ability dialog, not a picker for single mana symbols.
    let ferocious = abilities.len() > 1 && CARDS.binary_search_by_key(
        &g.obj(id).card.name.as_str(), |card|card.name
    ).is_ok_and(|i| CARDS[i].chain.is_some_and(|c| c.target=="Eternalize")
        && CARDS[i].script.contains("IsPresent$ Creature.YouCtrl+powerGE4"));
    let food = p.is_some_and(|p| matches!(p.name,"Golden Egg"|"Omni-Cheese Pizza"));
    let modes = p.is_some_and(|p| p.chain.is_some_and(|c| c.target=="ManaModes") ||
        matches!(p.name, "Conduit Pylons"|"Hidden Grotto"|"Surveillance Room"|"Crystal Grotto"|"Rumble Arena"));
    // Identity sources (e.g. Arcane Signet) have a single tap cost. The
    // legal mana actions already enumerate exactly the commander's colors.
    let complex = p.and_then(|p| p.chain).filter(|c| {
        matches!(c.event, "land_mana" | "costed_mana" | "timed_mana")
            || (c.event == "more_actions" && c.target != "Identity")
    });
    let arena = p.is_some_and(|p|p.name=="Arena of Glory");
    let vivid = p.is_some_and(|p| p.script.contains("K:etbCounter:CHARGE:2") && p.script.contains("A:AB$ Mana | Cost$ T SubCounter<1/CHARGE> | Produced$ Any"));
    let stronghold = p.is_some_and(|p|p.name=="A-Bretagard Stronghold")
        && g.legal_actions_of_card(player,id).iter().any(|a|matches!(a,Action::Activate{..}));
    let detailed = stronghold || vivid || arena || ferocious || draw.is_some() || risk.is_some() || extra_cost.is_some() || vehicle || modes || complex.is_some();
    m.message = if detailed || food {
        "getAbilityToPlay"
    } else {
        "ManaColor"
    }
    .into();
    for action in g.legal_mana_actions(player, &|source| source == id) {
        let Action::ActivateMana { index, color, .. } = action else {
            return Err("未识别的产费动作".into());
        };
        let ability = &abilities[index];
        // SA appends granted abilities after the intrinsic and printed
        // ones. A granted tap ability has no entry in the printed cost list.
        if index >= printed_end {
            if let Some(output) = tap_mana_output(ability, &action) {
                let text = if detailed { format!("{{T}}：加{output}。") } else { output };
                m.push(format!("choice:{}", m.choices.len()), text, Answer::Submit(action));
                continue;
            }
        }
        if added != 0 && index < current {
            let ManaProduce::Color(basic) = ability.produce else { return Err("未识别基本地类别".into()); };
            let symbol = format!("{{{basic:?}}}");
            let text = if detailed { format!("{{T}}：加{symbol}。") } else { symbol };
            m.push(format!("choice:{}",m.choices.len()),text,Answer::Submit(action));
            continue;
        }
        let index = index - added;
        if let Some(c) = complex {
            let mode=c.cost.split(',').nth(index).ok_or("缺少产费方式")?;
            let price=c.trigger_texts.iter().find(|(key,_)|key.parse()==Ok(index)).ok_or("缺少费用说明")?.1;
            let out=c.ops[index].0;
            if c.event=="land_mana" && c.target=="threshold" {
                let ManaProduce::Color(basic)=ability.produce else {return Err("未识别基本地类别".into())};
                m.push(format!("choice:{}",m.choices.len()),format!("{{T}}：加{{{basic:?}}}。"),Answer::Submit(action));
                continue;
            }
            if mode=="hybrid" {
                let symbols = if let Some(chosen) = color {
                    format!("{{{chosen:?}}}").repeat(2)
                } else {
                    out.split('/').nth(1).ok_or("缺少滤色组合")?.chars()
                        .map(|k|format!("{{{k}}}")).collect()
                };
                let reply = if color.is_some() { Answer::Submit(action) }
                    else { Answer::MixedMana(action,vec![1,1]) };
                m.push(format!("choice:{}",m.choices.len()),format!("{price}：加{symbols}。"),reply);
                continue;
            }
            if color.is_none() && c.target=="Lumber" {
                for red in 1..=2 {
                    let symbols="{R}".repeat(red)+&"{G}".repeat(3-red);
                    m.push(format!("choice:{}",m.choices.len()),format!("{price}：加{symbols}。"),
                        Answer::MixedMana(action.clone(),vec![red as i32,3-red as i32]));
                }
                continue;
            }
            if color.is_none() && matches!(mode,"lesson"|"legendPair") {
                for (i,a) in "WUBRG".chars().enumerate() {
                    for (j,b) in "WUBRG".chars().enumerate().skip(i+1) {
                        let mut amounts=vec![0;5]; amounts[i]=1; amounts[j]=1;
                        m.push(format!("choice:{}",m.choices.len()),format!("{price}：加{{{a}}}{{{b}}}。"),
                            Answer::MixedMana(action.clone(),amounts));
                    }
                }
                continue;
            }
            let text=if matches!(mode,"mill"|"double"|"vivid") && (mode!="mill" || p.unwrap().name=="Charmed Pendant") {
                price.to_owned()
            } else {
                let symbols=if out.starts_with('*') || out.contains('/') {
                    format!("{{{:?}}}",color.ok_or("缺少法术力颜色")?).repeat(ability.amount as usize)
                } else {
                    out.chars().map(|k|format!("{{{k}}}")).collect()
                };
                format!("{price}：加{symbols}。")
            };
            m.push(format!("choice:{}",m.choices.len()),text,Answer::Submit(action));
            continue;
        }
        if color.is_none() && p.is_some_and(|x| x.script.contains("Produced$ Combo Any | Amount$ 2 |")) {
            // SA handles the five monochrome options as ordinary taps. Its
            // sixth action asks for an allocation. Offer each split once.
            for (i, a) in "WUBRG".chars().enumerate() {
                for (j, b) in "WUBRG".chars().enumerate().skip(i+1) {
                    let mut counts=vec![0;5];
                    counts[i]=1;
                    counts[j]=1;
                    m.push(format!("choice:{}",m.choices.len()), format!("{{{a}}}{{{b}}}"),
                        Answer::MixedMana(action.clone(), counts));
                }
            }
            continue;
        }
        // SA exposes the first color separately even for a fixed bundle.
        let output = if let Some(c) = p.and_then(|p|p.chain)
            .filter(|c| c.event=="nonland" && c.target=="Mana" && c.ops[0].0!="Any") {
            let (symbols, copies, _) = c.ops[0];
            symbols.repeat(copies as usize).chars().map(|s|format!("{{{s}}}")).collect::<String>()
        } else {
            match (color, &ability.produce) {
                (Some(c), _) => format!("{{{c:?}}}"),
                (None, ManaProduce::Color(c)) => format!("{{{c:?}}}"),
                (None, ManaProduce::Colorless) => "{C}".into(),
                _ => return Err("未识别的产费颜色".into()),
            }.repeat(ability.amount as usize)
        };
        let text = if food {
            format!("{{1}}，{{T}}，牺牲此神器：加{output}。")
        } else if vivid && index==1 {
            format!("{{T}}，移去一个充电指示物：加{output}。")
        } else if arena && index==1 {
            "{R}，{T}，耗竭此地：加{R}{R}。用此法术力施放的生物获得敏捷直到回合结束。".to_owned()
        } else if arena {
            "{T}：加{R}。".to_owned()
        } else if ferocious && ability.amount==4 {
            format!("凶猛 — {{T}}：加{output}。")
        } else if modes {
            let cost = p.unwrap().script.lines().filter_map(|l|l.strip_prefix("A:AB$ Mana | Cost$ "))
                .nth(index).and_then(|s|s.split_once(" | ")).ok_or("缺少产费方式")?.0;
            let price = match cost {
                "T" => "{T}", "1 T" => "{1}，{T}", "1" => "{1}", "1 G" => "{1}{G}",
                "Sac<1/CARDNAME>" => "牺牲此神器",
                _ => return Err("无法识别产费费用".into()),
            };
            format!("{price}：加{output}。")
        } else if let Some(price)=&extra_cost {
            format!("{price}：加{output}。")
        } else { match risk.and_then(|r| r.for_ability(index)) {
            Some(ManaRisk::LoseUnlessBlessed { .. }) => {
                format!("{{T}}：加{output}。你没有黄金城祝福，失去1点生命。")
            }
            Some(ManaRisk::PayLife) => format!("{{T}}: 支付1点生命，加{output}。"),
            Some(ManaRisk::Damage { amount, .. }) => {
                format!("{{T}}: 加{output}。此牌对你造成{amount}点伤害。")
            }
            _ if detailed => format!("{{T}}: 加{output}。"),
            _ => output,
        }};
        m.push(
            format!("choice:{}", m.choices.len()),
            text,
            Answer::Submit(action),
        );
    }
    if stronghold {
        let text = p.unwrap().copy_rules.lines().last().unwrap();
        m.push(format!("choice:{}",m.choices.len()),text,Answer::Aim(id,false));
    }
    if vehicle && p.is_some_and(|p|p.chain.is_some_and(|c|c.event=="play_entry")) {
        // The engine can offer several legal crew combinations. Expose one
        // payment picker, keeping independent activations on the same card.
        let mut crew_shown = false;
        for action in g.legal_actions_of_card(player,id) {
            let Action::Activate { ref choices,.. }=action else {continue};
            if !choices.tap.is_empty() {
                if crew_shown {continue;}
                crew_shown = true;
                let need=g.crew_need(id).unwrap();
                m.push(format!("choice:{}",m.choices.len()),format!("搭载{need}"),Answer::Pay(action));
            } else if let Some(line)=p.unwrap().copy_rules.lines().find(|line|line.contains("{E}") && line.contains('：')) {
                m.push(format!("choice:{}",m.choices.len()),line,Answer::Submit(action));
            } else {
                return Err("未识别的载具启动异能".into());
            }
        }
    } else if vehicle {
        if let Some(a) = g.legal_actions_of_card(player,id).into_iter().find(|a| matches!(a, Action::Activate{..})) {
            m.push(format!("choice:{}", m.choices.len()), p.unwrap().self_trigger, Answer::Pay(a));
        }
    }
    if food {
        if let Some(action)=g.legal_actions_of_card(player,id).into_iter().find(|a|matches!(a,Action::Activate{..})) {
            m.push(format!("choice:{}",m.choices.len()),"{2}，{T}，牺牲此神器：你获得3点生命。",Answer::Submit(action));
        }
    }
    if let Some((cost, n, action)) = draw {
        let noun = if p.is_some_and(|p| p.script.contains("Types:Land")) {
            "地"
        } else {
            "神器"
        };
        m.push(
            format!("choice:{}", m.choices.len()),
            format!("{cost}{{T}}: 牺牲此{noun}，{}", draw_text(n)),
            Answer::Submit(action),
        );
    }
    m.push("cancel", "取消", Answer::PermanentMenu(None));
    Ok(())
}

// Keep every prior choice (targets, alternate cost, X and selected cards).
// SA appends the counter payments to the end of the announced values.
// Multiple providers have the same effect, so one can receive the entire sum.
pub fn counter_payments(g:&Game, who:PlayerId, template:&Action)->Vec<Action>{
    let Action::Cast{card,choices}=template else{return vec![]};
    if choices.announced.is_empty() || (!choices.face_down &&
        !g.obj(*card).def.types.has(mtg_engine::card::CardType::Creature)){return vec![]}
    let n=g.battlefield.iter().filter(|&&id| g.obj(id).controller==who &&
        g.has_keyword(id,&mtg_engine::card::Keyword::PayAnyManaForCounters)).count();
    if n==0 || n>choices.announced.len(){return vec![]}
    let i=choices.announced.len()-n;
    let mut result=vec![];
    for extra in 0..=1000 {
        let mut c=choices.clone();
        c.announced[i..].fill(0);
        c.announced[i]=extra;
        let action=Action::Cast{card:*card,choices:c};
        if g.check_action(who,&action).is_err(){break}
        result.push(action);
    }
    result
}

// Ask after targets and other costs have been chosen. A selected Ritual
// stays in hand. The engine validates the combined mana cost and all targets.
// Each targeted splice adds one group after the original spell's targets.
// Validate prefixes with the engine, including the cumulative cost.
fn splice_action(action:&Action, cards:&[ObjectId], targets:&[Target])->Action {
    let mut a=action.clone();
    if let Action::Cast{choices,..}=&mut a {
        choices.splice=cards.to_vec();
        choices.targets.extend(targets.iter().map(|&t|vec![t]));
    }
    a
}

// Check the complete cast including sacrifice costs without committing any
// automatic picks. The player chooses actual Mountains after targeting.
fn splice_payable(g: &Game, player: PlayerId, cast: &Action) -> bool {
    let Action::Cast { card, choices } = cast else { return false };
    let stone = choices.splice.iter().filter(|&&id| matches!(g.obj(id).card.name.as_str(),"Torrent of Stone"|"Hundred-Talon Strike")).count();
    if stone == 0 { return g.check_action(player, cast).is_ok(); }
    let mut paid = choices.clone();
    for _ in 0..stone {
        let Some((pool, n)) = g.cost_pick_pool(player, cast, paid.cost_picks.len()) else { return false };
        let picks: Vec<_> = pool.into_iter().filter(|id| !paid.cost_picks.iter().flatten().any(|used| used == id)).take(n).collect();
        if picks.len() < n { return false; }
        paid.cost_picks.push(picks);
    }
    g.check_action(player, &Action::Cast { card: *card, choices: paid }).is_ok()
}

fn splice_options(g:&Game,player:PlayerId,action:&Action,cards:&[ObjectId],targets:&[Target])->Vec<Target> {
    let mut chosen=targets.to_vec();
    let mut options=vec![];
    for t in g.battlefield.iter().copied().map(Target::Object)
        .chain(g.players.iter().map(|p|Target::Player(p.id))) {
        chosen.push(t);
        if splice_payable(g,player,&splice_action(action,cards,&chosen)){options.push(t);}
        chosen.pop();
    }
    options
}

pub fn splice_pool(g:&Game,player:PlayerId,action:&Action)->Vec<ObjectId>{
    let Action::Cast{card,choices}=action else{return vec![]};
    // A cast returning from the Mountain payment menu already has its splice choices.
    if !choices.splice.is_empty() { return vec![]; }
    if !g.obj(*card).card.name.is_empty() && printing(&g.obj(*card).card.name).script.lines()
        .any(|line|line.starts_with("Types:") && line.split_whitespace().any(|t|t=="Arcane")) {
        return g.player(player).hand.iter().copied().filter(|&id|{
            if id==*card{return false}
            match g.obj(id).card.name.as_str(){
                "Desperate Ritual"|"Hideous Laughter"|"Evermind"=>g.check_action(player,&splice_action(action,&[id],&[])).is_ok(),
                "Glacial Ray"|"Strange Inversion"|"Consuming Vortex"|"Torrent of Stone"|"Hundred-Talon Strike"|"Kodama's Might"|"Lifted by Clouds"=>!splice_options(g,player,action,&[id],&[]).is_empty(),
                _=>false
            }
        }).collect();
    }
    vec![]
}

fn splice_menu(g:&Game,player:PlayerId,action:&Action,sel:&Selection,mut m:Menu)->Result<Menu,String>{
    let pool=splice_pool(g,player,action);
    let mut targets=sel.splice_targets.clone().unwrap_or_default();
    let mut n=0;
    let mut allowed=true;
    for (pos,&id) in sel.cards.iter().enumerate(){
        if matches!(g.obj(id).card.name.as_str(),"Desperate Ritual"|"Hideous Laughter"|"Evermind"){continue}
        if n==targets.len(){
            let options=splice_options(g,player,action,&sel.cards[..=pos],&targets);
            if sel.splice_targets.is_some() {
                m.kind="InputSelectTargets";
                m.message=format!("通联古咒：为{}选择目标。",object_name(g,id));
                for t in options {
                    let (k,text)=target_option(g,player,t)?;
                    m.push(k,text,Answer::SpliceTarget(Some(t)));
                }
                m.push("cancel","取消",Answer::HandMenu(None));
                return Ok(m)
            }
            let Some(&example)=options.first() else{allowed=false;break};
            targets.push(example);
        }
        n+=1;
    }
    let cast=splice_action(action,&sel.cards,&targets);
    if sel.splice_targets.is_some(){
        m.kind="InputSelectTargets";
        m.message="确认通联目标并施放。".into();
    }else{
        m.kind="InputSelectCardsFromList";
        let mut costs = Vec::new();
        for &id in &pool {
            let cost = match g.obj(id).card.name.as_str() {
                "Consuming Vortex" => "{3}{U}",
                "Torrent of Stone" => "牺牲两座山脉",
                "Hundred-Talon Strike"=>"横置一个白色生物",
                "Hideous Laughter"=>"{3}{B}{B}",
                "Kodama's Might"=>"{G}",
                "Lifted by Clouds"|"Evermind"=>"{1}{U}",
                _ => "{1}{R}",
            };
            let text = format!("{}：{}", printing(&g.obj(id).card.name).zh, cost);
            if !costs.contains(&text) { costs.push(text); }
        }
        m.message=format!("通联古咒：选择要展示的牌。{}。展示的牌留在手中。", costs.join("；"));
        m.tap_limit=Some(pool.len());
        m.card_choices(g,&pool,sel,pool.len());
    }
    if allowed && splice_payable(g,player,&cast){
        if n>0 && sel.splice_targets.is_none(){m.push("ok","选择目标",Answer::SpliceTarget(None));}
        else if sel.cards.iter().any(|&id| g.obj(id).card.name=="Hundred-Talon Strike"){
            m.push("ok","选择通联费用",Answer::Pay(cast));
        } else if sel.cards.iter().any(|&id| g.obj(id).card.name == "Torrent of Stone") {
            m.push("ok", "选择山脉", Answer::Pay(cast));
        } else{m.push("ok",if sel.cards.is_empty(){"不通联"}else{"确认通联"},Answer::Submit(cast));}
    }else{m.message.push_str(" 费用不足或没有合法目标。");}
    m.push("cancel","取消",Answer::HandMenu(None));
    Ok(m)
}

// Ability indices start at zero again on the transformed face.
fn active_mana_risk(g: &Game, who: PlayerId, id: ObjectId, p: &Printing) -> Option<ManaRisk> {
    if p.name == "Hawkins National Laboratory" {
        return (g.shows_back(id) || g.obj(id).card.name != p.name).then_some(ManaRisk::PayLife);
    }
    p.mana_risk.filter(|risk| !matches!(risk, ManaRisk::LoseUnlessBlessed { .. }) || !g.has_city_blessing(who))
}

fn mana_at_risk(g: &Game, who: PlayerId) -> i32 {
    g.battlefield.iter()
        .filter(|&&id| {
            let o = g.obj(id);
            // A token copy of a pain land still charges its controller.
            o.controller == who && !o.tapped
        })
        .filter_map(|&id| {
            let name = g.obj(id).card.name.as_str();
            let i = CARDS.binary_search_by_key(&name, |p| p.name).ok()?;
            active_mana_risk(g, who, id, &CARDS[i]).filter(|_| !g.characteristics(id).abilities_removed)
        })
        .map(ManaRisk::loss)
        .sum()
}

pub fn menu(g: &Game, sel: &Selection, undo_mana: bool) -> Result<Menu, String> {
    let mut menu = build_menu(g, sel, undo_mana)?;
    // Glance actions are enumerated before SA's final payment planner rejects
    // lethal automatic taps. Probe only low-life payments on a disposable game.
    // Manual taps, alternative-cost menus and pending decisions remain available.
    if let Decision::Priority { player } = g.pending() {
        let mut risk = None;
        menu.choices.retain(|choice| {
            let safe = |action: &Action, loss: i32| {
                let (Action::Cast { choices, .. } | Action::Activate { choices, .. }) = action
                    else { return true };
                loss == 0 || g.player(player).life > loss + 2 * choices.phyrexian_life as i32 + 2
                    || !matches!(crate::payment::submit(&mut g.clone(), player, action.clone()),
                        Err(mtg_engine::EngineError::Illegal(reason)) if reason.contains("自动付费要疼的生命"))
            };
            match &choice.answer {
                Answer::Submit(action @ (Action::Cast { .. } | Action::Activate { .. })) =>
                    safe(action, *risk.get_or_insert_with(|| mana_at_risk(g, player))),
                // Avoid an empty target prompt when every available payment would be lethal.
                Answer::Aim(card, _) => {
                    let loss = *risk.get_or_insert_with(|| mana_at_risk(g, player));
                    loss == 0 || g.player(player).life > loss + 2 ||
                        g.legal_actions_of_card(player, *card).iter().any(|a| safe(a, loss))
                }
                _ => true,
            }
        });
    }
    Ok(menu)
}

#[path = "levels_bridge.rs"]
pub(crate) mod levels_bridge;
#[path = "surge_menu.rs"]
mod surge_menu;
#[path = "stride_menu.rs"]
mod stride_menu;
#[path = "stride_hand.rs"]
mod stride_hand;
#[path = "confluence211.rs"]
mod confluence211;
fn build_menu(g: &Game, sel: &Selection, undo_mana: bool) -> Result<Menu, String> {
    let mut m = Menu {
        kind: "",
        bottom: 0,
        tap_limit: None,
        message: String::new(),
        choices: vec![],
    };
    if let Some((id, mana, loss)) = upkeep_loss(g) {
        m.kind = "InputConfirm";
        m.message = format!("{}\n是否支付{{{mana}}}？若不支付，{loss}此永久物。", object_name(g, id));
        m.push("yes", "支付", Answer::Submit(Action::yes(true)));
        m.push("no", "不支付", Answer::Submit(Action::yes(false)));
        return Ok(m);
    }
    if g.loki().is_some(){
        match g.pending(){
            Decision::PickTargets{source:Some(id),purpose:Purpose::TriggerTargets,options,player,min,max} if g.loki_board(id)=>{
                if min==1 && max==1{
                    m.kind="InputSelectTargets";
                    m.message="为洛基的诡计选择目标".into();
                    for t in options{
                        let (k,text)=target_option(g,player,t)?;
                        m.push(k,text,Answer::Submit(Action::PickTargets{targets:vec![t]}));
                    }
                }else{
                    m.kind="InputSelectCardsFromList";
                    m.message="每位对手至多选择一个目标".into();
                    let cards=options.iter().filter_map(|t|if let Target::Object(c)=*t{
                        (sel.cards.contains(&c)||!sel.cards.iter().any(|&o|g.obj(o).controller==g.obj(c).controller)).then_some(c)
                    }else{None}).collect::<Vec<_>>();
                    m.card_choices(g,&cards,sel,max);
                    if sel.cards.len()>=min{
                        m.push("ok","确认目标",Answer::Submit(Action::PickTargets{targets:sel.cards.iter().copied().map(Target::Object).collect()}));
                    }
                }
                return Ok(m);
            }
            Decision::PickOptions{source:Some(id),purpose:Purpose::ChooseEffect,..} if g.loki_board(id)=>{
                m.kind="ChooseOptions";
                m.message="选择洛基的诡计".into();
                for (i,(name,text,_)) in g.loki_tricks().filter(|t|!t.2).enumerate(){
                    m.push(format!("select:{i}"),format!("{name}　{text}"),Answer::LokiPick(Some(i)));
                }
                if let Some(i)=sel.loki_pick{
                    m.push("confirm-cards","确认选择",Answer::Submit(Action::PickOptions{picks:vec![i]}));
                    m.push("reset-cards","重新选择",Answer::LokiPick(None));
                }
                return Ok(m);
            }
            Decision::PickOptions{source:Some(id),purpose:Purpose::Optional,..} if g.loki_board(id)=>{
                m.kind="InputConfirm";
                m.message="改为弃一张瞬间或法术牌？".into();
                m.push("yes","是",Answer::Submit(Action::yes(true)));
                m.push("no","否",Answer::Submit(Action::yes(false)));
                return Ok(m);
            }
            _=>{}
        }
    }
    if g.ixalan_enabled(){
        match g.pending(){
            Decision::PickOptions{source:Some(id),purpose:Purpose::ChooseEffect,..} if g.ixalan_board(id)=>{
                m.kind="dialog";
                m.message=g.ixalan_prompt().into();
                for (i,label) in g.ixalan_choices().into_iter().enumerate(){
                    m.push(format!("choice:{i}"),label,Answer::Submit(Action::PickOptions{picks:vec![i]}));
                }
                return Ok(m);
            }
            Decision::PickOptions{source:Some(id),purpose:Purpose::Optional,..} if g.ixalan_board(id)=>{
                m.kind="InputConfirm";
                m.message=g.ixalan_prompt().into();
                m.push("yes","是",Answer::Submit(Action::yes(true)));
                m.push("no","否",Answer::Submit(Action::yes(false)));
                return Ok(m);
            }
            _=>{}
        }
    }
    if g.pizza_enabled(){
        match g.pending(){
            Decision::PickOptions{source:Some(id),purpose:Purpose::Optional,..} if g.pizza_card(id)=>{
                m.kind="InputConfirm";m.message=g.pizza_prompt().into();
                m.push("yes","是",Answer::Submit(Action::yes(true)));
                m.push("no","否",Answer::Submit(Action::yes(false)));
                return Ok(m);
            }
            Decision::Priority{player} if sel.permanent.is_some_and(|id|g.pizza_card(id))=>{
                let src=sel.permanent.unwrap();
                m.kind="dialog";m.message="选择神秘披萨的异能".into();
                for a in g.legal_actions_of_card(player,src){
                    if let Action::Activate{..}=a {
                        let equip=single_target(&a).is_some();
                        let key=if equip{"pizza:equip"}else{"pizza:eat"};
                        if m.choices.iter().any(|c|c.key==key){continue;}
                        if equip{m.push(key,"佩带{1}",Answer::Aim(src,false));}
                        else{m.push(key,"{2}，{T}，将此食品置于披萨牌库底：你获得3点生命。",Answer::Submit(a));}
                    }
                }
                m.push("cancel","取消",Answer::PermanentMenu(None));
                return Ok(m);
            }
            _=>{}
        }
    }
    if g.clans_enabled() {
        match g.pending() {
            Decision::PickOptions{source:Some(id),purpose:Purpose::ChooseEffect,..} if g.clan_board(id)=>{
                m.kind="dialog";
                m.message="选择氏族".into();
                for i in 0..5 {m.push(format!("choice:{i}"),g.clan_choice(i),Answer::Submit(Action::PickOptions{picks:vec![i]}));}
                return Ok(m);
            }
            Decision::PickOptions{source:Some(id),purpose:Purpose::Endure,..} if g.clan_board(id)=>{
                m.kind="dialog";
                m.message="坚忍3".into();
                m.push("choice:0","在龙上放置三个+1/+1指示物",Answer::Submit(Action::PickOptions{picks:vec![0]}));
                m.push("choice:1","派出一个3/3白色精怪",Answer::Submit(Action::PickOptions{picks:vec![1]}));
                return Ok(m);
            }
            Decision::Priority{player} if sel.permanent.is_some_and(|id|g.clan_board(id))=>{
                let src=sel.permanent.unwrap();
                m.kind="dialog";
                m.message=g.clan_status(player);
                for a in g.legal_actions_of_card(player,src){
                    if let Action::Activate{index,..}=a {
                        let key=format!("clan:{index}");
                        if m.choices.iter().any(|c|c.key==key){continue;}
                        let answer=if Some(index)==clan_target(g,src){Answer::Aim(src,false)}else{Answer::Submit(a)};
                        m.push(key,g.clan_label(player,index),answer);
                    }
                }
                m.push("cancel","取消",Answer::PermanentMenu(None));
                return Ok(m);
            }
            _=>{}
        }
    }
    if g.frontier_enabled() {
        match g.pending() {
            Decision::PickOptions{source:Some(id),purpose:Purpose::ChooseEffect,..} if g.frontier_board(id)=>{
                m.kind="dialog";
                m.message=format!("放置第{}枚赏金",g.placing_bounty());
                for i in 0..5 { m.push(format!("location:{i}"),g.location_text(i),Answer::Submit(Action::PickOptions{picks:vec![i]})); }
                return Ok(m);
            }
            Decision::Priority{player} if sel.permanent.is_some_and(|id|g.frontier_board(id))=>{
                let src=sel.permanent.unwrap();
                m.kind="dialog";
                m.message=if g.wanted(player)==0 {"选择抢劫地点".into()}else{format!("移去赏金（现有{}枚）",g.wanted(player))};
                for a in g.legal_actions_of_card(player,src) {
                    if let Action::Activate{index,ref choices,..}=a {
                        let key=if index==5 {format!("pay:{}",choices.x)}else{format!("rob:{index}")};
                        if m.choices.iter().any(|c|c.key==key){continue;}
                        let text=if index==5 {format!("支付{{{}}}，移去{}枚赏金",choices.x,choices.x.min(g.wanted(player) as u32))}
                            else {format!("抢劫{}",g.location_text(index))};
                        let answer=if index==4 && g.bounty(4)>0 {Answer::Aim(src,false)} else {Answer::Submit(a)};
                        m.push(key,text,answer);
                    }
                }
                m.push("cancel","取消",Answer::PermanentMenu(None));
                return Ok(m);
            }
            _=>{}
        }
    }
    if g.rings_enabled() {
        match g.pending() {
            Decision::PickOptions { source:Some(id), player, purpose:Purpose::ChooseEffect, .. } if g.party_name(id).is_some() => {
                let (label, options) = g.ring_choices(player);
                m.kind="dialog";
                m.message=label.into();
                for (i,text) in options.into_iter().enumerate() {
                    m.push(format!("choice:{i}"), text, Answer::Submit(Action::PickOptions{picks:vec![i]}));
                }
                return Ok(m);
            }
            Decision::PickOptions { source:Some(id), purpose:Purpose::Optional, .. } if g.party_name(id).is_some() => {
                m.kind="InputConfirm";
                m.message="是否支付{2}解除诱惑？若支付，每位对手抓一张牌，你本回合不能再选戒。".into();
                m.push("yes","是",Answer::Submit(Action::yes(true)));
                m.push("no","否",Answer::Submit(Action::yes(false)));
                return Ok(m);
            }
            Decision::PickTargets {source:Some(id),purpose:Purpose::TriggerTargets,options,min:0,max:1,player}
                if g.party_name(id).is_some() => {
                m.kind="InputSelectTargets";
                m.message=g.faction_boon(g.obj(id).owner).into();
                for target in options {
                    let (key,text)=target_option(g,player,target)?;
                    m.push(key,text,Answer::Submit(Action::PickTargets{targets:vec![target]}));
                }
                m.push("ok","不选择目标",Answer::Submit(Action::PickTargets{targets:vec![]}));
                return Ok(m);
            }
            _ => {}
        }
    }
    if let Decision::PickOptions { purpose: Purpose::PlanarResult, options, min: 1, max: 1, .. } = g.pending() {
        m.kind = "dialog";
        m.message = "选择要保留的时空骰结果".into();
        for (i, face) in options.into_iter().enumerate() {
            let label = match face {
                Opt::Mode(0) => "空白",
                Opt::Mode(1) => "混沌",
                Opt::Mode(2) => "时空行走",
                _ => return Err("未知时空骰结果".into()),
            };
            m.push(format!("choice:{i}"), label, Answer::Submit(Action::PickOptions { picks: vec![i] }));
        }
        return Ok(m);
    }
    if expedition::choice(g,sel,&mut m)? { return Ok(m); }
    if modes_live::opening(g,&mut m)? { return Ok(m); }
    if confluence211::fill(g, sel, &mut m)? { return Ok(m); }
    // Riot can be granted as the permanent enters. Looking at the printed
    // keywords misses Rhythm of the Wild and copies of creatures with Riot.
    if let Decision::PickOptions {source:Some(id), purpose:Purpose::ChooseEffect, options, min:1,max:1,..} = g.pending() {
        if options == [Opt::Mode(0), Opt::Mode(1)]
            && g.has_keyword(id, &mtg_engine::card::Keyword::Riot)
            && g.resolving.as_ref().is_none_or(|r| r.item.ctx.replaced == Some(id)) {
            m.kind = "InputConfirm";
            m.message = format!("{}\n是否令此生物带着一个+1/+1指示物进场？若否，它获得敏捷。",object_name(g,id));
            m.push("yes","放置指示物",Answer::Submit(Action::PickOptions{picks:vec![0]}));
            m.push("no","获得敏捷",Answer::Submit(Action::PickOptions{picks:vec![1]}));
            return Ok(m);
        }
    }
    if let Some(id) = entry_followup::source(g) {
        if !matches!(g.pending(),Decision::Arrange{..}) {
            entry_followup::fill(g,id,sel,&mut m)?;
            return Ok(m)
        }
    }
    if let Some(id) = entry_choice::source(g) {
        entry_choice::fill(g,id,sel,&mut m)?;
        levels_bridge::target_prompt(g,id,&mut m);
        return Ok(m);
    }
    match g.pending() {
        Decision::PickTargets {
            player, purpose: Purpose::AttackDefender, options, min: 1, max: 1, ..
        } => {
            // An entering attacker must choose one defender during resolution.
            m.kind = "InputSelectTargets";
            m.message = "请选择进场生物要攻击的对象。".into();
            for target in options {
                let (key, label) = target_option(g, player, target)?;
                m.push(key, label, Answer::Submit(Action::PickTargets { targets: vec![target] }));
            }
        }
        Decision::PickTargets {player,source:Some(id),purpose:Purpose::ChoosePlayer,options,min:1,max:1}
            if g.obj(id).card.name=="1996 World Champion" => {
            m.kind="InputSelectTargets";
            m.message="选择目标对手。冠军的力量与防御力等于该牌手的生命总值。".into();
            for t in options {
                let (key,text)=target_option(g,player,t)?;
                m.push(key,text,Answer::Submit(Action::PickTargets{targets:vec![t]}));
            }
        }
        Decision::Priority { player } => {
            let omni = g.mem.command.iter().any(|&id| g.obj(id).controller == player && g.obj(id).card.name == "全知全能徽记");
            if let Some(id) = sel.hand_menu.filter(|&id| (g.obj(id).zone == Zone::Hand
                && (omni || try_printing(&g.obj(id).card.name).is_some_and(|p| p.alternate)))
                || stride_hand::blitz_choice(g,player,id)) {
                if stride_hand::draft_costs(g,player,id,&mut m) { return Ok(m); }
            }
            if modes_live::amount(g,player,sel,&mut m)? {return Ok(m);}
            if table_live::priority(g,player,sel,&mut m)? { return Ok(m); }
            if stride_menu::fill(g,player,sel,&mut m)? {return Ok(m)}
            if stride_hand::fill(g,player,sel,&mut m)? {return Ok(m)}
            if levels_bridge::fill(g,player,sel,&mut m)? {return Ok(m)}
            if surge_menu::fill(g,player,sel,&mut m)? {return Ok(m)}
            if let Some(path) = &sel.cast_path {
                cast_path::fill(g, player, path, &mut m)?;
                return Ok(m);
            }
            if let Some(action)=&sel.splice {
                return splice_menu(g,player,action,sel,m);
            }
            if !sel.extra_mana.is_empty(){
                m.kind="dialog";
                m.message="盟会韵集：选择额外支付的法术力。每支付一点，便多带一个+1/+1指示物进战场。".into();
                for (n,action) in sel.extra_mana.iter().enumerate(){
                    m.push(format!("choice:{n}"),n.to_string(),Answer::Submit(action.clone()));
                }
                m.push("cancel","取消",Answer::HandMenu(None));
                return Ok(m);
            }
            if let Some(window)=g.cast_window() {
                let card=window.card;
                let p=printing(&g.obj(card).card.name);
                if defeated_siege(g) == Some(card) && sel.aiming.is_none()
                    && sel.variable.is_none() && sel.payment.is_none() && sel.hand_menu.is_none() {
                    let back = reverse(p, "ReverseName").ok_or("缺少战役背面牌名")?;
                    if let Some(a) = siege_cast(g, player, card) {
                        m.kind = "InputConfirm";
                        m.message = format!("「{}」失守。是否从放逐区施放「{back}」且不支付其法术力费用？", p.zh);
                        let cast = if p.name == "Invasion of Alara" {
                            Answer::AimAmount(a)
                        } else {
                            cast_answer(g, a, false)
                        };
                        m.push("yes", "施放", cast);
                        m.push("no", "不施放", Answer::Submit(Action::Pass));
                    } else {
                        m.kind = "dialog";
                        m.message = format!("「{}」失守。当前无法施放「{back}」，此牌留在放逐区。", p.zh);
                        m.push("no", "继续", Answer::Submit(Action::Pass));
                    }
                    return Ok(m);
                }
                if (g.temur_window(card) || g.ixalan_offer(card) || g.clans_enabled() && window.decline_to==Some(Zone::Hand) && g.obj(card).zone==Zone::Exile)
                    && sel.aiming.is_none() && sel.variable.is_none() && sel.payment.is_none() && sel.hand_menu.is_none() {
                    m.kind="InputConfirm";
                    m.message=if g.ixalan_offer(card){format!("远古祖神：是否额外弃一张牌并支付费用，从坟墓场施放{}？",p.zh)} else if g.temur_window(card) {format!("铁木尔：是否从坟墓场施放{}？",p.zh)}
                        else {format!("倾探：是否免费施放{}？若不施放则置于手上。",p.zh)};
                    if let Some(a)=g.legal_actions_of_card(player,card).into_iter().find(|a|matches!(a,Action::Cast{..})){
                        m.push("yes","施放",cast_answer(g,a,false));
                    }
                    m.push("no","不施放",Answer::Submit(Action::Pass));
                    return Ok(m);
                }
                if matches!(p.name,"Banishing Stroke"|"Reforge the Soul"|"Temporal Mastery"|"Thunderous Wrath")
                    && g.obj(card).zone==Zone::Hand && sel.aiming.is_none() {
                    let price=p.script.lines().find_map(|line|line.strip_prefix("K:Miracle:")).ok_or("缺少奇迹费用")?;
                    m.kind="InputConfirm";
                    m.message=format!("奇迹 · 是否支付{}施放{}？",cost_symbols(price),p.zh);
                    if let Some(action)=g.legal_actions_of_card(player,card).into_iter().find(|a|matches!(a,Action::Cast{choices,..} if choices.alt.is_some())){
                        m.push("yes","施放",cast_answer(g,action,false));
                    }
                    m.push("no","不施放",Answer::Submit(Action::Pass));
                    return Ok(m);
                }
                if p.chain.is_some_and(|c|c.target=="MiracleSquad") && sel.variable.is_none() && window.decline_to.is_none() {
                    m.kind="InputConfirm";
                    m.message="奇迹：是否支付{1}{W}施放风天使？还可以额外支付小队费用。".into();
                    if let Some(action)=g.legal_actions_of_card(player,card).into_iter().find(|a|matches!(a,Action::Cast{..})){
                        m.push("yes","施放",Answer::ChooseAmount(action));
                    }
                    m.push("no","不施放",Answer::Submit(Action::Pass));
                    return Ok(m);
                }
                if window.decline_to.is_none() && g.obj(card).zone==Zone::Exile && (p.script.contains("\nK:Rebound\n") || g.clan_returns(card) || g.ixalan_returns(card))
                    && sel.aiming.is_none() && sel.variable.is_none() && sel.payment.is_none() && sel.hand_menu.is_none() {
                    m.kind="InputConfirm";
                    m.message=if let Some(action)=g.legal_actions_of_card(player,card).into_iter()
                        .find(|a|matches!(a,Action::Cast{card:id,..} if *id==card)) {
                        m.push("yes","施放",cast_answer(g,action,false));
                        format!("反弹：是否从放逐区免费施放{}？",p.zh)
                    } else {
                        format!("反弹：目前无法施放{}，此牌留在放逐区。",p.zh)
                    };
                    m.push("no","不施放",Answer::Submit(Action::Pass));
                    return Ok(m);
                }
                // Resolve the revealed card's actual casting decisions before reopening the offer.
                if window.decline_to==Some(Zone::Library) {
                    if sel.aiming.is_none() && sel.variable.is_none() && sel.payment.is_none() && sel.hand_menu.is_none() {
                        m.kind="InputConfirm";
                        let free=g.legal_actions_of_card(player,card).into_iter()
                            .find(|a|matches!(a,Action::Cast{card:id,..} if *id==card));
                        m.message=if let Some(action)=free {
                            m.push("yes","施放",cast_answer(g,action,false));
                            format!("倾曳：是否免费施放{}？",p.zh)
                        }else{
                            format!("倾曳：无法施放{}，将其置于牌库底。",p.zh)
                        };
                        m.push("no","不施放",Answer::Submit(Action::Pass));
                        return Ok(m);
                    }
                } else if let Some(cost)=stride_hand::madness_cost(p).filter(|_|sel.aiming.is_none()) {
                    m.kind="InputConfirm";
                    let cast=g.legal_actions_of_card(player,card).into_iter()
                        .find(|a|matches!(a,Action::Cast{card:id,..} if *id==card));
                    m.message=if let Some(action)=cast {
                        // Only reopen targeting when the madness cast needs a target.
                        // A non-targeted cast already carries its legal alternative payment.
                        let answer=if single_target(&action).is_some() {
                            cast_answer(g,action,false)
                        } else {
                            Answer::Submit(action)
                        };
                        m.push("yes","施放",answer);
                        let mana=cost_symbols(cost);
                        format!("疯魔：是否支付{mana}从放逐区施放{}？",p.zh)
                    } else {
                        format!("无法支付疯魔费用，将{}置入坟墓场。",p.zh)
                    };
                    m.push("no","置入坟墓场",Answer::Submit(Action::Pass));
                    return Ok(m);
                }
                if window.decline_to!=Some(Zone::Library) && stride_hand::suspend(p) && sel.aiming.is_none() {
                    let free=g.legal_actions_of_card(player,card).into_iter()
                        .find(|a|matches!(a,Action::Cast{card:id,..} if *id==card))
                        .ok_or("未找到延缓施放动作")?;
                    m.kind="InputConfirm";
                    m.message=format!("延缓：是否从放逐区施放{}且不支付其法术力费用？若否，此牌留在放逐区。",p.zh);
                    m.push("yes","施放",cast_answer(g,free,false));
                    m.push("no","不施放",Answer::Submit(Action::Pass));
                    return Ok(m);
                }
            }
            if let Some(action) = &sel.variable {
                if let Action::Cast{card,choices}=action {
                    if defeated_siege(g) == Some(*card) && g.obj(*card).card.name == "Invasion of Alara" {
                        maelstrom_targets(g, player, action, &sel.new_targets, &mut m)?;
                        return Ok(m);
                    }
                    if g.obj(*card).card.name=="Hela's Arcanum" {
                        arcanum(g,player,*card,choices,&mut m)?;
                        return Ok(m)
                    }
                }
                if matches!(action,Action::Cast{card,..} if variable_targets(g,*card)){
                    if sel.aiming.is_some(){select_variable_targets(g,player,action,sel,&mut m)?;}
                    else {choose_amount(g,player,action,&mut m)?;}
                } else if sel.aiming.is_some() {
                    aim_amount(g, player, action, &mut m)?;
                } else {
                    choose_amount(g, player, action, &mut m)?;
                }
                return Ok(m);
            }
            if let Some(action) = &sel.payment {
                choose_cost(g, player, action, sel, &mut m)?;
                return Ok(m);
            }
            if let Some(card) = sel.hand_menu {
                hand_actions(g, player, card, &mut m)?;
                return Ok(m);
            }
            if let Some(source) = sel.permanent {
                if aligned_actions(&g.obj(source).card.name) {
                    rochester_menu(g,player,source,sel,&mut m)?;
                    return Ok(m);
                }
                if split_bridge::room(g,source) {
                    split_bridge::unlock(g,player,source,&mut m)?;
                    return Ok(m);
                }
                if g.obj(source).token && g.obj(source).card.name == "Jace Token" {
                    let spec = mtgb_sa::token_specs().find(|t| t.key == "u_empower").ok_or("缺少杰斯衍生物模板")?;
                    m.kind = "dialog";
                    m.message = "getAbilityToPlay".into();
                    for action in g.legal_actions_of_card(player, source) {
                        let Action::Activate { index, .. } = action else { continue };
                        let text = spec.rule.lines().nth(index).ok_or("缺少杰斯忠诚异能说明")?;
                        m.push(format!("choice:{index}"), text, Answer::Submit(action));
                    }
                    m.push("cancel", "取消", Answer::PermanentMenu(None));
                    return Ok(m);
                }
                if matches!(g.obj(source).card.name.as_str(),"Ring of Evos Isle"|"Ring of Xathrid") {
                    m.kind="dialog";
                    m.message="getAbilityToPlay".into();
                    for action in g.legal_actions_of_card(player,source) {
                        if !matches!(action, Action::Activate{..}) {continue;}
                        if single_target(&action).is_some() {
                            if !m.choices.iter().any(|v|v.key=="choice:1") {
                                m.push("choice:1","佩带{1}",Answer::Aim(source,false));
                            }
                        } else {
                            m.push("choice:0",if g.obj(source).card.name=="Ring of Xathrid" {"{2}：重生佩带此武具的生物。"} else {"{2}：佩带此武具的生物获得辟邪直到回合结束。"},Answer::Submit(action));
                        }
                    }
                    m.push("cancel","取消",Answer::PermanentMenu(None));
                    return Ok(m);
                }
                if !g.obj(source).token && mana_printing(g,source).is_some_and(|p|
                    p.chain.is_some_and(|c|c.event=="scenarios171") && p.script.contains("A:AB$ Mana ")
                    && !p.script.lines().any(|l|l.starts_with("A:AB$ ")&&!l.starts_with("A:AB$ Mana "))) {
                    choose_mana(g,player,source,&mut m)?;
                    return Ok(m);
                }
                if (!g.obj(source).token && printing(&g.obj(source).card.name).chain.is_some_and(|c|c.event=="scenarios171")) || matches!(g.obj(source).card.name.as_str(), MEMORY | SERVANT | "Foundry Champion" | COURT | GARRUK | "Oko, Lord of the Fae" | "Quintorius, Fate Splitter" | "The Darkhold") {
                    rochester_menu(g,player,source,sel,&mut m)?;
                    return Ok(m);
                }
                if matches!(g.obj(source).card.name.as_str(), RAVELER | HERO) {
                    walker(g, player, source, false, &mut m)?;
                    return Ok(m);
                }
                if matches!(g.obj(source).card.name.as_str(),"Trespassing Souleater"|"Immolating Souleater"|"Insatiable Souleater"|"Pestilent Souleater") {
                    let p=printing(&g.obj(source).card.name);
                    let (symbol,text)=match p.name {
                        "Immolating Souleater"=>("{R}",p.self_trigger),
                        "Insatiable Souleater"=>("{G}",p.self_trigger),
                        "Pestilent Souleater"=>("{B}",p.self_trigger),
                        _=>("{U}","本回合不能被阻挡。"),
                    };
                    m.kind="dialog";
                    m.message="getAbilityToPlay".into();
                    for action in g.legal_actions_of_card(player,source) {
                        if let Action::Activate{choices,..}=&action {
                            let price=match choices.phyrexian_life {
                                0=>symbol, 1=>"2 点生命", _=>return Err("非瑞克西亚费用错误".into()),
                            };
                            m.push(format!("choice:{}",choices.phyrexian_life),format!("支付 {price}：{text}"),Answer::Submit(action));
                        }
                    }
                    m.push("cancel","取消",Answer::PermanentMenu(None));
                    return Ok(m);
                }
                if g.obj(source).card.name == "Skinshifter" {
                    m.kind="dialog";
                    m.message="getAbilityToPlay".into();
                    let forms = ["成为 4/4 犀牛，获得践踏。", "成为 2/2 鸟，获得飞行。", "成为 0/8 植物。"];
                    for action in g.legal_actions_of_card(player,source) {
                        if let Action::Activate{choices,..}=&action {
                            let [mode] = choices.modes.as_slice() else {return Err("变貌师形态数量错误".into())};
                            let text=forms.get(*mode).ok_or("变貌师形态错误")?;
                            m.push(format!("choice:{mode}"),format!("{{G}}：直到回合结束，{text}"),Answer::Submit(action));
                        }
                    }
                    m.push("cancel","取消",Answer::PermanentMenu(None));
                    return Ok(m);
                }
                if g.obj(source).card.name==VICONIA {
                    m.kind="dialog";
                    m.message="getAbilityToPlay".into();
                    let mut offered=[false;2];
                    for a in g.legal_actions_of_card(player,source){
                        if !matches!(a,Action::Activate{..}){continue}
                        let targeted=single_target(&a).is_some();
                        let slot=usize::from(targeted);
                        if offered[slot]{continue}
                        offered[slot]=true;
                        if targeted{m.push("choice:1",VICONIA_EXILE,Answer::Aim(source,false));}
                        else{m.push("choice:0","精进{2}，弃一张有颜色的牌或具有基本地类别的地牌。",Answer::Pay(a));}
                    }
                    m.push("cancel","取消",Answer::PermanentMenu(None));
                    return Ok(m)
                }
                if g.obj(source).card.name == VACUUM {
                    vacuum_menu(g, player, source, &mut m)?;
                    return Ok(m);
                }
                choose_mana(g, player, source, &mut m)?;
                return Ok(m);
            }
            if let Some((card, alt)) = sel.aiming {
                if activation_range(g,card) {
                    aim_activation(g,player,card,sel,&mut m)?;
                } else if sel.loyalty_index.is_some() {
                    rochester_menu(g,player,card,sel,&mut m)?;
                } else if alt && matches!(g.obj(card).card.name.as_str(),"Coastal Discovery"|"Earthen Arms"|"Mire's Malice"|"Part the Waterveil") {
                    m.kind="InputSelectTargets";
                    m.message=match (g.obj(card).card.name.as_str(),sel.new_targets.is_empty()) {
                        ("Earthen Arms",true)=>"选择要放置两个+1/+1指示物的目标永久物。",
                        ("Mire's Malice",true)=>"选择目标对手。",
                        _=>"醒转 · 选择由你操控的目标地。",
                    }.into();
                    for a in g.legal_actions_of_card(player,card) {
                        let Action::Cast{choices,..}=&a else {continue};
                        if choices.alt.is_none(){continue}
                        let mut targets=choices.targets.iter().flatten().copied();
                        if !sel.new_targets.iter().all(|t|targets.next()==Some(*t)){continue}
                        let Some(t)=targets.next() else {continue};
                        let (key,text)=target_option(g,player,t)?;
                        if !m.choices.iter().any(|v|v.key==key) {
                            let answer=if targets.next().is_some(){Answer::PickNewTarget(t)}else{Answer::Submit(a)};
                            m.push(key,text,answer);
                        }
                    }
                    m.push("cancel","取消",Answer::HandMenu(None));
                } else if g.obj(card).card.name=="Clutch of Currents" && (alt || sel.first_target.is_some()) {
                    m.kind="InputSelectTargets";
                    m.message=if sel.first_target.is_some() {"醒转 3 · 选择由你操控的目标地。"} else {"选择要移回手上的目标生物。"}.into();
                    for a in g.legal_actions_of_card(player,card){
                        let Action::Cast{choices,..}=&a else{continue};
                        let [first,second]=choices.targets.as_slice() else{continue};
                        let ([Target::Object(c)],[Target::Object(land)])=(first.as_slice(),second.as_slice()) else{continue};
                        let target=if let Some(id)=sel.first_target {
                            if id!=*c {continue;}
                            *land
                        } else {*c};
                        let (key,text)=target_option(g,player,Target::Object(target))?;
                        if !m.choices.iter().any(|v|v.key==key) {
                            let answer=if sel.first_target.is_some(){Answer::Submit(a)}else{Answer::AimSecond(card,target)};
                            m.push(key,text,answer);
                        }
                    }
                    m.push("cancel","取消",Answer::HandMenu(None));
                } else if g.obj(card).card.name=="Press into Service" {
                    m.kind="InputSelectTargets";
                    let build=|id,others:Vec<Target>|Action::Cast{card,choices:mtg_engine::Choices{targets:vec![others,vec![Target::Object(id)]],..Default::default()}};
                    if let Some(first)=sel.first_target{
                        m.message="支援2，选择至多两个目标生物。".into();
                        for &id in &g.battlefield{
                            let t=Target::Object(id);
                            if sel.new_targets.contains(&t)||sel.new_targets.len()>=2{continue}
                            let mut v=sel.new_targets.clone();v.push(t);
                            if g.check_action(player,&build(first,v)).is_ok(){
                                let (k,label)=target_option(g,player,t)?;
                                m.push(k,label,Answer::PickNewTarget(t));
                            }
                        }
                        let a=build(first,sel.new_targets.clone());
                        if g.check_action(player,&a).is_ok(){m.push("ok","确认支援",Answer::Submit(a))}
                    }else{
                        m.message="选择要获得操控权的目标生物。".into();
                        for &id in &g.battlefield {
                            if g.check_action(player,&build(id,vec![])).is_ok(){
                                let (k,label)=target_option(g,player,Target::Object(id))?;
                                m.push(k,label,Answer::AimSecond(card,id));
                            }
                        }
                    }
                    m.push("cancel","取消",Answer::HandMenu(None));
                } else if !g.obj(card).token && pair_spell(printing(&g.obj(card).card.name)) {
                    aim_pair(g,player,card,sel.first_target,&mut m)?;
                } else {
                    aim(g, player, card, alt, &mut m)?;
                }
                return Ok(m);
            }
            m.kind = "InputPassPriority";
            let mut actions = g.legal_actions_glance(player);
            prepare_bridge::append(g,player,&mut actions);
            modes_live::special_actions(g,player,&mut actions,&mut m);
            // Multiple champions may be activated in the library. Their order
            // must not tell their owner which copy is nearest the top.
            let library_order = |a:&Action| match a {
                Action::Activate{source,..} if table_live::library_action(g,player,*source) => Some(source.0),
                _=>None,
            };
            if actions.iter().filter_map(library_order).nth(1).is_some() {
                actions.sort_by_key(library_order);
            }
            let mut mana_counts = HashMap::new();
            for a in &actions {
                if let Action::ActivateMana { source, .. } = a {
                    *mana_counts.entry(*source).or_insert(0) += 1;
                }
            }
            for a in actions {
                let (key, text) = match &a {
                    Action::Pass => ("ok".into(), "让过".into()),
                    Action::PlayLand { card, .. } | Action::Cast { card, .. } => {
                        (format!("card:{}", card.0 + 1), label(g, *card))
                    }
                    Action::ActivateMana { source, .. } => {
                        (format!("card:{}", source.0 + 1), prepare_bridge::channel(g,*source)
                            .map(|p| format!("{} · 支付1点生命，加{{C}}。",p.zh))
                            .unwrap_or_else(|| "产生法术力".into()))
                    }
                    Action::Activate { source, .. } => {
                        (format!("card:{}", source.0 + 1), label(g, *source))
                    }
                    _ => return Err("练习牌组出现未映射的优先权动作".into()),
                };
                if !m.choices.iter().any(|c| c.key == key) {
                    let frontier = match &a {
                        Action::Activate { source, .. } if g.pizza_card(*source) || g.frontier_board(*source) || g.clan_board(*source) => Some(*source),
                        _ => None,
                    };
                    let answer = if let Some(board) = frontier {
                        Answer::PermanentMenu(Some(board))
                    } else if matches!(&a, Action::Activate{source,..} if g.party_name(*source).is_some())
                        || matches!(&a,Action::ActivateMana{source,..} if g.obj(*source).card.name=="全知全能徽记") {
                        Answer::Submit(a)
                    } else if matches!(&a, Action::Cast {card,..} if stride_hand::blitz_choice(g,player,*card)) {
                        let Action::Cast {card,..}=a else { unreachable!() };
                        Answer::HandMenu(Some(card))
                    } else if matches!(&a, Action::Cast {card, choices} if omni && g.obj(*card).zone == Zone::Hand
                        && choices.alt.is_none() && !choices.face_down
                        && !split_bridge::split(g,*card) && !levels_bridge::hand(g,*card)
                        && mutate_bridge::price(printing(&g.obj(*card).card.name)).is_none()
                        && printing(&g.obj(*card).card.name).modal.is_none()) {
                        let Action::Cast {card,..}=a else { unreachable!() };
                        Answer::HandMenu(Some(card))
                    } else if let Some(answer)=table_live::answer(g,player,&a).or_else(||prepare_bridge::answer(g,&a)) { answer } else { match &a {
                        Action::Activate{source,index,..} if expedition::ninjutsu(g,*source,*index) =>
                            Answer::HandMenu(Some(*source)),
                        Action::Cast{card,..} if expedition::mutagen(g,*card)
                            && g.legal_actions_of_card(player,*card).iter().any(|a|matches!(a,Action::Cast{choices,..}
                                if choices.alt==Some(mtg_engine::decision::AltCast::Mutate))) =>
                            Answer::CastPath(cast_path::Path::new(*card)),
                        Action::Cast { card, choices } if choices.face.is_some()
                            && cast_path::vengeance(g, *card) => {
                            let mut path = cast_path::Path::new(*card);
                            path.side_spell = Some(true);
                            Answer::CastPath(path)
                        }
                        Action::Cast{card,choices} if g.obj(*card).zone==Zone::Graveyard
                            && choices.alt==Some(mtg_engine::decision::AltCast::Mutate) =>
                            Answer::CastPath(cast_path::Path::new(*card)),
                        Action::Cast{card,..} if split_bridge::split(g,*card) =>
                            Answer::CastPath(cast_path::Path::new(*card)),
                        Action::Activate { source, .. } | Action::ActivateMana { source, .. }
                            if !g.obj(*source).token && g.obj(*source).zone == Zone::Battlefield
                            && aligned_actions(&g.obj(*source).card.name)
                            && !g.obj(*source).form.face_down
                            && (g.obj(*source).card.name != "Liliana's Other Contract" || g.shows_back(*source))
                            && (g.obj(*source).card.name != "Hawkins National Laboratory" || !g.shows_back(*source))
                            && g.legal_actions_of_card(player,*source).iter().any(|a| matches!(a, Action::Activate { .. })) =>
                            Answer::PermanentMenu(Some(*source)),
                        Action::Activate{source,..} if split_bridge::room(g,*source) =>
                            Answer::PermanentMenu(Some(*source)),
                        Action::Cast{card,..} if stride_menu::bestow(g,*card) => Answer::HandMenu(Some(*card)),
                        Action::Cast{card,..}|Action::Activate{source:card,..}
                            if stride_hand::handles(g,player,*card) => Answer::HandMenu(Some(*card)),
                        Action::Activate{source,..} if stride_menu::reconfigure(g,*source) => Answer::PermanentMenu(Some(*source)),
                        Action::Cast{card,..}|Action::Activate{source:card,..}|Action::PlayLand{card,..}
                            if stride_menu::hand(g,*card) => Answer::HandMenu(Some(*card)),
                        Action::Activate{source,index,..}
                            if matches!(g.obj(*source).zone, Zone::Graveyard | Zone::Exile) && stride_menu::handles(g,*source) =>
                                Answer::AimLoyalty(*source,*index),
                        Action::Cast{card,..} if levels_bridge::hand(g,*card) => Answer::HandMenu(Some(*card)),
                        Action::ActivateMana{source,..}|Action::Activate{source,..}
                            if levels_bridge::permanent(g,*source) => Answer::PermanentMenu(Some(*source)),
                        Action::ActivateMana{source,..}|Action::Activate{source,..}
                            if surge_menu::handles(g,*source) => Answer::PermanentMenu(Some(*source)),
                        Action::Cast {card,..} | Action::PlayLand {card,..}
                            if g.obj(*card).zone == Zone::Hand
                            && cast_path::handles(printing(&g.obj(*card).card.name)) =>
                            Answer::CastPath(cast_path::Path::new(*card)),
                        Action::Cast{card,..} if g.obj(*card).card.name=="Hela's Arcanum" =>
                            Answer::ChooseAmount(Action::cast(*card,vec![])),
                        Action::Cast{card,..} | Action::Activate{source:card,..}
                            if g.obj(*card).zone==Zone::Hand && (matches!(g.obj(*card).card.name.as_str(),"Team Avatar"|"Wasteland Viper"|"Creative Outburst") ||
                                printing(&g.obj(*card).card.name).chain.is_some_and(|c|c.event=="bloodrush"))
                                && g.legal_actions_of_card(player,*card).iter().any(|a|matches!(a,Action::Activate{..})) =>
                            Answer::HandMenu(Some(*card)),
                        Action::PlayLand{card,..} | Action::Activate{source:card,..}
                            if g.obj(*card).zone==Zone::Hand && printing(&g.obj(*card).card.name).chain.is_some_and(|c|c.event=="channel")
                                && g.legal_actions_of_card(player,*card).iter().any(|a|matches!(a,Action::Activate{..})) =>
                            Answer::HandMenu(Some(*card)),
                        Action::ActivateMana{source:card,..} | Action::Cast{card,..}
                            if g.obj(*card).zone==Zone::Hand && printing(&g.obj(*card).card.name)
                                .chain.is_some_and(|c| c.event=="costed_mana" && c.cost=="guide") =>
                            Answer::HandMenu(Some(*card)),
                        Action::ActivateMana { source, .. } | Action::Activate{source,..}
                            if g.obj(*source).zone==Zone::Battlefield && !g.obj(*source).form.face_down
                            && mana_printing(g, *source).is_some_and(|p| {
                                (p.name=="A-Bretagard Stronghold" || p.draw_activation.is_some() || p.mana_risk.is_some()
                                    || p.chain.is_some_and(|c| c.target=="ManaModes" || matches!(c.event,"land_mana"|"costed_mana"|"timed_mana"|"more_actions"))
                                    || p.chain.is_some_and(|c| c.target=="Crew" && p.script.contains("A:AB$ Mana"))
                                    || p.chain.is_some_and(|c| c.event=="play_entry") && p.script.contains("A:AB$ ") && g.crew_need(*source).is_some()
                                    || p.chain.is_some_and(|c|c.event=="scenarios171") && p.script.contains("A:AB$ Mana ")
                                       && p.script.lines().any(|l|l.starts_with("A:AB$ ")&&!l.starts_with("A:AB$ Mana "))
                                    || p.chain.is_some_and(|c| c.event=="nonland" && c.target=="Mana"
                                        && (c.cost.contains("Sac<") || c.cost.contains("PayLife<"))))
                                    && !g.characteristics(*source).abilities_removed
                            }) => Answer::PermanentMenu(Some(*source)),
                        Action::Activate{source,..} | Action::ActivateMana{source,..}
                            if matches!(g.obj(*source).card.name.as_str(),"Foundry Champion"|"Golden Egg"|"Omni-Cheese Pizza") =>
                            Answer::PermanentMenu(Some(*source)),
                        Action::ActivateMana { source, .. } if mana_counts[source] > 1 => {
                            Answer::PermanentMenu(Some(*source))
                        }
                        Action::PlayLand{card,..} | Action::Cast{card,..}
                            if printing(&g.obj(*card).card.name).modal.is_some_and(|land|
                                land.both_legal(&g.legal_actions_of_card(player,*card))) =>
                                Answer::HandMenu(Some(*card)),
                        Action::Cast { card, .. }
                        | Action::PlayLand { card, .. }
                        | Action::Activate { source: card, .. }
                            if g.obj(*card).zone == Zone::Hand
                                && (g.obj(*card).card.name=="Tolaria West" || cycling::available(printing(&g.obj(*card).card.name).script)
                                    || printing(&g.obj(*card).card.name).chain.is_some_and(|c|matches!(c.target,"Suspend"|"Foretell"|"Plot"|"Reinforce"|"Ninjutsu"|"Transmute")))
                                && (matches!(a, Action::Activate { .. })
                                    || g.legal_actions_of_card(player, *card).iter().any(
                                        |action| matches!(action, Action::Activate { .. }),
                                    )) =>
                        {
                            Answer::HandMenu(Some(*card))
                        }
                        Action::Cast { card,.. } if g.obj(*card).zone==Zone::Hand
                            && printing(&g.obj(*card).card.name).chain.is_some_and(|c|matches!(c.target,"Kicker"|"Blitz"|"Assist"))
                            && g.legal_actions_of_card(player,*card).iter().any(|a|matches!(a,Action::Cast{choices,..} if choices.kicked || choices.alt.is_some() || choices.assist.is_some())) => Answer::HandMenu(Some(*card)),
                        Action::Cast { card, .. } if g.obj(*card).card.name=="Fortify"
                            || (g.obj(*card).zone == Zone::Hand && {
                                let p = printing(&g.obj(*card).card.name);
                                two_modes(p) || buyback_three(p)
                            }) => Answer::HandMenu(Some(*card)),
                        Action::Cast { card, .. } if phyrexian_price(printing(&g.obj(*card).card.name)).is_some() =>
                            Answer::HandMenu(Some(*card)),
                        Action::Cast { card, .. } if printing(&g.obj(*card).card.name).chain.is_some_and(|c|c.event=="extra_payment" || matches!(c.target,"Behold"|"EitherWard"))
                            && g.obj(*card).zone == Zone::Hand => Answer::HandMenu(Some(*card)),
                        Action::Cast { card, .. } if printing(&g.obj(*card).card.name).chain.is_some_and(|c|c.target=="Morph")
                            && g.legal_actions_of_card(player,*card).iter().any(|v|matches!(v,Action::Cast{choices,..} if choices.face_down)) => Answer::HandMenu(Some(*card)),
                        Action::Cast { card, .. } if (printing(&g.obj(*card).card.name).alternate
                            || g.obj(*card).zone==Zone::Hand && printing(&g.obj(*card).card.name).chain.is_some_and(|c|matches!(c.target,"Dash"|"Warp"|"Surge"|"Spectacle"|"WebSlinging"|"Freerunning")))
                            && g.legal_actions_of_card(player,*card).iter().any(|v|matches!(v,Action::Cast{choices,..} if choices.alt.is_some())) => Answer::HandMenu(Some(*card)),
                        Action::Activate {source,..} if g.obj(*source).token && g.obj(*source).card.name=="Jace Token" => Answer::PermanentMenu(Some(*source)),
                        Action::Activate {source,..} if !g.obj(*source).token && printing(&g.obj(*source).card.name).chain.is_some_and(|c|c.event=="scenarios171") => Answer::PermanentMenu(Some(*source)),
                        Action::Activate {source,..} if matches!(g.obj(*source).card.name.as_str(),VACUUM|RAVELER|HERO|MEMORY|SERVANT|COURT|GARRUK|"Oko, Lord of the Fae"|"Quintorius, Fate Splitter"|"The Darkhold"|"Ring of Evos Isle"|"Ring of Xathrid"|"Skinshifter"|"Trespassing Souleater"|"Immolating Souleater"|"Insatiable Souleater"|"Pestilent Souleater") => Answer::PermanentMenu(Some(*source)),
                        Action::Activate{source,..} if !g.obj(*source).token && printing(&g.obj(*source).card.name).chain.is_some_and(|c|matches!(c.target,"spend_weft"|"spend_basket"|"spend_evangel"))=>Answer::ChooseAmount(a),
                        Action::Activate{source,..} if !g.obj(*source).token && printing(&g.obj(*source).card.name).chain.is_some_and(|c|c.target=="spend_altar")=>{
                            let mut pending=a;
                            if let Action::Activate{choices,..}=&mut pending{
                                choices.discard.clear();choices.sacrifice.clear();choices.cost_picks.clear();
                            }
                            Answer::Pay(pending)
                        }
                        Action::Activate{source,..} if g.obj(*source).card.name=="Joraga Auxiliary" || blood_draw(g,&a)=>Answer::Pay(a),
                        Action::Activate{source,..} if g.obj(*source).card.name==VICONIA =>
                            Answer::PermanentMenu(Some(*source)),
                        Action::Activate { source, .. } if activation_range(g,*source) || single_target(&a).is_some() =>
                            Answer::Aim(*source, false),
                        Action::Cast { card,choices } if choices.flashback && g.obj(*card).card.name=="Molten Note" => cast_answer(g,a,false),
                        Action::Cast { card,.. } if variable_cost(g,*card) || matches!(g.obj(*card).card.name.as_str(),"Corpse Cobble"|"Devastating Dreams"|"Midlife Upgrade") || replicate(g,*card) || squad(g,*card) => Answer::ChooseAmount(a),
                        Action::Cast { .. } | Action::Activate { .. } => cast_answer(g,a,false),
                        _ => Answer::Submit(a),
                    }};
                    m.push(key, text, answer);
                }
            }
            if undo_mana {
                m.push("undo-mana", "撤回", Answer::UndoMana);
            }
        }
        Decision::PickOptions{purpose:Purpose::ChooseType,source:Some(id),options,min:1,max:1,..} if g.obj(id).card.name=="Banescale Serpent"=>{
            m.kind="dialog";m.message="选择对手牌库中数量最多的生物类别。".into();
            for (i,opt) in options.into_iter().enumerate(){
                let Opt::Subtype(kind)=opt else{return Err("无效的生物类别".into())};
                m.push(format!("choice:{i}"),review_subtypes::label(&kind),Answer::Submit(Action::PickOptions{picks:vec![i]}));
            }
        }
        Decision::PickOptions {
            purpose: order @ (Purpose::TriggerOrder | Purpose::ReplacementOrder),
            options,
            min,
            max,
            ..
        } if min == max && max == options.len() => {
            m.kind = "OrderAbilities";
            m.message = if order==Purpose::ReplacementOrder {"排列替代效果的应用顺序"} else {"排列结算顺序"}.into();
            for (index, opt) in options.into_iter().enumerate() {
                let Opt::Source(id) = opt else {
                    return Err("缺少触发异能来源".into());
                };
                m.push(
                    format!("order:{}", index + 1),
                    label(g, id),
                    Answer::TriggerTile(id),
                );
            }
            m.push("submit-order", "确认", Answer::OrderTriggers);
        }
        Decision::PickNumber {source:Some(id),purpose:Purpose::PayCost,min,max,..}
            if mana_printing(g,id).is_some_and(|p|p.script.contains("SubCounter<X/STORAGE>")) => {
            m.kind="dialog";
            m.message=format!("{}：选择移去多少个储存指示物。",object_name(g,id));
            for n in min..=max {
                m.push(format!("choice:{n}"),format!("移去 {n} 个"),Answer::Submit(Action::PickNumber{n}));
            }
        }
        Decision::PickNumber {source:Some(id),purpose:Purpose::PayCost,min,max,..}
            if matches!(g.obj(id).card.name.as_str(), "Flameblast Dragon" | "Wizard's Rockets") => {
            m.kind="dialog";
            m.message=if g.obj(id).card.name=="Wizard's Rockets" {
                "巫师焰火：选择要支付并转换的法术力数量。"
            } else { "爆焰巨龙：选择X的值，另需支付{R}。" }.into();
            for n in min..=max {
                m.push(format!("choice:{n}"),format!("X = {n}"),Answer::Submit(Action::PickNumber{n}));
            }
        }
        Decision::PickNumber {purpose:Purpose::Assist,min,max,source,..} => {
            m.kind="dialog";
            m.message=if source.is_some_and(|id|printing(&g.obj(id).card.name).copy_rules.contains("助力")) {
                "助力 · 选择替对手支付多少点通用法术力".into()
            } else { "协力 · 选择替对手支付多少点通用法术力".into() };
            for n in min..=max {
                m.push(format!("choice:{n}"),if n==0{"不支付".to_owned()}else{format!("支付 {{{n}}}")},Answer::Submit(Action::PickNumber{n}));
            }
        }
        Decision::PickNumber {
            source: Some(id),
            purpose: Purpose::ChooseNumber,
            min,
            max,
            ..
        } if matches!(g.obj(id).card.name.as_str(),"Wrath of the Skies"|"Suppression Ray") => {
            m.kind = "dialog";
            m.message = format!("{}：选择支付的能量（可用 {max}）",object_name(g,id));
            for n in min..=max {
                m.push(
                    format!("choice:{n}"),
                    n.to_string(),
                    Answer::Submit(Action::PickNumber { n }),
                );
            }
        }
        Decision::PickOptions { source: Some(id), purpose: Purpose::CommandZone, .. }
            if g.obj(id).zone == Zone::Command && g.seat.rules == Some(mtg_engine::seat::CommanderRules::BRAWL) => {
            // Protocol key used by the existing localized three-language commander dialog.
            m.kind = "InputConfirm";
            m.message = "Remove all perpetual modifications from your commander?".into();
            m.push("ok","清除永久改动",Answer::Submit(Action::PickOptions{picks:vec![0]}));
            m.push("cancel","保留永久改动",Answer::Submit(Action::PickOptions{picks:vec![1]}));
        }
        Decision::PickOptions { source: Some(id), purpose: Purpose::CommandZone, options, .. } => {
            m.kind = "dialog";
            m.message = format!("选择「{}」的去处", object_name(g,id));
            for (i, opt) in options.iter().enumerate() {
                let label = match opt {
                    Opt::Yes | Opt::Destination { zone: Zone::Command, .. } => "移回统帅区",
                    Opt::No if g.obj(id).zone == Zone::Graveyard => "留在坟墓场",
                    Opt::No => "留在放逐区",
                    Opt::Destination { zone: Zone::Hand, .. } => "移回手上",
                    Opt::Destination { zone: Zone::Library, pos: -1, .. } => "置于牌库底",
                    Opt::Destination { zone: Zone::Library, .. } => "置于牌库顶",
                    _ => return Err("无法识别的主将去处".into()),
                };
                m.push(format!("choice:{i}"),label,Answer::Submit(Action::PickOptions{picks:vec![i]}));
            }
        }
        Decision::PickOptions {source:Some(id),purpose:Purpose::CoinCall,options,min:1,max:1,..} if g.obj(id).card.name=="Molten Birth" && options.len()==2 => {
            m.kind="dialog";
            m.message="掷硬币，选择一个面".into();
            for (i,text) in ["正面","反面"].iter().enumerate(){
                m.push(format!("choice:{i}"),*text,Answer::Submit(Action::PickOptions{picks:vec![i]}));
            }
        }
        Decision::PickOptions{source:Some(id),purpose:Purpose::ManaColor,options,min:1,max:1,..} if g.obj(id).card.name=="Verdant Haven" => {
            m.kind="dialog";
            m.message="选择额外产生的一点法术力".into();
            for (i,opt) in options.iter().enumerate(){
                let Opt::Color(c)=opt else{return Err("无效的法术力颜色".into())};
                m.push(format!("choice:{i}"),format!("加{{{c:?}}}"),Answer::Submit(Action::PickOptions{picks:vec![i]}));
            }
        }
        Decision::PickOptions{source:Some(id),purpose:Purpose::ChooseColor|Purpose::ProtectionColor,options,min:1,max:1,..}
            if g.is_commander(id) || g.obj(id).card.layout==mtg_engine::card::Layout::Specialize || matches!(g.obj(id).card.name.as_str(),"Sejiri Shelter"|"Stave Off"|"Brave the Elements"|"Prismatic Strands") => {
            m.kind="dialog";
            m.message=if g.obj(id).card.name=="Prismatic Strands" {
                "选择一种颜色。本回合防止该色来源造成的所有伤害。"
            } else if matches!(g.obj(id).card.name.as_str(),"Sejiri Shelter"|"Stave Off"|"Brave the Elements") {"选择保护颜色"} else if g.is_commander(id) && g.obj(id).zone == Zone::Command {"选择主将颜色"} else {"选择精进颜色"}.into();
            for (i,opt) in options.into_iter().enumerate(){
                let Opt::Color(c)=opt else{return Err("无效的精进颜色".into())};
                use mtg_engine::mana::Color;
                let text=match c {Color::W=>"白色",Color::U=>"蓝色",Color::B=>"黑色",Color::R=>"红色",Color::G=>"绿色"};
                m.push(format!("choice:{i}"),text,Answer::Submit(Action::PickOptions{picks:vec![i]}));
            }
        }
        Decision::PickTargets{source:Some(id),purpose:Purpose::TriggerTargets,options,min,max,..}
            if matches!(g.obj(id).card.name.as_str(),"Relief Captain"|"Saddleback Lagac"|"Wurmskin Forger"|"Intrusive Packbeast"|"High-Speed Hoverbike"|"Angel of the Ruins") => {
            m.kind="InputSelectCardsFromList";
            m.message=printing(&g.obj(id).card.name).self_trigger.into();
            let cards=options.iter().filter_map(|t|if let Target::Object(id)=t{Some(*id)}else{None}).collect::<Vec<_>>();
            m.card_choices(g,&cards,sel,max);
            if sel.cards.len()>=min{
                m.push("ok","确认目标",Answer::Submit(Action::PickTargets{targets:sel.cards.iter().copied().map(Target::Object).collect()}));
            }
        }
        Decision::PickOptions{source:Some(id),purpose:Purpose::PayCost,options,..}
            if frontier_card(g,id)&&options==[Opt::Yes,Opt::No]=>{
            let p=printing(&g.obj(id).card.name);
            m.kind="InputConfirm";
            m.message=format!("{}\n{}\n是否支付？",p.zh,p.self_trigger);
            m.push("yes","支付",Answer::Submit(Action::PickOptions{picks:vec![0]}));
            m.push("no","不支付",Answer::Submit(Action::PickOptions{picks:vec![1]}));
        }
        Decision::PickOptions{source:Some(id),purpose:Purpose::ChooseKeyword|Purpose::CounterKind,options,min:1,max:1,..}
            if frontier_card(g,id) || g.resolving.as_ref().is_some_and(|r|frontier_card(g,r.item.source))=>{
            m.kind="dialog";
            // Counter choices can be sourced on the recipient instead of the ability.
            let src=g.resolving.as_ref().map_or(id,|r|r.item.source);
            m.message=printing(&g.obj(src).card.name).self_trigger.into();
            for (i,o) in options.iter().enumerate(){
                let title=match o{
                    Opt::Keyword(k) if k=="Flying"=>"飞行",
                    Opt::Keyword(k) if k=="Deathtouch"=>"死触",
                    Opt::Keyword(k) if k=="Lifelink"=>"系命",
                    Opt::Counter(mtg_engine::card::CounterKind::Named(k)) if k=="P0P1"=>"+0/+1 指示物",
                    Opt::Counter(mtg_engine::card::CounterKind::Named(k)) if k=="P1P0"=>"+1/+0 指示物",
                    _=>return Err("未知的关键词或指示物".into())
                };
                m.push(format!("choice:{i}"),title,Answer::Submit(Action::PickOptions{picks:vec![i]}));
            }
        }
        Decision::PickTargets{source:Some(id),purpose:Purpose::TriggerTargets,options,min:0,max:1,player}
            if !g.obj(id).token && printing(&g.obj(id).card.name).chain.is_some_and(|c|c.event=="scenarios171")=>{
            m.kind="InputSelectTargets";
            m.message=printing(&g.obj(id).card.name).self_trigger.into();
            for target in options {
                let (key,text)=target_option(g,player,target)?;
                m.push(key,text,Answer::Submit(Action::PickTargets{targets:vec![target]}));
            }
            m.push("ok","不选择目标",Answer::Submit(Action::PickTargets{targets:vec![]}));
        }
        Decision::PickTargets{source:Some(id),purpose:Purpose::TriggerTargets,options,min:0,max:1,player} if g.obj(id).card.name=="Beta Ray Bill"=>{
            m.kind="InputSelectTargets";m.message="选择至多一个由你操控的神。".into();
            for target in options {let (key,text)=target_option(g,player,target)?;m.push(key,text,Answer::Submit(Action::PickTargets{targets:vec![target]}));}
            m.push("ok","不选择目标",Answer::Submit(Action::PickTargets{targets:vec![]}));
        }
        Decision::PickTargets{source:Some(id),purpose:Purpose::TriggerTargets,options,min:0,max,..}
            if g.obj(id).card.name.starts_with("Jaheira,") => {
            m.kind="InputSelectCardsFromList";
            // The second group can have only one candidate, just like the first.
            let second=g.placing.as_ref().is_some_and(|p| !p.targets.is_empty());
            m.message=if second {"选择至多两个其他生物，各放置一个+1/+1指示物。"}else{"选择至多一个神器或结界消灭。"} .into();
            let ids=options.iter().filter_map(|t|if let Target::Object(x)=t{Some(*x)}else{None}).collect::<Vec<_>>();
            m.card_choices(g,&ids,sel,max);
            m.push("ok","确认",Answer::Submit(Action::PickTargets{targets:sel.cards.iter().copied().map(Target::Object).collect()}));
        }
        Decision::PickOptions {source:Some(id), purpose:Purpose::AddOrRemove,options,min:1,max:1,..}
            if options==[Opt::Mode(0),Opt::Mode(1)]=>{
            m.kind="dialog";
            m.message=format!("时间旅行 · 调整「{}」上的时间指示物",object_name(g,id));
            for (i,label) in ["放置一个时间指示物","移去一个时间指示物"].into_iter().enumerate(){
                m.push(format!("choice:{i}"),label,Answer::Submit(Action::PickOptions{picks:vec![i]}));
            }
        }
        Decision::PickTargets { player, purpose: Purpose::CastTargets, source, options, min, max } => {
            m.message = if let Some(id) = source.filter(|&id| !g.obj(id).token && g.resolving_cast_face(id).is_some()) {
                let title = entry_followup::cast_label(g, id, g.resolving_cast_face(id).flatten());
                format!("为「{title}」选择目标。")
            } else { "为施放的咒语选择目标".into() };
            entry_choice::target_choices(g, player, options, min, max, sel, &mut m)?;
        }
        Decision::PickTargets {player,purpose:Purpose::Proliferate,options,min:0,max,..} =>{
            m.kind="InputSelectTargets";
            m.message=format!("增殖 · 已选 {} 个，再次点击可取消。",sel.new_targets.len());
            for t in options {
                if sel.new_targets.contains(&t)||sel.new_targets.len()<max {
                    let (key,text)=target_option(g,player,t)?;
                    let mark=if sel.new_targets.contains(&t) {"✓ "}else{""};
                    m.push(key,format!("{mark}{text}"),Answer::PickNewTarget(t));
                }
            }
            m.push("ok","确认增殖",Answer::Submit(Action::PickTargets{targets:sel.new_targets.clone()}));
        }
        Decision::PickTargets { player, purpose:Purpose::NewTargets, source:Some(_), options, min, max }
            if min == max && min > 1 => {
            m.kind = "InputSelectTargets";
            m.message = format!("选择第 {} 个目标（共 {min} 个），可以保留原目标", sel.new_targets.len()+1);
            for target in options {
                if sel.new_targets.contains(&target) { continue; }
                let (key, text) = target_option(g, player, target)?;
                let answer = if sel.new_targets.len()+1 == min {
                    let mut targets = sel.new_targets.clone();
                    targets.push(target);
                    Answer::Submit(Action::PickTargets {targets})
                } else {
                    Answer::PickNewTarget(target)
                };
                m.push(key, text, answer);
            }
        }
        Decision::PickTargets {player,source:Some(source),purpose:Purpose::TriggerTargets,options,min,max:1}
            if g.obj(source).card.name.starts_with("Viconia, Disciple of ")=>{
            m.kind="InputSelectTargets";
            let spell=options.iter().any(|t|matches!(t,Target::Object(id) if !g.is_creature(*id)));
            m.message=if spell{"选择以维康妮亚放逐的瞬间或法术牌。"}else{"选择以维康妮亚放逐的生物牌。"}.into();
            for t in options{
                let (k,text)=target_option(g,player,t)?;
                m.push(k,text,Answer::Submit(Action::PickTargets{targets:vec![t]}));
            }
            if min==0 {m.push("ok","不选择",Answer::Submit(Action::PickTargets{targets:vec![]}));}
        }
        // Copied tokens can acquire a new trigger with optional or multiple
        // targets. Their printed template does not describe this decision.
        Decision::PickTargets { player, source: Some(source), purpose: Purpose::TriggerTargets,
                                options, min, max }
            if g.obj(source).token && (min, max) != (1, 1) => {
            m.message = "请为此衍生物的触发式异能选择目标。".into();
            entry_choice::target_choices(g, player, options, min, max, sel, &mut m)?;
        }
        Decision::PickTargets {
            player,
            source: Some(source),
            purpose: purpose @ (Purpose::TriggerTargets | Purpose::NewTargets),
            options,
            min: 1,
            max: 1,
        } => {
            m.kind = "InputSelectTargets";
            if g.placing.as_ref().is_some_and(|p| p.trigger.source == source && is_provoke(&p.trigger.ctx)) {
                m.message = PROVOKE_TEXT.into();
            } else if let Some(desc) = dungeon::description(g, source) {
                m.message = desc.into();
            } else if g.obj(source).card.name == HERO_EMBLEM && g.mem.command.contains(&source) {
                m.message = EXILE.into();
            } else if purpose == Purpose::TriggerTargets && g.obj(source).token
                && g.obj(source).card.name == "Devil Token"
            {
                m.message = "此魔鬼死亡时对任意一个目标造成1点伤害。请选择目标。".into();
            } else if purpose == Purpose::NewTargets {
                m.message = if replicate(g, source) {
                    "为复制品选择目标，可以保留原目标"
                } else {
                    "选择目标，可以保留原目标"
                }.into();
            } else if g.obj(source).token {
                m.message = token_trigger_text(g, source).into();
            } else {
                let p = printing(&g.obj(source).card.name);
                let on_death = frontier(p) && p.script.contains("Origin$ Battlefield") || p.chain.is_some_and(|c| c.event == "target_death" || matches!(c.target,"Soulshift"|"Transfer")
                    || matches!(c.event,"zone_batch"|"scenarios171") && g.obj(source).moved_to.is_some_and(|id|g.obj(id).zone==Zone::Graveyard));
                // The legend rule may have removed the entering partner already.
                let partner = p.chain.is_some_and(|c| c.target == "NamedPartner");
                let modular=p.chain.is_some_and(|c|c.target=="Modular") && !g.battlefield.contains(&source);
                let on_death=on_death || modular;
                let target_text = if modular {MODULAR_MOVE} else if g.obj(source).card.name=="Karlach, Tiefling Guardian" {
                    "目标由你操控的另一个生物得+4/+4直到回合结束。"
                } else if g.obj(source).card.name=="Karlach, Tiefling Berserker" {
                    "目标由对手操控的生物本回合不能阻挡。"
                } else if frontier(p) || on_death || p.chain.is_some_and(|c| matches!(c.event, "target_enter" | "limited_window" | "zone_batch" | "review165" | "single166" | "pairs167" | "pairs168" | "scenarios171") || matches!(c.target,"Mentor"|"Provoke"|"NamedPartner")) {
                    p.self_trigger
                } else {
                    p.pump.filter(|s| s.attack && s.targeted).map_or(p.target_text, |s| s.text)
                };
                if target_text.is_empty() || !on_death && !partner && !frontier(p) && !g.battlefield.contains(&source) {
                    return Err("缺少触发异能来源".into());
                }
                m.message = target_text.into();
            }
            for target in options {
                let (key, text) = target_option(g, player, target)?;
                m.push(
                    key,
                    text,
                    Answer::Submit(Action::PickTargets {
                        targets: vec![target],
                    }),
                );
            }
            // Mandatory trigger. Casting is complete and cannot be cancelled.
        }
        Decision::PickOptions {
            source: Some(id),
            purpose: Purpose::PayCost,
            min: 1,
            max: 1,
            options,
            ..
        } if options == [Opt::Yes, Opt::No] && maintenance(g,id).is_some() => {
            m.kind = "InputConfirm";
            m.message = maintenance(g,id).unwrap();
            m.push("yes","Yes",Answer::Submit(Action::PickOptions{picks:vec![0]}));
            m.push("no","No",Answer::Submit(Action::PickOptions{picks:vec![1]}));
        }
        Decision::PickOptions {source:Some(id),purpose:Purpose::PayCost,min:1,max:1,options,..}
        if options == [Opt::Yes, Opt::No] && !g.obj(id).token
            && printing(&g.obj(id).card.name)
                .script
                .contains("A:SP$ Counter ") =>
        {
            let cost = g.pay_question_cost().ok_or("缺少反击费用")?;
            let source = printing(&g.obj(id).card.name);
            m.kind = "InputConfirm";
            m.message = format!(
                "{}\n是否支付{}点法术力，避免你的咒语被反击？",
                source.zh, cost.mana.generic
            );
            m.push(
                "yes",
                "Yes",
                Answer::Submit(Action::PickOptions { picks: vec![0] }),
            );
            m.push(
                "no",
                "No",
                Answer::Submit(Action::PickOptions { picks: vec![1] }),
            );
        }
        Decision::PickOptions {
            source: Some(id),
            purpose,
            min: 1,
            max: 1,
            ..
        } if purpose == Purpose::ChooseEffect && g.obj(id).card.name=="Primal Clay" => {
            m.kind="dialog";
            m.message="选择进场形态".into();
            for (i,text) in ["3/3 神器生物","2/2 神器生物，飞行","1/6 墙神器生物，守军"].iter().enumerate(){
                m.push(format!("choice:{i}"),*text,Answer::Submit(Action::PickOptions{picks:vec![i]}));
            }
        }
        Decision::PickOptions{source:Some(id),purpose:Purpose::PayCost,options,..}
            if options==[Opt::Yes,Opt::No] && !g.obj(id).token
                && printing(&g.obj(id).card.name).chain.is_some_and(|c|matches!(c.target,"OptionalLoot"|"Raider")) => {
            m.kind="InputConfirm";
            m.message="是否弃一张牌以抓一张牌？".into();
            m.push("yes","弃牌",Answer::Submit(Action::PickOptions{picks:vec![0]}));
            m.push("no","跳过",Answer::Submit(Action::PickOptions{picks:vec![1]}));
        }
        Decision::PickOptions{source:Some(id),purpose:Purpose::PayCost,options,..}
            if options==[Opt::Yes,Opt::No] && !g.obj(id).token
                && token_payment(g,id).is_some() => {
            m.kind="InputConfirm";
            m.message=token_payment(g,id).unwrap().into();
            m.push("yes","是",Answer::Submit(Action::PickOptions{picks:vec![0]}));
            m.push("no","否",Answer::Submit(Action::PickOptions{picks:vec![1]}));
        }
        Decision::PickOptions{source:Some(id),purpose:Purpose::PayCost,options,..}
            if g.obj(id).card.name=="Tenacious Dead" && options==[Opt::Yes,Opt::No] => {
            m.kind="InputConfirm";
            m.message="是否支付{1}{B}，将顽强亡者横置移回战场？".into();
            m.push("yes","支付",Answer::Submit(Action::PickOptions{picks:vec![0]}));
            m.push("no","不支付",Answer::Submit(Action::PickOptions{picks:vec![1]}));
        }
        Decision::PickOptions{source:Some(id),purpose:Purpose::PayCost,options,..}
            if g.obj(id).card.name=="Flameblast Dragon" && options==[Opt::Yes,Opt::No] => {
            m.kind="InputConfirm";
            m.message="是否支付{X}{R}以造成X点伤害？".into();
            m.push("yes","支付",Answer::Submit(Action::PickOptions{picks:vec![0]}));
            m.push("no","不支付",Answer::Submit(Action::PickOptions{picks:vec![1]}));
        }
        Decision::PickOptions{source:Some(id),purpose:Purpose::PayCost,options,..}
            if g.obj(id).card.name=="Rush of Inspiration" && options==[Opt::Yes,Opt::No] => {
            m.kind="InputConfirm";
            m.message="是否支付两个能量？若不支付，随机弃一张牌。".into();
            m.push("yes","支付",Answer::Submit(Action::PickOptions{picks:vec![0]}));
            m.push("no","不支付",Answer::Submit(Action::PickOptions{picks:vec![1]}));
        }
        Decision::PickOptions {source:Some(id),purpose:Purpose::PayCost,options,..}
            if g.obj(id).card.name=="Prophet of the Planeswalker" && options==[Opt::Yes,Opt::No] => {
            m.kind="InputConfirm";
            m.message="是否展示一张鹏洛客牌或指明一个鹏洛客，使其忠诚异能额外花费 [+1]？".into();
            m.push("yes","是",Answer::Submit(Action::yes(true)));
            m.push("no","否",Answer::Submit(Action::yes(false)));
        }
        Decision::PickOptions { source: Some(id), purpose: Purpose::Optional, options, .. }
            if g.quests_enabled() && g.party_name(id).is_some() && options == [Opt::Yes, Opt::No] => {
            m.kind = "InputConfirm";
            m.message = g.quest_prompt(g.obj(id).owner);
            m.push("yes", "是", Answer::Submit(Action::yes(true)));
            m.push("no", "否", Answer::Submit(Action::yes(false)));
        }
        Decision::PickOptions { source: Some(id), purpose, options, min:1, max:1, .. }
        if options == [Opt::Yes, Opt::No]
            && (purpose == Purpose::PayCost && land_entry_cost(g, id).is_some()
                || purpose == Purpose::Optional && optional_trigger(g, id).is_some()) =>
        {
            m.kind = "InputConfirm";
            m.message = if purpose == Purpose::Optional {
                format!(
                    "{}\n是否{}？",
                    object_name(g, id),
                    optional_trigger(g, id).unwrap().trim_end_matches('。')
                )
            } else {
                format!(
                    "{}进场时\n{}以免横置？",
                    object_name(g, id),
                    land_entry_cost(g, id).unwrap()
                )
            };
            m.push(
                "yes",
                "Yes",
                Answer::Submit(Action::PickOptions { picks: vec![0] }),
            );
            m.push(
                "no",
                "No",
                Answer::Submit(Action::PickOptions { picks: vec![1] }),
            );
        }
        Decision::NameCard {
            player,
            source,
            filter,
            ..
        } => {
            m.kind = "dialog";
            m.message = "指定牌名".into();
            for (i, name) in g
                .fitting_names(filter.as_ref(), source.map(|s| (s, player)))
                .into_iter()
                .enumerate()
            {
                m.push(
                    format!("choice:{i}"),
                    name.clone(),
                    Answer::Submit(Action::NameCard { name }),
                );
            }
        }
        Decision::Mulligan { hand, bottom, exile_hand, .. } => {
            if !exile_hand.is_empty() && bottom<hand.len() && sel.powder!=Some(false) {
                if sel.powder.is_none(){
                    m.kind="InputConfirm";
                    m.message=format!("是否使用浆液粉末？{}放逐剩余的{}张手牌，再抓等量的牌。这不算调度。",
                        if bottom>0{format!("先将{bottom}张手牌置于牌库底，再")}else{String::new()},hand.len()-bottom);
                    let yes=if bottom==0{Answer::Submit(Action::MulliganExile{card:exile_hand[0],bottom:vec![]})}else{Answer::Powder(true)};
                    m.push("yes","使用",yes);
                    m.push("no","不使用",Answer::Powder(false));
                }else{
                    m.kind="InputLondonMulligan";
                    m.bottom=bottom;
                    for &id in &hand{
                        if sel.cards.contains(&id) || (sel.cards.len()<bottom && exile_hand.iter().any(|c|*c!=id && !sel.cards.contains(c))){
                            m.push(format!("card:{}",id.0+1),object_name(g,id),Answer::Toggle(id));
                        }
                    }
                    let card=*exile_hand.iter().find(|c|!sel.cards.contains(c)).ok_or("需要保留一张浆液粉末")?;
                    m.push("ok","确认",Answer::Submit(Action::MulliganExile{card,bottom:sel.cards.clone()}));
                }
                return Ok(m)
            }
            m.bottom = bottom;
            let keep = Answer::Submit(Action::Mulligan {
                keep: true,
                bottom: sel.cards.clone(),
            });
            if sel.keeping {
                m.kind = "InputLondonMulligan";
                for id in hand {
                    if sel.cards.contains(&id) || sel.cards.len() < bottom {
                        m.push(
                            format!("card:{}", id.0 + 1),
                            object_name(g, id),
                            Answer::Toggle(id),
                        );
                    }
                }
                m.push("ok", "OK", keep);
            } else {
                m.kind = "InputMulligan";
                m.push(
                    "keep",
                    "Keep",
                    if bottom == 0 {
                        keep
                    } else {
                        Answer::BeginBottom
                    },
                );
                if bottom < hand.len() {
                    m.push(
                        "again",
                        "Mulligan",
                        Answer::Submit(Action::Mulligan {
                            keep: false,
                            bottom: vec![],
                        }),
                    );
                }
            }
        }
        Decision::DeclareAttackers {
            candidates,
            defenders,
            ..
        } => {
            m.kind = "InputAttack";
            for &id in &candidates {
                let n = id.0 + 1;
                for &target in &defenders {
                    if !g.can_attack(id, target) {
                        continue;
                    }
                    let (kind, defender) = defender_key(target);
                    m.push(
                        format!("attack:{n}:{kind}:{defender}"),
                        "攻击",
                        Answer::Attacker(id, Some(target)),
                    );
                }
                if sel.attackers.iter().any(|(a, _)| *a == id) {
                    m.push(
                        format!("attack-remove:{n}"),
                        "取消攻击",
                        Answer::Attacker(id, None),
                    );
                }
            }
            if let Some(p) = defenders.iter().find(|t| matches!(t, Target::Player(_))) {
                let mut team: Vec<_> = candidates.iter().map(|&a| (a, *p)).collect();
                // Goad and other must-attack effects can require different defenders.
                // Keep the all-attack shortcut only if every candidate can participate.
                let mut valid = !team.is_empty() && g.check_attackers(&candidates, &defenders, &team).is_ok();
                if !valid && !team.is_empty() {
                    team = g.legal_attack(&candidates, &defenders, &team);
                    valid = team.len() == candidates.len()
                        && g.check_attackers(&candidates, &defenders, &team).is_ok();
                }
                if valid {
                    m.push(
                        "attack-all",
                        "全部攻击",
                        Answer::Team(team),
                    );
                }
            }
            if !sel.attackers.is_empty() {
                m.push("reset-attacks", "全部取消", Answer::Team(vec![]));
            }
            if g.check_attackers(&candidates,&defenders,&sel.attackers).is_ok() {
                m.push("ok", "OK", Answer::Submit(Action::DeclareAttackers {
                    attackers: sel.attackers.clone(),
                }));
            } else {
                m.message = "当前进攻组合不合法，请调整进攻生物。".into();
            }
        }
        Decision::DeclareBlockers {
            candidates,
            attackers,
            player,
        } => {
            m.kind = "InputBlock";
            // SA check_action checks casts and activations only. Keep partial
            // menace groups editable until they can be declared as a whole.
            let mut complete = true;
            let attackers = attackers
                .into_iter()
                .filter(|&a| {
                    if !has_menace(g, a) {
                        return true;
                    }
                    if sel
                        .blocks
                        .iter()
                        .filter(|&&(_, target)| target == a)
                        .count()
                        == 1
                    {
                        complete = false;
                    }
                    candidates
                        .iter()
                        .filter(|&&b| g.can_block(b, a))
                        .nth(1)
                        .is_some()
                })
                .collect::<Vec<_>>();
            for &b in &candidates {
                for &a in &attackers {
                    if g.can_block(b, a) {
                        m.push(
                            format!("block:{}:{}", b.0 + 1, a.0 + 1),
                            "阻挡",
                            Answer::Block(b, a),
                        );
                    }
                }
            }
            // Keep one undo key per blocker. Each selected block:b:a
            // also toggles its own target independently.
            for (index,&(b,a)) in sel.blocks.iter().enumerate() {
                if sel.blocks[index+1..].iter().any(|&(other,_)|other==b) {continue;}
                m.push(
                    format!("block-remove:{}", b.0 + 1),
                    "取消阻挡",
                    Answer::Block(b, a),
                );
            }
            let action = Action::DeclareBlockers {
                blocks: sel.blocks.clone(),
            };
            if complete && valid_block_team(g,player,&action,&candidates,&attackers) {
                m.push(
                    "ok",
                    if sel.blocks.is_empty() {
                        "不阻挡"
                    } else {
                        "确认阻挡"
                    },
                    Answer::Submit(action),
                );
            }
        }
        Decision::PickOptions {purpose:Purpose::ShuffleInstead,options,..} if options==[Opt::Yes,Opt::No] => {
            m.kind="InputConfirm";
            m.message="是否洗牌？之后抓一张牌。".into();
            m.push("yes","洗牌",Answer::Submit(Action::PickOptions{picks:vec![0]}));
            m.push("no","保留顺序",Answer::Submit(Action::PickOptions{picks:vec![1]}));
        }
        Decision::Arrange {player, purpose: Purpose::Rearrange, cards, piles, ..}
            if piles == [Pile::Graveyard] => {
            let owner = g.acting_player(player);
            if cards.is_empty() || !cards.iter().all(|&id| {
                g.obj(id).owner == owner && g.obj(id).zone == Zone::Graveyard
            }) {
                return Err("坟墓场排列范围错误".into());
            }
            m.kind = "OrderCards";
            m.message = "排列坟墓场中的牌（先选的在最上面）".into();
            m.card_choices(g, &cards, sel, cards.len());
            if sel.cards.len() == cards.len() {
                m.push("confirm-cards", "确认顺序",
                    Answer::Submit(Action::Arrange { piles: vec![sel.cards.clone()] }));
            }
        }
        Decision::Arrange {player,purpose,source,cards,piles,..}
            if piles == [Pile::LibraryTop] && !cards.is_empty()
                && ({
                    let owner = g.acting_player(player);
                    cards.iter().all(|&id| g.obj(id).owner == owner)
                }
                    || purpose==Purpose::Rearrange && source.is_some_and(|id|matches!(g.obj(id).card.name.as_str(),"Tahngarth's Glare"|"Natural Selection"|"Portent"|"Architects of Will"|"Second Sight"))
                        && cards.iter().all(|&id|g.obj(id).owner==g.obj(cards[0]).owner))
                && ((matches!(purpose, Purpose::Rearrange | Purpose::LibraryOrder)
                        && cards.iter().all(|&id|g.obj(id).zone==Zone::Library))
                    || (purpose==Purpose::LibraryOrder && source.is_some_and(|id|g.obj(id).card.name=="Riverwise Augur")
                        && cards.iter().all(|&id|matches!(g.obj(id).zone,Zone::Hand | Zone::Library)))) => {
            m.kind="OrderCards";
            m.message="排列牌库顶的牌（先选的在最上面）".into();
            m.card_choices(g,&cards,sel,cards.len());
            if sel.cards.len()==cards.len(){
                m.push("confirm-cards","确认顺序",Answer::Submit(Action::Arrange{piles:vec![sel.cards.clone()]}));
            }
        }
        Decision::Arrange {
            player,
            purpose: Purpose::LibraryOrder,
            cards,
            piles,
            ..
        } => {
            let owner = g.acting_player(player);
            if piles != [Pile::LibraryBottom]
                || cards.len() < 2
                || cards
                    .iter()
                    .any(|&id| g.obj(id).owner != owner || g.obj(id).zone != Zone::Library)
            {
                return Err("不支持的牌库排序范围".into());
            }
            m.kind = "OrderCards";
            m.message = "Choose order of cards to put into the library\nClosest to bottom".into();
            m.card_choices(g, &cards, sel, cards.len());
            if sel.cards.len() == cards.len() {
                // MTGB labels the deepest card 1. SA puts the last card deepest.
                let ordered = sel.cards.iter().rev().copied().collect();
                m.push(
                    "confirm-cards",
                    "确认顺序",
                    Answer::Submit(Action::Arrange {
                        piles: vec![ordered],
                    }),
                );
            }
        }
        Decision::Arrange {
            player,
            purpose,
            cards,
            piles,
            ..
        } => {
            let (away, label, confirm) = match purpose {
                Purpose::Explore => {
                    m.kind = "Surveil";
                    (Pile::Graveyard, "置于坟墓场", "确认勘察")
                }
                Purpose::Surveil => {
                    m.kind = "Surveil";
                    (Pile::Graveyard, "置于坟墓场", "确认刺探")
                }
                Purpose::Rearrange => {
                    m.kind = "Scry";
                    (Pile::LibraryBottom, "置于牌库底", "确认排列")
                }
                Purpose::Clash => {
                    m.kind = "Scry";
                    (Pile::LibraryBottom, "置于牌库底", "确认比点")
                }
                Purpose::Scry => {
                    m.kind = "Scry";
                    (Pile::LibraryBottom, "置于牌库底", "确认占卜")
                }
                _ => return Err("不支持的排列方式".into()),
            };
            // A controlled turn redirects the answer, not the library being inspected.
            // Rearrange can explicitly inspect another player's library.
            let owner = if purpose == Purpose::Rearrange && !cards.is_empty() {
                g.obj(cards[0]).owner
            } else {
                g.acting_player(player)
            };
            if piles != [Pile::LibraryTop, away] || cards.is_empty()
                || cards.iter().any(|&id| g.obj(id).zone != Zone::Library || g.obj(id).owner != owner)
            {
                return Err("牌库排列范围错误".into());
            }
            m.message = if away == Pile::Graveyard {
                "选择置顶或入墓。"
            } else {
                "选择置顶或置底。"
            }
            .into();
            for id in cards {
                if sel.piles.iter().any(|p| p.contains(&id)) {
                    continue;
                }
                m.push(
                    format!("scry-top:{}", id.0 + 1),
                    "置于牌库顶",
                    Answer::Arrange(id, 0),
                );
                m.push(
                    format!("scry-bottom:{}", id.0 + 1),
                    label,
                    Answer::Arrange(id, 1),
                );
            }
            if m.choices.is_empty() {
                m.push(
                    "confirm-scry",
                    confirm,
                    Answer::Submit(crate::arrange::answer(purpose, sel.piles.clone())),
                );
            }
            if sel.piles.iter().any(|p| !p.is_empty()) {
                m.push("reset-scry", "重新选择", Answer::ResetArrange);
            }
        }
        Decision::PickCards {
            mut options,
            min,
            max,
            purpose,
            source,
            player,
        } => {
            m.kind = "InputSelectCardsFromList";
            m.message = match purpose {
                Purpose::CrankContraptions => "选择要转动的机巧，可不选。".into(),
                _ if source.is_some_and(|id| g.obj(id).card.name=="Clone") => {
                    options.retain(|&id|Some(id)!=source);
                    "选择战场上的一个生物进行复制。".into()
                }
                _ if source.is_some_and(|id|g.obj(id).card.name=="Pay No Heed") =>
                    "选择一个来源，防止它本回合将造成的所有伤害。".into(),
                Purpose::Search if source.is_some_and(|id|g.obj(id).card.name=="Roaring Primadox") =>
                    "选择一个由你操控的生物移回其拥有者手上。".into(),
                Purpose::ChooseCard if source.is_some_and(|id|g.loki_board(id))=>format!("谋士洞见，选择{min}张手牌弃掉"),
                Purpose::ChooseCard if source.is_some_and(|id|g.ixalan_board(id))=>g.ixalan_prompt().into(),
                Purpose::ChooseCard if source.is_some_and(|id|g.pizza_card(id))=>g.pizza_prompt().into(),
                Purpose::ChooseCard if source.is_some_and(|id|g.clan_board(id))=>g.clan_prompt().into(),
                Purpose::ChooseCard if source.is_some_and(|id|(g.quests_enabled() || g.frontier_enabled()) && g.party_name(id).is_some()) => {
                    if options.first().is_some_and(|&c| g.obj(c).zone == Zone::Graveyard) {
                        "选择回到手上的生物牌".into()
                    } else { "选择获得指示物的生物".into() }
                }
                Purpose::ChooseCard if source.is_some_and(|id| g.obj(id).card.name == HERO) => {
                    UNTAP.into()
                }
                Purpose::Band => {
                    let leader = source.ok_or("缺少结合来源")?;
                    let valid = |cards: Vec<ObjectId>| g.clone().submit(player, Action::PickCards { cards }).is_ok();
                    let legal = options.iter().copied().filter(|id| {
                        if sel.cards.contains(id) { return true; }
                        let mut next = sel.cards.clone();
                        next.push(*id);
                        valid(next)
                    }).collect::<Vec<_>>();
                    m.message = if g.obj(leader).card.name=="Old Fogey" {
                        "选择与老顽固结合进攻的其他恐龙。".into()
                    }else{
                        format!("选择与{}结合的攻击生物，至多包含一个没有结合的生物。",object_name(g,leader))
                    };
                    m.card_choices(g,&legal,sel,max);
                    if valid(sel.cards.clone()) {
                        m.push("ok",if sel.cards.is_empty() {"不结合"} else {"确认结合"},
                            Answer::Submit(Action::PickCards { cards:sel.cards.clone() }));
                    }
                    return Ok(m);
                }
                Purpose::CostTap => format!("选择 {min} 个符合条件的永久物横置。"),
                Purpose::Bolster => "选择一个防御力最低的生物进行振励。".into(),
                Purpose::LegendKeep => "传奇规则：选择要保留的永久物".into(),
                Purpose::ManaAbilityCost => {
                    let cost=source.filter(|&x|!g.obj(x).token)
                        .and_then(|x|printing(&g.obj(x).card.name).chain).map_or("",|c|c.cost);
                    let verb=match cost {
                        "sacrifice"|"tap,sacrifice"|"scrap"|"goblin"|"cleric"=>"牺牲",
                        "discard"|"apprentice"=>"弃掉",
                        "exilehand"=>"放逐",
                        _=>"横置",
                    };
                    format!("选择要{verb}的牌（{min} 张）")
                },
                Purpose::Sacrifice if source.is_some_and(|id| g.nauctis_enabled() &&
                    (g.marine_granted(id) || g.obj(id).moved_from.is_some_and(|from|g.marine_granted(from)))) =>
                    "吞噬3：你可以牺牲任意数量的其他生物。每牺牲一个，此生物上便多放三个+1/+1指示物。".into(),
                Purpose::Sacrifice if source.is_some_and(|id| !g.obj(id).token && printing(&g.obj(id).card.name)
                    .chain.is_some_and(|c| c.target=="Devour")) => printing(&g.obj(source.unwrap()).card.name).self_trigger.into(),
                Purpose::CostCounter if source.is_some_and(|id|g.obj(id).card.name=="Scuzzback Scrounger") =>
                    "选择一个由你操控的生物放置一个-1/-1指示物。".into(),
                Purpose::CostCounter => "选择要放置+1/+1指示物的生物。".into(),
                Purpose::CostMove => format!("从同一坟墓场选择 {min} 张牌，置于其拥有者的牌库底。"),
                Purpose::AuraHost if (min,max)==(1,1) && source.is_some_and(|id| g.obj(id).card.name=="Screams from Within") =>
                    "选择一个生物，将返场的心底嘶喊结附于其上。".into(),
                Purpose::Sacrifice => format!("选择要牺牲的永久物（{min} 个）"),
                Purpose::CostReveal
                    if (min, max) == (1, 1)
                        && options.iter().all(|id| g.player(player).hand.contains(id)) =>
                {
                    "选择一张手牌展示给对手。".into()
                }
                Purpose::ChooseCard if source.is_some_and(|id|g.obj(id).card.name=="False Orders") =>
                    "可选择一个正在攻击的生物，让移出战斗的生物改为阻挡它。".into(),
                Purpose::ChooseCard if source.is_some_and(|id|g.obj(id).card.name=="Suppression Ray") =>
                    format!("选择至多 {max} 个以此法横置的生物，各放置一个晕眩指示物。"),
                Purpose::CopyChoice if source.is_some_and(|id|g.obj(id).card.name=="Glasspool Mimic") =>
                    "可选择一个由你操控的生物进行复制。".into(),
                Purpose::Dig if source.is_some_and(|id| !g.obj(id).token &&
                    printing(&g.obj(id).card.name).chain.is_some_and(|c| c.event=="dig_wave" || c.target.starts_with("library_"))) =>
                    printing(&g.obj(source.unwrap()).card.name).self_trigger.to_owned(),
                Purpose::Dig if source.is_some_and(|id|g.obj(id).card.name=="Turntimber Symbiosis") =>
                    "可从牌库顶七张牌中选择一张生物牌放进战场。".into(),
                Purpose::Dig if source.is_some_and(|id|g.obj(id).card.name=="Silundi Vision") =>
                    "可从牌库顶六张牌中选择一张瞬间或法术牌，展示并置于手上。".into(),
                Purpose::Dig => {
                    format!("从牌库顶的 {} 张牌中选择 {min} 张加入手牌。", options.len())
                }
                Purpose::Dredge => "发掘：选择坟墓场中一张牌，磨去相应数量的牌并将此牌移回手上。不选则照常抓牌。".into(),
                Purpose::CostExile if source.is_some_and(|id| !g.obj(id).token &&
                    printing(&g.obj(id).card.name).chain.is_some_and(|c| c.target=="Evidence")) =>
                    "搜证4：从你的坟墓场中选择法术力值合计至少为4的牌放逐。".into(),
                Purpose::CostExile if min == max && min > 0 &&
                    options.iter().all(|&id| g.obj(id).zone == Zone::Graveyard) =>
                    format!("选择坟墓场中的 {min} 张牌放逐，以支付费用。"),
                Purpose::Enlist if min==0 && max==1 => "征召：可横置一个生物，将其力量加到攻击者的力量上直到回合结束。".into(),
                Purpose::Reveal if source.is_some_and(|id| printing(&g.obj(id).card.name).script.contains("\nK:Amplify:")) =>
                    { let n=printing(&g.obj(source.unwrap()).card.name).script.lines().find_map(|s|s.strip_prefix("K:Amplify:")).unwrap(); format!("可展示任意数量符合条件的生物牌，每展示一张，多放{n}个+1/+1指示物。") },
                Purpose::Search if source.is_some_and(|id| champion(g,id)) && min==0 && max==1 &&
                    options.iter().all(|id|g.battlefield.contains(id)) => "夺冠：放逐另一个符合条件的永久物，否则牺牲此牌。".into(),
                Purpose::Search if source.is_some_and(|id|land_choice(g,id)) => {
                    if max>2 || options.iter().any(|&id| !g.battlefield.contains(&id) || g.card_view(id).controller!=player
                        || !g.characteristics(id).types.has(mtg_engine::card::CardType::Land)){
                        return Err("选择的地不受你操控".into())
                    }
                    printing(&g.obj(source.unwrap()).card.name).self_trigger.into()
                }
                Purpose::Search if source.is_some_and(|id| bounce_source(g, id)) => {
                    if (min, max) != (1, 1)
                        || options.iter().any(|&id| {
                            !g.battlefield.contains(&id)
                                || g.card_view(id).controller != player
                                || !g
                                    .characteristics(id)
                                    .types
                                    .has(mtg_engine::card::CardType::Land)
                        })
                    {
                        return Err("回手地选项不符".into());
                    }
                    RETURN_LAND.into()
                }
                Purpose::CastCard if source.is_some_and(|id|printing(&g.obj(id).card.name).chain.is_some_and(|c|c.target=="Ripple")) => {
                    "涟波：选择要免费施放的同名牌。也可以不选。".into()
                }
                Purpose::CastCard if options.iter().all(|&id|g.obj(id).zone==Zone::Library &&
                        g.obj(id).owner==player && printing(&g.obj(id).card.name).chain.is_some_and(|c|c.target=="SearchCast")) => {
                    options.sort_unstable_by_key(|id|id.0);
                    "搜寻期间，可从牌库施放跨冰河亚龙，每张须支付{5}{G}{G}。也可以不选。".into()
                }
                Purpose::Search if source.is_some_and(|id|g.obj(id).card.name=="Obscura Confluence") => {
                    if options.iter().any(|id|!g.player(player).graveyard.contains(id)) {
                        return Err("汇流只能移回自己坟墓场中的生物牌".into());
                    }
                    "将你坟墓场中的一张生物牌移回手上。".into()
                }
                Purpose::Search if source.is_some_and(|id|g.obj(id).card.name=="Riveteers Confluence") => {
                    if options.iter().any(|&id|g.obj(id).owner!=player || !matches!(g.obj(id).zone,Zone::Graveyard|Zone::Hand)) {
                        return Err("汇流只能选择自己手上或坟墓场中的地牌".into());
                    }
                    "可从手上或坟墓场中选择一张地牌，横置放进战场。".into()
                }
                Purpose::Search if source.is_some_and(|id|g.obj(id).card.name=="Sutured Ghoul") => {
                    if min != 0 || options.iter().any(|&id|g.obj(id).owner!=player || g.obj(id).zone!=Zone::Graveyard) {
                        return Err("缝组食尸鬼的放逐范围错误".into());
                    }
                    "从你的坟墓场选择任意数量的生物牌放逐。".into()
                }
                Purpose::Search if source.is_some_and(|id|g.obj(id).card.name=="Valakut Awakening") =>
                    "选择任意数量的手牌置于牌库底，然后抓等量再加一张牌。".into(),
                Purpose::Search if source.is_some_and(|id|g.obj(id).card.name=="Takenuma, Abandoned Mire") =>
                    "从坟墓场将一张生物或鹏洛客牌移回手上。".into(),
                Purpose::Search if source.is_some_and(|id|matches!(g.obj(id).card.name.as_str(),
                        "Boseiju, Who Endures"|"Sundering Eruption"|"Waterlogged Teachings")) => {
                    options.sort_unstable_by_key(|&id| (object_name(g,id),id.0));
                    match g.obj(source.unwrap()).card.name.as_str() {
                        "Boseiju, Who Endures" => "可搜寻一张具有基本地类别的地牌进场。",
                        "Sundering Eruption" => "可搜寻一张基本地牌横置进场。",
                        _ => "可搜寻一张瞬间或具有闪现的牌，展示并置于手上。"
                    }.into()
                }
                Purpose::Discard if source.is_some_and(|id|reveals_hand(g,id)) => {
                    let p=printing(&g.obj(source.unwrap()).card.name);
                    if p.name=="Pelakka Predation" {"选择对手手中一张法术力值至少为3的牌，让对手弃掉它。".into()}
                    else {p.self_trigger.into()}
                },
                Purpose::Search if source.is_some_and(|id|matches!(g.obj(id).card.name.as_str(),"Skullcap Snail"|"Chittering Rats"|"Prying Questions")) => {
                    if max!=1 || options.iter().any(|id|!g.player(player).hand.contains(id)){return Err("手牌范围不符".into())}
                    if g.obj(source.unwrap()).card.name=="Skullcap Snail" {"选择一张手牌放逐。"}else{"选择一张手牌放到你的牌库顶。"} .into()
                }
                Purpose::Search if source.is_some_and(|id|g.obj(id).card.name==BEAST_EMBLEM) => {
                    options.sort_unstable_by_key(|&id| (object_name(g, id), id.0));
                    "你可以搜寻一张生物牌放进战场，然后洗牌。".into()
                }
                Purpose::Search if source.is_some_and(|id| deploy_from_hand(g,id).is_some()) => {
                    if max != 1 || options.iter().any(|id| !g.player(player).hand.contains(id)) {
                        return Err("手牌选择范围不符".into());
                    }
                    let script = printing(&g.obj(source.unwrap()).card.name).script;
                    let filter = if script.contains("ChangeType$ Land.Basic") { "基本地牌" }
                        else if script.contains("ChangeType$ Land ") { "地牌" }
                        else if script.contains("ChangeType$ Creature ") { "生物牌" }
                        else { return Err("未知的手牌类别".into()); };
                    let tapped = if script.contains("Tapped$ True") { "横置" } else { "" };
                    format!("从手牌中选择一张{filter}，将其{tapped}放进战场。")
                }
                Purpose::Search if source.is_some_and(|id|g.obj(id).card.name==GARRUK) && options.iter().all(|id|g.player(player).hand.contains(id)) =>
                    "选择一张绿色生物牌放进战场。".into(),
                Purpose::Search if source.is_some_and(|id|g.obj(id).card.name=="Shimian Specter") =>
                    "选择对手手上的一张非地牌，放逐它和同名牌。".into(),
                Purpose::Search if source.is_some_and(|id|g.obj(id).card.name=="Lifebane Zombie") =>
                    "选择对手手上一张绿色或白色生物牌，将其放逐。".into(),
                Purpose::Search if source.is_some_and(|id|!g.obj(id).token && printing(&g.obj(id).card.name).chain.is_some_and(|c|c.target=="NamedPartner"))=>{
                    "你可以搜寻搭档牌，将其展示并置于手上，然后洗牌。".into()
                }
                Purpose::Search if source.is_some_and(|id| g.obj(id).token && g.obj(id).card.name == "Lander Token") => {
                    options.sort_unstable_by_key(|&id| (object_name(g, id), id.0));
                    "搜寻一张基本地牌，将之横置放进战场，然后洗牌。也可以不选。".to_owned()
                }
                Purpose::Search if source.is_some_and(|id|matches!(g.obj(id).card.name.as_str(),
                    "Bend Mortal Limits"|"Boisterous Clique"|"Seed of Hope"|"Dina, Flesh Sower"|"Potential Horizon"))=>{
                    let name=g.obj(source.unwrap()).card.name.as_str();
                    let zone=match name {"Seed of Hope"=>Zone::Graveyard,"Potential Horizon"=>Zone::Library,_=>Zone::Hand};
                    if options.iter().any(|&id|g.obj(id).zone!=zone){return Err("选择区域不符".into())}
                    if zone==Zone::Library {options.sort_unstable_by_key(|&id|(object_name(g,id),id.0));}
                    printing(name).self_trigger.into()
                }
                Purpose::Search => {
                    let p = source.and_then(|src| {
                        let obj = g.obj(src);
                        let i = CARDS.binary_search_by_key(&obj.card.name.as_str(), |p| p.name).ok()?;
                        (!obj.token || obj.card.source.as_deref() == Some(CARDS[i].script)).then_some(&CARDS[i])
                    });
                    let trigger = p.map(|p| p.self_trigger).filter(|s| !s.is_empty());
                    if battlefield_search(g, &options) {
                        trigger.unwrap_or("选择符合条件的永久物。").to_owned()
                    } else {
                        let owner = g.acting_player(player);
                        if options.iter().any(|&id| g.obj(id).zone != Zone::Library
                            || g.obj(id).owner != owner) {
                            return Err("搜寻区域不符".into());
                        }
                        // Sort exactly the engine's eligible cards, never the whole library.
                        options.sort_unstable_by_key(|&id| (object_name(g, id), id.0));
                        match p {
                            Some(p) if p.entry_search().is_some() => p.self_trigger.trim_start_matches("你可以").to_owned(),
                            Some(p) if cycling::option(p.script, 1) != p.script =>
                                "搜寻一张符合条件的地牌，展示并置于手上，然后洗牌。也可以不选。".to_owned(),
                            Some(p) if trigger.is_none() && search_filter(p.script).is_some() => search_text(p.script),
                            _ => trigger.unwrap_or("从牌库中搜寻符合条件的牌。").to_owned(),
                        }
                    }
                }
                Purpose::Discard if min == 0 && max == 1 => "可以弃一张手牌，或直接确认以跳过。".into(),
                mtg_engine::decision::Purpose::CleanupDiscard
                | mtg_engine::decision::Purpose::Discard => format!("选择 {min} 张手牌弃掉。"),
                _ => format!("选择 {min} 至 {max} 张牌"),
            };
            m.card_choices(g, &options, sel, max);
            if undo_mana && purpose==Purpose::ManaAbilityCost {
                m.push("cancel", "取消产费", Answer::UndoMana);
            }
            // SA can accumulate an evidence payment across requests. Keep every
            // selected card editable here until a single submission covers it.
            let enough=purpose!=Purpose::CostExile || !source.is_some_and(|id|
                !g.obj(id).token && printing(&g.obj(id).card.name).chain.is_some_and(|c|c.target=="Evidence")) ||
                (sel.cards.len()>=min && {
                    let mut probe=g.clone();
                    probe.submit(player,Action::PickCards{cards:sel.cards.clone()}).is_ok()
                        && !matches!(probe.pending(),Decision::PickCards{purpose:Purpose::CostExile,..})
                });
            let required_return=purpose==Purpose::Search && !options.is_empty()
                && source.is_some_and(|id| required_search(g,id));
            if (min..=max).contains(&sel.cards.len()) && enough
                && (!required_return || !sel.cards.is_empty())
                && search_groups::SearchGroup::current(g).is_none_or(|r| r.complete(g, &sel.cards)) {
                m.push(
                    "ok",
                    if purpose==Purpose::Search && sel.cards.is_empty() && source.is_some_and(|id|g.obj(id).card.name=="Valakut Awakening"){
                        "不置底"
                    } else if purpose==Purpose::Search && sel.cards.is_empty() && source.is_some_and(|id|champion(g,id) || g.obj(id).card.name=="Sutured Ghoul"){
                        "不放逐"
                    } else if purpose == Purpose::Search && sel.cards.is_empty() &&
                        source.is_some_and(|id|g.obj(id).card.name=="Lifebane Zombie") {
                        "没有符合条件的牌"
                    } else if purpose == Purpose::Search && sel.cards.is_empty() && !options.is_empty()
                        && options.iter().all(|id| g.player(player).hand.contains(id)) {
                        "跳过"
                    } else if purpose == Purpose::Search && sel.cards.is_empty() {
                        "不找牌"
                    } else {
                        "确认选择"
                    },
                    Answer::Submit(Action::PickCards {
                        cards: sel.cards.clone(),
                    }),
                );
            }
        }
        Decision::Allocate {purpose:Purpose::ManaCombination,spec,..}
            if spec.total==2 && spec.colors.len()==5 && spec.targets.is_empty() => {
            m.kind="dialog";
            m.message="选择要加的两点法术力".into();
            for (i,a) in spec.colors.iter().enumerate(){
                for (j,b) in spec.colors.iter().enumerate().skip(i){
                    let mut amounts=vec![0;5];
                    amounts[i]+=1;
                    amounts[j]+=1;
                    if spec.validate(&amounts).is_ok(){
                        m.push(format!("choice:{}",m.choices.len()),format!("{{{a:?}}}{{{b:?}}}"),Answer::Submit(Action::Allocate{amounts}));
                    }
                }
            }
        }
        Decision::Allocate {purpose:Purpose::ManaCombination,source:Some(id),spec,..}
            if g.obj(id).card.name=="Wizard's Rockets" || mana_printing(g,id).is_some_and(|p|p.script.contains("SubCounter<X/STORAGE>")) => {
            let amounts=sel.amounts.clone().unwrap_or_else(||vec![0;spec.colors.len()]);
            let remaining=spec.total-amounts.iter().sum::<i32>();
            m.kind="dialog";
            m.message=format!("分配法术力，还剩 {remaining} 点。");
            if remaining>0 {
                for (i,color) in spec.colors.iter().enumerate() {
                    let mut updated=amounts.clone();
                    updated[i]+=1;
                    m.push(format!("choice:{i}"),format!("加 {{{color:?}}}（已选 {} 点）",amounts[i]),Answer::SetAmounts(updated));
                }
            }
            if remaining<spec.total {
                m.push("reset-amount","重新分配",Answer::SetAmounts(vec![0;spec.colors.len()]));
            }
            if spec.validate(&amounts).is_ok(){
                let summary=spec.colors.iter().zip(&amounts).filter(|(_,n)|**n>0)
                    .map(|(c,n)|format!("{{{c:?}}}×{n}")).collect::<Vec<_>>().join(" ");
                m.push("confirm-amount",format!("确认分配 {summary}"),Answer::Submit(Action::Allocate{amounts}));
            }
        }
        Decision::Allocate {
            spec, suggested, ..
        } => {
            let amounts = sel.amounts.as_ref().unwrap_or(&suggested);
            m.kind = "AssignAmount";
            m.push(
                "reset-amount",
                "重置",
                Answer::SetAmounts(suggested.clone()),
            );
            for (i, target) in spec.targets.iter().enumerate() {
                let name = match target {
                    Target::Object(id) => label(g, *id),
                    Target::Player(p) => format!("席位 {}", p.0 + 1),
                };
                for (delta, symbol) in [(-1, "−"), (1, "+")] {
                    let mut updated = amounts.clone();
                    updated[i] += delta;
                    if updated[i] >= spec.min_each && updated.iter().sum::<i32>() <= spec.total {
                        m.push(
                            format!("amount-{}:{i}", if delta > 0 { "add" } else { "sub" }),
                            format!("{name}　{} {symbol}", amounts[i]),
                            Answer::SetAmounts(updated),
                        );
                    }
                }
            }
            if spec.validate(amounts).is_ok() {
                m.push(
                    "confirm-amount",
                    "确认分配",
                    Answer::Submit(Action::Allocate {
                        amounts: amounts.clone(),
                    }),
                );
            }
        }
        other => return Err(format!("尚未接入的练习决策 {other:?}")),
    }
    Ok(m)
}

// Evaluate removal on a copy, including the actual colours spent and energy chosen.
// Let SA apply the spell to a copy so indestructible, damage and overlapping
// types are counted once. Never submit the simulated passes to the real game.
fn sweep_score(g: &Game, who: PlayerId, action: &Action) -> i32 {
    let mut trial = g.clone();
    if trial.submit(who, action.clone()).is_err() {
        return 0;
    }
    for _ in 0..trial.alive().len() {
        let Decision::Priority { player } = trial.pending() else {
            return 0;
        };
        if trial.submit(player, Action::Pass).is_err() {
            return 0;
        }
    }
    // The Meathook Massacre shrinks creatures on entry, one stack item after
    // the spell. Compare actual removals before scoring its death triggers.
    if matches!(action, Action::Cast { card, .. } if g.obj(*card).card.name == "The Meathook Massacre") {
        if !trial.stack.last().is_some_and(|top| {
            top.controller == who && trial.obj(top.source).card.name == "The Meathook Massacre"
        }) {
            return 0;
        }
        for _ in 0..trial.alive().len() {
            let Decision::Priority { player } = trial.pending() else { return 0 };
            if trial.submit(player, Action::Pass).is_err() {
                return 0;
            }
        }
    }
    if let Decision::PickNumber {
        player,
        source: Some(id),
        min,
        max,
        ..
    } = trial.pending()
    {
        if player != who || trial.obj(id).card.name != "Wrath of the Skies" {
            return 0;
        }
        return energy_choice(&trial, who, min, max).0;
    }
    if energy_confirmation(&trial)
        && trial
            .submit(who, Action::PickOptions { picks: vec![0] })
            .is_err()
    {
        return 0;
    }
    let opponent = modes_live::rival(g,who);
    if trial.player(who).life <= 0 {
        return 0;
    }
    if trial.player(opponent).life <= 0 {
        return 1000;
    }
    removal_value(g, &trial, who).max(0)
}

fn energy_choice(g: &Game, who: PlayerId, min: i32, max: i32) -> (i32, i32) {
    let mut best = (i32::MIN, min);
    for n in min..=max {
        let mut trial = g.clone();
        if trial.submit(who, Action::PickNumber { n }).is_err()
            || !energy_confirmation(&trial)
            || trial
                .submit(who, Action::PickOptions { picks: vec![0] })
                .is_err()
        {
            continue;
        }
        let score = removal_value(g, &trial, who);
        if score > best.0 {
            best = (score, n);
        }
    }
    best
}

fn removal_value(g: &Game, trial: &Game, who: PlayerId) -> i32 {
    let mut swing = 0;
    for &id in &g.battlefield {
        if trial.battlefield.contains(&id) {
            continue;
        }
        let c = g.card_view(id);
        let value = 5 + c.power.unwrap_or(0).max(0);
        swing += if c.controller == who { -value } else { value };
    }
    if swing > 0 {
        15 + swing
    } else {
        swing
    }
}

#[test]
fn catalog_keeps_split_aliases_and_dynamic_copy_sources() {
    use mtg_engine::card::script::copy_face::resolve_copied_face;

    let standalone = printing("Bind").script;
    let split = printing("Bind // Liberate").script;
    let db = catalog_db(&[]);
    assert_eq!(db.script_text("Bind").as_deref(), Some(standalone));
    assert_eq!(db.script_text("Bind // Liberate").as_deref(), Some(split));
    for name in ["Start // Fire", "Start // Finish"] {
        assert_eq!(db.script_text(name).as_deref(), Some(printing(name).script));
    }
    drop(db);

    // The override is not static. Both the database and copied-face resolver
    // must keep it alive independently of the caller's temporary string.
    let mut db = {
        let temporary = standalone.replace("Name:Bind", "Name:Bind\n\n");
        catalog_db(&[&temporary])
    };
    let before = db.script_text("Bind").unwrap();
    assert_ne!(before, standalone);
    let face = resolve_copied_face("CopyFaceFrom:Bind").unwrap();
    assert_eq!(face.trim_end(), before.trim_end());
    db.add_custom_card(standalone);
    assert_eq!(db.script_text("Bind").as_deref(), Some(standalone));
    assert_eq!(resolve_copied_face("CopyFaceFrom:Bind").unwrap(), face);
    assert_eq!(db.script_text("Bind // Liberate").as_deref(), Some(split));
}

#[test]
fn bot_does_not_repeat_declined_assist() {
    let a = PlayerId(0);
    let b = PlayerId(1);
    for lands in [4, 5] {
        let fixture = serde_json::from_value(serde_json::json!({
            "name":"Skystreamer",
            "players":[
                {"hand":["Skystreamer"],"library":["Plains"],"battlefield":vec!["Plains";5]},
                {"library":["Island"],"battlefield":["Island"]}
            ],
            "start":{"turn":4,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut catalog_db(&[]), &fixture).unwrap();
        let card = g.player(a).hand[0];
        let assisted = g.legal_actions_of_card(a, card).into_iter().find(|a| {
            matches!(a,Action::Cast{choices,..} if choices.assist.is_some())
        }).expect("human assist must remain available");
        if lands==4 {
            let land=g.battlefield[0];
            std::sync::Arc::make_mut(&mut g.objects[land.0 as usize]).tapped=true;
            g.submit(a,assisted).unwrap();
            g.submit(b,Action::PickNumber{n:0}).unwrap();
            assert!(g.stack.is_empty() && g.player(a).hand.contains(&card));
            assert!(matches!(bot(&g,a),Action::Pass));
        } else {
            assert!(matches!(bot(&g,a),Action::Cast{choices,..} if choices.assist.is_none()));
        }
    }
}

#[test]
fn bot_reserves_pact_mana_through_the_next_upkeep() {
    let (a, b) = (PlayerId(0), PlayerId(1));
    let mut db = catalog_db(&[]);
    for (lands, payable) in [
        (vec![], false),
        (vec!["Forest"; 3], false),
        (vec!["Forest", "Plains", "Plains", "Plains"], false),
        // The opponent still has combat and removal before our next upkeep.
        (vec!["Forest", "Forest", "Forest", "Llanowar Elves"], false),
        (vec!["Forest", "Forest", "Plains", "Plains"], true),
    ] {
        let fixture = serde_json::from_value(serde_json::json!({
            "name":"Summoner's Pact before the first land",
            "players":[
                {"hand":["Summoner's Pact","Summoner's Pact"],
                 "library":["Runeclaw Bear","Forest","Forest"],"battlefield":lands},
                {"library":["Island","Island"]}
            ],
            "start":{"turn":2,"active":1,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        for &id in &g.battlefield {
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).tapped = true;
        }
        g.submit(b, Action::Pass).unwrap();
        let first = g.player(a).hand[0];
        assert!(g.check_action(a, &Action::cast(first, vec![])).is_ok());
        let cast = bot(&g, a);
        if !payable {
            assert!(matches!(cast, Action::Pass));
            continue;
        }
        assert!(matches!(cast, Action::Cast { .. }));
        assert!(g.battlefield.iter().all(|&id| g.obj(id).tapped));
        g.submit(a, cast).unwrap();
        // Do not use the same four lands for two Pacts, even in response.
        assert!(matches!(bot(&g, a), Action::Pass));
        let mut saw_delay = false;
        for _ in 0..80 {
            if g.active == a && g.step == mtg_engine::Step::Main1 { break; }
            let (seat, fallback) = default_answer(&g).expect("Pact must not lose the game");
            // Once the upkeep starts a new Pact would be due a turn later.
            // Pass priority there to isolate payment of the original one.
            let action = if seat == a && !(g.active == a && matches!(g.pending(), Decision::Priority { .. })) {
                bot(&g, a)
            } else { fallback };
            if !g.mem.delayed.is_empty() && seat == a && matches!(g.pending(), Decision::Priority { .. }) {
                saw_delay = true;
                assert!(matches!(action, Action::Pass));
            }
            g.submit(seat, action).unwrap();
        }
        assert!(saw_delay && g.active == a && g.step == mtg_engine::Step::Main1);
        assert!(g.game_over.is_none() && g.mem.delayed.is_empty());
        assert!(g.battlefield.iter().all(|&id| g.obj(id).tapped));
    }
}

#[test]
fn bot_can_protect_a_winning_spell_with_pact_of_negation() {
    let fixture = serde_json::from_value(serde_json::json!({
        "name":"Pact protecting lethal damage",
        "players":[
            {"hand":["Lightning Bolt","Pact of Negation"],"library":["Forest"],"battlefield":["Mountain"]},
            {"life":3,"hand":["Counterspell"],"library":["Island"],"battlefield":["Island","Island"]}
        ],
        "start":{"turn":3,"active":0,"phase":"main1"}
    })).unwrap();
    let (a, b) = (PlayerId(0), PlayerId(1));
    let mut g = mtg_engine::scenario::build(&mut catalog_db(&[]), &fixture).unwrap();
    g.submit(a, Action::cast(g.player(a).hand[0], vec![Target::Player(b)])).unwrap();
    g.submit(a, Action::Pass).unwrap();
    g.submit(b, Action::cast(g.player(b).hand[0], vec![Target::Object(g.stack[0].source)])).unwrap();
    g.submit(b, Action::Pass).unwrap();
    let reply = bot(&g, a);
    assert_eq!(single_target(&reply), Some(Target::Object(g.stack[1].source)));
    g.submit(a, reply).unwrap();
    for _ in 0..4 {
        let Decision::Priority { player } = g.pending() else { break };
        g.submit(player, Action::Pass).unwrap();
    }
    assert_eq!(g.game_over, Some(vec![a]));
}

#[test]
fn bot_can_return_an_uncounterable_spell_without_spending_a_second_answer() {
    let fixture = serde_json::from_value(serde_json::json!({
        "name": "Supreme Verdict",
        "players":[
            {"hand":["Supreme Verdict"], "library":["Plains"], "battlefield":["Plains","Plains","Island","Island"]},
            {"hand":["Counterspell",SINK,SINK], "library":["Island"], "battlefield":vec!["Island"; 6]}
        ],
        "start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap();
    let mut g = mtg_engine::scenario::build(&mut catalog_db(&[]), &fixture).unwrap();
    let (a, b) = (PlayerId(0), PlayerId(1));
    let verdict = g.player(a).hand[0];
    g.submit(a, Action::cast(verdict, vec![])).unwrap();
    g.submit(a, Action::Pass).unwrap();
    let source = g.stack[0].source;
    assert!(g.spell_uncounterable(source));
    let action = bot(&g, b);
    assert!(matches!(&action,Action::Cast{card,..} if g.obj(*card).card.name == SINK));
    assert_eq!(single_target(&action), Some(Target::Object(source)));
    g.submit(b, action).unwrap();
    assert!(matches!(bot(&g, b), Action::Pass));
    g.submit(b, Action::Pass).unwrap();
    g.submit(a, Action::Pass).unwrap();
    assert!(g.stack.is_empty());
    assert_eq!(g.obj(g.player(a).hand[0]).moved_from, Some(source));
}

#[test]
fn bot_returns_a_creature_without_looking_up_a_token_printing() {
    let state = serde_json::from_value(serde_json::json!({
        "name":"Primadox and Slivers",
        "players":[{"hand":["Hive Stirrings"], "library":["Plains","Plains"],
                    "battlefield":["Roaring Primadox","Memnite","Plains","Plains","Plains"]},
                   {"library":["Island","Island"]}],
        "start":{"turn":4,"active":0,"phase":"main1"}
    })).unwrap();
    let mut g = mtg_engine::scenario::build(&mut catalog_db(&[]), &state).unwrap();
    let a = PlayerId(0);
    g.submit(a,Action::cast(g.player(a).hand[0],vec![])).unwrap();
    for _ in 0..128 {
        if let Decision::PickCards{purpose:Purpose::Search,options,..}=g.pending(){
            assert_eq!(options.iter().filter(|&&id|g.obj(id).token).count(),2);
            let answer=bot(&g,a);
            assert!(matches!(&answer,Action::PickCards{cards} if cards.len()==1 && g.obj(cards[0]).card.name=="Memnite"));
            g.submit(a,answer).unwrap();
            return;
        }
        let (who,action)=default_answer(&g).unwrap();
        g.submit(who,action).unwrap();
    }
    panic!("no upkeep return");
}

#[test]
fn bot_keeps_the_bounce_land_and_returns_a_spent_land() {
    let mut db = catalog_db(&[]);
    let a = PlayerId(0);
    for empty in [false, true] {
        let state = serde_json::from_value(serde_json::json!({
            "name":"bounce bot", "players":[
                {"hand":["Azorius Chancery"],"library":["Island"],
                 "battlefield":vec!["Forest"; if empty {0} else {2}]},
                {"library":["Island"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &state).unwrap();
        if empty {
            assert!(matches!(bot(&g, a), Action::Pass));
            continue;
        }
        let tapped = g.battlefield[1];
        g.submit(a, g.legal_mana_actions(a, &|id| id == tapped)[0].clone())
            .unwrap();
        g.submit(a, bot(&g, a)).unwrap();
        g.submit(a, Action::Pass).unwrap();
        g.submit(PlayerId(1), Action::Pass).unwrap();
        let choice = bot(&g, a);
        assert!(matches!(&choice,Action::PickCards{cards} if cards.as_slice()==[tapped]));
        g.submit(a, choice).unwrap();
        assert_eq!(g.obj(g.player(a).hand[0]).moved_from, Some(tapped));
    }
}

#[test]
fn bot_casts_flashback_from_the_graveyard() {
    let mut db = catalog_db(&[]);
    let who = PlayerId(0);
    for p in CARDS.iter().filter(|p| p.chain.is_some_and(|c| c.target == "flashback")) {
        let mut lands = Vec::new();
        for m in p.chain.unwrap().cost.split_whitespace() {
            if let Ok(n) = m.parse::<usize>() {
                lands.extend(vec!["Forest"; n]);
            } else {
                lands.push(match m {
                    "U" => "Island", "G" => "Forest", "B" => "Swamp",
                    "R" => "Mountain", "W" => "Plains", _ => panic!("{m}"),
                });
            }
        }
        let state = serde_json::from_value(serde_json::json!({
            "name": p.name, "players":[
                {"battlefield":lands,"graveyard":[p.name],"library":["Forest"]},
                {"library":["Island"]}],
            "start":{"active":0,"turn":5,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &state).unwrap();
        let action = bot(&g, who);
        assert!(matches!(&action, Action::Cast{card, choices}
            if choices.flashback && *card == g.player(who).graveyard[0]), "{}: {action:?}", p.name);
        g.submit(who, action).unwrap();
        assert_eq!(g.stack.len(), 1);
    }
}

#[test]
fn bot_enchants_the_right_side_or_passes() {
    let mut db = catalog_db(&[]);
    for (name, good, land) in [
        ("Holy Strength", true, "Plains"),
        ("Dead Weight", false, "Swamp"),
    ] {
        for both in [false, true] {
            let state = serde_json::from_value(serde_json::json!({
                "name":name, "players":[
                    {"hand":[name],"library":[land],"battlefield": if both || !good {vec![land,"Savannah Lions"]} else {vec![land]}},
                    {"library":["Island"],"battlefield":vec!["Savannah Lions";usize::from(both || good)]}],
                "start":{"turn":4,"active":0,"phase":"main1"}
            })).unwrap();
            let g = mtg_engine::scenario::build(&mut db, &state).unwrap();
            let a = PlayerId(0);
            let action = bot(&g, a);
            if both {
                assert_eq!(
                    single_target(&action),
                    Some(Target::Object(g.battlefield[if good { 1 } else { 2 }]))
                );
            } else {
                assert!(matches!(action, Action::Pass));
            }
        }
    }
}

#[test]
fn bot_does_not_loop_free_equip_or_kill_its_only_host() {
    let mut db = catalog_db(&[]);
    for (tool, expected) in [
        ("Shuko", true),
        ("Lightning Greaves", true),
        ("Barbed Battlegear", false),
    ] {
        let state=serde_json::from_value(serde_json::json!({
            "name":tool, "players":[
                {"library":["Plains"],"battlefield":["Plains","Plains",tool,"Savannah Lions","Savannah Lions"]},
                {"library":["Island"]}],
            "start":{"turn":3,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &state).unwrap();
        let a = PlayerId(0);
        let src = g.battlefield[2];
        assert!(!g.legal_actions_of_card(a, src).is_empty());
        let action = bot(&g, a);
        if !expected {
            assert!(matches!(action, Action::Pass));
            continue;
        }
        assert!(matches!(action, Action::Activate{source,..} if source==src));
        g = after_top_resolves(&g, Some((a, &action))).unwrap();
        assert!(g.obj(src).attached_to.is_some());
        assert!(matches!(bot(&g, a), Action::Pass));
    }
}

#[test]
fn bot_considers_both_sides_of_shrivel() {
    let mut db = catalog_db(&[]);
    for (own, opposing, cast) in [(0, 0, false), (1, 0, false), (1, 1, false), (1, 2, true)] {
        let mut field = vec!["Swamp"; 2];
        field.extend(vec!["Savannah Lions"; own]);
        let state = serde_json::from_value(serde_json::json!({
            "name":"Shrivel", "players":[
                {"hand":["Shrivel"],"library":["Swamp"],"battlefield":field},
                {"library":["Plains"],"battlefield":vec!["Savannah Lions";opposing]}],
            "start":{"turn":4,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let g = mtg_engine::scenario::build(&mut db, &state).unwrap();
        let a = PlayerId(0);
        let card = g.player(a).hand[0];
        assert_eq!(
            matches!(bot(&g,a), Action::Cast{card:id,..} if id==card),
            cast
        );
        assert!(g.stack.is_empty() && g.battlefield.len() == 2 + own + opposing);
    }
}

#[test]
fn bot_uses_graveyard_abilities_on_its_own_team() {
    let mut db = catalog_db(&[]);
    for (name, ally) in [("Slitherhead", true), ("Slitherhead", false), ("Dregscape Zombie", false)] {
        let field = if ally { vec!["Swamp","Memnite"] } else { vec!["Swamp"] };
        let fixture = serde_json::from_value(serde_json::json!({
            "name":name, "players":[
                {"graveyard":[name],"library":["Swamp"],"battlefield":field},
                {"battlefield":["Grizzly Bears"],"library":["Island"]}],
            "start":{"turn":3,"active":0,"phase":"main1"}
        })).unwrap();
        let g = mtg_engine::scenario::build(&mut db,&fixture).unwrap();
        let who = PlayerId(0);
        let action = bot(&g,who);
        assert!(g.check_action(who,&action).is_ok());
        if ally {
            assert_eq!(single_target(&action),Some(Target::Object(g.battlefield[1])));
        } else if name=="Slitherhead" {
            assert!(matches!(action,Action::Pass));
        } else {
            assert!(matches!(action,Action::Activate{source,..} if source==g.player(who).graveyard[0]));
        }
    }
}

#[test]
fn lands_keep_granted_mana_separate_from_printed_actions() {
    let mut db = catalog_db(&[]);
    let player = PlayerId(0);
    for (land, grants, count) in [
        ("Maze of Ith", vec!["Urborg, Tomb of Yawgmoth", "Yavimaya, Cradle of Growth"], 2),
        ("Maze of Ith", vec!["Chromatic Lantern"], 5),
        ("Mistvault Bridge", vec!["Chromatic Lantern"], 7),
    ] {
        let mut board = vec![land];
        board.extend(grants);
        let fixture = serde_json::from_value(serde_json::json!({
            "name":"granted tap abilities", "players":[{"battlefield":board},{}],
            "start":{"turn":4,"active":0,"phase":"main1"}
        })).unwrap();
        let g = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        let id = g.battlefield[0];
        let key = format!("card:{}", id.0 + 1);
        let priority = menu(&g, &Selection::default(), false).unwrap();
        assert!(priority.choices.iter().any(|c| c.key == key &&
            matches!(c.answer, Answer::PermanentMenu(Some(source)) if source == id)));
        let sel = Selection { permanent: Some(id), ..Default::default() };
        let options = menu(&g, &sel, false).unwrap();
        let mut actions = g.legal_mana_actions(player, &|source| source == id);
        assert_eq!(actions.len(), count);
        let mut keys = std::collections::HashSet::new();
        for choice in options.choices {
            assert!(keys.insert(choice.key));
            if let Answer::Submit(action @ Action::ActivateMana { .. }) = choice.answer {
                let index = actions.iter().position(|a| a == &action).unwrap();
                actions.swap_remove(index);
                let mut paid = g.clone();
                paid.submit(player, action).unwrap();
                assert!(paid.obj(id).tapped);
            }
        }
        assert!(actions.is_empty(), "missing mana actions on {land}: {actions:?}");
    }
}

#[test]
fn priority_skips_lethal_auto_taps_but_keeps_safe_casts_and_mana() {
    let mut db = catalog_db(&[]);
    let who = PlayerId(0);
    for life in [2, 3] {
        let fixture = serde_json::from_value(serde_json::json!({
            "name":"double pain",
            "players":[
                {"hand":["Raging Regisaur","Yotian Dissident"],"life":life,"library":["Mountain"],
                 "battlefield":["Mana Confluence","Plains","Mana Confluence","Plains","Mana Confluence"]},
                {"library":["Plains"]}
            ],
            "start":{"turn":23,"active":0,"phase":"main1"}
        })).unwrap();
        let g = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        let options = menu(&g, &Selection::default(), false).unwrap();
        let offered = |id: ObjectId| options.choices.iter().any(|c| c.key == format!("card:{}",id.0+1));
        assert_eq!(offered(g.player(who).hand[0]), life > 2);
        assert!(offered(g.player(who).hand[1]));
        assert!(offered(g.battlefield[0]));
        assert!(options.choices.iter().any(|c| c.key == "ok"));
        assert_eq!(g.player(who).life, life);
        for c in options.choices {
            if let Answer::Submit(action @ Action::Cast { .. }) = c.answer {
                let mut preview = g.clone();
                crate::payment::submit(&mut preview, who, action).unwrap();
                assert!(preview.player(who).life > 0);
            }
        }
    }
}

#[test]
fn flashback_counts_copied_pain_lands_before_offering_targets() {
    let mut db = catalog_db(&[]);
    let who = PlayerId(0);
    for life in [6, 7] {
        let fixture = serde_json::from_value(serde_json::json!({
            "name":"copied pain lands",
            "players":[
                {"graveyard":["Flash Photography"],"life":life,"library":["Mountain"],
                 "battlefield":vec!["Mana Confluence";6]},
                {"library":["Plains"]}
            ],
            "start":{"turn":17,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        for id in g.battlefield.clone().into_iter().skip(3) {
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize]).token = true;
        }
        assert_eq!(mana_at_risk(&g, who), 6);
        let id = g.player(who).graveyard[0];
        let options = menu(&g, &Selection::default(), false).unwrap();
        assert_eq!(options.choices.iter().any(|c| c.key == format!("card:{}", id.0+1)), life > 6);
        assert!(options.choices.iter().any(|c| c.key == format!("card:{}", g.battlefield[5].0+1)));
        assert_eq!(g.player(who).life, life);
    }
}

#[test]
fn bot_prefers_mana_and_avoids_lethal_phyrexian_cost() {
    let mut db = catalog_db(&[]);
    for (life, green, expected) in [(20,2,Some(0)), (20,1,Some(1)), (5,0,Some(2)), (4,0,None)] {
        let mut lands=vec!["Wastes";4];
        lands.extend(vec!["Forest";green]);
        let fixture=serde_json::from_value(serde_json::json!({
            "name":"Phyrexian payment","players":[
                {"hand":["Thundering Tanadon"],"life":life,"library":["Forest"],"battlefield":lands},
                {"library":["Island"]}],"start":{"turn":8,"active":0,"phase":"main1"}
        })).unwrap();
        let g=mtg_engine::scenario::build(&mut db,&fixture).unwrap();
        let paid=match bot(&g,PlayerId(0)) { Action::Cast{choices,..}=>Some(choices.phyrexian_life), _=>None };
        assert_eq!(paid,expected,"life {life} green {green}");
    }
}

#[test]
fn bot_checks_both_life_totals_before_sweeping() {
    let mut db = catalog_db(&[]);
    for (life, enemy, victims, cast) in [(2,20,vec!["Savannah Lions"],false),(3,2,vec![],true)] {
        let fixture = serde_json::from_value(serde_json::json!({
            "name":"Steam Blast",
            "players":[
                {"hand":["Steam Blast"],"life":life,"library":["Mountain"],"battlefield":["Mountain","Mountain","Mountain"]},
                {"library":["Plains"],"life":enemy,"battlefield":victims}
            ],
            "start":{"turn":8,"active":0,"phase":"main1"}
        })).unwrap();
        let g = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        assert_eq!(matches!(bot(&g,PlayerId(0)), Action::Cast{..}),cast);
    }
}

#[test]
fn bot_only_sweeps_an_unfavorable_board() {
    let mut db = catalog_db(&[]);
    for (own, theirs, cast) in [
        (false, true, true),
        (true, false, false),
        (false, false, false),
        (true, true, false),
    ] {
        let mut field = vec!["Plains"; 4];
        if own {
            field.push("Savannah Lions");
        }
        let opposing = if theirs {
            vec!["Savannah Lions"]
        } else {
            vec![]
        };
        let fixture = serde_json::from_value(serde_json::json!({
            "name":"Day of Judgment",
            "players":[
                {"hand":["Day of Judgment"],"library":["Plains"],"battlefield":field},
                {"library":["Plains"], "battlefield":opposing}
            ],
            "start":{"turn":8,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let g = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        let a = PlayerId(0);
        let sweeper = g.player(a).hand[0];
        assert!(!g.legal_actions_of_card(a, sweeper).is_empty());
        let decision = bot(&g, a);
        assert_eq!(
            matches!(decision, Action::Cast{card,..} if card==sweeper),
            cast,
            "own={own} opponent={theirs} decision={decision:?}"
        );
        assert!(g.stack.is_empty() && g.player(a).hand == [sweeper]);
        assert!(g.battlefield.iter().all(|&id| !g.obj(id).tapped));
    }
}

#[test]
fn bot_uses_disfigure_on_opponent_and_protects_its_own_bear() {
    let mut db = catalog_db(&[]);
    for (protection, remaining) in [("Blossoming Defense", 4), ("Giant Growth", 3)] {
        let fixture=serde_json::from_value(serde_json::json!({
      "name":"Protect the bear once",
      "players":[
         {"hand":["Disfigure"],"library":["Island"],"battlefield":["Swamp","Runeclaw Bear"]},
         {"hand":[protection, protection],"library":["Island"],"battlefield":["Forest","Forest","Runeclaw Bear"]}],
       "start":{"turn":2,"active":0,"phase":"main1"}
    })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        let (a, b) = (PlayerId(0), PlayerId(1));
        let id = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).controller == b && g.is_creature(id))
            .unwrap();
        let kill = bot(&g, a);
        assert_eq!(single_target(&kill), Some(Target::Object(id)));
        g.submit(a, kill).unwrap();
        g.submit(a, Action::Pass).unwrap();
        let protect = bot(&g, b);
        assert_eq!(single_target(&protect), Some(Target::Object(id)));
        g.submit(b, protect).unwrap();
        for pass in 0..4 {
            let Decision::Priority { player } = g.pending() else {
                panic!("expected priority")
            };
            if pass >= 2 && player == b {
                assert!(matches!(bot(&g, b), Action::Pass), "{protection}");
            }
            g.submit(player, Action::Pass).unwrap();
        }
        assert!(g.stack.is_empty());
        assert_eq!(g.card_view(id).toughness, Some(remaining));
    }
}

#[test]
fn bot_rechecks_conditional_removal_after_a_response() {
    let mut db = catalog_db(&[]);
    for (spell, response, saves) in [
        ("Cruel Cut", "Giant Growth", true),
        ("Defenestrate", "Mighty Leap", true),
        ("Doom Blade", "Adamant Will", true),
        ("Feed the Serpent", "Adamant Will", false),
        ("Go for the Throat", "Giant Growth", false),
    ] {
        let fixture=serde_json::from_value(serde_json::json!({
          "name":spell,"players":[
            {"battlefield":vec!["Swamp";8],"hand":[spell,spell],"library":["Swamp"]},
            {"battlefield":["Forest","Plains","Runeclaw Bear"],"hand":[response],"library":["Plains"]}],
          "start":{"turn":3,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        let (a, b) = (PlayerId(0), PlayerId(1));
        let id = *g.battlefield.iter().find(|&&id| g.is_creature(id)).unwrap();
        let cast = bot(&g, a);
        assert_eq!(single_target(&cast), Some(Target::Object(id)), "{spell}");
        g.submit(a, cast).unwrap();
        assert!(matches!(bot(&g, a), Action::Pass), "{spell} cast twice");
        g.submit(a, Action::Pass).unwrap();
        let reply = bot(&g, b);
        assert_eq!(
            single_target(&reply),
            saves.then_some(Target::Object(id)),
            "{spell} vs {response}"
        );
        // Also play the ineffective responses, verifying actual resolution independently.
        let protect = g.player(b).hand[0];
        g.submit(b, Action::cast(protect, vec![Target::Object(id)]))
            .unwrap();
        for _ in 0..4 {
            let Decision::Priority { player } = g.pending() else {
                panic!("{spell}")
            };
            g.submit(player, Action::Pass).unwrap();
        }
        assert_eq!(g.battlefield.contains(&id), saves, "{spell} vs {response}");
        if spell == "Feed the Serpent" {
            assert_eq!(g.player(b).exile.len(), 1);
        }
        if spell == "Go for the Throat" {
            assert_eq!(g.player(b).graveyard.len(), 2);
        }
    }
}

#[test]
fn bot_grants_vigilance_before_attacking_and_reach_before_blocking() {
    let mut db = catalog_db(&[]);
    let fixture = serde_json::from_value(serde_json::json!({
        "name":"Combat keyword timing",
        "players":[
            {"library":["Island"],"battlefield":["Plains","Bastion Mastodon","Wind Drake"]},
            {"library":["Island"],"battlefield":["Forest","Wall of Tanglecord"]}],
        "start":{"turn":3,"active":0,"phase":"main1"}
    }))
    .unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
    let find = |name: &str| {
        *g.battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == name)
            .unwrap()
    };
    let (mastodon, wall, drake) = (
        find("Bastion Mastodon"),
        find("Wall of Tanglecord"),
        find("Wind Drake"),
    );
    let mut activated = vec![];
    for _ in 0..32 {
        let (who, _) = default_answer(&g).unwrap();
        let play = bot(&g, who);
        if let Action::Activate { source, .. } = &play {
            activated.push((*source, g.step));
        }
        if matches!(play, Action::DeclareBlockers { .. }) {
            assert_eq!(
                activated,
                [
                    (mastodon, mtg_engine::Step::Main1),
                    (wall, mtg_engine::Step::DeclareAttackers)
                ]
            );
            assert!(!g.card_view(mastodon).tapped);
            assert!(g.can_block(wall, drake));
            return;
        }
        g.submit(who, play).unwrap();
    }
    panic!("did not reach declare blockers")
}

// Only evaluate one known effect. Never answer a choice on the opponent's behalf.
fn after_top_resolves(g: &Game, response: Option<(PlayerId, &Action)>) -> Option<Game> {
    let mut trial = g.clone();
    if let Some((player, action)) = response {
        trial.submit(player, action.clone()).ok()?;
    }
    let depth = trial.stack.len();
    for _ in 0..trial.alive().len() {
        let Decision::Priority { player } = trial.pending() else {
            return None;
        };
        trial.submit(player, Action::Pass).ok()?;
        // Some seats already passed. A new target prompt from the departing
        // permanent belongs to the next trigger, not the removal spell.
        if trial.stack.len() != depth && trial.resolving.is_none() {
            break;
        }
    }
    (trial.stack.len() + 1 == depth).then_some(trial)
}

// Simulate once for the whole battlefield. A symmetric sweeper or combat trick
// can help both sides, and a non-targeting spell can also save a shrouded ally.
fn group_pump_score(g: &Game, who: PlayerId, action: &Action, script: &str) -> i32 {
    use mtg_engine::Step::*;
    let Some(mut after) = after_top_resolves(g, Some((who, action))) else {
        return 0;
    };
    let responding = !g.stack.is_empty();
    let before = if responding {
        if g.stack.last().unwrap().controller == who {
            return 0;
        }
        let (Some(before), Some(saved)) = (
            after_top_resolves(g, None),
            after_top_resolves(&after, None),
        ) else {
            return 0;
        };
        after = saved;
        Some(before)
    } else {
        None
    };
    let base = before.as_ref().unwrap_or(g);
    let mut score = 0;
    for &id in &g.battlefield {
        if !g.is_creature(id) {
            continue;
        }
        let v = g.card_view(id);
        let side = if v.controller == who { 1 } else { -1 };
        let stayed = base.battlefield.contains(&id);
        let remains = after.battlefield.contains(&id);
        if stayed != remains {
            score += side * if remains { 40 } else { -40 };
        }
        if !remains || responding {
            continue;
        }
        let new = after.card_view(id);
        let power = new.power.unwrap_or(0) - v.power.unwrap_or(0);
        let toughness = new.toughness.unwrap_or(0) - v.toughness.unwrap_or(0);
        let gained = new.keywords.iter().any(|k| !v.keywords.contains(k));
        if g.active == who
            && g.step == Main1
            && side > 0
            && !v.tapped
            && (script.contains("Types:Sorcery") || script.contains("KW$ Vigilance"))
            && after.attack_candidates().contains(&id)
            && (power > 0 || gained)
        {
            score += 6;
        }
        if let Some(combat) = &g.combat {
            if g.step == DeclareAttackers
                && side > 0
                && gained
                && combat
                    .attackers
                    .iter()
                    .any(|&(a, _)| !g.can_block(id, a) && after.can_block(id, a))
            {
                score += 7;
            }
            if g.step == DeclareBlockers {
                let engaged = combat.blocks.iter().any(|&(b, a)| id == b || id == a);
                if engaged || combat.attackers.iter().any(|&(a, _)| a == id) {
                    score += side
                        * (power * 2
                            + if engaged { toughness } else { 0 }
                            + if gained { 2 } else { 0 });
                }
            }
        }
    }
    score.max(0)
}

// Do not let the action list order decide which side receives damage or a buff.
// Only use public information about targets. A spell with no useful target can wait.
// Use the current layer result, including marked damage and earlier pumps.
// Wait for the modifier to resolve before deciding whether to pay again.
fn pump_score(
    g: &Game,
    who: PlayerId,
    action: &Action,
    source: ObjectId,
    spec: PumpSpec,
    script: &str,
) -> i32 {
    use mtg_engine::Step::*;
    let target = match single_target(action) {
        Some(Target::Object(id)) => id,
        None if !spec.targeted => source,
        _ => return 0,
    };
    if !g.battlefield.contains(&target) {
        return 0;
    }
    let v = g.card_view(target);
    let [power, toughness] = spec.delta;
    let after = v.toughness.unwrap_or(0) + toughness - v.damage;
    if let Some(top) = g.stack.last() {
        if v.controller != who
            || top.controller == who
            || after <= 0
            || !top
                .targets
                .iter()
                .flatten()
                .any(|t| *t == Target::Object(target))
        {
            return 0;
        }
        // Save a creature facing removal. Re-evaluate the new legality after
        // resolution so we don't cast every protection spell on one threat.
        if v.keywords.iter().any(|k| {
            matches!(
                k,
                mtg_engine::card::Keyword::Hexproof | mtg_engine::card::Keyword::Shroud
            )
        }) {
            return 0;
        }
        let protects_target = script.contains("KW$ Hexproof") || script.contains("KW$ Shroud");
        if g.party_name(top.source).is_none() && !g.obj(top.source).token && !matches!(g.obj(top.source).card.name.as_str(),HERO_EMBLEM|BEAST_EMBLEM|OKO_EMBLEM) {
            let pending = printing(&g.obj(top.source).card.name);
            let threat = pending.script;
            if !pending.removal.is_empty() || !pending.damage.is_empty() {
                // A response may invalidate a filter (power, flying...) without
                // granting hexproof. Ask SA again after resolving both objects.
                if after_top_resolves(g, None).is_some_and(|t| t.battlefield.contains(&target)) {
                    return 0;
                }
                if after_top_resolves(g, Some((who, action)))
                    .and_then(|t| after_top_resolves(&t, None))
                    .is_some_and(|t| t.battlefield.contains(&target))
                {
                    return 35;
                }
                // Two toughness boosts can still combine to save a creature.
                return if toughness > 0 && threat.contains("$ DealDamage ") {
                    20
                } else {
                    0
                };
            }
            let shrink = threat.contains("NumDef$ -") || threat.contains("CounterType$ M1M1");
            if (threat.contains("$ Destroy ") || threat.contains("$ DealDamage ") || shrink)
                && after_top_resolves(g, None)
                    .is_some_and(|trial| trial.battlefield.contains(&target))
            {
                return 0;
            }
            if protects_target {
                return 35;
            }
            if (threat.contains("$ Destroy ") || threat.contains("$ DealDamage "))
                && script.contains("Indestructible")
                && !v
                    .keywords
                    .contains(&mtg_engine::card::Keyword::Indestructible)
            {
                return 32;
            }
            if toughness > 0 && (shrink || threat.contains("$ DealDamage ")) {
                return 20;
            }
        } else if protects_target {
            return 35;
        }
        return 0;
    }
    let fighting = g.combat.as_ref().is_some_and(|c| {
        c.attackers.iter().any(|&(id, _)| id == target)
            || c.blocks.iter().any(|&(id, _)| id == target)
    });
    // Spend spare mana at the opponent's end step only on lasting changes.
    let lasting = script.contains("$ PutCounter ") && g.active != who && g.step == End;
    if v.controller != who {
        if toughness < 0 && after <= 0 {
            return 50 + v.power.unwrap_or(0).max(0);
        }
        return if power < 0
            && (lasting || fighting && matches!(g.step, DeclareAttackers | DeclareBlockers))
        {
            5
        } else {
            0
        };
    }
    if after <= 0 || (power <= 0 && toughness <= 0 && (power < 0 || toughness < 0)) {
        return 0;
    }
    if lasting && toughness > 0 {
        return 4;
    }
    if g.active == who && g.step == Main1 && !v.tapped {
        if script.contains("KW$ Haste") && g.summoning_sick_for_abilities(target) {
            return 9;
        }
        if (script.contains("Types:Sorcery")
            || (script.contains("KW$ Vigilance")
                && !v.keywords.contains(&mtg_engine::card::Keyword::Vigilance)))
            && g.attack_candidates().contains(&target)
        {
            return 6;
        }
    }
    if g.active != who
        && g.step == DeclareAttackers
        && !v.tapped
        && (script.contains("KW$ Reach") || script.contains("KW$ Flying"))
    {
        if let Some(trial) = after_top_resolves(g, Some((who, action))) {
            if trial.battlefield.contains(&target)
                && g.combat.as_ref().is_some_and(|c| {
                    c.attackers.iter().any(|&(attacker, _)| {
                        !g.can_block(target, attacker) && trial.can_block(target, attacker)
                    })
                })
            {
                return 7;
            }
        }
    }
    if !fighting || !matches!(g.step, DeclareAttackers | DeclareBlockers) {
        return 0;
    }
    if script.contains("KW$ Flying")
        && g.active == who
        && g.step == DeclareAttackers
        && !v.keywords.contains(&mtg_engine::card::Keyword::Flying)
    {
        return 7;
    }
    if g.step != DeclareBlockers {
        return 0;
    }
    if power > 0 {
        return 6;
    }
    let blocked = g
        .combat
        .as_ref()
        .is_some_and(|c| c.blocks.iter().any(|&(b, a)| a == target || b == target));
    if blocked && toughness > 0 {
        return 4;
    }
    // Do not spend all available mana granting the same keyword.
    if script.contains("KW$ ") {
        if let Some(trial) = after_top_resolves(g, Some((who, action))) {
            if trial.battlefield.contains(&target)
                && trial.card_view(target).keywords.iter().any(|k| {
                    use mtg_engine::card::Keyword::*;
                    !matches!(k, Vigilance | Reach | Flying | Haste | Hexproof | Shroud)
                        && !v.keywords.contains(k)
                })
            {
                return 3;
            }
        }
    }
    0
}

// Evaluate only the single printed activation selected by the catalog.
// Let SA decide legality, payment and the effect of a response on the stack.
fn activated_score(
    g: &Game,
    who: PlayerId,
    action: &Action,
    source: ObjectId,
    spec: ActivatedSpec,
) -> i32 {
    let target = single_target(action);
    // Score the actual defender, including a player across the table or
    // their permanent. The next living seat only works in a duel.
    let opponent = match target {
        Some(Target::Player(p)) if p != who && !g.same_team(who,p) => p,
        Some(Target::Object(id)) if g.obj(id).controller != who
            && !g.same_team(who,g.obj(id).controller) => g.obj(id).controller,
        _ => modes_live::rival(g,who),
    };
    let offered = g.stack.last();
    if spec.choose_sacrifice {
        let Action::Activate { choices, .. } = action else {
            return 0;
        };
        let Some(&fodder) = choices
            .sacrifice
            .first()
            .or_else(|| choices.cost_picks.iter().flatten().next())
        else {
            return 0;
        };
        // Do not turn the whole board into marginal life or cards. Spend
        // real permanents for lethal, or in response to losing that object.
        if offered.is_some_and(|s| s.controller == who) {
            return 0;
        }
        let token = g.obj(fodder).token;
        if let Activation::DealDamage(n) = spec.effect {
            if target == Some(Target::Player(opponent)) && g.player(opponent).life <= n as i32 {
                return if token { 1001 } else { 1000 };
            }
        }
        let threatened = offered.is_some_and(|s| {
            s.targets
                .iter()
                .flatten()
                .any(|&t| t == Target::Object(fodder))
        }) && after_top_resolves(g, None)
            .is_some_and(|t| !t.battlefield.contains(&fodder));
        match spec.effect {
            Activation::GainLife(_) if threatened => return 8,
            Activation::Draw(n) if threatened || (token && offered.is_none()) => {
                return if g.player(who).library.len() > n {
                    8
                } else {
                    0
                };
            }
            Activation::DealDamage(_) if threatened => {}
            Activation::DealDamage(_) if token && matches!(target, Some(Target::Object(_))) => {}
            _ => return 0,
        }
    }
    let sacrificing_creature = spec.sacrifices_source && g.is_creature(source);
    let threatened = || {
        offered.is_some_and(|s| {
            s.controller != who
                && s.targets
                    .iter()
                    .flatten()
                    .any(|&t| t == Target::Object(source))
        }) && after_top_resolves(g, None).is_some_and(|t| !t.battlefield.contains(&source))
    };
    match spec.effect {
        Activation::Equip => {
            // Do not shuttle a zero-cost Equipment back and forth. The engine
            // still offers legal re-equips (including the same host) to humans.
            let Some(Target::Object(host)) = target else {
                return 0;
            };
            if g.obj(source).attached_to.is_some() || !g.stack.is_empty() {
                return 0;
            }
            let Some(trial) = after_top_resolves(g, Some((who, action))) else {
                return 0;
            };
            if !trial.battlefield.contains(&host) || trial.obj(source).attached_to != Some(host) {
                return 0;
            }
            let before = g.card_view(host);
            let after = trial.card_view(host);
            if before.power == after.power
                && before.toughness == after.toughness
                && after.keywords.iter().all(|k| before.keywords.contains(k))
            {
                return 0;
            }
            let ready =
                g.step == mtg_engine::Step::Main1 && trial.attack_candidates().contains(&host);
            4 + i32::from(ready) * 8 + after.power.unwrap_or(0).clamp(0, 5)
        }
        Activation::Peek(_) => {
            // No hidden information in the score. Don't repeatedly pay to
            // inspect a known top card or spend mana during our main phase.
            if target != Some(Target::Player(opponent)) || offered.is_some() {
                return 0;
            }
            if spec.sacrifices_source {
                return if g.player(who).library.len() > 1 {
                    5
                } else {
                    0
                };
            }
            if g.active != opponent
                || g.step != mtg_engine::Step::End
                || g.player(opponent).library.is_empty()
                || g.known_library(who, opponent)
                    .iter()
                    .any(|&(pos, _)| pos == 0)
            {
                return 0;
            }
            1
        }
        Activation::Regenerate => {
            let id = match target {
                None if !spec.sacrifices_source => source,
                Some(Target::Object(id)) if spec.sacrifices_source && id != source => id,
                _ => return 0,
            };
            if g.obj(id).controller != who
                || !offered.is_some_and(|s| s.controller != who)
            {
                return 0;
            }
            // Including sweepers. Don't sacrifice a Jar for exile, bounce,
            // zero toughness, a second shield or an already safe permanent.
            if after_top_resolves(g, None).is_some_and(|t| !t.battlefield.contains(&id))
                && after_top_resolves(g, Some((who, action)))
                    .and_then(|t| after_top_resolves(&t, None))
                    .is_some_and(|t| t.battlefield.contains(&id))
            {
                return 35 + g.card_view(id).power.unwrap_or(0).max(0);
            }
            0
        }
        Activation::ExileGraveyard => {
            if target != Some(Target::Player(opponent))
                || g.player(opponent).graveyard.is_empty()
                || offered.is_some_and(|s| s.controller == who)
            {
                return 0;
            }
            if sacrificing_creature && !threatened() && g.player(opponent).graveyard.len() < 4 {
                return 0;
            }
            6
        }
        Activation::Draw(n) => {
            if g.player(who).library.len() <= n || (offered.is_some() && !threatened()) {
                return 0;
            }
            if sacrificing_creature && n == 1 && !threatened() && !g.player(who).hand.is_empty() {
                return 0;
            }
            3 + n as i32
        }
        Activation::GainLife(n) => {
            if (sacrificing_creature || offered.is_some())
                && !threatened()
                && g.player(who).life > 5
            {
                return 0;
            }
            if offered.is_some_and(|s| s.controller == who) {
                return 0;
            }
            if g.player(who).life <= 5 {
                20
            } else {
                (n as i32).min(4)
            }
        }
        Activation::Mill(n) => {
            if offered.is_some() || target != Some(Target::Player(opponent)) {
                return 0;
            }
            match g.player(opponent).library.len() {
                0 => 0,
                remaining if remaining <= n => 30,
                _ => 2,
            }
        }
        Activation::DealDamage(n) => {
            if offered.is_some_and(|s| s.controller == who) {
                return 0;
            }
            let damage = n as i32;
            match target {
                Some(Target::Player(p)) if p == opponent => {
                    if g.player(p).life <= damage {
                        return 1000;
                    }
                    if sacrificing_creature && !threatened() {
                        return 0;
                    }
                    4
                }
                Some(Target::Object(id)) if g.obj(id).controller == opponent => {
                    let v = g.card_view(id);
                    let points = loyalty(g, id);
                    if points > 0 {
                        return if points <= damage { 30 } else { 6 };
                    }
                    if v.keywords
                        .contains(&mtg_engine::card::Keyword::Indestructible)
                    {
                        return 0;
                    }
                    if v.toughness.is_some_and(|life| life - v.damage <= damage) {
                        return 20 + v.power.unwrap_or(0).max(0);
                    }
                    if sacrificing_creature || spec.choose_sacrifice {
                        0
                    } else {
                        2
                    }
                }
                _ => 0,
            }
        }
    }
}

// X in these scripts is not a choice. Evaluate the same payment and
// resolution SA would perform, including mana sources sacrificed as costs.
fn damage_score(g: &Game, who: PlayerId, action: &Action, target: Target) -> i32 {
    let opponent = match target {
        Target::Player(p) => p,
        Target::Object(id) => g.card_view(id).controller,
    };
    if opponent == who
        || g.stack.last().is_some_and(|top| {
            top.controller == who && top.targets.iter().flatten().any(|t| *t == target)
        })
    {
        return 0;
    }
    let Some(trial) = after_top_resolves(g, Some((who, action))) else {
        return 0;
    };
    match target {
        Target::Player(p) => {
            let dealt = g.player(p).life - trial.player(p).life;
            if dealt <= 0 {
                0
            } else if trial.player(p).life <= 0 {
                1000
            } else {
                dealt.min(10)
            }
        }
        Target::Object(id) => {
            if !trial.battlefield.contains(&id) {
                return 25 + g.card_view(id).power.unwrap_or(0).max(0);
            }
            if loyalty(g, id) > loyalty(&trial, id) {
                return 8;
            }
            if trial.card_view(id).damage > g.card_view(id).damage {
                1
            } else {
                0
            }
        }
    }
}

fn ritual(g: &Game, action: &Action) -> bool {
    matches!(action, Action::Cast { card, choices }
        if g.obj(*card).card.name != "Manamorphose" &&
            printing(&g.obj(*card).card.name).face_script(choices.face.is_some()).contains("\nA:SP$ Mana | "))
}

// Floating mana expires at the next step. Only invest a card if this unlocks
// a useful follow-up now. Never recurse through a second ritual.
// Predict the same mana choice the bot will make on resolution. A ritual
// is useful only when a follow-up can actually be paid for after that choice.
fn ritual_mana(g: &Game, who: PlayerId) -> Option<Action> {
    let choices: Vec<Action> = match g.pending() {
        Decision::Allocate {
            player,
            purpose: Purpose::ManaCombination,
            source: Some(id),
            spec,
            ..
        } if player == who
            && g.obj(id).card.name == "Burnt Offering"
            && spec.colors.len() == 2
            && (0..=64).contains(&spec.total) =>
        {
            (0..=spec.total)
                .filter_map(|n| {
                    let amounts = vec![n, spec.total - n];
                    spec.validate(&amounts)
                        .ok()
                        .map(|_| Action::Allocate { amounts })
                })
                .collect()
        }
        Decision::PickOptions {
            player,
            purpose: Purpose::ManaColor,
            source: Some(id),
            min: 1,
            max: 1,
            options,
            ..
        } if player == who && g.obj(id).card.name == "Metamorphosis" => (0..options.len())
            .map(|i| Action::PickOptions { picks: vec![i] })
            .collect(),
        _ => return None,
    };
    choices
        .into_iter()
        .filter_map(|choice| {
            let mut trial = g.clone();
            trial.submit(who, choice.clone()).ok()?;
            let best = if matches!(trial.pending(),Decision::Priority {player} if player==who) {
                trial
                    .legal_actions(who)
                    .iter()
                    .filter(|a| matches!(a, Action::Cast { .. }) && !ritual(&trial, a))
                    .map(|a| spell_score(&trial, who, a))
                    .max()
                    .unwrap_or(0)
            } else {
                0
            };
            Some((best, choice))
        })
        .max_by_key(|p| p.0)
        .map(|p| p.1)
}

fn ritual_score(g: &Game, who: PlayerId, action: &Action, current: &[Action]) -> i32 {
    // Dragonrage also grants an immediate combat mana sink to the attackers.
    if matches!(action,Action::Cast {card,..} if g.obj(*card).card.name=="Dragonrage")
        && g.combat.as_ref().is_some_and(|combat|combat.attackers.iter().any(|(id,_)|g.obj(*id).controller==who))
        && matches!(g.step,mtg_engine::Step::DeclareAttackers|mtg_engine::Step::DeclareBlockers) {return 6;}
    if !g.stack.is_empty() {
        return 0;
    }
    let Some(mut next) = after_top_resolves(g, Some((who, action))) else {
        return 0;
    };
    if let Some(choice) = ritual_mana(&next, who) {
        if next.submit(who, choice).is_err() {
            return 0;
        }
    }
    if !matches!(next.pending(), Decision::Priority { player } if player == who) {
        return 0;
    }
    next.legal_actions(who)
        .iter()
        .filter_map(|follow| {
            let Action::Cast { card, .. } = follow else {
                return None;
            };
            if ritual(&next, follow)
                || current
                    .iter()
                    .any(|a| matches!(a,Action::Cast {card: id,..} if id == card))
            {
                return None;
            }
            Some(spell_score(&next, who, follow))
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn bot_spends_a_ritual_only_for_a_payoff() {
    let mut db = catalog_db(&[]);
    for (payoff, lands, accelerate) in [("Scathe Zombies",1,true), ("Scathe Zombies",3,false),
                                       ("Gray Ogre",1,false), ("Dark Ritual",1,false)] {
        let fixture = serde_json::from_value(serde_json::json!({
            "name":"Dark Ritual",
            "players":[
                {"hand":["Dark Ritual",payoff],"library":["Swamp"],"battlefield":vec!["Swamp";lands]},
                {"library":["Island"]}
            ],"start":{"turn":4,"active":0,"phase":"main1"}
        })).unwrap();
        let g = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        let who = PlayerId(0);
        let chosen = bot(&g,who);
        assert_eq!(ritual(&g,&chosen),accelerate,"{payoff} {lands}");
        if accelerate {
            let after = after_top_resolves(&g,Some((who,&chosen))).unwrap();
            assert!(matches!(bot(&after,who),Action::Cast {card,..} if after.obj(card).def.name==payoff));
        }
    }
}

// A library move to the bottom or exile is disruption. Reanimating a
// foreign card still puts it under our control. Do not spend removal on
// our own graveyard or put the same object on the stack twice.
fn yard_score(g: &Game, who: PlayerId, id: ObjectId, op: &str) -> i32 {
    if g.obj(id).zone != Zone::Graveyard || g.stack.iter().any(|s|
        s.controller == who && s.targets.iter().flatten().any(|t| *t == Target::Object(id))) {
        return 0;
    }
    match op {
        "YardBottom" | "YardExile" => if g.obj(id).owner != who { 6 } else { 0 },
        "YardPlay" | "YardTapped" => 12,
        _ => recovery_score(g, who, id),
    }
}

fn recovery_score(g: &Game, who: PlayerId, id: ObjectId) -> i32 {
    if !g.player(who).graveyard.contains(&id)
        || g.stack.iter().any(|s| s.controller == who
            && s.targets.iter().flatten().any(|t| *t == Target::Object(id))) {
        return 0;
    }
    // Don't trade two recursion spells back and forth when nothing else is available.
    let p = printing(&g.obj(id).card.name);
    if p.chain.is_some_and(|c| (c.event == "target_spell" && c.ops[0].0 == "Recover")
        || (c.event == "flashback_spell" && c.target.starts_with("retrieve_"))) {
        return 0;
    }
    if g.obj(id).def.types.has(mtg_engine::card::CardType::Land) { 4 } else { 12 }
}

#[path = "delta_spell_ai.rs"]
mod delta_spell_ai;
fn spell_score(g: &Game, who: PlayerId, action: &Action) -> i32 {
    if let Some(score) = table_live::score(g, who, action) { return score; }
    if let Some(score) = split_bridge::score(g, who, action) { return score; }
    if let Some(score) = prepare_bridge::score(g, who, action) { return score; }
    if let Action::Cast { card, choices } = action {
        if g.obj(*card).card.name == "A-Deal Gone Bad" {
            return match choices.targets.as_slice() {
                [creature, player] if matches!(creature.as_slice(), [Target::Object(id)] if g.obj(*id).controller != who)
                    && matches!(player.as_slice(), [Target::Player(seat)] if *seat != who) => 10,
                _ => 0,
            };
        }
        if matches!(g.obj(*card).card.name.as_str(), "A-Return Upon the Tide" | "A-Graveyard Shift") {
            return match choices.targets.first().and_then(|ts| ts.first()) {
                Some(Target::Object(id)) => recovery_score(g, who, *id),
                _ => 0,
            };
        }
    }
    if let Some(score) = terra_ai::score(g, who, action) { return score; }
    if let Action::Cast{card,choices}=action {
        let name=g.obj(*card).card.name.as_str();
        if !g.obj(*card).token {
            if let Ok(i)=CARDS.binary_search_by_key(&name,|p|p.name) {
                let p=&CARDS[i];
                if choices.face.is_some() && p.chain.is_some_and(|c|
                    c.trigger_texts.iter().any(|(key, _)| *key == "SideSpell")) {
                    // Adventures can divide damage across several targets. Never
                    // send their target list through the single-target scorer.
                    if choices.targets.iter().flatten().next().is_some() {
                        return cast_path::score(g, who, p, action).unwrap_or(0);
                    }
                    return 2 + choices.x.min(16) as i32;
                }
                if p.chain.is_some_and(|c|matches!(c.target,"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202")) && p.script.contains("A:SP$ Counter ") {
                    let Some(Target::Object(id))=choices.targets.first().and_then(|ts|ts.first()) else{return 0};
                    let Some(slot)=g.stack_index_of(*id) else{return 0};
                    let victim=&g.stack[slot];
                    if victim.controller==who || (victim.card.is_some() && g.spell_uncounterable(*id)) {return 0}
                    if p.script.contains("ManaCost:X") && choices.x==0 && !p.script.contains("cmcEQX"){return 0}
                    return 8+choices.x.min(16) as i32;
                }
                if p.chain.is_some_and(|c|matches!(c.target,"active202"|"trigger202")) && p.script.contains("ManaCost:X") {
                    return if choices.x > 0 { 5 + choices.x.min(16) as i32 } else { 0 };
                }
                match name {
                    "Magma Pummeler" | "Mockingbird" => return if choices.x>0 { 5+choices.x.min(8) as i32 } else {0},
                    "Avatar Destiny" | "Etali's Favor" | "Lost in Memories" | "Secret Invasion" |
                    "Coalition Flag" | "Tourach's Gate" =>
                        return choices.targets.iter().flatten().filter_map(|t| match t {
                            Target::Object(id) if g.obj(*id).controller==who => Some(4+g.card_view(*id).power.unwrap_or_default().max(0)),
                            _=>None
                        }).max().unwrap_or(0),
                    "Cracked Earth Technique"=>return match choices.targets.as_slice(){
                        [a,b] if a!=b=>9, _=>6
                    },
                    "Visions of Duplicity"=>return match choices.targets.iter().flatten().collect::<Vec<_>>().as_slice(){
                        [Target::Object(a),Target::Object(b)] if g.obj(*a).controller!=g.obj(*b).controller=>5,
                        _=>0
                    },
                    _=>{}
                }
                if matches!(p.name,"Endless Scream"|"Nyxborn Hydra"|"Slumbering Trudge") {
                    let value=if name=="Slumbering Trudge" {3} else {16};
                    return if choices.x>0 && !choices.targets.iter().flatten().any(|t|matches!(t,Target::Object(o)if g.obj(*o).controller!=who)) { 4+choices.x.min(value) as i32 } else {0};
                }
                if p.name=="Magnetic Theft" {
                    if let [Target::Object(e),Target::Object(t)]=choices.targets.iter().flatten().copied().collect::<Vec<_>>().as_slice(){
                        return if g.obj(*t).controller==who && g.obj(*e).attached_to!=Some(*t){9}else{0};
                    }
                }
                if p.name=="Engineered Explosives" {
                    // Sunburst cannot produce more than five charge counters.
                    // Prefer a mana value that clears more hostile permanents.
                    if choices.x>5 {return 0;}
                    let gain:i32=g.battlefield.iter().copied().filter(|&id| {
                        !g.chars(id).types.has(mtg_engine::card::CardType::Land)
                            && g.obj(id).def.mana_cost.mana_value()==choices.x
                    }).map(|id| if g.obj(id).controller==who {-1}else{1}).sum();
                    return if gain>0 {5+gain} else {0};
                }
                if matches!(p.name, "Warlord's Elite" | "Guardian of the Great Door") {
                    return if choices.cost_picks.iter().flatten().any(|&id|g.obj(id).controller!=who) {0} else {10};
                }
                if p.name == "Urborg Repossession" {
                    // Both the regular target and the extra kicker target are recoveries.
                    return choices.targets.iter().flatten().map(|target| match target {
                        Target::Object(id) => recovery_score(g, who, *id),
                        _ => 0,
                    }).sum();
                }
                if p.name == "Grip of Phyresis" {
                    return if matches!(single_target(action), Some(Target::Object(id))
                        if g.obj(id).controller != who) { 10 } else { 0 };
                }
                if (p.chain.is_some_and(|c|matches!(c.target,"spell197"|"spell198"|"spell199"|"spell200"|"spell201"|"spell202"))
                    || (cfg!(test) && p.chain.is_some_and(|c| c.target=="diagnostic") &&
                        (cast_path::handles(p) || p.script.contains("ManaCost:X")
                            || p.script.lines().any(|l| l.starts_with("Types:Instant") || l.starts_with("Types:Sorcery"))))) && !p.script.contains("A:SP$ Counter ") {
                    return delta_spell_ai::score(g,who,p,action);
                }
                if p.chain.is_some_and(|c|matches!(c.target,"cast189" | "cast190" | "cast191")) {
                    if let Some(score)=cast_path::score(g,who,p,action) {return score;}
                }
            }
        }
        let target=choices.targets.iter().flatten().next();
        let own=matches!(target,Some(Target::Object(id)) if g.obj(*id).controller==who);
        let enemy=matches!(target,Some(Target::Object(id)) if g.obj(*id).controller!=who);
        match name {
            // Equipping removes a counter, so X=1 would leave no bonus.
            "Sigil of Distinction" => return if choices.x >= 2
                && g.battlefield.iter().any(|&id| g.obj(id).controller == who && g.is_creature(id))
                { 3 + choices.x as i32 } else { 0 },
            "Neverwinter Hydra" | "Ugin's Conjurant"
            | "Broodlord" | "Aberrant" | "Fractal Harness" | "Hormagaunt Horde" | "Rocco, Cabaretti Caterer" =>
                return if choices.x > 0 { 5 + choices.x as i32 } else { 0 },
            "Animate Wall" => return if matches!(target, Some(Target::Object(id))
                if own && g.card_view(*id).power.unwrap_or(0) > 0
                    && g.card_view(*id).keywords.contains(&mtg_engine::card::Keyword::Defender))
                { 5 } else { 0 },
            "Genju of the Spires" | "Kaya's Ghostform" | "Super State" => return if own { 6 } else { 0 },
            "Angelic Destiny" | "Beastmaster's Magemark" | "Fate Foretold" | "Hardlight Containment"
            | "Martial Impetus" | "Mightstone's Animation" | "Pretender's Claim" | "Silken Strength"
            | "Vampirism" | "Endless Evil" => return if own { 6 } else { 0 },
            "Cruel Feeding" | "Aerial Formation" | "Ajani's Presence" | "Blinding Flare" | "Conduct Electricity" => {
                let beneficial = matches!(name, "Cruel Feeding" | "Aerial Formation" | "Ajani's Presence");
                return choices.targets.iter().flatten().map(|t| match t {
                    Target::Object(id) if (g.obj(*id).controller==who) == beneficial => 4,
                    _ => -5,
                }).sum();
            }
            "Animate Land" | "Verdant Touch" => return if own && g.active==who {4} else {0},
            "Tragic Trajectory" | "Olivia's Midnight Ambush" => return if enemy {5} else {0},
            "Chill Haunting" => return if enemy {choices.x as i32 * 3} else {0},
            "Kaervek's Spite"=>return if matches!(target,Some(Target::Player(other)) if *other!=who&&g.player(*other).life<=5){80}else{0},
            "Headstone"=>return if enemy {5}else{1},
            "Disturbing Plot"=>return if own {7}else{0},
            "Dead Revels"|"Frantic Salvage"|"Forever Young"|"Proclamation of Rebirth"|"Renewing Touch"|"Shreds of Sanity"|
            "Victimize"|"Aphetto Dredging"|"Brought Back"|"Gravepurge"|"Footbottom Feast"=>return 4*choices.targets.iter().flatten().count() as i32,
            "Clutch of Currents"=>return if enemy {6+3*i32::from(choices.alt.is_some())}else{0},
            "Reforge the Soul"=>return if g.player(who).hand.len()<=4 && g.player(who).library.len()>=7 {5}else{0},
            "Bile Blight"=>return if let Some(Target::Object(id))=target{
                g.battlefield.iter().filter(|&&other|g.obj(other).card.name==g.obj(*id).card.name)
                    .map(|&other|if g.obj(other).controller!=who{5}else{-5}).sum::<i32>().max(0)
            }else{0},
            "Cruel Revival"=>return if enemy {6+choices.targets.iter().flatten().count() as i32}else{0},
            "White Sun's Zenith"|"Song of Totentanz"|"United Front"|"Exsanguinate" =>
                return if choices.x>0 {5+choices.x as i32} else {0},
            "Hunger of the Howlpack"|"Invigorating Surge"|"Lifecrafter's Gift"|"Growth Curve"|
            "Infuse with the Elements"|"Boon of Safety"|"Irenicus's Vile Duplication" =>
                return if own{6}else{0},
            "Necrotic Wound"|"Nightmare's Thirst"|"Dominate"=>return if enemy {7}else{0},
            "Zhalfirin Shapecraft"|"Shelter"|"Gods Willing"=>return if own &&
                (g.active==who && g.step==mtg_engine::Step::Main1 || g.stack.iter().any(|i|i.controller!=who&&i.targets.iter().flatten().any(|t|Some(t)==target))){4}else{0},
            "Dazzling Lights"|"Jace's Scrutiny"|"Renegade Tactics"=>return if enemy{3}else{0},
            "Manamorphose"=>return if g.player(who).library.len()>1 && g.active==who && g.stack.is_empty(){6}else{0},
            "Tectonic Break"|"Thoughts of Ruin"=>{
                let n=if name=="Tectonic Break"{choices.x as usize}else{g.player(who).hand.len().saturating_sub(1)};
                let enemy_lands=g.battlefield.iter().filter(|&&id|g.obj(id).controller!=who && g.characteristics(id).types.has(mtg_engine::card::CardType::Land)).count();
                return if n>0 && n<=enemy_lands && g.battlefield.iter().any(|&id|g.obj(id).controller==who && g.is_creature(id)){2+n as i32}else{0}
            },
            "Scouring Sands"|"Shake the Foundations"|"Cosmotronic Wave"=>{
                let kills=g.battlefield.iter().map(|&id|{
                    let v=g.card_view(id);
                    if !v.toughness.is_some_and(|t|t-g.obj(id).damage==1){return 0}
                    if name=="Shake the Foundations" && v.keywords.contains(&mtg_engine::card::Keyword::Flying){return 0}
                    if v.controller!=who{1}else if name=="Shake the Foundations"{-1}else{0}
                }).sum::<i32>();
                return (kills*5).max(0)
            },
            "Press into Service"=>return if matches!(choices.targets.last().and_then(|t|t.first()),Some(Target::Object(id)) if g.obj(*id).controller!=who)
                && choices.targets.first().is_some_and(|v|v.iter().all(|t|matches!(t,Target::Object(id) if g.obj(*id).controller==who))) {6}else{0},
            _=>{}
        }
    }
    // A repeated mode can have several target groups, including the same
    // creature several times. Never pass these actions to single_target.
    if let Action::Cast{card,choices}=action {
        if g.obj(*card).card.name=="Hela's Arcanum" {
            let mut score=0;
            for target in choices.targets.iter().flatten() {
                if let Target::Object(id)=target {
                    if g.obj(*id).controller!=who {return 0;}
                    if g.step==mtg_engine::Step::DeclareBlockers {score+=1;}
                }
            }
            if choices.modes.contains(&2) {
                for &id in &g.battlefield {
                    let c=g.card_view(id);
                    if c.power.is_some_and(|p|p<=3) && !g.obj(id).card.types.has_subtype("Zombie") {
                        score+=if g.obj(id).controller==who {-4}else{4};
                    }
                }
            }
            return score;
        }
    }
    let card = match action {
        Action::Cast { card, .. } => card,
        Action::Activate { source, .. } if g.obj(*source).zone==Zone::Hand && !g.obj(*source).token
            && printing(&g.obj(*source).card.name).chain.is_some_and(|c|c.event=="bloodrush") => {
            return match single_target(action) {
                Some(Target::Object(id)) if g.obj(id).controller==who && g.stack.is_empty()
                    && g.step==mtg_engine::Step::DeclareBlockers => 7,
                _ => 0,
            };
        }
        Action::Activate {source,..} if g.obj(*source).zone==Zone::Hand && !g.obj(*source).token
            && printing(&g.obj(*source).card.name).chain.is_some_and(|c|c.event=="channel") => {
            let p=printing(&g.obj(*source).card.name);
            return match (p.chain.unwrap().target,single_target(action)) {
                ("Endures"|"Eiganjo"|"Otawara",Some(Target::Object(id)))
                    if g.obj(id).controller!=who && !g.stack.iter().any(|s|s.targets.iter().flatten().any(|t|*t==Target::Object(id))) => 9,
                ("Sokenzan",None) if g.stack.is_empty() && g.active==who && g.step==mtg_engine::Step::Main1 => 7,
                ("Takenuma",None) if g.stack.is_empty() && g.player(who).library.len()>5 &&
                    g.player(who).graveyard.iter().any(|&id|g.obj(id).def.types.has(mtg_engine::card::CardType::Creature)) => 7,
                _=>0,
            };
        }
        Action::Activate { source, .. }
            if !g.obj(*source).token && g.obj(*source).zone == Zone::Battlefield =>
        {
            let p = printing(&g.obj(*source).card.name);
            if let Some(spec) = p.pump {
                return pump_score(g, who, action, *source, spec, p.script);
            }
            if let Some(spec) = p.activation {
                return activated_score(g, who, action, *source, spec);
            }
            if let Some(c) = p.chain.filter(|c| c.event == "target_activate") {
                if let Some((_, suffix)) = p.script.split_once("PayLife<") {
                    let Some(amount) = suffix.split('>').next().and_then(|s| s.parse::<i32>().ok()) else {return 0};
                    if g.player(who).life <= amount + 3 { return 0; }
                }
                if c.target.starts_with("Seats:") {
                    if !g.stack.is_empty() || g.active != who || g.step != mtg_engine::Step::Main1 {return 0;}
                    return match c.ops[0] {
                        ("Draw", n, _) if c.target=="Seats:You" && g.player(who).library.len()>n as usize
                            && g.player(who).hand.len() < 7 => 6,
                        ("GainLife", ..) if c.target=="Seats:You" => 3,
                        ("DealDamage" | "LoseLife", ..) if c.target=="Seats:Player.Opponent" => 8,
                        _ => 0,
                    };
                }
                if let Some(Target::Player(seat)) = single_target(action) {
                    if !g.stack.is_empty() { return 0; }
                    let (effect,n,_) = c.ops[0];
                    let good = matches!(effect, "TargetDraw" | "TargetGainLife");
                    if (seat == who) != good || effect == "TargetDraw" && g.player(who).library.len() <= n as usize
                        || effect == "TargetDiscard" && g.player(seat).hand.is_empty() { return 0; }
                    return 8;
                }
                if c.target == "Self" || c.target.starts_with("Group:") {
                    if !g.stack.is_empty() || g.active != who || g.step != mtg_engine::Step::Main1 { return 0; }
                    if c.ops[0].0 == "PutCounter" { return 7; }
                    return if g.battlefield.iter().any(|&id| {
                        let v=g.card_view(id);
                        (c.target != "Self" || id == *source) && v.controller == who && !v.tapped
                            && v.power.unwrap_or(0)>0 && !g.summoning_sick_for_abilities(id)
                    }) && c.ops.iter().any(|&(op,x,y)| op=="Pump" && x>0 && y>=0) { 5 } else { 0 };
                }
                let Some(Target::Object(id)) = single_target(action) else { return 0 };
                if c.target.starts_with("Yard:") {
                    return yard_score(g, who, id, c.ops[0].0);
                }
                if c.ops[0].0 == "Recover" {
                    return recovery_score(g, who, id);
                }
                if !g.stack.is_empty() || !g.battlefield.contains(&id) { return 0; }
                let v = g.card_view(id);
                if id == *source && p.script.contains("Sac<1/CARDNAME>") { return 0; }
                return match c.ops[0] {
                    ("Destroy" | "Exile", ..) if v.controller != who
                        && after_top_resolves(g, Some((who,action)))
                            .is_some_and(|after| !after.battlefield.contains(&id)) => 10,
                    ("Tap", ..) if v.controller != who && !v.tapped
                        && g.step == mtg_engine::Step::Main1 && v.power.unwrap_or(0) > 0 => 8,
                    ("Bounce", ..) if v.controller != who && v.power.unwrap_or(0) > 0 => 9,
                    ("Untap", ..) if v.controller == who && v.tapped && id != *source
                        && g.obj(id).def.activated.is_empty()
                        && v.power.unwrap_or(0) > 0 && g.step == mtg_engine::Step::End => 6,
                    ("Tap" | "Untap" | "Bounce" | "Top" | "Exile" | "Destroy", ..) => 0,
                    (op, a, b) => pump_score(g, who, action, *source, PumpSpec {
                        text: p.self_trigger, targeted: true, cost: c.cost, attack: false,
                        delta: if op == "Pump" { [a,b] } else { [0,0] },
                    }, p.script),
                };
            }
            if p.name != "High Noon" {
                return 0;
            }
            source
        }
        _ => return 0,
    };
    let p = printing(&g.obj(*card).card.name);
    let script = p.script;
    if let Some(c) = p.chain.filter(|c| c.event == "flashback_spell") {
        if g.obj(*card).zone == Zone::Graveyard && c.cost.ends_with(" PayLife<3>") && g.player(who).life <= 3 {
            return 0;
        }
        let main = g.active == who && g.step == mtg_engine::Step::Main1;
        if c.target.starts_with("copy_") {
            if c.target=="copy_parallel" {
                let balance:i32=g.battlefield.iter().filter(|&&id|g.obj(id).token && g.is_creature(id))
                    .map(|&id| if g.obj(id).controller==who {1} else {-1}).sum();
                return if balance>0 {6} else {0};
            }
            let Some(Target::Object(id))=single_target(action) else{return 0};
            if !g.is_creature(id) || (c.target!="copy_recruit" && g.obj(id).def.types.has_supertype(mtg_engine::card::Supertype::Legendary)) {
                return 0;
            }
            if matches!(c.target,"copy_electro"|"copy_kindle") && !main {return 0;}
            return 4+g.card_view(id).power.unwrap_or(0).clamp(0,10);
        }
        if c.target.starts_with("battle_") {
            let Action::Cast{choices,..}=action else{return 0};
            let mut score=0;
            for target in choices.targets.iter().flatten() {
                let Target::Object(id)=target else{return 0};
                let own=g.obj(*id).controller==who;
                let enemy=matches!(c.target,"battle_abandon"|"battle_dread"|"battle_clutches"|"battle_sever");
                if c.target!="battle_winter" && enemy==own {return 0;}
                if c.target=="battle_temporal" && (g.obj(*id).token || !g.obj(*id).tapped) {return 0;}
                score+=if c.target=="battle_temporal" {1} else {5};
            }
            return score;
        }
        return match (c.target, single_target(action)) {
            (kind, None) if kind.starts_with("library_") => {
                let need = match kind {
                    "library_tracker" | "library_alchemy" => 4,
                    "library_window" | "library_revelation" => 3,
                    "library_laguna" | "library_scour" | "library_deluge" | "library_ambition" => 2,
                    _ => 1,
                };
                if g.player(who).library.len() > need { 6 } else { 0 }
            }
            ("make_cobble" | "make_cats", None) => {
                let Action::Cast{choices,..}=action else {return 0};
                if choices.x == 0 { return 0; }
                if c.target == "make_cobble" {
                    let sacrificed = choices.sacrifice.iter().chain(choices.cost_picks.iter().flatten());
                    if !sacrificed.clone().all(|&id| g.obj(id).token || g.obj(id).tapped) ||
                        !sacrificed.into_iter().any(|&id| g.card_view(id).power.unwrap_or(0)>0){return 0;}
                }
                3 + choices.x.min(10) as i32
            }
            ("make_decayed" | "make_rats" | "make_spider", None)
                if !g.player(who).graveyard.iter().any(|&id|g.obj(id).def.types.has(mtg_engine::card::CardType::Creature)) => 0,
            ("make_glory", None) if !g.battlefield.iter().any(|&id|g.obj(id).controller==who && g.is_creature(id)) => 0,
            ("make_vampire", None) if !main => 0,
            (kind, None) if kind.starts_with("make_") => 6,
            ("discard_draw" | "sac_draw", None) if g.player(who).library.len() > 2 => 6,
            ("tap_bird" | "tap_spirit" | "life_squirrel", None) => 6,
            ("tap_exile" | "sac_exile", Some(Target::Object(id))) if g.obj(id).controller != who => 9,
            ("sac_revive", Some(Target::Object(id))) => recovery_score(g, who, id),
            ("sac_dart", Some(Target::Player(seat))) if seat != who => 7,
            ("sac_dart", Some(Target::Object(id))) if g.obj(id).controller != who
                && g.card_view(id).toughness == Some(1) => 9,
            ("tap_fog", None) if g.step == mtg_engine::Step::DeclareBlockers && g.combat.as_ref()
                .is_some_and(|battle| battle.attackers.iter().any(|&(attacker, target)|
                    target == Target::Player(who) && !g.characteristics(attacker).colors.is_empty())) => 8,
            ("draw", None) if g.player(who).library.len() > 1 => 6,
            ("courage" | "savagery", Some(Target::Object(id))) if main && g.obj(id).controller == who
                && !g.obj(id).tapped && !g.summoning_sick_for_abilities(id) => 8,
            ("creature_life", None) if g.battlefield.iter().any(|&id|g.obj(id).controller == who && g.is_creature(id)) => 4,
            ("yard_life" | "card_life", None) if g.player(who).graveyard.iter().any(|&id|
                id != *card && (c.target == "card_life" || g.obj(id).def.types.has(mtg_engine::card::CardType::Creature))) => 4,
            ("loot" | "rummage", None) if g.player(who).library.len() > 2 => 5,
            ("gale" | "temblor" | "spray", None) => sweep_score(g, who, action),
            ("rally_attacking" | "rally_own", None) if g.active == who && g.step == mtg_engine::Step::DeclareBlockers
                && g.combat.as_ref().is_some_and(|battle| battle.attackers.iter().any(|&(attacker, _)| g.obj(attacker).controller == who)) => 8,
            ("peace", None) if g.step == mtg_engine::Step::DeclareBlockers && g.combat.as_ref()
                .is_some_and(|battle| battle.attackers.iter().any(|&(_, target)| target == Target::Player(who))) => 8,
            ("purge", Some(Target::Object(id))) if g.obj(id).owner != who => 4,
            ("retrieve_spell" | "retrieve_any" | "retrieve_creature" | "revive_small" | "revive" | "revive_final",
                Some(Target::Object(id))) => recovery_score(g, who, id),
            ("target_draw", Some(Target::Player(seat))) if seat == who && g.player(who).library.len() > 2 => 6,
            ("shrink", Some(Target::Object(id))) if g.obj(id).controller != who
                && g.card_view(id).toughness.is_some_and(|v| v <= -c.ops[0].2) => 9,
            ("mill_both", None) if g.player(who).library.len() > 5 && g.players.iter().any(|p| p.id != who && p.library.len() <= g.player(who).library.len()) => 4,
            ("burn" | "missile" | "drain" | "lose" | "mill", Some(Target::Player(seat))) if seat != who => 7,
            ("burn" | "missile" | "drain", Some(Target::Object(id))) if g.obj(id).controller != who
                && g.card_view(id).toughness.is_some_and(|v| v <= c.ops[0].1) => 9,
            ("double" | "flying" | "trample" | "buff" | "haste", Some(Target::Object(id)))
                if g.obj(id).controller == who && main && !g.obj(id).tapped
                    && (c.target == "haste" || !g.summoning_sick_for_abilities(id)) => 5,
            ("ground", Some(Target::Object(id))) if g.obj(id).controller != who
                && g.characteristics(id).has(&mtg_engine::card::Keyword::Flying) && main => 4,
            ("artifact" | "artifact_or_enchantment" | "enchantment" | "small" | "land" |
                "bounce_permanent" | "bounce" | "top", Some(Target::Object(id)))
                if g.obj(id).controller != who && g.stack.is_empty() => 8,
            ("rescue", Some(Target::Object(id))) if g.obj(id).controller == who
                && g.stack.iter().any(|s| s.controller != who && s.targets.iter().flatten().any(|t| *t == Target::Object(id))) => 8,
            _ => 0,
        };
    }
    // These spells move cards between zones, so a battlefield-only evaluation
    // misses their value. Use public zones and counts, never the top card.
    if let Action::Cast { choices, .. } = action {
        let library = g.player(who).library.len();
        match p.name {
            "Diabolic Revelation" | "Enshrined Memories" | "New Frontiers" => {
                let take = library.min(choices.x as usize);
                return if take > 0 { 3 + take as i32 } else { 0 };
            }
            "Behold the Beyond" if library >= 3 && g.player(who).hand.len() <= 2 => return 15,
            "Bargain" if matches!(single_target(action), Some(Target::Player(other)) if other!=who) => return 3,
            "Serene Remembrance" => {
                return choices.targets.iter().flatten().filter(|t| matches!(t,
                    Target::Object(id) if g.obj(*id).owner==who)).count() as i32;
            }
            "Beacon of Unrest" | "Noxious Revival" | "Pulse of Murasa" | "Recover" |
            "Late to Dinner" | "Treasured Find" | "Bond of Revival" | "Flood of Recollection" |
            "Revive the Shire" => {
                if p.name == "Recover" && library < 2 { return 0; }
                return match single_target(action) {
                    Some(Target::Object(id)) if p.name=="Beacon of Unrest" => yard_score(g,who,id,"YardPlay"),
                    Some(Target::Object(id)) => recovery_score(g,who,id),
                    _ => 0,
                };
            }
            _ => {}
        }
    }
    if variable_targets(g,*card) {
        let Action::Cast{choices,..}=action else{return 0};
        let n=choices.targets.iter().flatten().count();
        if n==0 {return 0}
        if batch_target_group(g,*card) {
            if p.name=="Scheming Symmetry" {return 3}
            let benefit=matches!(p.name,"Reinforcements"|"Defend the Celestus"|"Elven Rite"|
                "Press the Advantage"|"Protection Magic"|"Allied Assault"|"Cauldron Haze"|
                "Macabre Waltz"|"Biogenic Upgrade"|"Tandem Tactics"|"Urborg Uprising"|
                "Restock"|"Second Breakfast"|"Leo's Guidance"|"Mourner's Surprise"|
                "Pull from the Grave"|"Shoulder to Shoulder"|"A-Split the Spoils");
            return if choices.targets.iter().flatten().all(|t|match t{
                Target::Object(id)=>(g.obj(*id).controller==who)==benefit,
                Target::Player(p)=>(*p==who)==benefit,
            }) {4*n as i32} else {0};
        }
        if matches!(p.name, "Flames of the Firebrand" | "Arc Lightning") {
            return if choices.targets.iter().flatten().all(|t|match t {
                Target::Object(id)=>g.obj(*id).controller!=who, Target::Player(seat)=>*seat!=who
            }) {8} else {0};
        }
        if let Some(c) = p.chain.filter(|c| c.event == "range_spell") {
            let benefit = match c.ops[1] {
                ("Pump", a, b) => a + b > 0,
                ("Recover" | "PutCounter" | "Flying", _, _) => true,
                _ => false,
            };
            return if choices.targets.iter().flatten().all(|t| matches!(t, Target::Object(id)
                if (g.obj(*id).controller == who) == benefit)) { 4 * n as i32 } else { 0 };
        }
        if fixed_multi_target(g,*card) {
            return if choices.targets.iter().flatten().all(|t|matches!(t,Target::Object(id) if g.obj(*id).controller!=who)) {4*n as i32} else {0};
        }
        if p.name=="Agadeem's Awakening" {return 6*n as i32}
        if n>choices.x as usize || choices.targets.iter().flatten().any(|t|
            !matches!(t,Target::Object(id) if g.obj(*id).controller!=who)) {return 0}
        return 4+choices.x as i32;
    }
    if pair_spell(p) {return pair_score(g,action,if p.name=="Pounce" {"Fight"} else {p.chain.unwrap().target});}
    if p.name == "Dismember" {
        let Some(Target::Object(id)) = single_target(action) else { return 0 };
        if g.obj(id).controller == who || g.stack.iter().any(|s|
            s.controller == who && s.targets.iter().flatten().any(|t| *t == Target::Object(id))) {
            return 0;
        }
        return if after_top_resolves(g, Some((who,action)))
            .is_some_and(|after| !after.battlefield.contains(&id)) {
            8 + g.card_view(id).power.unwrap_or_default().clamp(0, 10)
        } else { 0 };
    }
    if let Some(spec) = p.pump.filter(|s| !s.attack && s.cost.is_empty()) {
        if script.contains("A:SP$ PumpAll ") {
            return group_pump_score(g, who, action, script);
        }
        return pump_score(g, who, action, *card, spec, script);
    }
    if let Action::Cast { choices, .. } = action {
        // No admitted legendary creature has a profitable repeat entry.
        // Save the spare for removal instead of trading away a ready attacker.
        if script.contains("\nTypes:Legendary Creature ")
            && g.battlefield.iter().any(|&id| {
                g.obj(id).controller == who && g.obj(id).def.name == p.name
            })
        {
            return 0;
        }
        if variable_cost(g, *card) {
            let x = choices.x as i32;
            if p.name=="Tyrant Guard" {
                // Ravenous draws at five or more. Keep the creature alive
                // without forcing a draw from an empty library.
                return if x>0 && (x<5 || !g.player(who).library.is_empty()) {4+x} else {0};
            }
            if p.name == "Awakened Awareness" {
                return if let Some(Target::Object(id)) = single_target(action) {
                    let v = g.card_view(id);
                    let gain = (1 + x - v.power.unwrap_or(1)) * if v.controller == who {1} else {-1};
                    if gain > 0 { 3 + gain } else { 0 }
                } else { 0 };
            }
            if matches!(p.name, "Dune Drifter" | "Exocrine" | "Farmer Cotton" | "Gadwick, the Wizened"
                | "Jadelight Spelunker" | "Knickknack Ouphe" | "Spiteful Banditry" | "Sporocyst"
                | "Wildfire Awakener" | "Zoanthrope" | "Genesis Hydra" | "Jacked Rabbit"
                | "Lightning Serpent" | "Wildwood Scourge" | "Contortionist Troupe"
                | "Fated Firepower" | "Hydradoodle" | "Frankenstein's Monster") {
                // The monster never enters when there are fewer than X creatures to exile.
                if p.name == "Frankenstein's Monster" && x as usize > g.player(who).graveyard.iter()
                    .filter(|&&id| g.characteristics(id).is(mtg_engine::card::CardType::Creature)).count() {
                    return 0;
                }
                if p.name == "Exocrine" && g.player(who).life <= x { return 0; }
                if p.name == "Gadwick, the Wizened" && x as usize >= g.player(who).library.len() { return 0; }
                return if x > 0 { 4 + x } else { 0 };
            }
            // These X spells create bodies. Sweep the Skies still creates
            // a Thopter at X=0, because its fixed cost includes blue.
            if let Some(c) = p.chain.filter(|c| c.event=="token_event" && c.target.starts_with("quantity_")) {
                return if x>0 || c.target=="quantity_converge" {4+x} else {0};
            }
            // An X/X body adds a permanent. Removal scoring sees no gain.
            if matches!(p.name, "Altered Ego"|"Mistcutter Hydra"|"Wren's Run Hydra"|"Pterafractyl"|"Krakilin"|"Stonecoil Serpent"|"Skyrider Elf"|
                 "Worldsoul Colossus"|"March of the Multitudes"|"Fractal Summoning"
                 | "Cryptic Trilobite" | "Feral Hydra" | "Mikaeus, the Lunarch"
                 | "Savageborn Hydra" | "Steelbane Hydra" | "Walking Ballista")
                || p.chain.is_some_and(|c| c.target == "XEntry") {
                return if x > 0 { 4 + x } else { 0 };
            }
            if matches!(p.name, "Battle at the Bridge"|"Slice from the Shadows"|"Unwilling Recruit") {
                return if matches!(single_target(action),Some(Target::Object(id)) if g.obj(id).controller != who)
                    && (x>0 || p.name=="Unwilling Recruit") { 5+x } else { 0 };
            }
            if p.name=="Primal Might" {
                let mut targets=choices.targets.iter().flatten();
                let own=matches!(targets.next(),Some(Target::Object(id)) if g.obj(*id).controller==who);
                let rival=matches!(targets.next(),Some(Target::Object(id)) if g.obj(*id).controller!=who);
                return if own && (x>0||rival) { x+if rival {8}else{3} } else {0};
            }
            let them = match single_target(action) {
                Some(Target::Player(p)) if p != who => p,
                _ => modes_live::rival(g,who),
            };
            let opponent = single_target(action) == Some(Target::Player(them));
            if script.contains("SP$ Draw ") {
                let deck_out = choices.x as usize > g.player(them).library.len();
                if opponent {
                    return if deck_out { 1000 } else { 0 };
                }
                if choices.x as usize >= g.player(who).library.len() {
                    return 0;
                }
                if script.contains("Defined$ Player") {
                    return if deck_out { 1000 } else { 0 };
                }
                return x.min(7) * 4;
            }
            if script.contains("ValidPlayers$ Player") && x >= g.player(who).life {
                return 0;
            }
            if opponent || script.contains("ValidPlayers$ Player") && x >= g.player(them).life {
                return if x >= g.player(them).life {
                    1000
                } else {
                    x.min(12)
                };
            }
            return sweep_score(g, who, action);
        }
    }
    // Score the complete assignment even for older single-mechanic profiles
    // (e.g. dredge on Life from the Loam).
    if matches!(action, Action::Cast { choices, .. } if choices.targets.iter().flatten().count() > 1) {
        return cast_path::score(g, who, p, action).unwrap_or(0);
    }
    // The follow-up cantrip is always drawn by the caster, including when
    // the first instruction targets the opponent.
    if script.contains("DB$ Draw ") && g.player(who).library.is_empty() {
        return 0;
    }
    if script.contains("A:SP$ Draw ")
        && (!script.contains("ValidTgts$") || single_target(action) == Some(Target::Player(who)))
    {
        let draw = script
            .split("NumCards$ ")
            .nth(1)
            .and_then(|s| s.split_whitespace().next()?.parse::<usize>().ok())
            .unwrap_or(1);
        if g.player(who).library.len() < draw {
            return 0;
        }
    }
    let Some(target) = single_target(action) else {
        if script.contains("A:SP$ DestroyAll ")
            || script.contains("A:SP$ ChangeZoneAll ")
            || script.contains("A:SP$ DamageAll ")
        {
            return sweep_score(g, who, action);
        }
        if let Some(("Draw" | "Mill", count)) =
            entry_effect(script).filter(|_| !script.contains("ValidTgts$"))
        {
            if g.player(who).library.len() <= count {
                return 0;
            }
        }
        return 10;
    };
    if !p.damage.is_empty() {
        return damage_score(g, who, action, target);
    }
    let beneficial = if let Some(c) = p.chain.filter(|c| c.event == "target_spell") {
        if c.target.starts_with("Yard:") {
            return if let Target::Object(id) = target { yard_score(g, who, id, c.ops[0].0) } else { 0 };
        }
        if let ("Recover", Target::Object(id)) = (c.ops[0].0, target) {
            return recovery_score(g, who, id);
        }
        if c.ops.iter().any(|&(op, n, _)| {
            (op == "LoseLife" && g.player(who).life <= n)
                || (op == "Draw" && g.player(who).library.len() <= n as usize)
        }) {
            return 0;
        }
        !c.ops.iter().any(|&(op, x, y)| {
            matches!(op, "Destroy" | "Top" | "Bounce" | "Exile" | "Tap" | "DealDamage"
                | "TargetDiscard" | "TargetMill" | "TargetLoseLife" | "GainControl")
                || (matches!(op,"Pump"|"PutCounter") && (y < 0 || (x < 0 && y == 0)))
        })
    } else {
        p.aura.is_some_and(|(_, good)| good)
        || matches!(p.name,"Awaken the Ancient" | "Brilliant Wings" | "Genju of the Fens" |
            "Hot Springs" | "Leyline Immersion" | "Mechanized Production" | "Mystic Might" |
            "Nature's Chosen" | "Pain for All")
        || matches!(p.name, "Stark's Ingenuity" | "One with the Kami" | "Bloodfire Infusion" | "Dying Wish" | "Flamespeaker's Will"
            | "Murder Investigation" | "Spirit Loop" | "Utopia Sprawl"
            | "Fight the _____ Fight" | "Earthlore" | "Genju of the Cedars" | "Fire Whip" | "Krovikan Plague"
            | "Veteran's Voice" | "Giant's Grasp" | "Mantle of the Ancients"
            | "Mortal Obstinacy" | "Twisted Embrace" | "Daybreak Coronet" | "Lion Umbra")
        || p.chain.is_some_and(|c| c.target == "arrival198")
            && matches!(p.name, "Cradle of Safety" | "False Demise" | "Ferocity of the Hunt"
                | "Gift of Immortality" | "Gift of Wrath" | "Howl of the Hunt" | "Impending Doom"
                | "Infectious Bloodlust" | "Meltstrider's Resolve" | "Necrogen Communion"
                | "Ossification" | "Puppet Master" | "Sheltered by Ghosts" | "Stratus Walk"
                | "Viridian Harvest" | "Warbriar Blessing")
        || p.chain.is_some_and(|c| matches!(c.target,"static198"|"static199"|"static200"|"static201"|"static202"))
            && matches!(p.name, "Air Bladder" | "Akki War Paint" | "Dust Corona" | "Krosan Adaptation" | "Predator's Gambit" | "Red Scarab"
                | "Shardmage's Rescue" | "Street Savvy" | "Tempest Technique"
                | "Treetop Bracers" | "White Scarab")
        || p.chain.is_some_and(|c|matches!(c.target,"trigger201"|"static201"|"static202"|"active201"|"active202"))
            && matches!(p.name,"Pentarch Ward"|"Roadside Assistance"|"Extra Arms"|"Dragon Fangs"|"Dragon Scales"|"Dragon Shadow"|"Dragon Wings"|"Chorale of the Void"|"Pattern of Rebirth"|"Cunning"|"Shimmerwilds Growth"|"Elemental Resonance"|"Curator's Ward"|"Aggression"|"Flickering Ward"|"Cho-Manno's Blessing"|"Benevolent Blessing"|"Aerial Modification"|"Siege Modification")
        || matches!(p.name, "Journey to Eternity" | "Aura of Dominion" | "Crown of Awe" | "Dizzying Gaze"
            | "Favor of Jukai" | "Ghostly Wings")
        || matches!(p.name, "Inferno Fist" | "Nature's Kiss" | "Second Wind" | "Soul Channeling" | "Supernatural Rescue" | "Sleeper's Robe" | "Thunderous Might"
            | "Stamina" | "Tattoo Ward" | "Vineweft")
        || matches!(p.name, "Demonic Appetite" | "Cartouche of Strength" | "Chained to the Rocks" | "Chains of Custody"
            | "Dimensional Exile" | "Historian's Wisdom" | "Maze's Mantle" | "On Thin Ice"
            | "Pitiless Fists" | "Raised by Wolves" | "Reins of the Vinesteed" | "Ritual of Steel"
            | "Robotics Mastery" | "Sentinel's Mark" | "Setessan Training" | "Starlit Mantle"
            | "Tilonalli's Crown" | "Triclopean Sight" | "War Squeak" | "Emblem of the Warmind"
            | "Senseless Rage" | "Sigil of the Nayan Gods" | "Spectra Ward" | "Spectral Cloak"
            | "Strength of Isolation" | "Strength of Lunacy" | "Temur Runemark" | "Way of the Thief")
        || p.chain.is_some_and(|c|matches!(c.target, "arrival191" | "static191"))
            && matches!(p.name,"Rancor" | "Griffin Guide" | "Elephant Guide" | "Invisibility" | "Blue Ward" | "Green Ward")
        || p.chain.is_some_and(|c|matches!(c.target, "arrival193"|"arrival194"|"arrival195"|"arrival196"|"arrival197"|"arrival198" | "static193"|"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202" | "trigger193"|"trigger194"|"trigger195"|"trigger196"|"trigger197"|"trigger198"|"trigger199"|"trigger200"|"trigger201"|"trigger202" | "active193"|"active194"|"active195"|"active196"|"active197"|"active198"|"active199"|"active200"|"active201"|"active202"))
            && matches!(p.name, "Bestial Bloodline" | "Crab Umbra" | "Crown of Ascension" | "Crown of Fury" | "Crown of Skemfar" | "Phantom Wings" | "Talons of Wildwood" | "Blessing of Leeches" | "Sun Clasp" | "Thrull Retainer" | "Carapace" | "Freed from the Real" | "Gryff's Boon" | "Hydra's Growth" | "Krovikan Fetish" | "Sage's Reverie" | "Unquestioned Authority" | "Gift of Orzhova" | "Moldervine Cloak" | "White Ward" | "Unstable Mutation" | "Shielded by Faith")
        || p.chain.is_some_and(|c|matches!(c.target,"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202"|"arrival194"|"arrival195"|"arrival196"|"arrival197"|"arrival198"))
            && matches!(p.name, "Alpha Status" | "Arcanum Wings" | "Captain's Tutelage"
                | "Conclave's Blessing" | "Pledge of Loyalty" | "Seeker" | "Sentinel's Eyes"
                | "Sultai Runemark" | "Abzan Runemark" | "Alpha Authority" | "Auramancer's Guise"
                | "Furor of the Bitten" | "Hope Against Hope" | "Indrik Umbra"
                | "Uncontrollable Anger" | "Grisly Transformation"
                | "Crystal Carapace" | "Dragon Grip" | "Equestrian Skill" | "Escape Velocity"
                | "Fencer's Magemark" | "Guardian's Magemark" | "Heroic Defiance" | "Inviolability"
                | "Jeskai Runemark" | "Mardu Runemark" | "Due Diligence" | "Gilt-Leaf's Embrace")
        || script.contains("A:SP$ Pump ")
        || script.contains("A:SP$ Draw ")
        || script.contains("A:SP$ GainLife ")
    };
    let (controller, value) = match target {
        Target::Player(p) => {
            let damage = script
                .split("NumDmg$ ")
                .nth(1)
                .and_then(|x| x.split_whitespace().next()?.parse::<i32>().ok())
                .unwrap_or(0);
            (p, if damage >= g.player(p).life { 1000 } else { 5 })
        }
        Target::Object(id) => {
            if let Some(i) = g.stack_index_of(id) {
                let spell = &g.stack[i];
                // Wait for our existing counter to resolve. If the opponent
                // counters it, their new spell is still a distinct target.
                let uncounterable = spell.card.is_some() && g.spell_uncounterable(id);
                if (uncounterable && script.contains("A:SP$ Counter "))
                    || g.stack.iter().any(|item| {
                        item.controller == who
                            && item.card.is_some()
                            && item
                                .targets
                                .iter()
                                .flatten()
                                .any(|t| *t == Target::Object(id))
                            && {
                                let answer = printing(&g.obj(item.source).card.name);
                                answer.name == SINK
                                    || (!uncounterable && answer.script.contains("A:SP$ Counter "))
                            }
                    })
                {
                    return 0;
                }
                (spell.controller, 50)
            } else {
                let v = g.card_view(id);
                if !p.removal.is_empty() || p.name == SINK {
                    if script.contains("SP$ Destroy ")
                        && v.keywords
                            .contains(&mtg_engine::card::Keyword::Indestructible)
                    {
                        return 0;
                    }
                    // Wait for the first removal instead of spending another
                    // card on a permanent already about to leave the battlefield.
                    if g.stack.last().is_some_and(|s| {
                        s.controller == who && s.targets.iter().flatten().any(|t| *t == target)
                    }) && after_top_resolves(g, None)
                        .is_some_and(|t| !t.battlefield.contains(&id))
                    {
                        return 0;
                    }
                }
                (v.controller, 12 + v.power.unwrap_or(0))
            }
        }
    };
    if (controller == who) == beneficial {
        value
    } else {
        0
    }
}

// Only inspect whether a fitting card remains, never the order of the library.
fn can_find_land(g: &Game, who: PlayerId, script: &str) -> bool {
    use mtg_engine::card::{CardType, Supertype};
    let Some(filter) = search_filter(script) else {
        return false;
    };
    g.player(who).library.iter().any(|&id| {
        let types = &g.obj(id).def.types;
        types.has(CardType::Land)
            && filter.split(',').any(|s| match s {
                "Land.Basic" => types.has_supertype(Supertype::Basic),
                "Land.Snow" => types.has_supertype(Supertype::Snow),
                _ => types.has_subtype(s.trim_start_matches("Land.")),
            })
    })
}

// A mandatory target can be friendly when there is no opposing permanent.
// Prefer an opponent for removal, an ally for buffs, and never inspect a hidden zone.
fn trigger_target_score(g: &Game, player: PlayerId, script: &str, target: Target) -> i32 {
    if let Target::Object(id) = target {
        if script.contains("K:Soulshift:") || script.contains("Origin$ Graveyard") && script.contains("Destination$ Hand") {
            return recovery_score(g, player, id);
        }
    }
    let buff = script.contains(":DB$ Untap ")
        || script.contains(":DB$ PutCounter ") && script.contains("CounterType$ P1P1")
        || script.contains(":DB$ Pump ")
            && !script.contains("NumAtt$ -")
            && !script.contains("NumDef$ -");
    let damage = script
        .split(if script.contains("CounterType$ M1M1") {
            "CounterNum$ "
        } else {
            "NumDmg$ "
        })
        .nth(1)
        .and_then(|s| s.split_whitespace().next()?.parse::<i32>().ok())
        .unwrap_or(0);
    let (owner, value) = match target {
        Target::Player(p) => (
            p,
            if damage >= g.player(p).life {
                10000
            } else {
                10
            },
        ),
        Target::Object(id) => {
            let c = g.card_view(id);
            let v = c.power.unwrap_or(0).max(0) + c.toughness.unwrap_or(0).max(0);
            let rank = if script.contains(":DB$ Untap ") && !c.tapped
                || script.contains(":DB$ Tap ") && c.tapped
            {
                0
            } else if damage > 0 && damage + c.damage < c.toughness.unwrap_or(0) {
                1
            } else {
                20 + v
            };
            (c.controller, rank)
        }
    };
    if (owner == player) == buff {
        value
    } else {
        -value
    }
}

// Return linked creatures before using the tap ability again. Never sacrifice
// an empty artifact or count a card exiled by another copy.
fn vacuum_score(g: &Game, who: PlayerId, action: &Action) -> u8 {
    let Action::Activate { source, index, .. } = action else {
        return 0;
    };
    if g.obj(*source).card.name != VACUUM {
        return 0;
    }
    if *index == 1 {
        return if g.track.exiled_with.iter().any(|(&id, &host)| {
            host == *source && g.obj(id).zone == Zone::Exile && g.is_creature(id)
        }) {
            5
        } else {
            0
        };
    }
    let Some(Target::Object(id)) = single_target(action) else {
        return 0;
    };
    // Wait for the main phase before tapping a potential release source.
    // Don't race our own activation for the same card.
    if (g.active == who && !matches!(g.step, mtg_engine::Step::Main1 | mtg_engine::Step::Main2))
        || g.stack.iter().any(|s| {
            s.controller == who && s.targets.iter().flatten().any(|&t| t == Target::Object(id))
        })
    {
        return 0;
    }
    match (g.is_creature(id), g.obj(id).owner != who) {
        (true, true) => 4,
        (true, false) => 3,
        (false, true) => 1,
        _ => 0,
    }
}

fn loyalty(g: &Game, id: ObjectId) -> i32 {
    g.obj(id)
        .counters
        .get(&mtg_engine::card::CounterKind::loyalty())
        .copied()
        .unwrap_or(0)
}

fn walker_score(g: &Game, who: PlayerId, a: &Action) -> i32 {
    let Action::Activate { source, index, .. } = a else {
        return 0;
    };
    if g.obj(*source).card.name == HERO {
        return match index {
            2 => 100,
            0 if g.player(who).library.len() > 1 => 2,
            1 => match single_target(a) {
                Some(Target::Object(id)) if g.obj(id).controller != who => {
                    10 + g.card_view(id).power.unwrap_or_default().max(0)
                }
                Some(Target::Object(id)) if id == *source && g.player(who).library.len() <= 1 => 1,
                _ => 0,
            },
            _ => 0,
        };
    }
    if g.obj(*source).card.name != RAVELER {
        return 0;
    }
    if *index == 0 {
        return 1;
    }
    if g.player(who).library.len() <= 1 {
        return 0;
    }
    if let Some(Target::Object(id)) = single_target(a) {
        let c = g.card_view(id);
        if c.controller == who {
            return 0;
        }
        return 10 + c.power.unwrap_or_default().max(0);
    }
    if loyalty(g, *source) > 3 {
        2
    } else {
        0
    }
}

// Read the actual triggered cost, including effects granted by another
// permanent. The source need not have ward printed on it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WardPrice { OneMana, TwoMana, ThreeMana, TwoLife, ThreeLife }

pub(crate) fn ward_price(ctx: &mtg_engine::state::TriggerCtx) -> Option<WardPrice> {
    use mtg_engine::card::{Keyword, CostPart};
    let Keyword::Ward(cost) = ctx.more.as_ref()?.keyword.as_ref()? else { return None };
    if cost.tap || cost.untap { return None; }
    let mut one = mtg_engine::mana::ManaCost::default();
    one.generic = cost.mana.generic;
    match cost.parts.as_slice() {
        [CostPart::PayLife(2)] if cost.mana == Default::default() => Some(WardPrice::TwoLife),
        [CostPart::PayLife(3)] if cost.mana == Default::default() => Some(WardPrice::ThreeLife),
        [] if cost.mana == one => match one.generic {
            1=>Some(WardPrice::OneMana),2=>Some(WardPrice::TwoMana),3=>Some(WardPrice::ThreeMana),_=>None,
        },
        _ => None,
    }
}

fn resolving_ward(g: &Game, id: ObjectId) -> Option<WardPrice> {
    let item = &g.resolving.as_ref()?.item;
    if item.source != id { return None; }
    ward_price(&item.ctx)
}

// Tabernacle and its Magus grant the trigger to every creature. Its source
// can be a token, a creature with its own unrelated upkeep, or a copy.
// Read the resolving gate even if the grantor has left the battlefield.
pub(crate) fn upkeep_loss_effect(g: &Game, item: &mtg_engine::state::StackItem) -> Option<(u32, &'static str)> {
    use mtg_engine::card::{Amount, Defined, Effect, Who};
    use mtg_engine::card::keyword::additions::{GateKind, KwEffect};
    if g.step != mtg_engine::Step::Upkeep { return None; }
    let [payment, consequence] = item.ability.as_ref()?.nodes.as_slice() else { return None };
    let Effect::Keyword(KwEffect::Gate(gate)) = &payment.effect else { return None };
    if gate.payer != Who::Defined(Defined::You)
        || !matches!(gate.kind, GateKind::Branch { main_when_paid: false, main: 1, .. })
        || gate.x.is_some() || gate.times.is_some() || gate.choose_x.is_some()
        || gate.cost.tap || gate.cost.untap || !gate.cost.parts.is_empty()
    {
        return None;
    }
    let mut generic = mtg_engine::mana::ManaCost::default();
    generic.generic = gate.cost.mana.generic;
    if gate.cost.mana != generic { return None; }
    let loss = match &consequence.effect {
        Effect::Destroy { who: Who::Defined(Defined::Itself) } => "消灭",
        Effect::Sacrifice { who: Who::Defined(Defined::You), amount: Amount::Fixed(1), valid }
            if valid.is_self_only() => "牺牲",
        _ => return None,
    };
    Some((generic.generic, loss))
}

fn upkeep_loss(g: &Game) -> Option<(ObjectId, u32, &'static str)> {
    let resolving = g.resolving.as_ref()?;
    if resolving.next != 0 { return None; }
    let (_, loss) = upkeep_loss_effect(g, &resolving.item)?;
    let cost = g.pay_question_cost()?;
    let Decision::PickOptions { source: Some(src), purpose: Purpose::PayCost, options, min: 1, max: 1, .. } = g.pending()
        else { return None };
    (src == resolving.item.source && options == [Opt::Yes, Opt::No]).then_some((src, cost.mana.generic, loss))
}

// A prepared creature can be granted other payment triggers. Only the
// pay-to-prepare effect itself is redundant when it already has a copy.
fn paying_to_prepare(g: &Game, id: ObjectId) -> bool {
    use mtg_engine::card::{Defined, Effect, Who};
    use mtg_engine::card::effects::misc::{Attribute, TailEffect};
    use mtg_engine::card::keyword::additions::{GateKind, KwEffect};
    let Some(r) = &g.resolving else { return false };
    if r.item.source != id || r.next != 0 { return false; }
    let Some([payment, effect]) = r.item.ability.as_ref().map(|a| a.nodes.as_slice()) else { return false };
    let Effect::Keyword(KwEffect::Gate(gate)) = &payment.effect else { return false };
    let Effect::Tail(tail) = &effect.effect else { return false };
    !gate.cost.tap && !gate.cost.untap && gate.cost.mana == Default::default()
        && matches!(gate.cost.parts.as_slice(), [mtg_engine::card::CostPart::ExileFromGrave { .. }])
        && matches!(gate.kind, GateKind::IfPaid(_) | GateKind::Branch { main_when_paid:true, main:1, .. })
        && matches!(tail.as_ref(), TailEffect::Attribute {
            who:Who::Defined(Defined::Itself), attr:Attribute::Prepared, on:true
        })
}

fn maintenance(g:&Game,id:ObjectId)->Option<String> {
    if let Some(cost) = g.pay_question_cost() {
        if let [mtg_engine::card::CostPart::ExileFromGrave { n, .. }] = cost.parts.as_slice() {
            if !cost.tap && !cost.untap && cost.mana == Default::default() {
                let reason = if paying_to_prepare(g, id) {
                    "，使此生物成为已备法"
                } else {
                    "以支付费用"
                };
                return Some(format!("{}\n是否从你的坟墓场放逐 {n} 张牌{reason}？", object_name(g,id)));
            }
        }
        if let [mtg_engine::card::CostPart::DamageYou(n)] = cost.parts.as_slice() {
            if !cost.tap && !cost.untap && cost.mana == Default::default() {
                return Some(format!("是否让「{}」对你造成{n}点伤害以支付费用？",object_name(g,id)));
            }
        }
    }
    if let Some(price) = resolving_ward(g, id) {
        let price = match price { WardPrice::OneMana => "{1}", WardPrice::TwoMana => "{2}", WardPrice::ThreeMana => "{3}", WardPrice::TwoLife => "2点生命", WardPrice::ThreeLife => "3点生命" };
        return Some(format!("{}的守护：是否支付{price}，避免你的咒语或异能被反击？",object_name(g,id)));
    }
    if g.obj(id).token {return None;}
    let c=printing(&g.obj(id).card.name).chain?;
    if c.target=="Morph" && c.ops[0].0=="Disguise" && g.card_view(id).face_down{
        return Some("守护：是否支付{2}，避免你的咒语或异能被反击？".into());
    }
    if c.event=="pairs167" {
        let script=printing(&g.obj(id).card.name).script;
        if let Some(mana)=script.lines().find_map(|line|line.strip_prefix("K:Echo:")) {
            return Some(format!("{}的返响：是否支付{}？若不支付，牺牲此永久物。",object_name(g,id),cost_symbols(mana)));
        }
        if let Some(mana)=script.lines().find_map(|line|line.strip_prefix("K:Cumulative upkeep:")) {
            let n=g.obj(id).counters.get(&mtg_engine::card::CounterKind::Named("AGE".into())).copied()?;
            return Some(format!("{}的累积维持：是否支付{}（共 {n} 次）？若不支付，牺牲此永久物。",object_name(g,id),cost_symbols(mana)));
        }
    }
    if c.event=="upkeep_cost" && c.target!="Quality" {
        let label=if c.target=="Echo" {
            format!("回响：{}",c.cost)
        }else{
            let n=g.obj(id).counters.get(&mtg_engine::card::CounterKind::Named("AGE".into())).copied()?;
            format!("累积维持：{}（共 {n} 次）",c.cost)
        };
        return Some(format!("{}\n{label}。是否支付？若不支付，牺牲此永久物。",object_name(g,id)));
    }
    if c.target=="Specialize" && g.obj(id).card.name.starts_with("Wilson,") {
        return Some("守护：是否支付{2}？若不支付，反击该咒语或异能。".into());
    }
    if c.target=="Fogey" {
        let price=&g.pay_question_cost()?.mana;
        let reason=if price.colored[4]==2 {
            "回响费用{G}{G}".to_string()
        }else{
            format!("累积维持费用{{{}}}",price.generic)
        };
        return Some(format!("是否支付{reason}？若不支付，牺牲老顽固。"));
    }
    if c.target=="SearchCast" {return Some("是否支付{5}{G}{G}从牌库施放跨冰河亚龙？".into());}
    if c.target=="EitherWard" {
        return Some(if g.pay_question_cost()?.mana.generic==2 {
            "守护：是否支付{2}？若不支付，反击该咒语或异能。"
        } else {
            "守护：是否弃一张牌？也可以改为支付{2}，否则反击该咒语或异能。"
        }.into());
    }
    if c.target=="Evidence" {return Some("守护：是否搜证4？从你的坟墓场放逐法术力值合计至少为4的牌，否则反击该咒语或异能。".into());}
    if c.target=="DiscardWard" {return Some("守护：是否弃一张牌？若不如此作，反击该咒语或异能。".into());}
    if c.target=="Enlist" && printing(&g.obj(id).card.name).script.contains("K:Ward:2"){
        return Some("守护：是否支付{2}？若不如此作，反击该咒语或异能。".into());
    }
    if c.event!="nonland" && !(c.event=="more_actions" && c.target=="Ward") && !(c.event=="pairs168" && c.target=="Fabricate") { return None; }
    if c.ops.iter().any(|op| op.0=="Extort") {
        return Some(format!("{}\n是否支付{{W/B}}以敲诈？若如此作，每位对手失去1点生命，你获得等量的生命。",object_name(g,id)));
    }
    let (label, times) = match c.target {
        "Ward" => {
            let price=if let Some(n)=c.cost.strip_prefix("PayLife<") {
                format!("{}点生命",n.trim_end_matches('>'))
            } else {
                c.cost.split_whitespace().map(|s|format!("{{{s}}}")).collect()
            };
            return Some(format!("{}的守护：是否支付{price}，避免你的咒语或异能被反击？",object_name(g,id)));
        }
        "Fabricate" => {
            let n=printing(&g.obj(id).card.name).script.lines()
                .find_map(|l|l.strip_prefix("K:Fabricate:"))?.parse::<i32>().ok()?;
            return Some(format!("{}\n是否放{n}个+1/+1指示物？选择否将派出{n}个1/1无色自动机衍生神器生物。",object_name(g,id)));
        }
        "Echo"=>("回响",1),
        "Cumulative"=>("累积维持",g.obj(id).counters.get(&mtg_engine::card::CounterKind::Named("AGE".into())).copied().unwrap_or(0)),
        _=>return None,
    };
    let symbols=c.cost.split_whitespace().map(|s|format!("{{{s}}}")).collect::<String>();
    Some(format!("{}\n是否支付{label}费用{}？若不支付，牺牲此永久物。",object_name(g,id),symbols.repeat(times.max(0) as usize)))
}

pub fn champion(g:&Game,id:ObjectId)->bool{
    !g.obj(id).token && g.effect_host(id)==id && printing(&g.obj(id).card.name).chain.is_some_and(|c|c.target=="Champion")
}

pub(crate) const PROVOKE_TEXT: &str = "挑衅：你可以重置目标生物，并使其本回合若能阻挡此生物便须阻挡。";

fn is_provoke(ctx: &mtg_engine::state::TriggerCtx) -> bool {
    matches!(ctx.more.as_ref().and_then(|m| m.keyword.as_ref()), Some(mtg_engine::card::Keyword::Provoke))
}

fn token_payment(g: &Game, id: ObjectId) -> Option<&'static str> {
    let source = printing(&g.obj(id).card.name);
    let chain = source.chain?;
    if chain.event == "scenarios171" && source.script.contains("T:Mode$ Attacks | ValidCard$ Card.Self") {
        return if source.script.contains("DB$ Token | Cost$ PayEnergy<2>") && source.script.contains("TokenScript$ c_1_1_a_servo "){
            Some("是否支付2点能量，派出一个1/1无色自动机衍生神器生物？")
        } else if source.script.contains("DB$ PutCounter | Cost$ PayEnergy<2> | Defined$ Self | CounterType$ P1P1 | CounterNum$ 1\n") {
            Some("是否支付2点能量，在此生物上放置一个+1/+1指示物？")
        } else if source.script.contains("DB$ Pump | Cost$ PayEnergy<1> | Defined$ Self | NumAtt$ +2\n") {
            Some("是否支付1点能量，使此生物得+2/+0直到回合结束？")
        } else { None };
    }
    if chain.event != "token_event" {return None;}
    Some(match chain.target {
        "trigger_engineer"=>"是否支付{2}，派出一个组构体衍生神器生物？",
        "trigger_myr"=>"是否支付{1}，派出一个1/1秘耳？",
        "trigger_slide"=>"是否支付{1}，派出一个1/1且具敏捷异能的鬼怪？",
        "trigger_sky"=>"是否支付{1}{U}，派出一个2/2且具飞行异能的巨灵／修行僧？",
        "trigger_life"=>"是否支付{2}，派出一个4/4且具践踏异能的真菌／野兽？",
        "trigger_haven"=>"是否支付{1}，派出一个2/2且具飞行异能的龙兽？",
        "trigger_cairn"=>"是否支付{W}，派出一个1/1且具飞行异能的精怪？",
        "trigger_general"=>"是否支付{2}{W}，派出两个1/1士兵衍生结界生物？",
        "trigger_worship"=>"是否支付{2}{U}，派出一个2/2且具飞行异能的鸟衍生结界生物？",
        "phase_smelter"=>"是否支付{1}并牺牲一个神器，派出一个3/1且具敏捷异能的组构体？",
        "zone_jedit"=>"是否支付{G}，派出一个2/2且具树林行者异能的猫／战士？",
        "zone_library"=>"是否支付{1}，派出一个1/1且具飞行异能的精怪？",
        "zone_stone"=>"是否支付{2}{R}，派出一个3/1且具践踏与敏捷异能的元素？在下一个结束步骤开始时放逐它。",
        "combat_militia"=>"是否支付{W}，派出一个横置且正进行攻击的洁英／士兵？",
        "combat_harrier"=>"是否支付{2}，派出一个横置且正进行攻击的机器人？战斗结束时牺牲它。",
        "combat_kazuul"=>"是否支付{3}？若不支付，对手将派出一个3/3食人魔。",
        "bandit"=>"是否支付1点生命以派出一个珍宝？",
        "blight"=>"是否衰萎1以派出一个珍宝？",
        "tithe"=>"是否支付{2}？若不支付，对手将派出一个珍宝。",
        _ => return None,
    })
}

pub const MODULAR_MOVE:&str="将此生物上的+1/+1指示物放到目标神器生物上";
pub fn deploy_from_hand(g: &Game, id: ObjectId) -> Option<&'static str> {
    let obj = g.obj(id);
    if obj.token { return None; }
    // Generated emblems and copies need not have a printing-table entry.
    let index = CARDS.binary_search_by_key(&obj.card.name.as_str(), |p| p.name).ok()?;
    let p = &CARDS[index];
    if !p.chain.is_some_and(|c| c.event == "scenarios171")
        || !p.script.contains("Origin$ Hand | Destination$ Battlefield") { return None; }
    Some(if p.script.contains("ChangeType$ Creature ") { "将手牌中的一张生物牌放进战场" }
         else if p.script.contains("Tapped$ True") { "将手牌中的一张基本地牌横置放进战场" }
         else if p.script.contains("ChangeType$ Land.Basic") { "将手牌中的一张基本地牌放进战场" }
         else { "将手牌中的一张地牌放进战场" })
}

fn optional_trigger(g: &Game, id: ObjectId) -> Option<&'static str> {
    if let Some(host) = split_bridge::effect_source(g,id) {
        return Some(split_bridge::choice_text(g,host));
    }
    if let Some(text) = deploy_from_hand(g,id) { return Some(text); }
    if g.obj(id).card.name=="Viconia, Disciple of Rebirth" {return Some("将幻变的生物牌直接放进战场");}
    if g.obj(id).card.name==BEAST_EMBLEM {return Some("搜寻一张生物牌放进战场，然后洗牌");}
    if g.obj(id).card.name=="Ajani's Chosen" {
        return Some("将刚进场的灵气贴附于新派出的猫衍生物");
    }
    // A granted trigger survives its grantor leaving the battlefield.
    if g.resolving.as_ref().is_some_and(|r| r.item.source == id && is_provoke(&r.item.ctx)) {
        return Some("重置目标生物，并使其本回合若能阻挡此生物便须阻挡");
    }
    // A Heat Shimmer copy still has the original's optional trigger. Resolve
    // its own copied face, not the original object (which can already be gone).
    let obj = g.obj(id);
    if obj.token && (obj.card.name.is_empty() || g.copied_permanent(id).is_none()) {
        return None;
    }
    let source = try_printing(&obj.card.name)?;
    match obj.card.name.as_str() {
        GARRUK => return Some("将一张绿色生物牌从手上放进战场"),
        "Clone" => return Some("复制战场上的一个生物"),
        "Liliana's Shade" => return Some("搜寻一张沼泽牌，展示并置于手上，然后洗牌"),
        "Veilborn Ghoul" => return Some("将此牌从坟墓场移回手上"),
        "Disciple of Freyalise" => return Some("牺牲另一个生物，按其力量获得生命并抓牌"),
        "Sundering Eruption" => return Some("搜寻一张基本地牌并将其横置放进战场"),
        "Boseiju, Who Endures" => return Some("搜寻一张有基本地类别的地牌并将其放进战场"),
        _ => {}
    }
    if source.chain.is_some_and(|c| matches!(c.event,"single166"|"pairs167")) && source.script.contains("OptionalDecider$ You") {
        return source.self_trigger.split_once("你可以")
            .map(|(_, effect)| effect.split('。').next().unwrap_or(effect));
    }
    if source.name=="Thunderous Wrath" {return Some("展示此牌并触发奇迹异能");}
    if source.chain.is_some_and(|c| c.target=="MiracleSquad"){return Some("展示风天使并触发奇迹异能");}
    if g.obj(id).card.name=="Karlach, Tiefling Punisher" {return Some("牺牲一个生物，抓两张牌并使每位对手失去2点生命");}
    if source.chain.is_some_and(|c| c.target=="Ripple"){return Some("涟波4：展示牌库顶四张牌，可免费施放其中任意数量与此咒语同名的牌");}
    if champion(g,id){return Some("放逐另一个符合条件的永久物？若不放逐，牺牲此牌");}
    if source.chain.is_some_and(|c| c.target=="Modular"){return Some(MODULAR_MOVE);}
    if source.chain.is_some_and(|c| c.target=="Graft"){return Some("将一个+1/+1指示物移到新进场的生物上");}
    if source.chain.is_some_and(|c| c.target=="Provoke"){return Some("重置目标生物，并使其本回合若能阻挡此生物便须阻挡");}
    if source.chain.is_some_and(|c| c.event=="nonland" && c.target=="Unleash") {
        return Some(source.self_trigger);
    }
    if source.chain.is_some_and(|c| c.event=="search_wave" && c.ops[0].2==1) {
        return Some(source.self_trigger.split_once("你可以").map_or(source.self_trigger, |(_,t)| t));
    }
    if let Some(text) = source.entry_search() {
        return text.strip_prefix("你可以");
    }
    if source.chain.is_some_and(|c| c.event=="scenarios171") && source.script.lines().any(|line|
        line.starts_with("SVar:") && line.split(" | ").any(|arg|arg=="Optional$ True")) {
        return Some(source.self_trigger.split_once("你可以").map_or(source.self_trigger, |(_,text)|text));
    }
    // A single optional trigger already has an unambiguous localized prompt.
    // Do not use the first ability on cards with multiple distinct triggers.
    let mut triggers = source.script.lines().filter(|line| line.starts_with("T:"));
    if triggers.next().is_some_and(|t| t.contains("OptionalDecider$ You | "))
        && triggers.next().is_none() {
        if let Some((_, effect)) = source.self_trigger.split_once("你可以") {
            if !effect.trim().is_empty() { return Some(effect); }
        }
    }
    if source.chain.is_some_and(|c| matches!(c.target,"Soulshift"|"Transfer") || matches!(c.event, "scenarios171" | "target_enter" | "target_death" | "limited_window") && source.script.contains("OptionalDecider$ You | ")) {
        return Some(source.self_trigger.split_once("你可以").map_or(source.self_trigger, |(_,text)| text));
    }
    let token = source.token?;
    source
        .script
        .contains("T:Mode$ Taps | ValidCard$ Card.Self | OptionalDecider$ You | ")
        .then(|| token.rule.trim_start_matches("你可以"))
}

fn land_entry_cost(g: &Game, id: ObjectId) -> Option<String> {
    // A token copy still has the land's entry cost. Ordinary tokens need
    // not have any registered printing at all.
    let obj = g.obj(id);
    let p = try_printing(if obj.token { &obj.def.name } else { &obj.card.name })?;
    if let Some(back) = p.modal {
        return (g.obj(id).def.name == back.name && back.life > 0)
            .then(|| format!("支付{}点生命", back.life));
    }
    if p.script.contains("UnlessCost$ PayLife<2>") {
        return Some("支付2点生命".into());
    }
    let types = p
        .script
        .split_once("UnlessCost$ Reveal<1/")?
        .1
        .split(['/', '>'])
        .next()?;
    let labels = types
        .split(',')
        .map(|t| {
            Some(match t {
                "Plains" => "平原",
                "Island" => "海岛",
                "Swamp" => "沼泽",
                "Mountain" => "山脉",
                "Forest" => "树林",
                "Giant" => "巨人",
                "Goblin" => "鬼怪",
                "Elf" => "妖精",
                "Faerie" => "仙灵",
                "Merfolk" => "人鱼",
                "Elemental" => "元素",
                _ => return None,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(format!("从手上展示一张{}牌", labels.join("或")))
}

// Keep an available spell instead of spending its only copy as a land. For
// Pathways, count sources by permanent, including the face actually in play.
fn bot_land<'a>(g: &Game, who: PlayerId, actions: &'a [Action]) -> Option<&'a Action> {
    let mut spare = None;
    let mut pathway = None;
    let mut best = (false, 0);
    let mut needs = None;
    for action in actions {
        let Action::PlayLand { card, back } = action else {
            continue;
        };
        let front = &g.obj(*card).card;
        if printing(&front.name).chain.is_some_and(|c|c.event=="channel") {
            if g.battlefield.iter().any(|&id|g.obj(id).controller==who && g.obj(id).card.name==front.name)
                || actions.iter().any(|a|matches!(a,Action::Activate{source,..} if source==card) && spell_score(g,who,a)>0) {
                continue;
            }
            spare.get_or_insert(action);
            continue;
        }
        if bounce_source(g, *card) {
            // A lone bounce land immediately returns itself. Prefer playing a
            // regular land first, then return a tapped land on a later turn.
            if g.battlefield.iter().any(|&id| {
                g.obj(id).controller == who
                    && g.obj(id).def.types.has(mtg_engine::card::CardType::Land)
            }) {
                spare.get_or_insert(action);
            }
            continue;
        }
        let Some(modal) = printing(&front.name).modal else {
            return Some(action); // Preserve the ordinary land order.
        };
        if !modal.front_land {
            if spare.is_none()
                && !actions
                    .iter()
                    .any(|a| matches!(a, Action::Cast { card: id, .. } if id == card))
            {
                spare = Some(action);
            }
            continue;
        }
        let face = if *back {
            front.faces.first()
        } else {
            Some(front)
        };
        let Some(ManaProduce::Color(color)) = face
            .and_then(|f| f.mana_abilities.first())
            .map(|a| &a.produce)
        else {
            spare.get_or_insert(action);
            continue;
        };
        let scores = needs.get_or_insert_with(|| {
            let sources: Vec<_> = g
                .battlefield
                .iter()
                .filter(|&&id| g.obj(id).controller == who)
                .map(|&id| g.mana_abilities_of(id))
                .collect();
            mtg_engine::mana::Color::ALL.map(|c| {
                let available = sources
                    .iter()
                    .filter(|abilities| abilities.iter().any(|a| a.produce.can_make(Some(c))))
                    .count() as u32;
                let missing = g
                    .player(who)
                    .hand
                    .iter()
                    .filter(|&&id| g.obj(id).def.mana_cost.colored[c.index()] > available)
                    .count();
                (available == 0 && missing > 0, missing)
            })
        });
        let score = scores[color.index()];
        if pathway.is_none() || score > best {
            pathway = Some(action);
            best = score;
        }
    }
    pathway.or(spare)
}

#[test]
fn bot_keeps_castable_modal_spells_and_chooses_the_missing_pathway_color() {
    const PATH: &str = "Riverglide Pathway";
    const FLOWER: &str = "Tangled Florahedron";
    let mut db = catalog_db(&[]);
    let who = PlayerId(0);
    for (hand, field, expected, cast) in [
        (vec![FLOWER, PATH, "Forest"], vec![], "Forest", false),
        (vec![FLOWER], vec![], "Tangled Vale", false),
        (vec![FLOWER], vec!["Forest", "Forest"], FLOWER, true),
        (vec![PATH, "Shock"], vec![], "Lavaglide Pathway", false),
        (
            vec![FLOWER, PATH, "Shock", "Divination"],
            vec!["Island"],
            "Lavaglide Pathway",
            false,
        ),
        (
            vec![PATH, "Shock", "Divination"],
            vec!["Mountain"],
            PATH,
            false,
        ),
        (vec![PATH, "Counterspell"], vec!["Island"], PATH, false),
    ] {
        let fixture = serde_json::from_value(serde_json::json!({
            "name": expected,
            "players": [
                {"hand": hand, "battlefield": field, "library": ["Forest"]},
                {"battlefield": ["Mountain"], "library": ["Island"]}
            ],
            "start": {"turn": 3, "active": 0, "phase": "main1"}
        }))
        .unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        let action = bot(&g, who);
        assert_eq!(
            matches!(action, Action::Cast { .. }),
            cast,
            "{expected}: {action:?}"
        );
        g.submit(who, action).unwrap();
        let id = if cast {
            g.stack[0].source
        } else {
            *g.battlefield.last().unwrap()
        };
        assert_eq!(g.obj(id).def.name, expected);
        assert_eq!(g.obj(id).controller, who);
    }
}

#[test]
fn bot_pairs_legal_blockers_and_skips_impossible_menace() {
    let mut db = catalog_db(&[]);
    let (a, b) = (PlayerId(0), PlayerId(1));
    for (attack, defense, expected) in [
        (vec!["Goblin Trailblazer"], vec!["Runeclaw Bear"], 0),
        (vec!["Sky Terror"], vec!["Runeclaw Bear", "Wind Drake"], 0),
        (
            vec!["Sky Terror"],
            vec!["Runeclaw Bear", "Wind Drake", "Wind Drake"],
            2,
        ),
        (
            vec!["Goblin Trailblazer", "Goblin Trailblazer"],
            vec!["Runeclaw Bear"; 3],
            2,
        ),
        (
            vec!["Goblin Trailblazer", "Runeclaw Bear"],
            vec!["Runeclaw Bear"],
            1,
        ),
    ] {
        let s = serde_json::from_value(serde_json::json!({"name":"menace","players":[
            {"battlefield":attack,"library":["Island"]},
            {"battlefield":defense,"library":["Island"]}],
            "start":{"turn":2,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut game = mtg_engine::scenario::build(&mut db, &s).unwrap();
        for _ in 0..32 {
            match game.pending() {
                Decision::DeclareAttackers { candidates, .. } => {
                    let attackers = candidates
                        .into_iter()
                        .map(|id| (id, Target::Player(b)))
                        .collect();
                    game.submit(a, Action::DeclareAttackers { attackers })
                        .unwrap();
                }
                Decision::DeclareBlockers { .. } => break,
                _ => {
                    let (who, act) = default_answer(&game).unwrap();
                    game.submit(who, act).unwrap();
                }
            }
        }
        let act = bot(&game, b);
        let Action::DeclareBlockers { ref blocks } = act else {
            panic!("{attack:?} vs {defense:?}")
        };
        assert_eq!(blocks.len(), expected, "{attack:?} vs {defense:?}");
        game.submit(b, act).unwrap();
    }
}

// SA's default plan excludes every "can't block alone" creature, even if
// another blocker can join it. Try those creatures as a team, and require
// a successful engine submission before using the improved score (509.1c).
fn required_team(g: &Game, player: PlayerId, candidates: &[ObjectId], attackers: &[ObjectId])
    -> Vec<(ObjectId, ObjectId)>
{
    use mtg_engine::card::Keyword;
    let default = g.required_blocks(candidates, attackers);
    let needs_company = |b| g.characteristics(b).keywords.iter().any(|k|
        matches!(k, Keyword::CantBlockAlone | Keyword::CantAttackAlone { block: true }));
    if candidates.len() < 2 || !candidates.iter().copied().any(needs_company) {
        return default;
    }
    // Each eligible blocker satisfies a separate lure requirement. Only
    // one blocker earns credit for each "must be blocked" attacker.
    let mut team = vec![];
    let mut free = candidates.to_vec();
    for &a in attackers {
        for k in &g.characteristics(a).keywords {
            let Keyword::AllMustBlock(filter) = k else { continue };
            let eligible = |b| g.can_block(b, a) && filter.as_ref().map_or(true,
                |v| g.card_matches(v, b, a, g.obj(a).controller));
            if has_menace(g, a) && free.iter().copied().filter(|&b| eligible(b)).nth(1).is_none() {
                continue;
            }
            free.retain(|&b| {
                if !eligible(b) { return true; }
                team.push((b, a));
                false
            });
        }
    }
    for &a in attackers {
        if !g.characteristics(a).keywords.contains(&Keyword::MustBeBlocked)
            || team.iter().any(|p| p.1 == a) { continue; }
        let double = g.characteristics(a).keywords.contains(&Keyword::BlockedByTwoOrMore)
            && free.iter().filter(|&&b|g.can_block(b,a)).count()>=2;
        let need = if double || has_menace(g, a) { 2 } else { 1 };
        let helpers: Vec<_> = free.iter().copied().filter(|&b| g.can_block(b, a)).take(need).collect();
        if helpers.len() == need {
            free.retain(|b| !helpers.contains(b));
            team.extend(helpers.into_iter().map(|b| (b, a)));
        }
    }
    if team.len() == 1 && needs_company(team[0].0) {
        // The companion can block a different attacker.
        if let Some(pair) = attackers.iter().filter(|&&a| !has_menace(g, a)).find_map(|&a|
            free.iter().find(|&&b| g.can_block(b, a)).map(|&b| (b, a))) {
            team.push(pair);
        }
    }
    if block_score(g, attackers, &team) > block_score(g, attackers, &default)
        && g.clone().submit(player, Action::DeclareBlockers { blocks: team.clone() }).is_ok() {
        team
    } else {
        default
    }
}

fn block_score(g: &Game, attackers: &[ObjectId], pairs: &[(ObjectId, ObjectId)]) -> usize {
    use mtg_engine::card::Keyword;
    let mut total = 0;
    for &a in attackers {
        for k in &g.characteristics(a).keywords {
            match k {
                Keyword::BlockedByTwoOrMore => total += usize::from(pairs.iter().filter(|p|p.1==a).count()>=2),
                Keyword::MustBeBlocked => total += usize::from(pairs.iter().any(|p| p.1 == a)),
                Keyword::AllMustBlock(filter) => total += pairs.iter().filter(|&&(b,x)| x == a &&
                    filter.as_ref().map_or(true, |v| g.card_matches(v, b, a, g.obj(a).controller))).count(),
                _ => {}
            }
        }
    }
    total
}

// can_block checks a single pairing. Only declarations with a group
// restriction need an extra preview of the engine's complete decision.
fn valid_block_team(g:&Game, player:PlayerId, action:&Action,
                    candidates:&[ObjectId], attackers:&[ObjectId]) -> bool {
    use mtg_engine::card::Keyword;
    let Action::DeclareBlockers { blocks } = action else { return false };
    let mandatory = attackers.iter().any(|&a| g.characteristics(a).keywords.iter()
        .any(|k| matches!(k, Keyword::MustBeBlocked | Keyword::AllMustBlock(_))));
    if mandatory {
        // SA checks each attacker for idle blockers. A team can also be illegal
        // when all blockers have been diverted to an ordinary attacker.
        if g.clone().submit(player,action.clone()).is_err() { return false; }
        return block_score(g, attackers, blocks) >=
            block_score(g, attackers, &required_team(g, player, candidates, attackers));
    }
    // Provoke records a blocker/attacker pair in combat state, not a
    // keyword on either permanent. Validate even an empty declaration.
    g.clone().submit(player, action.clone()).is_ok()
}

fn has_menace(g: &Game, id: ObjectId) -> bool {
    g.card_view(id)
        .keywords
        .contains(&mtg_engine::card::Keyword::Menace)
}


#[cfg(test)]
#[path = "block_conflicts.rs"]
mod block_conflicts;

#[test]
fn forced_blocks_check_the_entire_defending_team() {
    use mtg_engine::scenario;
    let mut db = catalog_db(&[]);
    for (name,required) in [("Prized Unicorn",3),("Gaea's Protector",1),("Talruum Piper",2)] {
        let spec=serde_json::from_value(serde_json::json!({
            "name":name,"players":[{"battlefield":["Memnite",name],"library":["Forest"]},
            {"battlefield":["Memnite","Ornithopter","Ornithopter"],"library":["Island"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}
        })).unwrap();
        let mut game=scenario::build(&mut db,&spec).unwrap();
        let field=game.battlefield.clone();
        let source=field[1];
        let mate=field[0];
        for _ in 0..40 {
            match game.pending() {
                Decision::DeclareAttackers{player,..}=>{
                    let attackers=vec![(mate,Target::Player(PlayerId(1))),(source,Target::Player(PlayerId(1)))];
                    game.submit(player,Action::DeclareAttackers{attackers}).unwrap();
                }
                Decision::DeclareBlockers{..}=>break,
                _=>{let (who,act)=scenario::default_answer(&game).unwrap();game.submit(who,act).unwrap();}
            }
        }
        let Decision::DeclareBlockers{player,..}=game.pending() else {panic!("{name}")};
        let ok=|blocks|menu(&game,&Selection{blocks,..Default::default()},false).unwrap()
            .choices.iter().any(|c|c.key=="ok");
        assert!(!ok(vec![]));
        assert!(!ok(field[2..].iter().map(|&id|(id,mate)).collect()));
        assert_eq!(ok(vec![(field[3],source)]),required==1);
        assert_eq!(ok(vec![(field[3],source),(field[4],source)]),required<=2);
        assert!(ok(field[2..].iter().map(|&id|(id,source)).collect()));
        let act=bot(&game,player);
        let Action::DeclareBlockers{ref blocks}=act else {panic!("{name}")};
        assert!(ok(blocks.clone()) && blocks.iter().filter(|p|p.1==source).count()>=required);
        game.submit(player,act).unwrap();
    }
}

#[test]
fn bot_does_not_declare_a_lone_restricted_blocker() {
    use mtg_engine::scenario;
    let mut db = catalog_db(&[]);
    for p in CARDS.iter().filter(|p| p.chain.is_some_and(|c|c.target=="Formation")) {
        let mut game = scenario::build(&mut db,&serde_json::from_value(serde_json::json!({
            "name":p.name, "players":[{"battlefield":["Memnite"],"library":["Forest"]},
                                      {"battlefield":[p.name],"library":["Island"]}],
            "start":{"turn":4,"active":0,"phase":"main1"}
        })).unwrap()).unwrap();
        let mut reached = false;
        for _ in 0..48 {
            let (seat,action)=scenario::default_answer(&game).unwrap();
            let action=match game.pending() {
                Decision::DeclareAttackers{candidates,..} => Action::DeclareAttackers{
                    attackers:vec![(candidates[0],Target::Player(PlayerId(1)))]
                },
                Decision::DeclareBlockers{..} => {
                    reached=true;
                    bot(&game,seat)
                }
                _=>action,
            };
            game.submit(seat,action).unwrap_or_else(|e|panic!("{} {e}",p.name));
            if reached { break; }
        }
        assert!(reached,"{}",p.name);
    }
}

// These hand abilities are the primary way to play the card. Do not
// prefer suspend to a regular cast for spells with a printed mana cost.
pub(crate) fn suspend_only(name: &str) -> bool {
    matches!(name, "Ancestral Vision" | "Wheel of Fate" | "Inevitable Betrayal"
        | "Crashing Footfalls" | "Living End" | "Resurgent Belief" | "Profane Tutor"
        | "Deep Dish Pizza" | "Gaea's Will" | "Glimpse of Tomorrow"
        | "Restore Balance" | "Hypergenesis")
}

// SA samples payment combinations. A newly created token can be beyond
// that sample even when the opponent is targeting it for removal.
fn include_threatened_token(g: &Game, who: PlayerId, actions: &mut Vec<Action>) {
    let Some(top) = g.stack.last().filter(|item| item.controller != who) else { return };
    for target in top.targets.iter().flatten() {
        let Target::Object(id) = *target else { continue };
        let obj = g.obj(id);
        if !obj.token || obj.controller != who || obj.zone != Zone::Battlefield {
            continue;
        }
        let mut seen = std::collections::HashSet::new();
        for i in 0..actions.len() {
            let Action::Activate { source, index, choices } = &actions[i] else { continue };
            if choices.sacrifice.len() != 1 || !choices.targets.is_empty()
                || !seen.insert((*source, *index)) || g.obj(*source).token
            {
                continue;
            }
            let name = g.obj(*source).card.name.as_str();
            let Ok(card) = CARDS.binary_search_by_key(&name, |p| p.name) else { continue };
            if !CARDS[card].activation.is_some_and(|s| s.choose_sacrifice)
                || actions.iter().any(|a| matches!(a, Action::Activate { source: s, index: n, choices: c }
                    if s == source && n == index && c.sacrifice == [id]))
            {
                continue;
            }
            let mut candidate = actions[i].clone();
            if let Action::Activate { choices, .. } = &mut candidate {
                choices.sacrifice[0] = id;
            }
            if g.check_action(who, &candidate).is_ok() {
                actions.push(candidate);
            }
        }
    }
}

// All five Pacts are free to cast, but missing the next upkeep payment
// loses the game. Only the bot evaluates that risk. A player can still cast
// one with an empty battlefield.
fn pact_cost(name: &str) -> Option<mtg_engine::mana::ManaCost> {
    let cost = match name {
        "Summoner's Pact" => "2 G G",
        "Slaughter Pact" => "2 B",
        "Pact of Negation" => "3 U U",
        "Intervention Pact" => "1 W W",
        "Pact of the Titan" => "4 R",
        _ => return None,
    };
    Some(mtg_engine::mana::ManaCost::parse(cost).expect("fixed Pact cost"))
}

fn bot_can_cover_pact(g: &Game, who: PlayerId, action: &Action) -> bool {
    use mtg_engine::card::{CounterKind, Keyword};
    let Action::Cast { card, .. } = action else { return true };
    let Some(mut due) = pact_cost(&g.obj(*card).card.name) else { return true };
    // Include both resolved Pacts and spells still waiting to resolve.
    let resolved = g.mem.delayed.iter().filter(|d| d.controller == who).map(|d| d.source);
    let pending = g.stack.iter().filter(|s| s.controller == who).filter_map(|s| s.card);
    for id in resolved.chain(pending) {
        if let Some(cost) = pact_cost(&g.obj(id).card.name) {
            due = due.plus(&cost);
        }
    }
    // Forecast ordinary untaps on a copy. Floating mana and lands still
    // in hand cannot fund next upkeep. Let SA match sources to colors.
    let mut next = g.clone();
    next.players[who.0 as usize].pool = Default::default();
    next.active = who;
    next.step = mtg_engine::Step::Upkeep;
    let stun = CounterKind::Named("STUN".into());
    for &id in &g.battlefield {
        let o = g.obj(id);
        if o.controller == who && o.tapped && !o.ext.skip_untap
            && !g.has_keyword(id, &Keyword::SkipNextUntap)
            && !o.counters.contains_key(&stun)
        {
            std::sync::Arc::make_mut(&mut next.objects[id.0 as usize]).tapped = false;
        }
    }
    next.refresh();
    // A proactive tutor can wait until our main phase. Don't bet the game
    // on a blocker surviving the opponent's turn (e.g. Eldrazi Spawn).
    let mut exposed = Vec::new();
    if g.obj(*card).card.name == "Summoner's Pact" && who != g.active && !g.same_team(who, g.active) {
        exposed.extend(g.battlefield.iter().copied().filter(|&id|
            g.obj(id).controller == who && g.is_creature(id)));
    }
    if next.plan_payment(who, &due, &exposed).is_some_and(|pay|
        (next.payment_pain(&pay) + pay.life) < next.player(who).life.max(0) as u32)
    {
        return true;
    }
    // Pact of Negation can protect a winning spell. Only count a win SA
    // can demonstrate on the current stack, without guessing later draws.
    if !g.stack.iter().any(|s| s.controller == who) { return false; }
    let mut trial = g.clone();
    if trial.submit(who, action.clone()).is_err() { return false; }
    for _ in 0..=trial.stack.len() * trial.players.len() {
        match trial.pending() {
            Decision::GameOver { winners } => return winners.contains(&who),
            Decision::Priority { player } if !trial.stack.is_empty() => {
                if trial.submit(player, Action::Pass).is_err() { return false; }
            }
            _ => return false,
        }
    }
    false
}

// The public CostTap decision bounds the number of cards, not their
// combined power. Use the engine's own total for the prompt and the AI.
fn tap_power_required(g: &Game, id: ObjectId) -> Option<u32> {
    (g.obj(id).def.name == "Bow to My Command").then_some(8)
}

fn tap_power(g: &Game, cards: &[ObjectId]) -> u32 {
    g.cost_total(cards, mtg_engine::card::cost::parts::TotalStat::Power)
}

pub fn bot(g: &Game, who: PlayerId) -> Action {
    if let Decision::PickCards { purpose:Purpose::CostTap, source:Some(id), mut options, min, max, .. } = g.pending() {
        if let Some(required) = tap_power_required(g, id) {
            options.sort_by_key(|&c| std::cmp::Reverse(tap_power(g, &[c])));
            let mut cards = Vec::new();
            for c in options.into_iter().take(max) {
                cards.push(c);
                if cards.len() >= min && tap_power(g, &cards) >= required {
                    return Action::PickCards { cards };
                }
            }
        }
    }
    if let Some(group) = search_groups::SearchGroup::current(g) {
        if let Decision::PickCards { options, max, .. } = g.pending() {
            return group.choose(g, options, max);
        }
    }
    if upkeep_loss(g).is_some() { return Action::yes(true); }
    if let Decision::PickOptions { purpose: Purpose::PlanarResult, options, .. } = g.pending() {
        let picked = options.iter().position(|o| *o == Opt::Mode(1)).unwrap_or(0);
        return Action::PickOptions { picks: vec![picked] };
    }
    if g.loki().is_some(){
        match g.pending(){
            Decision::PickTargets{source:Some(id),purpose:Purpose::TriggerTargets,options,max,..} if g.loki_board(id)=>{
                let mut seen=Vec::new();
                let targets=options.into_iter().filter(|t|{
                    if let Target::Object(c)=*t {
                        let q=g.obj(c).controller;
                        if seen.contains(&q){return false}
                        seen.push(q);
                    }
                    true
                }).take(max).collect();
                return Action::PickTargets{targets}
            }
            Decision::PickOptions{source:Some(id),purpose:Purpose::ChooseEffect,options,..} if g.loki_board(id)=>{
                let best=[1,7,9,4,8,5,6,3,2,0].iter().find_map(|i|options.iter().position(|o|matches!(o,Opt::Mode(j) if j==i))).unwrap_or(0);
                return Action::PickOptions{picks:vec![best]}
            }
            Decision::PickCards{source:Some(id),purpose:Purpose::ChooseCard,options,min,..} if g.loki_board(id)=>
                return Action::PickCards{cards:options.into_iter().take(min).collect()},
            Decision::PickOptions{source:Some(id),purpose:Purpose::Optional,..} if g.loki_board(id)=>
                return Action::yes(true),
            _=>{}
        }
    }
    if g.ixalan_enabled(){
        match g.pending(){
            Decision::PickOptions{source:Some(id),purpose:Purpose::ChooseEffect,options,..} if g.ixalan_board(id)=>
                return Action::PickOptions{picks:vec![(who.0 as usize+g.turn as usize)%options.len()]},
            Decision::PickCards{source:Some(id),purpose:Purpose::ChooseCard,options,min,..} if g.ixalan_board(id)=>
                return Action::PickCards{cards:options.into_iter().take(min).collect()},
            Decision::PickOptions{source:Some(id),purpose:Purpose::Optional,..} if g.ixalan_board(id)=>
                return Action::yes(true),
            _=>{}
        }
    }
    if g.pizza_enabled(){
        match g.pending(){
            Decision::PickCards{source:Some(id),purpose:Purpose::ChooseCard,options,..} if g.pizza_card(id)=>
                return Action::PickCards{cards:options.into_iter().take(1).collect()},
            Decision::PickOptions{source:Some(id),purpose:Purpose::Optional,..} if g.pizza_card(id)=>
                return Action::yes(!g.pizza_prompt().starts_with("弃掉手牌") || (g.player(who).library.len()>4 && g.player(who).hand.len()<4 && g.player(who).life>4)),
            _=>{}
        }
    }
    if g.clans_enabled() {
        match g.pending() {
            Decision::PickOptions{source:Some(id),purpose:Purpose::ChooseEffect,..} if g.clan_board(id)=>
                return Action::PickOptions{picks:vec![(who.0 as usize+g.turn as usize)%5]},
            Decision::PickOptions{source:Some(id),purpose:Purpose::Endure,..} if g.clan_board(id)=>
                return Action::PickOptions{picks:vec![0]},
            Decision::PickCards{source:Some(id),purpose:Purpose::ChooseCard,options,..} if g.clan_board(id)=>
                return Action::PickCards{cards:options.into_iter().take(1).collect()},
            _=>{}
        }
    }
    if g.frontier_enabled() {
        match g.pending() {
            Decision::PickOptions {source:Some(id),purpose:Purpose::ChooseEffect,..} if g.frontier_board(id)=>
                return Action::PickOptions {picks:vec![if g.turn%2==0 {2} else {0}]},
            Decision::PickCards {source:Some(id),purpose:Purpose::ChooseCard,options,..} if g.frontier_board(id) =>
                return Action::PickCards {cards:vec![*options.iter().find(|&&o|g.obj(o).controller==who).unwrap_or(&options[0])]},
            _=>{}
        }
    }
    if g.rings_enabled() {
        match g.pending() {
            Decision::PickOptions { source:Some(id), purpose:Purpose::ChooseEffect, .. } if g.party_name(id).is_some() => {
                let k = if g.party_name(id)==Some("力量之戒") { who.0 as usize % 4 }
                    else if g.player(who).hand.len()<4 && g.player(who).library.len()>3 { 0 } else { 2 };
                return Action::PickOptions { picks:vec![k] };
            }
            Decision::PickOptions { source:Some(id), purpose:Purpose::Optional, .. } if g.party_name(id).is_some() =>
                return Action::yes(true),
            Decision::PickTargets {source:Some(id),purpose:Purpose::TriggerTargets,options,min:0,max:1,..}
                if g.party_name(id).is_some() => return Action::PickTargets {
                    targets:options.into_iter().filter(|t|matches!(t,Target::Object(x) if g.obj(*x).controller==who)).take(1).collect()
                },
            _ => {}
        }
    }
    let pending = g.pending();
    if let Decision::PickOptions {source:Some(id),purpose:Purpose::ChooseEffect,options,..} = &pending {
        if g.obj(*id).card.name=="Face to Face" && options.len()==3 {
            // Independent deterministic choices. Opposite roles cannot tie
            // forever, even when the first and fourth seats are both bots.
            let offset=usize::from(who!=g.obj(*id).controller);
            return Action::PickOptions{picks:vec![(id.0 as usize + offset) % 3]};
        }
    }
    // A dungeon is a command-zone effect. Its room decisions do not have a deck printing.
    if let Decision::PickOptions { source: Some(id), .. }
        | Decision::PickCards { source: Some(id), .. }
        | Decision::PickTargets { source: Some(id), .. } = &pending {
        let o = g.obj(*id);
        if dungeon::identify(g, *id).is_some() {
            // The first Undercity room offers a basic land. The scenario
            // fallback declines optional searches, which wastes this room.
            if let Decision::PickCards { purpose: Purpose::Search, options, max, .. } = &pending {
                if o.card.name == "Undercity" {
                    return Action::PickCards { cards: options.iter().copied().take(*max).collect() };
                }
            }
            return default_answer(g).expect("dungeon choice").1;
        }
    }
    if let Some(a) = terra_ai::decision(g, who, &pending) { return a; }
    if matches!(pending,Decision::PickOptions{purpose:Purpose::CastMode,..}) {
        if let Some(choice) = confluence211::bot(g) { return choice; }
    }
    // Optional repeats can continue even after the library is exhausted.
    if let Decision::PickOptions { source: Some(id), ref options, .. } = pending {
        if g.obj(id).card.name == "Ad Nauseam" && options.len() == 2 {
            return Action::yes(g.player(who).library.len() > 1
                && g.player(who).life > 10 && g.player(who).hand.len() < 6);
        }
    }
    if matches!(&pending, Decision::Allocate { purpose:Purpose::ManaCombination,.. }
        | Decision::PickOptions {purpose:Purpose::ManaColor,..}) {
        if let Some(choice)=ritual_mana(g,who){return choice;}
    }
    match pending {
        Decision::PickOptions { source:Some(id), purpose:Purpose::PayCost, options, .. }
            if options == [Opt::Yes, Opt::No] && paying_to_prepare(g, id)
                && g.prepared_copy_of(id).is_some() => Action::yes(false),
        Decision::PickOptions {source:Some(id),purpose:Purpose::Optional,..}
            if g.quests_enabled() && g.party_name(id).is_some() => Action::yes(true),
        Decision::PickOptions {source:Some(id),purpose:Purpose::Optional,ref options,..}
            if options==&[Opt::Yes,Opt::No] && matches!(g.obj(id).card.name.as_str(),"Chain of Acid"|"Chain of Smog"|"Barroom Brawl"|"Chain Stasis") =>
                Action::yes(false),
        Decision::PickOptions {source:Some(id),ref options,..}
            if options==&[Opt::Yes,Opt::No] && g.obj(id).card.name=="Kindle the Carnage" && g.player(who).hand.is_empty() =>
                Action::yes(false),
        Decision::PickOptions {source:Some(id),purpose:Purpose::PayCost,ref options,..}
            if options==&[Opt::Yes,Opt::No] && matches!(g.obj(id).card.name.as_str(),"Balduvian Trading Post"|"Heart of Yavimaya"|"Soldevi Excavations"|"Kjeldoran Outpost") =>
                Action::yes(true),
        Decision::PickOptions { purpose: Purpose::CommandZone, options, .. } => {
            let pick = options.iter().position(|o| matches!(o, Opt::Destination { zone: Zone::Hand, .. })).unwrap_or(0);
            Action::PickOptions { picks: vec![pick] }
        }
        Decision::PickNumber{source:Some(id),purpose:Purpose::PayCost,max,..}
            if g.obj(id).card.name=="Flameblast Dragon" || mana_printing(g,id).is_some_and(|p|p.script.contains("SubCounter<X/STORAGE>"))=>Action::PickNumber{n:max},
        Decision::PickNumber{purpose:Purpose::Assist,..}=>Action::PickNumber{n:0},
        Decision::PickNumber {
            source: Some(id),
            min,
            max,
            ..
        } if g.obj(id).card.name == "Wrath of the Skies" => Action::PickNumber {
            n: energy_choice(g, who, min, max).1,
        },
        Decision::PickCards {
            purpose: Purpose::Dig,
            mut options,
            max,
            ..
        } => {
            let is_land = |id| g.obj(id).def.types.has(mtg_engine::card::CardType::Land);
            let lands = g
                .player(who)
                .hand
                .iter()
                .chain(&g.battlefield)
                .filter(|&&id| g.obj(id).controller == who && is_land(id))
                .count();
            options.sort_by_key(|&id| is_land(id) != (lands < 3));
            options.truncate(max);
            Action::PickCards { cards: options }
        }
        Decision::Arrange { purpose: Purpose::Rearrange, cards, piles, .. }
            if piles == [Pile::LibraryTop, Pile::LibraryBottom] => {
                let (keep, bottom) = cards.into_iter().partition(|&id| {
                    g.obj(id).def.types.has(mtg_engine::card::CardType::Land) != (g.obj(id).owner == who)
                });
                Action::Arrange { piles: vec![keep,bottom] }
            }
        Decision::Arrange {
            purpose: Purpose::LibraryOrder | Purpose::Rearrange,
            cards,
            ..
        } => Action::Arrange { piles: vec![cards] },
        Decision::Arrange {
            purpose: purpose @ (Purpose::Scry | Purpose::Surveil | Purpose::Explore),
            cards,
            ..
        } => {
            // Look only at the revealed cards and our own mana supply.
            let land = |id| g.obj(id).def.types.has(mtg_engine::card::CardType::Land);
            let mut lands = g
                .player(who)
                .hand
                .iter()
                .chain(g.battlefield.iter())
                .filter(|&&id| g.obj(id).controller == who && land(id))
                .count();
            let mut top = Vec::new();
            let mut away = Vec::new();
            for id in cards {
                if land(id)
                    && lands >= 5
                    && (purpose == Purpose::Scry || g.player(who).library.len() > away.len() + 2)
                {
                    away.push(id);
                } else {
                    if land(id) {
                        lands += 1;
                    }
                    top.push(id);
                }
            }
            crate::arrange::answer(purpose, [top, away])
        }
        Decision::PickCards {
            purpose: Purpose::LegendKeep,
            options,
            ..
        } => {
            let keep = options
                .into_iter()
                .max_by_key(|&id| {
                    (loyalty(g, id), std::cmp::Reverse(g.obj(id).controlled_since))
                })
                .expect("legend choices");
            Action::PickCards { cards: vec![keep] }
        }
        Decision::PickTargets { purpose:Purpose::NewTargets, options, min, max, .. }
            if min == max && min > 1 => Action::PickTargets { targets:options.into_iter().take(min).collect() },
        Decision::PickTargets {
            purpose: Purpose::NewTargets,
            options,
            min: 1,
            max: 1,
            ..
        } => {
            let best = options
                .into_iter()
                .max_by_key(|&t| {
                    let Target::Object(id) = t else { return 0 };
                    let Some(i) = g.stack_index_of(id) else {
                        return 0;
                    };
                    if g.stack[i].controller == who {
                        return 0;
                    }
                    if g.stack.iter().any(|s| {
                        s.controller == who && s.targets.iter().flatten().any(|&target| target == t)
                    }) {
                        1
                    } else {
                        2
                    }
                })
                .expect("copy must have a target");
            Action::PickTargets {
                targets: vec![best],
            }
        }
        Decision::PickTargets {source:Some(id),purpose:Purpose::TriggerTargets,options,min:0,max,..}
            if matches!(g.obj(id).card.name.as_str(),"Intrusive Packbeast"|"High-Speed Hoverbike") => Action::PickTargets {
                targets: options.into_iter().filter(|t| matches!(t,Target::Object(x)
                    if g.obj(*x).controller!=who && !g.obj(*x).tapped)).take(max).collect()
            },
        Decision::PickTargets {source:Some(id),purpose:Purpose::TriggerTargets,options,max,..}
            if matches!(g.obj(id).card.name.as_str(),"Relief Captain"|"Saddleback Lagac"|"Wurmskin Forger")=>{
                let targets=options.iter().copied().filter(|t|matches!(t,Target::Object(x) if g.obj(*x).controller==who)).take(max).collect::<Vec<_>>();
                if targets.is_empty() && g.obj(id).card.name=="Wurmskin Forger"{
                    Action::PickTargets{targets:options.into_iter().take(1).collect()}
                }else{Action::PickTargets{targets}}
            },
        Decision::PickTargets {source:Some(id),purpose:Purpose::TriggerTargets,options,min:0,max,..}
            if g.obj(id).card.name.starts_with("Jaheira,") => Action::PickTargets {
                targets:options.into_iter().filter(|t|matches!(t,Target::Object(x) if (g.obj(*x).controller==who)==g.placing.as_ref().is_some_and(|p|!p.targets.is_empty()))).take(max).collect()
            },
        Decision::PickOptions {purpose:Purpose::ChooseColor,source:Some(id),options,..}
            if g.obj(id).card.name == "Prismatic Strands" => {
            let choice = options.iter().enumerate().max_by_key(|(_, option)| {
                let Opt::Color(color) = option else { return 0; };
                g.combat.iter().flat_map(|battle| &battle.attackers)
                    .filter(|(id, target)| *target == Target::Player(who)
                        && g.characteristics(*id).colors.contains(color))
                    .map(|(id,_)| g.card_view(*id).power.unwrap_or(0).max(0)).sum::<i32>()
            }).map_or(0, |(i,_)| i);
            Action::PickOptions {picks:vec![choice]}
        }
        Decision::PickOptions {purpose:Purpose::ChooseColor|Purpose::ProtectionColor,source:Some(id),..}
            if g.obj(id).card.layout==mtg_engine::card::Layout::Specialize || matches!(g.obj(id).card.name.as_str(),"Sejiri Shelter"|"Stave Off"|"Brave the Elements") => Action::PickOptions{picks:vec![0]},
        Decision::PickTargets {
            source: Some(src),
            purpose: Purpose::TriggerTargets,
            options,
            min: 1,
            max: 1,
            ..
        } => {
            let script = if g.obj(src).token {
                g.obj(src).card.source.as_deref().unwrap_or_default()
            } else if g.party_name(src).is_some() || matches!(g.obj(src).card.name.as_str(),HERO_EMBLEM|BEAST_EMBLEM|OKO_EMBLEM) {
                ""
            } else {
                printing(&g.obj(src).card.name).script
            };
            let target = options
                .into_iter()
                .max_by_key(|&t| trigger_target_score(g, who, script, t))
                .expect("mandatory triggered target");
            Action::PickTargets {
                targets: vec![target],
            }
        }
        Decision::PickCards {
            purpose: Purpose::ChooseCard,
            source: Some(id),
            min: 0,
            max,
            options,
            ..
        } if g.obj(id).card.name == HERO => Action::PickCards {
            cards: options
                .into_iter()
                .filter(|&c| g.obj(c).controller == who)
                .take(max)
                .collect(),
        },
        Decision::PickCards {
            purpose: Purpose::Search,
            source: Some(src),
            options,
            ..
        } if bounce_source(g, src) => {
            let land = options
                .into_iter()
                .min_by_key(|&id| (id == src, bounce_source(g, id), !g.obj(id).tapped, id.0));
            Action::PickCards {
                cards: land.into_iter().collect(),
            }
        }
        Decision::PickCards {purpose:Purpose::Search,source:Some(src),options,max,..}
            if g.obj(src).card.name=="Sutured Ghoul" =>
                Action::PickCards{cards:options.into_iter().take(max).collect()},
        Decision::PickCards {purpose:Purpose::Search,source:Some(src),options,..}
            if g.obj(src).card.name=="Valakut Awakening" =>
                Action::PickCards{cards:options.into_iter().filter(|&id|g.obj(id).def.types.has(mtg_engine::card::CardType::Land)).collect()},
        Decision::PickCards {
            purpose: Purpose::Search,
            mut options,
            max,
            source,
            ..
        } => {
            // Primadox returns a creature from the battlefield. Tokens have no
            // printing and disappear on return. Prefer a cheap nontoken instead.
            if source.is_some_and(|id|g.obj(id).card.name=="Roaring Primadox") {
                options.sort_unstable_by_key(|&id| {
                    let obj=g.obj(id);
                    (obj.token, obj.card.name=="Roaring Primadox", g.card_view(id).power.unwrap_or(0), id.0)
                });
                options.truncate(max);
                return Action::PickCards{cards:options};
            }
            // Prefer lands that can produce mana immediately, then multi-colour sources.
            options.sort_unstable_by_key(|&id| {
                let obj = g.obj(id);
                let types = &obj.def.types;
                (
                    !obj.token && try_printing(&obj.card.name)
                        .is_some_and(|p| p.script.contains("ReplaceWith$ ETBTapped")),
                    std::cmp::Reverse(types.subtypes.len()),
                    id.0,
                )
            });
            options.truncate(max);
            Action::PickCards { cards: options }
        }
        Decision::PickOptions {
            purpose,
            options,
            source: Some(id),
            ..
        } if options == [Opt::Yes, Opt::No]
            && (purpose == Purpose::Optional && optional_trigger(g, id).is_some()
                || purpose == Purpose::PayCost && !g.obj(id).token && printing(&g.obj(id).card.name).chain.is_some_and(|c|matches!(c.target,"OptionalLoot"|"Raider"))
                || purpose == Purpose::PayCost && !g.obj(id).token &&
                    token_payment(g,id).is_some()
                || purpose == Purpose::PayCost && g.obj(id).card.name=="Tenacious Dead"
                || purpose == Purpose::PayCost && maintenance(g,id).is_some()
                || purpose == Purpose::PayCost && !g.obj(id).token
                    && printing(&g.obj(id).card.name)
                        .script
                        .contains("A:SP$ Counter ")) =>
        {
            if purpose == Purpose::PayCost && matches!((resolving_ward(g,id),g.player(who).life),
                (Some(WardPrice::TwoLife),..=2) | (Some(WardPrice::ThreeLife),..=3)) {
                return Action::PickOptions { picks: vec![1] };
            }
            if purpose == Purpose::PayCost && !g.obj(id).token {
                if g.player(who).life <= 1 && printing(&g.obj(id).card.name).chain.is_some_and(|c| c.event=="token_event" && c.target=="bandit") {
                    return Action::PickOptions { picks: vec![1] };
                }
                if printing(&g.obj(id).card.name).chain.is_some_and(|c| c.event=="upkeep_cost" && c.cost=="支付1点生命") {
                    let age=g.obj(id).counters.get(&mtg_engine::card::CounterKind::Named("AGE".into())).copied().unwrap_or(1);
                    if g.player(who).life<=age{return Action::PickOptions { picks: vec![1] };}
                }
                if let Some(cost) = printing(&g.obj(id).card.name).chain
                    .filter(|c| c.target=="Ward")
                    .and_then(|c| c.cost.strip_prefix("PayLife<"))
                    .and_then(|s| s.strip_suffix('>')?.parse::<i32>().ok()) {
                    if g.player(who).life <= cost {
                        return Action::PickOptions { picks: vec![1] };
                    }
                }
            }
            Action::PickOptions { picks: vec![0] }
        }
        Decision::PickOptions {
            purpose: Purpose::PayCost,
            options,
            source: Some(id),
            ..
        } if options == [Opt::Yes, Opt::No] && land_entry_cost(g, id).is_some() => {
            let reveal = printing(&g.obj(id).card.name)
                .script
                .contains("UnlessCost$ Reveal<1/");
            Action::PickOptions {
                picks: vec![usize::from(!reveal)],
            }
        }
        Decision::PickCards {
            purpose: Purpose::CostReveal,
            options,
            min: 1,
            max: 1,
            ..
        } => Action::PickCards {
            cards: vec![options[0]],
        },
        Decision::NameCard { source, filter, .. } => {
            // Choose a visible opposing source whose nonmana ability the Needle can stop.
            for id in &g.battlefield {
                let object = g.obj(*id);
                let visible = g.card_view(*id);
                let name = &visible.name;
                if visible.controller != who
                    && !visible.face_down
                    && !object.def.activated.is_empty()
                    && g.name_fits(filter.as_ref(), name, source.map(|s| (s, who)))
                {
                    return Action::NameCard { name: name.clone() };
                }
            }
            default_answer(g).expect("bot has a naming decision").1
        }
        Decision::Priority { .. } => {
            let mut actions = g.legal_actions(who);
            include_threatened_token(g, who, &mut actions);
            // A room guide is not a printed permanent. Keep it out of printed-card
            // scoring even on turns when activating it would have no effect.
            if g.clans_enabled(){
                let mut play=None;
                actions.retain(|a|{
                    if let Action::Activate{source,index,choices}=a {
                        if g.clan_board(*source) {
                            if *index==4 || *index==3 && g.clan_side(who)!=Some(3) &&
                              choices.targets.iter().flatten().all(|t|matches!(t,Target::Object(id) if g.obj(*id).controller==who)){
                                play=Some(a.clone());
                            }
                            return false;
                        }
                    }
                    true
                });
                if let Some(a)=play{return a;}
            }
            if g.frontier_enabled() {
                let mut board=Vec::new();
                actions.retain(|a|{
                    if let Action::Activate{source,index,choices}=a {
                        if g.frontier_board(*source) {
                            if (*index<4 && g.bounty(*index)>0 && (*index!=3 || g.battlefield.iter().any(|&c|g.obj(c).controller==who && g.is_creature(c)))) ||
                                (*index==5 && choices.x>0 && choices.x<=g.wanted(who) as u32) {
                                let score=if *index==5 {choices.x} else {g.bounty(*index) as u32};
                                board.push((score,a.clone()));
                            }
                            return false;
                        }
                    }
                    true
                });
                if let Some((_,a))=board.into_iter().max_by_key(|e|e.0){return a;}
            }
            let recruit = if g.quests_enabled() {
                let is_guide = |a: &Action| matches!(a, Action::Activate { source, .. }
                    if g.party_name(*source).is_some());
                let action = actions.iter().find(|a| is_guide(a)).cloned();
                actions.retain(|a| !is_guide(a));
                action.filter(|_| !g.battlefield.iter().any(|&c| g.obj(c).controller==who &&
                    g.obj(c).token && g.chars(c).types.has_subtype("Hero")))
            } else { None };
            if let Some(action)=modes_live::bot_priority(g,who,&mut actions) { return action; }
            terra_ai::expand(g, who, &mut actions);
            prepare_bridge::append(g,who,&mut actions);
            for &id in &g.player(who).hand {
                if matches!(g.obj(id).card.name.as_str(), "Warlord's Elite"|"Guardian of the Great Door")
                    && !actions.iter().any(|a|matches!(a,Action::Cast{card,..} if *card==id)) {
                    if let Some(a)=g.legal_actions_of_card(who,id).into_iter().find(|a|matches!(a,Action::Cast{..}) && g.check_action(who,a).is_ok()) { actions.push(a); }
                }
            }
            // In a duel the opponent can always decline assist. Asking again would
            // return the bot to exactly the same priority window with the same hand.
            // Keep ordinary casts and the human player's assist menu intact.
            actions.retain(|a| !matches!(a, Action::Cast { card, choices } if choices.assist.is_some()
                || g.obj(*card).card.name == "One with Death"));
            actions.retain(|a| bot_can_cover_pact(g, who, a));
            // Count the union, since artifact creatures contribute once.
            if let Some(id)=g.player(who).hand.iter().copied().find(|&id|g.obj(id).card.name=="Spoils of Evil") {
                use mtg_engine::card::CardType;
                if let Some((_,action))=g.legal_actions_of_card(who,id).into_iter().filter_map(|a| {
                    let Target::Player(p)=single_target(&a)? else{return None};
                    let score=g.player(p).graveyard.iter().filter(|&&card|{
                        let c=g.characteristics(card);
                        c.is(CardType::Artifact)||c.is(CardType::Creature)
                    }).count();
                    (score>0 && g.check_action(who,&a).is_ok()).then_some((score,a))
                }).max_by_key(|pair|pair.0) {return action;}
            }
            // Spending zero on the Marauder leaves a 0/0. Choose the largest legal X.
            if let Some(id) = g.player(who).hand.iter().copied().find(|&id|g.obj(id).card.name=="Phyrexian Marauder") {
                if let Some(Action::Cast{choices,..})=actions.iter().find(|a|matches!(a,Action::Cast{card,..}if *card==id)){
                    let mut best=choices.clone();
                    for x in 1..=999 {
                        let mut next=best.clone();
                        next.x=x;
                        if g.check_action(who,&Action::Cast{card:id,choices:next.clone()}).is_err(){break}
                        best=next;
                    }
                    if best.x>0 {return Action::Cast{card:id,choices:best};}
                    actions.retain(|a|!matches!(a,Action::Cast{card,..} if *card==id));
                }
            }
            if let Some(card) = defeated_siege(g) {
                return siege_cast(g, who, card).unwrap_or(Action::Pass);
            }
            if let Some(w)=g.cast_window() {
                let p=printing(&g.obj(w.card).card.name);
                if p.name=="Ancestral Vision" && stride_hand::suspend(p) {
                    // On seats 3 and 4, 1 - seat underflows. Only consider
                    // live, legal targets when drawing three would deck us.
                    let safe = g.player(who).library.len() >= 3;
                    let rivals = g.opponents(who);
                    return g.legal_actions_of_card(who,w.card).into_iter().filter(|a| {
                        matches!(a,Action::Cast{..}) && matches!(single_target(a),
                            Some(Target::Player(p)) if (safe && p == who) || rivals.contains(&p))
                    }).min_by_key(|a| match single_target(a) {
                        Some(Target::Player(p)) => (p != who, g.player(p).library.len()),
                        _ => unreachable!(),
                    }).unwrap_or(Action::Pass);
                }
                if p.name=="Thunderous Wrath" || p.chain.is_some_and(|c| c.target=="cast191")
                    && p.script.contains("A:SP$ DealDamage ")
                    && (stride_hand::suspend(p) || stride_hand::madness_cost(p).is_some()) {
                    // A cast from exile can still require a target. Decline if
                    // the only legal targets would take our own damage.
                    return actions.into_iter()
                        .filter(|a| matches!(a,Action::Cast{card,..} if *card==w.card))
                        .filter_map(|a| Some((damage_score(g,who,&a,single_target(&a)?),a)))
                        .filter(|(score,_)| *score>0)
                        .max_by_key(|(score,_)| *score)
                        .map_or(Action::Pass, |(_,a)|a);
                }
                if matches!(p.name,"Banishing Stroke"|"Reforge the Soul"|"Temporal Mastery") && g.obj(w.card).zone==Zone::Hand {
                    return actions.into_iter().find(|a|matches!(a,Action::Cast{card,choices} if *card==w.card
                        && choices.alt.is_some() && choices.targets.iter().flatten().all(|t|matches!(t,Target::Object(id) if g.obj(*id).controller!=who)))).unwrap_or(Action::Pass);
                }
                if g.ixalan_offer(w.card) || g.ixalan_returns(w.card) || g.temur_window(w.card) || g.clan_returns(w.card) || w.decline_to==Some(Zone::Library) || p.script.contains("\nK:Rebound\n") || stride_hand::suspend(p) || stride_hand::madness_cost(p).is_some() || p.chain.is_some_and(|c|c.target=="MiracleSquad") {
                    return actions.into_iter().find(|a| matches!(a,Action::Cast{card,..} if *card==w.card)).unwrap_or(Action::Pass);
                }
            }
            // An automatically chosen payment can include damage as well as life costs.
            // Only simulate if the untapped sources could put this player in danger.
            let risk = mana_at_risk(g, who);
            let survives = |a: &Action| {
                let life = match a { Action::Cast { choices,.. } | Action::Activate {choices,..} => 2 * choices.phyrexian_life as i32, _ => 0 };
                if (risk == 0 && life == 0) || g.player(who).life > risk + life + 2 {
                    return true;
                }
                let mut trial = g.clone();
                crate::payment::submit(&mut trial,who,a.clone()).is_ok() && trial.player(who).life > 0
            };
            // A no-cost card has no regular cast to score. Suspend is a
            // hand action; Evermind can only add a draw to an Arcane spell.
            if let Some(a)=actions.iter().find(|a| matches!(a,Action::Activate{source,..}
                if g.obj(*source).zone==Zone::Hand
                && suspend_only(&g.obj(*source).card.name)
                && survives(a))) {
                return a.clone();
            }
            if !g.player(who).library.is_empty() {
                if let Some(&draw)=g.player(who).hand.iter().find(|&&id|g.obj(id).card.name=="Evermind") {
                    for a in &actions {
                        if matches!(a,Action::Cast{card,..} if g.obj(*card).card.name=="Desperate Ritual")
                            && splice_pool(g,who,a).contains(&draw) {
                            let cast=splice_action(a,&[draw],&[]);
                            if survives(&cast) {return cast;}
                        }
                    }
                }
            }
            bot_land(g, who, &actions)
                .or_else(|| recruit.as_ref().filter(|a| survives(a)))
                .or_else(|| actions.iter().find(|a| matches!(a,Action::Activate{source,..}
                    if g.obj(*source).card.name=="Proclamation of Rebirth" && g.obj(*source).zone==Zone::Hand && survives(a))))
                .or_else(|| actions.iter().find(|action| {
                    let Action::Activate { source, .. } = action else { return false };
                    if g.obj(*source).zone != Zone::Graveyard || !survives(action) { return false; }
                    let script = printing(&g.obj(*source).card.name).script;
                    if script.contains("K:Unearth:") || script.contains("K:Embalm:") || script.contains("K:Eternalize:") {
                        return g.step == mtg_engine::Step::Main1;
                    }
                    script.contains("K:Scavenge:") && matches!(single_target(action),
                        Some(Target::Object(id)) if g.obj(id).controller == who)
                }))
                .or_else(|| {
                    actions.iter().find(|a| {
                        let Action::Activate { source, .. } = a else {
                            return false;
                        };
                        if g.obj(*source).token {return false;}
                        let p = printing(&g.obj(*source).card.name);
                        g.obj(*source).zone == Zone::Battlefield
                            && (!p.script.contains("PayLife<1>") || g.player(who).life > 1)
                            && can_find_land(g, who, p.script)
                    })
                })
                .or_else(|| actions.iter().filter_map(|a|{
                    let score=i32::from(vacuum_score(g,who,a)).max(walker_score(g,who,a));
                    (score>0&&survives(a)).then_some((score,a))
                }).max_by_key(|v|v.0).map(|(_,a)|a))
                .or_else(|| {
                    actions
                        .iter()
                        .filter_map(|a| {
                            if let Action::Cast {card,choices}=a {
                                if choices.alt.is_some() && ((g.player(who).life <= 1 && printing(&g.obj(*card).card.name).script.contains("PayLife<1>"))
                                  || g.obj(*card).card.name!="Clutch of Currents" && actions.iter().any(|normal| matches!(normal,Action::Cast{card:id,choices:c} if id==card && c.alt.is_none()))) {
                                    return None;
                                }
                            }
                            let score = if ritual(g, a) {
                                terra_ai::score(g, who, a).unwrap_or_else(|| ritual_score(g, who, a, &actions))
                            } else { spell_score(g, who, a) };
                            (score > 0 && survives(a)).then_some((score, a))
                        })
                        .max_by_key(|(score, a)| (*score,std::cmp::Reverse(match a {Action::Cast{choices,..}=>choices.x+choices.times+choices.phyrexian_life,_=>0})))
                        .map(|(_, a)| a)
                })
                .or_else(|| {
                    if !g.stack.is_empty() || g.active!=who || !matches!(g.step,mtg_engine::Step::Main1|mtg_engine::Step::Main2){return None;}
                    actions.iter().filter_map(|a|{
                        let Action::Activate{source,choices,..}=a else{return None};
                        if g.obj(*source).token{return None;}
                        let profile=printing(&g.obj(*source).card.name).chain?;
                        if profile.event!="token_event" || !profile.target.starts_with("spend_"){return None;}
                        let cheap=|id| g.is_creature(id) && g.card_view(id).power.unwrap_or(0)<=1
                            && g.card_view(id).toughness.unwrap_or(0)<=2;
                        let spare=|id| g.player(who).hand.contains(&id)
                            && g.obj(id).def.types.has_supertype(mtg_engine::card::Supertype::Basic)
                            && g.battlefield.iter().filter(|&&c|g.obj(c).controller==who
                                && g.obj(c).card.types.has(mtg_engine::card::CardType::Land)).count()>=5;
                        let score=match profile.target{
                            "spend_lackey"|"spend_throne"|"spend_zola"=>1,
                            "spend_basket" if choices.x>=2=>choices.x,
                            "spend_weft"=>choices.x,
                            "spend_evangel" if choices.x>0 && choices.sacrifice.len()==choices.x as usize
                                && choices.sacrifice.iter().all(|&id|cheap(id))=>choices.x,
                            "spend_spark" if g.step==mtg_engine::Step::Main1 && choices.discard.iter().any(|&id|spare(id))=>1,
                            "spend_altar" if g.player(who).life>4 && choices.discard.iter().any(|&id|spare(id))
                                && choices.sacrifice.iter().any(|&id|cheap(id))=>2,
                            "spend_counters"=>{
                                let mut branch=g.clone();
                                branch.submit(who,a.clone()).ok()?;
                                for _ in 0..branch.players.len(){
                                    let Decision::Priority{player}=branch.pending() else{return None};
                                    branch.submit(player,Action::Pass).ok()?;
                                }
                                u32::from(branch.battlefield.len()>g.battlefield.len())
                            }
                            _=>return None,
                        };
                        (score>0 && survives(a)).then_some((score,a))
                    }).max_by_key(|(score,_)|*score).map(|(_,a)|a)
                })
                .or_else(|| {
                    actions.iter().find(|a| {
                        let Action::Activate { source, index, .. } = a else {
                            return false;
                        };
                        if g.obj(*source).zone == Zone::Hand {
                            let p = printing(&g.obj(*source).card.name);
                            if p.chain.is_some_and(|c|c.target=="Suspend") {
                                return survives(a) && !actions.iter().any(|other|matches!(other,Action::Cast{card,..} if card==source));
                            }
                            return cycling::available(p.script) && survives(a)
                                && g.player(who).library.len() > 1
                                && (!p.script.contains("PayLife<2>") || g.player(who).life > 2)
                                && (cycling::filter(p.script).is_none()
                                    || can_find_land(g, who, cycling::option(p.script, *index as usize)));
                        }
                        if g.obj(*source).token {
                            return g.stack.is_empty() && survives(a) && match g.obj(*source).card.name.as_str() {
                                "Clue Token" => g.player(who).library.len()>1,
                                "Food Token" => true,
                                "Mercenary Token" => g.step==mtg_engine::Step::Main1
                                    && matches!(single_target(a),Some(Target::Object(target))
                                        if target!=*source && g.obj(target).controller==who
                                        && !g.obj(target).tapped
                                        && g.can_attack(target,Target::Player(modes_live::rival(g,who)))),
                                "Goldmeadow Harrier" => g.step==mtg_engine::Step::BeginCombat
                                    && matches!(single_target(a),Some(Target::Object(target))
                                        if g.obj(target).controller!=who && !g.obj(target).tapped),
                                "Dragon Token" => g.step==mtg_engine::Step::DeclareBlockers
                                    && g.combat.as_ref().is_some_and(|c|
                                        c.attackers.iter().any(|(id,_)|id==source)
                                        || c.blocks.iter().any(|(id,_)|id==source)),
                                "Map Token" | "Mutagen Token" => matches!(single_target(a),
                                    Some(Target::Object(target)) if g.obj(target).controller == who)
                                    && (g.obj(*source).card.name != "Map Token" || g.player(who).library.len()>1),
                                "Lander Token" => g.player(who).library.iter().any(|&id| {
                                    let ty = &g.obj(id).def.types;
                                    ty.has(mtg_engine::card::CardType::Land)
                                        && ty.has_supertype(mtg_engine::card::Supertype::Basic)
                                }),
                                _ => false
                            };
                        }
                        if g.pizza_card(*source){
                            return if single_target(a).is_some(){g.step==mtg_engine::Step::Main1 && g.obj(*source).attached_to.is_none() && survives(a)}
                                else {g.player(who).life<=4 && survives(a)};
                        }
                        let profile = printing(&g.obj(*source).card.name);
                        if profile.chain.is_some_and(|c|matches!(c.target,"static191"|"trigger193"|"trigger194"|"trigger195"|"trigger196"|"trigger197"|"trigger198"|"trigger199"|"trigger200"|"trigger201"|"trigger202"|"arrival193"|"arrival194"|"arrival195"|"arrival196"|"arrival197"|"arrival198"|"static193"|"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202")) && profile.script.contains("\nK:Equip:") {
                            // Don't repeatedly move Equipment between legal hosts.
                            return g.step==mtg_engine::Step::Main1 && g.obj(*source).attached_to.is_none()
                                && matches!(single_target(a),Some(Target::Object(t)) if g.obj(t).controller==who)
                                && survives(a);
                        }
                        if profile.chain.is_some_and(|c|c.target=="Outlast" ||
                            (matches!(c.target,"static191"|"static193"|"static194"|"static195"|"static196"|"static197"|"static198"|"static199"|"static200"|"static201"|"static202"|"arrival193"|"arrival194"|"arrival195"|"arrival196"|"arrival197"|"arrival198") && profile.script.contains("\nK:Outlast:"))) {
                            return g.step==mtg_engine::Step::Main2 && survives(a);
                        }
                        if let Some((_,n))=printing(&g.obj(*source).card.name).draw_activation {
                            return g.stack.is_empty() && g.player(who).library.len()>n
                                && g.battlefield.iter().filter(|&&id|g.obj(id).controller==who && !g.mana_abilities_of(id).is_empty()).count()>=4
                                && survives(a);
                        }
                        g.obj(*source).card.name == "Merfolk Looter"
                            && g.player(who).library.len() > 1
                    })
                })
                .cloned()
                .or_else(|| {
                    // Spend Blood only on a spare basic after normal plays.
                    if !g.stack.is_empty() || g.active != who || g.step != mtg_engine::Step::Main2
                        || g.player(who).library.len() < 2 {
                        return None;
                    }
                    let mut blood = actions.iter().find(|a| matches!(a, Action::Activate {source,..}
                        if g.obj(*source).token && g.obj(*source).card.name=="Blood Token"))?.clone();
                    if g.battlefield.iter().filter(|&&id|g.obj(id).controller==who
                        && g.obj(id).card.types.has(mtg_engine::card::CardType::Land)).count() < 5 {
                        return None;
                    }
                    let &land = g.player(who).hand.iter().find(|&&id|
                        g.obj(id).def.types.has_supertype(mtg_engine::card::Supertype::Basic)
                        && g.obj(id).def.types.has(mtg_engine::card::CardType::Land))?;
                    if let Action::Activate {choices,..} = &mut blood {
                        choices.discard.clear();
                        choices.cost_picks = vec![vec![land]];
                    }
                    (g.check_action(who,&blood).is_ok() && survives(&blood)).then_some(blood)
                })
                .unwrap_or(Action::Pass)
        }
        Decision::DeclareAttackers {
            candidates,
            defenders,
            ..
        } => {
            let opponent = modes_live::rival(g,who);
            let mut walkers: Vec<_> = defenders
                .iter()
                .filter_map(|t| match t {
                    Target::Object(id) => Some((*id, loyalty(g, *id))),
                    _ => None,
                })
                .collect();
            walkers.sort_by_key(|w| w.1);
            let lethal = candidates
                .iter()
                .map(|&id| g.card_view(id).power.unwrap_or_default().max(0))
                .sum::<i32>()
                >= g.player(opponent).life;
            let wanted: Vec<_> = candidates
                .iter()
                .map(|&c| {
                    let mut to = Target::Player(opponent);
                    if !lethal {
                        if let Some((id, remaining)) = walkers
                            .iter_mut()
                            .find(|(id, n)| *n > 0 && g.can_attack(c, Target::Object(*id)))
                        {
                            to = Target::Object(*id);
                            *remaining -= g.card_view(c).power.unwrap_or_default().max(0);
                        }
                    }
                    (c, to)
                })
                .collect();
            Action::DeclareAttackers {
                attackers: g.legal_attack(&candidates, &defenders, &wanted),
            }
        }
        Decision::DeclareBlockers {
            candidates,
            attackers,
            ..
        } => {
            let mut blocks = vec![];
            let menace: Vec<_> = attackers
                .iter()
                .copied()
                .filter(|&a| has_menace(g, a))
                .collect();
            for &b in &candidates {
                if blocks.iter().any(|&(used, _)| used == b) {
                    continue;
                }
                for &a in &attackers {
                    if blocks.iter().any(|&(_, x)| x == a) || !g.can_block(b, a) {
                        continue;
                    }
                    if menace.contains(&a) {
                        let Some(&other) = candidates.iter().find(|&&other| {
                            other != b
                                && !blocks.iter().any(|&(used, _)| used == other)
                                && g.can_block(other, a)
                        }) else {
                            continue;
                        };
                        blocks.push((other, a));
                    }
                    blocks.push((b, a));
                    break;
                }
            }
            let wanted = Action::DeclareBlockers { blocks };
            if valid_block_team(g,who,&wanted,&candidates,&attackers) {
                wanted
            } else {
                // In particular, a creature that cannot block alone may be
                // the only untapped candidate. Never submit a partial team.
                Action::DeclareBlockers { blocks: required_team(g, who, &candidates, &attackers) }
            }
        }
        _ => default_answer(g).expect("bot has a pending decision").1,
    }
}
#[test]
fn wide_audit_controlled_surveil_uses_the_acting_library() {
    let mut db = catalog_db(&[]);
    let (decider, actor) = (PlayerId(0), PlayerId(1));
    for seats in [2, 4] {
        let mut players = vec![serde_json::json!({"library":["Island"]}); seats];
        players[1] = serde_json::json!({"hand":["Raucous Theater"], "library":["Forest","Plains"]});
        let setup = serde_json::from_value(serde_json::json!({
            "name":"Controlled surveil", "players":players,
            "start":{"turn":4,"active":1,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &setup).unwrap();
        g.seat.controlling = Some((actor, decider));
        let top = *g.player(actor).library.last().unwrap();
        let own = g.player(decider).library.clone();
        g.submit(decider, Action::PlayLand { card:g.player(actor).hand[0], back:false }).unwrap();
        for _ in 0..seats {
            let Decision::Priority { player } = g.pending() else { panic!("{:?}", g.pending()) };
            g.submit(player, Action::Pass).unwrap();
        }
        assert_eq!(g.pending().player(), Some(decider));
        assert_eq!(g.acting_player(decider), actor);
        let m = menu(&g, &Selection::default(), false).unwrap();
        assert_eq!(m.kind, "Surveil");
        assert_eq!(m.choices.len(), 2);
        for choice in m.choices {
            let Answer::Arrange(card, index) = choice.answer else { panic!() };
            assert_eq!(card, top);
            let mut branch = g.clone();
            let mut piles = [vec![], vec![]];
            piles[index].push(card);
            branch.submit(decider, crate::arrange::answer(Purpose::Surveil, piles)).unwrap();
            assert_eq!(branch.player(decider).library, own);
            assert_eq!(branch.player(actor).graveyard.len(), index);
            assert_eq!(branch.player(actor).library.contains(&top), index == 0);
        }
    }
}

#[test]
fn wide_audit_prepare_exile_payment_offers_both_branches() {
    let mut db = catalog_db(&[]);
    let (a, b) = (PlayerId(0), PlayerId(1));
    for seats in [2, 4] {
        let mut players = vec![serde_json::json!({"library":["Island"]}); seats];
        players[0] = serde_json::json!({"battlefield":["Emeritus of Ideation"],
            "graveyard":vec!["Swamp";9], "library":["Forest"]});
        let setup = serde_json::from_value(serde_json::json!({
            "name":"Prepare from attack", "players":players,
            "start":{"turn":4,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &setup).unwrap();
        let source = g.battlefield[0];
        for _ in 0..4 * seats {
            match g.pending() {
                Decision::Priority { player } => { g.submit(player, Action::Pass).unwrap(); }
                Decision::DeclareAttackers { .. } => {
                    g.submit(a, Action::DeclareAttackers { attackers:vec![(source,Target::Player(b))] }).unwrap();
                }
                _ => break,
            }
        }
        assert!(matches!(g.pending(), Decision::PickOptions { purpose:Purpose::PayCost, .. }));
        let m = menu(&g, &Selection::default(), false).unwrap();
        assert_eq!(m.kind, "InputConfirm", "{seats} seats {} {:?} {:?}",
            m.message, g.pay_question_cost(), g.resolving.as_ref().map(|r| (r.next, &r.item.ability)));
        assert!(m.message.contains("放逐 8 张牌") && m.message.contains("备法"), "{} {:?}",
            m.message, g.resolving.as_ref().map(|r| (r.next, &r.item.ability)));
        let mut ready = g.clone();
        std::sync::Arc::make_mut(&mut ready.objects[source.0 as usize]).ext.prepared = true;
        ready.prepare_sync();
        let keep = bot(&ready, a);
        assert!(matches!(&keep, Action::PickOptions { picks } if picks == &[1]));
        ready.submit(a, keep).unwrap();
        assert_eq!(ready.player(a).graveyard.len(), 9);
        assert!(ready.prepared_copy_of(source).is_some());
        let mut decline = g.clone();
        let Answer::Submit(no) = &m.choices.iter().find(|c| c.key == "no").unwrap().answer else { panic!() };
        decline.submit(a, no.clone()).unwrap();
        assert_eq!(decline.player(a).graveyard.len(), 9);
        assert!(decline.prepared_copy_of(source).is_none());
        let pay = bot(&g, a);
        assert!(matches!(&pay, Action::PickOptions { picks } if picks == &[0]));
        g.submit(a, pay).unwrap();
        let Decision::PickCards { purpose:Purpose::CostExile, options, min:8, max:8, .. } = g.pending()
            else { panic!("{:?}", g.pending()) };
        let mut sel = Selection { cards:options[1..8].to_vec(), ..Default::default() };
        assert!(!menu(&g, &sel, false).unwrap().choices.iter().any(|c| c.key == "ok"));
        sel.cards.push(options[8]);
        let Answer::Submit(action) = menu(&g, &sel, false).unwrap().choices.into_iter()
            .find(|c| c.key == "ok").unwrap().answer else { panic!() };
        g.submit(a, action).unwrap();
        assert_eq!(g.player(a).graveyard, [options[0]]);
        assert!(g.prepared_copy_of(source).is_some());
    }
}

#[test]
fn entry_metadata_tracks_the_trigger_even_after_a_replacement() {
    for p in CARDS.iter().filter(|p| {
        p.target_text.is_empty()
            && p.self_trigger.is_empty()
            && p.token.is_none()
            && p.script
                .contains("T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield")
    }) {
        let (kind, n) = entry_effect(p.script).unwrap_or_else(|| panic!("{}", p.name));
        let oracle = p.face_script(false).split_once("Oracle:").unwrap().1;
        let words = [
            "zero", "a", "two", "three", "four", "five", "six", "seven", "eight", "nine",
        ];
        let text = match kind {
            "ReturnLand" => "return a land you control to its owner's hand.".into(),
            "GainLife" => format!("you gain {n} life."),
            "Mill" => format!("mill {} card", words[n]),
            "Draw" => format!("draw {} card", words[n]),
            "Scry" => format!("scry {n}."),
            "Surveil" => format!("surveil {n}."),
            _ => panic!("{}: {kind}", p.name),
        };
        assert!(oracle.contains(&text), "{}", p.name);
    }
}

#[test]
fn convoke_preview_uses_only_one_dual_after_a_manual_tap() {
    let mut db = catalog_db(&[]);
    let a = PlayerId(0);
    let state=serde_json::from_value(serde_json::json!({"name":"convoke","players":[
        {"battlefield":["Ornithopter","Azorius Chancery","Azorius Chancery"],"hand":["Halo Hopper"],"library":["Forest"]},
        {"library":["Island"]}],"start":{"turn":4,"active":0,"phase":"main1"}})).unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &state).unwrap();
    let sel = Selection {
        payment: Some(Action::cast(g.player(a).hand[0], vec![])),
        cards: vec![g.battlefield[0]],
        ..Default::default()
    };
    let prompt = menu(&g, &sel, false).unwrap();
    let dual = object_name(&g, g.battlefield[1]);
    assert_eq!(prompt.message.split_once("自动支付：").unwrap().1, dual);
    assert!(g.battlefield.iter().all(|&id| !g.obj(id).tapped));
    let Answer::Submit(action) = prompt
        .choices
        .into_iter()
        .find(|c| c.key == "ok")
        .unwrap()
        .answer
    else {
        panic!()
    };
    crate::payment::submit(&mut g, a, action).unwrap();
    assert!(g.obj(g.battlefield[0]).tapped);
    assert_eq!(
        g.battlefield.iter().filter(|&&id| g.obj(id).tapped).count(),
        2
    );
}

#[test]
fn spend_token_picker_uses_full_pool_and_ai_avoids_empty_activations() {
    let mut db=catalog_db(&[]);
    let a=PlayerId(0);
    for name in ["Emrakul's Evangel","Corpseweft","Snake Basket","Bloodsoaked Altar","Sparkspitter",
        "La Forge, Thoughtful as Ever","Throne of Empires","Arnim Zola, Bio-Fanatic","Expendable Lackey"]{
        let mut field=vec!["Mountain";8];
        field.extend(["Island","Swamp"]);
        field.extend(vec!["Memnite";8]);
        let mut yard=vec!["Memnite";8];
        if name=="Expendable Lackey"{yard.push(name)}else{field.push(name)}
        let hand=if matches!(name,"Bloodsoaked Altar"|"Sparkspitter"){vec!["Mountain";2]}else{vec!["Mountain"]};
        let state=serde_json::from_value(serde_json::json!({"name":name,"players":[
           {"hand":hand,"battlefield":field,"graveyard":yard,"library":["Mountain","Mountain"]},
           {"battlefield":["Memnite"],"library":["Island","Island"]}],
           "start":{"turn":3,"active":0,"phase":"main1"}})).unwrap();
        let mut g=mtg_engine::scenario::build(&mut db,&state).unwrap();
        let act=bot(&g,a);
        assert!(matches!(act,Action::PlayLand{..}),"{name} {act:?}");
        g.submit(a,act).unwrap();
        let id=*g.battlefield.iter().chain(&g.player(a).graveyard).find(|&&c|g.obj(c).card.name==name).unwrap();
        if matches!(name,"Emrakul's Evangel"|"Corpseweft"|"Snake Basket"){
            let m=menu(&g,&Selection::default(),false).unwrap();
            let Answer::ChooseAmount(template)=m.choices.into_iter().find(|c|c.key==format!("card:{}",id.0+1)).unwrap().answer else{panic!("{name}")};
            let m=menu(&g,&Selection{variable:Some(template),..Default::default()},false).unwrap();
            let choice=m.choices.into_iter().find(|c|c.key=="choice:8").unwrap_or_else(||panic!("{name}"));
            let action=match choice.answer{
                Answer::Submit(a)=>a,
                Answer::Pay(payment)=>{
                    let (pool,n)=g.cost_pick_pool(a,&payment,0).unwrap();
                    assert_eq!((pool.len(),n),(8,8));
                    let m=menu(&g,&Selection{payment:Some(payment),cards:pool,..Default::default()},false).unwrap();
                    let Answer::Submit(confirmed)=m.choices.into_iter().find(|c|c.key=="ok").unwrap().answer else{panic!("{name}")};
                    confirmed
                }
                _=>panic!("{name}"),
            };
            g.clone().submit(a,action).unwrap();
        }
        let act=bot(&g,a);
        if name=="La Forge, Thoughtful as Ever"{
            assert!(matches!(act,Action::Pass),"{name} {act:?}");
        }else{
            assert!(matches!(&act,Action::Activate{source,choices,..} if *source==id &&
                (!matches!(name,"Emrakul's Evangel"|"Snake Basket"|"Corpseweft") || choices.x>0)),"{name} {act:?}");
            g.submit(a,act).unwrap();
        }
    }
}

#[test]
fn bot_uses_mercenary_on_another_friendly_attacker() {
    let mut db = catalog_db(&[]);
    let a = PlayerId(0);
    let state = serde_json::from_value(serde_json::json!({
        "name":"mercenary", "players":[
            {"hand":["Prickly Pair"], "battlefield":["Mountain","Mountain","Mountain"],
             "library":["Mountain","Mountain","Mountain"]},
            {"battlefield":["Memnite"],"library":["Island","Island","Island"]}],
        "start":{"turn":3,"active":0,"phase":"main1"}
    })).unwrap();
    let mut g = mtg_engine::scenario::build(&mut db,&state).unwrap();
    g.submit(a,Action::cast(g.player(a).hand[0],vec![])).unwrap();
    for _ in 0..4 {
        let seat = g.pending().player().unwrap();
        g.submit(seat,Action::Pass).unwrap();
    }
    assert!(matches!(bot(&g,a),Action::Pass));
    for _ in 0..64 {
        if g.active == a && g.step == mtg_engine::Step::Main1 && !g.player(a).hand.is_empty() {break;}
        let (seat, act) = mtg_engine::scenario::default_answer(&g).unwrap();
        g.submit(seat,act).unwrap();
    }
    let land = bot(&g,a);
    assert!(matches!(land,Action::PlayLand{..}));
    g.submit(a,land).unwrap();
    let act = bot(&g,a);
    assert!(matches!(single_target(&act),Some(Target::Object(id))
        if g.obj(id).card.name=="Prickly Pair"),"{act:?}");
    g.submit(a,act).unwrap();
}

#[test]
fn bot_uses_resource_tokens_with_legal_targets_and_spare_lands() {
    let mut db = catalog_db(&[]);
    let a = PlayerId(0);
    for (name, token) in [
        ("Slithering Cryptid", "Mutagen Token"),
        ("Cartographer's Companion", "Map Token"),
        ("Galactic Wayfarer", "Lander Token"),
        ("Blood Servitor", "Blood Token"),
    ] {
        let state = serde_json::from_value(serde_json::json!({
            "name":name, "players":[
                {"hand":[name,"Island","Swamp"],"battlefield":vec!["Forest";6],
                 "library":["Mountain","Forest","Swamp"]},
                {"battlefield":["Memnite"],"library":["Island"]}],
            "start":{"turn":3,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db,&state).unwrap();
        g.submit(a,Action::cast(g.player(a).hand[0],vec![])).unwrap();
        for _ in 0..4 {
            let seat = g.pending().player().unwrap();
            g.submit(seat,Action::Pass).unwrap();
        }
        let island = g.legal_actions(a).into_iter().find(|act|matches!(act,Action::PlayLand{..})).unwrap();
        g.submit(a,island).unwrap();
        if token == "Blood Token" {
            assert!(matches!(bot(&g,a),Action::Pass));
            for _ in 0..30 {
                if g.step == mtg_engine::Step::Main2 {break;}
                let (seat, act) = mtg_engine::scenario::default_answer(&g).unwrap();
                g.submit(seat,act).unwrap();
            }
        }
        let act = bot(&g,a);
        let Action::Activate {source,..} = &act else {panic!("{name}: {act:?}")};
        assert_eq!(g.obj(*source).card.name,token);
        if matches!(token,"Map Token"|"Mutagen Token") {
            assert!(matches!(single_target(&act),Some(Target::Object(id)) if g.obj(id).controller==a));
        }
        g.submit(a,act).unwrap();
        if token == "Blood Token" {assert!(g.player(a).hand.is_empty());}
    }
}

#[cfg(test)]
#[path = "goldfish_tests.rs"]
mod goldfish_tests;
#[cfg(test)]
#[path = "goldfish_cost_tests.rs"]
mod goldfish_cost_tests;

#[test]
fn granted_upkeep_uses_the_resolving_ability_for_creatures_and_spawn() {
    let mut db = catalog_db(&[]);
    for (seats, grantor, spawn, loss) in [
        (2, "The Tabernacle at Pendrell Vale", false, "消灭"),
        (4, "The Tabernacle at Pendrell Vale", true, "消灭"),
        (2, "Magus of the Tabernacle", true, "牺牲"),
    ] {
        let mut players = vec![serde_json::json!({"library":["Island"]}); seats];
        players[seats - 1] = serde_json::json!({"battlefield":[grantor],"library":["Island"]});
        players[0] = if spawn {
            serde_json::json!({"hand":["Spawning Breath"],"battlefield":["Mountain","Mountain"],"library":["Forest"]})
        } else {
            serde_json::json!({"battlefield":["Island","Murktide Regent"],"library":["Forest"]})
        };
        let state = serde_json::from_value(serde_json::json!({
            "name":"Granted upkeep", "players":players,
            "start":{"turn":4,"active":seats - 1,"phase":"end"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &state).unwrap();
        let a = PlayerId(0);
        if spawn {
            let last = g.pending().player().unwrap();
            g.submit(last, Action::Pass).unwrap();
            g.submit(a, Action::cast(g.player(a).hand[0], vec![Target::Player(last)])).unwrap();
        }
        for _ in 0..5 * seats {
            let Decision::Priority { player } = g.pending() else { break };
            g.submit(player, Action::Pass).unwrap();
        }
        let Decision::PickOptions { player, source: Some(id), purpose: Purpose::PayCost, .. } = g.pending()
            else { panic!("expected upkeep payment for {grantor}: {:?}", g.pending()) };
        assert_eq!(player, a);
        assert_eq!(g.obj(id).token, spawn);
        let m = menu(&g, &Selection::default(), false).unwrap();
        assert_eq!(m.kind, "InputConfirm");
        assert!(m.message.contains("{1}") && m.message.contains(loss), "{}", m.message);
        if spawn { assert!(m.message.contains("奥札奇后裔")); }
        let mut decline = g.clone();
        let Answer::Submit(no) = &m.choices.iter().find(|c| c.key == "no").unwrap().answer else { panic!() };
        decline.submit(a, no.clone()).unwrap();
        assert!(!decline.battlefield.contains(&id));
        let pay = bot(&g, a);
        assert!(matches!(&pay, Action::PickOptions { picks } if picks == &[0]));
        g.submit(a, pay).unwrap();
        assert!(g.battlefield.contains(&id));
        assert_eq!(g.permanents_of(a).iter().filter(|&&c| g.obj(c).tapped).count(), 1);
    }
}

#[test]
fn bot_sacrifices_munitions_in_response_and_targets_after_it_leaves() {
    let mut db = catalog_db(&[]);
    for seats in [2, 4] {
        let mut players = vec![serde_json::json!({"library":["Island"]}); seats];
        players[0] = serde_json::json!({"hand":["Claws of Gix"],
            "battlefield":["Weapons Manufacturing","Mountain"],"library":["Forest"]});
        players[1] = serde_json::json!({"hand":["Shatter"],
            "battlefield":["Mountain","Mountain","Rumbling Baloth"],"library":["Island"]});
        let state = serde_json::from_value(serde_json::json!({
            "name":"Munitions", "players":players,
            "start":{"turn":4,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &state).unwrap();
        let (a, b) = (PlayerId(0), PlayerId(1));
        let pass = |g: &mut Game| {
            let Decision::Priority { player } = g.pending() else { panic!("expected priority") };
            g.submit(player, Action::Pass).unwrap();
        };
        g.submit(a, Action::cast(g.player(a).hand[0], vec![])).unwrap();
        for _ in 0..2 * seats { pass(&mut g); }
        let token = *g.battlefield.iter().find(|&&id| g.obj(id).card.name == "Munitions").unwrap();
        pass(&mut g);
        g.submit(b, Action::cast(g.player(b).hand[0], vec![Target::Object(token)])).unwrap();
        for _ in 1..seats { pass(&mut g); }
        let sacrifice = bot(&g, a);
        assert!(matches!(&sacrifice, Action::Activate { source, .. } if g.obj(*source).card.name == "Claws of Gix"));
        g.submit(a, sacrifice).unwrap();
        assert!(!g.battlefield.contains(&token));
        let prompt = menu(&g, &Selection::default(), false).unwrap();
        assert_eq!(prompt.kind, "InputSelectTargets");
        assert!(prompt.message.contains("2点伤害"));
        assert_eq!(prompt.choices.len(), seats + 1);
        let aim = bot(&g, a);
        let Action::PickTargets { targets } = &aim else { panic!("expected damage target") };
        let [Target::Player(victim)] = targets.as_slice() else { panic!("avoid nonlethal damage to the 4/4") };
        let victim = *victim;
        assert_ne!(victim, a);
        g.submit(a, aim).unwrap();
        assert_eq!(g.stack.last().unwrap().source, token);
        for _ in 0..3 * seats { pass(&mut g); }
        assert_eq!(g.player(victim).life, 18);
        assert_eq!(g.player(a).life, 21);
        assert!(g.stack.is_empty());
    }
}

#[test]
fn bot_sacrifices_for_lethal_or_imminent_loss_not_idle_life() {
    let mut db = catalog_db(&[]);
    let (a, b) = (PlayerId(0), PlayerId(1));
    for life in [1, 20] {
        let s = serde_json::from_value(serde_json::json!({
            "name":"sacrifice", "players":[
                {"battlefield":["Goblin Bombardment","Memnite","Zuran Orb","Forest"],"library":["Island"]},
                {"life":life,"library":["Island"]}],
            "start":{"turn":3,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &s).unwrap();
        let choice = bot(&g, a);
        if life == 20 {
            assert!(matches!(choice, Action::Pass), "{choice:?}");
        } else {
            assert_eq!(single_target(&choice), Some(Target::Player(b)));
            g.submit(a, choice).unwrap();
            assert_eq!(g.player(a).graveyard.len(), 1);
            assert_eq!(g.obj(g.player(a).graveyard[0]).card.name, "Memnite");
        }
    }
    let s = serde_json::from_value(serde_json::json!({
        "name":"sacrifice in response", "players":[
            {"battlefield":["Mountain","Mountain"],"hand":["Shatter"],"library":["Forest"]},
            {"battlefield":["Forest","Claws of Gix","Ornithopter"],"library":["Forest"]}],
        "start":{"turn":3,"active":0,"phase":"main1"}
    }))
    .unwrap();
    let mut g = mtg_engine::scenario::build(&mut db, &s).unwrap();
    let target = *g.battlefield.last().unwrap();
    g.submit(
        a,
        Action::cast(g.player(a).hand[0], vec![Target::Object(target)]),
    )
    .unwrap();
    g.submit(a, Action::Pass).unwrap();
    let choice = bot(&g, b);
    g.submit(b, choice).unwrap();
    assert_eq!(g.stack.len(), 2);
    assert!(!g.battlefield.contains(&target));
    assert_eq!(g.player(b).graveyard.len(), 1);
}

#[test]
fn bot_dynamic_damage_checks_for_lethal_and_zero_before_casting() {
    let mut db = catalog_db(&[]);
    let (a, b) = (PlayerId(0), PlayerId(1));
    for (spell, artifacts, damage) in [
        ("Galvanic Blast", 3, 4),
        ("Galvanic Blast", 2, 2),
        ("Massive Raid", 0, 0),
    ] {
        let mut field = vec!["Mountain"; 3];
        field.extend(vec!["Memnite"; artifacts]);
        let fixture = serde_json::from_value(serde_json::json!({
            "name":spell,
            "players":[{"hand":[spell],"library":["Plains"],"battlefield":field},
                       {"life":4,"library":["Island"],"battlefield":["Steel Wall"]}],
            "start":{"turn":2,"active":0,"phase":"main1"}
        }))
        .unwrap();
        let game = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        let choice = bot(&game, a);
        if damage == 0 {
            assert!(matches!(choice, Action::Pass), "{choice:?}");
        } else {
            assert_eq!(single_target(&choice), Some(Target::Player(b)));
            let trial = after_top_resolves(&game, Some((a, &choice))).unwrap();
            assert_eq!(trial.player(b).life, 4 - damage);
        }
        assert_eq!(game.player(b).life, 4);
        assert_eq!(game.player(a).hand.len(), 1);
    }
}

#[test]
fn bot_variable_costs_use_real_battlefield_result() {
    let mut db = catalog_db(&[]);
    let a = PlayerId(0);
    for (spell, land, want) in [
        ("Prismatic Ending", "Plains", None),
        ("Prismatic Ending", "Forest", Some(1)),
        ("Wrath of the Skies", "Plains", Some(2)),
        ("Blaze", "Mountain", Some(2)),
        ("Earthquake", "Mountain", Some(2)),
    ] {
        let fixture=serde_json::from_value(serde_json::json!({
            "name":spell,
            "players":[{"hand":[spell],"library":["Plains"],"battlefield":["Plains","Plains","Plains",land]},
                       {"library":["Island"],"battlefield":["Grizzly Bears"]}],
            "start":{"turn":2,"active":0,"phase":"main1"}
        })).unwrap();
        let mut game = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        let choice = bot(&game, a);
        match &choice {
            Action::Cast { choices, .. } => assert_eq!(Some(choices.x), want, "{spell}"),
            Action::Pass => {
                assert_eq!(None, want, "{spell}");
                continue;
            }
            _ => panic!("{choice:?}"),
        }
        game.submit(a, choice).unwrap();
        for player in [a, PlayerId(1)] {
            game.submit(player, Action::Pass).unwrap();
        }
        if spell == "Wrath of the Skies" {
            let pay = bot(&game, a);
            assert!(matches!(pay, Action::PickNumber { n: 2 }));
            game.submit(a, pay).unwrap();
            assert!(energy_confirmation(&game));
            game.submit(a, Action::PickOptions { picks: vec![0] })
                .unwrap();
        }
        assert!(
            !game
                .battlefield
                .iter()
                .any(|&id| game.obj(id).card.name == "Grizzly Bears"),
            "{spell}"
        );
    }
}

// Share only immutable definitions, never game state, across validation fixtures.
#[cfg(test)]
pub(crate) fn test_library() -> std::sync::Arc<mtg_engine::db::CardLibrary> {
    use std::sync::{Arc, OnceLock};
    static INDEX: OnceLock<Arc<mtg_engine::db::CardLibrary>> = OnceLock::new();
    INDEX.get_or_init(|| Arc::new(mtg_engine::db::CardLibrary::new(catalog_db(&[])))).clone()
}

#[test]
fn temur_elevator_checks_blessing_for_the_current_controller() {
    let mut db = catalog_db(&[]);
    let who = PlayerId(0);
    for size in [8, 9] {
        let fixture = serde_json::from_value(serde_json::json!({
            "name":"Temur Elevator",
            "players":[{"life":7, "hand":["Temur Elevator"], "battlefield":vec!["Forest";size], "library":["Island"]},
                       {"battlefield":vec!["Island";10], "library":["Island"]}],
            "start":{"turn":5,"active":0,"phase":"main1"}
        })).unwrap();
        let mut g = mtg_engine::scenario::build(&mut db, &fixture).unwrap();
        g.submit(who, Action::PlayLand { card: g.player(who).hand[0], back:false }).unwrap();
        let id = g.battlefield.iter().copied().find(|&x| g.obj(x).card.name=="Temur Elevator").unwrap();
        let blessed = size == 9;
        assert_eq!(g.has_city_blessing(who), blessed);
        let expected = if blessed { 0 } else { 1 };
        assert_eq!(mana_at_risk(&g, who), expected);
        let sel = Selection { permanent:Some(id), ..Selection::default() };
        let menu = menu(&g, &sel, false).unwrap();
        let mut count = 0;
        for choice in menu.choices {
            if let Answer::Submit(action @ Action::ActivateMana { .. }) = choice.answer {
                assert_eq!(choice.label.contains("失去1点生命"), !blessed);
                assert!(!choice.label.contains("伤害") && !choice.label.contains("支付"));
                let mut branch = g.clone();
                branch.submit(who, action).unwrap();
                assert_eq!(branch.player(who).life, 7 - expected);
                assert_eq!(branch.player(who).pool.total(), 1);
                assert_eq!(mana_at_risk(&branch, who), 0);
                count += 1;
            }
        }
        assert_eq!(count, 3);
    }
}
