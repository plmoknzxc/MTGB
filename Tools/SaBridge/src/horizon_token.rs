//! Supplemental token branches on cards whose primary tests use a different ability.
//! Start with no tokens. All tokens are made by game actions, including the enablers.
use super::*;
use mtg_engine::{
    card::{
        CardType,
        Keyword::{self, *},
    },
    decision::{Choices, Opt},
    mana::Color::{self, G, R, U, W},
    scenario,
    Target::{self, Object, Player},
};
use serde_json::json;

fn submit(g: &mut Game, a: Action) {
    let p = g.pending().player().unwrap();
    g.submit(p, a.clone())
        .unwrap_or_else(|e| panic!("{p:?} {a:?}: {e:?}"));
}
fn ready(g: &Game) -> bool {
    matches!(g.pending(), Decision::Priority { .. })
        && g.stack.is_empty()
        && g.cast_window().is_none()
}
fn advance(g: &mut Game, mode: usize, done: impl Fn(&Game) -> bool) {
    for _ in 0..180 {
        if done(g) {
            return;
        }
        let a = match g.pending() {
            Decision::PickOptions {
                purpose: Purpose::TriggerMode,
                options,
                ..
            } => {
                let i = options
                    .iter()
                    .position(|o| matches!(o, Opt::Mode(j) if *j==mode))
                    .unwrap();
                Action::PickOptions { picks: vec![i] }
            }
            Decision::PickCards {
                mut options, max, ..
            } => {
                options
                    .sort_by_key(|&i| !matches!(g.obj(i).card.name.as_str(), "Memnite" | "Desert"));
                options.truncate(max);
                Action::PickCards { cards: options }
            }
            Decision::PickTargets { options, max, .. } if max > 0 && !options.is_empty() => {
                Action::PickTargets {
                    targets: vec![options[0]],
                }
            }
            _ => scenario::default_answer(g).unwrap().1,
        };
        submit(g, a);
    }
    panic!("unexpected pending decision {:?}", g.pending())
}
fn field(g: &Game, n: &str) -> ObjectId {
    *g.battlefield
        .iter()
        .find(|&&i| g.obj(i).card.name == n)
        .unwrap_or_else(|| panic!("missing {n}"))
}
fn run(g: &mut Game, a: Action) {
    submit(g, a);
    advance(g, 1, ready);
}
fn cast(g: &mut Game, n: &str, targets: Vec<Target>) {
    let p = g.pending().player().unwrap();
    let id = *g
        .player(p)
        .hand
        .iter()
        .find(|&&i| g.obj(i).card.name == n)
        .unwrap();
    run(g, Action::cast(id, targets))
}
fn attack(g: &mut Game, id: ObjectId) {
    advance(g, 1, |g| {
        matches!(g.pending(), Decision::DeclareAttackers { .. })
    });
    run(
        g,
        Action::DeclareAttackers {
            attackers: vec![(id, Player(B))],
        },
    );
}
fn phase(g: &mut Game, p: PlayerId, s: Step) {
    advance(g, 1, |g| g.active == p && g.step == s && ready(g))
}

#[track_caller]
fn tokens(
    g: &Game,
    p: PlayerId,
    count: usize,
    types: &str,
    stats: Option<(i32, i32)>,
    colors: &[Color],
    keys: &[Keyword],
    tapped: bool,
) {
    let kind = types.split_whitespace().next().unwrap();

    let ids: Vec<_> = g
        .battlefield
        .iter()
        .copied()
        .filter(|&i| {
            g.obj(i).token
                && g.obj(i).controller == p
                && g.characteristics(i).types.has_subtype(kind)
        })
        .collect();
    assert_eq!(ids.len(), count, "{p:?} {types}");
    for id in ids {
        let c = g.characteristics(id);
        let v = g.card_view(id);
        assert_eq!(g.obj(id).owner, p);
        assert_eq!(g.obj(id).tapped, tapped);
        assert_eq!(c.is(CardType::Creature), stats.is_some());
        assert_eq!(
            c.is(CardType::Artifact),
            stats.is_none() || matches!(types, "Phyrexian Golem" | "Construct")
        );
        for ty in types.split_whitespace() {
            assert!(c.types.has_subtype(ty), "{ty:?} {c:?}")
        }
        assert_eq!(
            c.types
                .has_supertype(mtg_engine::card::Supertype::Legendary),
            types == "Octopus"
        );
        if types == "Octopus" {
            assert_eq!(g.obj(id).card.name, "Scion of the Deep");
        }
        assert_eq!(c.colors.len(), colors.len());
        for k in colors {
            assert!(c.colors.contains(k));
        }
        for k in keys {
            assert!(v.keywords.contains(k), "{k:?} {:?}", v.keywords);
        }
        if let Some((power, toughness)) = stats {
            assert_eq!((v.power, v.toughness), (Some(power), Some(toughness)));
        }
    }
}
pub(super) fn check(db: &mut mtg_engine::CardDb, n: &str) {
    let mut ours = ["Plains", "Swamp", "Island", "Mountain", "Forest"].repeat(3);
    let mut grave = vec![];
    let mut hand = vec![n];
    let mut opp = vec![];
    let mut their_hand = vec!["Swamp", "Island"];
    match n {
        // Two separate Food creation events exercise the once-per-turn restriction.
        "Baron Bertram Graywater" => {
            hand.extend(["Greta, Sweettooth Scourge", "Greta, Sweettooth Scourge"])
        }
        "Faramir, Steward of Gondor" => hand.push("Doctor Doom"),
        "Siege-Gang Lieutenant" => ours.push("Doctor Doom"),
        "The Raven Man" => {
            opp.push("Runeclaw Bear");
            ours.push("Memnite");
        }
        "Zahur, Glory's Past" => {
            hand.extend(["Shock"; 3]);
            hand.push("Murder");
            ours.push("Runeclaw Bear");
        }
        "Death Tyrant" => {
            ours.push("Runeclaw Bear");
            hand.push("Murder");
        }
        "Goro-Goro and Satoru" => hand.push("Raging Goblin"),
        "Gyome, Master Chef" | "Samwise Gamgee" | "Spirit Bonds" => hand.push("Runeclaw Bear"),
        "Heartless Pillage" => ours.push("Runeclaw Bear"),
        "Heidegger, Shinra Executive" => opp.extend(["Rumbling Baloth", "Runeclaw Bear"]),
        "Hour of Promise" => ours.extend(["Desert"; 3]),
        "Yuma, Proud Protector" => ours.push("Desert"),
        "Cataclysmic Prospecting" => {
            ours = vec!["Desert", "Desert", "Mountain", "Mountain"];
        }
        "Illuminate History" | "Kiora, the Rising Tide" => grave = vec!["Island"; 7],
        "Ishkanah, Grafwidow" | "Convert to Slime" => grave = vec!["Memnite", "Forest", "Shock"],
        "Izoni, Thousand-Eyed" => grave = vec!["Memnite", "Forest", "Runeclaw Bear"],
        "Queen Marchesa" => {
            their_hand.push("Queen Marchesa");
            opp.extend(["Mountain", "Plains", "Swamp", "Swamp"]);
        }
        "Scion of Opulence" | "Skyclave Apparition" => hand.push("Murder"),
        "Sonic the Hedgehog" => hand.push("Shock"),
        "Swarm Shambler" => {
            their_hand.push("Shock");
            opp.push("Mountain");
        }
        "Sylvan Scavenging" => ours.push("Rumbling Baloth"),
        "Teval's Judgment" => {
            hand.push("Raise Dead");
            grave.push("Runeclaw Bear");
        }
        // The Vehicle itself is the first noncreature spell.
        "The Fantasticar" => hand.extend(["Shock"; 3]),
        "Urza, Powerstone Prodigy" => hand.push("Memnite"),
        "Warren Weirding" => opp.push("Raging Goblin"),
        "Warping Wail" => ours.push("Wastes"),
        "Cindercone Smite" => {
            their_hand.push(n);
            opp.push("Mountain");
            ours.push("Rumbling Baloth");
        }
        _ => {}
    }
    if matches!(n, "Skyclave Apparition" | "Convert to Slime") {
        opp.push("Rumbling Baloth");
    }
    if matches!(
        n,
        "The Locust God"
            | "The Raven Man"
            | "Urza, Powerstone Prodigy"
            | "Kain, Traitorous Dragoon"
            | "Kiora, the Rising Tide"
    ) {
        ours.push(n);
        hand.remove(0);
    }
    let library = ["Forest", "Wind Drake", "Mountain", "Plains"].repeat(4);
    let data = json!({
        "name": n,
        "players": [
            {"hand": hand, "battlefield": ours, "graveyard": grave, "library": library},
            {"hand": their_hand, "battlefield": opp, "library": library}
        ],
        "start": {"turn": 3, "active": 0, "phase": "main1"}
    });
    let mut g = scenario::build(db, &serde_json::from_value(data).unwrap()).unwrap();
    assert!(!g.battlefield.iter().any(|&i| g.obj(i).token));
    match n {
        "Blast from the Past"
        | "Triceraton Commander"
        | "Evil Boros Charm"
        | "Vitality Charm"
        | "Warping Wail"
        | "Convert to Slime"
        | "Cataclysmic Prospecting" => {
            let card = g.player(A).hand[0];
            let mut choices = Choices::default();
            match n {
                "Blast from the Past" => {
                    choices.kicked = true;
                    choices.targets = vec![vec![Player(B)]];
                }
                "Triceraton Commander" | "Cataclysmic Prospecting" => choices.x = 2,
                "Convert to Slime" => {
                    choices.targets =
                        vec![vec![], vec![Object(field(&g, "Rumbling Baloth"))], vec![]]
                }
                "Vitality Charm" => choices.modes = vec![0],
                _ => choices.modes = vec![2],
            }
            run(&mut g, Action::Cast { card, choices });
        }
        "Heartless Pillage" => {
            let id = field(&g, "Runeclaw Bear");
            attack(&mut g, id);
            phase(&mut g, A, Step::Main2);
            cast(&mut g, n, vec![Player(B)]);
        }
        "Cindercone Smite" => {
            phase(&mut g, B, Step::Main1);
            let id = field(&g, "Rumbling Baloth");
            cast(&mut g, n, vec![Object(id)]);
        }
        "Warren Weirding" => cast(&mut g, n, vec![Player(B)]),
        "The Locust God" | "The Raven Man" | "Urza, Powerstone Prodigy" | "The Balrog of Moria" => {
            let id = if n == "The Balrog of Moria" {
                g.player(A).hand[0]
            } else {
                field(&g, n)
            };
            let a = g
                .legal_actions_of_card(A, id)
                .into_iter()
                .find(|a| matches!(a, Action::Activate { .. }))
                .unwrap();
            run(&mut g, a);
            if n == "The Raven Man" {
                phase(&mut g, A, Step::End);
            }
        }
        "Kain, Traitorous Dragoon" | "Kiora, the Rising Tide" => {
            let id = field(&g, n);
            attack(&mut g, id);
            phase(&mut g, A, Step::Main2);
        }
        _ => {
            cast(&mut g, n, vec![]);
            match n {
                "Baron Bertram Graywater" => {
                    cast(&mut g, "Greta, Sweettooth Scourge", vec![]);
                    cast(&mut g, "Greta, Sweettooth Scourge", vec![]);
                }
                "Death Tyrant" => {
                    let id = field(&g, "Runeclaw Bear");
                    attack(&mut g, id);
                    cast(&mut g, "Murder", vec![Object(id)]);
                }
                "Goro-Goro and Satoru" => {
                    cast(&mut g, "Raging Goblin", vec![]);
                    let id = field(&g, "Raging Goblin");
                    attack(&mut g, id);
                    phase(&mut g, A, Step::Main2);
                }
                "Samwise Gamgee" | "Spirit Bonds" => cast(&mut g, "Runeclaw Bear", vec![]),
                "Gyome, Master Chef" => {
                    cast(&mut g, "Runeclaw Bear", vec![]);
                    phase(&mut g, A, Step::End);
                }
                "Faramir, Steward of Gondor" => {
                    cast(&mut g, "Doctor Doom", vec![]);
                    assert_eq!(g.monarch(), Some(A));
                    phase(&mut g, A, Step::End);
                }
                "Siege-Gang Lieutenant" => {
                    let id = field(&g, "Doctor Doom");
                    g.seat.commanders.push((A, id));
                    phase(&mut g, A, Step::BeginCombat);
                }
                "Zahur, Glory's Past" => {
                    assert_eq!(g.speed(A), 1);
                    for speed in 2..=4 {
                        cast(&mut g, "Shock", vec![Player(B)]);
                        assert_eq!(g.speed(A), speed);
                        if speed < 4 {
                            phase(&mut g, B, Step::Main1);
                            phase(&mut g, A, Step::Main1);
                        }
                    }
                    let id = field(&g, "Runeclaw Bear");
                    cast(&mut g, "Murder", vec![Object(id)]);
                }
                "Heidegger, Shinra Executive" | "Sylvan Scavenging" => phase(&mut g, A, Step::End),
                "Queen Marchesa" => {
                    phase(&mut g, B, Step::Main1);
                    cast(&mut g, n, vec![]);
                    assert_eq!(g.monarch(), Some(B));
                    phase(&mut g, A, Step::Main1);
                }
                "Scion of Opulence" | "Skyclave Apparition" => {
                    let id = field(&g, n);
                    cast(&mut g, "Murder", vec![Object(id)]);
                }
                "Sonic the Hedgehog" | "Swarm Shambler" => {
                    if n == "Swarm Shambler" {
                        phase(&mut g, B, Step::Main1);
                    }
                    let id = field(&g, n);
                    cast(&mut g, "Shock", vec![Object(id)]);
                }
                // Exercise both token modes from the same pre-trigger state.
                "Teval's Judgment" => {
                    let id = g.player(A).graveyard[0];
                    let mut other = g.clone();
                    let card = other.player(A).hand[0];
                    submit(&mut other, Action::cast(card, vec![Object(id)]));
                    advance(&mut other, 2, ready);
                    tokens(
                        &other,
                        A,
                        1,
                        "Zombie Druid",
                        Some((2, 2)),
                        &[Color::B],
                        &[],
                        false,
                    );
                    cast(&mut g, "Raise Dead", vec![Object(id)]);
                }
                "The Fantasticar" => {
                    for i in 1..=3 {
                        cast(&mut g, "Shock", vec![Player(B)]);
                        if i < 3 {
                            assert!(!g.battlefield.iter().any(|&i| g.obj(i).token));
                        }
                    }
                    assert!(g
                        .player(A)
                        .graveyard
                        .iter()
                        .any(|&id| g.obj(id).card.name == n));
                }
                _ => {}
            }
        }
    }

    macro_rules! creature {
        ($count:expr,$ty:expr,$pt:expr,$colors:expr,$kw:expr) => {
            tokens(&g, A, $count, $ty, Some($pt), $colors, $kw, false)
        };
    }
    macro_rules! artifact {
        ($count:expr,$ty:expr,$t:expr) => {
            tokens(&g, A, $count, $ty, None, &[], &[], $t)
        };
    }
    match n {
        "Baron Bertram Graywater" => {
            assert_eq!(g.battlefield.iter().filter(|&&i| g.obj(i).token).count(), 3);
            artifact!(2, "Food", false);
            creature!(1, "Vampire Rogue", (1, 1), &[Color::B], &[Lifelink]);
        }
        "Siege-Gang Lieutenant" => {
            creature!(2, "Goblin", (1, 1), &[R], &[Haste]);
            phase(&mut g, B, Step::Main1);
            creature!(2, "Goblin", (1, 1), &[R], &[]);
            for &id in &g.battlefield {
                if g.obj(id).token {
                    assert!(!g.card_view(id).keywords.contains(&Haste));
                }
            }
        }
        "Zahur, Glory's Past" => tokens(&g, A, 1, "Zombie", Some((2, 2)), &[Color::B], &[], true),
        "Benthicore" => creature!(2, "Merfolk Wizard", (1, 1), &[U], &[]),
        "Blast from the Past" => creature!(1, "Goblin", (1, 1), &[R], &[]),
        "Cataclysmic Prospecting" | "Kain, Traitorous Dragoon" => artifact!(2, "Treasure", true),
        "Cindercone Smite" => tokens(&g, B, 1, "Treasure", None, &[], &[], false),
        "Convert to Slime" => creature!(1, "Ooze", (4, 4), &[G], &[]),
        "Death Tyrant" => creature!(1, "Zombie", (2, 2), &[Color::B], &[]),
        "Drey Keeper" => creature!(2, "Squirrel", (1, 1), &[G], &[]),
        "Evil Boros Charm" => creature!(1, "Spirit", (1, 1), &[], &[Lifelink, Haste]),
        "Faramir, Steward of Gondor" => creature!(2, "Human Soldier", (1, 1), &[W], &[]),
        "Gluttonous Troll"
        | "Greta, Sweettooth Scourge"
        | "Spot, Felis catus"
        | "Samwise Gamgee" => artifact!(1, "Food", false),
        "Goro-Goro and Satoru" => creature!(1, "Dragon Spirit", (5, 5), &[R], &[Flying]),
        "Gyome, Master Chef" => artifact!(2, "Food", false),
        "Hearthcage Giant" => creature!(2, "Elemental Shaman", (3, 1), &[R], &[]),
        "Heartless Pillage" | "Scion of Opulence" | "Teval's Judgment" => {
            artifact!(1, "Treasure", false)
        }
        "Heidegger, Shinra Executive" => creature!(1, "Soldier", (1, 1), &[W], &[]),
        "Hopeful Vigil" => creature!(1, "Knight", (2, 2), &[W], &[Vigilance]),
        "Hour of Promise" => creature!(2, "Zombie", (2, 2), &[Color::B], &[]),
        "Illuminate History" => creature!(1, "Spirit", (3, 2), &[R, W], &[]),
        "Ishkanah, Grafwidow" => creature!(3, "Spider", (1, 2), &[G], &[Reach]),
        "Izoni, Thousand-Eyed" => creature!(2, "Insect", (1, 1), &[Color::B, G], &[]),
        "Sonic the Hedgehog" => artifact!(1, "Treasure", true),
        "Junkyard Genius" | "Urza, Powerstone Prodigy" => artifact!(1, "Powerstone", true),
        "Kiora, the Rising Tide" => creature!(1, "Octopus", (8, 8), &[U], &[]),
        "Queen Marchesa" => creature!(1, "Assassin", (1, 1), &[Color::B], &[Deathtouch, Haste]),
        "Saradoc, Master of Buckland" => creature!(1, "Halfling", (1, 1), &[W], &[]),
        "Skyclave Apparition" => tokens(&g, B, 1, "Illusion", Some((4, 4)), &[U], &[], false),
        "Spirit Bonds" => creature!(1, "Spirit", (1, 1), &[W], &[Flying]),
        "Swarm Shambler" | "Vitality Charm" => creature!(1, "Insect", (1, 1), &[G], &[]),
        "Sylvan Scavenging" => creature!(1, "Raccoon", (3, 3), &[G], &[]),
        "The Balrog of Moria" => artifact!(2, "Treasure", false),
        "The Fantasticar" => creature!(4, "Construct", (4, 4), &[], &[Flying, Haste]),
        "The Locust God" => creature!(1, "Insect", (1, 1), &[U, R], &[Flying, Haste]),
        "The Raven Man" => {
            creature!(1, "Bird", (1, 1), &[Color::B], &[Flying]);
            let id = *g.battlefield.iter().find(|&&i| g.obj(i).token).unwrap();
            // Exercise the Bird’s static blocking restriction and a legal control block.
            let bear = field(&g, "Runeclaw Bear");
            phase(&mut g, B, Step::Main1);
            advance(&mut g, 1, |g| {
                matches!(g.pending(), Decision::DeclareAttackers { .. })
            });
            run(
                &mut g,
                Action::DeclareAttackers {
                    attackers: vec![(bear, Player(A))],
                },
            );
            advance(&mut g, 1, |g| {
                matches!(g.pending(), Decision::DeclareBlockers { .. })
            });
            assert!(g.cant_block(id));
            assert!(g
                .clone()
                .submit(
                    A,
                    Action::DeclareBlockers {
                        blocks: vec![(id, bear)]
                    }
                )
                .is_err());
            let bot = field(&g, "Memnite");
            submit(
                &mut g,
                Action::DeclareBlockers {
                    blocks: vec![(bot, bear)],
                },
            );
        }
        "Thran Spider" => {
            assert_eq!(
                g.battlefield.iter().filter(|&&id| g.obj(id).token).count(),
                2
            );
            artifact!(1, "Powerstone", true);
            tokens(&g, B, 1, "Powerstone", None, &[], &[], true);
        }
        "Triceraton Commander" => creature!(2, "Dinosaur Soldier", (2, 2), &[W], &[]),
        "Vital Splicer" => creature!(1, "Phyrexian Golem", (3, 3), &[], &[]),
        "Warping Wail" => creature!(1, "Eldrazi Scion", (1, 1), &[], &[]),
        "Warren Weirding" => tokens(
            &g,
            B,
            2,
            "Goblin Rogue",
            Some((1, 1)),
            &[Color::B],
            &[Haste],
            false,
        ),
        "Yuma, Proud Protector" => creature!(1, "Plant Warrior", (4, 2), &[G], &[Reach]),
        _ => panic!("unknown token test: {n}"),
    }
}
