//! Spell-specific resolution checks. All setup precedes the real paid cast.
use super::*;
use mtg_engine::{
    card::{CounterKind, Keyword},
    Zone,
};

fn submit(g: &mut Game, a: Action) {
    g.submit(g.pending().player().unwrap(), a.clone())
        .unwrap_or_else(|e| panic!("{a:?}: {e:?}"));
}
fn settled(g: &Game) -> bool {
    g.stack.is_empty()
        && g.cast_window().is_none()
        && matches!(g.pending(), Decision::Priority { .. })
}
fn until(g: &mut Game, spell: &str, done: impl Fn(&Game) -> bool) {
    for _ in 0..240 {
        if done(g) {
            return;
        }
        let a = match g.pending() {
            Decision::PickCards {
                mut options,
                max,
                min,
                ..
            } if !spell.is_empty() && max > 0 => {
                let preferred = match spell {
                    "Aethermage's Touch" | "Blast of Genius" | "Feral Encounter"
                    | "Reviving Vapors" | "Neoform" => "Wind Drake",
                    "Consuming Vapors" | "Devour Flesh" | "Tribute to Hunger"
                    | "Twisted Justice" | "Syphon Flesh" => "Rumbling Baloth",
                    "Rupture" | "Tip the Scales" | "Curfew" => "Runeclaw Bear",
                    "Head Games" => "Shock",
                    _ => "",
                };
                options.sort_by_key(|&id| g.obj(id).card.name != preferred);
                let n = match spell {
                    "Rites of Initiation"
                    | "Sacred Rites"
                    | "Rites of Spring"
                    | "Harmony of Nature"
                    | "Marshaling the Troops"
                    | "Renounce"
                    | "Reprocess"
                    | "Ill-Timed Explosion"
                    | "Last Rites" => max.min(2),
                    _ => min.max(1),
                };
                Action::PickCards {
                    cards: options.into_iter().take(n).collect(),
                }
            }
            Decision::PickTargets { options, .. }
                if matches!(
                    spell,
                    "Fiery Encore"
                        | "Foray of Orcs"
                        | "Galuf's Final Act"
                        | "Showstopper"
                        | "Feral Encounter"
                        | "Jailbreak"
                ) =>
            {
                let expected = if spell == "Jailbreak" {
                    "Walking Corpse"
                } else {
                    "Rumbling Baloth"
                };
                let target = options
                    .into_iter()
                    .find(|t| matches!(t,Target::Object(id) if g.obj(*id).card.name == expected))
                    .unwrap();
                Action::PickTargets {
                    targets: vec![target],
                }
            }
            Decision::PickNumber { max, .. }
                if matches!(
                    spell,
                    "Rites of Initiation"
                        | "Sacred Rites"
                        | "Rites of Spring"
                        | "Renounce"
                        | "Reprocess"
                        | "Harmony of Nature"
                        | "Marshaling the Troops"
                        | "Last Rites"
                ) =>
            {
                Action::PickNumber { n: max.min(2) }
            }
            Decision::PickOptions {
                purpose: Purpose::ChooseColor,
                ..
            } if spell == "Searing Rays" => Action::PickOptions { picks: vec![4] },
            _ => mtg_engine::scenario::default_answer(g).unwrap().1,
        };
        submit(g, a)
    }
    panic!("stalled {:?}", g.pending())
}
fn pt(g: &Game, id: ObjectId) -> (i32, i32) {
    let v = g.card_view(id);
    (v.power.unwrap(), v.toughness.unwrap())
}
fn add(g: &mut Game, p: PlayerId, original: ObjectId, z: Zone) -> ObjectId {
    g.create_card(p, g.obj(original).card.clone(), z)
}
fn moved(g: &Game, id: ObjectId, z: Zone) -> ObjectId {
    let new = g.obj(id).moved_to.expect("object did not change zones");
    assert_eq!(g.obj(new).zone, z);
    new
}
fn tokens(g: &Game, ty: &str, num: usize, stats: Option<(i32, i32)>) -> Vec<ObjectId> {
    let ids: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&id| g.obj(id).token && g.obj(id).controller == A)
        .collect();
    assert_eq!(ids.len(), num, "{ty}");
    for &id in &ids {
        assert!(
            g.characteristics(id).types.has_subtype(ty),
            "{ty}: {:?}",
            g.obj(id).card.name
        );
        if let Some(s) = stats {
            assert_eq!(pt(g, id), s)
        }
    }
    ids
}
fn attack(g: &mut Game, id: ObjectId, defender: PlayerId) {
    until(g, "", |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    submit(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, Target::Player(defender))],
        },
    );
    until(g, "", |g| settled(g) && g.pending().player() == Some(A))
}
fn next_main(g: &mut Game) {
    let t = g.turn;
    until(g, "", |g| g.turn > t && g.step == Step::Main1 && settled(g))
}
// The activated cycling path has its own payment, discard, draw and trigger.
fn cycling(mut g: Game, spell: &str, card: ObjectId, bear: ObjectId, foe: ObjectId, fly: ObjectId) {
    if spell == "Resounding Roar" {
        let forest = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == "Forest")
            .unwrap();
        add(&mut g, A, forest, Zone::Battlefield);
        g.refresh();
    }
    let top = *g.player(A).library.last().unwrap();
    let activate = g
        .legal_actions_of_card(A, card)
        .into_iter()
        .find(|action| matches!(action, Action::Activate { .. }))
        .expect("cycling unavailable");
    submit(&mut g, activate);
    moved(&g, card, Zone::Graveyard);
    until(&mut g, "", |g| {
        settled(g) || matches!(g.pending(), Decision::PickTargets { .. })
    });
    if matches!(g.pending(), Decision::PickTargets { .. }) {
        let targets = match spell {
            "Dirge of Dread" | "Resounding Roar" => vec![Target::Object(bear)],
            "Resounding Scream" | "Resounding Thunder" => vec![Target::Player(B)],
            "Resounding Wave" => vec![Target::Object(foe), Target::Object(fly)],
            _ => panic!("unexpected cycling targets"),
        };
        submit(&mut g, Action::PickTargets { targets });
        until(&mut g, "", settled);
    }
    moved(&g, top, Zone::Hand);
    assert_eq!(g.player(A).hand.len(), 1);
    match spell {
        "Decree of Pain" => {
            moved(&g, bear, Zone::Graveyard);
            moved(&g, fly, Zone::Graveyard);
            assert_eq!(pt(&g, foe), (2, 2))
        }
        "Dirge of Dread" => {
            assert!(g.card_view(bear).keywords.contains(&Keyword::Fear));
            assert!(!g.card_view(foe).keywords.contains(&Keyword::Fear))
        }
        "Resounding Roar" => assert_eq!(pt(&g, bear), (8, 8)),
        "Resounding Scream" => assert_eq!(
            (g.player(B).hand.len(), g.player(B).graveyard.len()),
            (0, 3)
        ),
        "Resounding Thunder" => assert_eq!(g.player(B).life, 34),
        "Resounding Wave" => {
            moved(&g, foe, Zone::Hand);
            moved(&g, fly, Zone::Hand);
        }
        "Stir the Sands" => {
            tokens(&g, "Zombie", 1, Some((2, 2)));
        }
        "Djeru's Resolve" | "Fend Off" | "Jolted Awake" => (),
        _ => unreachable!(),
    }
}
fn land_available(g: &Game, card: ObjectId) -> bool {
    g.legal_actions_of_card(A, card)
        .iter()
        .any(|a| matches!(a, Action::PlayLand { .. }))
}
// Follow the same physical card through exile, its legal cast and resolution.
fn cast_exiled(mut g: Game, original: ObjectId, player: PlayerId) {
    let ex = moved(&g, original, Zone::Exile);
    if player == B {
        next_main(&mut g)
    }
    let action = g
        .legal_actions_of_card(player, ex)
        .into_iter()
        .find(|action| matches!(action, Action::Cast { .. }))
        .expect("cast permission missing");
    submit(&mut g, action);
    until(&mut g, "", settled);
    let permanent = moved(&g, g.obj(ex).moved_to.unwrap(), Zone::Battlefield);
    assert_eq!(g.obj(permanent).controller, player);
    assert_eq!(g.obj(permanent).owner, B);
}
// Exercise the independent graveyard triggers in addition to the spell.
fn grave_trigger(mut g: Game, spell: &str, card: ObjectId, bear: ObjectId, foe: ObjectId) {
    use Target::{Object, Player};
    use Zone::{Battlefield, Graveyard, Hand};
    let shock = g.player(A).graveyard[1];
    let zombie = g.player(A).graveyard[0];
    let mut basic = |p, n: &str| {
        let original = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == n)
            .unwrap();
        add(&mut g, p, original, Battlefield)
    };
    match spell {
        "Psychic Purge" => {
            basic(B, "Swamp");
            basic(B, "Forest");
            add(&mut g, A, shock, Hand);
            let rot = g.create_card(B, practice::catalog_db(&[]).get("Mind Rot").unwrap(), Hand);
            g.refresh();
            next_main(&mut g);
            submit(&mut g, Action::cast(rot, vec![Player(A)]));
            until(&mut g, "", settled);
            moved(&g, card, Graveyard);
            assert_eq!((g.player(A).life, g.player(B).life), (40, 35));
            return;
        }
        "Asgardian Inspiration" | "Unconventional Tactics" => {
            let tactic = spell == "Unconventional Tactics";
            basic(A, if tactic { "Plains" } else { "Mountain" });
            let follow = add(&mut g, A, if tactic { zombie } else { shock }, Hand);
            g.refresh();
            submit(
                &mut g,
                Action::cast(card, if tactic { vec![Object(bear)] } else { vec![] }),
            );
            until(&mut g, "", settled);
            let grave = moved(&g, g.obj(card).moved_to.unwrap(), Graveyard);
            submit(
                &mut g,
                Action::cast(follow, if tactic { vec![] } else { vec![Player(B)] }),
            );
            until(&mut g, "", settled);
            moved(&g, grave, Hand);
        }
        "Death Spark" | "Rekindled Flame" => {
            let spark = spell == "Death Spark";
            let rot = (!spark).then(|| {
                g.create_card(A, practice::catalog_db(&[]).get("Mind Rot").unwrap(), Hand)
            });
            g.refresh();
            submit(&mut g, Action::cast(card, vec![Player(B)]));
            until(&mut g, "", settled);
            let grave = moved(&g, g.obj(card).moved_to.unwrap(), Graveyard);
            if let Some(discard) = rot {
                submit(&mut g, Action::cast(discard, vec![Player(B)]));
                until(&mut g, "", settled);
                next_main(&mut g);
                let land = g.player(B).hand[0];
                submit(
                    &mut g,
                    Action::PlayLand {
                        card: land,
                        back: false,
                    },
                );
                assert!(g.player(B).hand.is_empty());
            } else {
                attack(&mut g, bear, B);
                until(&mut g, "", |g| {
                    matches!(g.pending(), Decision::DeclareBlockers { .. })
                });
                submit(
                    &mut g,
                    Action::DeclareBlockers {
                        blocks: vec![(foe, bear)],
                    },
                );
                next_main(&mut g);
                let dead = moved(&g, bear, Graveyard);
                assert!(g.player(A).graveyard.ends_with(&[grave, dead]));
            }
            next_main(&mut g);
            moved(&g, grave, Hand);
        }
        _ => unreachable!(),
    }
}

pub(super) fn check(mut g: Game, row: &Value) {
    use Keyword::*;
    use Target::{Object, Player};
    use Zone::{Battlefield, Exile, Graveyard, Hand, Library};
    let spell = row["name"].as_str().unwrap();
    let find = |p, n: &str| {
        *g.battlefield
            .iter()
            .find(|&&id| g.obj(id).controller == p && g.obj(id).card.name == n)
            .expect(n)
    };
    let card = g.player(A).hand[0];
    assert_eq!(g.obj(card).card.name, row["name"]);
    let bear = find(A, "Runeclaw Bear");
    let rock = find(A, "Memnite");
    let foe = find(B, "Rumbling Baloth");
    let fly = find(B, "Wind Drake");
    let metal = find(B, "Memnite");
    let island = find(B, "Island");
    let corpse = g.player(A).graveyard[0];
    let shock = g.player(A).graveyard[1];
    let dead = g.player(B).graveyard[0];
    if matches!(
        spell,
        "Decree of Pain"
            | "Dirge of Dread"
            | "Djeru's Resolve"
            | "Fend Off"
            | "Jolted Awake"
            | "Resounding Roar"
            | "Resounding Scream"
            | "Resounding Thunder"
            | "Resounding Wave"
            | "Stir the Sands"
    ) {
        cycling(g.clone(), spell, card, bear, foe, fly);
    }
    if matches!(
        spell,
        "Death Spark"
            | "Asgardian Inspiration"
            | "Unconventional Tactics"
            | "Psychic Purge"
            | "Rekindled Flame"
    ) {
        grave_trigger(g.clone(), spell, card, bear, foe);
    }
    let mut helper = None;
    match spell {
        "Abnormal Endurance"
        | "Demonic Gifts"
        | "Fake Your Own Death"
        | "Feign Death"
        | "Galuf's Final Act"
        | "Gnawing Crescendo"
        | "Infuse with Vitality"
        | "Pain 101"
        | "Return to Action"
        | "Showstopper"
        | "Supernatural Stamina"
        | "Undying Malice"
        | "Blinding Fog"
        | "Divine Light"
        | "Djeru's Resolve"
        | "Enshrouding Mist"
        | "Luminesce"
        | "Illuminating Lash"
        | "Riot Control"
        | "Fiery Encore" => {
            helper = Some(add(&mut g, A, shock, Hand));
            if spell == "Djeru's Resolve" {
                std::sync::Arc::make_mut(&mut g.objects[bear.0 as usize]).tapped = true;
            }
        }
        "Change of Fortune"
        | "Fateful Showdown"
        | "Heartwarming Redemption"
        | "Pyretic Charge"
        | "Rites of Initiation"
        | "Rites of Spring"
        | "Sacred Rites"
        | "Tolarian Winds" => {
            add(&mut g, A, fly, Hand);
            add(&mut g, A, shock, Hand);
        }
        "Baleful Stare" | "Psychic Theft" | "Temporal Intervention" | "Last Rites" => {
            helper = Some(add(&mut g, B, shock, Hand));
            if spell == "Last Rites" {
                add(&mut g, A, rock, Hand);
            }
        }
        "Campus Renovation" => helper = Some(add(&mut g, A, rock, Graveyard)),
        "Heed the Mists" | "Interpret the Signs" => {
            add(&mut g, A, fly, Library);
        }
        "Stomping Slabs" => {
            add(&mut g, A, card, Library);
        }
        "Transgress the Mind" => helper = Some(add(&mut g, B, fly, Hand)),
        "Vengeful Regrowth" => helper = Some(add(&mut g, A, island, Graveyard)),
        "Ignite Memories" => {
            add(&mut g, A, fly, Hand);
        }
        "Blessing of Frost" => {
            add(&mut g, A, foe, Battlefield);
        }
        "Flay Essence" | "Parting Thoughts" | "Hapatra's Mark" => {
            let (kind, n) = if spell == "Hapatra's Mark" {
                (CounterKind::M1M1, 1)
            } else {
                (CounterKind::P1P1, 2)
            };
            let id = if spell == "Hapatra's Mark" { bear } else { foe };
            std::sync::Arc::make_mut(&mut g.objects[id.0 as usize])
                .counters
                .insert(kind, n);
        }
        "Shackles of Treachery" | "Turn Against" => {
            std::sync::Arc::make_mut(&mut g.objects[foe.0 as usize]).tapped = true
        }
        "Repay in Kind" => g.players[1].life = 19,
        "Borne Upon a Wind" | "Scout's Warning" | "Due Respect" => {
            helper = Some(add(&mut g, A, rock, Hand))
        }
        "Entrapment Maneuver"
        | "Settle the Wreckage"
        | "Druid's Deliverance"
        | "Eerie Interference"
        | "Thwart the Enemy" => {
            next_main(&mut g);
            attack(&mut g, foe, A)
        }
        "Pack Attack" => attack(&mut g, bear, B),
        "Artifact Mutation" | "Divine Offering" => {
            let mut db = practice::catalog_db(&[]);
            helper = Some(g.create_card(B, db.get("Tidehollow Strix").unwrap(), Battlefield))
        }
        "Price of Progress" => {
            let mut db = practice::catalog_db(&[]);
            g.create_card(B, db.get("Command Tower").unwrap(), Battlefield);
        }
        _ => (),
    }
    g.refresh();
    let top = |p| {
        g.player(p)
            .library
            .iter()
            .rev()
            .copied()
            .collect::<Vec<_>>()
    };
    let our_top = top(A);
    let their_top = top(B);
    let target = match spell {
        "Abnormal Endurance"
        | "Blazing Crescendo"
        | "Boiling Blood"
        | "Defiling Tears"
        | "Demonic Gifts"
        | "Distortion Strike"
        | "Djeru's Resolve"
        | "Efflorescence"
        | "Enshrouding Mist"
        | "Enter the Enigma"
        | "Fake Your Own Death"
        | "Fatal Frenzy"
        | "Feign Death"
        | "Fend Off"
        | "Fleeting Flight"
        | "Galuf's Final Act"
        | "Give No Ground"
        | "Hapatra's Mark"
        | "Haste Magic"
        | "Heal the Scars"
        | "Imps' Taunt"
        | "Infuse with Vitality"
        | "Lumaret's Favor"
        | "Pain 101"
        | "Prismatic Lace"
        | "Resounding Roar"
        | "Return to Action"
        | "Run Wild"
        | "Sheltering Word"
        | "Slip Out the Back"
        | "Slip Through Space"
        | "Strength of the Coalition"
        | "Study the Classics"
        | "Subdue"
        | "Supernatural Stamina"
        | "Taigam's Strike"
        | "Touch of Moonglove"
        | "Unconventional Tactics"
        | "Undying Malice" => Some(Object(bear)),
        "Abstruse Appropriation"
        | "Aether Mutation"
        | "Agonizing Demise"
        | "Astarion's Thirst"
        | "Astral Confrontation"
        | "Breathe Your Last"
        | "Brightflame"
        | "Call for Blood"
        | "Candy Grapple"
        | "Cinder Cloud"
        | "Corpse Lunge"
        | "Death Mutation"
        | "Death's Caress"
        | "Deliver from Chaos"
        | "Devour in Shadow"
        | "Divide by Zero"
        | "Fanged Flames"
        | "Feed the Swarm"
        | "Flay Essence"
        | "Hurl Through Hell"
        | "Impossible Inferno"
        | "Ivory Charm"
        | "Kaervek's Purge"
        | "Khaaaaaaaaaaaannn!"
        | "Lethal Scheme"
        | "Monstrous Emergence"
        | "Nahiri's Sacrifice"
        | "Nahiri's Warcrafting"
        | "Oblivion Strike"
        | "Parting Thoughts"
        | "Recalibrate"
        | "Release to the Wind"
        | "Resounding Wave"
        | "Riverwheel Sweep"
        | "Roadside Blowout"
        | "Sever Soul"
        | "Shackles of Treachery"
        | "Suspicious Detonation"
        | "Terrifying Presence"
        | "Traitor's Roar"
        | "Turn Against"
        | "Vendetta"
        | "Vraska's Stoneglare"
        | "Whoosh!"
        | "Wisecrack" => Some(Object(foe)),
        "Complete Disregard" | "Lithomantic Barrage" | "Touch of the Void" => Some(Object(fly)),
        "Archaic's Agony" | "Mists of Lórien" => Some(Object(metal)),
        "Tectonic Rift" => Some(Object(island)),
        "Artifact Mutation" | "Campus Renovation" | "Divine Offering" | "Vengeful Regrowth" => {
            Some(Object(helper.unwrap()))
        }
        "Ignite Memories" => Some(Player(A)),
        "Jailbreak" | "Morbid Bloom" | "Reanimate" => Some(Object(dead)),
        "Jolted Awake" => Some(Object(corpse)),
        "Entrapment Maneuver"
        | "Settle the Wreckage"
        | "Crypt Incursion"
        | "Baleful Stare"
        | "Beacon of Immortality"
        | "Blast of Genius"
        | "Cerebral Vortex"
        | "Coerced Confession"
        | "Consuming Vapors"
        | "Corrupt"
        | "Covetous Urge"
        | "Cut Your Losses"
        | "Death Spark"
        | "Devour Flesh"
        | "Eternal Flame"
        | "Fateful Showdown"
        | "Ghostfire"
        | "Ghostfire Slice"
        | "Grave Birthing"
        | "Head Games"
        | "Illuminating Lash"
        | "Inside Information"
        | "Kitsune's Technique"
        | "Last Rites"
        | "Liliana's Indignation"
        | "Mjölnir's Might"
        | "Monomania"
        | "Outrageous Robbery"
        | "Peer into the Abyss"
        | "Petty Larceny"
        | "Praetor's Grasp"
        | "Psychic Intrusion"
        | "Psychic Purge"
        | "Psychic Theft"
        | "Pulse of the Dross"
        | "Pyrrhic Blast"
        | "Reality Hemorrhage"
        | "Rekindled Flame"
        | "Release to Memory"
        | "Resounding Scream"
        | "Resounding Thunder"
        | "Rite of Consumption"
        | "Search Warrant"
        | "Shadow of the Enemy"
        | "Siphon Insight"
        | "Skull Raid"
        | "Soulblast"
        | "Stomping Slabs"
        | "Surrounded by Orcs"
        | "Temporal Intervention"
        | "Tormented Thoughts"
        | "Transgress the Mind"
        | "Tribute to Hunger"
        | "Twisted Justice"
        | "Undying Flames"
        | "Witness the End" => Some(Player(B)),
        _ => None,
    };
    let mut cast = Action::cast(card, target.into_iter().collect());
    let Action::Cast { choices, .. } = &mut cast else {
        unreachable!()
    };
    match spell {
        "Call for Blood"
        | "Ichor Explosion"
        | "Momentous Fall"
        | "Morbid Curiosity"
        | "Nahiri's Sacrifice"
        | "Neoform"
        | "Pyrrhic Blast"
        | "Reckoner's Bargain"
        | "Rite of Consumption"
        | "Tormented Thoughts"
        | "Worthy Cause" => choices.sacrifice = vec![bear],

        "Soulblast" => choices.sacrifice = vec![bear, rock],
        "Blessing of Frost" | "Brave the Wilds" => choices.targets = vec![vec![]],
        "Corpse Lunge" => choices.cost_picks = vec![vec![corpse]],
        "Monstrous Emergence" => choices.cost_picks = vec![vec![bear]],
        "Ivory Charm" => choices.modes = vec![1],
        "Recuperate" => choices.modes = vec![0],
        "Agonizing Demise"
        | "Heroic Charge"
        | "Joint Exploration"
        | "Strength of the Coalition"
        | "Whoosh!" => choices.kicked = true,
        "Brightflame" | "Inside Information" | "Khaaaaaaaaaaaannn!" | "Occult Epiphany"
        | "Outrageous Robbery" => choices.x = 2,
        "Kaervek's Purge" | "Liliana's Indignation" => choices.x = 4,
        _ => (),
    }
    // An unblocked attack in the identical position must deal damage without prevention.
    let combat = matches!(
        spell,
        "Chameleon Blur"
            | "Commencement of Festivities"
            | "Defend the Hearth"
            | "Druid's Deliverance"
            | "Eerie Interference"
            | "Ethereal Haze"
            | "Fend Off"
            | "Harmless Assault"
            | "Hindervines"
            | "Hunter's Ambush"
            | "Inspire Awe"
            | "Repel the Abominable"
            | "Tanglesap"
            | "Terrifying Presence"
            | "Thwart the Enemy"
    );
    let defending = matches!(
        spell,
        "Druid's Deliverance" | "Eerie Interference" | "Thwart the Enemy"
    );
    let attacker = if spell == "Hunter's Ambush" {
        rock
    } else {
        bear
    };
    if combat {
        let mut untreated = g.clone();
        if !defending {
            attack(&mut untreated, attacker, B)
        }
        until(&mut untreated, "", |g| g.step == Step::Main2 && settled(g));
        assert_eq!(
            untreated.player(if defending { A } else { B }).life,
            40 - pt(&g, if defending { foe } else { attacker }).0
        )
    }
    submit(&mut g, cast);
    until(&mut g, spell, settled);
    let a = g.player(A);
    let b = g.player(B);
    let h = a.hand.len();
    let life = (a.life, b.life);
    let kw = |id, key| g.card_view(id).keywords.contains(&key);
    let counters = |id, kind| g.obj(id).counters.get(&kind).copied().unwrap_or(0);
    let plus = |id| counters(id, CounterKind::P1P1);
    let stats = |id| pt(&g, id);
    let dmg = |id| g.obj(id).damage;
    let tap = |id| g.obj(id).tapped;
    let tok = |ty, n, p, t| tokens(&g, ty, n, Some((p, t)));
    let gone = |id, z| {
        moved(&g, id, z);
    };
    let draws = |n| {
        assert_eq!((a.library.len() + n, h), (our_top.len(), n));
        for &id in &our_top[..n] {
            gone(id, Hand)
        }
    };
    let mill = |n| {
        assert_eq!(b.library.len() + n, their_top.len());
        for &id in &their_top[..n] {
            gone(id, Graveyard)
        }
    };
    let impulse = |ids: &[ObjectId], n| {
        for &id in &ids[..n] {
            gone(id, Exile)
        }
    };
    let wipe = || {
        for id in [bear, rock, foe, fly, metal] {
            gone(id, Graveyard)
        }
        assert!(g.battlefield.contains(&island));
    };
    let burn = |n| assert_eq!(life, (40, 40 - n));
    let pump = |p, t| assert_eq!(stats(bear), (2 + p, 2 + t));
    match spell {
        "Abnormal Endurance"
        | "Demonic Gifts"
        | "Fake Your Own Death"
        | "Feign Death"
        | "Galuf's Final Act"
        | "Gnawing Crescendo"
        | "Infuse with Vitality"
        | "Pain 101"
        | "Return to Action"
        | "Showstopper"
        | "Supernatural Stamina"
        | "Undying Malice" => {
            let delta = match spell {
                "Feign Death"
                | "Infuse with Vitality"
                | "Pain 101"
                | "Showstopper"
                | "Undying Malice" => 0,
                "Galuf's Final Act" | "Return to Action" => 1,
                _ => 2,
            };
            pump(delta, 0);
            if spell == "Return to Action" {
                assert!(kw(bear, Lifelink))
            }
            if matches!(spell, "Infuse with Vitality" | "Pain 101") {
                assert!(kw(bear, Deathtouch))
            }
            if spell == "Infuse with Vitality" {
                assert_eq!(a.life, 42)
            }
            submit(&mut g, Action::cast(helper.unwrap(), vec![Object(bear)]));
            until(&mut g, spell, settled);
            let grave = g.obj(bear).moved_to.unwrap();
            match spell {
                "Galuf's Final Act" => assert_eq!(pt(&g, foe), (7, 7)),
                "Gnawing Crescendo" => {
                    tokens(&g, "Rat", 1, Some((1, 1)));
                }
                "Showstopper" => assert_eq!(g.obj(foe).damage, 2),
                _ => {
                    let returned = moved(&g, grave, Battlefield);
                    assert_eq!(g.obj(returned).tapped, spell != "Demonic Gifts");
                    assert_eq!(
                        pt(&g, returned),
                        if matches!(spell, "Feign Death" | "Undying Malice") {
                            (3, 3)
                        } else {
                            (2, 2)
                        }
                    );
                    if spell == "Fake Your Own Death" {
                        tokens(&g, "Treasure", 1, None);
                    }
                }
            }
        }
        "Abstruse Appropriation" | "Hurl Through Hell" | "Release to the Wind" => cast_exiled(
            g.clone(),
            foe,
            if spell == "Release to the Wind" { B } else { A },
        ),
        "Astarion's Thirst" | "Astral Confrontation" | "Oblivion Strike" => gone(foe, Exile),
        "Act on Impulse"
        | "Asgardian Inspiration"
        | "Embrace the Unknown"
        | "Galvanic Relay"
        | "Inspired Tinkering"
        | "Light Up the Stage"
        | "Reckless Impulse"
        | "Rob the Archives" => {
            let n = match spell {
                "Act on Impulse" | "Inspired Tinkering" => 3,
                "Asgardian Inspiration" | "Galvanic Relay" => 1,
                _ => 2,
            };
            assert_eq!(a.exile.len(), n);
            impulse(&our_top, n);
            if spell == "Inspired Tinkering" {
                tokens(&g, "Treasure", 3, None);
            }
            let land = g.obj(our_top[0]).moved_to.unwrap();
            assert_eq!(land_available(&g, land), spell != "Galvanic Relay");
            next_main(&mut g);
            next_main(&mut g);
            assert_eq!(
                land_available(&g, land),
                !matches!(
                    spell,
                    "Act on Impulse" | "Asgardian Inspiration" | "Rob the Archives"
                )
            );
            next_main(&mut g);
            next_main(&mut g);
            assert!(!land_available(&g, land));
        }
        "Adversary by Algorithm" => {
            tok("Illusion", 1, 3, 3);
        }
        "Aether Mutation" | "Death Mutation" | "Deliver from Chaos" => {
            gone(
                foe,
                match spell {
                    "Aether Mutation" => Hand,
                    "Death Mutation" => Graveyard,
                    _ => Exile,
                },
            );
            tok(
                if spell == "Deliver from Chaos" {
                    "Borg"
                } else {
                    "Saproling"
                },
                4,
                1,
                1,
            );
        }
        "Aethermage's Touch" => {
            let drake = moved(&g, our_top[1], Battlefield);
            assert_eq!(a.library.len(), 24);
            next_main(&mut g);
            moved(&g, drake, Hand);
        }
        "Agonizing Demise" | "Kaervek's Purge" => {
            gone(foe, Graveyard);
            burn(4)
        }
        "Archaic's Agony" => {
            gone(metal, Graveyard);
            let colors = g
                .battlefield
                .iter()
                .filter(|&&id| tap(id) && g.obj(id).controller == A)
                .map(|&id| &g.obj(id).card.name)
                .collect::<std::collections::HashSet<_>>();
            assert!(colors.len() > 1);
            assert_eq!(a.exile.len(), colors.len() - 1);
            impulse(&our_top, colors.len() - 1)
        }
        "Artifact Mutation" | "Divine Offering" => {
            gone(helper.unwrap(), Graveyard);
            if spell == "Artifact Mutation" {
                tok("Saproling", 2, 1, 1);
            } else {
                assert_eq!(a.life, 42)
            }
        }
        "Avenge" | "Fumigate" | "Kaya's Wrath" => {
            wipe();
            assert_eq!(a.life, if spell == "Kaya's Wrath" { 42 } else { 45 })
        }
        "Awe for the Guilds" | "Tectonic Rift" => {
            if spell == "Tectonic Rift" {
                gone(island, Graveyard)
            }
            let mut h = g.clone();
            attack(&mut h, bear, B);
            until(&mut h, "", |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            let Decision::DeclareBlockers { candidates, .. } = h.pending() else {
                unreachable!()
            };
            assert!(!candidates.contains(&foe));
            assert!(candidates.contains(if spell == "Tectonic Rift" {
                &fly
            } else {
                &metal
            }));
        }
        "Baleful Stare" => draws(1),
        "Beacon of Immortality" => {
            assert_eq!(life, (40, 80));
            assert!(a
                .library
                .iter()
                .any(|&id| g.obj(id).card.name == g.obj(card).card.name))
        }
        "Blast of Genius" => {
            assert_eq!(h, 2);
            assert!(a
                .graveyard
                .iter()
                .any(|&id| g.obj(id).card.name == "Wind Drake"));
            burn(3)
        }
        "Blazing Crescendo" | "Haste Magic" => {
            pump(3, 1);
            impulse(&our_top, 1);
            assert_eq!(kw(bear, Haste), spell == "Haste Magic")
        }
        "Blessing of Frost" => draws(1),
        "Blinding Fog" | "Divine Light" | "Djeru's Resolve" | "Enshrouding Mist" | "Luminesce"
        | "Illuminating Lash" | "Riot Control" => {
            if spell == "Blinding Fog" {
                assert!(kw(bear, Hexproof) && kw(rock, Hexproof) && !kw(foe, Hexproof));
            }
            if spell == "Djeru's Resolve" {
                assert!(!tap(bear))
            }
            if spell == "Enshrouding Mist" {
                pump(1, 1)
            }
            if spell == "Riot Control" {
                assert_eq!(a.life, 43)
            }
            if spell == "Illuminating Lash" {
                burn(3)
            }
            let target = match spell {
                "Riot Control" | "Luminesce" => Player(A),
                "Illuminating Lash" => Player(B),
                _ => Object(bear),
            };
            let src = helper.unwrap();
            submit(&mut g, Action::cast(src, vec![target]));
            until(&mut g, spell, settled);
            if spell == "Illuminating Lash" {
                assert_eq!((g.player(A).hand.len(), g.player(B).life), (1, 35))
            } else if spell == "Riot Control" || spell == "Luminesce" {
                assert_eq!(
                    g.player(A).life,
                    if spell == "Riot Control" { 43 } else { 40 }
                )
            } else {
                assert!(g.battlefield.contains(&bear) && g.obj(bear).damage == 0)
            }
        }
        "Blood Money" => {
            wipe();
            assert!(tokens(&g, "Treasure", 5, None).into_iter().all(tap))
        }
        "Boiling Blood" | "Imps' Taunt" => {
            if spell == "Boiling Blood" {
                draws(1)
            }
            until(&mut g, "", |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            assert!(g
                .clone()
                .submit(A, Action::DeclareAttackers { attackers: vec![] })
                .is_err());
            submit(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(bear, Player(B))],
                },
            )
        }
        "Borne Upon a Wind" | "Scout's Warning" | "Due Respect" => {
            gone(our_top[0], Hand);
            let src = helper.unwrap();
            if spell != "Due Respect" {
                until(&mut g, "", |g| g.step != Step::Main1 && settled(g));
            }
            submit(&mut g, Action::cast(src, vec![]));
            until(&mut g, "", settled);
            let id = moved(&g, g.obj(src).moved_to.unwrap(), Battlefield);
            assert_eq!(g.obj(id).tapped, spell == "Due Respect")
        }
        "Brave the Wilds" => {
            assert_eq!(h, 1);
            assert!(
                g.characteristics(a.hand[0]).types.has_subtype("Forest")
                    || g.characteristics(a.hand[0]).types.has_subtype("Plains")
            )
        }
        "Brawl" => {
            let action = g
                .legal_actions_of_card(A, bear)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            let Action::Activate { index, .. } = action else {
                unreachable!()
            };
            submit(
                &mut g,
                Action::Activate {
                    source: bear,
                    index,
                    choices: mtg_engine::decision::Choices::targets(vec![vec![Object(foe)]]),
                },
            );
            until(&mut g, "", settled);
            assert_eq!(g.obj(foe).damage, 2)
        }
        "Breathe Your Last" => {
            gone(foe, Graveyard);
            assert_eq!(a.life, 41)
        }
        "Brightflame" => {
            gone(bear, Graveyard);
            assert_eq!((dmg(foe), dmg(fly), a.life), (2, 0, 44))
        }
        "Call for Blood" | "Ichor Explosion" | "Tip the Scales" => {
            gone(bear, Graveyard);
            assert_eq!(stats(foe), (2, 2));
            if spell != "Call for Blood" {
                for id in [rock, fly, metal] {
                    gone(id, Graveyard)
                }
            } else {
                assert_eq!(stats(fly), (2, 2))
            }
        }
        "Call from the Grave" | "Reanimate" | "Jailbreak" | "Jolted Awake" => {
            let selected = if g.obj(dead).moved_to.is_some() {
                dead
            } else {
                corpse
            };
            let new = moved(&g, selected, Battlefield);
            assert_eq!(
                g.obj(new).controller,
                if spell == "Jailbreak" { B } else { A }
            );
            if spell == "Jailbreak" {
                gone(corpse, Battlefield)
            }
            if matches!(spell, "Call from the Grave" | "Reanimate") {
                assert_eq!(a.life, 38)
            }
        }
        "Call the Scions" => {
            tok("Scion", 2, 1, 1);
        }
        "Campus Renovation" => {
            gone(helper.unwrap(), Battlefield);
            impulse(&our_top, 2)
        }
        "Candy Grapple" => assert_eq!(stats(foe), (1, 1)),
        "Ceaseless Conflict" => {
            wipe();
            tok("Spirit", 2, 3, 2);
        }
        "Cerebral Vortex" => {
            burn(2);
            assert_eq!(b.hand.len(), 4);
            for &id in &their_top[..2] {
                gone(id, Hand)
            }
        }
        _ if combat => {
            if !defending {
                attack(&mut g, attacker, B)
            }
            until(&mut g, "", |g| g.step == Step::Main2 && settled(g));
            assert_eq!((g.player(A).life, g.player(B).life), (40, 40))
        }
        "Change of Fortune"
        | "Fateful Showdown"
        | "Heartwarming Redemption"
        | "Pyretic Charge"
        | "Tolarian Winds" => {
            draws(match spell {
                "Heartwarming Redemption" => 3,
                "Pyretic Charge" => 4,
                _ => 2,
            });
            assert_eq!(a.graveyard.len(), 5);
            match spell {
                "Fateful Showdown" => burn(2),
                "Heartwarming Redemption" => assert_eq!(a.life, 43),
                "Pyretic Charge" => pump(2, 0),
                _ => (),
            }
        }
        "Cinder Cloud"
        | "Death's Caress"
        | "Impossible Inferno"
        | "Lethal Scheme"
        | "Suspicious Detonation"
        | "Wisecrack" => gone(foe, Graveyard),
        "Coerced Confession" => {
            mill(4);
            draws(2)
        }
        "Complete Disregard" | "Touch of the Void" => gone(fly, Exile),
        "Consuming Vapors" | "Devour Flesh" | "Tribute to Hunger" | "Twisted Justice"
        | "Syphon Flesh" => {
            gone(foe, Graveyard);
            match spell {
                "Devour Flesh" => assert_eq!(life, (40, 44)),
                "Twisted Justice" => draws(4),
                "Syphon Flesh" => {
                    tok("Zombie", 1, 2, 2);
                }
                _ => assert_eq!(life, (44, 40)),
            }
            if spell == "Consuming Vapors" {
                assert_eq!(a.exile.len(), 1)
            }
        }
        "Corpse Lunge" => {
            gone(corpse, Exile);
            assert_eq!(dmg(foe), 2)
        }
        "Corrupt" => {
            let n = g
                .battlefield
                .iter()
                .filter(|&&id| g.obj(id).card.name == "Swamp")
                .count() as i32;
            assert_eq!(life, (40 + n, 40 - n))
        }
        "Covetous Urge" | "Psychic Intrusion" | "Shadow of the Enemy" => {
            cast_exiled(g.clone(), dead, A)
        }
        "Crypt Incursion" => {
            gone(dead, Exile);
            assert_eq!(a.life, 43)
        }
        "Curfew" => {
            assert_eq!((h, b.hand.len()), (1, 3));
            gone(bear, Hand);
            assert_eq!(
                [foe, fly, metal]
                    .iter()
                    .filter(|&&id| g.obj(id).moved_to.is_some())
                    .count(),
                1
            )
        }
        "Cut Your Losses" => mill(12),
        "Cut a Deal" => {
            draws(1);
            gone(their_top[0], Hand)
        }
        "Death Begets Life" | "Decree of Pain" => {
            wipe();
            draws(5)
        }
        "Death Spark" | "Psychic Purge" | "Typhoon" => burn(1),
        "Defiling Tears" => {
            pump(1, -1);
            assert!(g
                .characteristics(bear)
                .colors
                .contains(&mtg_engine::mana::Color::B))
        }
        "Devour in Shadow"
        | "Feed the Swarm"
        | "Vendetta"
        | "Sever Soul"
        | "Vraska's Stoneglare" => {
            gone(foe, Graveyard);
            assert_eq!(
                a.life,
                if matches!(spell, "Sever Soul" | "Vraska's Stoneglare") {
                    44
                } else {
                    36
                }
            )
        }
        "Dihada's Ploy" => {
            assert_eq!(
                (a.life, h, a.library.len(), a.graveyard.len()),
                (41, 1, 23, 4)
            )
        }
        "Dirge of Dread" => {
            for id in [bear, rock, foe, fly, metal] {
                assert!(kw(id, Fear))
            }
        }
        "Distorted Curiosity" | "Secrets of the Golden City" => {
            draws(if spell == "Secrets of the Golden City" {
                3
            } else {
                2
            })
        }
        "Distortion Strike" | "Enter the Enigma" | "Slip Through Space" | "Taigam's Strike" => {
            assert!(!g.can_block(foe, bear));
            assert!(g.can_block(foe, rock));
            match spell {
                "Distortion Strike" => pump(1, 0),
                "Taigam's Strike" => pump(2, 0),
                _ => draws(1),
            }
        }
        "Divide by Zero" | "Recalibrate" | "Resounding Wave" | "Roadside Blowout" | "Whoosh!" => {
            gone(foe, Hand);
            if matches!(spell, "Roadside Blowout" | "Whoosh!") {
                draws(1)
            }
        }
        "Efflorescence" | "Study the Classics" => {
            assert_eq!(plus(bear), 2);
            pump(2, 2);
            if spell == "Study the Classics" {
                assert_eq!(a.life, 42)
            }
        }
        "Elemental Spectacle" => {
            tok("Elemental", 1, 5, 5);
            assert_eq!(a.life, 43)
        }
        "Enter the Infinite" => assert_eq!((a.library.len(), h), (1, 24)),
        "Entrapment Maneuver" => {
            gone(foe, Graveyard);
            tok("Soldier", 4, 1, 1);
        }
        "Eternal Flame" => assert_eq!(life, (38, 37)),
        "Faerie Slumber Party" => {
            for id in [bear, rock, foe, fly, metal] {
                gone(id, Hand)
            }
            assert!(tok("Faerie", 2, 1, 1).into_iter().all(|id| kw(id, Flying)))
        }
        "Fanged Flames" | "Khaaaaaaaaaaaannn!" => gone(foe, Exile),
        "Farsight Ritual" => {
            assert_eq!((h, a.library.len()), (2, 23));
            assert_eq!(a.library.last(), Some(&our_top[4]))
        }
        "Fatal Frenzy" => {
            pump(2, 0);
            assert!(kw(bear, Trample));
            next_main(&mut g);
            moved(&g, bear, Graveyard);
        }
        "Feral Encounter" => {
            gone(our_top[1], Exile);
            assert_eq!(a.library.last(), Some(&our_top[5]))
        }
        "Fevered Suspicion" => {
            gone(their_top[0], Exile);
            let ex = g.obj(their_top[1]).moved_to.unwrap();
            let stack = g.obj(ex).moved_to.unwrap();
            let drake = moved(&g, stack, Battlefield);
            assert_eq!(g.obj(drake).controller, A);
            assert_eq!(a.exile.len(), 1)
        }
        "Fiery Encore" => {
            assert_eq!(dmg(foe), 1);
            draws(1)
        }
        "Flay Essence" => {
            gone(foe, Exile);
            assert_eq!(a.life, 42)
        }
        "Fleeting Flight" => {
            assert_eq!(plus(bear), 1);
            assert!(kw(bear, Flying))
        }
        "Foray of Orcs" | "Surrounded by Orcs" => {
            let n = if spell == "Foray of Orcs" { 2 } else { 3 };
            let army = tok("Army", 1, n, n)[0];
            assert_eq!(plus(army), n);
            assert!(g.characteristics(army).types.has_subtype("Orc"));
            if spell == "Foray of Orcs" {
                assert_eq!(dmg(foe), 2)
            } else {
                mill(3)
            }
        }
        "Ghostfire" | "Resounding Thunder" => burn(3),
        "Ghostfire Slice" | "Rekindled Flame" => burn(4),
        "Give No Ground" => pump(2, 6),
        "Grave Birthing" => {
            gone(dead, Exile);
            tok("Scion", 1, 1, 1);
            draws(1)
        }
        "Grave Consequences" => {
            draws(1);
            assert_eq!(
                life,
                (
                    40 - (a.graveyard.len() - 1) as i32,
                    40 - b.graveyard.len() as i32
                )
            );
            assert!(!a.exile.is_empty())
        }
        "Hapatra's Mark" => {
            assert!(kw(bear, Hexproof));
            pump(0, 0);
            assert_eq!(counters(bear, CounterKind::M1M1), 0)
        }
        "Harmony of Nature" | "Marshaling the Troops" => {
            assert!(tap(bear) && tap(rock));
            assert_eq!(a.life, 48)
        }
        "Hazoret's Undying Fury" => {
            assert_eq!((a.exile.len(), a.library.len(), a.life), (3, 21, 38));
            assert_eq!(
                a.graveyard
                    .iter()
                    .filter(|&&id| g.obj(id).card.name == "Shock")
                    .count(),
                2
            );
        }
        "Head Games" => {
            assert_eq!(b.hand.len(), 2);
            assert!(b.hand.iter().any(|&id| g.obj(id).card.name == "Shock"))
        }
        "Heal the Scars" => assert_eq!(a.life, 42),
        "Heartless Conscription" => {
            for id in [bear, rock, foe, fly, metal] {
                gone(id, Exile)
            }
            assert_eq!(a.exile.len(), 3)
        }
        "Heed the Mists" => {
            gone(our_top[0], Graveyard);
            assert_eq!((a.library.len(), h), (22, 3))
        }
        "Heroic Charge" => {
            pump(2, 1);
            assert_eq!(stats(rock), (3, 2));
            assert!(kw(bear, Trample) && kw(rock, Trample))
        }

        "Channel" => {
            let action=g.legal_actions(A).into_iter().find(|a| {
                matches!(a,Action::ActivateMana{source,..} if !g.battlefield.contains(source))
            }).expect("channel mana");
            submit(&mut g, action);
            assert_eq!(g.player(A).life, 39);
            assert_eq!(g.player(A).pool.count(5), 1)
        }
        "Ignite Memories" => assert_eq!(life, (37, 40)),
        "Ill-Timed Explosion" => {
            assert_eq!((a.graveyard.len(), h, dmg(foe)), (7, 0, 3));
            for id in [rock, bear, fly, metal] {
                gone(id, Graveyard)
            }
        }
        "Inside Information" | "Outrageous Robbery" | "Petty Larceny" => {
            impulse(&their_top, 2);
            assert_eq!(b.library.len(), 23);
            if spell == "Petty Larceny" {
                tokens(&g, "Treasure", 1, None);
            }
            cast_exiled(g.clone(), their_top[1], A);
        }
        "Interpret the Signs" => draws(3),
        "Ivory Charm" => assert!(tap(foe) && !tap(fly)),
        "Join the Collective" => {
            wipe();
            tok("Borg", 3, 1, 1);
        }
        "Joint Exploration" => {
            assert_eq!((a.library.len(), h), (24, 0));
            gone(g.obj(our_top[0]).moved_to.unwrap(), Battlefield)
        }
        "Kitsune's Technique" => mill(13),
        "Last Rites" => {
            gone(helper.unwrap(), Graveyard);
            assert_eq!(h, 0)
        }
        "Liliana's Indignation" => {
            for &id in &our_top[..4] {
                gone(id, Graveyard)
            }
            burn(4)
        }
        "Lithomantic Barrage" => gone(fly, Graveyard),
        "Lumaret's Favor" => pump(2, 4),
        "Malicious Eclipse" => {
            for id in [rock, bear] {
                gone(id, Graveyard)
            }
            for id in [fly, metal] {
                gone(id, Exile)
            }
            assert_eq!(stats(foe), (2, 2))
        }
        "Mind Bomb" => {
            assert_eq!(a.life, 37);
            assert_eq!(b.life, 39 - b.hand.len() as i32)
        }
        "Mind's Desire" => assert_eq!((a.exile.len(), a.library.len()), (1, 24)),
        "Mists of Lórien" => {
            gone(rock, Hand);
            gone(metal, Hand);
            assert!(g.battlefield.contains(&foe))
        }
        "Mjölnir's Might" => {
            burn(4);
            impulse(&our_top, 1)
        }
        "Momentous Fall" | "Morbid Curiosity" | "Reckoner's Bargain" | "Worthy Cause" => {
            gone(bear, Graveyard);
            if spell != "Worthy Cause" {
                draws(2)
            }
            if spell != "Morbid Curiosity" {
                assert_eq!(a.life, 42)
            }
        }
        "Monomania" | "Resounding Scream" => assert_eq!((b.graveyard.len(), b.hand.len()), (2, 1)),
        "Monstrous Emergence" | "Nahiri's Sacrifice" => {
            assert_eq!(dmg(foe), 2);
            if spell == "Nahiri's Sacrifice" {
                gone(bear, Graveyard)
            }
        }
        "Morbid Bloom" => {
            gone(dead, Exile);
            tok("Saproling", 2, 1, 1);
        }
        "Nahiri's Warcrafting" => {
            gone(foe, Graveyard);
            impulse(&our_top, 1)
        }
        "Neoform" => {
            gone(bear, Graveyard);
            let new = our_top
                .iter()
                .find_map(|&id| {
                    g.obj(id)
                        .moved_to
                        .filter(|&new| g.obj(new).zone == Battlefield)
                })
                .unwrap();
            assert_eq!(g.obj(new).card.name, "Wind Drake");
            assert_eq!((plus(new), stats(new)), (1, (3, 3)))
        }
        "Occult Epiphany" => {
            assert_eq!((h, a.library.len(), a.graveyard.len()), (0, 23, 5));
            assert!(tok("Spirit", 2, 1, 1).into_iter().all(|id| kw(id, Flying)))
        }
        "Over the Top" => {
            for &id in &our_top[..2] {
                gone(id, Battlefield)
            }
            for &id in &their_top[..2] {
                gone(id, Battlefield)
            }
            gone(their_top[2], Graveyard)
        }
        "Pack Attack" => {
            pump(1, 0);
            assert_eq!(stats(rock), (1, 1));
            draws(1)
        }
        "Parting Thoughts" => {
            gone(foe, Graveyard);
            draws(2);
            assert_eq!(a.life, 38)
        }
        "Peer into the Abyss" => assert_eq!((b.hand.len(), b.library.len(), b.life), (15, 12, 20)),
        "Praetor's Grasp" => assert_eq!((b.library.len(), b.exile.len()), (24, 1)),
        "Price of Progress" | "Reality Hemorrhage" | "Wing Storm" => burn(2),
        "Prismatic Lace" => {
            let colors = g.characteristics(bear).colors.clone();
            assert!(
                colors.contains(&mtg_engine::mana::Color::W)
                    && !colors.contains(&mtg_engine::mana::Color::G)
            );
            next_main(&mut g);
            assert_eq!(g.characteristics(bear).colors, colors)
        }
        "Psychic Theft" => {
            let ex = moved(&g, helper.unwrap(), Exile);
            next_main(&mut g);
            moved(&g, ex, Hand);
        }
        "Pulse of the Dross" | "Pulse of the Grid" => {
            assert!(a
                .hand
                .iter()
                .any(|&id| g.obj(id).card.name == g.obj(card).card.name));
            if spell == "Pulse of the Dross" {
                assert_eq!((b.hand.len(), b.graveyard.len()), (1, 2))
            } else {
                assert_eq!((h, a.library.len()), (2, 23))
            }
        }
        "Pyrrhic Blast" => {
            gone(bear, Graveyard);
            burn(2);
            draws(1)
        }
        "Reckless Handling" => {
            assert_eq!(a.library.len(), 24);
            assert!(a
                .graveyard
                .iter()
                .any(|&id| g.obj(id).card.name == "Memnite"));
            burn(2)
        }
        "Recuperate" => assert_eq!(a.life, 46),
        "Release to Memory" => {
            gone(dead, Exile);
            tok("Spirit", 1, 1, 1);
        }
        "Renounce" | "Reprocess" => {
            assert_eq!(a.graveyard.len(), 5);
            if spell == "Renounce" {
                assert_eq!(a.life, 44)
            } else {
                draws(2)
            }
        }
        "Repay in Kind" => assert_eq!(life, (19, 19)),
        "Resounding Roar" | "Unconventional Tactics" => {
            pump(3, 3);
            assert_eq!(kw(bear, Flying), spell == "Unconventional Tactics")
        }
        "Reviving Vapors" => {
            gone(our_top[0], Graveyard);
            gone(our_top[1], Hand);
            gone(our_top[2], Graveyard);
            assert_eq!(a.life, 43)
        }
        "Risky Research" => {
            draws(2);
            assert_eq!(a.life, 38)
        }
        "Rite of Consumption" => {
            gone(bear, Graveyard);
            assert_eq!(life, (42, 38))
        }
        "Rites of Initiation" | "Sacred Rites" => {
            assert_eq!((h, a.graveyard.len()), (0, 5));
            let (p, t) = if spell == "Rites of Initiation" {
                (2, 0)
            } else {
                (0, 2)
            };
            pump(p, t);
            assert_eq!(stats(rock), (1 + p, 1 + t))
        }
        "Rites of Spring" => {
            assert_eq!((h, a.graveyard.len(), a.library.len()), (2, 5, 23));
            assert!(a
                .hand
                .iter()
                .all(|&id| matches!(g.obj(id).card.name.as_str(), "Forest" | "Plains")))
        }
        "Riverwheel Sweep" => {
            assert!(tap(foe));
            assert_eq!(counters(foe, CounterKind::parse("Stun")), 3);
            impulse(&our_top, 2)
        }
        "Run Wild" => assert!(kw(bear, Trample)),
        "Rupture" => {
            gone(bear, Graveyard);
            assert_eq!((life, dmg(foe), dmg(fly)), ((38, 38), 2, 0));
            gone(metal, Graveyard);
            gone(rock, Graveyard)
        }
        "Search Warrant" => assert_eq!(a.life, 42),
        "Searing Rays" => assert_eq!(life, (39, 39)),
        "Settle the Wreckage" => {
            gone(foe, Exile);
            assert!(g.battlefield.contains(&fly));
            assert_eq!(b.library.len(), 23);
            assert!(g.battlefield.iter().any(|&id| g.obj(id).controller == B
                && tap(id)
                && matches!(g.obj(id).card.name.as_str(), "Forest" | "Plains")))
        }
        "Shackles of Treachery" | "Turn Against" => {
            assert!(g.obj(foe).controller == A && !tap(foe) && kw(foe, Haste));
            next_main(&mut g);
            assert_eq!(g.obj(foe).controller, B);
            assert!(!g.card_view(foe).keywords.contains(&Haste))
        }
        "Sheltering Word" => {
            assert_eq!(a.life, 42);
            assert!(kw(bear, Hexproof) && !kw(rock, Hexproof))
        }
        "Siphon Insight" => {
            assert_eq!((b.library.len(), b.exile.len()), (24, 1));
            assert!(their_top[..2]
                .iter()
                .any(|&id| g.obj(id).moved_to == Some(b.exile[0])))
        }
        "Skull Raid" | "Tormented Thoughts" => {
            assert!(b.hand.is_empty());
            assert_eq!(b.graveyard.len(), 3);
            if spell == "Tormented Thoughts" {
                gone(bear, Graveyard)
            }
        }
        "Slip Out the Back" => {
            assert!(g.is_phased_out(bear));
            assert_eq!(plus(bear), 1)
        }
        "Soulblast" => {
            gone(bear, Graveyard);
            gone(rock, Graveyard);
            burn(3)
        }
        "Splicer's Skill" => {
            tok("Golem", 1, 3, 3);
        }
        "Stir the Sands" => {
            tok("Zombie", 3, 2, 2);
        }
        "Stomping Slabs" => {
            burn(7);
            assert_eq!(a.library.last(), Some(&our_top[7]))
        }
        "Strength of the Coalition" => {
            pump(3, 3);
            assert_eq!((plus(bear), plus(rock), plus(foe)), (1, 1, 0))
        }
        "Strongarm Tactics" => {
            assert_eq!(life, (36, 36));
            assert_eq!(b.hand.len(), 1)
        }
        "Stronghold Discipline" => assert_eq!(life, (38, 37)),
        "Subdue" => pump(0, 2),
        "Temporal Intervention" => gone(helper.unwrap(), Graveyard),
        "Thirst for Identity" | "Thirst for Knowledge" | "Thirst for Meaning" => {
            assert_eq!(a.library.len(), 22);
            if h == 2 {
                assert_eq!(spell, "Thirst for Identity");
                gone(g.obj(our_top[1]).moved_to.unwrap(), Graveyard)
            } else {
                assert_eq!((h, a.graveyard.len()), (1, 5))
            }
        }
        "Touch of Moonglove" => {
            pump(1, 0);
            assert!(kw(bear, Deathtouch))
        }
        "Tragic Lesson" => {
            assert_eq!(a.library.len(), 23);
            assert_eq!(h, 3);
            assert_eq!(g.battlefield.len(), 13)
        }
        "Traitor's Roar" => {
            assert!(tap(foe));
            burn(4)
        }
        "Transgress the Mind" => gone(helper.unwrap(), Exile),
        "Undying Flames" => {
            impulse(&our_top, 2);
            burn(3)
        }
        "Unfathomable Truths" => {
            draws(3);
            tok("Spawn", 1, 0, 1);
        }
        "Vengeful Regrowth" => {
            let land = moved(&g, helper.unwrap(), Battlefield);
            assert!(tap(land));
            assert!(kw(tok("Plant", 1, 4, 2)[0], Reach))
        }
        "Waterbending Lesson" => {
            assert_eq!(a.library.len(), 22);
            assert_eq!(h, 3)
        }
        "Witness the End" => {
            assert_eq!((b.hand.len(), b.exile.len()), (0, 2));
            burn(2)
        }
        _ => panic!("missing spell check {spell}"),
    }
}
