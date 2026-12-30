//! Additional activation, payment and trigger checks.
use super::*;
fn mode(g: &Game, id: ObjectId, i: usize) -> ResultState {
    let a = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a,Action::Activate{index:0,choices:c,..}if c.modes==[i]))
        .unwrap();
    submit_activation(g, id, 0, a)
}
pub(crate) fn supplement(db: &mut mtg_engine::CardDb, n: &str) {
    match n {
        "Ainok Strike Leader" => supplement_ainok_strike_leader(db, n),
        "Arcade Cabinet" => supplement_arcade_cabinet(db, n),
        "Auntie Blyte, Bad Influence" => supplement_auntie_blyte_bad_influence(db, n),
        "Boiling Rock Rioter" => supplement_boiling_rock_rioter(db, n),
        "Captain Janeway, Endgame" => supplement_captain_janeway_endgame(db, n),
        "Excogitator Sphinx" => supplement_excogitator_sphinx(db, n),
        "Catti-brie of Mithral Hall" => supplement_catti_brie_of_mithral_hall(db, n),
        "Deviant Skytech" => supplement_deviant_skytech(db, n),
        "Gilded Goose" => supplement_gilded_goose(db, n),
        "Hour of Victory" => supplement_hour_of_victory(db, n),
        "Sandstorm Salvager" => supplement_sandstorm_salvager(db, n),
        "General Tazri" => supplement_general_tazri(db, n),
        "Helga, Skittish Seer" => supplement_helga_skittish_seer(db, n),
        "Ingris Stingerquill" => supplement_ingris_stingerquill(db, n),
        "Jolene, Plundering Pugilist" => supplement_jolene_plundering_pugilist(db, n),
        "Kibo, Uktabi Prince" => supplement_kibo_uktabi_prince(db, n),
        "Lord Dregg, Insect Invader" => supplement_lord_dregg_insect_invader(db, n),
        "Rat King, Verminister" => supplement_rat_king_verminister(db, n),
        "Runaway Steam-Kin" => supplement_runaway_steam_kin(db, n),
        "Defenders of Humanity" => supplement_defenders(db, n),
        "Glóin, Dwarf Emissary" => supplement_gloin(db, n),
        "Jace's Projection" => supplement_projection(db, n),
        "Jenson Carthalion, Druid Exile" => supplement_jenson(db, n),
        "Ramos, Dragon Engine" => supplement_ramos(db, n),
        _ => {}
    }
}
#[inline(never)]
fn supplement_defenders(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    let before = g.clone();
    let action = g
        .legal_actions_of_card(A, id)
        .into_iter()
        .find(|a| matches!(a, Action::Cast { choices, .. } if choices.x == 2))
        .unwrap();
    go(&mut g, action);
    settle(&mut g);
    ResultState {
        paid: before,
        after: g,
    }
    .tokens(A, 2, "Astartes", Some((2, 2)), false, &[Vigilance]);
}
#[inline(never)]
fn supplement_gloin(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, _) = fixture(db, n, "battlefield", |_| {});
    for amount in [1, 0] {
        let card = g.create_card(A, db.get("Memnite").unwrap(), Hand);
        g.refresh();
        let before = g.clone();
        go(&mut g, Action::cast(card, vec![]));
        settle(&mut g);
        ResultState {
            paid: before,
            after: g.clone(),
        }
        .tokens(A, amount, "Treasure", None, false, &[]);
    }
}
#[inline(never)]
fn supplement_projection(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let spell = g.create_card(A, db.get("Divination").unwrap(), Hand);
    g.refresh();
    let before = g.clone();
    go(&mut g, Action::cast(spell, vec![]));
    settle(&mut g);
    let z = ResultState {
        paid: before,
        after: g,
    };
    z.draw(A, 2);
    z.counters(id, "P1P1", 2);
}
#[inline(never)]
fn supplement_jenson(db: &mut mtg_engine::CardDb, n: &str) {
    for (name, amount) in [("Grizzled Leotau", 0), ("Fusion Elemental", 1)] {
        let (mut g, _) = fixture(db, n, "battlefield", |_| {});
        let spell = g.create_card(A, db.get(name).unwrap(), Hand);
        g.refresh();
        let before = g.clone();
        go(&mut g, Action::cast(spell, vec![]));
        until(
            &mut g,
            |g| matches!(g.pending(),Decision::Arrange { purpose:Purpose::Scry, cards, .. } if cards.len()==1),
        );
        settle(&mut g);
        ResultState {
            paid: before,
            after: g,
        }
        .tokens(
            A,
            amount,
            "Angel",
            Some((4, 4)),
            false,
            &[Flying, Vigilance],
        );
    }
}
#[inline(never)]
fn supplement_ramos(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    for (name, amount) in [
        ("Memnite", 0),
        ("Grizzled Leotau", 2),
        ("Fusion Elemental", 5),
    ] {
        let card = g.create_card(A, db.get(name).unwrap(), Hand);
        g.refresh();
        let old = count(&g, id, "P1P1");
        go(&mut g, Action::cast(card, vec![]));
        settle(&mut g);
        assert_eq!(count(&g, id, "P1P1"), old + amount);
    }
}
#[inline(never)]
fn supplement_ainok_strike_leader(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let before = g.clone();
    attack(&mut g, id);
    let token = g
        .battlefield
        .iter()
        .copied()
        .find(|&i| g.obj(i).token)
        .unwrap();
    assert!(g
        .combat
        .as_ref()
        .unwrap()
        .attackers
        .contains(&(token, P(B))));
    ResultState {
        paid: before,
        after: g,
    }
    .tokens(A, 1, "Goblin", Some((1, 1)), true, &[]);
}
#[inline(never)]
fn supplement_arcade_cabinet(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    let before = g.clone();
    cast(&mut g, id, vec![]);
    let mut n = 0;
    for &i in &before.battlefield {
        let diff = count(&g, i, "P1P1") - count(&before, i, "P1P1");
        if diff != 0 {
            assert_eq!(diff, 1);
            assert!(g.characteristics(i).types.has(CardType::Creature));
            n += 1;
        }
    }
    assert_eq!(n, 4);
}
#[inline(never)]
fn supplement_auntie_blyte_bad_influence(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    hurt(&mut g, P(A));
    assert_eq!(g.player(A).life, 38);
    assert_eq!(count(&g, id, "P1P1"), 2);
}
#[inline(never)]
fn supplement_boiling_rock_rioter(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "graveyard", "Universal Automaton")
    });
    let t = *g.player(A).graveyard.last().unwrap();
    let mut g = activate(&g, id, 0, Some(O(t)), 0).after;
    let e = moved(&g, t, Exile);
    if g.obj(id).tapped {
        g = turn(&turn(&g));
    }
    attack(&mut g, id);
    let c = g.obj(e).moved_to.unwrap();
    moved(&g, c, Battlefield);
}
#[inline(never)]
fn supplement_captain_janeway_endgame(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let before = g.clone();
    attack(&mut g, id);
    until(&mut g, |g| g.step == Step::Main2 && quiet(g));
    assert!(g.player(B).life < 40);
    let z = ResultState {
        paid: before,
        after: g,
    };
    z.draw(A, 1);
    z.tokens(A, 1, "Officer", Some((1, 1)), false, &[]);
}
#[inline(never)]
fn supplement_excogitator_sphinx(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let before = g.clone();
    attack(&mut g, id);
    until(&mut g, |g| g.step == Step::Main2 && quiet(g));
    assert!(g.player(B).life < 40);
    let z = ResultState {
        paid: before,
        after: g,
    };
    z.tokens(A, 1, "Clue", None, false, &[]);
}
#[inline(never)]
fn supplement_catti_brie_of_mithral_hall(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let gear = field(&g, A, "Bone Saw");
    let mut g = activate(&g, gear, 0, Some(O(id)), 0).after;
    assert_eq!(g.obj(gear).attached_to, Some(id));
    attack(&mut g, id);
    assert_eq!(count(&g, id, "P1P1"), 1);
}
#[inline(never)]
fn supplement_deviant_skytech(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    let before = g.clone();
    cast(&mut g, id, vec![]);
    ResultState {
        paid: before,
        after: g,
    }
    .tokens(A, 2, "Thopter", Some((1, 1)), false, &[Flying]);
}
#[inline(never)]
fn supplement_gilded_goose(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    let before = g.clone();
    cast(&mut g, id, vec![]);
    ResultState {
        paid: before,
        after: g,
    }
    .tokens(A, 1, "Food", None, false, &[]);
}
#[inline(never)]
fn supplement_hour_of_victory(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    let before = g.clone();
    cast(&mut g, id, vec![]);
    ResultState {
        paid: before,
        after: g,
    }
    .tokens(A, 1, "Zombie", Some((2, 2)), false, &[]);
}
#[inline(never)]
fn supplement_sandstorm_salvager(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    let before = g.clone();
    cast(&mut g, id, vec![]);
    ResultState {
        paid: before,
        after: g,
    }
    .tokens(A, 1, "Golem", Some((3, 3)), false, &[]);
}
#[inline(never)]
fn supplement_general_tazri(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |f| front(f, "Universal Automaton"));
    let t = *g.player(A).library.last().unwrap();
    let len = g.player(A).library.len();
    let mut rest = g.player(A).library.clone();
    rest.pop();
    cast(&mut g, id, vec![]);
    moved(&g, t, Hand);
    assert_eq!(g.player(A).library.len() + 1, len);
    assert_ne!(g.player(A).library, rest);
    let mut shuffled = g.player(A).library.clone();
    shuffled.sort();
    rest.sort();
    assert_eq!(shuffled, rest);
}
#[inline(never)]
fn supplement_helga_skittish_seer(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.create_card(A, db.get("Rumbling Baloth").unwrap(), Hand);
    g.refresh();
    let before = g.clone();
    go(&mut g, Action::cast(t, vec![]));
    settle(&mut g);
    let z = ResultState {
        paid: before,
        after: g,
    };
    z.counters(id, "P1P1", 1);
    z.draw(A, 1);
    z.life(A, 1);
}
#[inline(never)]
fn supplement_ingris_stingerquill(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, _id) = fixture(db, n, "battlefield", |_| {});
    let b = field(&g, A, "Runeclaw Bear");
    attack(&mut g, b);
    assert_eq!(g.player(B).life, 39);
}
#[inline(never)]
fn supplement_jolene_plundering_pugilist(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, _id) = fixture(db, n, "battlefield", |_| {});
    let before = g.clone();
    let t = field(&g, A, "Rumbling Baloth");
    attack(&mut g, t);
    ResultState {
        paid: before,
        after: g,
    }
    .tokens(A, 1, "Treasure", None, false, &[]);
}
#[inline(never)]
fn supplement_kibo_uktabi_prince(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let u = field(&g, A, "Universal Automaton");
    let a = field(&g, B, "Bone Saw");
    let b = field(&g, B, "Memnite");
    attack(&mut g, id);
    assert_ne!(g.battlefield.contains(&a), g.battlefield.contains(&b));
    moved(
        &g,
        if g.battlefield.contains(&a) { b } else { a },
        Graveyard,
    );
    assert_eq!(count(&g, id, "P1P1"), 1);
    assert_eq!(count(&g, u, "P1P1"), 1);
}
#[inline(never)]
fn supplement_lord_dregg_insect_invader(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, _id) = fixture(db, n, "battlefield", |_| {});
    let c = field(&g, A, "Memnite");
    hurt(&mut g, O(c));
    moved(&g, c, Graveyard);
    let before = g.clone();
    until(&mut g, |h| h.turn > before.turn);
    let z = ResultState {
        paid: before,
        after: g,
    };
    z.tokens(A, 1, "Insect", Some((1, 1)), false, &[Flying]);
}
#[inline(never)]
fn supplement_rat_king_verminister(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let c = field(&g, A, "Memnite");
    hurt(&mut g, O(c));
    moved(&g, c, Graveyard);
    let before = g.clone();
    until(&mut g, |h| h.turn > before.turn);
    let z = ResultState {
        paid: before,
        after: g,
    };
    z.counters(id, "P1P1", 1);
    z.tokens(A, 1, "Rat", Some((1, 1)), false, &[]);
}
#[inline(never)]
fn supplement_runaway_steam_kin(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Mountain")
    });
    for k in 1..=4 {
        g.create_card(A, db.get("Shock").unwrap(), Hand);
        g.refresh();
        hurt(&mut g, P(B));
        assert_eq!(count(&g, id, "P1P1"), k.min(3));
    }
}
pub(crate) fn check(db: &mut mtg_engine::CardDb, n: &str) {
    match n {
        "Coils of the Medusa" => check_coils_of_the_medusa(db, n),
        "Crop Sigil" => check_crop_sigil(db, n),
        "Cursecloth Wrappings" => check_cursecloth_wrappings(db, n),
        "Cycle of Life" => check_cycle_of_life(db, n),
        "Detective's Satchel" => check_detective_s_satchel(db, n),
        "Earthlore" => check_earthlore(db, n),
        "Fabled Path of Searo Point" => check_fabled_path_of_searo_point(db, n),
        "Fire Whip" => check_fire_whip(db, n),
        "Gatherer of Graces" => check_gatherer_of_graces(db, n),
        "Gelatinous Cube" => check_gelatinous_cube(db, n),
        "Goblin Kites" => check_goblin_kites(db, n),
        "Hemlock Vial" => check_hemlock_vial(db, n),
        "Jace's Projection" => check_jace_s_projection(db, n),
        "Junk Jet" => check_junk_jet(db, n),
        "Lonis, Cryptozoologist" => check_lonis_cryptozoologist(db, n),
        "Martyr of Frost" => check_martyr_of_frost(db, n),
        "Mirrorshell Crab" => check_mirrorshell_crab(db, n),
        "Nico Minoru, Runaway" => check_nico_minoru_runaway(db, n),
        "Onakke Oathkeeper" => check_onakke_oathkeeper(db, n),
        "Overgrown Arch" => check_overgrown_arch(db, n),
        "Pinnacle Starcage" => check_pinnacle_starcage(db, n),
        "Azorius Guildmage" => check_azorius_guildmage(db, n),
        "Oakhollow Village" => check_oakhollow_village(db, n),
        "Perception Bobblehead" => check_perception_bobblehead(db, n),
        "Plaza of Heroes" => check_plaza_of_heroes(db, n),
        "Ronin, Shadow Stalker" => check_ronin_shadow_stalker(db, n),
        "Scarab of the Unseen" => check_scarab_of_the_unseen(db, n),
        "Scarwood Hag" => check_scarwood_hag(db, n),
        "Sea Troll" => check_sea_troll(db, n),
        "Sentinel" => check_sentinel(db, n),
        "Sigil Tracer" => check_sigil_tracer(db, n),
        "Uyo, Silent Prophet" => check_uyo_silent_prophet(db, n),
        "Spellskite" => check_spellskite(db, n),
        "Staff of Eden, Vault's Key" => check_staff_of_eden_vault_s_key(db, n),
        "Stonewise Fortifier" => check_stonewise_fortifier(db, n),
        "Survey Mechan" => check_survey_mechan(db, n),
        "Turtle Lair" => check_turtle_lair(db, n),
        "Vazi, Keen Negotiator" => check_vazi_keen_negotiator(db, n),
        "Void Maw" => check_void_maw(db, n),
        "Volrath's Dungeon" => check_volrath_s_dungeon(db, n),
        "Zombie Trailblazer" => check_zombie_trailblazer(db, n),
        "Derevi, Empyrial Tactician" => check_derevi_empyrial_tactician(db, n),
        "Netherborn Altar" => check_netherborn_altar(db, n),
        "Boompile" => check_boompile(db, n),
        "Aeon Engine" => check_aeon_engine(db, n),
        "Jace, the Living Guildpact" => check_jace_the_living_guildpact(db, n),
        "Ral, Caller of Storms" => check_ral_caller_of_storms(db, n),
        "Stay Hidden, Stay Silent" => check_stay_hidden_stay_silent(db, n),
        "Tam, the Possibility" => check_tam_the_possibility(db, n),
        "Bubbling Cauldron" => check_bubbling_cauldron(db, n),
        "Dark Supplicant" => check_dark_supplicant(db, n),
        "Lifespinner" => check_lifespinner(db, n),
        "Urborg Panther" => check_urborg_panther(db, n),
        "Vigilant Martyr" => check_vigilant_martyr(db, n),
        "Templar Knight" => check_templar_knight(db, n),
        "Goblin Cratermaker" => check_goblin_cratermaker(db, n),
        "Cactus Preserve" => check_cactus_preserve(db, n),
        "Rootcoil Creeper" => check_rootcoil_creeper(db, n),
        "Mindreaver" => check_mindreaver(db, n),
        "Sunforger" => check_sunforger(db, n),
        "Three Bowls of Porridge" => check_three_bowls_of_porridge(db, n),
        "Transmutation Font" => check_transmutation_font(db, n),
        "Umezawa's Jitte" => check_umezawa_s_jitte(db, n),
        "Lobelia, Defender of Bag End" => check_lobelia_defender_of_bag_end(db, n),
        "Thunderclap Drake" => check_thunderclap_drake(db, n),
        _ => super::next::check(db,n),
    }
}
#[inline(never)]
fn check_coils_of_the_medusa(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id, c) = aura(db, n, "Rumbling Baloth");
    assert_eq!(pt(&g, c), (5, 3));
    let t = field(&g, B, "Rumbling Baloth");
    block(&mut g, c, t);
    let z = activate(&g, id, 0, None, 0);
    moved(&z.paid, id, Graveyard);
    moved(&z.after, t, Graveyard);
}
#[inline(never)]
fn check_crop_sigil(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let action=g.legal_actions_of_card(A,id).into_iter().find(|v|matches!(v,Action::Activate{index:0,choices:c,..} if c.targets.iter().flatten().count()==2)).unwrap();
    let z = submit_activation(&g, id, 0, action);
    let a = g.player(A).graveyard[0];
    moved(&z.paid, id, Graveyard);
    moved(&z.after, a, Hand);
    let lands: Vec<_> = g
        .player(A)
        .graveyard
        .iter()
        .filter(|&&i| g.obj(i).card.types.has(CardType::Land) && z.after.obj(i).moved_to.is_some())
        .collect();
    assert_eq!(lands.len(), 1);
    moved(&z.after, *lands[0], Hand);
}
#[inline(never)]
fn check_cursecloth_wrappings(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).graveyard[0];
    assert!(g.legal_actions_of_card(A, t).is_empty());
    let z = activate(&g, id, 0, Some(O(t)), 0);
    assert!(!z.after.legal_actions_of_card(A, t).is_empty());
}
#[inline(never)]
fn check_cycle_of_life(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let h = g.player(A).hand[0];
    let t = cast(&mut g, h, vec![]);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    moved(&z.paid, id, Hand);
    assert_eq!(pt(&z.after, t), (0, 1));
    let g = turn(&turn(&z.after));
    assert_eq!(pt(&g, t), (3, 3));
    assert_eq!(count(&g, t, "P1P1"), 1);
}
#[inline(never)]
fn check_detective_s_satchel(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    let before = g.clone();
    let id = cast(&mut g, id, vec![]);
    let z = ResultState {
        paid: before,
        after: g,
    };
    z.tokens(A, 2, "Clue", None, false, &[]);
    let g = z.after;
    let t = g
        .battlefield
        .iter()
        .copied()
        .find(|&i| g.obj(i).token)
        .unwrap();
    let g = activate(&g, t, 0, None, 0).after;
    let z = activate(&g, id, 0, None, 0);
    z.tokens(A, 1, "Thopter", Some((1, 1)), false, &[Flying]);
}
#[inline(never)]
fn check_earthlore(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id, l) = aura(db, n, "Forest");
    g = turn(&turn(&g));
    let t = field(&g, B, "Rumbling Baloth");
    let b = field(&g, A, "Runeclaw Bear");
    block(&mut g, b, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    assert!(z.paid.obj(l).tapped);
    z.body(t, 1, 2);
}
#[inline(never)]
fn check_fabled_path_of_searo_point(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let b = field(&g, A, "Runeclaw Bear");
    let u = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, None, 0);
    for a in [b, u] {
        assert!(g.can_block(t, a) && !z.after.can_block(t, a));
    }
}
#[inline(never)]
fn check_fire_whip(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id, t) = aura(db, n, "Runeclaw Bear");
    let a = activate(&g, t, 0, Some(P(B)), 0);
    a.life(B, -1);
    assert!(a.paid.obj(t).tapped);
    let z = activate(&g, id, 0, Some(P(B)), 0);
    moved(&z.paid, id, Graveyard);
    z.life(B, -1);
}
#[inline(never)]
fn check_gatherer_of_graces(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let c = g.create_card(A, db.get("Holy Strength").unwrap(), Hand);
    g.refresh();
    let a = cast(&mut g, c, vec![O(id)]);
    let z = activate(&g, id, 0, None, 0);
    moved(&z.paid, a, Graveyard);
    regen(&z.after, db, id);
}
#[inline(never)]
fn check_gelatinous_cube(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |f| {
        f["players"][1]["battlefield"] = json!(["Wind Drake"])
    });
    let t = field(&g, B, "Wind Drake");
    let id = cast(&mut g, id, vec![]);
    let e = moved(&g, t, Exile);
    let z = activate(&g, id, 0, Some(O(e)), 3);
    moved(&z.after, e, Graveyard);
}
#[inline(never)]
fn check_goblin_kites(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let b = field(&g, A, "Runeclaw Bear");
    let z = activate(&g, id, 0, Some(O(b)), 0);
    z.gain(b, Flying);
    let h = turn(&z.after);
    assert!(!has(&h, b, Flying));
}
#[inline(never)]
fn check_hemlock_vial(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    let before = g.clone();
    let id = cast(&mut g, id, vec![]);
    let z = ResultState {
        paid: before,
        after: g,
    };
    z.draw(A, 1);
    z.life(A, -1);
    let g = z.after;
    let b = field(&g, A, "Runeclaw Bear");
    let u = field(&g, A, "Universal Automaton");
    let gear = field(&g, A, "Bone Saw");
    let g = activate(&g, gear, 0, Some(O(b)), 0).after;
    assert_eq!(g.obj(gear).attached_to, Some(b));
    let z = activate(&g, id, 0, None, 0);
    moved(&z.paid, id, Graveyard);
    z.gain(gear, Deathtouch);
    z.gain(b, Deathtouch);
    assert!(!has(&z.after, u, Deathtouch));
}
#[inline(never)]
fn check_jace_s_projection(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Jace, Memory Adept")
    });
    let t = field(&g, A, "Jace, Memory Adept");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    z.counters(t, "LOYALTY", 1);
}
#[inline(never)]
fn check_junk_jet(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    let before = g.clone();
    let id = cast(&mut g, id, vec![]);
    let z = ResultState {
        paid: before,
        after: g,
    };
    z.tokens(A, 1, "Junk", None, false, &[]);
    let g = z.after;
    let b = field(&g, A, "Runeclaw Bear");
    let g = activate(&g, id, 1, Some(O(b)), 0).after;
    assert_eq!(g.obj(id).attached_to, Some(b));
    let z = activate(&g, id, 0, None, 0);
    z.body(b, 2, 0);
}
#[inline(never)]
fn check_lonis_cryptozoologist(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][1]["library"] = json!(["Memnite", "Forest", "Island", "Wind Drake"])
    });
    let before = g.clone();
    let t = g.player(A).hand[2];
    cast(&mut g, t, vec![]);
    let z = ResultState {
        paid: before,
        after: g,
    };
    z.tokens(A, 1, "Clue", None, false, &[]);
    let g = z.after;
    let t = *g.player(B).library.last().unwrap();
    let z = activate(&g, id, 0, Some(P(B)), 1);
    let c = moved(&z.after, t, Battlefield);
    assert_eq!(z.after.obj(c).controller, A);
}
#[inline(never)]
fn check_martyr_of_frost(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "hand", "Wind Drake");
        f["players"][1]["battlefield"] = json!(["Mountain"]);
    });
    g = turn(&g);
    let t = g.player(B).hand[0];
    go(&mut g, Action::cast(t, vec![P(A)]));
    if g.pending().player() == Some(B) {
        go(&mut g, Action::Pass);
    }
    let t = g.stack.last().unwrap().source;
    let z = activate(&g, id, 0, None, 1);
    moved(&z.paid, id, Graveyard);
    moved(&z.after, t, Graveyard);
    z.life(A, 0);
}
#[inline(never)]
fn check_mirrorshell_crab(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |f| {
        plus(f, 0, "hand", "Wind Drake");
        f["players"][1]["battlefield"] = json!(["Mountain"]);
    });
    g = turn(&g);
    let t = g.player(B).hand[0];
    go(&mut g, Action::cast(t, vec![P(A)]));
    if g.pending().player() == Some(B) {
        go(&mut g, Action::Pass);
    }
    let t = g.stack.last().unwrap().source;
    let z = activate(&g, id, 0, None, 0);
    moved(&z.paid, id, Graveyard);
    moved(&z.after, t, Graveyard);
    z.life(A, 0);
}
#[inline(never)]
fn check_nico_minoru_runaway(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["library"] = json!(["Forest", "Memnite", "Shock", "Island"])
    });
    let l = g.player(A).library.clone();
    let z = activate(&g, id, 0, None, 0);
    assert_eq!(z.paid.player(A).hand.len(), 3);
    moved(&z.after, l[3], Exile);
    let e = z.after.obj(l[2]).moved_to.unwrap();
    let s = z.after.obj(e).moved_to.unwrap();
    moved(&z.after, s, Battlefield);
    z.life(B, -2);
}
#[inline(never)]
fn check_onakke_oathkeeper(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "graveyard", |f| {
        plus(f, 0, "graveyard", "Jace, Memory Adept")
    });
    let t = *g.player(A).graveyard.last().unwrap();
    let z = activate(&g, id, 0, Some(O(t)), 0);
    moved(&z.paid, id, Exile);
    moved(&z.after, t, Battlefield);
}
#[inline(never)]
fn check_overgrown_arch(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 1);
    let z = activate(&g, id, 1, None, 0);
    moved(&z.paid, id, Graveyard);
    z.draw(A, 1);
    assert_eq!(z.after.player(A).hand.len(), 4);
}
#[inline(never)]
fn check_pinnacle_starcage(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    let before = g.clone();
    let id = cast(&mut g, id, vec![]);
    g = turn(&turn(&g));
    let mut ex = vec![];
    for &c in &before.battlefield {
        if let Some(e) = g.obj(c).moved_to {
            assert_eq!(g.obj(e).zone, Exile);
            ex.push(e);
        }
    }
    assert_eq!(ex.len(), 6);
    let z = activate(&g, id, 0, None, 0);
    moved(&z.after, id, Graveyard);
    for e in ex {
        moved(&z.after, e, Graveyard);
    }
    z.tokens(A, 6, "Robot", Some((2, 2)), false, &[]);
}
#[inline(never)]
fn check_azorius_guildmage(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    assert!(z.after.obj(t).tapped);
    let w = activate(&z.paid, id, 1, None, 0);
    assert!(!w.after.obj(t).tapped);
}
#[inline(never)]
fn check_oakhollow_village(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let u = field(&g, A, "Universal Automaton");
    let t = g.create_card(A, db.get("Universal Automaton").unwrap(), Hand);
    g.refresh();
    let t = cast(&mut g, t, vec![]);
    let z = activate(&g, id, 0, None, 0);
    z.counters(t, "P1P1", 1);
    z.counters(u, "P1P1", 0);
}
#[inline(never)]
fn check_perception_bobblehead(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| front(f, "Memnite"));
    let c = *g.player(A).library.last().unwrap();
    let z = activate(&g, id, 0, None, 0);
    let e = z.after.obj(c).moved_to.unwrap();
    let s = z.after.obj(e).moved_to.unwrap();
    moved(&z.after, s, Battlefield);
}
#[inline(never)]
fn check_plaza_of_heroes(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Isamaru, Hound of Konda")
    });
    let t = field(&g, A, "Isamaru, Hound of Konda");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    moved(&z.paid, id, Exile);
    z.gain(t, Hexproof);
    z.gain(t, Indestructible);
}
#[inline(never)]
fn check_ronin_shadow_stalker(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let gear = field(&g, A, "Bone Saw");
    let g = activate(&g, gear, 0, Some(O(id)), 0).after;
    assert_eq!(g.obj(gear).attached_to, Some(id));
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    moved(&z.paid, gear, Graveyard);
    moved(&z.after, t, Graveyard);
}
#[inline(never)]
fn check_scarab_of_the_unseen(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let b = field(&g, A, "Runeclaw Bear");
    let a = g.create_card(A, db.get("Holy Strength").unwrap(), Hand);
    g.refresh();
    let a = cast(&mut g, a, vec![O(b)]);
    let z = activate(&g, id, 0, Some(O(b)), 0);
    moved(&z.after, a, Hand);
    let g = turn(&z.after);
    ResultState {
        paid: z.after,
        after: g,
    }
    .draw(A, 1);
}
#[inline(never)]
fn check_scarwood_hag(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Forest");
        plus(f, 0, "battlefield", n);
    });
    let other = field(&g, A, n);
    let b = field(&g, A, "Runeclaw Bear");
    let z = activate(&g, id, 0, Some(O(b)), 0);
    z.gain(b, Landwalk("Forest".into()));
    let w = activate(&z.after, other, 1, Some(O(b)), 0);
    assert!(!has(&w.after, b, Landwalk("Forest".into())));
}
#[inline(never)]
fn check_sea_troll(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Wind Drake");
    block(&mut g, id, t);
    let z = activate(&g, id, 0, None, 0);
    regen(&z.after, db, id);
}
#[inline(never)]
fn check_sentinel(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    block(&mut g, id, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    assert_eq!(pt(&z.after, id).1, 5);
    assert_ne!(pt(&g, id).1, 5);
}
#[inline(never)]
fn check_sigil_tracer(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).hand[3];
    go(&mut g, Action::cast(t, vec![P(B)]));
    let z = activate(&g, id, 0, None, 0);
    let mut h = z.paid.clone();
    until(&mut h, |h| {
        h.stack.len() >= 2 && h.stack.iter().all(|s| h.obj(s.source).card.name == "Shock")
    });
    assert!(h.stack.len() >= 2);
    z.life(B, -2);
    z.life(A, -2);
    let u = field(&g, A, "Universal Automaton");
    assert!(z.paid.obj(id).tapped && z.paid.obj(u).tapped);
}
#[inline(never)]
fn check_uyo_silent_prophet(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).hand[3];
    go(&mut g, Action::cast(t, vec![P(B)]));
    let z = activate(&g, id, 0, None, 0);
    let mut h = z.paid.clone();
    until(&mut h, |h| {
        h.stack.len() >= 2 && h.stack.iter().all(|s| h.obj(s.source).card.name == "Shock")
    });
    assert!(h.stack.len() >= 2);
    z.life(B, -2);
    z.life(A, -2);
    assert_eq!(z.paid.player(A).hand.len(), 5);
}
#[inline(never)]
fn check_spellskite(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = g.player(A).hand[3];
    go(&mut g, Action::cast(t, vec![P(B)]));
    let z = activate(&g, id, 0, None, 0);
    assert_eq!(z.after.obj(id).damage, 2);
    z.life(B, 0);
}
#[inline(never)]
fn check_staff_of_eden_vault_s_key(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |f| {
        plus(f, 1, "graveyard", "Isamaru, Hound of Konda")
    });
    let c = *g.player(B).graveyard.last().unwrap();
    let id = cast(&mut g, id, vec![]);
    let t = moved(&g, c, Battlefield);
    assert_eq!(g.obj(t).controller, A);
    assert_eq!(g.obj(t).owner, B);
    let z = activate(&g, id, 0, None, 0);
    z.draw(A, 1);
}
#[inline(never)]
fn check_stonewise_fortifier(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    block(&mut g, id, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    let mut h = z.after;
    until(&mut h, |h| h.step == Step::Main2 && quiet(h));
    assert!(h.battlefield.contains(&id));
    assert_eq!(h.obj(id).damage, 0);
    assert!(h.obj(t).damage > 0);
}
#[inline(never)]
fn check_survey_mechan(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    assert_eq!(z.after.obj(t).damage, 3);
    moved(&z.paid, id, Graveyard);
    assert_eq!(
        z.paid
            .battlefield
            .iter()
            .filter(|&&c| z.paid.obj(c).tapped)
            .count(),
        4
    );
    z.draw(A, 3);
    z.life(A, 3);
}
#[inline(never)]
fn check_turtle_lair(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let u = field(&g, A, "Universal Automaton");
    let z = activate(&g, id, 0, Some(O(u)), 0);
    assert!(g.can_block(t, u) && !z.after.can_block(t, u));
}
#[inline(never)]
fn check_vazi_keen_negotiator(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Old Gnawbone")
    });
    let c = field(&g, A, "Rumbling Baloth");
    attack(&mut g, c);
    until(&mut g, |g| g.step == Step::Main2 && quiet(g));
    let z = activate(&g, id, 0, Some(P(B)), 0);
    z.tokens(B, 4, "Treasure", None, false, &[]);
}
#[inline(never)]
fn check_void_maw(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Memnite");
    hurt(&mut g, O(t));
    let e = moved(&g, t, Exile);
    let z = activate(&g, id, 0, None, 0);
    moved(&z.paid, e, Graveyard);
    z.body(id, 2, 2);
}
#[inline(never)]
fn check_volrath_s_dungeon(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let z = activate(&g, id, 0, None, 0);
    assert_eq!(z.paid.player(A).life, 35);
    moved(&z.after, id, Graveyard);
    let z = activate(&g, id, 1, Some(P(B)), 0);
    assert_eq!(z.paid.player(A).hand.len(), 3);
    assert_eq!(z.after.player(B).hand.len(), 3);
    assert!(g.player(B).hand.contains(
        &z.after
            .obj(*z.after.player(B).library.last().unwrap())
            .moved_from
            .unwrap()
    ));
}
#[inline(never)]
fn check_zombie_trailblazer(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let b = field(&g, A, "Runeclaw Bear");
    let l = field(&g, B, "Forest");
    let z = activate(&g, id, 0, Some(O(l)), 0);
    assert!(z.after.characteristics(l).types.has_subtype("Swamp"));
    let z = activate(&z.after, id, 1, Some(O(b)), 0);
    z.gain(b, Landwalk("Swamp".into()));
}
#[inline(never)]
fn check_derevi_empyrial_tactician(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, _id) = fixture(db, n, "hand", |_| {});
    let c = g.add_commander(A, db.get(n).unwrap());
    g.refresh();
    let z = activate(&g, c, 0, None, 0);
    moved(&z.after, c, Battlefield);
}
#[inline(never)]
fn check_netherborn_altar(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let c = g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
    g.refresh();
    let z = activate(&g, id, 0, None, 0);
    assert_eq!(count(&z.paid, id, "SOUL"), 1);
    moved(&z.after, c, Hand);
    z.life(A, -3);
}
#[inline(never)]
fn check_boompile(db: &mut mtg_engine::CardDb, n: &str) {
    let mut seen = [false, false];
    for k in 0..20 {
        let (g, id) = fixture(db, n, "battlefield", |f| f["seed"] = json!(k));
        let z = activate(&g, id, 0, None, 0);
        assert!(z.paid.obj(id).tapped);
        let win = !z.after.battlefield.contains(&id);
        seen[win as usize] = true;
        for &c in &g.battlefield {
            if win && !g.obj(c).card.types.has(CardType::Land) {
                moved(&z.after, c, Graveyard);
            } else {
                assert!(z.after.battlefield.contains(&c));
            }
        }
        if seen == [true, true] {
            break;
        }
    }
    assert_eq!(seen, [true, true]);
}
#[inline(never)]
fn check_aeon_engine(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        let p = f["players"][1].clone();
        f["players"].as_array_mut().unwrap().push(p);
    });
    assert_eq!(turn(&g).active, B);
    let z = activate(&g, id, 0, None, 0);
    moved(&z.paid, id, Exile);
    assert_eq!(turn(&z.after).active, PlayerId(2));
}
#[inline(never)]
fn check_jace_the_living_guildpact(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "LOYALTY", 8);
    let loy = count(&g, id, "LOYALTY");
    let z = activate(&g, id, 0, None, 0);
    assert_eq!(count(&z.paid, id, "LOYALTY"), loy + 1);
    z.mill(A, 1);
    let z = activate(&g, id, 1, Some(O(t)), 0);
    moved(&z.after, t, Hand);
    assert_eq!(count(&z.paid, id, "LOYALTY"), loy - 3);
    let z = activate(&g, id, 2, None, 0);
    assert_eq!(count(&z.paid, id, "LOYALTY"), loy - 8);
    assert_eq!(z.after.player(A).hand.len(), 7);
    assert_eq!(z.after.player(B).hand.len(), 0);
    for p in [A, B] {
        assert!(z.after.player(p).graveyard.is_empty());
    }
}
#[inline(never)]
fn check_ral_caller_of_storms(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    seed(&mut g, id, "LOYALTY", 7);
    let loy = count(&g, id, "LOYALTY");
    let z = activate(&g, id, 0, None, 0);
    assert_eq!(count(&z.paid, id, "LOYALTY"), loy + 1);
    z.draw(A, 1);
    let z = activate(&g, id, 1, Some(O(t)), 0);
    assert_eq!(count(&z.paid, id, "LOYALTY"), loy - 2);
    assert_eq!(z.after.obj(t).damage, 3);
    let z = activate(&g, id, 2, None, 0);
    assert_eq!(count(&z.paid, id, "LOYALTY"), loy - 7);
    z.draw(A, 7);
    for s in ["Rumbling Baloth", "Wind Drake", "Memnite"] {
        moved(&z.after, field(&g, B, s), Graveyard);
    }
}
#[inline(never)]
fn check_stay_hidden_stay_silent(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id, t) = aura(db, n, "Runeclaw Bear");
    assert!(g.obj(t).tapped);
    let z = activate(&g, id, 0, None, 0);
    let l = moved(&z.after, t, Library);
    assert!(z.after.player(A).library.contains(&l));
    assert!(z
        .after
        .battlefield
        .iter()
        .any(|&i| z.after.is_face_down(i) && pt(&z.after, i) == (2, 2)));
}
#[inline(never)]
fn check_tam_the_possibility(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Jace, Memory Adept");
        plus(f, 0, "battlefield", "Davriel, Rogue Shadowmage");
    });
    let b = field(&g, A, "Runeclaw Bear");
    seed(&mut g, b, "P1P1", 1);
    let z = activate(&g, id, 0, None, 0);
    z.counters(b, "P1P1", 2);
}
#[inline(never)]
fn check_bubbling_cauldron(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Festering Newt")
    });
    let t = field(&g, A, "Festering Newt");
    let z = activate(&g, id, 0, None, 0);
    z.life(A, 4);
    let z = activate(&g, id, 1, None, 0);
    moved(&z.paid, t, Graveyard);
    z.life(B, -4);
    z.life(A, 4);
}
#[inline(never)]
fn check_dark_supplicant(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..2 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
        front(f, "Scion of Darkness");
    });
    let t = *g.player(A).library.last().unwrap();
    let z = activate(&g, id, 0, None, 0);
    moved(&z.after, t, Battlefield);
    assert_eq!(z.paid.player(A).graveyard.len(), 10);
}
#[inline(never)]
fn check_lifespinner(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..2 {
            plus(f, 0, "battlefield", "Universal Automaton");
        }
        front(f, "Atsushi, the Blazing Sky");
    });
    let t = *g.player(A).library.last().unwrap();
    let z = activate(&g, id, 0, None, 0);
    moved(&z.after, t, Battlefield);
    assert_eq!(z.paid.player(A).graveyard.len(), 10);
}
#[inline(never)]
fn check_urborg_panther(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        for t in ["Feral Shadow", "Breathstealer"] {
            plus(f, 0, "battlefield", t);
        }
        front(f, "Spirit of the Night");
    });
    let c = *g.player(A).library.last().unwrap();
    let z = activate(&g, id, 1, None, 0);
    moved(&z.after, c, Battlefield);
    for t in ["Feral Shadow", "Breathstealer", n] {
        moved(&z.paid, field(&g, A, t), Graveyard);
    }
    let t = field(&g, B, "Rumbling Baloth");
    block(&mut g, id, t);
    let z = activate(&g, id, 0, Some(O(t)), 0);
    moved(&z.paid, id, Graveyard);
    moved(&z.after, t, Graveyard);
}
#[inline(never)]
fn check_vigilant_martyr(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let b = field(&g, A, "Runeclaw Bear");
    let z = activate(&g, id, 0, Some(O(b)), 0);
    moved(&z.paid, id, Graveyard);
    regen(&z.after, db, b);
    let s = g.create_card(A, db.get("Disenchant").unwrap(), Hand);
    let e = field(&g, B, "Exploration");
    g.refresh();
    go(&mut g, Action::cast(s, vec![O(e)]));
    let s = g.stack.last().unwrap().source;
    let z = activate(&g, id, 1, None, 0);
    moved(&z.paid, id, Graveyard);
    moved(&z.after, s, Graveyard);
    assert!(z.after.battlefield.contains(&e));
}
#[inline(never)]
fn check_templar_knight(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        for _ in 0..4 {
            plus(f, 0, "battlefield", n);
        }
        front(f, "Akroma's Memorial");
    });
    let c = *g.player(A).library.last().unwrap();
    let ids: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&i| g.obj(i).card.name == n)
        .collect();
    until(&mut g, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    go(
        &mut g,
        Action::DeclareAttackers {
            attackers: ids.iter().map(|&i| (i, P(B))).collect(),
        },
    );
    settle(&mut g);
    let z = activate(&g, id, 0, None, 0);
    assert_eq!(ids.len(), 5);
    for i in ids {
        assert!(z.paid.obj(i).tapped);
    }
    moved(&z.after, c, Battlefield);
}
#[inline(never)]
fn check_goblin_cratermaker(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let t = field(&g, B, "Rumbling Baloth");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    moved(&z.paid, id, Graveyard);
    assert_eq!(z.after.obj(t).damage, 2);
    let t = field(&g, B, "Bone Saw");
    let z = activate(&g, id, 0, Some(O(t)), 0);
    moved(&z.paid, id, Graveyard);
    moved(&z.after, t, Graveyard);
}
#[inline(never)]
fn check_cactus_preserve(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    g.add_commander(A, db.get("Old Gnawbone").unwrap());
    g.refresh();
    let z = activate(&g, id, 0, None, 0);
    assert_eq!(pt(&z.after, id), (7, 7));
    z.gain(id, Reach);
    assert!(z.after.characteristics(id).types.has_subtype("Plant"));
}
#[inline(never)]
fn check_rootcoil_creeper(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["exile"] = json!(["Think Twice"])
    });
    let t = g.player(A).exile[0];
    let z = activate(&g, id, 0, Some(O(t)), 0);
    moved(&z.paid, id, Exile);
    moved(&z.after, t, Hand);
}
#[inline(never)]
fn check_mindreaver(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |f| {
        for p in 0..2 {
            f["players"][p]["library"] = json!(["Shock", "Shock", "Shock", "Forest", "Hill Giant"]);
        }
    });
    let c = g.create_card(A, db.get("Holy Strength").unwrap(), Hand);
    g.refresh();
    cast(&mut g, c, vec![O(id)]);
    assert_eq!(g.player(A).exile.len() + g.player(B).exile.len(), 3);
    let t = g.player(A).hand[3];
    go(&mut g, Action::cast(t, vec![P(B)]));
    let src = g.stack.last().unwrap().source;
    let z = activate(&g, id, 0, None, 0);
    moved(&z.paid, id, Graveyard);
    moved(&z.after, src, Graveyard);
    z.life(B, 0);
}
#[inline(never)]
fn check_sunforger(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let b = field(&g, A, "Runeclaw Bear");
    let g = activate(&g, id, 1, Some(O(b)), 0).after;
    assert_eq!(pt(&g, b), (6, 2));
    let z = activate(&g, id, 0, None, 0);
    assert_eq!(z.paid.obj(id).attached_to, None);
    assert_eq!(pt(&z.after, b), (2, 2));
    assert_eq!(
        z.after.player(A).library.len() + 1,
        g.player(A).library.len()
    );
    assert!(z
        .after
        .player(A)
        .graveyard
        .iter()
        .any(|&i| z.after.obj(i).card.name == "Shock" && !g.player(A).graveyard.contains(&i)));
}
#[inline(never)]
fn check_three_bowls_of_porridge(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["battlefield"]
            .as_array_mut()
            .unwrap()
            .drain(0..5);
        f["players"][1]["battlefield"] = json!(["Rumbling Baloth"]);
    });
    let t = field(&g, B, "Rumbling Baloth");
    let z = mode(&g, id, 0);
    assert_eq!(z.after.obj(t).damage, 2);
    let g = turn(&turn(&z.after));
    assert!(g
        .legal_actions_of_card(A, id)
        .iter()
        .all(|a| !matches!(a,Action::Activate{choices:c,..}if c.modes==[0])));
    let z = mode(&g, id, 1);
    assert!(z.after.obj(t).tapped);
    let g = turn(&turn(&z.after));
    let z = mode(&g, id, 2);
    moved(&z.after, id, Graveyard);
    z.life(A, 3);
}
#[inline(never)]
fn check_transmutation_font(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    for (i, ty) in ["Blood", "Clue", "Food"].iter().enumerate() {
        let z = mode(&g, id, i);
        z.tokens(A, 1, ty, None, false, &[]);
        g = turn(&turn(&z.after));
    }
    let z = activate(&g, id, 1, None, 0);
    assert!(!z.paid.battlefield.iter().any(|&i| z.paid.obj(i).token));
    assert!(z
        .after
        .battlefield
        .iter()
        .any(|&i| !g.battlefield.contains(&i) && z.after.obj(i).card.name == "Memnite"));
}
#[inline(never)]
fn check_umezawa_s_jitte(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let b = field(&g, A, "Runeclaw Bear");
    let mut g = activate(&g, id, 1, Some(O(b)), 0).after;
    assert_eq!(g.obj(id).attached_to, Some(b));
    attack(&mut g, b);
    until(&mut g, |h| h.step == Step::Main2 && quiet(h));
    assert_eq!(count(&g, id, "CHARGE"), 2);
    let z = mode(&g, id, 0);
    z.body(b, 2, 2);
    assert_eq!(count(&z.paid, id, "CHARGE"), 1);
    let z = activate(&g, id, 0, Some(O(b)), 0);
    z.body(b, -1, -1);
    let z = mode(&g, id, 2);
    z.life(A, 2);
}
#[inline(never)]
fn check_lobelia_defender_of_bag_end(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |f| {
        f["players"][1]["library"] = json!(["Memnite", "Shock", "Forest", "Shock"])
    });
    let t = *g.player(B).library.last().unwrap();
    let id = cast(&mut g, id, vec![]);
    let e = moved(&g, t, Exile);
    let g = turn(&turn(&g));
    let z = mode(&g, id, 0);
    assert!(castable(&z.after, e) && !castable(&g, e));
    let z = mode(&g, id, 1);
    z.life(A, 2);
    z.life(B, -2);
}
#[inline(never)]
fn check_thunderclap_drake(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let c = g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
    g.refresh();
    cast(&mut g, c, vec![]);
    let z = activate(&g, id, 0, None, 0);
    moved(&z.paid, id, Graveyard);
    let mut g = z.after;
    hurt(&mut g, P(B));
    assert_eq!(g.player(A).life, 38);
    assert_eq!(g.player(B).life, 38);
}
pub(crate) fn mana(db: &mut mtg_engine::CardDb, n: &str) {
    match n {
        "Benthic Explorers" => mana_benthic_explorers(db, n),
        "Black Tulip" => mana_black_tulip(db, n),
        "Food Chain" => mana_food_chain(db, n),
        "Oasis Ritualist" => mana_oasis_ritualist(db, n),
        "Perception Bobblehead" => mana_perception_bobblehead(db, n),
        "Petalmane Baku" => mana_petalmane_baku(db, n),
        "Queen's Diamond" => mana_queen_s_diamond(db, n),
        "Ronin, Shadow Stalker" => mana_ronin_shadow_stalker(db, n),
        "Sol Grail" => mana_sol_grail(db, n),
        "Valgavoth's Lair" => mana_valgavoth_s_lair(db, n),
        "Squandered Resources" => mana_squandered_resources(db, n),
        "Spectral Searchlight" => mana_spectral_searchlight(db, n),
        "Victory Chimes" => mana_victory_chimes(db, n),
        "The Eternity Elevator" => mana_the_eternity_elevator(db, n),
        "Vivi Ornitier" => mana_vivi_ornitier(db, n),
        "Oakhollow Village" => mana_oakhollow_village(db, n),
        "Turtle Lair" => mana_turtle_lair(db, n),
        "Plaza of Heroes" => mana_plaza_of_heroes(db, n),
        "Cactus Preserve" => mana_cactus_preserve(db, n),
        "Opal Palace" => mana_opal_palace(db, n),
        "Astrolabe" => mana_astrolabe(db, n),
        "Rootcoil Creeper" => mana_rootcoil_creeper(db, n),
        "Three Tree City" => mana_three_tree_city(db, n),
        _ => super::next::mana(db,n),
    }
}
#[inline(never)]
fn mana_benthic_explorers(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    let l = field(&g, B, "Island");
    tapped(&mut g, l);
    resolve_mana(&g, id, &["U"], true, false, |h| {
        assert!(!h.obj(l).tapped);
    });
}
#[inline(never)]
fn mana_black_tulip(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    assert!(g.legal_mana_actions(A, &|i| i == id).is_empty());
    for _ in 0..6 {
        g = turn(&turn(&g));
    }
    resolve_mana(
        &g,
        id,
        &["WWW", "UUU", "BBB", "RRR", "GGG"],
        false,
        false,
        |h| {
            moved(h, id, Exile);
        },
    );
}
#[inline(never)]
fn mana_food_chain(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["battlefield"] = json!(["Runeclaw Bear", n])
    });
    let b = field(&g, A, "Runeclaw Bear");
    resolve_mana(
        &g,
        id,
        &["WWW", "UUU", "BBB", "RRR", "GGG"],
        false,
        true,
        |h| {
            moved(h, b, Exile);
        },
    );
}
#[inline(never)]
fn mana_oasis_ritualist(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    resolve_mana(
        &g,
        id,
        &["W", "U", "B", "R", "G", "WW", "UU", "BB", "RR", "GG"],
        true,
        false,
        |_h| {},
    );
}
#[inline(never)]
fn mana_perception_bobblehead(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    resolve_mana(&g, id, &["W", "U", "B", "R", "G"], true, false, |_h| {});
}
#[inline(never)]
fn mana_petalmane_baku(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "KI", 1);
    resolve_mana(&g, id, &["W", "U", "B", "R", "G"], false, false, |h| {
        assert_eq!(count(h, id, "KI"), 0);
    });
}
#[inline(never)]
fn mana_queen_s_diamond(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    seed(&mut g, id, "CHARGE", 2);
    resolve_mana(&g, id, &["WW", "UU", "BB", "RR", "GG"], true, true, |_h| {});
}
#[inline(never)]
fn mana_ronin_shadow_stalker(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    resolve_mana(&g, id, &["WW", "UU", "BB", "RR", "GG"], false, true, |h| {
        assert_eq!(h.player(A).life, 38);
        assert!(h.legal_mana_actions(A, &|i| i == id).is_empty());
    });
}
#[inline(never)]
fn mana_sol_grail(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});

    let id = cast(&mut g, id, vec![]);
    resolve_mana(&g, id, &["W"], true, false, |_h| {});
}
#[inline(never)]
fn mana_valgavoth_s_lair(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    go(
        &mut g,
        Action::PlayLand {
            card: id,
            back: false,
        },
    );
    settle(&mut g);
    let id = moved(&g, id, Battlefield);
    assert!(g.obj(id).tapped);
    let g = turn(&turn(&g));
    resolve_mana(&g, id, &["W"], true, false, |_h| {});
}
#[inline(never)]
fn mana_squandered_resources(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        f["players"][0]["battlefield"] = json!(["Island", n])
    });
    let t = field(&g, A, "Island");
    resolve_mana(&g, id, &["U"], false, false, |h| {
        moved(h, t, Graveyard);
    });
}
#[inline(never)]
fn mana_spectral_searchlight(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    resolve_mana(&g, id, &["W"], true, false, |_h| {});
    let a = g.legal_mana_actions(A, &|c| c == id).pop().unwrap();
    let mut h = g.clone();
    go(&mut h, a);
    let Decision::PickOptions { options, .. } = h.pending() else {
        panic!("missing player choice")
    };
    let j = options
        .iter()
        .position(|v| matches!(v,mtg_engine::decision::Opt::Player(p)if *p==B))
        .unwrap();
    go(&mut h, Action::PickOptions { picks: vec![j] });
    settle(&mut h);
    assert!(h.obj(id).tapped);
    assert_eq!(h.player(A).pool.total(), 0);
    assert_eq!(h.player(B).pool.counts(), [1, 0, 0, 0, 0, 0]);
}
#[inline(never)]
fn mana_victory_chimes(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    resolve_mana(&g, id, &["C"], true, false, |_h| {});
    let a = g.legal_mana_actions(A, &|c| c == id).pop().unwrap();
    let mut h = g.clone();
    go(&mut h, a);
    let Decision::PickOptions { options, .. } = h.pending() else {
        panic!("missing player choice")
    };
    let j = options
        .iter()
        .position(|v| matches!(v,mtg_engine::decision::Opt::Player(p)if *p==B))
        .unwrap();
    go(&mut h, Action::PickOptions { picks: vec![j] });
    settle(&mut h);
    assert!(h.obj(id).tapped);
    assert_eq!(h.player(A).pool.total(), 0);
    assert_eq!(h.player(B).pool.counts(), [0, 0, 0, 0, 0, 1]);
}
#[inline(never)]
fn mana_the_eternity_elevator(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    resolve_mana(&g, id, &["CCC"], true, false, |_| {});
    seed(&mut g, id, "CHARGE", 20);
    resolve_mana(
        &g,
        id,
        &[
            "CCC",
            "WWWWWWWWWWWWWWWWWWWW",
            "UUUUUUUUUUUUUUUUUUUU",
            "BBBBBBBBBBBBBBBBBBBB",
            "RRRRRRRRRRRRRRRRRRRR",
            "GGGGGGGGGGGGGGGGGGGG",
        ],
        true,
        false,
        |_h| {},
    );
}
#[inline(never)]
fn mana_vivi_ornitier(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    hurt(&mut g, P(B));
    assert_eq!(count(&g, id, "P1P1"), 1);
    assert_eq!(g.player(B).life, 37);
    resolve_mana(&g, id, &["U", "R"], false, false, |h| {
        assert!(h.legal_mana_actions(A, &|i| i == id).is_empty());
    });
}
#[inline(never)]
fn mana_oakhollow_village(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let mut seen = vec![];
    for a in g.legal_mana_actions(A, &|i| i == id) {
        let Action::ActivateMana { index, .. } = a else {
            panic!()
        };
        let mut h = g.clone();
        go(&mut h, a);
        settle(&mut h);
        assert!(h.obj(id).tapped);
        let pool = &h.player(A).pool;
        assert!(pool
            .units()
            .iter()
            .all(|u| u.source == Some(id) && u.is_free() == (index != 1)));
        seen.push(pool.counts());
    }
    let mut expected: Vec<_> = ["C", "G"]
        .iter()
        .map(|s| {
            let mut a = [0; 6];
            for c in s.chars() {
                a["WUBRGC".find(c).unwrap()] += 1;
            }
            a
        })
        .collect();
    seen.sort();
    expected.sort();
    assert_eq!(seen, expected);
}
#[inline(never)]
fn mana_turtle_lair(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let mut seen = vec![];
    for a in g.legal_mana_actions(A, &|i| i == id) {
        let Action::ActivateMana { index, .. } = a else {
            panic!()
        };
        let mut h = g.clone();
        go(&mut h, a);
        settle(&mut h);
        assert!(h.obj(id).tapped);
        let pool = &h.player(A).pool;
        assert!(pool
            .units()
            .iter()
            .all(|u| u.source == Some(id) && u.is_free() == (index != 1)));
        seen.push(pool.counts());
    }
    let mut expected: Vec<_> = ["C", "W", "U", "B", "R", "G"]
        .iter()
        .map(|s| {
            let mut a = [0; 6];
            for c in s.chars() {
                a["WUBRGC".find(c).unwrap()] += 1;
            }
            a
        })
        .collect();
    seen.sort();
    expected.sort();
    assert_eq!(seen, expected);
}
#[inline(never)]
fn mana_plaza_of_heroes(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |f| {
        plus(f, 0, "battlefield", "Isamaru, Hound of Konda")
    });
    let mut seen = vec![];
    for a in g.legal_mana_actions(A, &|i| i == id) {
        let Action::ActivateMana { index, .. } = a else {
            panic!()
        };
        let mut h = g.clone();
        go(&mut h, a);
        settle(&mut h);
        assert!(h.obj(id).tapped);
        let pool = &h.player(A).pool;
        assert!(pool
            .units()
            .iter()
            .all(|u| u.source == Some(id) && u.is_free() == (index != 1)));
        seen.push(pool.counts());
    }
    let mut expected: Vec<_> = ["C", "W", "U", "B", "R", "G", "W"]
        .iter()
        .map(|s| {
            let mut a = [0; 6];
            for c in s.chars() {
                a["WUBRGC".find(c).unwrap()] += 1;
            }
            a
        })
        .collect();
    seen.sort();
    expected.sort();
    assert_eq!(seen, expected);
}
#[inline(never)]
fn mana_cactus_preserve(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    resolve_mana(
        &g,
        id,
        &["W", "U", "B", "R", "G", "C"],
        true,
        false,
        |_h| {},
    );
}
#[inline(never)]
fn mana_opal_palace(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "battlefield", |_| {});
    g.add_commander(A, db.get("Isamaru, Hound of Konda").unwrap());
    g.refresh();
    resolve_mana(&g, id, &["C", "W"], true, false, |_h| {});
}
#[inline(never)]
fn mana_astrolabe(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    resolve_mana(&g, id, &["WW", "UU", "BB", "RR", "GG"], false, false, |h| {
        moved(h, id, Graveyard);
        let k = turn(h);
        let s = ResultState {
            paid: h.clone(),
            after: k,
        };
        s.draw(A, 1);
    });
}
#[inline(never)]
fn mana_rootcoil_creeper(db: &mut mtg_engine::CardDb, n: &str) {
    let (g, id) = fixture(db, n, "battlefield", |_| {});
    let mut seen = vec![];
    for a in g.legal_mana_actions(A, &|i| i == id) {
        let Action::ActivateMana { index, .. } = a else {
            panic!()
        };
        let mut h = g.clone();
        go(&mut h, a);
        settle(&mut h);
        assert!(h.obj(id).tapped);
        let pool = &h.player(A).pool;
        assert!(pool
            .units()
            .iter()
            .all(|u| u.source == Some(id) && u.is_free() == (index != 1)));
        seen.push(pool.counts());
    }
    let mut expected: Vec<_> = ["W", "U", "B", "R", "G", "WW", "UU", "BB", "RR", "GG"]
        .iter()
        .map(|s| {
            let mut a = [0; 6];
            for c in s.chars() {
                a["WUBRGC".find(c).unwrap()] += 1;
            }
            a
        })
        .collect();
    seen.sort();
    expected.sort();
    assert_eq!(seen, expected);
}
#[inline(never)]
fn mana_three_tree_city(db: &mut mtg_engine::CardDb, n: &str) {
    let (mut g, id) = fixture(db, n, "hand", |_| {});
    go(
        &mut g,
        Action::PlayLand {
            card: id,
            back: false,
        },
    );
    let Decision::PickOptions { options, .. } = g.pending() else {
        panic!("missing creature type")
    };
    let i = options
        .iter()
        .position(|v| matches!(v,mtg_engine::decision::Opt::Subtype(s)if s=="Bear"))
        .unwrap();
    go(&mut g, Action::PickOptions { picks: vec![i] });
    settle(&mut g);
    let id = moved(&g, id, Battlefield);
    resolve_mana(
        &g,
        id,
        &["C", "WW", "UU", "BB", "RR", "GG"],
        true,
        false,
        |_h| {},
    );
}
