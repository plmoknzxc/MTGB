//! Grouped observations of actual activated abilities, independent of the
//! client fixtures. Set up the payment and target state before activation.
//! Compare the paid state and the resolved result separately.
use super::*;
#[path = "active208.rs"]
mod extension;
include!("helper211.rs");
use mtg_engine::{
    card::{
        CounterKind,
        Keyword::{self, *},
    },
    DevOp,
    Target::{Object as O, Player as P},
    Zone::{self, *},
};
#[track_caller]
fn go(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a).unwrap();
}
fn quiet(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn answer(g: &mut Game) {
    let a = match g.pending() {
        Decision::PickOptions {
            purpose: Purpose::Optional,
            ..
        } => Action::yes(true),
        Decision::PickCards { options, max, .. } => Action::PickCards {
            cards: options.into_iter().take(max).collect(),
        },
        Decision::PickTargets { options, max, .. } => Action::PickTargets {
            targets: options.into_iter().take(max).collect(),
        },
        Decision::Arrange {
            purpose: Purpose::Surveil | Purpose::Scry,
            cards,
            ..
        } => Action::Arrange {
            piles: vec![vec![], cards],
        },
        Decision::PickNumber { max, .. } => Action::PickNumber { n: max },
        _ => mtg_engine::scenario::default_answer(g).unwrap().1,
    };
    go(g, a)
}
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..128 {
        if done(g) {
            return;
        }
        answer(g)
    }
    panic!("decision loop {:?}", g.pending())
}
fn settle(g: &mut Game) {
    until(g, quiet)
}
fn field(g: &Game, p: PlayerId, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == n)
        .expect(n)
}
fn pt(g: &Game, id: ObjectId) -> (i32, i32) {
    assert!(g.battlefield.contains(&id));
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn has(g: &Game, id: ObjectId, k: Keyword) -> bool {
    g.battlefield.contains(&id) && g.card_view(id).keywords.contains(&k)
}
fn kind(s: &str) -> CounterKind {
    match s {
        "P1P1" => CounterKind::P1P1,
        "M1M1" => CounterKind::M1M1,
        _ => CounterKind::Named(s.into()),
    }
}
fn count(g: &Game, id: ObjectId, s: &str) -> i32 {
    g.obj(id).counters.get(&kind(s)).copied().unwrap_or(0)
}
fn seed(g: &mut Game, id: ObjectId, s: &str, n: i32) {
    g.dev(DevOp::Counters {
        card: id,
        kind: kind(s),
        delta: n,
    })
    .unwrap();
    g.refresh();
}
fn tapped(g: &mut Game, id: ObjectId) {
    g.dev(DevOp::Tap {
        card: id,
        tapped: true,
    })
    .unwrap();
    g.refresh();
}
fn moved(g: &Game, id: ObjectId, zone: Zone) -> ObjectId {
    let j = g.obj(id).moved_to.expect("missing zone change");
    assert_eq!(g.obj(j).zone, zone);
    j
}
struct ResultState {
    paid: Game,
    after: Game,
}
impl ResultState {
    fn life(&self, p: PlayerId, n: i32) {
        assert_eq!(self.after.player(p).life - self.paid.player(p).life, n)
    }
    fn draw(&self, p: PlayerId, n: usize) {
        let v = &self.paid.player(p).library;
        assert_eq!(self.after.player(p).library.len() + n, v.len());
        for &c in v.iter().rev().take(n) {
            moved(&self.after, c, Hand);
        }
    }
    fn mill(&self, p: PlayerId, n: usize) {
        let v = &self.paid.player(p).library;
        assert_eq!(self.after.player(p).library.len() + n, v.len());
        for &c in v.iter().rev().take(n) {
            moved(&self.after, c, Graveyard);
        }
    }
    fn body(&self, c: ObjectId, a: i32, d: i32) {
        let (p, t) = pt(&self.paid, c);
        assert_eq!(pt(&self.after, c), (p + a, t + d))
    }
    fn gain(&self, c: ObjectId, k: Keyword) {
        assert!(
            !has(&self.paid, c, k.clone()) && has(&self.after, c, k),
            "ability not gained"
        )
    }
    fn counters(&self, c: ObjectId, k: &str, n: i32) {
        assert_eq!(count(&self.after, c, k) - count(&self.paid, c, k), n)
    }
    fn tokens(
        &self,
        p: PlayerId,
        n: usize,
        ty: &str,
        stats: Option<(i32, i32)>,
        tap: bool,
        kw: &[Keyword],
    ) {
        let ids: Vec<_> = self
            .after
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                !self.paid.battlefield.contains(&id)
                    && self.after.obj(id).token
                    && self.after.obj(id).controller == p
                    && self.after.characteristics(id).types.has_subtype(ty)
            })
            .collect();
        assert_eq!(ids.len(), n, "{ty}");
        for id in ids {
            if let Some(stats) = stats {
                assert_eq!(pt(&self.after, id), stats);
            }
            assert_eq!(self.after.obj(id).tapped, tap);
            for k in kw {
                assert!(has(&self.after, id, k.clone()))
            }
        }
    }
}
// A mana source does not consume an ordinary activation index. Record
// submitted actions only, including the paid state before resolution.
thread_local! {
    static OBSERVED: std::cell::RefCell<Vec<(String,usize,bool)>> = const {std::cell::RefCell::new(Vec::new())};
}
fn activate(
    g: &Game,
    id: ObjectId,
    index: usize,
    t: Option<mtg_engine::Target>,
    x: u32,
) -> ResultState {
    let act=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{index:i,choices:c,..}if *i==index&&c.x==x&&t.map_or(true,|u|c.targets.iter().flatten().any(|&p|p==u)))).unwrap_or_else(||panic!("no action #{index} {t:?} x={x}"));
    submit_activation(g, id, index, act)
}
fn submit_activation(g: &Game, id: ObjectId, index: usize, act: Action) -> ResultState {
    assert!(matches!(&act,Action::Activate{source,index:i,..}if *source==id && *i==index));
    let mut paid = g.clone();
    let events = paid.submit(A, act).unwrap();
    assert!(!quiet(&paid), "missing activation");
    let mut after = paid.clone();
    settle(&mut after);
    // A sacrificed token has already ceased to exist when priority returns.
    // Read the payment event, retaining the original object identity.
    let sacrificed = events.iter().any(|event| matches!(event,
        mtg_engine::Event::Sacrificed { card, player }
            if *player == A && (*card != id || g.obj(id).card.name == "Shefet Dunes")
    ));
    OBSERVED.with(|log| log.borrow_mut().push((g.obj(id).card.name.to_string(), index, sacrificed)));
    ResultState { paid, after }
}
fn front(f: &mut Value, n: &str) {
    f["players"][0]["library"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!(n));
}
fn plus(f: &mut Value, p: usize, z: &str, n: &str) {
    f["players"][p][z].as_array_mut().unwrap().push(json!(n));
}
fn fixture(
    db: &mut mtg_engine::CardDb,
    n: &str,
    zone: &str,
    ed: impl FnOnce(&mut Value),
) -> (Game, ObjectId) {
    let lib = [
        "Forest",
        "Wind Drake",
        "Shock",
        "Memnite",
        "Plains",
        "Island",
    ]
    .repeat(4);
    let mut f = json!({"name":"activation","start":{"turn":5,"active":0,"phase":"main1"},"players":[
    {"life":40,"hand":["Walking Corpse","Forest","Memnite","Shock"],"battlefield":["Runeclaw Bear","Universal Automaton","Memnite","Rumbling Baloth","Bone Saw"],"graveyard":["Walking Corpse","Shock","Island","Bone Saw","Forest","Hill Giant","Memnite"],"library":lib},
    {"life":40,"hand":["Shock","Island","Wind Drake","Memnite"],"graveyard":["Runeclaw Bear","Shock"],"battlefield":["Rumbling Baloth","Wind Drake","Memnite","Bone Saw","Exploration","Island","Plains","Forest"],"library":lib}
    ]});
    let fresh = zone == "fresh";
    let zone = if fresh { "hand" } else { zone };
    let a = &mut f["players"][0];
    for _ in 0..3 {
        a["battlefield"].as_array_mut().unwrap().extend(
            ["Forest", "Island", "Swamp", "Plains", "Mountain", "Wastes"].map(|k| json!(k)),
        );
    }
    if a[zone].is_null() {
        a[zone] = json!([]);
    }
    if !fresh {
        a[zone].as_array_mut().unwrap().push(json!(n));
    }
    ed(&mut f);
    let mut g = mtg_engine::scenario::build(db, &serde_json::from_value(f).unwrap()).unwrap();
    if fresh {
        let id = g.create_card(A, db.get(n).unwrap(), Battlefield);
        seed(&mut g, id, "P1P1", 3);
        let turn = g.turn;
        until(&mut g, |v| {
            v.turn > turn && v.active == A && v.step == Step::Main1 && quiet(v)
        });
        return (g, id);
    }
    let id = g
        .objects
        .iter()
        .rev()
        .find(|o| o.card.name == n && (zone != "battlefield" || o.zone == Battlefield))
        .unwrap()
        .id;
    (g, id)
}
fn regen(g: &Game, db: &mut mtg_engine::CardDb, id: ObjectId) -> Game {
    let mut g = g.clone();
    let kill = g.create_card(A, db.get("Murder").unwrap(), Hand);
    g.refresh();
    go(&mut g, Action::cast(kill, vec![O(id)]));
    settle(&mut g);
    assert!(g.battlefield.contains(&id) && g.obj(id).tapped && g.obj(id).damage == 0);
    g
}
#[path = "mesa213_active.rs"]
pub(crate) mod mesa213;
#[path = "peak215_active.rs"]
pub(crate) mod peak215;
#[path = "field212_active.rs"]
mod field212;
pub(super) fn check(_g: Game, r: &Value, db: &mut mtg_engine::CardDb) {
    if r["seq"].as_u64().is_some_and(|i| (25101..26442).contains(&i)) {
        return field212::check(_g, r, db);
    }
    let n = r["name"].as_str().unwrap();
    OBSERVED.with(|log| log.borrow_mut().clear());
    extension::follow::supplement(db,n);
    extension::next::supplement(db, n);
    // Mana-only cards have no ordinary activation index in the engine.
    if r["mana_checked"] == true && r["activations"].as_array().is_some_and(Vec::is_empty) {
        return extension::mana(db, n);
    }
    match n {
        "Angel's Herald" => herald211(db, n, "Empyrial Archangel", ["Savannah Lions", "Runeclaw Bear"]),
        "Demon's Herald" => herald211(db, n, "Prince of Thralls", ["Walking Corpse", "Raging Goblin"]),
        "Gideon's Company" => company211(db, n),
        "Skycoach Waypoint" => waypoint211(db, n),
        "Rydia, Summoner of Mist" => rydia211(db, n),
        "Aang's Iceberg" => verify_aang_s_iceberg(db, n),
        "Accursed Duneyard" | "Baron Sengir" | "Clockwork Gnomes" | "Elephant Graveyard"
        | "Swarmyard" => verify_accursed_duneyard(db, n),
        "Aether Syphon" | "Baxter Building" | "Chromatic Orrery" | "Tamiyo's Logbook"
        | "War Room" => verify_aether_syphon(db, n),
        "Aethertorch Renegade" => verify_aethertorch_renegade(db, n),
        "Agadeem Occultist" => verify_agadeem_occultist(db, n),
        "Akroma, Angel of Fury" | "Avatar of Fury" | "Henchfiend of Ukor" => {
            verify_akroma_angel_of_fury(db, n)
        }
        "Akul the Unrepentant" | "Gaea's Touch" => verify_akul_the_unrepentant(db, n),
        "Ally Encampment" => verify_ally_encampment(db, n),
        "Arcades Sabboth" => verify_arcades_sabboth(db, n),
        "Architect of the Untamed" => verify_architect_of_the_untamed(db, n),
        "Artificer's Intuition" => verify_artificer_s_intuition(db, n),
        "Ashiok, Dream Render" => verify_ashiok_dream_render(db, n),
        "Atla Palani, Nest Tender" => verify_atla_palani_nest_tender(db, n),
        "Atmosphere Surgeon" => verify_atmosphere_surgeon(db, n),
        "Automated Assembly Line" => verify_automated_assembly_line(db, n),
        "Avalanche Caller" => verify_avalanche_caller(db, n),
        "Avatar of Woe" => verify_avatar_of_woe(db, n),
        "Axiom Engraver" => verify_axiom_engraver(db, n),
        "Ayara, First of Locthwain" => verify_ayara_first_of_locthwain(db, n),
        "Bagel and Schmear" => verify_bagel_and_schmear(db, n),
        "Baku Altar" => verify_baku_altar(db, n),
        "Balthor the Stout" => verify_balthor_the_stout(db, n),
        "Barbarian Ring" | "Pyre Zombie" => verify_barbarian_ring(db, n),
        "Baron Bertram Graywater" | "The Last Ride" => verify_baron_bertram_graywater(db, n),
        "Barrin's Codex" => verify_barrin_s_codex(db, n),
        "Basri, Tomorrow's Champion" => verify_basri_tomorrow_s_champion(db, n),
        "Beetle, Legacy Criminal" => verify_beetle_legacy_criminal(db, n),
        "Behemoth's Herald" => verify_behemoth_s_herald(db, n),
        "Benthicore" => verify_benthicore(db, n),
        "Big Bertha" => verify_big_bertha(db, n),
        "Biomechan Engineer" => verify_biomechan_engineer(db, n),
        "Black Panther, Most Dangerous" => verify_black_panther_most_dangerous(db, n),
        "Bladed Ambassador" => verify_bladed_ambassador(db, n),
        "Blaring Recruiter" => verify_blaring_recruiter(db, n),
        "Blighted Fen" => verify_blighted_fen(db, n),
        "Blighted Shaman" => verify_blighted_shaman(db, n),
        "Blinkmoth Nexus" => verify_blinkmoth_nexus(db, n),
        "Bogardan Dragonheart" => verify_bogardan_dragonheart(db, n),
        "Boggart Arsonists" | "Boggart Loggers" => verify_boggart_arsonists(db, n),
        "Boiling Rock Rioter" => verify_boiling_rock_rioter(db, n),
        "Boneyard Desecrator" => verify_boneyard_desecrator(db, n),
        "Boommobile" => verify_boommobile(db, n),
        "Bountiful Landscape"
        | "Deceptive Landscape"
        | "Foreboding Landscape"
        | "Perilous Landscape"
        | "Shattered Landscape"
        | "Tranquil Landscape" => verify_bountiful_landscape(db, n),
        "Brallin, Skyshark Rider" => verify_brallin_skyshark_rider(db, n),
        "Bramble Wurm" => verify_bramble_wurm(db, n),
        "Bristly Bill, Spine Sower" => verify_bristly_bill_spine_sower(db, n),
        "Broodheart Engine" | "Priest of Fell Rites" | "Seedship Broodtender" => {
            verify_broodheart_engine(db, n)
        }
        "Broodspinner" => verify_broodspinner(db, n),
        "Cabal Patriarch" => verify_cabal_patriarch(db, n),
        "Cabal Pit" => verify_cabal_pit(db, n),
        "Cabal Torturer" => verify_cabal_torturer(db, n),
        "Canonized in Blood" => verify_canonized_in_blood(db, n),
        "Carnifex Demon" => verify_carnifex_demon(db, n),
        "Castle Ardenvale" => verify_castle_ardenvale(db, n),
        "Castle Doom" => verify_castle_doom(db, n),
        "Castle Locthwain" => verify_castle_locthwain(db, n),
        "Castle Vantress" => verify_castle_vantress(db, n),
        "Cat Oven" => verify_cat_oven(db, n),
        "Cenn's Tactician" => verify_cenn_s_tactician(db, n),
        "Chained Brute" | "Grim Monolith" => verify_chained_brute(db, n),
        "Chimeric Egg" => verify_chimeric_egg(db, n),
        "Cid, Freeflier Pilot" => verify_cid_freeflier_pilot(db, n),
        "City of Shadows" => verify_city_of_shadows(db, n),
        "Clever Conjurer" | "Thousand-Year Elixir" => verify_clever_conjurer(db, n),
        "Cloudseeder" => verify_cloudseeder(db, n),
        "Coffin Puppets" | "Firemane Angel" => verify_coffin_puppets(db, n),
        "Commissar Severina Raine" => verify_commissar_severina_raine(db, n),
        "Conclave Guildmage" => verify_conclave_guildmage(db, n),
        "Cori Mountain Monastery" | "Elkin Bottle" => verify_cori_mountain_monastery(db, n),
        "Cranial Plating" | "Horned Helm" | "Neurok Stealthsuit" | "Sparring Collar" => {
            verify_cranial_plating(db, n)
        }
        "Crimson Hellkite" => verify_crimson_hellkite(db, n),
        "Crookclaw Elder" => verify_crookclaw_elder(db, n),
        "Cryogen Relic" => verify_cryogen_relic(db, n),
        "Cryptbreaker" => verify_cryptbreaker(db, n),
        "Cryptic Caves" | "Scorn-Blade Berserker" | "Slayer's Bounty" => {
            verify_cryptic_caves(db, n)
        }
        "Cryptic Gateway" => verify_cryptic_gateway(db, n),
        "Cyclopean Titan" => verify_cyclopean_titan(db, n),
        "D'Vana Tendi, Optimistic Ensign" => verify_d_vana_tendi_optimistic_ensign(db, n),
        "Daniels, Temporal Agent" => verify_daniels_temporal_agent(db, n),
        "Dauthi Cutthroat" => verify_dauthi_cutthroat(db, n),
        "Davriel, Rogue Shadowmage" => verify_davriel_rogue_shadowmage(db, n),
        "Death Tyrant" => verify_death_tyrant(db, n),
        "Deep Dish Pizza" => verify_deep_dish_pizza(db, n),
        "Defender en-Vec" => verify_defender_en_vec(db, n),
        "Diamond Kaleidoscope" => verify_diamond_kaleidoscope(db, n),
        "Dimension X Pizzasaur" => verify_dimension_x_pizzasaur(db, n),
        "Dina, Essence Brewer" => verify_dina_essence_brewer(db, n),
        "Dr. Madison Li" => verify_dr_madison_li(db, n),
        "Dragon's Herald" => verify_dragon_s_herald(db, n),
        "Dragon's Hoard" => verify_dragon_s_hoard(db, n),
        "Dragonbroods' Relic" => verify_dragonbroods_relic(db, n),
        "Dragonsguard Elite" => verify_dragonsguard_elite(db, n),
        "Drake Hatcher" => verify_drake_hatcher(db, n),
        "Drakestown Forgotten" => verify_drakestown_forgotten(db, n),
        "Dread Defiler" => verify_dread_defiler(db, n),
        "Drey Keeper" => verify_drey_keeper(db, n),
        "Dutiful Knowledge Seeker" => verify_dutiful_knowledge_seeker(db, n),
        "Eater of Hope" => verify_eater_of_hope(db, n),
        "Elaborate Firecannon" => verify_elaborate_firecannon(db, n),
        "Elder Arthur Maxson" => verify_elder_arthur_maxson(db, n),
        "Electric Seaweed" | "Frostwielder" => verify_electric_seaweed(db, n),
        "Elvish Clancaller" => verify_elvish_clancaller(db, n),
        "Embalmer's Tools" => verify_embalmer_s_tools(db, n),
        "Emerald Collector" => verify_emerald_collector(db, n),
        "Ensign Harry Kim, Operations" | "Sage of Fables" => {
            verify_ensign_harry_kim_operations(db, n)
        }
        "Ent-Draught Basin" => verify_ent_draught_basin(db, n),
        "Era of Innovation" => verify_era_of_innovation(db, n),
        "Esquire of the King" | "Shefet Dunes" => verify_esquire_of_the_king(db, n),
        "Etched Monstrosity" => verify_etched_monstrosity(db, n),
        "Ethereal Champion" | "Revered Elder" => verify_ethereal_champion(db, n),
        "Etherium Pteramander" | "Skittering Crustacean" | "Zegana, Utopian Speaker" => {
            verify_etherium_pteramander(db, n)
        }
        "Expanding Ooze" | "Mold Folk" | "Worf, Honor-Bound Warrior" => {
            verify_expanding_ooze(db, n)
        }
        "Eye of Ugin" => verify_eye_of_ugin(db, n),
        "Fabrication Foundry" => verify_fabrication_foundry(db, n),
        "Faerie Conclave" => verify_faerie_conclave(db, n),
        "Fell Shepherd" => verify_fell_shepherd(db, n),
        "Feral Appetite" => verify_feral_appetite(db, n),
        "Festercreep" => verify_festercreep(db, n),
        "Fiend of the Shadows" => verify_fiend_of_the_shadows(db, n),
        "Firemind's Research" => verify_firemind_s_research(db, n),
        "First Little Pig" => verify_first_little_pig(db, n),
        "Five-Alarm Fire" => verify_five_alarm_fire(db, n),
        "Flamestick Courier" => verify_flamestick_courier(db, n),
        "Flamewright" => verify_flamewright(db, n),
        "Forbidding Watchtower" => verify_forbidding_watchtower(db, n),
        "Forensic Researcher" | "North Pole Patrol" => verify_forensic_researcher(db, n),
        "Foul Roads" | "Reef Roads" | "Rocky Roads" | "Wild Roads" => verify_foul_roads(db, n),
        "Found Footage" => verify_found_footage(db, n),
        "Freyalise's Charm" | "Leshrac's Sigil" => verify_freyalise_s_charm(db, n),
        "Frightshroud Courier" => verify_frightshroud_courier(db, n),
        "Frost Augur" | "Scrying Sheets" => verify_frost_augur(db, n),
        "Full Moon's Rise" => verify_full_moon_s_rise(db, n),
        "Fungal Plots" => verify_fungal_plots(db, n),
        "Furnace Strider" => verify_furnace_strider(db, n),
        "Geth, Lord of the Vault" => verify_geth_lord_of_the_vault(db, n),
        "Ghitu Encampment" => verify_ghitu_encampment(db, n),
        "Ghost-Lit Drifter" => verify_ghost_lit_drifter(db, n),
        "Gilded Goose" | "The Shire" => verify_gilded_goose(db, n),
        "Gingerbehemoth" => verify_gingerbehemoth(db, n),
        "Gitaxian Raptor" => verify_gitaxian_raptor(db, n),
        "Glassblower's Puzzleknot" => verify_glassblower_s_puzzleknot(db, n),
        "Glint Hawk Idol" => verify_glint_hawk_idol(db, n),
        "Glistener Seer" => verify_glistener_seer(db, n),
        "Gluttonous Troll" => verify_gluttonous_troll(db, n),
        "Gnottvold Slumbermound" => verify_gnottvold_slumbermound(db, n),
        "Godtoucher" => verify_godtoucher(db, n),
        "Golgari Grave-Troll" => verify_golgari_grave_troll(db, n),
        "Gonti's Aether Heart" => verify_gonti_s_aether_heart(db, n),
        "Goro-Goro and Satoru" => verify_goro_goro_and_satoru(db, n),
        "Greasewrench Goblin" => verify_greasewrench_goblin(db, n),
        "Great Hall of Starnheim" => verify_great_hall_of_starnheim(db, n),
        "Greta, Sweettooth Scourge" => verify_greta_sweettooth_scourge(db, n),
        "Grim Poppet" => verify_grim_poppet(db, n),
        "Grove of the Guardian" => verify_grove_of_the_guardian(db, n),
        "Gyome, Master Chef" => verify_gyome_master_chef(db, n),
        "Hall of Oracles" => verify_hall_of_oracles(db, n),
        "Hallowed Ground" => verify_hallowed_ground(db, n),
        "Hammer of Purphoros" => verify_hammer_of_purphoros(db, n),
        "Haven of the Spirit Dragon" => verify_haven_of_the_spirit_dragon(db, n),
        "Havengul Runebinder" => verify_havengul_runebinder(db, n),
        "Hearthcage Giant" => verify_hearthcage_giant(db, n),
        "Hecatomb" | "Krovikan Horror" | "Siege-Gang Lieutenant" => verify_hecatomb(db, n),
        "Heidar, Rimewind Master" => verify_heidar_rimewind_master(db, n),
        "Heretic's Punishment" => verify_heretic_s_punishment(db, n),
        "Heroes' Bane" => verify_heroes_bane(db, n),
        "Heron-Blessed Geist" => verify_heron_blessed_geist(db, n),
        "Hissing Quagmire" => verify_hissing_quagmire(db, n),
        "Hiveheart Shaman" => verify_hiveheart_shaman(db, n),
        "Hobbit Hole" => verify_hobbit_hole(db, n),
        "Holy Justiciar" => verify_holy_justiciar(db, n),
        "Hopeful Vigil" | "Hopeless Nightmare" => verify_hopeful_vigil(db, n),
        "Hornet Cannon" => verify_hornet_cannon(db, n),
        "Horror of Horrors" => verify_horror_of_horrors(db, n),
        "Hovel Hurler" => verify_hovel_hurler(db, n),
        "Human Torch, Johnny Storm" | "Sabotage Strategist" => {
            verify_human_torch_johnny_storm(db, n)
        }
        "Hunter of Eyeblights" => verify_hunter_of_eyeblights(db, n),
        "Icatian Javelineers" => verify_icatian_javelineers(db, n),
        "Ignis Scientia" => verify_ignis_scientia(db, n),
        "In the Trenches" => verify_in_the_trenches(db, n),
        "Incubation Sac" => verify_incubation_sac(db, n),
        "Ingenuity Engine" => verify_ingenuity_engine(db, n),
        "Inkmoth Nexus" => verify_inkmoth_nexus(db, n),
        "Ion Storm" => verify_ion_storm(db, n),
        "Ior Ruin Expedition" => verify_ior_ruin_expedition(db, n),
        "Ishkanah, Grafwidow" => verify_ishkanah_grafwidow(db, n),
        "Izoni, Thousand-Eyed" | "Ravenous Squirrel" => verify_izoni_thousand_eyed(db, n),
        "Jack-o'-Lantern" => verify_jack_o_lantern(db, n),
        "Jan Jansen, Chaos Crafter" => verify_jan_jansen_chaos_crafter(db, n),
        "Jeskai Monument" => verify_jeskai_monument(db, n),
        "Jet Collector" => verify_jet_collector(db, n),
        "Jhoira, Ageless Innovator" => verify_jhoira_ageless_innovator(db, n),
        "Jiang Yanggu, Wildcrafter" => verify_jiang_yanggu_wildcrafter(db, n),
        "Jolting Merfolk" => verify_jolting_merfolk(db, n),
        "Junk Golem" | "Marketback Walker" => verify_junk_golem(db, n),
        "Junkyard Genius" => verify_junkyard_genius(db, n),
        "Kamahl, Fist of Krosa" => verify_kamahl_fist_of_krosa(db, n),
        "Keen Buccaneer" => verify_keen_buccaneer(db, n),
        "Keening Stone" => verify_keening_stone(db, n),
        "Keeper of the Mind" => verify_keeper_of_the_mind(db, n),
        "Keldon Megaliths" => verify_keldon_megaliths(db, n),
        "Kessig Wolfrider" => verify_kessig_wolfrider(db, n),
        "Khalni Heart Expedition" => verify_khalni_heart_expedition(db, n),
        "Kirk, Commanding Officer" => verify_kirk_commanding_officer(db, n),
        "Kishla Village" => verify_kishla_village(db, n),
        "Knight of the Last Breath" => verify_knight_of_the_last_breath(db, n),
        "Korlash, Heir to Blackblade" => verify_korlash_heir_to_blackblade(db, n),
        "Korozda Guildmage" => verify_korozda_guildmage(db, n),
        "Krosan Restorer" => verify_krosan_restorer(db, n),
        "Krosan Warchief" => verify_krosan_warchief(db, n),
        "Krovikan Sorcerer" => verify_krovikan_sorcerer(db, n),
        "Kyscu Drake" => verify_kyscu_drake(db, n),
        "Leechridden Swamp" => verify_leechridden_swamp(db, n),
        "Legacy Weapon" => verify_legacy_weapon(db, n),
        "Legion Guildmage" => verify_legion_guildmage(db, n),
        "Leonardo, Leader in Blue" => verify_leonardo_leader_in_blue(db, n),
        "Leonardo, the Balance" => verify_leonardo_the_balance(db, n),
        "Liliana the Faultless" => verify_liliana_the_faultless(db, n),
        "Living Library" => verify_living_library(db, n),
        "Lluwen, Imperfect Naturalist" => verify_lluwen_imperfect_naturalist(db, n),
        "Loot, Exuberant Explorer" => verify_loot_exuberant_explorer(db, n),
        "Lord of the Forsaken" => verify_lord_of_the_forsaken(db, n),
        "Lore Weaver" => verify_lore_weaver(db, n),
        "Lumbering Falls" => verify_lumbering_falls(db, n),
        "Lupinflower Village" => verify_lupinflower_village(db, n),
        "Lychguard" => verify_lychguard(db, n),
        "Lyna, Veil of Vengeance" => verify_lyna_veil_of_vengeance(db, n),
        "Magitek Infantry" => verify_magitek_infantry(db, n),
        "Magma Mine" => verify_magma_mine(db, n),
        "Major Teroh" => verify_major_teroh(db, n),
        "Mardu Monument" => verify_mardu_monument(db, n),
        "Marrow-Gnawer" => verify_marrow_gnawer(db, n),
        "Marshal of Zhalfir" | "Starport Security" => verify_marshal_of_zhalfir(db, n),
        "Matoc, Lavamancer" => verify_matoc_lavamancer(db, n),
        "Matopi Golem" => verify_matopi_golem(db, n),
        "Mercadian Lift" => verify_mercadian_lift(db, n),
        "Meria, Scholar of Antiquity" | "Scion of Opulence" | "Zuko, Exiled Prince" => {
            verify_meria_scholar_of_antiquity(db, n)
        }
        "Metalwork Colossus" | "Multani, Yavimaya's Avatar" | "World Breaker" => {
            verify_metalwork_colossus(db, n)
        }
        "Minamo, School at Water's Edge" => verify_minamo_school_at_water_s_edge(db, n),
        "Mindless Automaton" => verify_mindless_automaton(db, n),
        "Mindwrack Liege" => verify_mindwrack_liege(db, n),
        "Minion of Leshrac" => verify_minion_of_leshrac(db, n),
        "Minsc, Beloved Ranger" => verify_minsc_beloved_ranger(db, n),
        "Misery's Shadow" => verify_misery_s_shadow(db, n),
        "Mishra's Factory" => verify_mishra_s_factory(db, n),
        "Mistveil Plains" => verify_mistveil_plains(db, n),
        "Mobilization" | "Platoon Dispenser" => verify_mobilization(db, n),
        "Mobilized District" => verify_mobilized_district(db, n),
        "Molten Hydra" => verify_molten_hydra(db, n),
        "Monoskelion" => verify_monoskelion(db, n),
        "Monumental Henge" => verify_monumental_henge(db, n),
        "Moonlit Lamenter" => verify_moonlit_lamenter(db, n),
        "Moonsnare Prototype" => verify_moonsnare_prototype(db, n),
        "Mudflat Village" => verify_mudflat_village(db, n),
        "Myr Reservoir" => verify_myr_reservoir(db, n),
        "Myr Turbine" => verify_myr_turbine(db, n),
        "Narfi, Betrayer King" => verify_narfi_betrayer_king(db, n),
        "Necrogen Censer" => verify_necrogen_censer(db, n),
        "Necropolis" => verify_necropolis(db, n),
        "Needle Spires" => verify_needle_spires(db, n),
        "Nemata, Grove Guardian" => verify_nemata_grove_guardian(db, n),
        "Nephalia Moondrakes" => verify_nephalia_moondrakes(db, n),
        "Nihilistic Glee" => verify_nihilistic_glee(db, n),
        "Nivea, Beloved Battlemage" => verify_nivea_beloved_battlemage(db, n),
        "Nivix, Aerie of the Firemind" => verify_nivix_aerie_of_the_firemind(db, n),
        "Norn's Wellspring" => verify_norn_s_wellspring(db, n),
        "Novijen Sages" => verify_novijen_sages(db, n),
        "Nylea, God of the Hunt" => verify_nylea_god_of_the_hunt(db, n),
        "Nyxborn Behemoth" => verify_nyxborn_behemoth(db, n),
        "Ob Nixilis, the Hate-Twisted" => verify_ob_nixilis_the_hate_twisted(db, n),
        "Orazca Relic" => verify_orazca_relic(db, n),
        "Origin Spellbomb" => verify_origin_spellbomb(db, n),
        "Orochi Hatchery" => verify_orochi_hatchery(db, n),
        "Osai Vultures" => verify_osai_vultures(db, n),
        "Outpace Oblivion" => verify_outpace_oblivion(db, n),
        "Paladin Danse, Steel Maverick" => verify_paladin_danse_steel_maverick(db, n),
        "Palliation Accord" => verify_palliation_accord(db, n),
        "Pallid Mycoderm" => verify_pallid_mycoderm(db, n),
        "Paragon of Open Graves" => verify_paragon_of_open_graves(db, n),
        "Pashalik Mons" => verify_pashalik_mons(db, n),
        "Pearl Collector" => verify_pearl_collector(db, n),
        "Peema Trailblazer" => verify_peema_trailblazer(db, n),
        "Pernicious Deed" => verify_pernicious_deed(db, n),
        "Phantom Nantuko" | "Swarm Shambler" => verify_phantom_nantuko(db, n),
        "Phoenix of Ash" => verify_phoenix_of_ash(db, n),
        "Pictures of Spider-Man" => verify_pictures_of_spider_man(db, n),
        "Polis Crusher" | "Sinuous Vermin" | "Splitting Slime" => verify_polis_crusher(db, n),
        "Potioner's Trove" => verify_potioner_s_trove(db, n),
        "Predation Steward" => verify_predation_steward(db, n),
        "Pride Sovereign" => verify_pride_sovereign(db, n),
        "Priest of the Wakening Sun" => verify_priest_of_the_wakening_sun(db, n),
        "Proft, Sinister Mastermind" => verify_proft_sinister_mastermind(db, n),
        "Psychic Frog" => verify_psychic_frog(db, n),
        "Pyrohemia" => verify_pyrohemia(db, n),
        "Qala, Ajani's Pridemate" => verify_qala_ajani_s_pridemate(db, n),
        "Qiqirn Merchant" => verify_qiqirn_merchant(db, n),
        "Quest for Ancient Secrets" => verify_quest_for_ancient_secrets(db, n),
        "Quest for the Gemblades" => verify_quest_for_the_gemblades(db, n),
        "Rakdos Guildmage" => verify_rakdos_guildmage(db, n),
        "Raul, Trouble Shooter" => verify_raul_trouble_shooter(db, n),
        "Relic Amulet" => verify_relic_amulet(db, n),
        "Restless Ridgeline" => verify_restless_ridgeline(db, n),
        "Resurrected Cultist" | "Soul Shredder" => verify_resurrected_cultist(db, n),
        "Retrofitter Foundry" => verify_retrofitter_foundry(db, n),
        "Return of the Mole Man" => verify_return_of_the_mole_man(db, n),
        "Rhonas the Indomitable" => verify_rhonas_the_indomitable(db, n),
        "Rotwidow Pack" => verify_rotwidow_pack(db, n),
        "Ruby Collector" => verify_ruby_collector(db, n),
        "Runehorn Hellkite" => verify_runehorn_hellkite(db, n),
        "Rustvine Cultivator" => verify_rustvine_cultivator(db, n),
        "Samut, Tyrant Smasher" => verify_samut_tyrant_smasher(db, n),
        "Samwise Gamgee" => verify_samwise_gamgee(db, n),
        "Sanctuary Lockdown" => verify_sanctuary_lockdown(db, n),
        "Sanctum of Tranquil Light" | "Verity Circle" => verify_sanctum_of_tranquil_light(db, n),
        "Sandman, Shifting Scoundrel" => verify_sandman_shifting_scoundrel(db, n),
        "Sanguine Spy" | "Syr Konrad, the Grim" => verify_sanguine_spy(db, n),
        "Saradoc, Master of Buckland" => verify_saradoc_master_of_buckland(db, n),
        "Saryth, the Viper's Fang" => verify_saryth_the_viper_s_fang(db, n),
        "Savage Thallid" => verify_savage_thallid(db, n),
        "Scandalmonger" => verify_scandalmonger(db, n),
        "Scavenging Ghoul" => verify_scavenging_ghoul(db, n),
        "Scourge of Kher Ridges" => verify_scourge_of_kher_ridges(db, n),
        "Scrapyard Recombiner" => verify_scrapyard_recombiner(db, n),
        "Seasoned Pyromancer" => verify_seasoned_pyromancer(db, n),
        "Sengir Nosferatu" => verify_sengir_nosferatu(db, n),
        "Shalai, Voice of Plenty" => verify_shalai_voice_of_plenty(db, n),
        "Shambling Vent" => verify_shambling_vent(db, n),
        "Shao Jun" => verify_shao_jun(db, n),
        "Shinewend" => verify_shinewend(db, n),
        "Sigarda, Heron's Grace" => verify_sigarda_heron_s_grace(db, n),
        "Silvanus's Invoker" => verify_silvanus_s_invoker(db, n),
        "Silvar, Devourer of the Free" => verify_silvar_devourer_of_the_free(db, n),
        "Silver Bolt" => verify_silver_bolt(db, n),
        "Sinew Dancer" => verify_sinew_dancer(db, n),
        "Skirk Fire Marshal" => verify_skirk_fire_marshal(db, n),
        "Skirk Ridge Exhumer" => verify_skirk_ridge_exhumer(db, n),
        "Slayers' Stronghold" => verify_slayers_stronghold(db, n),
        "Slimefoot, the Stowaway" => verify_slimefoot_the_stowaway(db, n),
        "Sliver Hive" => verify_sliver_hive(db, n),
        "Solarion" => verify_solarion(db, n),
        "Soldevi Sage" => verify_soldevi_sage(db, n),
        "Soul of Innistrad" => verify_soul_of_innistrad(db, n),
        "Soul of New Phyrexia" => verify_soul_of_new_phyrexia(db, n),
        "Soul of Ravnica" => verify_soul_of_ravnica(db, n),
        "Spawning Pit" => verify_spawning_pit(db, n),
        "Spawning Pool" => verify_spawning_pool(db, n),
        "Sphinx's Herald" => verify_sphinx_s_herald(db, n),
        "Spike Breeder" => verify_spike_breeder(db, n),
        "Spirit Bonds" => verify_spirit_bonds(db, n),
        "Sporesower Thallid" => verify_sporesower_thallid(db, n),
        "Spot, Felis catus" => verify_spot_felis_catus(db, n),
        "Stalking Stones" => verify_stalking_stones(db, n),
        "Starlit Sanctum" => verify_starlit_sanctum(db, n),
        "Stature, Size Shifter" => verify_stature_size_shifter(db, n),
        "Steel Wrecking Ball" => verify_steel_wrecking_ball(db, n),
        "Still Life" => verify_still_life(db, n),
        "Stitcher's Apprentice" => verify_stitcher_s_apprentice(db, n),
        "Stone Docent" => verify_stone_docent(db, n),
        "Sultai Monument" => verify_sultai_monument(db, n),
        "Suncrusher" => verify_suncrusher(db, n),
        "Sunset Pyramid" => verify_sunset_pyramid(db, n),
        "Sunspring Expedition" => verify_sunspring_expedition(db, n),
        "Sunstar Chaplain" => verify_sunstar_chaplain(db, n),
        "Super-Skrull" => verify_super_skrull(db, n),
        "Sureshot Sower" => verify_sureshot_sower(db, n),
        "Surge Node" => verify_surge_node(db, n),
        "Surtland Frostpyre" => verify_surtland_frostpyre(db, n),
        "Surveyor's Scope" => verify_surveyor_s_scope(db, n),
        "Survivor of Korlis" => verify_survivor_of_korlis(db, n),
        "Swarm Guildmage" => verify_swarm_guildmage(db, n),
        "Syndicate Guildmage" => verify_syndicate_guildmage(db, n),
        "Syr Ginger, the Meal Ender" => verify_syr_ginger_the_meal_ender(db, n),
        "Talon of Pain" => verify_talon_of_pain(db, n),
        "Tamiyo's Immobilizer" => verify_tamiyo_s_immobilizer(db, n),
        "Tectonic Edge" => verify_tectonic_edge(db, n),
        "Tendril of the Mycotyrant" => verify_tendril_of_the_mycotyrant(db, n),
        "Teyo, the Shieldmage" => verify_teyo_the_shieldmage(db, n),
        "Thallid Omnivore" => verify_thallid_omnivore(db, n),
        "The Cauldron of Eternity" => verify_the_cauldron_of_eternity(db, n),
        "The Circle of Loyalty" => verify_the_circle_of_loyalty(db, n),
        "The Duke, Rebel Sentry" => verify_the_duke_rebel_sentry(db, n),
        "The Echoverse Fulcrum" => verify_the_echoverse_fulcrum(db, n),
        "The Locust God" => verify_the_locust_god(db, n),
        "The Lonely Mountain" => verify_the_lonely_mountain(db, n),
        "The Raven Man" => verify_the_raven_man(db, n),
        "The Seedcore" => verify_the_seedcore(db, n),
        "The Unbeatable Squirrel Girl" => verify_the_unbeatable_squirrel_girl(db, n),
        "The Underworld Cookbook" => verify_the_underworld_cookbook(db, n),
        "The Wanderer" => verify_the_wanderer(db, n),
        "Theoretical Necromancer" => verify_theoretical_necromancer(db, n),
        "Thopter Shop" => verify_thopter_shop(db, n),
        "Thopter Squadron" => verify_thopter_squadron(db, n),
        "Thornvault Forager" => verify_thornvault_forager(db, n),
        "Thran Spider" => verify_thran_spider(db, n),
        "Thrull Surgeon" => verify_thrull_surgeon(db, n),
        "Thundering Spineback" => verify_thundering_spineback(db, n),
        "Tibalt, Rakish Instigator" => verify_tibalt_rakish_instigator(db, n),
        "Tidal Courier" => verify_tidal_courier(db, n),
        "Time Bomb" => verify_time_bomb(db, n),
        "Time Elemental" => verify_time_elemental(db, n),
        "Time Sieve" => verify_time_sieve(db, n),
        "Titan Forge" => verify_titan_forge(db, n),
        "Tom, Bert, and William" => verify_tom_bert_and_william(db, n),
        "Torrent Elemental" => verify_torrent_elemental(db, n),
        "Transmogrifying Wand" => verify_transmogrifying_wand(db, n),
        "Trenchpost" => verify_trenchpost(db, n),
        "Trigon of Corruption" => verify_trigon_of_corruption(db, n),
        "Trigon of Infestation" => verify_trigon_of_infestation(db, n),
        "Trigon of Mending" => verify_trigon_of_mending(db, n),
        "Trigon of Rage" => verify_trigon_of_rage(db, n),
        "Trigon of Thought" => verify_trigon_of_thought(db, n),
        "Triskelavus" => verify_triskelavus(db, n),
        "Trophy Hunter" => verify_trophy_hunter(db, n),
        "Trustworthy Scout" => verify_trustworthy_scout(db, n),
        "Tsabo Tavoc" => verify_tsabo_tavoc(db, n),
        "Tumble Magnet" => verify_tumble_magnet(db, n),
        "Tymaret, the Murder King" => verify_tymaret_the_murder_king(db, n),
        "Tyvar, the Pummeler" => verify_tyvar_the_pummeler(db, n),
        "Uktabi Kong" => verify_uktabi_kong(db, n),
        "Ultron Drone" => verify_ultron_drone(db, n),
        "Unlicensed Hearse" => verify_unlicensed_hearse(db, n),
        "Unliving Legionnaire" => verify_unliving_legionnaire(db, n),
        "Unliving Psychopath" => verify_unliving_psychopath(db, n),
        "Urza's Factory" => verify_urza_s_factory(db, n),
        "Urza, Powerstone Prodigy" => verify_urza_powerstone_prodigy(db, n),
        "Vagrant Plowbeasts" => verify_vagrant_plowbeasts(db, n),
        "Varina, Lich Queen" => verify_varina_lich_queen(db, n),
        "Vault of the Archangel" => verify_vault_of_the_archangel(db, n),
        "Vedalken Certarch" => verify_vedalken_certarch(db, n),
        "Vessel of Nascency" => verify_vessel_of_nascency(db, n),
        "Viscerid Drone" => verify_viscerid_drone(db, n),
        "Vital Splicer" => verify_vital_splicer(db, n),
        "Viv Vision, Teen Synthezoid" => verify_viv_vision_teen_synthezoid(db, n),
        "Vivien's Arkbow" => verify_vivien_s_arkbow(db, n),
        "Vivien's Grizzly" => verify_vivien_s_grizzly(db, n),
        "Voldaren Estate" => verify_voldaren_estate(db, n),
        "Vraska, Swarm's Eminence" => verify_vraska_swarm_s_eminence(db, n),
        "Waker of Waves" => verify_waker_of_waves(db, n),
        "Wakeroot Elemental" => verify_wakeroot_elemental(db, n),
        "Wall of Kelp" => verify_wall_of_kelp(db, n),
        "Wand of Vertebrae" => verify_wand_of_vertebrae(db, n),
        "Water Tribe Rallier" => verify_water_tribe_rallier(db, n),
        "Weather Maker" => verify_weather_maker(db, n),
        "Weathered Wayfarer" => verify_weathered_wayfarer(db, n),
        "Werefox Bodyguard" => verify_werefox_bodyguard(db, n),
        "Whetwheel" => verify_whetwheel(db, n),
        "White Tiger, Ava Ayala" => verify_white_tiger_ava_ayala(db, n),
        "Wickerbough Elder" => verify_wickerbough_elder(db, n),
        "Wirewood Lodge" => verify_wirewood_lodge(db, n),
        "Withering Wisps" => verify_withering_wisps(db, n),
        "Wren's Run Packmaster" => verify_wren_s_run_packmaster(db, n),
        "Xiahou Dun, the One-Eyed" => verify_xiahou_dun_the_one_eyed(db, n),
        "Yoshimaru, Scrappy Stray" => verify_yoshimaru_scrappy_stray(db, n),
        "Zahur, Glory's Past" => verify_zahur_glory_s_past(db, n),
        "Zask, Skittering Swarmlord" => verify_zask_skittering_swarmlord(db, n),
        "Zhalfirin Commander" => verify_zhalfirin_commander(db, n),
        "Zimone, Quandrix Prodigy" => verify_zimone_quandrix_prodigy(db, n),
        _ => extension::check(db, n),
    }
    if r["mana_checked"] == true {
        extension::mana(db, n);
    }
    if r["verified_features"].as_array().is_some_and(|tags| tags.iter().any(|tag| tag == "effect:EntrySearch")) {
        extension::entry_search(db, n);
    }
    if let Some(expected) = r["activations"].as_array() {
        OBSERVED.with(|log| {
            let log=log.borrow();
            for item in expected {
                let index=item["index"].as_u64().unwrap() as usize;
                let sacrifice=item["sacrifice"].as_bool().unwrap();
                assert!(log.iter().any(|(name, ix, paid)|name==n && *ix==index && (!sacrifice || *paid)),
                    "{n} missing activation {index} (sacrifice={sacrifice}): {log:?}");
            }
        });
    }
}

#[inline(never)]
fn verify_aang_s_iceberg(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    moved(h, id, Graveyard);
    assert_eq!(
        h.player(A).library[..2],
        z.paid.player(A).library[z.paid.player(A).library.len() - 2..]
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
    );
}

#[inline(never)]
fn verify_accursed_duneyard(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    regen(h, db, t);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_aether_syphon(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_aethertorch_renegade(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    g.dev(DevOp::PlayerCounters {
        player: A,
        kind: kind("ENERGY"),
        delta: 12,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert_eq!(h.obj(t).damage, 1);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    g.dev(DevOp::PlayerCounters {
        player: A,
        kind: kind("ENERGY"),
        delta: 12,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 1, Some(P(B)), 0);
    z.life(B, -6);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_agadeem_occultist(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(B).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Battlefield);
    assert!(z.paid.obj(id).tapped);
    assert_eq!(h.obj(h.obj(t).moved_to.unwrap()).controller, A);
}

#[inline(never)]
fn verify_akroma_angel_of_fury(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.body(id, 1, 0);
}

#[inline(never)]
fn verify_akul_the_unrepentant(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).hand.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_ally_encampment(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_arcades_sabboth(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.body(id, 0, 1);
}

#[inline(never)]
fn verify_architect_of_the_untamed(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    g.dev(DevOp::PlayerCounters {
        player: A,
        kind: kind("ENERGY"),
        delta: 12,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Beast", Some((6, 6)), false, &[]);
}

#[inline(never)]
fn verify_artificer_s_intuition(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z
        .paid
        .player(A)
        .library
        .iter()
        .any(|&i| h.obj(i).moved_to.is_some_and(|j| h.obj(j).zone == Hand)));
}

#[inline(never)]
fn verify_ashiok_dream_render(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "LOYALTY", 1);
    let z = activate(&g, id, 0, Some(P(B)), 0);
    let h = &z.after;
    assert!(h.player(B).graveyard.is_empty());
    for &c in &g.player(B).graveyard {
        moved(h, c, Exile);
    }
    for &c in g.player(B).library.iter().rev().take(4) {
        let j = g.obj(c).id;
        let m = h.obj(j).moved_to.unwrap();
        moved(h, m, Exile);
    }
}

#[inline(never)]
fn verify_atla_palani_nest_tender(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Egg", Some((0, 1)), false, &[Defender]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_atmosphere_surgeon(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "OIL", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.gain(t, Flying);
}

#[inline(never)]
fn verify_automated_assembly_line(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    g.dev(DevOp::PlayerCounters {
        player: A,
        kind: kind("ENERGY"),
        delta: 12,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Robot", Some((3, 3)), true, &[]);
}

#[inline(never)]
fn verify_avalanche_caller(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Snow-Covered Forest");
    });
    let t = field(&g, A, "Snow-Covered Forest");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert_eq!(pt(h, t), (4, 4));
    assert_ne!(h.card_view(t).power, z.paid.card_view(t).power);
    z.gain(t, Hexproof);
    z.gain(t, Haste);
}

#[inline(never)]
fn verify_avatar_of_woe(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_axiom_engraver(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "OIL", 1);
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_ayara_first_of_locthwain(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Walking Corpse");
    });
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_bagel_and_schmear(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "P1P1", 1);
    z.draw(A, 1);
    moved(&z.paid, id, Graveyard);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.life(A, 3);
    z.draw(A, 1);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_baku_altar(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "KI", 1);
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Spirit", Some((1, 1)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_balthor_the_stout(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 1, 0);
}

#[inline(never)]
fn verify_barbarian_ring(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -2);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_baron_bertram_graywater(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
}

#[inline(never)]
fn verify_barrin_s_codex(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "PAGE", 2);
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 2);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_basri_tomorrow_s_champion(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Cat", Some((1, 1)), false, &[Lifelink]);
}

#[inline(never)]
fn verify_beetle_legacy_criminal(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "P1P1", 1);
    z.gain(t, Flying);
}

#[inline(never)]
fn verify_behemoth_s_herald(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Savannah Lions");
        plus(f, 0, "battlefield", "Raging Goblin");
        plus(f, 0, "library", "Godsire");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).library.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
    assert_eq!(
        z.paid.player(A).graveyard.len(),
        g.player(A).graveyard.len() + 3
    );
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_benthicore(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
    });
    tapped(&mut g, id);
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.obj(id).tapped && !h.obj(id).tapped);
    z.gain(id, Shroud);
}

#[inline(never)]
fn verify_big_bertha(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_biomechan_engineer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 2);
    z.tokens(A, 1, "Robot", Some((2, 2)), false, &[]);
}

#[inline(never)]
fn verify_black_panther_most_dangerous(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.counters(id, "P1P1", 2);
    z.body(field(&g, A, "Rumbling Baloth"), 2, 2);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_bladed_ambassador(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "OIL", 1);
    let z = activate(&g, id, 0, None, 0);
    z.gain(id, Indestructible);
}

#[inline(never)]
fn verify_blaring_recruiter(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Warrior", Some((1, 1)), false, &[]);
}

#[inline(never)]
fn verify_blighted_fen(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    let h = &z.after;
    assert!(z
        .paid
        .battlefield
        .iter()
        .any(|&c| z.paid.obj(c).controller == B
            && z.paid.card_view(c).power.is_some()
            && h.obj(c)
                .moved_to
                .is_some_and(|j| h.obj(j).zone == Graveyard)));
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_blighted_shaman(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 1, 1);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 1, Some(O(t)), 0);
    z.body(t, 2, 2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_blinkmoth_nexus(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (1, 1));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    z.gain(id, Flying);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 1, Some(O(t)), 0);
    z.body(t, 1, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_bogardan_dragonheart(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (4, 4));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    z.gain(id, Flying);
    z.gain(id, Haste);
}

#[inline(never)]
fn verify_boggart_arsonists(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_boiling_rock_rioter(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Exile);
}

#[inline(never)]
fn verify_boneyard_desecrator(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["battlefield"]
            .as_array_mut()
            .unwrap()
            .drain(2..5);
        f["players"][0]["battlefield"]
            .as_array_mut()
            .unwrap()
            .remove(0);
    });
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", 1);
    z.tokens(A, 1, "Treasure", None, false, &[]);
    moved(&z.paid, field(&g, A, "Universal Automaton"), Graveyard);
}

#[inline(never)]
fn verify_boommobile(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 2);
    let h = &z.after;
    z.life(B, -2);
    z.counters(id, "P1P1", 1);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_bountiful_landscape(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).library.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_brallin_skyshark_rider(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.gain(t, Trample);
}

#[inline(never)]
fn verify_bramble_wurm(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 5);
}

#[inline(never)]
fn verify_bristly_bill_spine_sower(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let bear = field(&g, A, "Runeclaw Bear");
    seed(&mut g, bear, "P1P1", 2);
    let z = activate(&g, id, 0, None, 0);
    z.counters(bear, "P1P1", 2);
}

#[inline(never)]
fn verify_broodheart_engine(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Battlefield);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_broodspinner(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 4, "Insect", Some((1, 1)), false, &[Flying]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_cabal_patriarch(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, -2, -2);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 1, Some(O(t)), 0);
    z.body(t, -2, -2);
}

#[inline(never)]
fn verify_cabal_pit(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, -2, -2);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_cabal_torturer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, -1, -1);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 1, Some(O(t)), 0);
    z.body(t, -2, -2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_canonized_in_blood(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Vampire", Some((4, 3)), false, &[Flying]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_carnifex_demon(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "M1M1", 1);
    let z = activate(&g, id, 0, None, 0);
    z.counters(field(&g, A, "Rumbling Baloth"), "M1M1", 1);
    z.counters(field(&g, B, "Rumbling Baloth"), "M1M1", 1);
}

#[inline(never)]
fn verify_castle_ardenvale(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Human", Some((1, 1)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_castle_doom(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Robot", Some((3, 3)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_castle_locthwain(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
    z.life(A, -5);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_castle_vantress(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(
        h.player(A).library[..2],
        z.paid.player(A).library[z.paid.player(A).library.len() - 2..]
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
    );
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_cat_oven(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Carrot Cake");
    });
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Cat", Some((1, 1)), false, &[]);
    z.life(B, -1);
    z.life(A, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_cenn_s_tactician(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "P1P1", 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_chained_brute(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    tapped(&mut g, id);
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.obj(id).tapped && !h.obj(id).tapped);
}

#[inline(never)]
fn verify_chimeric_egg(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 3);
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (6, 6));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    z.gain(id, Trample);
}

#[inline(never)]
fn verify_cid_freeflier_pilot(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[3];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_city_of_shadows(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "STORAGE", 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_clever_conjurer(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    tapped(&mut g, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(z.paid.obj(t).tapped && !h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_cloudseeder(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Faerie", Some((1, 1)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_coffin_puppets(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |f| {
        f["start"]["phase"] = json!("upkeep");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    moved(h, id, Battlefield);
}

#[inline(never)]
fn verify_commissar_severina_raine(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 2);
    z.draw(A, 1);
}

#[inline(never)]
fn verify_conclave_guildmage(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.gain(field(&g, A, "Rumbling Baloth"), Trample);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.tokens(A, 1, "Elf", Some((2, 2)), false, &[Vigilance]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_cori_mountain_monastery(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        front(f, "Memnite");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let j = moved(h, *g.player(A).library.last().unwrap(), Exile);
    assert!(h
        .legal_actions_of_card(A, j)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. })));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_cranial_plating(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert_eq!(h.obj(id).attached_to, Some(t));
}

#[inline(never)]
fn verify_crimson_hellkite(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 2);
    let h = &z.after;
    assert_eq!(h.obj(t).damage, 2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_crookclaw_elder(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 1, Some(O(t)), 0);
    z.gain(t, Flying);
}

#[inline(never)]
fn verify_cryogen_relic(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    tapped(&mut g, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "STUN", 1);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_cryptbreaker(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
    });
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Zombie", Some((2, 2)), false, &[]);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
    });
    let z = activate(&g, id, 1, None, 0);
    z.draw(A, 1);
    z.life(A, -1);
}

#[inline(never)]
fn verify_cryptic_caves(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_cryptic_gateway(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).hand.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
}

#[inline(never)]
fn verify_cyclopean_titan(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
    moved(h, id, Hand);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_d_vana_tendi_optimistic_ensign(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    tapped(&mut g, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(z.paid.obj(t).tapped && !h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.mill(A, 1);
}

#[inline(never)]
fn verify_daniels_temporal_agent(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 2);
}

#[inline(never)]
fn verify_dauthi_cutthroat(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Dauthi Slayer");
    });
    let t = field(&g, A, "Dauthi Slayer");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_davriel_rogue_shadowmage(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "LOYALTY", 1);
    let z = activate(&g, id, 0, Some(P(B)), 0);
    let h = &z.after;
    assert_eq!(z.paid.player(B).hand.len(), h.player(B).hand.len() + 1);
    assert_eq!(
        z.paid.player(B).graveyard.len() + 1,
        h.player(B).graveyard.len()
    );
}

#[inline(never)]
fn verify_death_tyrant(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let j = moved(h, id, Battlefield);
    assert!(h.obj(j).tapped);
}

#[inline(never)]
fn verify_deep_dish_pizza(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 3);
    z.draw(A, 3);
    z.life(B, -3);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_defender_en_vec(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "FADE", 1);
    let z = activate(&g, id, 0, Some(P(A)), 0);
    let h = &z.after;
    let mut next = h.clone();
    let shock = next.create_card(A, db.get("Shock").unwrap(), Hand);
    next.refresh();
    go(&mut next, Action::cast(shock, vec![P(A)]));
    settle(&mut next);
    assert_eq!(h.player(A).life - next.player(A).life, 0);
}

#[inline(never)]
fn verify_diamond_kaleidoscope(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Prism", Some((0, 1)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_dimension_x_pizzasaur(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 3);
    z.life(B, -3);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_dina_essence_brewer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["battlefield"]
            .as_array_mut()
            .unwrap()
            .drain(1..5);
    });
    let z = activate(&g, id, 0, Some(O(id)), 0);
    moved(&z.paid, field(&g, A, "Runeclaw Bear"), Graveyard);
    z.draw(A, 1);
    z.life(A, 2);
    z.counters(id, "P1P1", 2);
}

#[inline(never)]
fn verify_dr_madison_li(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    g.dev(DevOp::PlayerCounters {
        player: A,
        kind: kind("ENERGY"),
        delta: 12,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 1, 0);
    z.gain(t, Trample);
    z.gain(t, Haste);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    g.dev(DevOp::PlayerCounters {
        player: A,
        kind: kind("ENERGY"),
        delta: 12,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 1, None, 0);
    z.draw(A, 1);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[3];
    g.dev(DevOp::PlayerCounters {
        player: A,
        kind: kind("ENERGY"),
        delta: 12,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 2, Some(O(t)), 0);
    let h = &z.after;
    let j = moved(h, t, Battlefield);
    assert!(h.obj(j).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_dragon_s_herald(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Walking Corpse");
        plus(f, 0, "battlefield", "Raging Goblin");
        plus(f, 0, "library", "Hellkite Overlord");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).library.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
    assert_eq!(
        z.paid.player(A).graveyard.len(),
        g.player(A).graveyard.len() + 3
    );
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_dragon_s_hoard(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "GOLD", 1);
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_dragonbroods_relic(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Dragon", Some((4, 4)), false, &[Flying, Lifelink]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_dragonsguard_elite(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "P1P1", 2);
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", count(&z.paid, id, "P1P1"));
}

#[inline(never)]
fn verify_drake_hatcher(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "INCUBATION", 3);
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Drake", Some((2, 2)), false, &[Flying]);
}

#[inline(never)]
fn verify_drakestown_forgotten(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "fresh", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "P1P1", 3);
    seed(&mut g, id, "P1P1", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, -1, -1);
}

#[inline(never)]
fn verify_dread_defiler(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["graveyard"] = json!(["Walking Corpse"]);
    });
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -2);
    moved(&z.paid, g.player(A).graveyard[0], Exile);
}

#[inline(never)]
fn verify_drey_keeper(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.body(field(&g, A, "Universal Automaton"), 1, 0);
    z.gain(field(&g, A, "Universal Automaton"), Menace);
}

#[inline(never)]
fn verify_dutiful_knowledge_seeker(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Library);
}

#[inline(never)]
fn verify_eater_of_hope(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    regen(h, db, id);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 1, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
}

#[inline(never)]
fn verify_elaborate_firecannon(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_elder_arthur_maxson(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.gain(id, Indestructible);
}

#[inline(never)]
fn verify_electric_seaweed(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_elvish_clancaller(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "library", "Elvish Clancaller");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z
        .paid
        .player(A)
        .library
        .iter()
        .any(|&i| g.obj(i).card.name == n
            && h.obj(i)
                .moved_to
                .is_some_and(|j| h.obj(j).zone == Battlefield)));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_embalmer_s_tools(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.mill(B, 1);
}

#[inline(never)]
fn verify_emerald_collector(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (4, 4));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
}

#[inline(never)]
fn verify_ensign_harry_kim_operations(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let bear = field(&g, A, "Runeclaw Bear");
    seed(&mut g, bear, "P1P1", 2);
    seed(&mut g, bear, "CHARGE", 1);
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
}

#[inline(never)]
fn verify_ent_draught_basin(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Runeclaw Bear");
    let z = activate(&g, id, 0, Some(O(t)), 2);
    z.counters(t, "P1P1", 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_era_of_innovation(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    g.dev(DevOp::PlayerCounters {
        player: A,
        kind: kind("ENERGY"),
        delta: 12,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 3);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_esquire_of_the_king(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.body(field(&g, A, "Rumbling Baloth"), 1, 1);
    if n == "Shefet Dunes" {
        assert_eq!(z.paid.obj(z.paid.obj(id).moved_to.unwrap()).zone, Graveyard);
    } else {
        assert!(z.paid.obj(id).tapped);
    }
}

#[inline(never)]
fn verify_etched_monstrosity(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "M1M1", 5);
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.draw(B, 3);
}

#[inline(never)]
fn verify_ethereal_champion(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let mut next = h.clone();
    let shock = next.create_card(A, db.get("Shock").unwrap(), Hand);
    next.refresh();
    go(&mut next, Action::cast(shock, vec![O(id)]));
    settle(&mut next);
    assert_eq!(next.obj(id).damage, 1);
    assert!(next.battlefield.contains(&id));
}

#[inline(never)]
fn verify_etherium_pteramander(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", 4);
}

#[inline(never)]
fn verify_expanding_ooze(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", 1);
}

#[inline(never)]
fn verify_eye_of_ugin(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z
        .paid
        .player(A)
        .library
        .iter()
        .any(|&i| h.obj(i).moved_to.is_some_and(|j| h.obj(j).zone == Hand)));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_fabrication_foundry(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[3];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Battlefield);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_faerie_conclave(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (2, 1));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    z.gain(id, Flying);
}

#[inline(never)]
fn verify_fell_shepherd(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, -2, -2);
}

#[inline(never)]
fn verify_feral_appetite(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Exile);
    z.tokens(A, 1, "Pest", Some((1, 1)), false, &[]);
}

#[inline(never)]
fn verify_festercreep(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "fresh", |_| {});
    seed(&mut g, id, "P1P1", 3);
    seed(&mut g, id, "P1P1", 1);
    let z = activate(&g, id, 0, None, 0);
    z.body(field(&g, B, "Rumbling Baloth"), -1, -1);
}

#[inline(never)]
fn verify_fiend_of_the_shadows(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    regen(h, db, id);
}

#[inline(never)]
fn verify_firemind_s_research(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 2);
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 5);
    let z = activate(&g, id, 1, Some(P(B)), 0);
    z.life(B, -5);
}

#[inline(never)]
fn verify_first_little_pig(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Bone Saw");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Exile);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_five_alarm_fire(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "BLAZE", 5);
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -5);
}

#[inline(never)]
fn verify_flamestick_courier(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 2, 2);
    z.gain(t, Haste);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_flamewright(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Wall of Wood");
    });
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Construct", Some((1, 1)), false, &[Defender]);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Wall of Wood");
    });
    let z = activate(&g, id, 1, Some(P(B)), 0);
    z.life(B, -1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_forbidding_watchtower(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (1, 5));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
}

#[inline(never)]
fn verify_forensic_researcher(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Runeclaw Bear");
    tapped(&mut g, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(z.paid.obj(t).tapped && !h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 1, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_foul_roads(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Pilot", Some((1, 1)), false, &[]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_found_footage(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let v = &g.player(A).library;
    for &c in v.iter().rev().take(2) {
        moved(h, c, Graveyard);
    }
    moved(h, v[v.len() - 3], Hand);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_freyalise_s_charm(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    moved(h, id, Hand);
}

#[inline(never)]
fn verify_frightshroud_courier(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 2, 2);
    z.gain(t, Fear);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_frost_augur(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Snow-Covered Forest");
        front(f, "Snow-Covered Forest");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let top = &z.paid.player(A).library;
    let found = top
        .iter()
        .rev()
        .take(1)
        .filter(|&&c| h.obj(c).moved_to.is_some_and(|j| h.obj(j).zone == Hand))
        .count();
    assert_eq!(found, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_full_moon_s_rise(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    regen(h, db, field(&g, A, "Universal Automaton"));
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_fungal_plots(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
    });
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Saproling", Some((1, 1)), false, &[]);
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
    });
    let z = activate(&g, id, 1, None, 0);
    z.life(A, 2);
    z.draw(A, 1);
}

#[inline(never)]
fn verify_furnace_strider(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Runeclaw Bear");
    seed(&mut g, id, "OIL", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.gain(t, Haste);
}

#[inline(never)]
fn verify_geth_lord_of_the_vault(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(B).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 2);
    let h = &z.after;
    let j = moved(h, t, Battlefield);
    assert!(h.obj(j).tapped);
    z.mill(B, 2);
}

#[inline(never)]
fn verify_ghitu_encampment(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (2, 1));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    z.gain(id, FirstStrike);
}

#[inline(never)]
fn verify_ghost_lit_drifter(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.gain(t, Flying);
    let (g, id) = fixture(db, n, "hand", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 1, Some(O(t)), 2);
    z.gain(t, Flying);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_gilded_goose(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Food", None, false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_gingerbehemoth(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 6);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_gitaxian_raptor(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "OIL", 1);
    let z = activate(&g, id, 0, None, 0);
    z.body(id, 1, -1);
}

#[inline(never)]
fn verify_glassblower_s_puzzleknot(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(
        h.player(A).library[..2],
        z.paid.player(A).library[z.paid.player(A).library.len() - 2..]
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
    );
    assert_eq!(h.player_counter(A, &kind("ENERGY")), 2);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_glint_hawk_idol(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (2, 2));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    z.gain(id, Flying);
}

#[inline(never)]
fn verify_glistener_seer(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "OIL", 1);
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(
        h.player(A).library[..1],
        z.paid.player(A).library[z.paid.player(A).library.len() - 1..]
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
    );
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_gluttonous_troll(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.body(id, 2, 2);
}

#[inline(never)]
fn verify_gnottvold_slumbermound(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Forest");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    z.tokens(A, 1, "Troll", Some((4, 4)), false, &[Trample]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_godtoucher(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Colossal Dreadmaw");
    });
    let t = field(&g, A, "Colossal Dreadmaw");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    let mut next = h.clone();
    let shock = next.create_card(A, db.get("Shock").unwrap(), Hand);
    next.refresh();
    go(&mut next, Action::cast(shock, vec![O(t)]));
    settle(&mut next);
    assert_eq!(next.obj(t).damage, 0);
    assert!(next.battlefield.contains(&t));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_golgari_grave_troll(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "fresh", |_| {});
    seed(&mut g, id, "P1P1", 1);
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    regen(h, db, id);
}

#[inline(never)]
fn verify_gonti_s_aether_heart(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    g.dev(DevOp::PlayerCounters {
        player: A,
        kind: kind("ENERGY"),
        delta: 12,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let mut next = h.clone();
    until(&mut next, |g| {
        g.turn > h.turn && g.step == Step::Main1 && quiet(g)
    });
    assert_eq!(next.active, A);
}

#[inline(never)]
fn verify_goro_goro_and_satoru(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.gain(field(&g, A, "Rumbling Baloth"), Haste);
}

#[inline(never)]
fn verify_greasewrench_goblin(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(h.player(A).graveyard.len(), g.player(A).graveyard.len() + 2);
    z.draw(A, 2);
    z.counters(id, "P1P1", 1);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_great_hall_of_starnheim(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Angel", Some((4, 4)), false, &[Flying, Vigilance]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_greta_sweettooth_scourge(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Eriette's Tempting Apple");
    });
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "P1P1", 1);
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Eriette's Tempting Apple");
    });
    let z = activate(&g, id, 1, None, 0);
    z.draw(A, 1);
    z.life(A, -1);
}

#[inline(never)]
fn verify_grim_poppet(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "M1M1", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "M1M1", 1);
}

#[inline(never)]
fn verify_grove_of_the_guardian(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Elemental", Some((8, 8)), false, &[Vigilance]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_gyome_master_chef(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Carrot Cake");
    });
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    z.gain(t, Indestructible);
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
}

#[inline(never)]
fn verify_hall_of_oracles(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let shock = g.player(A).hand[3];
    go(&mut g, Action::cast(shock, vec![P(B)]));
    settle(&mut g);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "P1P1", 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_hallowed_ground(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Forest");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
}

#[inline(never)]
fn verify_hammer_of_purphoros(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Golem", Some((3, 3)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_haven_of_the_spirit_dragon(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "graveyard", "Shivan Dragon");
    });
    let t = *g.player(A).graveyard.last().unwrap();
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_havengul_runebinder(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Zombie", Some((3, 3)), false, &[]);
    z.counters(field(&g, A, "Universal Automaton"), "P1P1", 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_hearthcage_giant(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Hill Giant");
    });
    let t = field(&g, A, "Hill Giant");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 3, 1);
}

#[inline(never)]
fn verify_hecatomb(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -1);
}

#[inline(never)]
fn verify_heidar_rimewind_master(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Snow-Covered Forest");
        plus(f, 0, "battlefield", "Snow-Covered Forest");
        plus(f, 0, "battlefield", "Snow-Covered Forest");
        plus(f, 0, "battlefield", "Snow-Covered Forest");
    });
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_heretic_s_punishment(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.mill(A, 3);
    z.life(B, -3);
}

#[inline(never)]
fn verify_heroes_bane(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "fresh", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", pt(&z.paid, id).0);
}

#[inline(never)]
fn verify_heron_blessed_geist(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |f| {
        plus(f, 0, "battlefield", "Exploration");
    });
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 2, "Spirit", Some((1, 1)), false, &[Flying]);
}

#[inline(never)]
fn verify_hissing_quagmire(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (2, 2));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    z.gain(id, Deathtouch);
}

#[inline(never)]
fn verify_hiveheart_shaman(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Insect", Some((6, 6)), false, &[]);
}

#[inline(never)]
fn verify_hobbit_hole(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).library.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_holy_justiciar(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Walking Corpse");
    });
    let t = field(&g, A, "Walking Corpse");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
    moved(h, t, Exile);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_hopeful_vigil(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    moved(h, id, Graveyard);
    assert_eq!(
        h.player(A).library[..2],
        z.paid.player(A).library[z.paid.player(A).library.len() - 2..]
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
    );
}

#[inline(never)]
fn verify_hornet_cannon(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Insect", Some((1, 1)), false, &[Flying, Haste]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_horror_of_horrors(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Walking Corpse");
    });
    let t = field(&g, A, "Walking Corpse");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    regen(h, db, t);
}

#[inline(never)]
fn verify_hovel_hurler(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Runeclaw Bear");
    seed(&mut g, id, "P1P1", 2);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 1, 0);
    z.gain(t, Flying);
}

#[inline(never)]
fn verify_human_torch_johnny_storm(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.counters(id, "P1P1", 3);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_hunter_of_eyeblights(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, t, "P1P1", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_icatian_javelineers(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "JAVELIN", 1);
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_ignis_scientia(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Exile);
    z.tokens(A, 1, "Food", None, false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_in_the_trenches(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Exile);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_incubation_sac(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "OIL", 1);
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Phyrexian", Some((3, 3)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_ingenuity_engine(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Bone Saw");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_inkmoth_nexus(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (1, 1));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    z.gain(id, Flying);
    z.gain(id, Infect);
}

#[inline(never)]
fn verify_ion_storm(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let bear = field(&g, A, "Runeclaw Bear");
    seed(&mut g, bear, "P1P1", 2);
    seed(&mut g, bear, "CHARGE", 1);
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -2);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let bear = field(&g, A, "Runeclaw Bear");
    seed(&mut g, bear, "P1P1", 2);
    seed(&mut g, bear, "CHARGE", 1);
    let z = activate(&g, id, 1, Some(P(B)), 0);
    z.life(B, -2);
}

#[inline(never)]
fn verify_ior_ruin_expedition(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "QUEST", 3);
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 2);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_ishkanah_grafwidow(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -2);
}

#[inline(never)]
fn verify_izoni_thousand_eyed(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 1);
    z.draw(A, 1);
}

#[inline(never)]
fn verify_jack_o_lantern(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Exile);
    z.draw(A, 1);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_jan_jansen_chaos_crafter(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 2, "Treasure", None, false, &[]);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.tokens(A, 2, "Construct", Some((1, 1)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_jeskai_monument(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 2, "Bird", Some((1, 1)), false, &[Flying]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_jet_collector(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 2);
    let h = &z.after;
    moved(h, t, Battlefield);
}

#[inline(never)]
fn verify_jhoira_ageless_innovator(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.counters(id, "INGENUITY", 2);
    assert!(z.paid.player(A).hand.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_jiang_yanggu_wildcrafter(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "LOYALTY", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "P1P1", 1);
}

#[inline(never)]
fn verify_jolting_merfolk(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "FADE", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
}

#[inline(never)]
fn verify_junk_golem(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "fresh", |_| {});
    seed(&mut g, id, "P1P1", 3);
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", 1);
}

#[inline(never)]
fn verify_junkyard_genius(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.body(field(&g, A, "Rumbling Baloth"), 1, 0);
    z.gain(field(&g, A, "Rumbling Baloth"), Menace);
    z.gain(field(&g, A, "Rumbling Baloth"), Haste);
}

#[inline(never)]
fn verify_kamahl_fist_of_krosa(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Forest");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert_eq!(pt(h, t), (1, 1));
    assert_ne!(h.card_view(t).power, z.paid.card_view(t).power);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.body(field(&g, A, "Rumbling Baloth"), 3, 3);
    z.gain(field(&g, A, "Rumbling Baloth"), Trample);
}

#[inline(never)]
fn verify_keen_buccaneer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.draw(A, 1);
    assert_eq!(
        z.paid.player(A).graveyard.len() + 1,
        h.player(A).graveyard.len()
    );
    z.counters(id, "P1P1", 1);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_keening_stone(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.mill(B, 2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_keeper_of_the_mind(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["hand"] = json!([]);
    });
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.draw(A, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_keldon_megaliths(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["hand"] = json!([]);
    });
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_kessig_wolfrider(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Wolf", Some((3, 2)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_khalni_heart_expedition(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "QUEST", 3);
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).library.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_kirk_commanding_officer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Bone Saw");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
}

#[inline(never)]
fn verify_kishla_village(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.mill(A, 2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_knight_of_the_last_breath(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Spirit", Some((1, 1)), false, &[Flying]);
}

#[inline(never)]
fn verify_korlash_heir_to_blackblade(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "hand", n);
        for _ in 0..2 {
            plus(f, 0, "library", "Swamp");
        }
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    regen(h, db, id);
    let (g, id) = fixture(db, n, "hand", |f| {
        plus(f, 0, "hand", n);
        for _ in 0..2 {
            plus(f, 0, "library", "Swamp");
        }
    });
    let z = activate(&g, id, 1, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).library.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
}

#[inline(never)]
fn verify_korozda_guildmage(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 1, 1);
    z.gain(t, Intimidate);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    let victim = g
        .battlefield
        .iter()
        .copied()
        .find(|&c| z.paid.obj(c).moved_to.is_some())
        .unwrap();
    moved(&z.paid, victim, Graveyard);
    z.tokens(
        A,
        pt(&g, victim).1 as usize,
        "Saproling",
        Some((1, 1)),
        false,
        &[],
    );
}

#[inline(never)]
fn verify_krosan_restorer(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Forest");
    tapped(&mut g, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(z.paid.obj(t).tapped && !h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Forest");
    tapped(&mut g, t);
    let z = activate(&g, id, 1, Some(O(t)), 0);
    let h = &z.after;
    assert!(z.paid.obj(t).tapped && !h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_krosan_warchief(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    regen(h, db, t);
}

#[inline(never)]
fn verify_krovikan_sorcerer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    let h = &z.after;
    assert_eq!(
        z.paid.player(A).library.len(),
        h.player(A).library.len() + 2
    );
    assert_eq!(z.paid.player(A).hand.len() + 1, h.player(A).hand.len());
    assert_eq!(
        z.paid.player(A).graveyard.len() + 1,
        h.player(A).graveyard.len()
    );
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_kyscu_drake(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Spitting Drake");
        plus(f, 0, "library", "Viashivan Dragon");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.body(id, 0, 1);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Spitting Drake");
        plus(f, 0, "library", "Viashivan Dragon");
    });
    let z = activate(&g, id, 1, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).library.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_leechridden_swamp(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Walking Corpse");
        plus(f, 0, "battlefield", "Walking Corpse");
    });
    let z = activate(&g, id, 0, None, 0);
    z.life(B, -1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_legacy_weapon(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Exile);
}

#[inline(never)]
fn verify_legion_guildmage(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(B, -3);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 1, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_leonardo_leader_in_blue(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.gain(id, FirstStrike);
}

#[inline(never)]
fn verify_leonardo_the_balance(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.gain(field(&g, A, "Rumbling Baloth"), Menace);
    z.gain(field(&g, A, "Rumbling Baloth"), Trample);
    z.gain(field(&g, A, "Rumbling Baloth"), Lifelink);
}

#[inline(never)]
fn verify_liliana_the_faultless(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Runeclaw Bear");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.gain(t, Hexproof);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_living_library(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Library);
}

#[inline(never)]
fn verify_lluwen_imperfect_naturalist(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 3, "Worm", Some((1, 1)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_loot_exuberant_explorer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "library", "Memnite");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let top = &z.paid.player(A).library;
    let found = top
        .iter()
        .rev()
        .take(6)
        .filter(|&&c| {
            h.obj(c)
                .moved_to
                .is_some_and(|j| h.obj(j).zone == Battlefield)
        })
        .count();
    assert_eq!(found, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_lord_of_the_forsaken(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.mill(B, 3);
}

#[inline(never)]
fn verify_lore_weaver(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.draw(B, 2);
}

#[inline(never)]
fn verify_lumbering_falls(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (3, 3));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    z.gain(id, Hexproof);
}

#[inline(never)]
fn verify_lupinflower_village(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        front(f, "Universal Automaton");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let top = &z.paid.player(A).library;
    let found = top
        .iter()
        .rev()
        .take(6)
        .filter(|&&c| h.obj(c).moved_to.is_some_and(|j| h.obj(j).zone == Hand))
        .count();
    assert_eq!(found, 1);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_lychguard(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "graveyard", "Ardenn, Intrepid Archaeologist");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    moved(h, *g.player(A).graveyard.last().unwrap(), Hand);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_lyna_veil_of_vengeance(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "SHADOW", 1);
}

#[inline(never)]
fn verify_magitek_infantry(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "library", "Magitek Infantry");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z
        .paid
        .player(A)
        .library
        .iter()
        .any(|&i| g.obj(i).card.name == n
            && h.obj(i)
                .moved_to
                .is_some_and(|j| h.obj(j).zone == Battlefield)));
}

#[inline(never)]
fn verify_magma_mine(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "PRESSURE", 2);
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "PRESSURE", 1);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "PRESSURE", 2);
    let z = activate(&g, id, 1, Some(P(B)), 0);
    z.life(B, -2);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_major_teroh(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for p in 0..2 {
            plus(f, p, "battlefield", "Walking Corpse");
        }
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    for p in [A, B] {
        moved(h, field(&g, p, "Walking Corpse"), Exile);
        assert!(h.battlefield.contains(&field(&g, p, "Rumbling Baloth")));
    }
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_mardu_monument(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 3, "Warrior", Some((1, 1)), false, &[Menace, Haste]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_marrow_gnawer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Rat", Some((1, 1)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_marshal_of_zhalfir(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_matoc_lavamancer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert_eq!(h.obj(t).damage, 2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_matopi_golem(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let res = regen(h, db, id);
    assert_eq!(count(&res, id, "M1M1"), 1);
}

#[inline(never)]
fn verify_mercadian_lift(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "WINCH", 1);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).hand.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_meria_scholar_of_antiquity(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        front(f, "Memnite");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let j = moved(h, *g.player(A).library.last().unwrap(), Exile);
    assert!(h
        .legal_actions_of_card(A, j)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. })));
}

#[inline(never)]
fn verify_metalwork_colossus(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    moved(h, id, Hand);
}

#[inline(never)]
fn verify_minamo_school_at_water_s_edge(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Ardenn, Intrepid Archaeologist");
    });
    let t = field(&g, A, "Ardenn, Intrepid Archaeologist");
    tapped(&mut g, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(z.paid.obj(t).tapped && !h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_mindless_automaton(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "fresh", |_| {});
    seed(&mut g, id, "P1P1", 3);
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", 1);
    let (mut g, id) = fixture(db, n, "fresh", |_| {});
    seed(&mut g, id, "P1P1", 3);
    seed(&mut g, id, "P1P1", 2);
    let z = activate(&g, id, 1, None, 0);
    z.draw(A, 1);
}

#[inline(never)]
fn verify_mindwrack_liege(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "hand", "Wind Drake");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).hand.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
}

#[inline(never)]
fn verify_minion_of_leshrac(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_minsc_beloved_ranger(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 2);
    let h = &z.after;
    assert_eq!(pt(h, t), (2, 2));
    assert_ne!(h.card_view(t).power, z.paid.card_view(t).power);
}

#[inline(never)]
fn verify_misery_s_shadow(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.body(id, 1, 1);
}

#[inline(never)]
fn verify_mishra_s_factory(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (2, 2));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 1, Some(O(t)), 0);
    z.body(t, 1, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_mistveil_plains(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Savannah Lions");
        plus(f, 0, "battlefield", "Savannah Lions");
    });
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Library);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_mobilization(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Soldier", Some((1, 1)), false, &[]);
}

#[inline(never)]
fn verify_mobilized_district(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (3, 3));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    z.gain(id, Vigilance);
}

#[inline(never)]
fn verify_molten_hydra(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "P1P1", 2);
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", 1);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "P1P1", 2);
    let z = activate(&g, id, 1, Some(P(B)), 0);
    z.life(B, -2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_monoskelion(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "P1P1", 1);
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -1);
}

#[inline(never)]
fn verify_monumental_henge(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "library", "Bone Saw");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let top = &z.paid.player(A).library;
    let found = top
        .iter()
        .rev()
        .take(5)
        .filter(|&&c| h.obj(c).moved_to.is_some_and(|j| h.obj(j).zone == Hand))
        .count();
    assert_eq!(found, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_moonlit_lamenter(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "P1P1", 2);
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
}

#[inline(never)]
fn verify_moonsnare_prototype(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "hand", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Library);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_mudflat_village(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "graveyard", "Universal Automaton");
    });
    let t = *g.player(A).graveyard.last().unwrap();
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_myr_reservoir(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "graveyard", "Universal Automaton");
    });
    let t = *g.player(A).graveyard.last().unwrap();
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_myr_turbine(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
        plus(f, 0, "battlefield", "Universal Automaton");
        plus(f, 0, "battlefield", "Universal Automaton");
        plus(f, 0, "battlefield", "Universal Automaton");
        plus(f, 0, "battlefield", "Universal Automaton");
        plus(f, 0, "library", "Universal Automaton");
    });
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Myr", Some((1, 1)), false, &[]);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
        plus(f, 0, "battlefield", "Universal Automaton");
        plus(f, 0, "battlefield", "Universal Automaton");
        plus(f, 0, "battlefield", "Universal Automaton");
        plus(f, 0, "battlefield", "Universal Automaton");
        plus(f, 0, "library", "Universal Automaton");
    });
    let z = activate(&g, id, 1, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).library.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_narfi_betrayer_king(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |f| {
        plus(f, 0, "battlefield", "Snow-Covered Forest");
        plus(f, 0, "battlefield", "Snow-Covered Forest");
        plus(f, 0, "battlefield", "Snow-Covered Forest");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let j = moved(h, id, Battlefield);
    assert!(h.obj(j).tapped);
}

#[inline(never)]
fn verify_necrogen_censer(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 1);
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_necropolis(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["graveyard"] = json!(["Walking Corpse"]);
    });
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P0P1", 2);
    moved(&z.paid, g.player(A).graveyard[0], Exile);
}

#[inline(never)]
fn verify_needle_spires(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (2, 1));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    z.gain(id, DoubleStrike);
}

#[inline(never)]
fn verify_nemata_grove_guardian(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
    });
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Saproling", Some((1, 1)), false, &[]);
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
    });
    let z = activate(&g, id, 1, None, 0);
    let h = &z.after;
    z.body(field(h, A, "Universal Automaton"), 1, 1);
}

#[inline(never)]
fn verify_nephalia_moondrakes(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.gain(field(&g, A, "Rumbling Baloth"), Flying);
}

#[inline(never)]
fn verify_nihilistic_glee(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -1);
    z.life(A, 1);
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["hand"] = json!([]);
    });
    let z = activate(&g, id, 1, None, 0);
    z.draw(A, 1);
}

#[inline(never)]
fn verify_nivea_beloved_battlemage(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Angel", Some((6, 6)), false, &[]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_nivix_aerie_of_the_firemind(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        front(f, "Shock");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let j = moved(h, *g.player(A).library.last().unwrap(), Exile);
    assert!(h
        .legal_actions_of_card(A, j)
        .iter()
        .any(|a| matches!(a, Action::Cast { .. })));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_norn_s_wellspring(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "OIL", 2);
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_novijen_sages(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "fresh", |_| {});
    let bear = field(&g, A, "Runeclaw Bear");
    seed(&mut g, bear, "P1P1", 2);
    seed(&mut g, bear, "CHARGE", 1);
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
}

#[inline(never)]
fn verify_nylea_god_of_the_hunt(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 2, 2);
}

#[inline(never)]
fn verify_nyxborn_behemoth(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Exploration");
    });
    let z = activate(&g, id, 0, None, 0);
    z.gain(id, Indestructible);
}

#[inline(never)]
fn verify_ob_nixilis_the_hate_twisted(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "LOYALTY", 2);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    z.draw(B, 2);
}

#[inline(never)]
fn verify_orazca_relic(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 3);
    z.draw(A, 1);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_origin_spellbomb(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Myr", Some((1, 1)), false, &[]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_orochi_hatchery(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 2);
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 2, "Snake", Some((1, 1)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_osai_vultures(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CARRION", 2);
    let z = activate(&g, id, 0, None, 0);
    z.body(id, 1, 1);
}

#[inline(never)]
fn verify_outpace_oblivion(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, -2);
    z.life(B, -2);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_paladin_danse_steel_maverick(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.gain(field(&g, A, "Universal Automaton"), Indestructible);
}

#[inline(never)]
fn verify_palliation_accord(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "PALLIATION", 1);
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let mut next = h.clone();
    let shock = next.create_card(A, db.get("Shock").unwrap(), Hand);
    next.refresh();
    go(&mut next, Action::cast(shock, vec![P(A)]));
    settle(&mut next);
    assert_eq!(h.player(A).life - next.player(A).life, 1);
}

#[inline(never)]
fn verify_pallid_mycoderm(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
    });
    seed(&mut g, id, "SPORE", 3);
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Saproling", Some((1, 1)), false, &[]);
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
    });
    let z = activate(&g, id, 1, None, 0);
    let h = &z.after;
    z.body(field(h, A, "Universal Automaton"), 1, 1);
}

#[inline(never)]
fn verify_paragon_of_open_graves(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Walking Corpse");
    });
    let t = field(&g, A, "Walking Corpse");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.gain(t, Deathtouch);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_pashalik_mons(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 2, "Goblin", Some((1, 1)), false, &[]);
}

#[inline(never)]
fn verify_pearl_collector(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.gain(t, Lifelink);
}

#[inline(never)]
fn verify_peema_trailblazer(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    g.dev(DevOp::PlayerCounters {
        player: A,
        kind: kind("ENERGY"),
        delta: 12,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.counters(id, "P1P1", 2);
    let power = h
        .battlefield
        .iter()
        .copied()
        .filter(|&c| h.obj(c).controller == A)
        .filter_map(|c| h.card_view(c).power)
        .max()
        .unwrap();
    z.draw(A, power as usize);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_pernicious_deed(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 2);
    let h = &z.after;
    for p in [A, B] {
        moved(h, field(&g, p, "Bone Saw"), Graveyard);
        assert!(h.battlefield.contains(&field(&g, p, "Rumbling Baloth")));
    }
    moved(h, field(&g, A, "Runeclaw Bear"), Graveyard);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_phantom_nantuko(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "fresh", |_| {});
    seed(&mut g, id, "P1P1", 3);
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_phoenix_of_ash(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.body(id, 2, 0);
}

#[inline(never)]
fn verify_pictures_of_spider_man(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Treasure", None, false, &[]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_polis_crusher(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", 3);
}

#[inline(never)]
fn verify_potioner_s_trove(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let shock = g.player(A).hand[3];
    go(&mut g, Action::cast(shock, vec![P(B)]));
    settle(&mut g);
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_predation_steward(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "OIL", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 2, 2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_pride_sovereign(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 2, "Cat", Some((1, 1)), false, &[Lifelink]);
}

#[inline(never)]
fn verify_priest_of_the_wakening_sun(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "library", "Colossal Dreadmaw");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z
        .paid
        .player(A)
        .library
        .iter()
        .any(|&i| h.obj(i).moved_to.is_some_and(|j| h.obj(j).zone == Hand)));
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_proft_sinister_mastermind(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "hand", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, -3, -1);
}

#[inline(never)]
fn verify_psychic_frog(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", 1);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.gain(id, Flying);
}

#[inline(never)]
fn verify_pyrohemia(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.life(A, -1);
    z.life(B, -1);
    assert_eq!(h.obj(field(&g, A, "Rumbling Baloth")).damage, 1);
    assert_eq!(h.obj(field(&g, B, "Rumbling Baloth")).damage, 1);
}

#[inline(never)]
fn verify_qala_ajani_s_pridemate(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 1);
}

#[inline(never)]
fn verify_qiqirn_merchant(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.draw(A, 1);
    assert_eq!(
        z.paid.player(A).graveyard.len() + 1,
        h.player(A).graveyard.len()
    );
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.draw(A, 3);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_quest_for_ancient_secrets(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "QUEST", 5);
    let z = activate(&g, id, 0, Some(P(B)), 0);
    let h = &z.after;
    for &c in &g.player(B).graveyard {
        moved(h, c, Library);
    }
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_quest_for_the_gemblades(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "QUEST", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "P1P1", 4);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_rakdos_guildmage(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, -2, -2);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.tokens(A, 1, "Goblin", Some((2, 1)), false, &[Haste]);
}

#[inline(never)]
fn verify_raul_trouble_shooter(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.mill(A, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_relic_amulet(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "CHARGE", 2);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert_eq!(h.obj(t).damage, 2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_restless_ridgeline(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (3, 4));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
}

#[inline(never)]
fn verify_resurrected_cultist(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    moved(h, id, Battlefield);
}

#[inline(never)]
fn verify_retrofitter_foundry(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    tapped(&mut g, id);
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.obj(id).tapped && !h.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.tokens(A, 1, "Servo", Some((1, 1)), false, &[]);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 2, None, 0);
    z.tokens(A, 1, "Thopter", Some((1, 1)), false, &[Flying]);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 3, None, 0);
    z.tokens(A, 1, "Construct", Some((4, 4)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_return_of_the_mole_man(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 7, "Minion", Some((1, 1)), false, &[]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_rhonas_the_indomitable(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 2, 0);
    z.gain(t, Trample);
}

#[inline(never)]
fn verify_rotwidow_pack(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Spider", Some((1, 2)), false, &[Reach]);
    z.life(B, -3);
}

#[inline(never)]
fn verify_ruby_collector(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.body(field(&g, A, "Rumbling Baloth"), 1, 0);
}

#[inline(never)]
fn verify_runehorn_hellkite(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    for p in [A, B] {
        for &c in &z.paid.player(p).hand {
            moved(h, c, Graveyard);
        }
        z.draw(p, 7);
    }
}

#[inline(never)]
fn verify_rustvine_cultivator(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "OIL", 1);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Forest");
    seed(&mut g, id, "OIL", 1);
    tapped(&mut g, t);
    let z = activate(&g, id, 1, Some(O(t)), 0);
    let h = &z.after;
    assert!(z.paid.obj(t).tapped && !h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_samut_tyrant_smasher(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "LOYALTY", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    z.body(t, 2, 1);
    z.gain(t, Haste);
    assert_eq!(
        h.player(A).library[..1],
        z.paid.player(A).library[z.paid.player(A).library.len() - 1..]
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
    );
}

#[inline(never)]
fn verify_samwise_gamgee(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Carrot Cake");
        plus(f, 0, "battlefield", "Carrot Cake");
        plus(f, 0, "battlefield", "Carrot Cake");
    });
    let t = g.player(A).graveyard[3];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
}

#[inline(never)]
fn verify_sanctuary_lockdown(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
    });
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
}

#[inline(never)]
fn verify_sanctum_of_tranquil_light(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
}

#[inline(never)]
fn verify_sandman_shifting_scoundrel(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let t = g.player(A).graveyard[2];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    let j = moved(h, t, Battlefield);
    assert!(h.obj(j).tapped);
    let j = moved(h, id, Battlefield);
    assert!(h.obj(j).tapped);
}

#[inline(never)]
fn verify_sanguine_spy(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.mill(A, 1);
}

#[inline(never)]
fn verify_saradoc_master_of_buckland(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..5 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
    });
    let z = activate(&g, id, 0, None, 0);
    z.body(id, 2, 0);
    z.gain(id, Lifelink);
}

#[inline(never)]
fn verify_saryth_the_viper_s_fang(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Runeclaw Bear");
    tapped(&mut g, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(z.paid.obj(t).tapped && !h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_savage_thallid(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "SPORE", 3);
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Saproling", Some((1, 1)), false, &[]);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = id;
    let z = activate(&g, id, 1, Some(O(t)), 0);
    let h = &z.after;
    regen(h, db, t);
}

#[inline(never)]
fn verify_scandalmonger(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    let h = &z.after;
    assert_eq!(z.paid.player(B).hand.len(), h.player(B).hand.len() + 1);
    assert_eq!(
        z.paid.player(B).graveyard.len() + 1,
        h.player(B).graveyard.len()
    );
}

#[inline(never)]
fn verify_scavenging_ghoul(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CORPSE", 1);
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    regen(h, db, id);
}

#[inline(never)]
fn verify_scourge_of_kher_ridges(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(h.obj(field(&g, A, "Rumbling Baloth")).damage, 2);
    assert_eq!(h.obj(field(&g, B, "Rumbling Baloth")).damage, 2);
    assert_eq!(h.obj(field(&g, B, "Wind Drake")).damage, 0);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    let h = &z.after;
    moved(h, field(&g, B, "Wind Drake"), Graveyard);
    assert_eq!(h.obj(field(&g, A, "Rumbling Baloth")).damage, 0);
}

#[inline(never)]
fn verify_scrapyard_recombiner(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "fresh", |f| {
        plus(f, 0, "library", "Universal Automaton");
    });
    seed(&mut g, id, "P1P1", 3);
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z
        .paid
        .player(A)
        .library
        .iter()
        .any(|&i| h.obj(i).moved_to.is_some_and(|j| h.obj(j).zone == Hand)));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_seasoned_pyromancer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 2, "Elemental", Some((1, 1)), false, &[]);
}

#[inline(never)]
fn verify_sengir_nosferatu(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Bat", Some((1, 2)), false, &[Flying]);
}

#[inline(never)]
fn verify_shalai_voice_of_plenty(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(field(&g, A, "Rumbling Baloth"), "P1P1", 1);
}

#[inline(never)]
fn verify_shambling_vent(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (2, 3));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
    z.gain(id, Lifelink);
}

#[inline(never)]
fn verify_shao_jun(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(B, -1);
}

#[inline(never)]
fn verify_shinewend(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "fresh", |_| {});
    let t = field(&g, B, "Exploration");
    seed(&mut g, id, "P1P1", 3);
    seed(&mut g, id, "P1P1", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
}

#[inline(never)]
fn verify_sigarda_heron_s_grace(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Human", Some((1, 1)), false, &[]);
}

#[inline(never)]
fn verify_silvanus_s_invoker(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Forest");
    tapped(&mut g, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(z.paid.obj(t).tapped && !h.obj(t).tapped);
    assert_eq!(pt(h, t), (8, 8));
    assert_ne!(h.card_view(t).power, z.paid.card_view(t).power);
    z.gain(t, Trample);
    z.gain(t, Haste);
}

#[inline(never)]
fn verify_silvar_devourer_of_the_free(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", 1);
    z.gain(id, Indestructible);
}

#[inline(never)]
fn verify_silver_bolt(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    seed(&mut g, t, "P1P1", 4);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_sinew_dancer(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    g.dev(DevOp::PlayerCounters {
        player: B,
        kind: kind("POISON"),
        delta: 3,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    g.dev(DevOp::PlayerCounters {
        player: B,
        kind: kind("POISON"),
        delta: 3,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 1, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_skirk_fire_marshal(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Universal Automaton");
        plus(f, 0, "battlefield", "Universal Automaton");
        plus(f, 0, "battlefield", "Universal Automaton");
        plus(f, 0, "battlefield", "Universal Automaton");
        plus(f, 0, "battlefield", "Universal Automaton");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.life(A, -10);
    z.life(B, -10);
    moved(h, field(&g, A, "Rumbling Baloth"), Graveyard);
    moved(h, field(&g, B, "Rumbling Baloth"), Graveyard);
}

#[inline(never)]
fn verify_skirk_ridge_exhumer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Zombie", Some((1, 1)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_slayers_stronghold(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 2, 0);
    z.gain(t, Vigilance);
    z.gain(t, Haste);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_slimefoot_the_stowaway(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Saproling", Some((1, 1)), false, &[]);
}

#[inline(never)]
fn verify_sliver_hive(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Sliver", Some((1, 1)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_solarion(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "fresh", |_| {});
    seed(&mut g, id, "P1P1", 2);
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "P1P1", count(&z.paid, id, "P1P1"));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_soldevi_sage(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(
        z.paid.player(A).library.len(),
        h.player(A).library.len() + 3
    );
    assert_eq!(z.paid.player(A).hand.len() + 2, h.player(A).hand.len());
    assert_eq!(
        z.paid.player(A).graveyard.len() + 1,
        h.player(A).graveyard.len()
    );
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_soul_of_innistrad(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 1, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
}

#[inline(never)]
fn verify_soul_of_new_phyrexia(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.gain(field(&g, A, "Rumbling Baloth"), Indestructible);
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.gain(field(&g, A, "Rumbling Baloth"), Indestructible);
}

#[inline(never)]
fn verify_soul_of_ravnica(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 2);
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.draw(A, 1);
}

#[inline(never)]
fn verify_spawning_pit(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "CHARGE", 1);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 2);
    let z = activate(&g, id, 1, None, 0);
    z.tokens(A, 1, "Spawn", Some((2, 2)), false, &[]);
}

#[inline(never)]
fn verify_spawning_pool(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (1, 1));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
}

#[inline(never)]
fn verify_sphinx_s_herald(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Walking Corpse");
        plus(f, 0, "battlefield", "Savannah Lions");
        plus(f, 0, "battlefield", "Wind Drake");
        plus(f, 0, "library", "Sphinx Sovereign");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).library.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
    assert_eq!(
        z.paid.player(A).graveyard.len(),
        g.player(A).graveyard.len() + 3
    );
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_spike_breeder(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "fresh", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "P1P1", 3);
    seed(&mut g, id, "P1P1", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "P1P1", 1);
    let (mut g, id) = fixture(db, n, "fresh", |_| {});
    seed(&mut g, id, "P1P1", 3);
    seed(&mut g, id, "P1P1", 1);
    let z = activate(&g, id, 1, None, 0);
    z.tokens(A, 1, "Spike", Some((1, 1)), false, &[]);
}

#[inline(never)]
fn verify_spirit_bonds(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.gain(t, Indestructible);
}

#[inline(never)]
fn verify_sporesower_thallid(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "SPORE", 3);
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Saproling", Some((1, 1)), false, &[]);
}

#[inline(never)]
fn verify_spot_felis_catus(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Carrot Cake");
    });
    let t = field(&g, B, "Bone Saw");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
}

#[inline(never)]
fn verify_stalking_stones(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (3, 3));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
}

#[inline(never)]
fn verify_starlit_sanctum(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 1);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, Some(P(B)), 0);
    z.life(B, -1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_stature_size_shifter(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 2);
    let h = &z.after;
    z.counters(id, "P1P1", 2);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_steel_wrecking_ball(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "hand", |_| {});
    let t = field(&g, B, "Bone Saw");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_still_life(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(pt(h, id), (4, 3));
    assert_ne!(h.card_view(id).power, z.paid.card_view(id).power);
}

#[inline(never)]
fn verify_stitcher_s_apprentice(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.tokens(A, 1, "Homunculus", Some((2, 2)), false, &[]);
    assert_eq!(
        h.player(A).graveyard.len(),
        z.paid.player(A).graveyard.len() + 1
    );
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_stone_docent(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 2);
    z.mill(A, 1);
}

#[inline(never)]
fn verify_sultai_monument(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 2, "Zombie", Some((2, 2)), false, &[]);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_suncrusher(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "P1P1", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "P1P1", 1);
    let z = activate(&g, id, 1, None, 0);
    let h = &z.after;
    moved(h, id, Hand);
}

#[inline(never)]
fn verify_sunset_pyramid(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "BRICK", 1);
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    let h = &z.after;
    assert_eq!(
        h.player(A).library[..1],
        z.paid.player(A).library[z.paid.player(A).library.len() - 1..]
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
    );
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_sunspring_expedition(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "QUEST", 3);
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 8);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_sunstar_chaplain(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Bone Saw");
    let bear = field(&g, A, "Runeclaw Bear");
    seed(&mut g, bear, "P1P1", 2);
    seed(&mut g, bear, "CHARGE", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
}

#[inline(never)]
fn verify_super_skrull(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Wall", Some((0, 4)), false, &[Defender]);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.body(id, 4, 4);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 2, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 3, Some(P(B)), 0);
    z.draw(B, 4);
}

#[inline(never)]
fn verify_sureshot_sower(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "hand", |_| {});
    let t = field(&g, B, "Wind Drake");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
}

#[inline(never)]
fn verify_surge_node(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Bone Saw");
    seed(&mut g, id, "CHARGE", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "CHARGE", 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_surtland_frostpyre(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(
        h.player(A).library[..2],
        z.paid.player(A).library[z.paid.player(A).library.len() - 2..]
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
    );
    assert_eq!(h.obj(field(&g, A, "Rumbling Baloth")).damage, 2);
    assert_eq!(h.obj(field(&g, B, "Rumbling Baloth")).damage, 2);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_surveyor_s_scope(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][1]["battlefield"] = json!(vec!["Island"; 25]);
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z.paid.player(A).library.iter().any(|&i| h
        .obj(i)
        .moved_to
        .is_some_and(|j| h.obj(j).zone == Battlefield)));
}

#[inline(never)]
fn verify_survivor_of_korlis(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(
        h.player(A).library[..2],
        z.paid.player(A).library[z.paid.player(A).library.len() - 2..]
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
    );
}

#[inline(never)]
fn verify_swarm_guildmage(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.body(field(&g, A, "Rumbling Baloth"), 1, 0);
    z.gain(field(&g, A, "Rumbling Baloth"), Menace);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.life(A, 2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_syndicate_guildmage(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, Some(P(B)), 0);
    z.life(B, -2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_syr_ginger_the_meal_ender(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 3);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_talon_of_pain(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 2);
    let z = activate(&g, id, 0, Some(P(B)), 2);
    z.life(B, -2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_tamiyo_s_immobilizer(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Bone Saw");
    seed(&mut g, id, "OIL", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_tectonic_edge(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 1, "battlefield", "Evolving Wilds");
    });
    let t = field(&g, B, "Evolving Wilds");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_tendril_of_the_mycotyrant(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Forest");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    z.counters(t, "P1P1", 7);
    assert_eq!(pt(h, t), (7, 7));
    assert_ne!(h.card_view(t).power, z.paid.card_view(t).power);
    z.gain(t, Haste);
}

#[inline(never)]
fn verify_teyo_the_shieldmage(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "LOYALTY", 2);
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Wall", Some((0, 3)), false, &[Defender]);
}

#[inline(never)]
fn verify_thallid_omnivore(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["battlefield"]
            .as_array_mut()
            .unwrap()
            .drain(2..5);
        f["players"][0]["battlefield"]
            .as_array_mut()
            .unwrap()
            .remove(0);
    });
    let z = activate(&g, id, 0, None, 0);
    z.body(id, 2, 2);
    z.life(A, 2);
    moved(&z.paid, field(&g, A, "Universal Automaton"), Graveyard);
}

#[inline(never)]
fn verify_the_cauldron_of_eternity(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Battlefield);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_the_circle_of_loyalty(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Knight", Some((3, 3)), false, &[Vigilance]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_the_duke_rebel_sentry(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Runeclaw Bear");
    seed(&mut g, id, "P1P1", 2);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "P1P1", 1);
    z.gain(t, Hexproof);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_the_echoverse_fulcrum(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    for &c in &z.paid.battlefield {
        if z.paid.card_view(c).power.is_some() {
            moved(h, c, Graveyard);
        }
    }
}

#[inline(never)]
fn verify_the_locust_god(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.draw(A, 1);
    assert_eq!(
        z.paid.player(A).graveyard.len() + 1,
        h.player(A).graveyard.len()
    );
}

#[inline(never)]
fn verify_the_lonely_mountain(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Dwarf", Some((2, 2)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_the_raven_man(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert_eq!(z.paid.player(B).hand.len(), h.player(B).hand.len() + 1);
    assert_eq!(
        z.paid.player(B).graveyard.len() + 1,
        h.player(B).graveyard.len()
    );
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_the_seedcore(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Memnite");
    g.dev(DevOp::PlayerCounters {
        player: B,
        kind: kind("POISON"),
        delta: 3,
    })
    .unwrap();
    g.refresh();
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 2, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_the_unbeatable_squirrel_girl(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 2, "Squirrel", Some((1, 1)), false, &[]);
}

#[inline(never)]
fn verify_the_underworld_cookbook(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Food", None, false, &[]);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 1, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_the_wanderer(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "LOYALTY", 2);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Exile);
}

#[inline(never)]
fn verify_theoretical_necromancer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
}

#[inline(never)]
fn verify_thopter_shop(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Thopter", Some((1, 1)), false, &[Flying]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_thopter_squadron(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "fresh", |f| {
        plus(f, 0, "battlefield", "Universal Automaton");
    });
    seed(&mut g, id, "P1P1", 3);
    seed(&mut g, id, "P1P1", 1);
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Thopter", Some((1, 1)), false, &[Flying]);
    let (mut g, id) = fixture(db, n, "fresh", |f| {
        plus(f, 0, "battlefield", "Universal Automaton");
    });
    seed(&mut g, id, "P1P1", 3);
    let z = activate(&g, id, 1, None, 0);
    z.counters(id, "P1P1", 1);
}

#[inline(never)]
fn verify_thornvault_forager(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "library", "Universal Automaton");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z
        .paid
        .player(A)
        .library
        .iter()
        .any(|&i| h.obj(i).moved_to.is_some_and(|j| h.obj(j).zone == Hand)));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_thran_spider(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "library", "Bone Saw");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let top = &z.paid.player(A).library;
    let found = top
        .iter()
        .rev()
        .take(4)
        .filter(|&&c| h.obj(c).moved_to.is_some_and(|j| h.obj(j).zone == Hand))
        .count();
    assert_eq!(found, 1);
}

#[inline(never)]
fn verify_thrull_surgeon(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    let h = &z.after;
    assert_eq!(z.paid.player(B).hand.len(), h.player(B).hand.len() + 1);
    assert_eq!(
        z.paid.player(B).graveyard.len() + 1,
        h.player(B).graveyard.len()
    );
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_thundering_spineback(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Dinosaur", Some((4, 4)), false, &[Trample]);
}

#[inline(never)]
fn verify_tibalt_rakish_instigator(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "LOYALTY", 2);
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Devil", Some((1, 1)), false, &[]);
}

#[inline(never)]
fn verify_tidal_courier(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.gain(id, Flying);
}

#[inline(never)]
fn verify_time_bomb(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "TIME", 2);
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.life(A, -2);
    z.life(B, -2);
    assert_eq!(h.obj(field(&g, A, "Rumbling Baloth")).damage, 2);
    assert_eq!(h.obj(field(&g, B, "Rumbling Baloth")).damage, 2);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_time_elemental(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_time_sieve(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..4 {
            plus(f, 0, "battlefield", "Bone Saw");
        }
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let mut next = h.clone();
    until(&mut next, |g| {
        g.turn > h.turn && g.step == Step::Main1 && quiet(g)
    });
    assert_eq!(next.active, A);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_titan_forge(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "CHARGE", 1);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 3);
    let z = activate(&g, id, 1, None, 0);
    z.tokens(A, 1, "Golem", Some((9, 9)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_tom_bert_and_william(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["battlefield"]
            .as_array_mut()
            .unwrap()
            .drain(1..5);
    });
    let z = activate(&g, id, 0, None, 0);
    moved(&z.paid, field(&g, A, "Runeclaw Bear"), Graveyard);
    assert_eq!(
        z.paid.player(A).library.len(),
        z.after.player(A).library.len() + 2
    );
    assert_eq!(
        z.paid.player(A).hand.len() + 1,
        z.after.player(A).hand.len()
    );
    assert_eq!(
        z.paid.player(A).graveyard.len() + 1,
        z.after.player(A).graveyard.len()
    );
}

#[inline(never)]
fn verify_torrent_elemental(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "exile", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let j = moved(h, id, Battlefield);
    assert!(h.obj(j).tapped);
}

#[inline(never)]
fn verify_transmogrifying_wand(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "CHARGE", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    z.tokens(B, 1, "Ox", Some((2, 4)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_trenchpost(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.mill(B, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_trigon_of_corruption(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "CHARGE", 1);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "CHARGE", 1);
    let z = activate(&g, id, 1, Some(O(t)), 0);
    z.counters(t, "M1M1", 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_trigon_of_infestation(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "CHARGE", 1);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 1);
    let z = activate(&g, id, 1, None, 0);
    z.tokens(A, 1, "Phyrexian", Some((1, 1)), false, &[Infect]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_trigon_of_mending(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "CHARGE", 1);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 1);
    let z = activate(&g, id, 1, Some(P(B)), 0);
    z.life(B, 3);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_trigon_of_rage(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "CHARGE", 1);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "CHARGE", 1);
    let z = activate(&g, id, 1, Some(O(t)), 0);
    z.body(t, 3, 0);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_trigon_of_thought(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.counters(id, "CHARGE", 1);
    assert!(z.paid.obj(id).tapped);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 1);
    let z = activate(&g, id, 1, None, 0);
    z.draw(A, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_triskelavus(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "P1P1", 1);
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Triskelavite", Some((1, 1)), false, &[Flying]);
}

#[inline(never)]
fn verify_trophy_hunter(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Wind Drake");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert_eq!(h.obj(t).damage, 1);
}

#[inline(never)]
fn verify_trustworthy_scout(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |f| {
        plus(f, 0, "library", "Trustworthy Scout");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z
        .paid
        .player(A)
        .library
        .iter()
        .any(|&i| g.obj(i).card.name == n
            && h.obj(i).moved_to.is_some_and(|j| h.obj(j).zone == Hand)));
}

#[inline(never)]
fn verify_tsabo_tavoc(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Ardenn, Intrepid Archaeologist");
    });
    let t = field(&g, A, "Ardenn, Intrepid Archaeologist");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_tumble_magnet(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Bone Saw");
    seed(&mut g, id, "CHARGE", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_tymaret_the_murder_king(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -2);
    let (g, id) = fixture(db, n, "graveyard", |_| {});
    let z = activate(&g, id, 1, None, 0);
    let h = &z.after;
    moved(h, id, Hand);
}

#[inline(never)]
fn verify_tyvar_the_pummeler(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.gain(id, Indestructible);
    assert!(!z.paid.obj(id).tapped && h.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.body(field(&g, A, "Rumbling Baloth"), 4, 4);
}

#[inline(never)]
fn verify_uktabi_kong(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Ape", Some((1, 1)), false, &[]);
}

#[inline(never)]
fn verify_ultron_drone(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.counters(id, "P1P1", 2);
    z.tokens(A, 1, "Robot", Some((2, 2)), false, &[]);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_unlicensed_hearse(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Exile);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_unliving_legionnaire(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
    z.counters(id, "P1P1", 2);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_unliving_psychopath(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "P1P1", 3);
    let z = activate(&g, id, 0, None, 0);
    z.body(id, 1, -1);
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Memnite");
    seed(&mut g, id, "P1P1", 3);
    let z = activate(&g, id, 1, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_urza_s_factory(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Assembly-Worker", Some((2, 2)), false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_urza_powerstone_prodigy(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.draw(A, 1);
    assert_eq!(
        z.paid.player(A).graveyard.len() + 1,
        h.player(A).graveyard.len()
    );
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_vagrant_plowbeasts(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Colossal Dreadmaw");
    });
    let t = field(&g, A, "Colossal Dreadmaw");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    regen(h, db, t);
}

#[inline(never)]
fn verify_varina_lich_queen(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Zombie", Some((2, 2)), true, &[]);
}

#[inline(never)]
fn verify_vault_of_the_archangel(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.gain(field(&g, A, "Rumbling Baloth"), Deathtouch);
    z.gain(field(&g, A, "Rumbling Baloth"), Lifelink);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_vedalken_certarch(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Bone Saw");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(!z.paid.obj(t).tapped && h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_vessel_of_nascency(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "library", "Bone Saw");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let top = &z.paid.player(A).library;
    let found = top
        .iter()
        .rev()
        .take(4)
        .filter(|&&c| h.obj(c).moved_to.is_some_and(|j| h.obj(j).zone == Hand))
        .count();
    assert_eq!(found, 1);
    assert_eq!(
        z.paid.player(A).graveyard.len() + 3,
        h.player(A).graveyard.len()
    );
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_viscerid_drone(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Snow-Covered Swamp");
    });
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Snow-Covered Swamp");
    });
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 1, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_vital_splicer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    regen(h, db, t);
}

#[inline(never)]
fn verify_viv_vision_teen_synthezoid(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.counters(id, "P1P1", 2);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_vivien_s_arkbow(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        front(f, "Memnite");
    });
    let z = activate(&g, id, 0, None, 2);
    let h = &z.after;
    let top = &z.paid.player(A).library;
    let found = top
        .iter()
        .rev()
        .take(2)
        .filter(|&&c| {
            h.obj(c)
                .moved_to
                .is_some_and(|j| h.obj(j).zone == Battlefield)
        })
        .count();
    assert_eq!(found, 1);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_vivien_s_grizzly(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        front(f, "Memnite");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let top = &z.paid.player(A).library;
    let found = top
        .iter()
        .rev()
        .take(1)
        .filter(|&&c| h.obj(c).moved_to.is_some_and(|j| h.obj(j).zone == Hand))
        .count();
    assert_eq!(found, 1);
}

#[inline(never)]
fn verify_voldaren_estate(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Blood", None, false, &[]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_vraska_swarm_s_eminence(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "LOYALTY", 2);
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Assassin", Some((1, 1)), false, &[Deathtouch]);
}

#[inline(never)]
fn verify_waker_of_waves(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "hand", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let top = &z.paid.player(A).library;
    let found = top
        .iter()
        .rev()
        .take(2)
        .filter(|&&c| h.obj(c).moved_to.is_some_and(|j| h.obj(j).zone == Hand))
        .count();
    assert_eq!(found, 1);
    assert_eq!(
        z.paid.player(A).graveyard.len() + 1,
        h.player(A).graveyard.len()
    );
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_wakeroot_elemental(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..4 {
            plus(f, 0, "battlefield", "Forest");
        }
    });
    let t = field(&g, A, "Forest");
    tapped(&mut g, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(z.paid.obj(t).tapped && !h.obj(t).tapped);
    assert_eq!(pt(h, t), (5, 5));
    assert_ne!(h.card_view(t).power, z.paid.card_view(t).power);
    z.gain(t, Haste);
}

#[inline(never)]
fn verify_wall_of_kelp(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Plant", Some((0, 1)), false, &[Defender]);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_wand_of_vertebrae(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.mill(A, 1);
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 1, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Library);
}

#[inline(never)]
fn verify_water_tribe_rallier(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "library", "Memnite");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    let top = &z.paid.player(A).library;
    let found = top
        .iter()
        .rev()
        .take(4)
        .filter(|&&c| h.obj(c).moved_to.is_some_and(|j| h.obj(j).zone == Hand))
        .count();
    assert_eq!(found, 1);
}

#[inline(never)]
fn verify_weather_maker(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 3);
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.life(B, -3);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_weathered_wayfarer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][1]["battlefield"] = json!(vec!["Island"; 25]);
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z
        .paid
        .player(A)
        .library
        .iter()
        .any(|&i| h.obj(i).moved_to.is_some_and(|j| h.obj(j).zone == Hand)));
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_werefox_bodyguard(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 2);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_whetwheel(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, Some(P(B)), 2);
    z.mill(B, 2);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_white_tiger_ava_ayala(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.counters(id, "P1P1", 1);
    z.tokens(A, 1, "Cat", Some((4, 4)), false, &[]);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_wickerbough_elder(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Bone Saw");
    seed(&mut g, id, "M1M1", 1);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Graveyard);
}

#[inline(never)]
fn verify_wirewood_lodge(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    tapped(&mut g, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    assert!(z.paid.obj(t).tapped && !h.obj(t).tapped);
    assert!(z.paid.obj(id).tapped);
}

#[inline(never)]
fn verify_withering_wisps(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Snow-Covered Swamp");
    });
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.life(A, -1);
    z.life(B, -1);
    assert_eq!(h.obj(field(&g, A, "Rumbling Baloth")).damage, 1);
    assert_eq!(h.obj(field(&g, B, "Rumbling Baloth")).damage, 1);
}

#[inline(never)]
fn verify_wren_s_run_packmaster(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Wolf", Some((2, 2)), false, &[]);
}

#[inline(never)]
fn verify_xiahou_dun_the_one_eyed(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let h = &z.after;
    moved(h, t, Hand);
    moved(&z.paid, id, Graveyard);
}

#[inline(never)]
fn verify_yoshimaru_scrappy_stray(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "P1P1", 1);
}

#[inline(never)]
fn verify_zahur_glory_s_past(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    z.mill(A, 1);
    assert!(!h
        .legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a, Action::Activate { index: 0, .. })));
}

#[inline(never)]
fn verify_zask_skittering_swarmlord(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 1, 0);
    z.gain(t, Deathtouch);
}

#[inline(never)]
fn verify_zhalfirin_commander(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.body(t, 1, 1);
}

#[inline(never)]
fn verify_zimone_quandrix_prodigy(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    let h = &z.after;
    assert!(z
        .paid
        .player(A)
        .hand
        .iter()
        .any(|&i| h
            .obj(i)
            .moved_to
            .is_some_and(|j| h.obj(j).zone == Battlefield && h.obj(j).tapped)));
    assert!(z.paid.obj(id).tapped);
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 1, None, 0);
    z.draw(A, 2);
    assert!(z.paid.obj(id).tapped);
}

#[path = "crest217_active.rs"]
pub(crate) mod crest217;
