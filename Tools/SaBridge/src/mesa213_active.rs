//! Batch 213 activated ability resolution and payment tests.
use super::*;
use mtg_engine::card::CardType;
type DB = mtg_engine::CardDb;

fn act(g: &Game, id: ObjectId, t: Option<Target>) -> ResultState {
    activate(g, id, 0, t, 0)
}
fn start(g: &mut Game, id: ObjectId, t: Option<Target>) {
    let a=g.legal_actions_of_card(A,id).into_iter().find(|a|matches!(a,Action::Activate{index:0,choices:c,..} if t.map_or(true,|t|c.targets.iter().flatten().any(|&p|p==t)))).expect("legal activation");
    go(g, a)
}
fn advance(g: &Game) -> Game {
    let mut h = g.clone();
    until(&mut h, |x| {
        x.turn > g.turn && x.step == Step::Main1 && quiet(x)
    });
    h
}
fn atk(g: &mut Game, id: ObjectId) {
    until(g, |t| {
        matches!(t.pending(), Decision::DeclareAttackers { .. })
    });
    go(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, P(B))],
        },
    );
    settle(g);
}
fn mana(g: &Game, id: ObjectId, expected: &str) {
    let mut observed = vec![];
    for a in g.legal_mana_actions(A, &|o| o == id) {
        let mut h = g.clone();
        go(&mut h, a.clone());
        settle(&mut h);
        assert!(h.obj(id).tapped && h.submit(A, a).is_err());
        assert_eq!(h.player(A).pool.counts(), h.player(A).pool.free_counts());
        observed.push(h.player(A).pool.counts());
    }
    let mut target: Vec<_> = expected
        .split_whitespace()
        .map(|m| {
            let mut a = [0; 6];
            for c in m.chars() {
                a["WUBRGC".find(c).unwrap()] += 1;
            }
            a
        })
        .collect();
    target.sort();
    observed.sort();
    assert_eq!(observed, target);
}
fn constrained(g: &Game, id: ObjectId, n: u32, c: bool) {
    let mut observed = vec![];
    for a in g.legal_mana_actions(A, &|o| o == id) {
        let mut h = g.clone();
        go(&mut h, a);
        settle(&mut h);
        let cnt = h.player(A).pool.counts();
        assert!(h.obj(id).tapped);
        if cnt[5] > 0 {
            assert!(c);
            assert_eq!(cnt, h.player(A).pool.free_counts())
        } else {
            assert_eq!(h.player(A).pool.free_counts(), [0; 6]);
            assert_eq!(cnt.iter().filter(|&&x| x == n).count(), 1)
        }
        observed.push(cnt);
    }
    observed.sort();
    observed.dedup();
    assert_eq!(observed.len(), 5 + c as usize)
}
fn play(g: &Game, id: ObjectId) -> Game {
    let mut h = g.clone();
    go(
        &mut h,
        Action::PlayLand {
            card: id,
            back: false,
        },
    );
    settle(&mut h);
    h
}
fn change(g: &mut Game, id: ObjectId, z: Zone) {
    g.dev(DevOp::Move {
        card: id,
        zone: z,
        bottom: false,
    })
    .unwrap();
    g.refresh();
    settle(g)
}
fn life(g: &mut Game, v: i32) {
    g.dev(DevOp::Life { player: A, life: v }).unwrap();
    g.refresh();
    settle(g)
}
fn hit(g: &mut Game, c: ObjectId) {
    atk(g, c);
    until(g, |x| x.step == Step::Main2 && quiet(x))
}
fn enemy(g: &mut Game, c: ObjectId) {
    until(g, |h| {
        h.active == B && matches!(h.pending(), Decision::DeclareAttackers { .. })
    });
    go(
        g,
        Action::DeclareAttackers {
            attackers: vec![(c, P(A))],
        },
    );
    until(g, |h| h.pending().player() == Some(A) && quiet(h))
}
fn example(g: &mut Game, script: &str, z: Zone) -> ObjectId {
    let c = mtg_engine::CardDb::from_texts([script])
        .get(
            script
                .lines()
                .next()
                .unwrap()
                .strip_prefix("Name:")
                .unwrap(),
        )
        .unwrap();
    let i = g.create_card(A, c, z);
    g.refresh();
    i
}
fn block(g: &mut Game, a: ObjectId, c: ObjectId) {
    atk(g, a);
    until(g, |h| {
        matches!(h.pending(), Decision::DeclareBlockers { .. })
    });
    go(
        g,
        Action::DeclareBlockers {
            blocks: vec![(c, a)],
        },
    );
    settle(g)
}
fn use_mana(g: &Game, id: ObjectId) -> Game {
    let mut h = g.clone();
    let q = h
        .legal_mana_actions(A, &|o| o == id)
        .into_iter()
        .next()
        .expect("mana");
    go(&mut h, q);
    settle(&mut h);
    h
}

fn legal(g: &Game, id: ObjectId, j: usize) -> bool {
    g.legal_actions_of_card(A, id)
        .iter()
        .any(|a| matches!(a,Action::Activate{index,..}if *index==j))
}
fn size(g: &Game, p: PlayerId, t: CardType) -> usize {
    g.battlefield
        .iter()
        .filter(|&&i| g.obj(i).controller == p && g.characteristics(i).is(t))
        .count()
}
fn tokens(g: &Game, ty: &str) -> Vec<ObjectId> {
    g.battlefield
        .iter()
        .copied()
        .filter(|&i| {
            g.obj(i).token && g.obj(i).controller == A && g.characteristics(i).types.has_subtype(ty)
        })
        .collect()
}

fn cast(g: &mut Game, db: &mut DB, n: &str, ts: &[Target]) -> ObjectId {
    let x = g.create_card(A, db.get(n).expect(n), Hand);
    g.refresh();
    go(g, Action::cast(x, ts.to_vec()));
    settle(g);
    let y = g.obj(x).moved_to.unwrap_or(x);
    g.obj(y).moved_to.unwrap_or(y)
}
fn moveout(g: &mut Game, x: ObjectId) {
    change(g, x, Graveyard)
}
fn end(g: &mut Game) {
    until(g, |s| s.step == Step::End && quiet(s));
}
fn untap(g: &mut Game, x: ObjectId) {
    g.dev(DevOp::Tap {
        card: x,
        tapped: false,
    })
    .unwrap();
    g.refresh();
}
fn ch(g: &Game, x: ObjectId, k: &str) -> bool {
    g.characteristics(x).types.has_subtype(k)
}
fn cmd(g: &mut Game, id: ObjectId, a: usize, t: &[Target], x: u32) -> Action {
    g.legal_actions_of_card(A,id).into_iter().find(|m|matches!(m,Action::Activate{index,choices:c,..}if *index==a&&c.x==x&&t.iter().all(|u|c.targets.iter().flatten().any(|p|p==u)))).expect("target choice")
}
fn multi(g: &mut Game, id: ObjectId, a: usize, t: &[Target], x: u32) -> ResultState {
    let action = cmd(g, id, a, t, x);
    submit_activation(g, id, a, action)
}
fn reserve(g: &mut Game, db: &mut DB, n: &str, z: Zone) -> ObjectId {
    let id = g.create_card(A, db.get(n).expect(n), z);
    g.refresh();
    id
}
fn reveal(g: &Game, id: ObjectId, num: usize, p: Purpose) {
    let mut h = g.clone();
    start(&mut h, id, None);
    until(&mut h, |s| {
        matches!(s.pending(), Decision::Arrange { .. }) || quiet(s)
    });
    assert!(
        matches!(h.pending(),Decision::Arrange{purpose,cards,..} if purpose==p&&cards.len()==num)
    );
    settle(&mut h)
}

fn grave(g: &Game, n: &str) -> ObjectId {
    *g.player(A)
        .graveyard
        .iter()
        .find(|&&c| g.obj(c).card.name == n)
        .expect(n)
}
fn hand(g: &Game, n: &str) -> ObjectId {
    *g.player(A)
        .hand
        .iter()
        .find(|&&c| g.obj(c).card.name == n)
        .expect(n)
}
fn top(g: &Game) -> ObjectId {
    *g.player(A).library.last().unwrap()
}
fn token_fixture(g: &mut Game, db: &mut DB, n: &str, c: usize) {
    for _ in 0..c {
        let t = if n == "Treasure" {
            example(
                g,
                "Name:Probe Treasure\nTypes:Artifact Treasure",
                Battlefield,
            )
        } else if n == "Food" {
            example(g, "Name:Probe Food\nTypes:Artifact Food", Battlefield)
        } else {
            reserve(g, db, n, Battlefield)
        };
        std::sync::Arc::make_mut(g.objects.iter_mut().find(|o| o.id == t).unwrap()).token = true;
    }
    g.refresh()
}
fn restricted(g: &Game, id: ObjectId, amt: u32) {
    let h = use_mana(g, id);
    assert!(h.obj(id).tapped);
    assert_eq!(h.player(A).pool.counts().iter().sum::<u32>(), amt);
    assert_eq!(h.player(A).pool.free_counts(), [0; 6]);
}
fn animated(g: &Game, id: ObjectId, name: &str, p: i32, t: i32, ks: &[Keyword]) -> Game {
    let z = act(g, id, None);
    assert!(!g.characteristics(id).is(CardType::Creature));
    let v = z.after.characteristics(id);
    assert!(v.is(CardType::Creature) && v.types.has_subtype(name));
    assert_eq!(pt(&z.after, id), (p, t));
    for k in ks {
        z.gain(id, k.clone());
    }
    let h = advance(&z.after);
    assert!(!h.characteristics(id).is(CardType::Creature));
    z.after
}

fn loot(z: &ResultState) {
    assert_eq!(
        z.paid.player(A).library.len(),
        z.after.player(A).library.len() + 1
    );
    assert_eq!(z.after.player(A).hand.len(), z.paid.player(A).hand.len());
}
fn pw(g: &Game, id: ObjectId, i: usize) -> ResultState {
    activate(g, id, i, None, 0)
}
fn mode(g: &Game, id: ObjectId, i: usize, t: Target) -> ResultState {
    activate(g, id, i, Some(t), 0)
}
fn use_after(g: &Game, id: ObjectId, j: usize, t: Option<Target>) -> ResultState {
    let mut h = g.clone();
    untap(&mut h, id);
    activate(&h, id, j, t, 0)
}

fn tokens_by_flag(g: &Game) -> Vec<ObjectId> {
    g.battlefield
        .iter()
        .copied()
        .filter(|&c| g.obj(c).token)
        .collect()
}
fn blink(g: &Game, c: ObjectId) -> ObjectId {
    let e = g.obj(c).moved_to.unwrap();
    moved(g, e, Battlefield)
}

fn upkeep(g: &mut Game) {
    let t = g.turn;
    until(g, |h| {
        h.turn > t && h.active == A && h.step == Step::Upkeep && quiet(h)
    });
}
fn take(g: &Game, id: ObjectId, i: usize, x: ObjectId) {
    assert_eq!(g.obj(x).controller, B);
    let z = mode(g, id, i, O(x));
    assert_eq!(z.after.obj(x).controller, A);
}

fn spell(g: &mut Game, db: &mut DB, n: &str, t: &[Target]) -> ObjectId {
    let x = reserve(g, db, n, Hand);
    go(g, Action::cast(x, t.to_vec()));
    g.obj(x).moved_to.unwrap()
}
fn forced(g: &Game) {
    let mut h = g.clone();
    until(&mut h, |s| {
        matches!(s.pending(), Decision::DeclareAttackers { .. })
    });
    let p = h.active;
    assert!(h
        .submit(p, Action::DeclareAttackers { attackers: vec![] })
        .is_err())
}
fn drain(g: &mut Game) {
    for c in g.battlefield.clone() {
        if g.obj(c).controller == A && g.characteristics(c).is(CardType::Land) {
            tapped(g, c);
        }
    }
}
fn unblock(g: &Game, h: &Game, foe: ObjectId, c: ObjectId) {
    assert!(g.can_block(foe, c) && !h.can_block(foe, c) && advance(h).can_block(foe, c))
}
fn copy_case(g: &mut Game, id: ObjectId, n: i32) {
    let x=example(g,"Name:Test\nTypes:Legendary Artifact\nA:AB$ GainLife | Cost$ 0 | LifeAmount$ 3\nT:Mode$ SpellCast | ValidCard$ Creature | TriggerZones$ Battlefield | Execute$ Boost | TriggerDescription$ Gain three life.\nSVar:Boost:DB$ GainLife | LifeAmount$ 3",Battlefield);
    if g.obj(id).card.name == "Mister Fantastic" || g.obj(id).card.name == "Strionic Resonator" {
        go(g, Action::cast(hand(g, "Memnite"), vec![]));
        until(g, |s| {
            matches!(s.pending(), Decision::Priority { .. }) && s.stack.len() > 1
        });
    } else {
        start(g, x, None)
    }
    let z = act(g, id, None);
    assert_eq!(z.after.player(A).life, 40 + 3 * (n + 1))
}
fn reveal_mode(g: &Game, id: ObjectId, i: usize, n: usize) {
    let mut h = g.clone();
    let a = cmd(&mut h, id, i, &[], 0);
    go(&mut h, a);
    until(&mut h, |s| {
        matches!(s.pending(), Decision::Arrange { .. }) || quiet(s)
    });
    assert!(
        matches!(h.pending(),Decision::Arrange{purpose:Purpose::Scry,cards,..}if cards.len()==n)
    );
    settle(&mut h)
}

fn cast_legal(h: &mut Game, c: ObjectId) {
    let a = h
        .legal_actions_of_card(A, c)
        .into_iter()
        .find(|a| matches!(a, Action::Cast { .. }))
        .expect("cast permission");
    go(h, a);
    settle(h);
}

fn name(g: &mut Game, n: &str) {
    until(g, |s| matches!(s.pending(), Decision::NameCard { .. }));
    go(g, Action::NameCard { name: n.into() });
    settle(g)
}
fn source(g: &mut Game, id: ObjectId, t: Option<Target>, c: ObjectId) {
    start(g, id, t);
    until(g, |s| {
        matches!(
            s.pending(),
            Decision::PickCards {
                purpose: Purpose::ChooseSource,
                ..
            }
        )
    });
    go(g, Action::PickCards { cards: vec![c] });
    until(g, |s| {
        matches!(
            s.pending(),
            Decision::PickOptions {
                purpose: Purpose::PayCost,
                ..
            }
        ) || quiet(s)
    });
    while matches!(
        g.pending(),
        Decision::PickOptions {
            purpose: Purpose::PayCost,
            ..
        }
    ) {
        go(g, Action::yes(false));
    }
    settle(g);
}
fn sticker(g: &mut Game) {
    let mut db=mtg_engine::CardDb::from_texts(["Name:Test Page\nManaCost:no cost\nTypes:Stickers\nK:StickerSheet:STK1\nSVar:STK1:Kind$ Name | Word$ Ancestral"]);
    g.set_sticker_sheets(A, vec![db.get("Test Page").unwrap()]);
}

fn targeted_entry(db: &mut DB, n: &str, counter: &str, keyword: Option<Keyword>) {
    let (mut g, card) = fixture(db, n, "hand", |_| {});
    let bear = field(&g, A, "Runeclaw Bear");
    let large = field(&g, A, "Rumbling Baloth");
    let foe = field(&g, B, "Rumbling Baloth");
    let saw = field(&g, A, "Bone Saw");
    let auto = field(&g, A, "Universal Automaton");
    go(&mut g, Action::cast(card, vec![]));
    until(&mut g, |s| {
        matches!(s.pending(), Decision::PickTargets { .. }) || quiet(s)
    });
    let Decision::PickTargets {
        player,
        options,
        min,
        max,
        ..
    } = g.pending()
    else {
        panic!("missing ETB target choice {:?}", g.pending())
    };
    assert_eq!(player, A);
    assert!(options.contains(&O(bear)) && options.contains(&O(large)));
    assert!(!options.contains(&O(saw)));
    if n == "Filigree Vector" {
        assert_eq!(min, 0);
        assert!(max >= 2 && options.contains(&O(foe)));
        go(
            &mut g,
            Action::PickTargets {
                targets: vec![O(bear), O(foe)],
            },
        );
        let Decision::PickTargets { options, min, .. } = g.pending() else {
            panic!("missing second group")
        };
        assert_eq!(min, 0);
        assert!(options.contains(&O(saw)) && !options.contains(&O(bear)));
        go(
            &mut g,
            Action::PickTargets {
                targets: vec![O(saw)],
            },
        );
    } else {
        assert_eq!((min, max), (1, 1));
        assert!(!options.contains(&O(foe)));
        assert_eq!(options.contains(&O(auto)), keyword.is_none());
        go(
            &mut g,
            Action::PickTargets {
                targets: vec![O(bear)],
            },
        );
    }
    settle(&mut g);
    assert_eq!(count(&g, bear, counter), 1);
    assert_eq!(count(&g, large, counter), 0);
    if n == "Filigree Vector" {
        assert_eq!(count(&g, foe, "P1P1"), 1);
        assert_eq!(count(&g, saw, "CHARGE"), 1);
        assert_eq!(count(&g, auto, "CHARGE"), 0);
    }
    if let Some(k) = keyword {
        assert!(has(&g, bear, k));
        let h = advance(&advance(&g));
        let z = act(&h, field(&h, A, n), None);
        z.counters(bear, "P1P1", 1);
        z.counters(large, "P1P1", 0);
    }
}

pub(crate) fn check(_g: Game, r: &Value, db: &mut DB) {
    let n = r["name"].as_str().unwrap();
    match n {
        "Abstergo Entertainment"
        | "Abstruse Archaic"
        | "Academy Elite"
        | "Action News Crew"
        | "Adarkar Valkyrie"
        | "Adric, Mathematical Genius"
        | "Aetherflux Car"
        | "Aethersquall Ancient"
        | "Agatha's Soul Cauldron"
        | "Alexander, Ship's Fool"
        | "Altar of the Pantheon"
        | "Ambush Commander"
        | "Angrath, Captain of Chaos"
        | "Anurid Brushhopper"
        | "Apocalypse Hydra"
        | "Apothecary White"
        | "Arcade Gannon"
        | "Arcane Investigator"
        | "Arcane Spyglass"
        | "Archaeomancer's Spade"
        | "Archangel Elspeth"
        | "Arcum's Weathervane"
        | "Arenson's Aura"
        | "Argent Dais"
        | "Arixmethes, Slumbering Isle"
        | "Ashen Ghoul"
        | "Ashling the Pilgrim"
        | "Assembly Hall"
        | "Astute Terraformer"
        | "Atalya, Samite Master"
        | "Atarka Beastbreaker"
        | "Auriok Siege Sled"
        | "Aven Windreader"
        | "Avengers Tower"
        | "Axgard Armory"
        | "Ba Sing Se"
        | "Back from the Brink"
        | "Balduvian Trading Post"
        | "Balthor the Defiled"
        | "Banquet Guests" => batch0(n, db),
        "Baylen, the Haymaker"
        | "Beledros Witherbloom"
        | "Bident of Thassa"
        | "Biogenic Ooze"
        | "Birthing Hulk"
        | "Bladewing the Risen"
        | "Blighted Nightmare"
        | "Blind Seer"
        | "Blitzball"
        | "Blitzball Stadium"
        | "Bloodline Shaman"
        | "Bloodthirsty Blade"
        | "Bloodthirsty Ogre"
        | "Bounty Hunter"
        | "Boxing Ring"
        | "Bre of Clan Stoutarm"
        | "Bronzebeak Foragers"
        | "Brotherhood Scribe"
        | "Bucknard's Everfull Purse"
        | "Butch DeLoria, Tunnel Snake"
        | "Butcher of the Horde"
        | "Cabal Inquisitor"
        | "Callous Oppressor"
        | "Candlestick"
        | "Candletrap"
        | "Captivating Crossroads"
        | "Cave of the Frost Dragon"
        | "Cavernous Maw"
        | "Celestial Colonnade"
        | "Cephalid Snitch"
        | "Chainflinger"
        | "Chandra, Gremlin Wrangler"
        | "Chandra, Hope's Beacon"
        | "Char-Dog"
        | "Charforger"
        | "Chittering Skitterling"
        | "Chitterspitter"
        | "Chocobo Camp"
        | "Chrome Mox"
        | "Chthonian Nightmare" => batch40(n, db),
        "Churning Reservoir"
        | "Circling Vultures"
        | "Clockwork Hydra"
        | "Codsworth, Handy Helper"
        | "Coin of Fate"
        | "Collector's Cage"
        | "Colossal Rattlewurm"
        | "Colossus of Akros"
        | "Contested Game Ball"
        | "Convergence of Dominion"
        | "Country Roads"
        | "Crater Elemental"
        | "Crovax the Cursed"
        | "Crown of Doom"
        | "Crown of the Ages"
        | "Cryotheory Adept"
        | "Currency Converter"
        | "Cursed Scroll"
        | "Cursed Wombat"
        | "Cybernetica Datasmith"
        | "Cytoplast Root-Kin"
        | "Dawn-Blessed Pennant"
        | "Dawnhart Mentor"
        | "Death's Oasis"
        | "Death-Mask Duplicant"
        | "Declaration of Naught"
        | "Dedicated Dollmaker"
        | "Defiant Vanguard"
        | "Deftblade Elite"
        | "Denethor, Ruling Steward"
        | "Detention Vortex"
        | "Diminished Returner"
        | "Discerning Financier"
        | "Doctor Doom, Unrivaled"
        | "Domesticated Watercourse"
        | "Door to Nothingness"
        | "Downdraft"
        | "Draconautics Engineer"
        | "Dragon Typhoon"
        | "Dragon Whisperer" => batch80(n, db),
        "Dragon-Cursed Halls"
        | "Dragon-Scarred Bear"
        | "Dragonborn Immolator"
        | "Dragonstorm Globe"
        | "Dread Wanderer"
        | "Dreadlight Monstrosity"
        | "Dream Thrush"
        | "Dromoka Monument"
        | "Drudge Spell"
        | "Duchess, Wayward Tavernkeep"
        | "Duggan, Private Detective"
        | "Dungeon Descent"
        | "Dungeon Map"
        | "Dungeoneer's Pack"
        | "Dusk Legion Sergeant"
        | "Duskfang Mentor"
        | "Duskmantle Guildmage"
        | "Dynaheir, Invoker Adept"
        | "Eagle's Rescue"
        | "Eater of the Dead"
        | "Ebony Horse"
        | "Echo Chamber"
        | "Eclipsed Realms"
        | "Eight-and-a-Half-Tails"
        | "Elite Arcanist"
        | "Elsewhere Flask"
        | "Elspeth, Sun's Nemesis"
        | "Elven Passage"
        | "Elvenking's Halls"
        | "Elvish Warmaster"
        | "Essence Bottle"
        | "Essence Reliquary"
        | "Eumidian Hatchery"
        | "Evereth, Viceroy of Plunder"
        | "Evie Frye"
        | "Evolving Door"
        | "Experimental Frenzy"
        | "Eye of Doom"
        | "Fabled Passage"
        | "Fain, the Broker" => batch120(n, db),
        "Farid, Enterprising Salvager"
        | "Federation Outpost"
        | "Feldon of the Third Path"
        | "Felothar the Steadfast"
        | "Festival of Embers"
        | "Filigree Vector"
        | "Fire Lord Ozai"
        | "Fire Nation Turret"
        | "Flowstone Sculpture"
        | "Forge of Heroes"
        | "Foriysian Totem"
        | "Forsworn Paladin"
        | "Fortified Beachhead"
        | "Fractured Powerstone"
        | "Frillscare Mentor"
        | "Frontline Medic"
        | "Futurist Operative"
        | "Garruk, Primal Hunter"
        | "Garruk, Unleashed"
        | "Gemstone Mine"
        | "Genju of the Fens"
        | "Geth, Thane of Contracts"
        | "Ghost-Lit Redeemer"
        | "Ghost-Lit Warder"
        | "Giada, Font of Hope"
        | "Giant Slug"
        | "Gilraen, Dúnedain Protector"
        | "Gilt-Leaf Archdruid"
        | "Glaring Spotlight"
        | "Glittering Lion"
        | "Go-Shintai of Life's Origin"
        | "Goblin Snowman"
        | "Goblin Wizard"
        | "Goblin-town"
        | "Golgothian Sylex"
        | "Golos, Tireless Pilgrim"
        | "Gore Vassal"
        | "Gowron, Eager for Battle"
        | "Grafted Butcher"
        | "Great Arashin City" => batch160(n, db),
        "Grixis Illusionist"
        | "Gríma Wormtongue"
        | "Guard Dogs"
        | "Guardian of New Benalia"
        | "Guy in the Chair"
        | "HELIOS One"
        | "Hadran, Naya Sunseeder"
        | "Hallowed Healer"
        | "Hand of Vecna"
        | "Haunted Plate Mail"
        | "Hazoret the Fervent"
        | "Hazoret, Godseeker"
        | "Heart of Yavimaya"
        | "Heartless Hidetsugu"
        | "Heckling Fiends"
        | "Hedge Whisperer"
        | "Hex Parasite"
        | "Hidden Retreat"
        | "Hidetsugu, Devouring Chaos"
        | "High Perfect Morcant"
        | "Hisoka, Minamo Sensei"
        | "Hivis of the Scale"
        | "Holographic Double"
        | "Hoofprints of the Stag"
        | "Horde of Notions"
        | "Hornbash Mentor"
        | "Hourglass of the Lost"
        | "Huatli, the Sun's Heart"
        | "Hulk, Gamma Goliath"
        | "Hydra Broodmaster"
        | "Icatian Moneychanger"
        | "Iceberg"
        | "Ichor Elixir"
        | "Idol of Endurance"
        | "Ignition Team"
        | "Ill-Gotten Inheritance"
        | "Immortus, Master of Eternity"
        | "Incandescent Soulstoke"
        | "Incubation Druid"
        | "Inferno of the Star Mounts" => batch200(n, db),
        "Inkfathom Witch"
        | "Instrument of the Bards"
        | "Investigator's Journal"
        | "Iron Hills"
        | "Isochron Scepter"
        | "Isolated Watchtower"
        | "Izoni, Center of the Web"
        | "Izzet Chemister"
        | "Jace Beleren"
        | "Jack of Hearts, Volatile Hero"
        | "Jadzia Dax, Living Legacy"
        | "Jalira, Master Polymorphist"
        | "Jasmine Boreal of the Seven"
        | "Jaxis, the Troublemaker"
        | "Jeweled Amulet"
        | "Juju Bubble"
        | "Jukai Preserver"
        | "Kalitas, Bloodchief of Ghet"
        | "Karn, Scion of Urza"
        | "Katara, Water Tribe's Hope"
        | "Kaya, Bane of the Dead"
        | "Kayla's Music Box"
        | "Keensight Mentor"
        | "Keeper of the Dead"
        | "Keepsake Gorgon"
        | "Kelpie Guide"
        | "Kelsien, the Plague"
        | "Kethis, the Hidden Hand"
        | "Kheru Goldkeeper"
        | "Kill Switch"
        | "Kindred Boon"
        | "King Solomon's Frogs"
        | "Kiora, Behemoth Beckoner"
        | "Kithkin Armor"
        | "Kjeldoran Elite Guard"
        | "Knights' Charge"
        | "Kolaghan Monument"
        | "Kongming's Contraptions"
        | "Krenko, Baron of Tin Street"
        | "Krosan Avenger" => batch240(n, db),
        "Krovod Haunch"
        | "Lake-town"
        | "Land Cap"
        | "Land's Edge"
        | "Lava Tubes"
        | "Lavaclaw Reaches"
        | "Leather Armor"
        | "Legacy's Allure"
        | "Leyline of Abundance"
        | "Lich Lord of Unx"
        | "Lieutenant Nyota Uhura"
        | "Life Matrix"
        | "Liliana, Death Wielder"
        | "Liliana, Death's Majesty"
        | "Livio, Oathsworn Sentinel"
        | "Llanowar Greenwidow"
        | "Loathsome Troll"
        | "Lodestone Bauble"
        | "Loot, the Anomaly"
        | "Lorehold Excavation"
        | "Luxa River Shrine"
        | "Lyzolda, the Blood Witch"
        | "Maester Seymour"
        | "Magosi, the Waterveil"
        | "Magus of the Arena"
        | "Magus of the Jar"
        | "Magus of the Library"
        | "Mana Cache"
        | "Manor Gate"
        | "Marshland Bloodcaster"
        | "Mask of the Jadecrafter"
        | "Mastery of the Unseen"
        | "Maze of Ith"
        | "Mech Hangar"
        | "Merfolk Pupil"
        | "Metallurgic Summonings"
        | "Mines of Moria"
        | "Mirage Mirror"
        | "Mirkwood"
        | "Mirror Sheen" => batch280(n, db),
        "Mirror of the Forebears"
        | "Mist Dragon"
        | "Mister Fantastic"
        | "Mistform Seaswift"
        | "Mistform Shrieker"
        | "Mistform Stalker"
        | "Mistform Wakecaster"
        | "Mistform Wall"
        | "Mistform Warchief"
        | "Mistvein Borderpost"
        | "Mjölnir, Hammer of Thor"
        | "Mnemonic Sphere"
        | "Model of Unity"
        | "Molten Firebird"
        | "Momentum Breaker"
        | "Moonbow Illusionist"
        | "Morbius the Living Vampire"
        | "Moria Scavenger"
        | "Moth Herb Elixir"
        | "Mu Yanling, Celestial Wind"
        | "Multiform Wonder"
        | "Murmuring Bosk"
        | "Musician"
        | "Myojin of Cleansing Fire"
        | "Myojin of Cryptic Dreams"
        | "Myojin of Infinite Rage"
        | "Myojin of Life's Web"
        | "Myojin of Night's Reach"
        | "Myojin of Night's Reach and Grim Betrayal"
        | "Myojin of Seeing Winds"
        | "Myojin of Towering Might"
        | "Myr Galvanizer"
        | "Mystic Compass"
        | "Nahiri, Storm of Stone"
        | "Nahiri, the Harbinger"
        | "Narset, Parter of Veils"
        | "Nature's Chosen"
        | "Navigator's Compass"
        | "Necromancer's Stockpile"
        | "Nephalia Academy" => batch320(n, db),
        "New Prahv Guildmage"
        | "Ni'Var Science Academy"
        | "Nine-Ringed Bo"
        | "Ninja of the Hand"
        | "Nomad Stadium"
        | "North Star"
        | "Northampton Farm"
        | "Ojutai Monument"
        | "Oketra the True"
        | "Old Flitterfang"
        | "Olivia, Opulent Outlaw"
        | "Ominous Seas"
        | "Omnispell Adept"
        | "Osgir, the Reconstructor"
        | "Page, Loose Leaf"
        | "Papalymo Totolymo"
        | "Paragon of Modernity"
        | "Park Bleater"
        | "Pemmin's Aura"
        | "Pep, Raucous Raider"
        | "Petra Sphinx"
        | "Petrified Hamlet"
        | "Phantasmagorian"
        | "Pharika, God of Affliction"
        | "Phelddagrif"
        | "Phoenix Down"
        | "Phyrexian Grimoire"
        | "Phyrexian Totem"
        | "Pit Automaton"
        | "Pixie Illusionist"
        | "Plague Nurse"
        | "Planeswalker's Mischief"
        | "Plasma Caster"
        | "Portent Tracker"
        | "Possessed Goat"
        | "Power Conduit"
        | "Preacher"
        | "Priest of Forgotten Gods"
        | "Prism Array"
        | "Prismatic Dragon" => batch360(n, db),
        "Proctor of Potential"
        | "Progenitor's Icon"
        | "Propagator Primordium"
        | "Prototype Portal"
        | "Pumpkin Bombs"
        | "Puppet Conjurer"
        | "Puppet Crafting"
        | "Purphoros, Bronze-Blooded"
        | "Putrid Imp"
        | "Pyromancer's Goggles"
        | "Q Continuum"
        | "Qarsi High Priest"
        | "Qarsi Revenant"
        | "Quark's Bar"
        | "Quest for Pure Flame"
        | "Radha's Firebrand"
        | "Radiant Solar"
        | "Radioactive Spider"
        | "Raging Ravine"
        | "Rakdos Augermage"
        | "Rakdos Keyrune"
        | "Ranger's Hawk"
        | "Ransom Note"
        | "Razorlash Transmogrant"
        | "Rebellious Captives"
        | "Reckoner Bankbuster"
        | "Redshift, Rocketeer Chief"
        | "Reef Shaman"
        | "Reflecting Mirror"
        | "Reinforced Ronin"
        | "Reptil, Dinomorpher"
        | "Requiem Monolith"
        | "Resonating Lute"
        | "Restless Anchorage"
        | "Restless Prairie"
        | "Restless Spire"
        | "Restless Vinestalk"
        | "Reverberating Summons"
        | "Rhys the Redeemed"
        | "Rhystic Cave" => batch400(n, db),
        "Rhystic Circle"
        | "Rimewind Cryomancer"
        | "Rimewind Taskmage"
        | "Riptide Chronologist"
        | "Rise of the Hobgoblins"
        | "Rivendell"
        | "River Delta"
        | "Roaring Earth"
        | "Robe of Stars"
        | "Rosheen, Roaring Prophet"
        | "Rot-Curse Rakshasa"
        | "Rukarumel, Biologist"
        | "Runecarved Obelisk"
        | "Safe Haven"
        | "Saffi Eriksdotter"
        | "Sage of Hours"
        | "Sagu Pummeler"
        | "Saiba Trespassers"
        | "Samut, the Tested"
        | "Sanctuary Wall"
        | "Sanctum Guardian"
        | "Sapling Nursery"
        | "Sapseep Forest"
        | "Sarkhan Unbroken"
        | "Sawback Manticore"
        | "Sawblade Scamp"
        | "Scaled Nurturer"
        | "Scampire"
        | "Scarwood Bandits"
        | "Scavenged Brawler"
        | "Scroll Rack"
        | "Scuttlegator"
        | "Sea Snidd"
        | "Second Little Pig"
        | "Secret Door"
        | "Selesnya Keyrune"
        | "Sensei Golden-Tail"
        | "Senu, Keen-Eyed Protector"
        | "Serrated Arrows"
        | "Serum Sovereign" => batch440(n, db),
        "Serum-Core Chimera"
        | "Seven of Nine, Tertiary Adjunct"
        | "Sewer Crocodile"
        | "Shabraz, the Skyshark"
        | "Shadow-Rite Priest"
        | "Shapesharer"
        | "She-Hulk, Jade Defender"
        | "Sheltered Valley"
        | "Shigeki, Jukai Visionary"
        | "Shinen of Life's Roar"
        | "Sigardian Paladin"
        | "Silver Wyvern"
        | "Simic Manipulator"
        | "Skophos Maze-Warden"
        | "Slimefoot and Squee"
        | "Slivdrazi Monstrosity"
        | "Sliver Overlord"
        | "Smelt-Ward Ignus"
        | "Smelting Vat"
        | "Snowslope Hunter"
        | "Soldevi Excavations"
        | "Solitary Cell"
        | "Solphim, Mayhem Dominus"
        | "Soothsaying"
        | "Soul Foundry"
        | "Soul Ransom"
        | "Soul of Windgrace"
        | "Soulbright Flamekin"
        | "Soulbright Seeker"
        | "Sparkhunter Masticore"
        | "Spell Satchel"
        | "Spider-Slayer, Hatred Honed"
        | "Spire Mechcycle"
        | "Spirit Mirror"
        | "Squirrel Wrangler"
        | "Stalking Leonin"
        | "Starting Town"
        | "Stegron the Dinosaur Man"
        | "Stella Lee, Wild Card"
        | "Stern Judge" => batch480(n, db),
        "Stoneforge Acolyte"
        | "Stoneshock Giant"
        | "Stonespeaker Crystal"
        | "Stormscale Anarch"
        | "Strago and Relm"
        | "Strionic Resonator"
        | "Stronghold Overseer"
        | "Study Hall"
        | "Stuffy Doll"
        | "Subira, Tulzidi Caravanner"
        | "Sundial of the Infinite"
        | "Sword of the Ages"
        | "Synthesis Pod"
        | "Séance Board"
        | "Targ Nar, Demon-Fang Gnoll"
        | "Tasha Yar, Out of Time"
        | "Tatsumasa, the Dragon's Fang"
        | "Tawnos, Solemn Survivor"
        | "Tawnos, Urza's Apprentice"
        | "Technodrome"
        | "Teferi's Care"
        | "Temporal Anomaly"
        | "Terraformer"
        | "Tetsuo Umezawa"
        | "Tezzeret, Master of the Bridge"
        | "That Which Was Taken"
        | "The Beamtown Bullies"
        | "The Black Gate"
        | "The Cabbage Merchant"
        | "The Darkness Crystal"
        | "The Gold Saucer"
        | "The Grim Captain's Locker"
        | "The Mind Stone"
        | "The Notary Hobbits"
        | "The Peregrine Dynamo"
        | "The Royal Scions"
        | "The Skullspore Nexus"
        | "The Sound of Drums"
        | "The Unicomplex"
        | "The Wandering Emperor" => batch520(n, db),
        "The Wandering Minstrel"
        | "Thelonite Druid"
        | "Thought Dissector"
        | "Thought Shucker"
        | "Thrull Champion"
        | "Thunder Totem"
        | "Tideshaper Mystic"
        | "Time Vault"
        | "Timestream Navigator"
        | "Tinybones, Bauble Burglar"
        | "Tinybones, Trinket Thief"
        | "Tolaria"
        | "Tolsimir Wolfblood"
        | "Tomb of Urami"
        | "Tome of Legends"
        | "Tornado"
        | "Towering Titan"
        | "Trade Caravan"
        | "Trading Post"
        | "Transmogrant Altar"
        | "Triad of Fates"
        | "Triskaidekaphile"
        | "Tundra Kavu"
        | "Twinning Glass"
        | "Tyrite Sanctum"
        | "Ugin's Labyrinth"
        | "Underhanded Designs"
        | "Unnatural Selection"
        | "Unstable Frontier"
        | "Ursine Fylgja"
        | "Urza's Workshop"
        | "Vaevictis Asmadi"
        | "Valiant Veteran"
        | "Vantress Gargoyle"
        | "Vedalken Shackles"
        | "Venom, Deadly Devourer"
        | "Ventifact Bottle"
        | "Vhati il-Dal"
        | "Vintara Elephant"
        | "Vish Kal, Blood Arbiter" => batch560(n, db),
        "Vivien on the Hunt"
        | "Vivien, Champion of the Wilds"
        | "Vodalian Mystic"
        | "Vortex Elemental"
        | "Wakestone Gargoyle"
        | "Walking Wall"
        | "Wall of Forgotten Pharaohs"
        | "Wall of Vipers"
        | "Wand of Denial"
        | "Wandering Fumarole"
        | "War Balloon"
        | "War Barge"
        | "War Tax"
        | "Warden of the Inner Sky"
        | "Watchers of the Dead"
        | "Waterbender Ascension"
        | "Willow Satyr"
        | "Wingspan Mentor"
        | "Winter Soldier, Icy Assassin"
        | "Winter, Cursed Rider"
        | "Wishclaw Talisman"
        | "Wishing Well"
        | "Woe Strider"
        | "Wojek Apothecary"
        | "Wolverine, Best There Is"
        | "Wonderscape Sage"
        | "Wood Sage"
        | "Xathrid Slyblade"
        | "Yawgmoth, Thran Physician"
        | "Yes Man, Personal Securitron"
        | "Yue, the Moon Spirit"
        | "Zaxara, the Exemplary"
        | "Zektar Shrine Expedition"
        | "Zerapa Minotaur"
        | "Zimone, Paradox Sculptor"
        | "Zur, Eternal Schemer" => batch600(n, db),
        _ => panic!("not covered {n}"),
    }
}
fn batch0(n: &str, db: &mut DB) {
    match n {
        "Abstergo Entertainment" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let acts = g.legal_mana_actions(A, &|o| o == id);
            let mut seen = [false; 6];
            for act in acts {
                let mut h = g.clone();
                go(&mut h, act);
                settle(&mut h);
                for (i, n) in h.player(A).pool.counts().iter().enumerate() {
                    seen[i] |= *n == 1;
                }
            }
            assert!(seen.iter().all(|&v| v));
            let x = grave(&g, "Bone Saw");
            let z = act(&g, id, Some(O(x)));
            let a = &z.after;
            moved(a, x, Hand);
            moved(a, id, Exile);
            for p in [A, B] {
                assert!(a.player(p).graveyard.is_empty());
            }
        }
        "Abstruse Archaic" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            copy_case(&mut g, id, 1);
        }
        "Academy Elite" => {
            let (g, id) = fixture(db, n, "fresh", |_| {});
            let z = act(&g, id, None);
            loot(&z);
            assert_eq!(count(&z.paid, id, "P1P1"), 2);
        }
        "Action News Crew" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, None);
            z.counters(bear, "P1P1", 1);
            z.counters(foe, "P1P1", 0);
            z.draw(A, 1);
        }
        "Adarkar Valkyrie" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            let mut h = z.after;
            moveout(&mut h, foe);
            let x = moved(&h, h.obj(foe).moved_to.unwrap(), Battlefield);
            assert_eq!(h.obj(x).controller, A);
        }
        "Adric, Mathematical Genius" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            copy_case(&mut g, id, 1);
            let y = pw(&g, id, 1);
            moved(&y.after, id, Graveyard);
            assert_eq!(y.after.player(A).life, 40);
            assert!(y.after.stack.is_empty());
        }
        "Aetherflux Car" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "CHARGE", 121);
            let z = act(&g, id, None);
            assert_eq!(advance(&z.after).active, A);
        }
        "Aethersquall Ancient" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            g.players[0].counters.insert(kind("ENERGY"), 8);
            let z = act(&g, id, None);
            moved(&z.after, bear, Hand);
            moved(&z.after, foe, Hand);
            assert!(z.after.battlefield.contains(&id));
        }
        "Agatha's Soul Cauldron" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let x = grave(&g, "Walking Corpse");
            let z = act(&g, id, Some(O(x)));
            moved(&z.after, x, Exile);
            z.counters(bear, "P1P1", 1);
        }
        "Alexander, Ship's Fool" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Wind Drake");
            });
            let z = act(&g, id, None);
            z.draw(A, 1);
            z.draw(B, 1);
            z.life(B, -3);
        }
        "Altar of the Pantheon" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W U B R G");
            let h = use_mana(&g, id);
            assert_eq!(h.player(A).life, 41);
        }
        "Ambush Commander" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.body(bear, 3, 3);
            assert_eq!(
                size(&z.paid, A, CardType::Creature) + 1,
                size(&g, A, CardType::Creature)
            );
        }
        "Angrath, Captain of Chaos" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .remove(1);
            });
            seed(&mut g, id, "LOYALTY", 4);
            let z = act(&g, id, None);
            z.tokens(A, 1, "Army", Some((2, 2)), false, &[Menace]);
        }
        "Anurid Brushhopper" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let mut h = z.after;
            let e = moved(&h, id, Exile);
            end(&mut h);
            moved(&h, e, Battlefield);
        }
        "Apocalypse Hydra" => {
            let (g, id) = fixture(db, n, "fresh", |_| {});
            let z = act(&g, id, Some(P(B)));
            z.life(B, -1);
            assert_eq!(count(&z.paid, id, "P1P1"), 2);
        }
        "Apothecary White" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            token_fixture(&mut g, db, "Food", 2);
            let z = activate(&g, id, 0, None, 2);
            z.tokens(A, 2, "Human", Some((1, 1)), false, &[]);
        }
        "Arcade Gannon" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            loot(&z);
            z.counters(id, "QUEST", 1);
        }
        "Arcane Investigator" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).hand.len(), 5);
            assert_eq!(z.after.player(A).library.len(), 23);
        }
        "Arcane Spyglass" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.draw(A, 1);
            z.counters(id, "CHARGE", 1);
            seed(&mut g, id, "CHARGE", 3);
            let y = pw(&g, id, 1);
            y.draw(A, 1);
            assert_eq!(count(&y.paid, id, "CHARGE"), 0);
        }
        "Archaeomancer's Spade" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            restricted(&g, id, 2);
        }
        "Archangel Elspeth" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, id, "LOYALTY", 6);
            let z = act(&g, id, None);
            z.tokens(A, 1, "Soldier", Some((1, 1)), false, &[Lifelink]);
            let h = mode(&g, id, 1, O(bear));
            h.counters(bear, "P1P1", 2);
            h.gain(bear, Flying);
            assert!(ch(&h.after, bear, "Angel"));
            let u = pw(&g, id, 2);
            moved(&u.after, grave(&g, "Walking Corpse"), Battlefield);
        }
        "Arcum's Weathervane" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let h = mode(&g, id, 1, O(x));
            let mut a = h.after;
            untap(&mut a, id);
            let z = mode(&a, id, 0, O(x));
            assert!(!legal(&z.after, id, 0));
        }
        "Arenson's Aura" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Exploration");
            });
            let x = field(&g, B, "Exploration");
            let z = act(&g, id, Some(O(x)));
            moved(&z.after, x, Graveyard);
            let e = reserve(&mut g, db, "Exploration", Hand);
            go(&mut g, Action::cast(e, vec![]));
            let c = g.obj(e).moved_to.unwrap();
            let z = mode(&g, id, 1, O(c));
            moved(&z.after, c, Graveyard);
        }
        "Argent Dais" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "OIL", 2);
            let z = act(&g, id, Some(O(foe)));
            moved(&z.after, foe, Exile);
            z.draw(B, 2);
        }
        "Arixmethes, Slumbering Isle" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "GU");
            seed(&mut g, id, "SLUMBER", 1);
            assert!(g.characteristics(id).is(CardType::Land));
            let _x = cast(&mut g, db, "Memnite", &[]);
            assert_eq!(count(&g, id, "SLUMBER"), 0);
            assert_eq!(pt(&g, id), (12, 12));
        }
        "Ashen Ghoul" => {
            let (mut g, id) = fixture(db, n, "graveyard", |_| {});
            for _ in 0..3 {
                reserve(&mut g, db, "Walking Corpse", Graveyard);
            }
            upkeep(&mut g);
            let z = act(&g, id, None);
            moved(&z.after, id, Battlefield);
        }
        "Ashling the Pilgrim" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 1);
            let h = pw(&z.after, id, 0);
            let k = pw(&h.after, id, 0);
            k.life(A, -3);
            k.life(B, -3);
            assert_eq!(k.after.obj(foe).damage, 3);
        }
        "Assembly Hall" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Walking Corpse");
            });
            let z = act(&g, id, None);
            moved(&z.after, top(&g), Hand);
        }
        "Astute Terraformer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.body(id, 2, 2);
            assert!(!legal(&z.after, id, 0));
        }
        "Atalya, Samite Master" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(bear)), 2);
            let mut h = z.after;
            cast(&mut h, db, "Shock", &[O(bear)]);
            assert!(h.battlefield.contains(&bear) && h.obj(bear).damage == 0);
        }
        "Atarka Beastbreaker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.body(id, 4, 4);
        }
        "Auriok Siege Sled" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let enemy_mem = field(&g, B, "Memnite");
            let _z = act(&g, id, Some(O(enemy_mem)));
            let h = mode(&g, id, 1, O(enemy_mem));
            assert!(!h.after.can_block(enemy_mem, id));
        }
        "Aven Windreader" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            assert_eq!(z.after.player(B).library, z.paid.player(B).library);
        }
        "Avengers Tower" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Universal Automaton");
            });
            constrained(&g, id, 1, true);
            let z = act(&g, id, None);
            moved(&z.after, top(&g), Hand);
        }
        "Axgard Armory" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Bone Saw");
            });
            mana(&g, id, "W");
            let z = act(&g, id, None);
            moved(&z.after, top(&g), Hand);
            moved(&z.paid, id, Graveyard);
        }
        "Ba Sing Se" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "G");
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            z.counters(x, "P1P1", 2);
            assert_eq!(pt(&z.after, x), (2, 2));
        }
        "Back from the Brink" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(tokens_by_flag(&z.after).len(), 1);
            assert_eq!(z.paid.player(A).exile.len(), 1);
        }
        "Balduvian Trading Post" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            mana(&g, id, "CR");
            enemy(&mut g, foe);
            let z = act(&g, id, Some(O(foe)));
            assert_eq!(z.after.obj(foe).damage, 1);
            let (h, x) = fixture(db, n, "hand", |_| {});
            let s = play(&h, x);
            moved(&s, x, Battlefield);
            assert!(s
                .player(A)
                .graveyard
                .iter()
                .any(|&c| s.obj(c).card.name == "Mountain"));
            let (h, x) = fixture(db, n, "hand", |f| {
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|c| c != "Mountain")
            });
            moved(&play(&h, x), x, Graveyard);
        }
        "Balthor the Defiled" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            moved(&z.after, grave(&g, "Walking Corpse"), Battlefield);
            assert!(z.after.player(A).graveyard.contains(&grave(&g, "Memnite")));
        }
        "Banquet Guests" => {
            let (mut g, id) = fixture(db, n, "fresh", |_| {});
            seed(&mut g, id, "P1P1", 2);
            token_fixture(&mut g, db, "Food", 1);
            let z = act(&g, id, None);
            z.gain(id, Indestructible);
        }
        _ => unreachable!(),
    }
}

fn batch40(n: &str, db: &mut DB) {
    match n {
        "Baylen, the Haymaker" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            token_fixture(&mut g, db, "Memnite", 4);
            let h = use_mana(&g, id);
            assert_eq!(
                h.battlefield
                    .iter()
                    .filter(|&&c| h.obj(c).token && h.obj(c).tapped)
                    .count(),
                2
            );
            let z = act(&g, id, None);
            z.draw(A, 1);
            let z = activate(&g, id, 1, None, 0);
            z.counters(id, "P1P1", 3);
            z.gain(id, Trample);
        }
        "Beledros Witherbloom" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            tapped(&mut g, x);
            let z = act(&g, id, None);
            assert_eq!(z.paid.player(A).life, 30);
            assert!(!z.after.obj(x).tapped && !legal(&z.after, id, 0));
        }
        "Bident of Thassa" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            g = advance(&g);
            until(&mut g, |h| h.pending().player() == Some(A) && quiet(h));
            let z = act(&g, id, None);
            forced(&z.after);
        }
        "Biogenic Ooze" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Ooze", Some((2, 2)), false, &[]);
        }
        "Birthing Hulk" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.obj(id).regen_shields, 1);
            super::regen(&z.after, db, id);
        }
        "Bladewing the Risen" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let auto = field(&g, A, "Universal Automaton");
            let z = act(&g, id, None);
            z.body(auto, 1, 1);
            z.body(id, 1, 1);
            z.body(bear, 0, 0);
        }
        "Blighted Nightmare" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = grave(&g, "Walking Corpse");
            let z = activate(&g, id, 0, Some(O(x)), 2);
            moved(&z.after, x, Battlefield);
            moved(&z.paid, id, Hand);
        }
        "Blind Seer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let saw = field(&g, A, "Bone Saw");
            let z = act(&g, id, Some(O(saw)));
            assert_ne!(
                z.after.characteristics(saw).colors,
                g.characteristics(saw).colors
            );
        }
        "Blitzball" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Isamaru, Hound of Konda");
            });
            mana(&g, id, "W U B R G");
            assert!(!legal(&g, id, 0));
            let x = field(&g, A, "Isamaru, Hound of Konda");
            hit(&mut g, x);
            let z = act(&g, id, None);
            z.draw(A, 2);
        }
        "Blitzball Stadium" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, bear, "P1P1", 1);
            let z = act(&g, id, Some(O(bear)));
            let mut h = z.after;
            hit(&mut h, bear);
            assert_eq!(h.player(A).hand.len(), 5);
        }
        "Bloodline Shaman" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Universal Automaton");
            });
            let z = act(&g, id, None);
            moved(&z.after, top(&g), Hand);
        }
        "Bloodthirsty Blade" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            assert_eq!(z.after.obj(id).attached_to, Some(foe));
            z.body(foe, 2, 0);
        }
        "Bloodthirsty Ogre" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, None);
            z.counters(id, "DEVOTION", 1);
            let h = use_after(&z.after, id, 1, Some(O(foe)));
            h.body(foe, -1, -1);
        }
        "Bounty Hunter" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            z.counters(foe, "BOUNTY", 1);
            let h = use_after(&z.after, id, 1, Some(O(foe)));
            moved(&h.after, foe, Graveyard);
        }
        "Boxing Ring" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            assert!(!legal(&g, id, 0));
            let x = example(
                &mut g,
                "Name:Test\nManaCost:4\nTypes:Creature Giant\nPT:5/5",
                Hand,
            );
            go(&mut g, Action::cast(x, vec![]));
            settle(&mut g);
            moved(&g, foe, Graveyard);
            let z = act(&g, id, None);
            z.tokens(A, 1, "Treasure", None, false, &[]);
        }
        "Bre of Clan Stoutarm" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.gain(bear, Flying);
            z.gain(bear, Lifelink);
        }
        "Bronzebeak Foragers" => {
            let (mut g, _id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let id = cast(&mut g, db, n, &[]);
            let c = moved(&g, foe, Exile);
            let z = activate(&g, id, 0, Some(O(c)), 4);
            moved(&z.after, c, Graveyard);
            z.life(A, 4);
        }
        "Brotherhood Scribe" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, None);
            z.body(bear, 1, 1);
            z.body(foe, 0, 0);
        }
        "Bucknard's Everfull Purse" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert!((1..=4).contains(&tokens(&z.after, "Treasure").len()));
            assert_eq!(z.after.obj(id).controller, B);
        }
        "Butch DeLoria, Tunnel Snake" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.gain(bear, Menace);
            assert!(ch(&z.after, bear, "Rogue"));
        }
        "Butcher of the Horde" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert!(
                has(&z.after, id, Vigilance)
                    || has(&z.after, id, Haste)
                    || has(&z.after, id, Lifelink)
            );
        }
        "Cabal Inquisitor" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            assert_eq!(z.after.player(B).hand.len(), 3);
        }
        "Callous Oppressor" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let id = cast(&mut g, db, n, &[]);
            g = advance(&advance(&g));
            take(&g, id, 0, foe);
        }
        "Candlestick" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.draw(A, 1);
            moved(&z.paid, id, Graveyard);
        }
        "Candletrap" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let id = cast(&mut g, db, n, &[O(foe)]);
            let z = act(&g, id, None);
            moved(&z.after, foe, Exile);
            moved(&z.paid, id, Graveyard);
        }
        "Captivating Crossroads" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            g = play(&g, id);
            let id = field(&g, A, n);
            untap(&mut g, id);
            mana(&g, id, "W");
        }
        "Cave of the Frost Dragon" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W");
            let _h = animated(&g, id, "Dragon", 3, 4, &[Flying]);
        }
        "Cavernous Maw" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C");
            assert!(!legal(&g, id, 0));
            for _ in 0..3 {
                reserve(&mut g, db, "Cavernous Maw", Graveyard);
            }
            animated(&g, id, "Elemental", 3, 3, &[]);
        }
        "Celestial Colonnade" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W U");
            let _h = animated(&g, id, "Elemental", 4, 4, &[Flying, Vigilance]);
        }
        "Cephalid Snitch" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let x = example(
                &mut g,
                "Name:Probe\nTypes:Creature\nPT:3/3\nK:Protection from black",
                Battlefield,
            );
            let z = act(&g, id, Some(O(x)));
            assert!(z.after.card_view(x).keywords.len() < g.card_view(x).keywords.len());
        }
        "Chainflinger" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            z.life(B, -1);
            mode(&g, id, 1, P(B)).life(B, -2);
        }
        "Chandra, Gremlin Wrangler" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "LOYALTY", 5);
            let z = act(&g, id, None);
            z.tokens(A, 1, "Gremlin", Some((2, 2)), false, &[]);
            mode(&g, id, 1, P(B)).life(B, -1);
        }
        "Chandra, Hope's Beacon" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "LOYALTY", 5);
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).pool.counts().iter().sum::<u32>(), 2);
            let z = pw(&g, id, 1);
            for &c in g.player(A).library.iter().rev().take(5) {
                moved(&z.after, c, Exile);
            }
            let z = activate(&g, id, 2, Some(P(B)), 2);
            z.life(B, -2);
        }
        "Char-Dog" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, 3);
            moved(&z.paid, id, Graveyard);
        }
        "Charforger" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "OIL", 3);
            let z = act(&g, id, None);
            let x = moved(&z.after, top(&g), Exile);
            let h = play(&z.after, x);
            moved(&h, x, Battlefield);
        }
        "Chittering Skitterling" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            assert!(!legal(&g, id, 0));
            g.players[1].counters.insert(kind("POISON"), 3);
            g.refresh();
            let z = act(&g, id, None);
            z.draw(A, 1);
            assert!(!legal(&z.after, id, 0));
        }
        "Chitterspitter" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Squirrel", Some((1, 1)), false, &[]);
        }
        "Chocobo Camp" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "G");
            let z = act(&g, id, None);
            z.tokens(A, 1, "Bird", Some((2, 2)), false, &[]);
            let b = tokens(&z.after, "Bird")[0];
            let a = play(&z.after, hand(&g, "Forest"));
            assert_eq!(pt(&a, b), (3, 2));
        }
        "Chrome Mox" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let id = cast(&mut g, db, n, &[]);
            mana(&g, id, "B");
        }
        "Chthonian Nightmare" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            g.players[0].counters.insert(kind("ENERGY"), 3);
            let x = grave(&g, "Walking Corpse");
            let z = activate(&g, id, 0, Some(O(x)), 2);
            moved(&z.after, x, Battlefield);
            moved(&z.paid, id, Hand);
        }
        _ => unreachable!(),
    }
}

fn batch80(n: &str, db: &mut DB) {
    match n {
        "Churning Reservoir" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            assert!(!legal(&g, id, 0));
            seed(&mut g, bear, "OIL", 1);
            moveout(&mut g, bear);
            let z = act(&g, id, None);
            z.tokens(A, 1, "Goblin", Some((1, 1)), false, &[]);
        }
        "Circling Vultures" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let z = act(&g, id, None);
            moved(&z.paid, id, Graveyard);
        }
        "Clockwork Hydra" => {
            let (mut g, id) = fixture(db, n, "fresh", |_| {});
            seed(&mut g, id, "P1P1", 4);
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 1);
        }
        "Codsworth, Handy Helper" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let saw = field(&g, A, "Bone Saw");
            restricted(&g, id, 2);
            let z = multi(&mut g, id, 0, &[O(saw), O(bear)], 0);
            z.body(bear, 1, 0);
        }
        "Coin of Fate" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).library.len(), 25);
            assert!(z
                .after
                .battlefield
                .iter()
                .any(|&c| !g.battlefield.contains(&c) && z.after.obj(c).tapped));
        }
        "Collector's Cage" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.counters(bear, "P1P1", 1);
        }
        "Colossal Rattlewurm" => {
            let (g, id) = fixture(db, n, "graveyard", |f| {
                front(f, "Desert");
            });
            let z = act(&g, id, None);
            let t = moved(&z.after, top(&g), Battlefield);
            assert!(z.after.obj(t).tapped);
        }
        "Colossus of Akros" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 10);
            z.gain(id, Trample);
        }
        "Contested Game Ball" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "POINT", 4);
            let z = act(&g, id, None);
            z.draw(A, 1);
            moved(&z.after, id, Graveyard);
            z.tokens(A, 1, "Treasure", None, false, &[]);
        }
        "Convergence of Dominion" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.mill(A, 3);
        }
        "Country Roads" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W");
            let z = act(&g, id, None);
            z.tokens(A, 1, "Pilot", Some((1, 1)), false, &[]);
        }
        "Crater Elemental" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            moved(&z.after, foe, Graveyard);
            assert_eq!(pt(&pw(&g, id, 1).after, id).0, 8);
        }
        "Crovax the Cursed" => {
            let (mut g, id) = fixture(db, n, "fresh", |_| {});
            seed(&mut g, id, "P1P1", 4);
            let z = act(&g, id, None);
            z.gain(id, Flying);
        }
        "Crown of Doom" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            assert_eq!(z.after.obj(id).controller, B);
        }
        "Crown of the Ages" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let x = cast(&mut g, db, "Pacifism", &[O(foe)]);
            let z = act(&g, id, Some(O(x)));
            assert_ne!(z.after.obj(x).attached_to, Some(foe));
            assert!(z.after.obj(x).attached_to.is_some());
        }
        "Cryotheory Adept" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            z.counters(foe, "STUN", 1);
            assert!(z.after.obj(foe).tapped);
        }
        "Currency Converter" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            loot(&z);
            assert_eq!(z.after.player(A).exile.len(), 1);
            let h = use_after(&z.after, id, 1, None);
            h.tokens(A, 1, "Rogue", Some((2, 2)), false, &[]);
        }
        "Cursed Scroll" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["hand"] = json!(["Forest"]);
            });
            start(&mut g, id, None);
            name(&mut g, "Forest");
            assert_eq!(g.player(A).life + g.player(B).life, 78);
        }
        "Cursed Wombat" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 3);
        }
        "Cybernetica Datasmith" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(A)));
            z.draw(A, 1);
            z.tokens(B, 1, "Robot", Some((4, 4)), false, &[]);
        }
        "Cytoplast Root-Kin" => {
            let (mut g, id) = fixture(db, n, "fresh", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, bear, "P1P1", 1);
            let z = act(&g, id, Some(O(bear)));
            z.counters(bear, "P1P1", -1);
            z.counters(id, "P1P1", 1);
        }
        "Dawn-Blessed Pennant" => {
            let (mut g, _id) = fixture(db, n, "hand", |f| {
                plus(f, 0, "graveyard", "Universal Automaton");
            });
            let id = cast(&mut g, db, n, &[]);
            let x = grave(&g, "Universal Automaton");
            let z = act(&g, id, Some(O(x)));
            moved(&z.after, x, Hand);
        }
        "Dawnhart Mentor" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.body(bear, 3, 3);
            z.gain(bear, Trample);
        }
        "Death's Oasis" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, 4);
        }
        "Death-Mask Duplicant" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "graveyard", "Wind Drake");
            });
            let x = grave(&g, "Wind Drake");
            let z = act(&g, id, Some(O(x)));
            moved(&z.after, x, Exile);
            z.gain(id, Flying);
        }
        "Declaration of Naught" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            go(&mut g, Action::cast(id, vec![]));
            name(&mut g, "Walking Corpse");
            let id = field(&g, A, n);
            let x = spell(&mut g, db, "Walking Corpse", &[]);
            let z = act(&g, id, None);
            moved(&z.after, x, Graveyard);
        }
        "Dedicated Dollmaker" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            token_fixture(&mut g, db, "Memnite", 1);
            let z = act(&g, id, None);
            z.gain(tokens_by_flag(&g)[0], Indestructible);
            assert!(!legal(&z.after, id, 0));
        }
        "Defiant Vanguard" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Universal Automaton");
            });
            let z = act(&g, id, None);
            moved(&z.after, top(&g), Battlefield);
        }
        "Deftblade Elite" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let mut h = z.after;
            hit(&mut h, id);
            assert_eq!(h.player(B).life, 40);
        }
        "Denethor, Ruling Steward" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, 1);
            z.life(B, -1);
        }
        "Detention Vortex" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let id = cast(&mut g, db, n, &[O(foe)]);
            assert!(!legal(&g, id, 0));
            g = advance(&g);
            let a = g
                .legal_actions_of_card(B, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            go(&mut g, a);
            settle(&mut g);
            moved(&g, id, Graveyard);
        }
        "Diminished Returner" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let z = act(&g, id, None);
            let x = moved(&z.after, id, Battlefield);
            assert_eq!(pt(&z.after, x), (3, 2));
            assert!(z.after.obj(x).tapped);
        }
        "Discerning Financier" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            token_fixture(&mut g, db, "Treasure", 1);
            let c = tokens_by_flag(&g)[0];
            let z = act(&g, id, Some(O(c)));
            z.draw(A, 1);
            assert_eq!(z.after.obj(c).controller, B);
        }
        "Doctor Doom, Unrivaled" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.draw(A, 1);
            z.life(A, -1);
        }
        "Domesticated Watercourse" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "U B");
            let z = act(&g, id, None);
            assert!(ch(&z.after, id, "Equipment"));
            assert!(!ch(&advance(&z.after), id, "Equipment"));
        }
        "Door to Nothingness" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            start(&mut g, id, Some(P(B)));
            until(&mut g, |h| h.player(B).lost);
            assert!(!g.player(A).lost);
        }
        "Downdraft" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let fly = field(&g, B, "Wind Drake");
            let z = act(&g, id, Some(O(fly)));
            assert!(!has(&z.after, fly, Flying));
            moved(&pw(&g, id, 1).after, fly, Graveyard);
        }
        "Draconautics Engineer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, None);
            z.gain(bear, Haste);
            z.counters(id, "P1P1", 1);
            pw(&g, id, 1).tokens(A, 1, "Dragon", Some((4, 4)), false, &[Flying]);
        }
        "Dragon Typhoon" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Dragon", Some((4, 4)), false, &[Flying]);
        }
        "Dragon Whisperer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.gain(id, Flying);
            pw(&g, id, 1).body(id, 1, 0);
            pw(&g, id, 2).tokens(A, 1, "Dragon", Some((4, 4)), false, &[Flying]);
        }
        _ => unreachable!(),
    }
}

fn batch120(n: &str, db: &mut DB) {
    match n {
        "Dragon-Cursed Halls" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            mana(&g, id, "C");
            let z = act(&g, id, Some(O(bear)));
            let mut a = z.after;
            hit(&mut a, bear);
            assert_eq!(tokens(&a, "Treasure").len(), 1);
        }
        "Dragon-Scarred Bear" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.obj(id).regen_shields, 1);
            super::regen(&z.after, db, id);
        }
        "Dragonborn Immolator" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.body(id, 1, 0);
        }
        "Dragonstorm Globe" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W U B R G");
            let x = cast(&mut g, db, "Universal Automaton", &[]);
            assert_eq!(count(&g, x, "P1P1"), 1);
        }
        "Dread Wanderer" => {
            let (g, id) = fixture(db, n, "graveyard", |f| {
                f["players"][0]["hand"] = json!(["Forest"]);
            });
            let z = act(&g, id, None);
            let e = moved(&z.after, id, Battlefield);
            assert!(z.after.obj(e).tapped);
        }
        "Dreadlight Monstrosity" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            reserve(&mut g, db, "Memnite", Exile);
            let z = act(&g, id, None);
            unblock(&g, &z.after, foe, id);
        }
        "Dream Thrush" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            assert!(!ch(&z.after, x, "Forest"));
        }
        "Dromoka Monument" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "G W");
            let _h = animated(&g, id, "Dragon", 4, 4, &[Flying]);
        }
        "Drudge Spell" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Skeleton", Some((1, 1)), false, &[]);
            let mut h = z.after;
            moveout(&mut h, id);
            assert!(tokens(&h, "Skeleton").is_empty());
        }
        "Duchess, Wayward Tavernkeep" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let saw = field(&g, A, "Bone Saw");
            seed(&mut g, saw, "QUEST", 1);
            let z = act(&g, id, None);
            z.tokens(A, 1, "Junk", None, false, &[]);
            assert_eq!(count(&z.paid, saw, "QUEST"), 0);
        }
        "Duggan, Private Detective" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            assert_eq!(pt(&g, id).0, 4);
            moved(&z.after, foe, Graveyard);
        }
        "Dungeon Descent" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Isamaru, Hound of Konda");
            });
            mana(&g, id, "C");
            let z = act(&g, id, None);
            assert!(z.after.seat.dungeons.contains_key(&A));
        }
        "Dungeon Map" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C");
            let z = act(&g, id, None);
            assert!(z.after.seat.dungeons.contains_key(&A));
        }
        "Dungeoneer's Pack" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, 3);
            z.tokens(A, 1, "Treasure", None, false, &[]);
            assert!(z.after.seat.dungeons.contains_key(&A));
            assert_eq!(z.after.player(A).hand.len(), 6);
        }
        "Dusk Legion Sergeant" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let z = act(&g, id, None);
            z.gain(auto, Persist);
        }
        "Duskfang Mentor" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let x = example(
                &mut g,
                "Name:Probe\nTypes:Creature\nPT:2/2\nK:Lifelink",
                Battlefield,
            );
            let z = act(&g, id, None);
            z.counters(x, "P1P1", 1);
            z.counters(bear, "P1P1", 0);
            targeted_entry(db, n, "LIFELINK", Some(Lifelink));
        }
        "Duskmantle Guildmage" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let h = mode(&z.after, id, 1, P(B));
            h.mill(B, 2);
            h.life(B, -2);
        }
        "Dynaheir, Invoker Adept" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let mut h = z.after;
            let x = example(
                &mut h,
                "Name:Probe\nTypes:Artifact\nA:AB$ GainLife | Cost$ 4 | LifeAmount$ 2",
                Battlefield,
            );
            act(&h, x, None).life(A, 4);
        }
        "Eagle's Rescue" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let mem = field(&g, A, "Memnite");
            let z = act(&g, id, Some(O(mem)));
            z.body(mem, 2, 2);
            z.gain(mem, Flying);
            moved(&z.after, id, Battlefield);
        }
        "Eater of the Dead" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            tapped(&mut g, id);
            let x = grave(&g, "Walking Corpse");
            let z = act(&g, id, Some(O(x)));
            moved(&z.after, x, Exile);
            assert!(!z.after.obj(id).tapped);
        }
        "Ebony Horse" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            atk(&mut g, bear);
            let z = act(&g, id, Some(O(bear)));
            assert!(!z.after.obj(bear).tapped);
            let mut h = z.after;
            until(&mut h, |s| s.step == Step::Main2 && quiet(s));
            assert_eq!(h.player(B).life, 40);
        }
        "Echo Chamber" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let mut h = z.after;
            let x = tokens_by_flag(&h)[0];
            assert!(has(&h, x, Haste));
            end(&mut h);
            assert!(!h.battlefield.contains(&x));
        }
        "Eclipsed Realms" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            g = play(&g, id);
            let id = field(&g, A, n);
            constrained(&g, id, 1, true);
        }
        "Eight-and-a-Half-Tails" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let saw = field(&g, A, "Bone Saw");
            let z = act(&g, id, Some(O(bear)));
            assert_ne!(z.after.card_view(bear).keywords, g.card_view(bear).keywords);
            let h = mode(&g, id, 1, O(saw));
            assert_ne!(
                h.after.characteristics(saw).colors,
                g.characteristics(saw).colors
            );
        }
        "Elite Arcanist" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let id = cast(&mut g, db, n, &[]);
            g = advance(&advance(&g));
            let z = activate(&g, id, 0, None, 1);
            assert_eq!(z.after.player(B).life + z.after.player(A).life, 78);
        }
        "Elsewhere Flask" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, None);
            assert!(!ch(&z.after, x, "Forest"));
            assert!(ch(&advance(&z.after), x, "Forest"));
        }
        "Elspeth, Sun's Nemesis" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, id, "LOYALTY", 6);
            let z = act(&g, id, Some(O(bear)));
            z.body(bear, 2, 1);
            pw(&g, id, 1).tokens(A, 2, "Soldier", Some((1, 1)), false, &[]);
            pw(&g, id, 2).life(A, 5);
        }
        "Elven Passage" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, 0);
            assert_eq!(z.paid.player(A).life, 39);
            assert_eq!(size(&z.after, A, CardType::Land), 19);
        }
        "Elvenking's Halls" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            mana(&g, id, "G U");
            let z = act(&g, id, Some(O(auto)));
            z.counters(auto, "P1P1", 2);
            moved(&z.paid, id, Graveyard);
        }
        "Elvish Warmaster" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let z = act(&g, id, None);
            z.body(auto, 2, 2);
            z.gain(auto, Deathtouch);
        }
        "Essence Bottle" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "ELIXIR", 1);
            use_after(&z.after, id, 1, None).life(A, 2);
        }
        "Essence Reliquary" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            moved(&z.after, bear, Hand);
        }
        "Eumidian Hatchery" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "B");
            let mut h = use_mana(&g, id);
            assert_eq!(h.player(A).life, 39);
            assert_eq!(count(&h, id, "HATCHLING"), 1);
            moveout(&mut h, id);
            assert_eq!(tokens(&h, "Insect").len(), 1);
        }
        "Evereth, Viceroy of Plunder" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 1);
            assert!(!has(&z.after, id, Lifelink));
            let (mut h, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|c| {
                        c == n
                            || matches!(
                                c.as_str(),
                                Some(
                                    "Forest"
                                        | "Island"
                                        | "Mountain"
                                        | "Swamp"
                                        | "Plains"
                                        | "Wastes"
                                )
                            )
                    });
            });
            token_fixture(&mut h, db, "Treasure", 1);
            let z = act(&h, id, None);
            z.gain(id, Lifelink);
            z.counters(id, "P1P1", 1);
            assert!(!has(&advance(&z.after), id, Lifelink));
        }
        "Evie Frye" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            loot(&z);
        }
        "Evolving Door" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .remove(0);
            });
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).library.len(), 23);
            assert!(z.after.battlefield.iter().any(
                |&c| z.after.obj(c).card.name == "Wind Drake" && z.after.obj(c).controller == A
            ));
        }
        "Experimental Frenzy" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            moved(&z.after, id, Graveyard);
        }
        "Eye of Doom" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            for c in [foe, bear] {
                seed(&mut g, c, "DOOM", 1);
            }
            let z = act(&g, id, None);
            for c in [foe, bear] {
                moved(&z.after, c, Graveyard);
            }
        }
        "Fabled Passage" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(size(&z.after, A, CardType::Land), 19);
            assert!(z
                .after
                .battlefield
                .iter()
                .any(|&c| !g.battlefield.contains(&c) && !z.after.obj(c).tapped));
        }
        "Fain, the Broker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let large = field(&g, A, "Rumbling Baloth");
            let z = act(&g, id, Some(O(large)));
            z.counters(large, "P1P1", 2);
            use_after(&z.after, id, 1, None).tokens(A, 1, "Treasure", None, false, &[]);
            pw(&g, id, 2).tokens(A, 1, "Inkling", Some((2, 1)), false, &[Flying]);
            assert!(!pw(&z.after, id, 3).after.obj(id).tapped);
        }
        _ => unreachable!(),
    }
}

fn batch160(n: &str, db: &mut DB) {
    match n {
        "Farid, Enterprising Salvager" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 1);
            z.gain(id, Menace);
            assert!(!has(&advance(&z.after), id, Menace));
            assert_eq!(tokens_by_flag(&z.after).len(), 1);
        }
        "Federation Outpost" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            g = play(&g, id);
            let id = field(&g, A, n);
            mana(&g, id, "W");
            assert_eq!(g.player(A).life, 42);
        }
        "Feldon of the Third Path" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = grave(&g, "Walking Corpse");
            let z = act(&g, id, Some(O(x)));
            let mut h = z.after;
            let t = tokens_by_flag(&h)[0];
            assert!(has(&h, t, Haste) && h.characteristics(t).is(CardType::Artifact));
            end(&mut h);
            assert!(!h.battlefield.contains(&t));
        }
        "Felothar the Steadfast" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.draw(A, 2);
            assert_eq!(z.after.player(A).hand.len(), 4);
        }
        "Festival of Embers" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            moved(&z.after, id, Exile);
        }
        "Filigree Vector" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Universal Automaton");
            });
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, bear, "P1P1", 1);
            let z = act(&g, id, None);
            z.counters(bear, "P1P1", 1);
            targeted_entry(db, n, "P1P1", None);
        }
        "Fire Lord Ozai" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let x = moved(&z.after, *g.player(B).library.last().unwrap(), Exile);
            let h = play(&z.after, x);
            moved(&h, x, Battlefield);
        }
        "Fire Nation Turret" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][1]["life"] = json!(80);
            });
            let z = act(&g, id, None);
            z.counters(id, "CHARGE", 1);
            seed(&mut g, id, "CHARGE", 50);
            mode(&g, id, 1, P(B)).life(B, -50);
        }
        "Flowstone Sculpture" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 1);
        }
        "Forge of Heroes" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C");
            assert!(!legal(&g, id, 0));
        }
        "Foriysian Totem" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "R");
            let _h = animated(&g, id, "Giant", 4, 4, &[Trample]);
        }
        "Forsworn Paladin" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, None);
            z.tokens(A, 1, "Treasure", None, false, &[]);
            let h = mode(&g, id, 1, O(bear));
            h.body(bear, 2, 0);
            assert!(!has(&h.after, bear, Deathtouch));
        }
        "Fortified Beachhead" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let auto = field(&g, A, "Universal Automaton");
            mana(&g, id, "W U");
            let z = act(&g, id, None);
            z.body(auto, 1, 1);
            z.body(bear, 0, 0);
        }
        "Fractured Powerstone" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C");
            let z = act(&g, id, None);
            assert!(z.paid.obj(id).tapped);
            assert!(z.after.seat.planechase.is_none());
            assert_eq!(format!("{:?}", z.paid.rng), format!("{:?}", z.after.rng));
        }
        "Frillscare Mentor" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let x = example(
                &mut g,
                "Name:Probe\nTypes:Creature\nPT:2/2\nK:Menace",
                Battlefield,
            );
            let z = act(&g, id, None);
            z.counters(x, "P1P1", 1);
            z.counters(bear, "P1P1", 0);
            targeted_entry(db, n, "MENACE", Some(Menace));
        }
        "Frontline Medic" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let x = example(&mut g, "Name:Probe\nManaCost:X\nTypes:Artifact", Hand);
            go(&mut g, Action::cast(x, vec![]));
            let x = g.obj(x).moved_to.unwrap();
            drain(&mut g);
            let z = act(&g, id, None);
            moved(&z.after, x, Graveyard);
        }
        "Futurist Operative" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            tapped(&mut g, id);
            let z = act(&g, id, None);
            assert!(!z.after.obj(id).tapped);
        }
        "Garruk, Primal Hunter" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "LOYALTY", 6);
            let z = act(&g, id, None);
            z.tokens(A, 1, "Beast", Some((3, 3)), false, &[]);
            pw(&g, id, 1).draw(A, 4);
            pw(&g, id, 2).tokens(A, 18, "Wurm", Some((6, 6)), false, &[]);
        }
        "Garruk, Unleashed" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Wind Drake");
            });
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, id, "LOYALTY", 7);
            let z = act(&g, id, Some(O(bear)));
            z.body(bear, 3, 3);
            z.gain(bear, Trample);
            pw(&g, id, 1).tokens(A, 1, "Beast", Some((3, 3)), false, &[]);
            let mut h = pw(&g, id, 2).after;
            end(&mut h);
            assert_eq!(h.player(A).library.len() + 1, g.player(A).library.len());
            assert!(g.player(A).library.iter().any(|&c| h
                .obj(c)
                .moved_to
                .is_some_and(|k| h.obj(k).zone == Battlefield)));
        }
        "Gemstone Mine" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "MINING", 2);
            mana(&g, id, "W U B R G");
            let mut h = use_mana(&g, id);
            assert_eq!(count(&h, id, "MINING"), 1);
            untap(&mut h, id);
            moved(&use_mana(&h, id), id, Graveyard);
        }
        "Genju of the Fens" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let x = field(&g, A, "Swamp");
            let id = cast(&mut g, db, n, &[O(x)]);
            let z = act(&g, id, None);
            assert_eq!(pt(&z.after, x), (2, 2));
            assert!(ch(&z.after, x, "Spirit"));
        }
        "Geth, Thane of Contracts" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = grave(&g, "Hill Giant");
            let z = act(&g, id, Some(O(x)));
            let mut h = z.after;
            let c = moved(&h, x, Battlefield);
            moveout(&mut h, c);
            moved(&h, c, Exile);
        }
        "Ghost-Lit Redeemer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, 2);
            let (g, id) = fixture(db, n, "hand", |_| {});
            pw(&g, id, 1).life(A, 4);
        }
        "Ghost-Lit Warder" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let x = spell(&mut g, db, "Memnite", &[]);
            start(&mut g, id, None);
            drain(&mut g);
            settle(&mut g);
            moved(&g, x, Graveyard);
            let (mut h, id) = fixture(db, n, "hand", |_| {});
            let x = spell(&mut h, db, "Memnite", &[]);
            let action = h
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|m| matches!(m, Action::Activate { .. }))
                .expect("channel");
            go(&mut h, action);
            drain(&mut h);
            settle(&mut h);
            moved(&h, id, Graveyard);
            moved(&h, x, Graveyard);
        }
        "Giada, Font of Hope" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            restricted(&g, id, 1);
            let x = cast(&mut g, db, "Universal Automaton", &[]);
            assert_eq!(count(&g, x, "P1P1"), 2);
        }
        "Giant Slug" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let mut h = z.after;
            upkeep(&mut h);
            assert_ne!(h.card_view(id).keywords, g.card_view(id).keywords);
        }
        "Gilraen, Dúnedain Protector" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            blink(&z.after, bear);
        }
        "Gilt-Leaf Archdruid" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                for _ in 0..6 {
                    plus(f, 0, "battlefield", "Universal Automaton");
                }
            });
            let z = act(&g, id, Some(P(B)));
            assert_eq!(size(&z.after, B, CardType::Land), 0);
            assert_eq!(size(&z.after, A, CardType::Land), 21);
        }
        "Glaring Spotlight" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let large = field(&g, A, "Rumbling Baloth");
            let z = act(&g, id, None);
            z.gain(bear, Hexproof);
            z.gain(large, Hexproof);
        }
        "Glittering Lion" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let mut h = z.after;
            cast(&mut h, db, "Shock", &[O(id)]);
            assert_eq!(h.obj(id).damage, 2);
        }
        "Go-Shintai of Life's Origin" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "graveyard", "Exploration");
            });
            let x = grave(&g, "Exploration");
            let z = act(&g, id, Some(O(x)));
            moved(&z.after, x, Battlefield);
        }
        "Goblin Snowman" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            enemy(&mut g, foe);
            until(&mut g, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            go(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(id, foe)],
                },
            );
            until(&mut g, |h| quiet(h) && h.pending().player() == Some(A));
            let z = act(&g, id, Some(O(foe)));
            assert_eq!(z.after.obj(foe).damage, 1);
        }
        "Goblin Wizard" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "hand", "Universal Automaton");
            });
            let auto = field(&g, A, "Universal Automaton");
            let z = act(&g, id, None);
            moved(&z.after, hand(&g, "Universal Automaton"), Battlefield);
            let h = mode(&g, id, 1, O(auto));
            assert_ne!(h.after.card_view(auto).keywords, g.card_view(auto).keywords);
        }
        "Goblin-town" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            mana(&g, id, "B R");
            let z = act(&g, id, Some(O(auto)));
            z.counters(auto, "P1P1", 2);
            moved(&z.paid, id, Graveyard);
        }
        "Golgothian Sylex" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Urza's Tower");
            });
            let bear = field(&g, A, "Runeclaw Bear");
            let x = field(&g, A, "Urza's Tower");
            let z = act(&g, id, None);
            moved(&z.after, x, Graveyard);
            assert!(z.after.battlefield.contains(&bear));
        }
        "Golos, Tireless Pilgrim" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let x = moved(&z.after, top(&g), Exile);
            assert_eq!(z.after.player(A).exile.len(), 3);
            moved(&play(&z.after, x), x, Battlefield);
        }
        "Gore Vassal" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.counters(bear, "M1M1", 1);
            assert_eq!(z.after.obj(bear).regen_shields, 1);
        }
        "Gowron, Eager for Battle" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.gain(id, Trample);
            z.counters(id, "P1P1", 1);
        }
        "Grafted Butcher" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let z = act(&g, id, None);
            moved(&z.after, id, Battlefield);
            z.gain(auto, Menace);
        }
        "Great Arashin City" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "B");
            let z = act(&g, id, None);
            z.tokens(A, 1, "Spirit", Some((1, 1)), false, &[]);
            assert_eq!(z.after.player(A).graveyard.len(), 6);
        }
        _ => unreachable!(),
    }
}

fn batch200(n: &str, db: &mut DB) {
    match n {
        "Grixis Illusionist" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            assert!(!ch(&z.after, x, "Forest"));
        }
        "Gríma Wormtongue" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            z.life(B, -1);
        }
        "Guard Dogs" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            let mut h = z.after;
            hit(&mut h, bear);
            assert_eq!(h.player(B).life, 40);
        }
        "Guardian of New Benalia" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.gain(id, Indestructible);
            assert!(z.after.obj(id).tapped);
        }
        "Guy in the Chair" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            mana(&g, id, "W U B R G");
            let z = act(&g, id, Some(O(auto)));
            z.counters(auto, "P1P1", 1);
        }
        "HELIOS One" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            mana(&g, id, "C");
            let z = act(&g, id, None);
            let mut h = z.after;
            untap(&mut h, id);
            let z = activate(&h, id, 1, Some(O(auto)), 1);
            moved(&z.after, auto, Graveyard);
        }
        "Hadran, Naya Sunseeder" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W U B R G");
            let _x = cast(&mut g, db, "Rumbling Baloth", &[]);
            assert_eq!(g.player(A).library.len(), 23);
        }
        "Hallowed Healer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            for i in 0..2 {
                let h = mode(&g, id, i, P(A));
                let mut a = h.after;
                cast(&mut a, db, "Shock", &[P(A)]);
                assert_eq!(a.player(A).life, 40);
            }
        }
        "Hand of Vecna" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            assert_eq!(z.after.player(A).life, 36);
            assert_eq!(z.after.obj(id).attached_to, Some(bear));
        }
        "Haunted Plate Mail" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                let a = f["players"][0]["battlefield"].as_array_mut().unwrap();
                a.drain(0..4);
            });
            let z = act(&g, id, None);
            assert_eq!(pt(&z.after, id), (4, 4));
            assert!(!ch(&z.after, id, "Equipment"));
        }
        "Hazoret the Fervent" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(B, -2);
            assert_eq!(z.paid.player(A).hand.len(), 3);
        }
        "Hazoret, Godseeker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(bear)));
            unblock(&g, &z.after, foe, bear);
        }
        "Heart of Yavimaya" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            mana(&g, id, "G");
            let z = act(&g, id, Some(O(bear)));
            z.body(bear, 1, 1);
            let (h, x) = fixture(db, n, "hand", |_| {});
            let s = play(&h, x);
            moved(&s, x, Battlefield);
            assert!(s
                .player(A)
                .graveyard
                .iter()
                .any(|&c| s.obj(c).card.name == "Forest"));
            let (h, x) = fixture(db, n, "hand", |f| {
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|c| c != "Forest")
            });
            moved(&play(&h, x), x, Graveyard);
        }
        "Heartless Hidetsugu" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, -20);
            z.life(B, -20);
        }
        "Heckling Fiends" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            forced(&z.after);
        }
        "Hedge Whisperer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            assert_eq!(pt(&z.after, x), (5, 5));
            z.gain(x, Haste);
        }
        "Hex Parasite" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, bear, "P1P1", 2);
            let z = activate(&g, id, 0, Some(O(bear)), 2);
            z.counters(bear, "P1P1", -2);
            z.body(id, 2, 0);
        }
        "Hidden Retreat" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            spell(&mut g, db, "Shock", &[P(B)]);
            let z = act(&g, id, None);
            assert_eq!(z.after.player(B).life, 40);
        }
        "Hidetsugu, Devouring Chaos" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            reveal(&g, id, 2, Purpose::Scry);
            moved(&pw(&g, id, 1).after, top(&g), Exile);
        }
        "High Perfect Morcant" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Universal Automaton");
            });
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, bear, "P1P1", 1);
            let z = act(&g, id, None);
            z.counters(bear, "P1P1", 1);
        }
        "Hisoka, Minamo Sensei" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["hand"] = json!(["Forest"]);
            });
            let c = spell(&mut g, db, "Memnite", &[]);
            let z = act(&g, id, None);
            moved(&z.after, c, Graveyard);
        }
        "Hivis of the Scale" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 1, "battlefield", "Universal Automaton");
            });
            let x = field(&g, B, "Universal Automaton");
            take(&g, id, 0, x);
        }
        "Holographic Double" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).hand.len(), 5);
            assert_eq!(
                z.after
                    .player(A)
                    .hand
                    .iter()
                    .filter(|&&c| z.after.obj(c).card.name == "Walking Corpse")
                    .count(),
                2
            );
        }
        "Hoofprints of the Stag" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "HOOFPRINT", 4);
            let z = act(&g, id, None);
            z.tokens(A, 1, "Elemental", Some((4, 4)), false, &[Flying]);
        }
        "Horde of Notions" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "graveyard", "Universal Automaton");
            });
            let x = grave(&g, "Universal Automaton");
            let z = act(&g, id, Some(O(x)));
            field(&z.after, A, "Universal Automaton");
            assert!(!z.after.player(A).graveyard.contains(&x));
        }
        "Hornbash Mentor" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let x = example(
                &mut g,
                "Name:Probe\nTypes:Creature\nPT:2/2\nK:Trample",
                Battlefield,
            );
            let z = act(&g, id, None);
            z.counters(x, "P1P1", 1);
            z.counters(bear, "P1P1", 0);
            targeted_entry(db, n, "TRAMPLE", Some(Trample));
        }
        "Hourglass of the Lost" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W");
            let h = use_mana(&g, id);
            assert_eq!(count(&h, id, "TIME"), 1);
            seed(&mut g, id, "TIME", 2);
            let x = grave(&g, "Walking Corpse");
            let z = activate(&g, id, 0, None, 2);
            moved(&z.after, x, Battlefield);
            moved(&z.paid, id, Exile);
        }
        "Huatli, the Sun's Heart" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "LOYALTY", 6);
            let z = act(&g, id, None);
            z.life(A, 4);
        }
        "Hulk, Gamma Goliath" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 5);
            assert!(!legal(&z.after, id, 0));
        }
        "Hydra Broodmaster" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 2);
            z.counters(id, "P1P1", 2);
            z.tokens(A, 2, "Hydra", Some((2, 2)), false, &[]);
        }
        "Icatian Moneychanger" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "CREDIT", 3);
            until(&mut g, |h| {
                h.turn > 5 && h.active == A && h.step == Step::Upkeep && quiet(h)
            });
            let z = act(&g, id, None);
            z.life(A, 4);
        }
        "Iceberg" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "ICE", 1);
            let h = use_mana(&z.after, id);
            assert_eq!(h.player(A).pool.counts(), [0, 0, 0, 0, 0, 1]);
        }
        "Ichor Elixir" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "CC");
        }
        "Idol of Endurance" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let id = cast(&mut g, db, n, &[]);
            let z = act(&g, id, None);
            let mut h = z.after;
            let c = *h
                .player(A)
                .exile
                .iter()
                .find(|&&x| h.obj(x).card.name == "Walking Corpse")
                .unwrap();
            drain(&mut h);
            cast_legal(&mut h, c);
            settle(&mut h);
            field(&h, A, "Walking Corpse");
        }
        "Ignition Team" => {
            let (mut g, id) = fixture(db, n, "fresh", |_| {});
            seed(&mut g, id, "P1P1", 2);
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            assert_eq!(pt(&z.after, x), (4, 4));
        }
        "Ill-Gotten Inheritance" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            z.life(B, -4);
            z.life(A, 4);
        }
        "Immortus, Master of Eternity" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 1);
            for p in [A, B] {
                assert_eq!(z.after.player(p).hand.len(), 7);
                assert!(z.after.player(p).graveyard.is_empty());
            }
            let h = advance(&advance(&g));
            restricted(&h, id, 1);
        }
        "Incandescent Soulstoke" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "hand", "Universal Automaton");
            });
            let z = act(&g, id, None);
            let mut h = z.after;
            let c = moved(&h, hand(&g, "Universal Automaton"), Battlefield);
            assert!(has(&h, c, Haste));
            end(&mut h);
            moved(&h, c, Graveyard);
        }
        "Incubation Druid" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W U B R G C");
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 3);
            mana(&z.after, id, "WWW UUU BBB RRR GGG CCC");
        }
        "Inferno of the Star Mounts" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.body(id, 1, 0);
        }
        _ => unreachable!(),
    }
}

fn batch240(n: &str, db: &mut DB) {
    match n {
        "Inkfathom Witch" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            atk(&mut g, bear);
            until(&mut g, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            go(&mut g, Action::DeclareBlockers { blocks: vec![] });
            settle(&mut g);
            let z = act(&g, id, None);
            assert_eq!(pt(&z.after, bear), (4, 1));
        }
        "Instrument of the Bards" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "HARMONY", 3);
            let z = act(&g, id, None);
            hand(&z.after, "Wind Drake");
        }
        "Investigator's Journal" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "SUSPECT", 3);
            let z = act(&g, id, None);
            z.draw(A, 1);
            pw(&g, id, 1).draw(A, 1);
        }
        "Iron Hills" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            mana(&g, id, "R W");
            let z = act(&g, id, Some(O(auto)));
            z.counters(auto, "P1P1", 2);
            moved(&z.paid, id, Graveyard);
        }
        "Isochron Scepter" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let id = cast(&mut g, db, n, &[]);
            let z = act(&g, id, None);
            assert_eq!(z.after.player(B).life + z.after.player(A).life, 78);
        }
        "Isolated Watchtower" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                for _ in 0..18 {
                    plus(f, 1, "battlefield", "Island");
                }
                front(f, "Plains");
            });
            mana(&g, id, "C");
            let z = act(&g, id, None);
            let x = moved(
                &z.after,
                *g.player(A).library.iter().rev().nth(1).unwrap(),
                Battlefield,
            );
            assert!(z.after.obj(x).tapped);
        }
        "Izoni, Center of the Web" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            token_fixture(&mut g, db, "Memnite", 4);
            let z = act(&g, id, None);
            z.life(A, 2);
            assert_eq!(z.after.player(A).library.len(), 20);
            assert_eq!(z.after.player(A).hand.len(), 6);
        }
        "Izzet Chemister" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = grave(&g, "Shock");
            let z = act(&g, id, Some(O(x)));
            moved(&z.after, x, Exile);
            let h = use_after(&z.after, id, 1, None);
            assert!(h.after.player(A).exile.is_empty());
        }
        "Jace Beleren" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "LOYALTY", 10);
            let z = act(&g, id, None);
            z.draw(A, 1);
            z.draw(B, 1);
            mode(&g, id, 1, P(B)).draw(B, 1);
            mode(&g, id, 2, P(B)).mill(B, 20);
        }
        "Jack of Hearts, Volatile Hero" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 2);
            assert_eq!(z.after.player(A).hand.len(), 3);
        }
        "Jadzia Dax, Living Legacy" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.counters(bear, "P1P1", 2);
            moved(&z.paid, id, Graveyard);
        }
        "Jalira, Master Polymorphist" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            field(&z.after, A, "Wind Drake");
            assert_eq!(z.after.player(A).library.len(), 23);
        }
        "Jasmine Boreal of the Seven" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            restricted(&g, id, 2);
        }
        "Jaxis, the Troublemaker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.tokens(A, 1, "Bear", Some((2, 2)), false, &[Haste]);
            let mut h = z.after;
            end(&mut h);
            assert_eq!(h.player(A).hand.len(), 4);
            assert!(tokens_by_flag(&h).is_empty());
        }
        "Jeweled Amulet" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "CHARGE", 1);
            let mut h = z.after;
            untap(&mut h, id);
            assert!(!legal(&h, id, 0));
            assert_eq!(
                use_mana(&h, id).player(A).pool.counts().iter().sum::<u32>(),
                1
            );
        }
        "Juju Bubble" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, 1);
        }
        "Jukai Preserver" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let large = field(&g, A, "Rumbling Baloth");
            let z = multi(&mut g, id, 0, &[O(bear), O(large)], 0);
            for c in [bear, large] {
                z.counters(c, "P1P1", 1);
            }
            targeted_entry(db, n, "P1P1", None);
        }
        "Kalitas, Bloodchief of Ghet" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            moved(&z.after, foe, Graveyard);
            z.tokens(A, 1, "Vampire", Some((4, 4)), false, &[]);
        }
        "Karn, Scion of Urza" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "LOYALTY", 4);
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).hand.len(), 5);
            let e = z.after.player(A).exile[0];
            assert_eq!(count(&z.after, e, "SILVER"), 1);
            let h = advance(&advance(&z.after));
            moved(&pw(&h, id, 1).after, e, Hand);
            pw(&g, id, 2).tokens(A, 1, "Construct", Some((4, 4)), false, &[]);
        }
        "Katara, Water Tribe's Hope" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let large = field(&g, A, "Rumbling Baloth");
            let z = activate(&g, id, 0, None, 3);
            assert_eq!(pt(&z.after, bear), (3, 3));
            assert_eq!(pt(&z.after, large), (3, 3));
        }
        "Kaya, Bane of the Dead" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "LOYALTY", 4);
            let z = act(&g, id, Some(O(foe)));
            moved(&z.after, foe, Exile);
        }
        "Kayla's Music Box" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let x = moved(&z.after, top(&g), Exile);
            let h = use_after(&z.after, id, 1, None);
            moved(&play(&h.after, x), x, Battlefield);
        }
        "Keensight Mentor" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let x = example(
                &mut g,
                "Name:Probe\nTypes:Creature\nPT:2/2\nK:Vigilance",
                Battlefield,
            );
            let z = act(&g, id, None);
            z.counters(x, "P1P1", 1);
            z.counters(bear, "P1P1", 0);
            targeted_entry(db, n, "VIGILANCE", Some(Vigilance));
        }
        "Keeper of the Dead" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = multi(&mut g, id, 0, &[P(B), O(foe)], 0);
            moved(&z.after, foe, Graveyard);
        }
        "Keepsake Gorgon" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 1);
            assert_eq!(size(&z.after, B, CardType::Creature), 2);
        }
        "Kelpie Guide" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            tapped(&mut g, bear);
            let z = act(&g, id, Some(O(bear)));
            assert!(!z.after.obj(bear).tapped);
            assert!(mode(&g, id, 1, O(foe)).after.obj(foe).tapped);
        }
        "Kelsien, the Plague" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            assert_eq!(z.after.obj(foe).damage, 1);
        }
        "Kethis, the Hidden Hand" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                for _ in 0..3 {
                    plus(f, 0, "graveyard", "Isamaru, Hound of Konda");
                }
            });
            let z = act(&g, id, None);
            let mut h = z.after;
            let x = grave(&h, "Isamaru, Hound of Konda");
            cast_legal(&mut h, x);
            settle(&mut h);
            field(&h, A, "Isamaru, Hound of Konda");
        }
        "Kheru Goldkeeper" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.counters(bear, "P1P1", 2);
            z.gain(bear, Flying);
        }
        "Kill Switch" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let saw = field(&g, A, "Bone Saw");
            let rock = field(&g, B, "Bone Saw");
            let z = act(&g, id, None);
            assert!(
                z.after.obj(saw).tapped
                    && z.after.obj(rock).tapped
                    && advance(&z.after).obj(rock).tapped
            );
        }
        "Kindred Boon" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let id = cast(&mut g, db, n, &[]);
            let z = act(&g, id, Some(O(auto)));
            z.counters(auto, "DIVINITY", 1);
            z.gain(auto, Indestructible);
        }
        "King Solomon's Frogs" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.monarch(), Some(A));
        }
        "Kiora, Behemoth Beckoner" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, id, "LOYALTY", 4);
            tapped(&mut g, bear);
            let z = act(&g, id, Some(O(bear)));
            assert!(!z.after.obj(bear).tapped);
        }
        "Kithkin Armor" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let id = cast(&mut g, db, n, &[O(bear)]);
            let c = spell(&mut g, db, "Shock", &[O(bear)]);
            source(&mut g, id, None, c);
            assert!(g.battlefield.contains(&bear) && g.obj(bear).damage == 0);
        }
        "Kjeldoran Elite Guard" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            atk(&mut g, bear);
            let z = act(&g, id, Some(O(bear)));
            z.body(bear, 2, 2);
            let mut h = z.after;
            moveout(&mut h, bear);
            moved(&h, id, Graveyard);
        }
        "Knights' Charge" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "graveyard", "Universal Automaton");
            });
            let z = act(&g, id, None);
            moved(&z.after, grave(&g, "Universal Automaton"), Battlefield);
        }
        "Kolaghan Monument" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "B R");
            let _h = animated(&g, id, "Dragon", 4, 4, &[Flying]);
        }
        "Kongming's Contraptions" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            enemy(&mut g, foe);
            let z = act(&g, id, Some(O(foe)));
            assert_eq!(z.after.obj(foe).damage, 2);
        }
        "Krenko, Baron of Tin Street" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Universal Automaton");
            });
            let z = act(&g, id, None);
            assert!(z
                .after
                .battlefield
                .iter()
                .any(|&c| ch(&z.after, c, "Goblin") && count(&z.after, c, "P1P1") == 1));
        }
        "Krosan Avenger" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.obj(id).regen_shields, 1);
            super::regen(&z.after, db, id);
        }
        _ => unreachable!(),
    }
}

fn batch280(n: &str, db: &mut DB) {
    match n {
        "Krovod Haunch" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, 3);
            z.tokens(A, 2, "Dog", Some((1, 1)), false, &[]);
        }
        "Lake-town" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            mana(&g, id, "W U");
            let z = act(&g, id, Some(O(auto)));
            z.counters(auto, "P1P1", 2);
            moved(&z.paid, id, Graveyard);
        }
        "Land Cap" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W U");
            let h = use_mana(&g, id);
            assert_eq!(count(&h, id, "DEPLETION"), 1);
            let u = advance(&advance(&h));
            assert_eq!(count(&u, id, "DEPLETION"), 0);
            assert!(u.obj(id).tapped);
        }
        "Land's Edge" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["hand"] = json!(["Forest"]);
            });
            let z = act(&g, id, Some(P(B)));
            z.life(B, -2);
        }
        "Lava Tubes" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "B R");
            let h = use_mana(&g, id);
            assert_eq!(count(&h, id, "DEPLETION"), 1);
            let u = advance(&advance(&h));
            assert_eq!(count(&u, id, "DEPLETION"), 0);
            assert!(u.obj(id).tapped);
        }
        "Lavaclaw Reaches" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "B R");
            let h = animated(&g, id, "Elemental", 2, 2, &[]);
            let z = activate(&h, id, 1, None, 2);
            z.body(id, 2, 0);
        }
        "Leather Armor" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.body(bear, 0, 1);
            assert!(!legal(&z.after, id, 0));
        }
        "Legacy's Allure" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "TREASURE", 4);
            take(&g, id, 0, foe);
        }
        "Leyline of Abundance" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, None);
            z.counters(bear, "P1P1", 1);
            z.counters(foe, "P1P1", 0);
        }
        "Lich Lord of Unx" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Zombie", Some((1, 1)), false, &[]);
            let h = mode(&z.after, id, 1, P(B));
            assert_eq!(
                h.paid.player(B).library.len() - h.after.player(B).library.len(),
                3
            );
            h.life(B, -3);
        }
        "Lieutenant Nyota Uhura" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            assert_eq!(z.after.player(B).library.len(), 23);
            assert!(z.after.player(B).exile.is_empty());
        }
        "Life Matrix" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            until(&mut g, |h| {
                h.turn > 5 && h.active == A && h.step == Step::Upkeep && quiet(h)
            });
            let z = act(&g, id, Some(O(bear)));
            z.counters(bear, "MATRIX", 1);
            let h = pw(&z.after, bear, 0);
            assert_eq!(h.after.obj(bear).regen_shields, 1);
        }
        "Liliana, Death Wielder" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "LOYALTY", 10);
            let z = act(&g, id, Some(O(foe)));
            z.counters(foe, "M1M1", 1);
            seed(&mut g, foe, "M1M1", 1);
            moved(&mode(&g, id, 1, O(foe)).after, foe, Graveyard);
            assert_eq!(size(&pw(&g, id, 2).after, A, CardType::Creature), 7);
        }
        "Liliana, Death's Majesty" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let foe = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "LOYALTY", 7);
            let z = act(&g, id, None);
            z.tokens(A, 1, "Zombie", Some((2, 2)), false, &[]);
            z.mill(A, 2);
            let x = grave(&g, "Hill Giant");
            let h = mode(&g, id, 1, O(x));
            assert!(ch(&h.after, moved(&h.after, x, Battlefield), "Zombie"));
            let h = pw(&g, id, 2);
            moved(&h.after, foe, Graveyard);
            assert!(h.after.battlefield.contains(&auto));
        }
        "Livio, Oathsworn Sentinel" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            let e = moved(&z.after, bear, Exile);
            assert_eq!(count(&z.after, e, "AEGIS"), 1);
            moved(&pw(&z.after, id, 1).after, e, Battlefield);
        }
        "Llanowar Greenwidow" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let z = act(&g, id, None);
            let mut h = z.after;
            let c = moved(&h, id, Battlefield);
            assert!(h.obj(c).tapped);
            moveout(&mut h, c);
            moved(&h, c, Exile);
        }
        "Loathsome Troll" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let z = act(&g, id, None);
            let c = z.after.obj(id).moved_to.unwrap();
            assert!(matches!(z.after.obj(c).zone, Hand | Library | Battlefield));
        }
        "Lodestone Bauble" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = grave(&g, "Forest");
            let z = act(&g, id, Some(O(x)));
            assert_eq!(moved(&z.after, x, Library), top(&z.after));
        }
        "Loot, the Anomaly" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.body(id, -2, 0);
        }
        "Lorehold Excavation" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Spirit", Some((3, 2)), true, &[]);
        }
        "Luxa River Shrine" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "BRICK", 2);
            let z = act(&g, id, None);
            z.life(A, 1);
            z.counters(id, "BRICK", 1);
            use_after(&z.after, id, 1, None).life(A, 2);
        }
        "Lyzolda, the Blood Witch" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .insert(0, json!("Walking Corpse"));
            });
            let z = act(&g, id, Some(P(B)));
            z.draw(A, 1);
            z.life(B, 0);
        }
        "Maester Seymour" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, bear, "P1P1", 2);
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 2);
        }
        "Magosi, the Waterveil" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "U");
            let z = act(&g, id, None);
            z.counters(id, "EON", 1);
            assert_eq!(advance(&advance(&z.after)).active, B);
            seed(&mut g, id, "EON", 1);
            let z = activate(&g, id, 1, None, 0);
            moved(&z.paid, id, Hand);
            assert_eq!(advance(&z.after).active, A);
        }
        "Magus of the Arena" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let large = field(&g, A, "Rumbling Baloth");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(large)));
            moved(&z.after, large, Graveyard);
            moved(&z.after, foe, Graveyard);
        }
        "Magus of the Jar" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let mut h = z.after;
            for p in [A, B] {
                assert_eq!(h.player(p).hand.len(), 7);
                assert_eq!(h.player(p).exile.len(), 4);
            }
            end(&mut h);
            for p in [A, B] {
                assert_eq!(h.player(p).hand.len(), 4);
            }
        }
        "Magus of the Library" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C");
            assert!(!legal(&g, id, 0));
            for _ in 0..3 {
                reserve(&mut g, db, "Forest", Hand);
            }
            let z = act(&g, id, None);
            z.draw(A, 1);
        }
        "Mana Cache" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "CHARGE", 1);
            let h = use_mana(&g, id);
            assert_eq!(count(&h, id, "CHARGE"), 0);
            assert_eq!(h.player(A).pool.counts(), [0, 0, 0, 0, 0, 1]);
        }
        "Manor Gate" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            g = play(&g, id);
            let id = field(&g, A, n);
            untap(&mut g, id);
            mana(&g, id, "G W");
        }
        "Marshland Bloodcaster" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let mut h = z.after;
            drain(&mut h);
            cast_legal(&mut h, hand(&g, "Walking Corpse"));
            settle(&mut h);
            assert_eq!(h.player(A).life, 38);
        }
        "Mask of the Jadecrafter" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 3);
            z.tokens(A, 1, "Golem", Some((3, 3)), false, &[]);
        }
        "Mastery of the Unseen" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let c = moved(&z.after, top(&g), Battlefield);
            assert_eq!(pt(&z.after, c), (2, 2));
        }
        "Maze of Ith" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            atk(&mut g, bear);
            let z = act(&g, id, Some(O(bear)));
            assert!(!z.after.obj(bear).tapped);
            let mut h = z.after;
            until(&mut h, |s| s.step == Step::Main2 && quiet(s));
            assert_eq!(h.player(B).life, 40);
        }
        "Mech Hangar" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Smuggler's Copter");
            });
            constrained(&g, id, 1, true);
            let x = field(&g, A, "Smuggler's Copter");
            let z = act(&g, id, Some(O(x)));
            assert_eq!(pt(&z.after, x), (3, 3));
        }
        "Merfolk Pupil" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let z = act(&g, id, None);
            loot(&z);
            moved(&z.paid, id, Exile);
        }
        "Metallurgic Summonings" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                for _ in 0..3 {
                    plus(f, 0, "battlefield", "Memnite");
                }
            });
            let z = act(&g, id, None);
            moved(&z.after, grave(&g, "Shock"), Hand);
        }
        "Mines of Moria" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "R");
            let z = act(&g, id, None);
            z.tokens(A, 2, "Treasure", None, false, &[]);
            assert_eq!(z.after.player(A).graveyard.len(), 4);
        }
        "Mirage Mirror" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            assert_eq!(pt(&z.after, id), (4, 4));
            assert_eq!(advance(&z.after).obj(id).card.name, n);
        }
        "Mirkwood" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            mana(&g, id, "B G");
            let z = act(&g, id, Some(O(auto)));
            z.counters(auto, "P1P1", 2);
            moved(&z.paid, id, Graveyard);
        }
        "Mirror Sheen" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            spell(&mut g, db, "Shock", &[P(A)]);
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).life + z.after.player(B).life, 76);
        }
        _ => unreachable!(),
    }
}

fn batch320(n: &str, db: &mut DB) {
    match n {
        "Mirror of the Forebears" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let id = cast(&mut g, db, n, &[]);
            let z = act(&g, id, Some(O(auto)));
            assert_eq!(pt(&z.after, id), (1, 1));
            assert!(z.after.characteristics(id).is(CardType::Artifact));
        }
        "Mist Dragon" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.gain(id, Flying);
            assert!(!has(&pw(&z.after, id, 1).after, id, Flying));
            let h = pw(&g, id, 2).after;
            assert!(h.phased_out_of(A).contains(&id));
            assert!(!advance(&advance(&h)).phased_out_of(A).contains(&id));
        }
        "Mister Fantastic" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            copy_case(&mut g, id, 2);
        }
        "Mistform Seaswift" | "Mistform Shrieker" | "Mistform Wall" | "Mistform Warchief" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_ne!(
                g.characteristics(id).types,
                z.after.characteristics(id).types
            );
            assert_eq!(
                advance(&z.after).characteristics(id).types,
                g.characteristics(id).types
            );
        }
        "Mistform Stalker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_ne!(
                g.characteristics(id).types,
                z.after.characteristics(id).types
            );
            assert_eq!(
                advance(&z.after).characteristics(id).types,
                g.characteristics(id).types
            );
            let y = pw(&g, id, 1);
            y.body(id, 2, 2);
            y.gain(id, Flying);
        }
        "Mistform Wakecaster" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, None);
            assert_ne!(
                g.characteristics(id).types,
                z.after.characteristics(id).types
            );
            assert_eq!(
                advance(&z.after).characteristics(id).types,
                g.characteristics(id).types
            );
            let y = pw(&g, id, 1);
            assert_ne!(
                y.after.characteristics(bear).types,
                g.characteristics(bear).types
            );
            assert_eq!(
                y.after.characteristics(foe).types,
                g.characteristics(foe).types
            );
        }
        "Mistvein Borderpost" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "U B");
        }
        "Mjölnir, Hammer of Thor" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let large = field(&g, A, "Rumbling Baloth");
            let z = act(&g, id, None);
            moved(&z.after, bear, Graveyard);
            assert_eq!(z.after.obj(large).damage, 2);
        }
        "Mnemonic Sphere" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.draw(A, 2);
            let (g, id) = fixture(db, n, "hand", |_| {});
            pw(&g, id, 1).draw(A, 1);
        }
        "Model of Unity" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W U B R G");
        }
        "Molten Firebird" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            moved(&z.after, id, Exile);
        }
        "Momentum Breaker" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            g.seat.speed.insert(A, 3);
            g.refresh();
            let z = act(&g, id, None);
            z.life(A, 3);
        }
        "Moonbow Illusionist" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Swamp");
            let z = act(&g, id, Some(O(x)));
            assert!(!ch(&z.after, x, "Swamp"));
        }
        "Morbius the Living Vampire" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let z = act(&g, id, None);
            moved(&z.after, top(&g), Hand);
            assert_eq!(z.after.player(A).library.len(), 23);
        }
        "Moria Scavenger" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["hand"] = json!(["Walking Corpse"]);
            });
            let z = act(&g, id, None);
            z.draw(A, 1);
            assert!(z
                .after
                .battlefield
                .iter()
                .any(|&c| ch(&z.after, c, "Army") && count(&z.after, c, "P1P1") == 1));
        }
        "Moth Herb Elixir" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "ACQUIRED_TASTE", 1);
            let h = use_after(&z.after, id, 1, None);
            h.draw(A, 2);
            h.life(A, -3);
        }
        "Mu Yanling, Celestial Wind" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Wind Drake");
            });
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            let fly = field(&g, B, "Wind Drake");
            seed(&mut g, id, "LOYALTY", 7);
            let z = act(&g, id, Some(O(foe)));
            z.body(foe, -5, 0);
            moved(&mode(&g, id, 1, O(foe)).after, foe, Hand);
            let y = pw(&g, id, 2);
            y.body(field(&g, A, "Wind Drake"), 5, 5);
            y.body(bear, 0, 0);
            y.body(fly, 0, 0);
        }
        "Multiform Wonder" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            g.players[0].counters.insert(kind("ENERGY"), 2);
            let z = act(&g, id, None);
            assert_ne!(z.after.card_view(id).keywords, g.card_view(id).keywords);
            let y = pw(&g, id, 1);
            assert_eq!(pt(&y.after, id), (5, 1));
            let (mut h, _) = fixture(db, n, "hand", |_| {});
            let x = cast(&mut h, db, n, &[]);
            assert_eq!(h.player(A).counters.get(&kind("ENERGY")), Some(&3));
            let z = act(&h, x, None);
            assert_eq!(z.after.player(A).counters.get(&kind("ENERGY")), Some(&2));
            assert_eq!(
                advance(&z.after).card_view(x).keywords,
                h.card_view(x).keywords
            );
            assert_eq!(pt(&advance(&y.after), id), (3, 3));
        }
        "Murmuring Bosk" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "G W B");
            let src = g.legal_mana_actions(A, &|o| o == id);
            let mut life = vec![];
            for a in src {
                let mut h = g.clone();
                go(&mut h, a);
                settle(&mut h);
                life.push(h.player(A).life);
            }
            life.sort();
            assert_eq!(life, [39, 39, 40]);
        }
        "Musician" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            z.counters(foe, "MUSIC", 1);
        }
        "Myojin of Cleansing Fire" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "DIVINITY", 1);
            let z = act(&g, id, None);
            assert_eq!(size(&z.after, A, CardType::Creature), 1);
            assert_eq!(size(&z.after, B, CardType::Creature), 0);
        }
        "Myojin of Cryptic Dreams" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "INDESTRUCTIBLE", 1);
            spell(&mut g, db, "Walking Corpse", &[]);
            let z = act(&g, id, None);
            z.tokens(A, 3, "Zombie", Some((2, 2)), false, &[]);
        }
        "Myojin of Infinite Rage" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "DIVINITY", 1);
            let z = act(&g, id, None);
            assert_eq!(
                size(&z.after, A, CardType::Land) + size(&z.after, B, CardType::Land),
                0
            );
        }
        "Myojin of Life's Web" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "DIVINITY", 1);
            let z = act(&g, id, None);
            for n in ["Walking Corpse", "Memnite"] {
                moved(&z.after, hand(&g, n), Battlefield);
            }
        }
        "Myojin of Night's Reach" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "DIVINITY", 1);
            let z = act(&g, id, None);
            assert!(z.after.player(B).hand.is_empty());
        }
        "Myojin of Night's Reach and Grim Betrayal" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "INDESTRUCTIBLE", 1);
            let z = act(&g, id, None);
            assert!(z.after.player(B).hand.is_empty());
            assert_eq!(size(&z.after, A, CardType::Creature), 7);
        }
        "Myojin of Seeing Winds" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Forest");
            });
            seed(&mut g, id, "DIVINITY", 1);
            let z = act(&g, id, None);
            z.draw(A, size(&g, A, CardType::Creature) + 19);
        }
        "Myojin of Towering Might" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, id, "INDESTRUCTIBLE", 1);
            let z = act(&g, id, Some(O(bear)));
            z.counters(bear, "P1P1", 8);
            z.gain(bear, Trample);
        }
        "Myr Galvanizer" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            tapped(&mut g, auto);
            let z = act(&g, id, None);
            assert!(!z.after.obj(auto).tapped);
        }
        "Mystic Compass" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            assert!(!ch(&z.after, x, "Forest"));
        }
        "Nahiri, Storm of Stone" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "LOYALTY", 4);
            tapped(&mut g, foe);
            let z = activate(&g, id, 0, Some(O(foe)), 2);
            assert_eq!(z.after.obj(foe).damage, 2);
        }
        "Nahiri, the Harbinger" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "LOYALTY", 8);
            let z = act(&g, id, None);
            loot(&z);
            tapped(&mut g, foe);
            moved(&mode(&g, id, 1, O(foe)).after, foe, Exile);
            let u = pw(&g, id, 2);
            assert!(u
                .after
                .battlefield
                .iter()
                .any(|&c| !g.battlefield.contains(&c) && has(&u.after, c, Haste)));
        }
        "Narset, Parter of Veils" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "LOYALTY", 4);
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).hand.len(), 5);
            moved(
                &z.after,
                *g.player(A).library.iter().rev().nth(2).unwrap(),
                Hand,
            );
        }
        "Nature's Chosen" => {
            let (mut g, _id) = fixture(db, n, "hand", |f| {
                plus(f, 0, "battlefield", "Isamaru, Hound of Konda");
            });
            let bear = field(&g, A, "Runeclaw Bear");
            let c = field(&g, A, "Isamaru, Hound of Konda");
            let id = cast(&mut g, db, n, &[O(c)]);
            tapped(&mut g, c);
            tapped(&mut g, bear);
            let z = act(&g, id, None);
            assert!(!z.after.obj(c).tapped);
            let y = mode(&z.after, id, 1, O(bear));
            assert!(!y.after.obj(bear).tapped);
            assert!(y.paid.obj(c).tapped);
        }
        "Navigator's Compass" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            assert!(ch(&z.after, x, "Forest"));
            assert_ne!(g.characteristics(x).types, z.after.characteristics(x).types);
        }
        "Necromancer's Stockpile" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.draw(A, 1);
            z.tokens(A, 1, "Zombie", Some((2, 2)), true, &[]);
        }
        "Nephalia Academy" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C");
        }
        _ => unreachable!(),
    }
}

fn batch360(n: &str, db: &mut DB) {
    match n {
        "New Prahv Guildmage" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(bear)));
            z.gain(bear, Flying);
            let h = mode(&g, id, 1, O(foe));
            assert!(h.after.battlefield.contains(&foe));
        }
        "Ni'Var Science Academy" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            g = play(&g, id);
            let id = field(&g, A, n);
            mana(&g, id, "U");
            assert!(has(&g, bear, Flying));
        }
        "Nine-Ringed Bo" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let z = act(&g, id, Some(O(auto)));
            moved(&z.after, auto, Exile);
        }
        "Ninja of the Hand" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.player(B).hand.len(), 3);
            z.counters(id, "P1P1", 1);
        }
        "Nomad Stadium" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W");
            let h = use_mana(&g, id);
            assert_eq!(h.player(A).life, 39);
            let z = act(&g, id, None);
            z.life(A, 4);
        }
        "North Star" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let mut h = z.after;
            for c in h.battlefield.clone() {
                if ch(&h, c, "Swamp") {
                    tapped(&mut h, c);
                }
            }
            cast_legal(&mut h, hand(&g, "Walking Corpse"));
            settle(&mut h);
            field(&h, A, "Walking Corpse");
            let c = reserve(&mut h, db, "Walking Corpse", Hand);
            assert!(h.legal_actions_of_card(A, c).is_empty());
        }
        "Northampton Farm" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            mana(&g, id, "C");
            let z = act(&g, id, Some(O(bear)));
            let mut h = z.after;
            let e = moved(&h, bear, Exile);
            untap(&mut h, id);
            let z = activate(&h, id, 1, None, 0);
            moved(&z.after, e, Battlefield);
        }
        "Ojutai Monument" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W U");
            let _h = animated(&g, id, "Dragon", 4, 4, &[Flying]);
        }
        "Oketra the True" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Warrior", Some((1, 1)), false, &[Vigilance]);
        }
        "Old Flitterfang" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.body(id, 2, 2);
        }
        "Olivia, Opulent Outlaw" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            token_fixture(&mut g, db, "Treasure", 2);
            let z = act(&g, id, None);
            z.counters(bear, "P1P1", 2);
        }
        "Ominous Seas" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "FORESHADOW", 8);
            let z = act(&g, id, None);
            z.tokens(A, 1, "Kraken", Some((8, 8)), false, &[]);
        }
        "Omnispell Adept" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).hand.len(), 3);
            assert_eq!(z.after.player(A).life + z.after.player(B).life, 78);
        }
        "Osgir, the Reconstructor" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.body(bear, 2, 0);
            let h = pw(&g, id, 1);
            assert_eq!(
                h.after
                    .battlefield
                    .iter()
                    .filter(|&&c| h.after.obj(c).token)
                    .count(),
                2
            );
        }
        "Page, Loose Leaf" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "hand", n);
            });
            mana(&g, id, "C");
            let z = act(&g, id, None);
            moved(
                &z.after,
                *g.player(A).library.iter().rev().nth(2).unwrap(),
                Hand,
            );
        }
        "Papalymo Totolymo" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            cast(&mut g, db, "Shock", &[P(B)]);
            let z = act(&g, id, None);
            moved(&z.after, foe, Graveyard);
        }
        "Paragon of Modernity" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.body(id, 1, 1);
        }
        "Park Bleater" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            sticker(&mut g);
            let x = cast(&mut g, db, "Walking Corpse", &[]);
            let z = act(&g, id, None);
            assert_eq!(z.after.stickers_on(x).len(), 1);
        }
        "Pemmin's Aura" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let id = cast(&mut g, db, n, &[O(bear)]);
            tapped(&mut g, bear);
            let z = act(&g, id, None);
            assert!(!z.after.obj(bear).tapped);
            pw(&g, id, 1).gain(bear, Flying);
            pw(&g, id, 2).gain(bear, Shroud);
            let y = pw(&g, id, 3);
            assert_eq!(pt(&y.after, bear), (3, 1));
        }
        "Pep, Raucous Raider" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let h = use_mana(&g, id);
            assert_eq!(h.player(A).pool.counts().iter().sum::<u32>(), 3);
            assert_eq!(
                size(&h, A, CardType::Artifact) + 1,
                size(&g, A, CardType::Artifact)
            );
        }
        "Petra Sphinx" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(A)));
            moved(&z.after, top(&g), Graveyard);
        }
        "Petrified Hamlet" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C");
        }
        "Phantasmagorian" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let z = act(&g, id, None);
            moved(&z.after, id, Hand);
        }
        "Pharika, God of Affliction" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = grave(&g, "Walking Corpse");
            let z = act(&g, id, Some(O(x)));
            moved(&z.after, x, Exile);
            z.tokens(A, 1, "Snake", Some((1, 1)), false, &[Deathtouch]);
        }
        "Phelddagrif" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            z.gain(id, Trample);
            z.tokens(B, 1, "Hippo", Some((1, 1)), false, &[]);
            let z = mode(&g, id, 1, P(B));
            z.life(B, 2);
            z.gain(id, Flying);
            let z = mode(&g, id, 2, P(B));
            z.draw(B, 1);
            moved(&z.after, id, Hand);
        }
        "Phoenix Down" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = grave(&g, "Walking Corpse");
            let z = act(&g, id, Some(O(x)));
            let c = moved(&z.after, x, Battlefield);
            assert!(z.after.obj(c).tapped);
        }
        "Phyrexian Grimoire" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            assert_eq!(z.after.player(A).exile.len(), 1);
            assert_eq!(z.after.player(A).hand.len(), 5);
            assert_eq!(z.after.player(A).graveyard.len(), 5);
        }
        "Phyrexian Totem" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "B");
            let _h = animated(&g, id, "Horror", 5, 5, &[Trample]);
        }
        "Pit Automaton" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            restricted(&g, id, 2);
            let z = act(&g, id, None);
            let mut a = z.after;
            let c=example(&mut a,"Name:Probe\nTypes:Artifact\nA:AB$ GainLife | Cost$ 0 | LifeAmount$ 3 | Exhaust$ True",Battlefield);
            let z = act(&a, c, None);
            z.life(A, 6);
        }
        "Pixie Illusionist" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            assert!(!ch(&z.after, x, "Forest"));
        }
        "Plague Nurse" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let x = example(
                &mut g,
                "Name:Scout\nTypes:Creature\nPT:2/2\nK:Toxic:1",
                Battlefield,
            );
            let z = act(&g, id, None);
            assert!(z.after.card_view(x).keywords.len() > g.card_view(x).keywords.len());
            assert!(!legal(&z.after, id, 0));
        }
        "Planeswalker's Mischief" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][1]["hand"] = json!(["Shock"]);
            });
            let z = act(&g, id, Some(P(B)));
            let mut h = z.after;
            assert_eq!(h.player(B).exile.len(), 1);
            end(&mut h);
            assert_eq!(h.player(B).hand.len(), 1);
        }
        "Plasma Caster" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let large = field(&g, A, "Rumbling Baloth");
            let foe = field(&g, B, "Rumbling Baloth");
            let h = mode(&g, id, 1, O(large));
            let mut g = h.after;
            block(&mut g, large, foe);
            let z = act(&g, id, Some(O(foe)));
            assert!(z.after.obj(foe).damage == 1 || !z.after.battlefield.contains(&foe));
        }
        "Portent Tracker" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            tapped(&mut g, x);
            let z = act(&g, id, Some(O(x)));
            assert!(!z.after.obj(x).tapped);
            let b = example(
                &mut g,
                "Name:Battle\nTypes:Battle Siege\nDefense:5",
                Battlefield,
            );
            assert_eq!(count(&g, b, "DEFENSE"), 5);
            let h = mode(&g, id, 1, O(b)).after;
            assert_eq!(count(&h, b, "DEFENSE"), 4);
        }
        "Possessed Goat" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 3);
            assert!(ch(&z.after, id, "Demon") && !legal(&z.after, id, 0));
        }
        "Power Conduit" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let saw = field(&g, A, "Bone Saw");
            seed(&mut g, bear, "P1P1", 1);
            let z = act(&g, id, Some(O(saw)));
            z.counters(saw, "CHARGE", 1);
        }
        "Preacher" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(size(&z.after, B, CardType::Creature), 2);
        }
        "Priest of Forgotten Gods" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            z.life(B, -2);
            z.draw(A, 1);
            assert_eq!(z.after.player(A).pool.counts()[2], 2);
        }
        "Prism Array" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "CRYSTAL", 3);
            let z = act(&g, id, Some(O(foe)));
            assert!(z.after.obj(foe).tapped);
            reveal_mode(&g, id, 1, 3);
        }
        "Prismatic Dragon" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            assert!(g.characteristics(id).is(CardType::Creature));
            assert!(ch(&g, id, "Dragon") && has(&g, id, Flying));
            assert_eq!(pt(&g, id), (2, 3));
            let z = act(&g, id, None);
            assert_ne!(
                z.after.characteristics(id).colors,
                g.characteristics(id).colors
            );
            assert!(z.after.characteristics(id).is(CardType::Creature));
            assert_eq!(pt(&z.after, id), (2, 3));
        }
        _ => unreachable!(),
    }
}

fn batch400(n: &str, db: &mut DB) {
    match n {
        "Proctor of Potential" => {
            let (mut g, id) = fixture(db, n, "graveyard", |_| {});
            let t = example(
                &mut g,
                "Name:Scout\nTypes:Artifact\nA:AB$ Scry | Cost$ 0 | ScryNum$ 1",
                Battlefield,
            );
            g = pw(&g, t, 0).after;
            let z = act(&g, id, None);
            let e = moved(&z.after, id, Battlefield);
            assert_eq!(count(&z.after, e, "FINALITY"), 1);
        }
        "Progenitor's Icon" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W U B R G");
        }
        "Propagator Primordium" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "graveyard", "Universal Automaton");
            });
            seed(&mut g, id, "SPORE", 3);
            let x = grave(&g, "Universal Automaton");
            let z = act(&g, id, Some(O(x)));
            moved(&z.after, x, Battlefield);
        }
        "Prototype Portal" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let id = cast(&mut g, db, n, &[]);
            let z = act(&g, id, None);
            assert_eq!(tokens_by_flag(&z.after).len(), 1);
        }
        "Pumpkin Bombs" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            z.draw(A, 3);
            z.counters(id, "FUSE", 1);
            z.life(B, -1);
            assert_eq!(z.after.obj(id).controller, B);
        }
        "Puppet Conjurer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Homunculus", Some((0, 1)), false, &[]);
        }
        "Puppet Crafting" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let z = act(&g, id, None);
            moved(&z.after, id, Hand);
        }
        "Purphoros, Bronze-Blooded" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let mut h = z.after;
            let c = moved(&h, hand(&g, "Memnite"), Battlefield);
            end(&mut h);
            moved(&h, c, Graveyard);
        }
        "Putrid Imp" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.gain(id, Flying);
        }
        "Pyromancer's Goggles" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "R");
            let mut h = use_mana(&g, id);
            cast(&mut h, db, "Shock", &[P(B)]);
            assert_eq!(h.player(A).life + h.player(B).life, 76);
        }
        "Q Continuum" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            g = play(&g, id);
            let id = field(&g, A, n);
            mana(&g, id, "G");
            assert!(has(&g, bear, Vigilance));
            assert_eq!(pt(&g, bear), (3, 3));
        }
        "Qarsi High Priest" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let c = moved(&z.after, top(&g), Battlefield);
            assert_eq!(pt(&z.after, c), (2, 2));
        }
        "Qarsi Revenant" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.gain(bear, Flying);
            z.gain(bear, Deathtouch);
            z.gain(bear, Lifelink);
        }
        "Quark's Bar" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            g = play(&g, id);
            let id = field(&g, A, n);
            mana(&g, id, "R");
            assert_eq!(g.player(B).life, 39);
        }
        "Quest for Pure Flame" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "QUEST", 4);
            let z = act(&g, id, None);
            let mut h = z.after;
            cast(&mut h, db, "Shock", &[P(B)]);
            assert_eq!(h.player(B).life, 36);
        }
        "Radha's Firebrand" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.body(id, 2, 2);
            assert!(!legal(&z.after, id, 0));
        }
        "Radiant Solar" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let z = act(&g, id, None);
            z.life(A, 3);
            assert!(z.after.seat.dungeons.contains_key(&A));
        }
        "Radioactive Spider" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Universal Automaton");
            });
            let z = act(&g, id, None);
            moved(&z.after, top(&g), Hand);
        }
        "Raging Ravine" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "R G");
            let mut h = animated(&g, id, "Elemental", 3, 3, &[]);
            atk(&mut h, id);
            assert_eq!(pt(&h, id), (4, 4));
        }
        "Rakdos Augermage" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            for p in [A, B] {
                assert_eq!(z.after.player(p).hand.len(), 3);
            }
        }
        "Rakdos Keyrune" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "B R");
            let _h = animated(&g, id, "Devil", 3, 1, &[FirstStrike]);
        }
        "Ranger's Hawk" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert!(z.after.seat.dungeons.contains_key(&A));
        }
        "Ransom Note" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).library.len(), 23);
        }
        "Razorlash Transmogrant" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let z = act(&g, id, None);
            let c = moved(&z.after, id, Battlefield);
            assert_eq!(count(&z.after, c, "P1P1"), 1);
        }
        "Rebellious Captives" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            z.counters(id, "P1P1", 2);
            z.counters(x, "P1P1", 2);
        }
        "Reckoner Bankbuster" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "CHARGE", 1);
            let z = act(&g, id, None);
            z.draw(A, 1);
            z.tokens(A, 1, "Treasure", None, false, &[]);
            z.tokens(A, 1, "Pilot", Some((1, 1)), false, &[]);
        }
        "Redshift, Rocketeer Chief" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            constrained(&g, id, pt(&g, id).0 as u32, false);
            let z = act(&g, id, None);
            assert!(!legal(&z.after, id, 0));
            moved(&z.after, hand(&g, "Memnite"), Battlefield);
        }
        "Reef Shaman" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            assert!(!ch(&z.after, x, "Forest"));
        }
        "Reflecting Mirror" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            spell(&mut g, db, "Shock", &[P(A)]);
            let z = activate(&g, id, 0, None, 2);
            z.life(B, -2);
        }
        "Reinforced Ronin" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let z = act(&g, id, None);
            z.draw(A, 1);
            moved(&z.paid, id, Graveyard);
        }
        "Reptil, Dinomorpher" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(pt(&z.after, id), (3, 5));
            z.gain(id, Reach);
            let h = pw(&g, id, 1);
            assert_eq!(pt(&h.after, id), (6, 6));
            h.gain(id, Trample);
        }
        "Requiem Monolith" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.draw(A, 1);
            z.life(A, -1);
            assert_eq!(z.after.obj(bear).damage, 1);
        }
        "Resonating Lute" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            assert!(!legal(&g, id, 0));
            for _ in 0..3 {
                reserve(&mut g, db, "Forest", Hand);
            }
            let z = act(&g, id, None);
            z.draw(A, 1);
        }
        "Restless Anchorage" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W U");
            let mut h = animated(&g, id, "Bird", 2, 3, &[Flying]);
            atk(&mut h, id);
            assert_eq!(tokens(&h, "Map").len(), 1);
        }
        "Restless Prairie" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            mana(&g, id, "G W");
            let mut h = animated(&g, id, "Llama", 3, 3, &[]);
            atk(&mut h, id);
            assert_eq!(pt(&h, bear), (3, 3));
        }
        "Restless Spire" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "U R");
            let mut h = animated(&g, id, "Elemental", 2, 1, &[FirstStrike]);
            atk(&mut h, id);
            assert_ne!(top(&h), top(&g));
        }
        "Restless Vinestalk" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            mana(&g, id, "G U");
            let mut h = animated(&g, id, "Plant", 5, 5, &[Trample]);
            atk(&mut h, id);
            assert_eq!(pt(&h, bear), (3, 3));
        }
        "Reverberating Summons" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.draw(A, 2);
            assert_eq!(z.after.player(A).hand.len(), 2);
        }
        "Rhys the Redeemed" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Elf", Some((1, 1)), false, &[]);
            let h = use_after(&z.after, id, 1, None);
            h.tokens(A, 1, "Elf", Some((1, 1)), false, &[]);
        }
        "Rhystic Cave" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let m = g.legal_mana_actions(A, &|c| c == id)[0].clone();
            go(&mut g, m);
            for _ in 0..12 {
                if quiet(&g) {
                    break;
                }
                if matches!(
                    g.pending(),
                    Decision::PickOptions {
                        purpose: Purpose::PayCost,
                        ..
                    }
                ) {
                    go(&mut g, Action::yes(false));
                } else {
                    answer(&mut g);
                }
            }
            assert_eq!(g.player(A).pool.counts().iter().sum::<u32>(), 1);
        }
        _ => unreachable!(),
    }
}

fn batch440(n: &str, db: &mut DB) {
    match n {
        "Rhystic Circle" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = spell(&mut g, db, "Shock", &[P(A)]);
            source(&mut g, id, None, c);
            assert_eq!(g.player(A).life, 40);
        }
        "Rimewind Cryomancer" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            for _ in 0..4 {
                example(&mut g, "Name:Ice\nTypes:Snow Land", Battlefield);
            }
            let t = example(
                &mut g,
                "Name:Test\nTypes:Artifact\nA:AB$ GainLife | Cost$ 0 | LifeAmount$ 3",
                Battlefield,
            );
            start(&mut g, t, None);
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).life, 40);
        }
        "Rimewind Taskmage" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            for _ in 0..4 {
                example(&mut g, "Name:Ice\nTypes:Snow Land", Battlefield);
            }
            let z = act(&g, id, Some(O(bear)));
            assert!(z.after.obj(bear).tapped);
        }
        "Riptide Chronologist" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            tapped(&mut g, auto);
            let z = act(&g, id, None);
            assert!(!z.after.obj(auto).tapped);
        }
        "Rise of the Hobgoblins" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let x = example(
                &mut g,
                "Name:Scout\nManaCost:R\nTypes:Creature\nPT:2/2",
                Battlefield,
            );
            let z = act(&g, id, None);
            z.gain(x, FirstStrike);
        }
        "Rivendell" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Isamaru, Hound of Konda");
            });
            mana(&g, id, "U");
            reveal(&g, id, 2, Purpose::Scry);
        }
        "River Delta" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "U B");
            let h = use_mana(&g, id);
            assert_eq!(count(&h, id, "DEPLETION"), 1);
            let u = advance(&advance(&h));
            assert_eq!(count(&u, id, "DEPLETION"), 0);
            assert!(u.obj(id).tapped);
        }
        "Roaring Earth" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let x = field(&g, A, "Forest");
            let z = activate(&g, id, 0, Some(O(x)), 3);
            z.counters(x, "P1P1", 3);
            assert_eq!(pt(&z.after, x), (3, 3));
            z.gain(x, Haste);
        }
        "Robe of Stars" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let h = mode(&g, id, 1, O(bear));
            let z = pw(&h.after, id, 0);
            assert!(z.after.is_phased_out(bear) && z.after.is_phased_out(id));
        }
        "Rosheen, Roaring Prophet" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            example(&mut g, "Name:Cost\nManaCost:X\nTypes:Artifact", Hand);
            let h = use_mana(&g, id);
            assert_eq!(h.player(A).pool.counts()[5], 2);
            assert_eq!(h.player(A).pool.free_counts()[5], 0);
        }
        "Rot-Curse Rakshasa" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, Some(O(bear)), 1);
            z.gain(bear, Decayed);
        }
        "Rukarumel, Biologist" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Sliver", Some((1, 1)), false, &[]);
        }
        "Runecarved Obelisk" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "CC");
            let mut h = use_mana(&g, id);
            assert_eq!(count(&h, id, "CHARGE"), 2);
            untap(&mut h, id);
            let z = act(&h, id, None);
            assert_eq!(z.after.player(A).hand.len(), 5);
        }
        "Safe Haven" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            let mut h = z.after;
            let c = moved(&h, bear, Exile);
            upkeep(&mut h);
            moved(&h, c, Battlefield);
            moved(&h, id, Graveyard);
        }
        "Saffi Eriksdotter" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            let mut h = z.after;
            moveout(&mut h, bear);
            let c = h.obj(bear).moved_to.unwrap();
            moved(&h, c, Battlefield);
        }
        "Sage of Hours" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "P1P1", 5);
            let z = act(&g, id, None);
            assert_eq!(advance(&z.after).active, A);
        }
        "Sagu Pummeler" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.counters(bear, "P1P1", 2);
            z.gain(bear, Reach);
        }
        "Saiba Trespassers" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let fly = field(&g, B, "Wind Drake");
            let z = multi(&mut g, id, 0, &[O(foe), O(fly)], 0);
            let h = advance(&z.after);
            assert!(h.obj(foe).tapped && h.obj(fly).tapped);
        }
        "Samut, the Tested" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, id, "LOYALTY", 7);
            let z = act(&g, id, Some(O(bear)));
            z.gain(bear, DoubleStrike);
            mode(&g, id, 1, P(B)).life(B, -2);
            let h = pw(&g, id, 2);
            assert_eq!(h.after.player(A).library.len(), 22);
        }
        "Sanctuary Wall" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            assert!(z.after.obj(foe).tapped);
            for c in [id, foe] {
                z.counters(c, "STUN", 1);
            }
        }
        "Sanctum Guardian" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let c = spell(&mut g, db, "Shock", &[O(bear)]);
            source(&mut g, id, Some(O(bear)), c);
            assert!(g.battlefield.contains(&bear) && g.obj(bear).damage == 0);
        }
        "Sapling Nursery" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let x = field(&g, A, "Forest");
            let z = act(&g, id, None);
            z.gain(auto, Indestructible);
            z.gain(x, Indestructible);
        }
        "Sapseep Forest" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, 1);
        }
        "Sarkhan Unbroken" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Universal Automaton");
            });
            seed(&mut g, id, "LOYALTY", 8);
            let z = act(&g, id, None);
            z.draw(A, 1);
            assert_eq!(z.after.player(A).pool.counts().iter().sum::<u32>(), 1);
            pw(&g, id, 1).tokens(A, 1, "Dragon", Some((4, 4)), false, &[Flying]);
            let h = pw(&g, id, 2).after;
            moved(&h, top(&g), Battlefield);
        }
        "Sawback Manticore" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.gain(id, Flying);
            atk(&mut g, id);
            let h = mode(&g, id, 1, O(id));
            assert_eq!(h.after.obj(id).damage, 2);
        }
        "Sawblade Scamp" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "OIL", 1);
            let z = act(&g, id, None);
            z.life(B, -1);
        }
        "Scaled Nurturer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "G");
            let mut h = use_mana(&g, id);
            cast(&mut h, db, "Universal Automaton", &[]);
            assert_eq!(h.player(A).life, 42);
        }
        "Scampire" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            sticker(&mut g);
            let id = cast(&mut g, db, n, &[]);
            let x = grave(&g, "Walking Corpse");
            let z = act(&g, id, Some(O(x)));
            let mut h = z.after;
            let c = moved(&h, x, Battlefield);
            assert!(has(&h, c, Haste));
            end(&mut h);
            moved(&h, c, Exile);
        }
        "Scarwood Bandits" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let rock = field(&g, B, "Bone Saw");
            for l in ["Forest", "Island", "Plains"] {
                let c = field(&g, B, l);
                tapped(&mut g, c);
            }
            take(&g, id, 0, rock);
        }
        "Scavenged Brawler" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.counters(bear, "P1P1", 4);
            for k in [Flying, Vigilance, Trample, Lifelink] {
                z.gain(bear, k);
            }
        }
        "Scroll Rack" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).hand.len(), 4);
            for &c in g.player(A).library.iter().rev().take(4) {
                moved(&z.after, c, Hand);
            }
        }
        "Scuttlegator" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 3);
        }
        "Sea Snidd" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            assert!(!ch(&z.after, x, "Forest"));
        }
        "Second Little Pig" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(pt(&z.after, id), (4, 4));
            z.gain(id, Flying);
            assert!(!legal(&z.after, id, 0));
        }
        "Secret Door" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert!(z.after.seat.dungeons.contains_key(&A));
        }
        "Selesnya Keyrune" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "G W");
            let _h = animated(&g, id, "Wolf", 3, 3, &[]);
        }
        "Sensei Golden-Tail" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.counters(bear, "TRAINING", 1);
            assert!(ch(&z.after, bear, "Samurai"));
        }
        "Senu, Keen-Eyed Protector" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            reveal(&g, id, 2, Purpose::Scry);
            let z = act(&g, id, None);
            z.life(A, 2);
            moved(&z.paid, id, Exile);
        }
        "Serrated Arrows" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "ARROWHEAD", 3);
            let z = act(&g, id, Some(O(foe)));
            z.counters(foe, "M1M1", 1);
            assert_eq!(count(&z.after, id, "ARROWHEAD"), 2);
        }
        "Serum Sovereign" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "OIL", 1);
            reveal(&g, id, 2, Purpose::Scry);
            let z = act(&g, id, None);
            z.draw(A, 1);
        }
        _ => unreachable!(),
    }
}

fn batch480(n: &str, db: &mut DB) {
    match n {
        "Serum-Core Chimera" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "OIL", 3);
            let z = act(&g, id, None);
            z.draw(A, 1);
            assert_eq!(count(&z.after, id, "OIL"), 0);
        }
        "Seven of Nine, Tertiary Adjunct" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            loot(&z);
            assert!(z
                .after
                .battlefield
                .iter()
                .any(|&c| count(&z.after, c, "CHARGE") == 2));
        }
        "Sewer Crocodile" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, None);
            unblock(&g, &z.after, foe, id);
        }
        "Shabraz, the Skyshark" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let z = act(&g, id, Some(O(auto)));
            z.gain(auto, Flying);
        }
        "Shadow-Rite Priest" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Walking Corpse");
            });
            let z = act(&g, id, None);
            moved(&z.after, top(&g), Battlefield);
        }
        "Shapesharer" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = multi(&mut g, id, 0, &[O(auto), O(foe)], 0);
            assert_eq!(pt(&z.after, auto), (4, 4));
        }
        "She-Hulk, Jade Defender" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let rock = field(&g, B, "Bone Saw");
            let z = act(&g, id, Some(O(rock)));
            moved(&z.after, rock, Graveyard);
            z.counters(id, "P1P1", 1);
        }
        "Sheltered Valley" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C");
        }
        "Shigeki, Jukai Visionary" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(size(&z.after, A, CardType::Land), 19);
            assert_eq!(z.after.player(A).graveyard.len(), 10);
            let (g, id) = fixture(db, n, "hand", |_| {});
            let c = grave(&g, "Walking Corpse");
            moved(&activate(&g, id, 1, Some(O(c)), 1).after, c, Hand);
        }
        "Shinen of Life's Roar" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            let mut h = z.after;
            atk(&mut h, bear);
            until(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(h
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
        }
        "Sigardian Paladin" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, bear, "P1P1", 1);
            let z = act(&g, id, Some(O(bear)));
            z.gain(bear, Trample);
            z.gain(bear, Lifelink);
        }
        "Silver Wyvern" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            spell(&mut g, db, "Shock", &[O(id)]);
            let z = act(&g, id, None);
            assert!(z.after.battlefield.contains(&id) && z.after.obj(id).damage == 0);
        }
        "Simic Manipulator" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let fly = field(&g, B, "Wind Drake");
            seed(&mut g, id, "P1P1", 4);
            let z = activate(&g, id, 0, Some(O(fly)), 2);
            assert_eq!(z.after.obj(fly).controller, A);
        }
        "Skophos Maze-Warden" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.body(id, 1, -1);
        }
        "Slimefoot and Squee" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let x = grave(&g, "Walking Corpse");
            let z = act(&g, id, Some(O(x)));
            moved(&z.after, x, Battlefield);
            moved(&z.after, id, Battlefield);
            z.tokens(A, 1, "Saproling", Some((1, 1)), false, &[]);
        }
        "Slivdrazi Monstrosity" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Sliver", Some((1, 1)), false, &[]);
            assert_eq!(
                use_mana(&z.after, tokens(&z.after, "Sliver")[0])
                    .player(A)
                    .pool
                    .counts()[5],
                1
            );
        }
        "Sliver Overlord" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Universal Automaton");
                plus(f, 1, "battlefield", "Universal Automaton");
            });
            let z = act(&g, id, None);
            moved(&z.after, top(&g), Hand);
            let x = field(&g, B, "Universal Automaton");
            take(&g, id, 1, x);
        }
        "Smelt-Ward Ignus" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let fly = field(&g, B, "Wind Drake");
            tapped(&mut g, fly);
            let z = act(&g, id, Some(O(fly)));
            assert_eq!(z.after.obj(fly).controller, A);
            assert!(!z.after.obj(fly).tapped);
            z.gain(fly, Haste);
            assert_eq!(advance(&z.after).obj(fly).controller, B);
        }
        "Smelting Vat" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Bone Saw");
                front(f, "Bone Saw");
            });
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).library.len(), 24);
            assert_eq!(size(&z.after, A, CardType::Artifact), 5);
        }
        "Snowslope Hunter" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let e = moved(&z.after, top(&g), Exile);
            assert!(!legal(&z.after, id, 0));
            moved(&play(&z.after, e), e, Battlefield);
        }
        "Soldevi Excavations" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "CU");
            reveal(&g, id, 1, Purpose::Scry);
            let (h, x) = fixture(db, n, "hand", |_| {});
            let s = play(&h, x);
            moved(&s, x, Battlefield);
            assert!(s
                .player(A)
                .graveyard
                .iter()
                .any(|&c| s.obj(c).card.name == "Island"));
            let (h, x) = fixture(db, n, "hand", |f| {
                f["players"][0]["battlefield"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|c| c != "Island")
            });
            moved(&play(&h, x), x, Graveyard);
        }
        "Solitary Cell" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "hand", "Isamaru, Hound of Konda");
            });
            let z = act(&g, id, None);
            z.draw(A, 1);
        }
        "Solphim, Mayhem Dominus" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.gain(id, Indestructible);
            assert_eq!(z.paid.player(A).hand.len(), 2);
        }
        "Soothsaying" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_ne!(g.player(A).library, z.after.player(A).library);
            let mut h = g.clone();
            let c = cmd(&mut h, id, 1, &[], 3);
            go(&mut h, c);
            until(&mut h, |s| {
                matches!(s.pending(), Decision::Arrange { .. }) || quiet(s)
            });
            assert!(matches!(h.pending(),Decision::Arrange{cards,..}if cards.len()==3));
        }
        "Soul Foundry" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let id = cast(&mut g, db, n, &[]);
            let z = activate(&g, id, 0, None, 2);
            z.tokens(A, 1, "Zombie", Some((2, 2)), false, &[]);
        }
        "Soul Ransom" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let id = cast(&mut g, db, n, &[O(foe)]);
            g = advance(&g);
            let a = g
                .legal_actions_of_card(B, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            go(&mut g, a);
            settle(&mut g);
            moved(&g, id, Graveyard);
            assert_eq!(g.player(A).hand.len(), 7);
        }
        "Soul of Windgrace" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, 3);
            pw(&g, id, 1).draw(A, 1);
            let h = pw(&g, id, 2);
            h.gain(id, Indestructible);
            assert!(h.after.obj(id).tapped);
        }
        "Soulbright Flamekin" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.gain(bear, Trample);
            let t = Some(O(bear));
            let h = act(&z.after, id, t);
            let u = act(&h.after, id, t);
            assert_eq!(u.after.player(A).pool.counts()[3], 8);
        }
        "Soulbright Seeker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let mem = field(&g, A, "Memnite");
            let large = field(&g, A, "Rumbling Baloth");
            let z = act(&g, id, Some(O(bear)));
            z.gain(bear, Trample);
            let h = act(&z.after, id, Some(O(large)));
            let u = act(&h.after, id, Some(O(mem)));
            assert_eq!(u.after.player(A).pool.counts()[3], 4);
        }
        "Sparkhunter Masticore" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = example(
                &mut g,
                "Name:Probe Walker\nTypes:Planeswalker Test\nLoyalty:5",
                Battlefield,
            );
            seed(&mut g, c, "LOYALTY", 4);
            let z = act(&g, id, Some(O(c)));
            z.counters(c, "LOYALTY", -1);
            pw(&g, id, 1).gain(id, Indestructible);
        }
        "Spell Satchel" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "BOOK", 3);
            mana(&g, id, "C");
            let z = act(&g, id, None);
            z.draw(A, 1);
            z.counters(id, "BOOK", 0);
            assert_eq!(count(&z.after, id, "BOOK"), 0);
        }
        "Spider-Slayer, Hatred Honed" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 2, "Robot", Some((1, 1)), true, &[Flying]);
        }
        "Spire Mechcycle" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 1);
            assert!(z.after.characteristics(id).is(CardType::Creature));
        }
        "Spirit Mirror" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let z = act(&g, id, Some(O(auto)));
            moved(&z.after, auto, Graveyard);
        }
        "Squirrel Wrangler" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 2, "Squirrel", Some((1, 1)), false, &[]);
            let h = pw(&z.after, id, 1);
            h.body(tokens(&z.after, "Squirrel")[0], 1, 1);
        }
        "Stalking Leonin" => {
            let (mut g, _id) = fixture(db, n, "hand", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let id = cast(&mut g, db, n, &[]);
            enemy(&mut g, foe);
            let z = act(&g, id, Some(O(foe)));
            moved(&z.after, foe, Exile);
        }
        "Starting Town" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C W U B R G");
        }
        "Stegron the Dinosaur Man" => {
            let (g, id) = fixture(db, n, "hand", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.body(bear, 3, 1);
            assert!(ch(&z.after, bear, "Dinosaur"));
        }
        "Stella Lee, Wild Card" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let _x = cast(&mut g, db, "Memnite", &[]);
            let _x = cast(&mut g, db, "Memnite", &[]);
            spell(&mut g, db, "Shock", &[P(A)]);
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).life + z.after.player(B).life, 76);
        }
        "Stern Judge" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, -3);
            z.life(B, 0);
        }
        _ => unreachable!(),
    }
}

fn batch520(n: &str, db: &mut DB) {
    match n {
        "Stoneforge Acolyte" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Bone Saw");
            });
            let auto = field(&g, A, "Universal Automaton");
            let z = act(&g, id, None);
            moved(&z.after, top(&g), Hand);
            assert!(z.paid.obj(auto).tapped);
        }
        "Stoneshock Giant" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 3);
        }
        "Stonespeaker Crystal" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "CC");
            let z = act(&g, id, Some(P(B)));
            z.draw(A, 1);
            assert!(z.after.player(B).graveyard.is_empty());
        }
        "Stormscale Anarch" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            z.life(B, -2);
        }
        "Strago and Relm" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            let mut h = z.after;
            let c = field(&h, A, "Wind Drake");
            assert!(has(&h, c, Haste));
            end(&mut h);
            moved(&h, c, Graveyard);
        }
        "Strionic Resonator" | "Tawnos, Urza's Apprentice" | "The Peregrine Dynamo" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            copy_case(&mut g, id, 1);
        }
        "Stronghold Overseer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, None);
            z.body(bear, -1, 0);
            z.body(foe, -1, 0);
        }
        "Study Hall" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C W U B R G");
        }
        "Stuffy Doll" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.obj(id).damage, 1);
        }
        "Subira, Tulzidi Caravanner" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(bear)));
            unblock(&g, &z.after, foe, bear);
            let h = pw(&g, id, 1);
            let mut a = h.after;
            hit(&mut a, bear);
            assert_eq!(a.player(A).hand.len(), 1);
        }
        "Sundial of the Infinite" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert!(matches!(z.after.step, Step::Cleanup | Step::End) || z.after.active == B);
        }
        "Sword of the Ages" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, Some(P(B)), 2);
            z.life(B, -3);
        }
        "Synthesis Pod" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            spell(&mut g, db, "Walking Corpse", &[]);
            let z = act(&g, id, Some(P(B)));
            field(&z.after, A, "Wind Drake");
        }
        "Séance Board" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "SOUL", 2);
            constrained(&g, id, 2, false);
        }
        "Targ Nar, Demon-Fang Gnoll" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            let (p, t) = pt(&g, id);
            z.body(id, p, t);
        }
        "Tasha Yar, Out of Time" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let z = act(&g, id, None);
            let mut h = z.after;
            let c = tokens_by_flag(&h)[0];
            assert_eq!(h.obj(c).card.name, n);
            end(&mut h);
            assert!(!h.battlefield.contains(&c));
        }
        "Tatsumasa, the Dragon's Fang" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Dragon", Some((5, 5)), false, &[Flying]);
            moved(&z.paid, id, Exile);
        }
        "Tawnos, Solemn Survivor" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            token_fixture(&mut g, db, "Memnite", 2);
            let c = tokens_by_flag(&g)[0];
            let z = act(&g, id, Some(O(c)));
            z.mill(A, 2);
            assert_eq!(tokens_by_flag(&z.after).len(), 3);
            assert_eq!(tokens_by_flag(&pw(&g, id, 1).after).len(), 1);
        }
        "Technodrome" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.draw(A, 1);
            z.counters(id, "P1P1", 1);
        }
        "Teferi's Care" => {
            let (mut g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Exploration");
            });
            let x = field(&g, B, "Exploration");
            let z = act(&g, id, Some(O(x)));
            moved(&z.after, x, Graveyard);
            let e = reserve(&mut g, db, "Exploration", Hand);
            go(&mut g, Action::cast(e, vec![]));
            let c = g.obj(e).moved_to.unwrap();
            let z = mode(&g, id, 1, O(c));
            moved(&z.after, c, Graveyard);
        }
        "Temporal Anomaly" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C");
            let z = act(&g, id, None);
            z.tokens(A, 1, "Planet", None, true, &[]);
            assert_eq!(z.after.player(A).hand.len(), 5);
            assert_eq!(z.after.player(A).library.len(), 20);
            let mut h = z.after;
            let planet = tokens(&h, "Planet")[0];
            assert!(h.characteristics(planet).is(CardType::Land));
            assert!(h.legal_mana_actions(A, &|i| i == planet).is_empty());
            untap(&mut h, planet);
            mana(&h, planet, "W U B R G");
        }
        "Terraformer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, None);
            assert!(!ch(&z.after, x, "Forest"));
            assert!(ch(&advance(&z.after), x, "Forest"));
        }
        "Tetsuo Umezawa" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            tapped(&mut g, foe);
            let z = act(&g, id, Some(O(foe)));
            moved(&z.after, foe, Graveyard);
        }
        "Tezzeret, Master of the Bridge" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "LOYALTY", 8);
            let z = act(&g, id, None);
            z.life(A, 3);
            z.life(B, -3);
            let x = grave(&g, "Bone Saw");
            moved(&mode(&g, id, 1, O(x)).after, x, Hand);
            let u = pw(&g, id, 2);
            assert_eq!(u.after.player(A).library.len(), 14);
        }
        "That Which Was Taken" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.counters(bear, "DIVINITY", 1);
            z.gain(bear, Indestructible);
        }
        "The Beamtown Bullies" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let x = grave(&g, "Walking Corpse");
            g = advance(&g);
            until(&mut g, |h| h.pending().player() == Some(A) && quiet(h));
            let z = multi(&mut g, id, 0, &[P(B), O(x)], 0);
            let y = moved(&z.after, x, Battlefield);
            assert_eq!(z.after.obj(y).controller, B);
            assert!(has(&z.after, y, Haste));
        }
        "The Black Gate" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            mana(&g, id, "B");
            let z = act(&g, id, Some(O(bear)));
            let mut h = z.after;
            hit(&mut h, bear);
            assert_eq!(h.player(B).life, 38);
        }
        "The Cabbage Merchant" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            token_fixture(&mut g, db, "Food", 2);
            let h = use_mana(&g, id);
            assert_eq!(h.player(A).pool.counts().iter().sum::<u32>(), 1);
        }
        "The Darkness Crystal" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            moveout(&mut g, foe);
            let e = moved(&g, foe, Exile);
            let z = act(&g, id, Some(O(e)));
            let c = moved(&z.after, e, Battlefield);
            assert!(z.after.obj(c).tapped);
            assert_eq!(pt(&z.after, c), (6, 6));
        }
        "The Gold Saucer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C");
            let z = activate(&g, id, 1, None, 0);
            z.draw(A, 1);
            assert_eq!(
                size(&g, A, CardType::Artifact) - size(&z.paid, A, CardType::Artifact),
                2
            );
        }
        "The Grim Captain's Locker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            reveal(&g, id, 1, Purpose::Surveil);
            let z = act(&g, id, None);
            z.mill(A, 1);
            let c = grave(&g, "Walking Corpse");
            assert!(g.legal_actions_of_card(A, c).is_empty());
            let mut h = pw(&g, id, 1).after;
            cast_legal(&mut h, c);
            field(&h, A, "Walking Corpse");
            assert_eq!(h.player(A).exile.len(), 4);
        }
        "The Mind Stone" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W");
            let z = act(&g, id, None);
            let mut h = z.after;
            end(&mut h);
            assert!(g.battlefield.iter().any(|&c| h.obj(c).moved_to.is_some()));
        }
        "The Notary Hobbits" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "CC");
        }
        "The Royal Scions" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, id, "LOYALTY", 8);
            let z = act(&g, id, None);
            loot(&z);
            let h = mode(&g, id, 1, O(bear));
            h.gain(bear, FirstStrike);
            h.gain(bear, Trample);
            h.body(bear, 2, 0);
            pw(&g, id, 2).draw(A, 4);
        }
        "The Skullspore Nexus" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            z.body(bear, 2, 0);
        }
        "The Sound of Drums" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let z = act(&g, id, None);
            moved(&z.after, id, Hand);
        }
        "The Unicomplex" => {
            let (mut g, id) = fixture(db, n, "hand", |_| {});
            g = play(&g, id);
            let id = field(&g, A, n);
            mana(&g, id, "B");
            assert_eq!(g.obj(top(&g)).card.name, "Walking Corpse");
        }
        "The Wandering Emperor" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            seed(&mut g, id, "LOYALTY", 4);
            let z = act(&g, id, Some(O(bear)));
            z.counters(bear, "P1P1", 1);
            z.gain(bear, FirstStrike);
            pw(&g, id, 1).tokens(A, 1, "Samurai", Some((2, 2)), false, &[Vigilance]);
            tapped(&mut g, foe);
            let h = mode(&g, id, 2, O(foe));
            moved(&h.after, foe, Exile);
            h.life(A, 2);
        }
        _ => unreachable!(),
    }
}

fn batch560(n: &str, db: &mut DB) {
    match n {
        "The Wandering Minstrel" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            example(&mut g, "Name:Probe Town\nTypes:Land Town", Battlefield);
            let z = act(&g, id, None);
            z.body(bear, 1, 1);
            z.body(foe, 0, 0);
        }
        "Thelonite Druid" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, None);
            assert_eq!(pt(&z.after, x), (2, 3));
            assert!(ch(&z.after, x, "Forest"));
        }
        "Thought Dissector" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, Some(P(B)), 4);
            assert_eq!(z.after.player(B).graveyard.len(), 5);
            assert_eq!(size(&z.after, A, CardType::Artifact), 4);
        }
        "Thought Shucker" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.draw(A, 1);
            z.counters(id, "P1P1", 1);
            assert!(!legal(&z.after, id, 0));
        }
        "Thrull Champion" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 1, "battlefield", "Universal Automaton");
            });
            let x = field(&g, B, "Universal Automaton");
            take(&g, id, 0, x);
        }
        "Thunder Totem" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "W");
            let _h = animated(&g, id, "Spirit", 2, 2, &[Flying, FirstStrike]);
        }
        "Tideshaper Mystic" | "Tundra Kavu" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            assert!(!ch(&z.after, x, "Forest"));
        }
        "Time Vault" | "Timestream Navigator" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(advance(&z.after).active, A);
        }
        "Tinybones, Bauble Burglar" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.player(B).hand.len(), 3);
        }
        "Tinybones, Trinket Thief" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][1]["hand"] = json!([]);
            });
            let z = act(&g, id, None);
            z.life(B, -10);
        }
        "Tolaria" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "U");
            assert!(!legal(&g, id, 0));
        }
        "Tolsimir Wolfblood" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Wolf", Some((4, 4)), false, &[]);
        }
        "Tomb of Urami" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "B");
            let z = act(&g, id, None);
            z.tokens(A, 1, "Demon", Some((5, 5)), false, &[Flying]);
            assert_eq!(size(&z.after, A, CardType::Land), 0);
        }
        "Tome of Legends" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "PAGE", 1);
            let z = act(&g, id, None);
            z.draw(A, 1);
            assert_eq!(count(&z.paid, id, "PAGE"), 0);
        }
        "Tornado" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            moved(&z.after, foe, Graveyard);
            z.counters(id, "VELOCITY", 1);
        }
        "Towering Titan" => {
            let (mut g, id) = fixture(db, n, "fresh", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            example(
                &mut g,
                "Name:Test Wall\nTypes:Creature Wall\nPT:0/4\nK:Defender",
                Battlefield,
            );
            let z = act(&g, id, None);
            z.gain(bear, Trample);
            z.gain(foe, Trample);
        }
        "Trade Caravan" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "CURRENCY", 3);
            let x = field(&g, A, "Forest");
            tapped(&mut g, x);
            until(&mut g, |h| {
                h.active == B
                    && h.step == Step::Upkeep
                    && h.pending().player() == Some(A)
                    && quiet(h)
            });
            let z = act(&g, id, Some(O(x)));
            assert!(!z.after.obj(x).tapped);
        }
        "Trading Post" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.life(A, 4);
            pw(&g, id, 1).tokens(A, 1, "Goat", Some((0, 1)), false, &[]);
            let x = grave(&g, "Bone Saw");
            moved(&mode(&g, id, 2, O(x)).after, x, Hand);
            pw(&g, id, 3).draw(A, 1);
        }
        "Transmogrant Altar" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.tokens(A, 1, "Zombie", Some((3, 3)), false, &[]);
            let h = use_mana(&g, id);
            assert_eq!(h.player(A).pool.counts()[5], 3);
            assert!(h.battlefield.len() < g.battlefield.len());
        }
        "Triad of Fates" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            z.counters(foe, "FATE", 1);
            let h = use_after(&z.after, id, 2, Some(O(foe)));
            moved(&h.after, foe, Exile);
            h.draw(B, 2);
            let h = use_after(&z.after, id, 1, Some(O(foe)));
            blink(&h.after, foe);
        }
        "Triskaidekaphile" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.draw(A, 1);
        }
        "Twinning Glass" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let _x = cast(&mut g, db, "Walking Corpse", &[]);
            let z = act(&g, id, None);
            assert_eq!(size(&z.after, A, CardType::Creature), 6);
        }
        "Tyrite Sanctum" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Isamaru, Hound of Konda");
            });
            mana(&g, id, "C");
            let x = field(&g, A, "Isamaru, Hound of Konda");
            let z = act(&g, id, Some(O(x)));
            z.counters(x, "P1P1", 1);
            let mut h = z.after;
            assert!(ch(&h, x, "God"));
            untap(&mut h, id);
            let z = activate(&h, id, 1, Some(O(x)), 0);
            z.gain(x, Indestructible);
        }
        "Ugin's Labyrinth" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C");
        }
        "Underhanded Designs" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            moved(&z.after, foe, Graveyard);
        }
        "Unnatural Selection" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = act(&g, id, Some(O(bear)));
            assert!(!ch(&z.after, bear, "Bear"));
        }
        "Unstable Frontier" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "C");
            let x = field(&g, A, "Forest");
            let z = act(&g, id, Some(O(x)));
            assert!(!ch(&z.after, x, "Forest"));
        }
        "Ursine Fylgja" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "HEALING", 4);
            let z = act(&g, id, None);
            let mut h = z.after;
            cast(&mut h, db, "Shock", &[O(id)]);
            assert_eq!(h.obj(id).damage, 1);
            pw(&g, id, 1).counters(id, "HEALING", 1);
        }
        "Urza's Workshop" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Urza's Tower");
            });
            mana(&g, id, "C CC");
        }
        "Vaevictis Asmadi" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            for i in 0..3 {
                pw(&g, id, i).body(id, 1, 0);
            }
        }
        "Valiant Veteran" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let z = act(&g, id, None);
            z.counters(auto, "P1P1", 1);
        }
        "Vantress Gargoyle" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.mill(A, 1);
            z.mill(B, 1);
        }
        "Vedalken Shackles" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let fly = field(&g, B, "Wind Drake");
            take(&g, id, 0, fly);
        }
        "Venom, Deadly Devourer" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let x = grave(&g, "Walking Corpse");
            let z = act(&g, id, Some(O(x)));
            moved(&z.after, x, Exile);
            assert!(z
                .after
                .battlefield
                .iter()
                .any(|&c| count(&z.after, c, "P1P1") == 2));
        }
        "Ventifact Bottle" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = activate(&g, id, 0, None, 3);
            z.counters(id, "CHARGE", 3);
        }
        "Vhati il-Dal" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            assert!(matches!(pt(&z.after, foe), (4, 1) | (1, 4)));
        }
        "Vintara Elephant" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert!(!has(&z.after, id, Trample));
            assert!(has(&advance(&z.after), id, Trample));
        }
        "Vish Kal, Blood Arbiter" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 2);
            let h = mode(&z.after, id, 1, O(foe));
            h.body(foe, -2, -2);
        }
        _ => unreachable!(),
    }
}

fn batch600(n: &str, db: &mut DB) {
    match n {
        "Vivien on the Hunt" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "LOYALTY", 4);
            let z = act(&g, id, None);
            field(&z.after, A, "Wind Drake");
            pw(&g, id, 2).tokens(A, 1, "Rhino", Some((4, 4)), false, &[]);
            let y = pw(&g, id, 1);
            assert_eq!(
                y.after.player(A).library.len() + 5,
                g.player(A).library.len()
            );
            assert_eq!(y.after.player(A).hand.len(), g.player(A).hand.len() + 2);
            assert_eq!(
                y.after.player(A).graveyard.len(),
                g.player(A).graveyard.len() + 3
            );
        }
        "Vivien, Champion of the Wilds" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            seed(&mut g, id, "LOYALTY", 4);
            let z = act(&g, id, Some(O(bear)));
            z.gain(bear, Vigilance);
            z.gain(bear, Reach);
            let h = pw(&g, id, 1);
            assert_eq!(h.after.player(A).exile.len(), 1);
        }
        "Vodalian Mystic" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = spell(&mut g, db, "Shock", &[P(B)]);
            let old = g.characteristics(c).colors.clone();
            start(&mut g, id, None);
            until(&mut g, |h| {
                h.stack.len() == 1 && matches!(h.pending(), Decision::Priority { .. })
            });
            assert_ne!(g.characteristics(c).colors, old);
        }
        "Vortex Elemental" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            let mut h = mode(&g, id, 1, O(foe)).after;
            atk(&mut h, id);
            until(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(h
                .submit(B, Action::DeclareBlockers { blocks: vec![] })
                .is_err());
            go(
                &mut h,
                Action::DeclareBlockers {
                    blocks: vec![(foe, id)],
                },
            );
            block(&mut g, id, foe);
            let z = act(&g, id, None);
            moved(&z.after, id, Library);
            moved(&z.after, foe, Library);
        }
        "Wakestone Gargoyle" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let c = example(
                &mut g,
                "Name:Test\nTypes:Creature Wall\nPT:2/4\nK:Defender",
                Battlefield,
            );
            let z = act(&g, id, None);
            let mut h = z.after;
            hit(&mut h, c);
            assert_eq!(h.player(B).life, 38);
        }
        "Walking Wall" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.body(id, 3, -1);
            assert!(!legal(&z.after, id, 0));
        }
        "Wall of Forgotten Pharaohs" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            example(&mut g, "Name:Probe Desert\nTypes:Land Desert", Graveyard);
            let z = act(&g, id, Some(P(B)));
            z.life(B, -1);
        }
        "Wall of Vipers" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let foe = field(&g, B, "Rumbling Baloth");
            enemy(&mut g, foe);
            until(&mut g, |h| {
                matches!(h.pending(), Decision::DeclareBlockers { .. })
            });
            go(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(id, foe)],
                },
            );
            until(&mut g, |h| quiet(h) && h.pending().player() == Some(A));
            let z = act(&g, id, Some(O(foe)));
            moved(&z.after, foe, Graveyard);
            moved(&z.after, id, Graveyard);
        }
        "Wand of Denial" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                front(f, "Memnite");
            });
            let z = act(&g, id, Some(P(A)));
            moved(&z.after, top(&g), Graveyard);
            z.life(A, -2);
        }
        "Wandering Fumarole" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "U R");
            let h = animated(&g, id, "Elemental", 1, 4, &[]);
            let z = activate(&h, id, 1, None, 0);
            assert_eq!(pt(&z.after, id), (4, 1));
        }
        "War Balloon" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "FIRE", 2);
            let z = act(&g, id, None);
            z.counters(id, "FIRE", 1);
            assert!(z.after.characteristics(id).is(CardType::Creature));
        }
        "War Barge" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(bear)));
            assert!(!z.after.can_block(foe, bear));
            let mut h = z.after;
            cast(&mut h, db, "Shatter", &[O(id)]);
            moved(&h, bear, Graveyard);
        }
        "War Tax" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let z = activate(&g, id, 0, None, 2);
            let mut h = z.after;
            drain(&mut h);
            until(&mut h, |s| {
                matches!(s.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(h
                .submit(
                    A,
                    Action::DeclareAttackers {
                        attackers: vec![(bear, P(B))]
                    }
                )
                .is_err());
        }
        "Warden of the Inner Sky" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "P1P1", 2);
            let z = act(&g, id, None);
            z.counters(id, "P1P1", 1);
            z.gain(id, Flying);
            z.gain(id, Vigilance);
            assert_ne!(top(&g), top(&z.after));
        }
        "Watchers of the Dead" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 1, "graveyard", "Forest");
            });
            let z = act(&g, id, None);
            assert_eq!(z.after.player(B).graveyard.len(), 2);
            assert_eq!(z.after.player(B).exile.len(), 1);
        }
        "Waterbender Ascension" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(bear)));
            unblock(&g, &z.after, foe, bear);
        }
        "Willow Satyr" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 1, "battlefield", "Isamaru, Hound of Konda");
            });
            let x = field(&g, B, "Isamaru, Hound of Konda");
            take(&g, id, 0, x);
        }
        "Wingspan Mentor" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let x = example(
                &mut g,
                "Name:Probe\nTypes:Creature\nPT:2/2\nK:Flying",
                Battlefield,
            );
            let z = act(&g, id, None);
            z.counters(x, "P1P1", 1);
            z.counters(bear, "P1P1", 0);
            targeted_entry(db, n, "FLYING", Some(Flying));
        }
        "Winter Soldier, Icy Assassin" => {
            let (g, id) = fixture(db, n, "graveyard", |_| {});
            let saw = field(&g, A, "Bone Saw");
            let z = act(&g, id, None);
            let c = moved(&z.after, id, Battlefield);
            assert_eq!(count(&z.after, c, "FINALITY"), 1);
            assert_eq!(z.after.obj(saw).attached_to, Some(c));
        }
        "Winter, Cursed Rider" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let auto = field(&g, A, "Universal Automaton");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = activate(&g, id, 0, None, 1);
            z.body(foe, -1, -1);
            z.body(auto, 0, 0);
        }
        "Wishclaw Talisman" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "WISH", 3);
            let z = act(&g, id, None);
            assert_eq!(z.after.obj(id).controller, B);
            assert_eq!(z.after.player(A).hand.len(), 5);
            assert_eq!(z.after.player(A).library.len(), 23);
        }
        "Wishing Well" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.counters(id, "COIN", 1);
            assert!(z
                .after
                .player(A)
                .exile
                .iter()
                .any(|&c| z.after.obj(c).card.name == "Shock"));
        }
        "Woe Strider" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            reveal(&g, id, 1, Purpose::Scry);
        }
        "Wojek Apothecary" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let large = field(&g, A, "Rumbling Baloth");
            let z = act(&g, id, Some(O(bear)));
            let mut h = z.after;
            cast(&mut h, db, "Shock", &[O(large)]);
            assert_eq!(h.obj(large).damage, 1);
        }
        "Wolverine, Best There Is" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.obj(id).regen_shields, 1);
            super::regen(&z.after, db, id);
        }
        "Wonderscape Sage" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            loot(&z);
            assert_eq!(size(&z.after, A, CardType::Land), 17);
        }
        "Wood Sage" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert_eq!(z.after.player(A).library.len(), 20);
            assert_eq!(z.after.player(A).graveyard.len(), 11);
        }
        "Xathrid Slyblade" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            z.gain(id, FirstStrike);
            z.gain(id, Deathtouch);
            assert!(!has(&z.after, id, Hexproof));
        }
        "Yawgmoth, Thran Physician" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let large = field(&g, A, "Rumbling Baloth");
            let foe = field(&g, B, "Rumbling Baloth");
            let z = act(&g, id, Some(O(foe)));
            z.draw(A, 1);
            z.counters(foe, "M1M1", 1);
            seed(&mut g, large, "P1P1", 1);
            pw(&g, id, 1).counters(large, "P1P1", 1);
        }
        "Yes Man, Personal Securitron" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, Some(P(B)));
            z.draw(A, 2);
            z.counters(id, "QUEST", 1);
            assert_eq!(z.after.obj(id).controller, B);
        }
        "Yue, the Moon Spirit" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                f["players"][0]["hand"] = json!(["Shock"]);
            });
            let z = act(&g, id, None);
            assert!(z.after.player(A).hand.is_empty());
            assert_eq!(z.after.player(A).life + z.after.player(B).life, 78);
        }
        "Zaxara, the Exemplary" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            mana(&g, id, "WW UU BB RR GG");
        }
        "Zektar Shrine Expedition" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            seed(&mut g, id, "QUEST", 3);
            let z = act(&g, id, None);
            z.tokens(A, 1, "Elemental", Some((7, 1)), false, &[Trample, Haste]);
            let mut h = z.after;
            end(&mut h);
            assert!(tokens(&h, "Elemental").is_empty());
        }
        "Zerapa Minotaur" => {
            let (g, id) = fixture(db, n, "battlefield", |_| {});
            let z = act(&g, id, None);
            assert!(!has(&z.after, id, FirstStrike));
            assert!(has(&advance(&z.after), id, FirstStrike));
        }
        "Zimone, Paradox Sculptor" => {
            let (mut g, id) = fixture(db, n, "battlefield", |_| {});
            let bear = field(&g, A, "Runeclaw Bear");
            let large = field(&g, A, "Rumbling Baloth");
            for c in [bear, large] {
                seed(&mut g, c, "P1P1", 2);
            }
            let z = multi(&mut g, id, 0, &[O(bear), O(large)], 0);
            for c in [bear, large] {
                z.counters(c, "P1P1", 2);
            }
        }
        "Zur, Eternal Schemer" => {
            let (g, id) = fixture(db, n, "battlefield", |f| {
                plus(f, 0, "battlefield", "Exploration");
            });
            let x = field(&g, A, "Exploration");
            let z = act(&g, id, Some(O(x)));
            assert_eq!(pt(&z.after, x), (1, 1));
        }
        _ => unreachable!(),
    }
}
