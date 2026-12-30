//! Complement per-card resolution profiles with X=0,1,2 at the exact mana boundary.
use super::{token_mana, A, B};
use mtg_engine::{scenario, Action, CardDb, Decision, Target};
use serde_json::json;

pub(super) fn verify(db: &mut CardDb, p: &mtgb_sa::Printing) -> bool {
    let n = p.name;
    if !matches!(
        n,
        "The Crowd Goes Wild"
            | "Abuelo's Awakening"
            | "Another Round"
            | "Arboreal Alliance"
            | "Assault on Osgiliath"
            | "Banefire"
            | "Big Bertha"
            | "Black Sun's Twilight"
            | "Breakthrough"
            | "Cataclysmic Prospecting"
            | "Commander's Insight"
            | "Diviner's Portent"
            | "Doppelgang"
            | "Dwarven Catapult"
            | "Elemental, My Dear"
            | "Finale of Eternity"
            | "Flame Discharge"
            | "Ghired's Belligerence"
            | "Hide on the Ceiling"
            | "Hooded Hydra"
            | "Kayla's Reconstruction"
            | "Lattice Library"
            | "Let the Galaxy Burn"
            | "Lost in the Maze"
            | "Maga, Traitor to Mortals"
            | "Marketback Walker"
            | "Molten Disaster"
            | "Morlun, Devourer of Spiders"
            | "Nova Flame"
            | "Open the Way"
            | "Orcus, Prince of Undeath"
            | "Orochi Hatchery"
            | "Prismatic Boon"
            | "Quarantine Field"
            | "Rampaging Yao Guai"
            | "Red Sun's Twilight"
            | "Royal Talon Fighter Jet"
            | "Serene Sunset"
            | "Sickening Shoal"
            | "Silkguard"
            | "Skyscribing"
            | "Stargaze"
            | "Stonesplitter Bolt"
            | "Street Spasm"
            | "Tribal Unity"
            | "Triceraton Commander"
            | "Vastwood Hydra"
            | "Villainous Wealth"
            | "Vision Quest"
            | "Volcanic Eruption"
            | "Voracious Hydra"
            | "Wurmcalling"
            | "Zero Point Ballad"
    ) {
        return false;
    }
    let cost = p
        .script
        .lines()
        .find_map(|s| s.strip_prefix("ManaCost:"))
        .unwrap();
    for x in 0..=2usize {
        let lands = token_mana::lands(&cost.replace('X', &x.to_string()));
        let mana = lands.len();
        let mut field = lands;
        field.extend(["Runeclaw Bear", "Runeclaw Bear"]);
        let top = match n {
            "Kayla's Reconstruction" => "Memnite",
            _ => "Forest",
        };
        let enemy = match n {
            "Red Sun's Twilight" | "Rampaging Yao Guai" => "Memnite",
            "Volcanic Eruption" => "Mountain",
            "Finale of Eternity" => "Llanowar Elves",
            _ => "Grizzly Bears",
        };
        let setup = serde_json::from_value(json!({"name":n,"players":[
 {"hand":[n],"library":vec![top;8],"battlefield":field,"graveyard":["Memnite"]},
 {"library":["Forest","Forest","Forest"],"battlefield":[enemy,enemy]}],
 "start":{"turn":4,"active":0,"phase":"main1"}}))
        .unwrap();
        let mut g = scenario::build(db, &setup).unwrap();
        let (own, foe) = (g.battlefield[mana], g.battlefield[mana + 2]);
        let id = g.player(A).hand[0];
        let mut act = Action::cast(id, vec![]);
        let Action::Cast { choices, .. } = &mut act else {
            unreachable!()
        };
        choices.x = x as u32;
        let chosen = match n {
            "Abuelo's Awakening" => Some(vec![Target::Object(g.player(A).graveyard[0])]),
            "Banefire" | "Commander's Insight" | "Dwarven Catapult" | "Villainous Wealth" => {
                Some(vec![Target::Player(B)])
            }
            "Flame Discharge"
            | "Stonesplitter Bolt"
            | "Street Spasm"
            | "Sickening Shoal"
            | "Black Sun's Twilight" => Some(vec![Target::Object(foe)]),
            "Nova Flame" => Some(vec![Target::Object(own)]),
            "Ghired's Belligerence" | "Finale of Eternity" => Some(if x == 0 {
                vec![]
            } else {
                vec![Target::Object(foe)]
            }),
            "Hide on the Ceiling" | "Doppelgang" | "Red Sun's Twilight" | "Volcanic Eruption" => {
                Some(
                    g.battlefield[mana + 2..mana + 2 + x]
                        .iter()
                        .copied()
                        .map(Target::Object)
                        .collect(),
                )
            }
            "The Crowd Goes Wild" | "Silkguard" | "Serene Sunset" | "Prismatic Boon" => Some(
                g.battlefield[mana..mana + x]
                    .iter()
                    .copied()
                    .map(Target::Object)
                    .collect(),
            ),
            _ => None,
        };
        if let Some(tgts) = chosen {
            choices.targets = vec![tgts];
        }
        let mut short = act.clone();
        if let Action::Cast { choices, .. } = &mut short {
            choices.x += 1;
        }
        assert!(
            g.check_action(A, &short).is_err(),
            "{n} over-budget X at {x}"
        );
        g.submit(A, act)
            .unwrap_or_else(|e| panic!("{n} {x}: {e:?}"));
        if matches!(g.pending(), Decision::Allocate { .. }) {
            let (who, answer) = scenario::default_answer(&g).unwrap();
            g.submit(who, answer).unwrap();
        }
        assert_eq!(
            g.battlefield
                .iter()
                .take(mana)
                .filter(|&&i| g.obj(i).tapped)
                .count(),
            mana,
            "{n} {x}"
        );
        assert!(g.player(A).pool.units().is_empty());
        let stack_id = g.obj(id).moved_to.unwrap();
        assert!(g.stack.iter().any(|it| it.x == x as u32));
        for _ in 0..90 {
            if g.stack.is_empty()
                && matches!(g.pending(), Decision::Priority { .. })
                && g.cast_window().is_none()
            {
                break;
            }
            let player = g.pending().player().unwrap();
            let a = match g.pending() {
                Decision::PickCards {
                    mut options, max, ..
                } => {
                    options.truncate(max);
                    Action::PickCards { cards: options }
                }
                Decision::PickTargets {
                    mut options, max, ..
                } => {
                    options.sort_by_key(|t| *t != Target::Player(B));
                    options.truncate(max.min(options.len()));
                    Action::PickTargets { targets: options }
                }
                Decision::PickOptions { options, .. }
                    if n == "Tribal Unity" || n == "Prismatic Boon" =>
                {
                    use mtg_engine::decision::Opt;
                    let idx = options
                        .iter()
                        .position(|o| {
                            matches!(o,Opt::Subtype(s)if s=="Bear")
                                || matches!(o, Opt::Color(mtg_engine::mana::Color::G))
                        })
                        .unwrap();
                    Action::PickOptions { picks: vec![idx] }
                }
                _ => scenario::default_answer(&g).unwrap().1,
            };
            g.submit(player, a)
                .unwrap_or_else(|e| panic!("{n} X={x} {e:?}"));
        }
        assert!(
            g.stack.is_empty() && matches!(g.pending(), Decision::Priority { .. }),
            "{n} {x}"
        );
        let token: Vec<_> = g
            .battlefield
            .iter()
            .copied()
            .filter(|&i| g.obj(i).token && g.obj(i).controller == A)
            .collect();
        let z = x as i32;
        let here = |i| g.battlefield.contains(&i);
        let pt = |id| {
            (
                g.card_view(id).power.unwrap(),
                g.card_view(id).toughness.unwrap(),
            )
        };
        let self_id = || g.obj(stack_id).moved_to.unwrap();
        let hit = |damage: i32| {
            assert_eq!(here(foe), damage < 2, "{n} {x}");
            if damage < 2 {
                assert_eq!(g.obj(foe).damage, damage)
            }
        };
        match n {
            "Banefire" => assert_eq!(g.player(B).life, 20 - z),
            "Commander's Insight" => assert_eq!(g.player(B).hand.len(), x),
            "Diviner's Portent" => assert_eq!(g.player(A).hand.len(), x),
            "Dwarven Catapult" => hit(z / 2),
            "Let the Galaxy Burn" => hit(z + 2),
            "Ghired's Belligerence" | "Flame Discharge" | "Stonesplitter Bolt" | "Street Spasm" => {
                hit(z)
            }
            "Molten Disaster" | "Cataclysmic Prospecting" => {
                hit(z);
                assert_eq!(
                    g.player(A).life,
                    if n == "Molten Disaster" { 20 - z } else { 20 }
                );
                assert!(token.is_empty());
            }
            "Black Sun's Twilight" | "Sickening Shoal" => {
                assert_eq!(here(foe), z < 2);
                if z < 2 {
                    assert_eq!(pt(foe), (2 - z, 2 - z));
                }
            }
            "Zero Point Ballad" => {
                assert_eq!(here(foe), z < 2);
                assert_eq!(g.player(A).life, 20 - z);
            }
            "Finale of Eternity" => assert_eq!(g.player(B).graveyard.len(), usize::from(x > 0)),
            "Stargaze" => {
                assert_eq!(g.player(A).life, 20 - z);
                assert_eq!(g.player(A).hand.len(), x);
                assert_eq!(g.player(A).graveyard.len(), 2 + x);
            }
            "Breakthrough" => {
                assert_eq!(g.player(A).hand.len(), x);
                assert_eq!(g.player(A).graveyard.len(), 6 - x);
            }
            "Skyscribing" => assert_eq!((g.player(A).hand.len(), g.player(B).hand.len()), (x, x)),
            "Red Sun's Twilight" => assert_eq!(g.player(B).graveyard.len(), x),
            "Volcanic Eruption" => {
                assert_eq!(g.player(B).graveyard.len(), x);
                assert_eq!(g.player(A).life, 20 - z);
                assert_eq!(g.player(B).life, 20 - z);
            }
            "Nova Flame" => {
                assert_eq!(pt(own), (2 + z, 2 + z));
                assert!(!here(foe));
            }
            "Hide on the Ceiling" | "Villainous Wealth" => assert_eq!(g.player(B).exile.len(), x),
            "Open the Way" => assert_eq!(
                g.battlefield.iter().filter(|&&i| g.obj(i).tapped).count(),
                mana + x
            ),
            "Kayla's Reconstruction" => assert_eq!(
                g.battlefield
                    .iter()
                    .filter(|&&i| g.obj(i).card.name == "Memnite")
                    .count(),
                x
            ),
            "Tribal Unity" => assert_eq!(pt(own), (2 + z, 2 + z)),
            "Doppelgang" => assert_eq!(token.len(), x * x),
            "The Crowd Goes Wild" | "Silkguard" => {
                assert_eq!(pt(own), (2 + i32::from(x > 0), 2 + i32::from(x > 0)));
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&i| g.obj(i).counters.values().sum::<i32>() == 1)
                        .count(),
                    x
                );
            }
            "Prismatic Boon" => assert_eq!(g.can_block(foe, own), x == 0),
            "Abuelo's Awakening" | "Vision Quest" => {
                let t = *g
                    .battlefield
                    .iter()
                    .find(|&&i| g.obj(i).card.name == "Memnite")
                    .unwrap();
                assert_eq!(pt(t), (1 + z, 1 + z));
            }
            "Wurmcalling" | "Arboreal Alliance" | "Assault on Osgiliath" | "Lattice Library" => {
                assert_eq!(token.len(), usize::from(x > 0));
                if x > 0 {
                    assert_eq!(pt(token[0]), (z, z));
                }
            }
            "Big Bertha"
            | "Morlun, Devourer of Spiders"
            | "Orochi Hatchery"
            | "Rampaging Yao Guai"
            | "Royal Talon Fighter Jet"
            | "Hooded Hydra"
            | "Marketback Walker"
            | "Vastwood Hydra"
            | "Maga, Traitor to Mortals"
            | "Voracious Hydra"
            | "Quarantine Field" => {
                let id = self_id();
                assert_eq!(
                    here(id),
                    x > 0
                        || !matches!(
                            n,
                            "Hooded Hydra"
                                | "Marketback Walker"
                                | "Vastwood Hydra"
                                | "Maga, Traitor to Mortals"
                        )
                );
                if here(id) {
                    assert_eq!(
                        g.obj(id).counters.values().sum::<i32>(),
                        if n == "Voracious Hydra" { 2 * z } else { z }
                    );
                }
                if n == "Royal Talon Fighter Jet" {
                    assert_eq!(token.len(), x);
                }
                if n == "Morlun, Devourer of Spiders" {
                    assert_eq!(g.player(A).life, 20 + z);
                    assert_eq!(g.player(B).life, 20 - z);
                }
            }
            "Triceraton Commander" => {
                assert_eq!(token.len(), x);
                assert!(token.iter().all(|&t| pt(t) == (2, 2)));
            }
            "Orcus, Prince of Undeath" => {
                assert_eq!(g.player(A).life, 20 - z);
                assert_eq!(here(foe), x < 2);
            }
            "Lost in the Maze" => assert_eq!(
                g.battlefield
                    .iter()
                    .skip(mana)
                    .filter(|&&i| g.obj(i).tapped)
                    .count(),
                x
            ),
            "Elemental, My Dear" => assert_eq!(token.len(), x + usize::from(x > 0)),
            "Another Round" => {
                let mut t = own;
                for _ in 0..=x {
                    let exile = g.obj(t).moved_to.unwrap();
                    assert_eq!(g.obj(exile).moved_from, Some(t));
                    t = g.obj(exile).moved_to.unwrap();
                }
                assert!(here(t));
            }
            "Serene Sunset" => {
                let mut attacked = false;
                for _ in 0..64 {
                    if g.active == B {
                        break;
                    }
                    let (who, a) = match g.pending() {
                        Decision::DeclareAttackers { .. } => {
                            attacked = true;
                            (
                                A,
                                Action::DeclareAttackers {
                                    attackers: g.battlefield[mana..mana + 2]
                                        .iter()
                                        .map(|&id| (id, Target::Player(B)))
                                        .collect(),
                                },
                            )
                        }
                        Decision::DeclareBlockers { .. } => {
                            (B, Action::DeclareBlockers { blocks: vec![] })
                        }
                        _ => scenario::default_answer(&g).unwrap(),
                    };
                    g.submit(who, a).unwrap();
                }
                assert!(attacked && g.active == B);
                assert_eq!(g.player(B).life, 16 + 2 * z);
            }
            _ => unreachable!(),
        }
    }
    true
}
