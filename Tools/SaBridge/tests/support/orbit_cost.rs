//! Exact X costs, one mana short and actual resolution across creature, spell,
//! targeting, additional cost and damage distribution paths.
use super::{token_mana, A, B};
use mtg_engine::{scenario, Action, CardDb, Decision, Game, Target};
use mtgb_sa::Printing;
use serde_json::json;

const BEAR: &str = "Runeclaw Bear";
const FOE: &str = "Rumbling Baloth";
const ROCK: &str = "Memnite";

fn advance(g: &mut Game) {
    let (who, act) = scenario::default_answer(g).unwrap();
    g.submit(who, act).unwrap();
}
pub(super) fn verify(db: &mut CardDb, p: &Printing) {
    for x in 0..=2 {
        trial(db, p, x)
    }
}

fn trial(db: &mut CardDb, p: &Printing, x: usize) {
    let n = p.name;
    let cost = p
        .script
        .lines()
        .find_map(|s| s.strip_prefix("ManaCost:"))
        .unwrap()
        .replace('X', &x.to_string());
    let mut field = token_mana::lands(&cost);
    let mana = field.len();
    let mut hand = vec![n];
    match n {
        "Broodlord" | "Devastating Onslaught" => field.push(BEAR),
        "Aether Tide" => hand.extend([BEAR, BEAR]),
        "Scorched Earth" => hand.extend(["Island", "Forest"]),
        _ => (),
    }
    let other = match n {
        "Lullmage's Domination" => [ROCK, "Fugitive Wizard", BEAR][x],
        "Release the Gremlins" | "Pest Infestation" | "Goblin Negotiation" | "Hell to Pay" => ROCK,
        "Scorched Earth" => "Plains",
        _ => FOE,
    };
    let attack = n == "Rock Slide";
    let spec=serde_json::from_value(json!({"name":n,"players":[
       {"hand":hand,"battlefield":field,"graveyard":["Changeling Outcast","Kitesail Corsair"],"library":vec!["Forest";10]},
       {"battlefield":[other,other],"library":["Memnite","Island","Forest"]}],
       "start":{"turn":4,"active":usize::from(attack),"phase":"main1"}})).unwrap();
    let mut g = scenario::build(db, &spec).unwrap();
    let id = g.player(A).hand[0];
    let enemies = g.battlefield[field.len()..].to_vec();
    let first = enemies[0];
    if attack {
        while !matches!(g.pending(), Decision::DeclareAttackers { .. }) {
            advance(&mut g)
        }
        g.submit(
            B,
            Action::DeclareAttackers {
                attackers: vec![(first, Target::Player(A))],
            },
        )
        .unwrap();
        while g.pending().player() != Some(A) {
            advance(&mut g)
        }
    }
    let mut cast = Action::cast(id, vec![]);
    let Action::Cast { choices, .. } = &mut cast else {
        unreachable!()
    };
    choices.x = x as u32;
    choices.targets = match n {
        "Aether Tide"
        | "Disorder in the Court"
        | "Glimpse the Sun God"
        | "Pest Infestation"
        | "Reality Spasm"
        | "Release the Gremlins"
        | "Scorched Earth"
        | "Word of Binding" => vec![enemies[..x].iter().copied().map(Target::Object).collect()],
        "Back in Town" | "Entreat the Dead" => vec![g.player(A).graveyard[..x]
            .iter()
            .copied()
            .map(Target::Object)
            .collect()],
        "Devastating Onslaught" => vec![vec![Target::Object(g.battlefield[mana])]],
        "Black Sun's Zenith" | "Broodlord" | "Tyrant Guard" => vec![],
        "Rock Slide" | "Conflagrate" | "Crackle with Power" if x == 0 => vec![vec![]],
        "Better Offer" | "Electrodominance" | "Conflagrate" | "Crackle with Power" => {
            vec![vec![Target::Player(B)]]
        }
        "Erebos's Intervention"
        | "Goblin Negotiation"
        | "Hell to Pay"
        | "Lullmage's Domination"
        | "Rock Slide" => vec![vec![Target::Object(first)]],
        _ => panic!("no X scenario for {n}"),
    };
    if matches!(n, "Erebos's Intervention" | "Reality Spasm") {
        choices.modes = vec![0]
    }
    if matches!(n, "Aether Tide" | "Scorched Earth") && x != 0 {
        choices.cost_picks = vec![g.player(A).hand[1..=x].to_vec()];
    }
    let mut poor = g.clone();
    std::sync::Arc::make_mut(&mut poor.objects[g.battlefield[0].0 as usize]).tapped = true;
    assert!(poor.check_action(A, &cast).is_err(), "{n} X={x} short");
    let mut over = cast.clone();
    if let Action::Cast { choices, .. } = &mut over {
        choices.x += 1
    }
    assert!(g.check_action(A, &over).is_err(), "{n} X={x} overspend");
    g.submit(A, cast)
        .unwrap_or_else(|e| panic!("{n} X={x} {e:?}"));
    if matches!(g.pending(), Decision::Allocate { .. }) {
        advance(&mut g)
    }
    assert_eq!(g.stack.last().unwrap().x, x as u32, "{n}");
    assert!(
        g.battlefield[..mana].iter().all(|&o| g.obj(o).tapped),
        "{n}"
    );
    for _ in 0..48 {
        if matches!(g.pending(), Decision::Priority { .. })
            && g.stack.is_empty()
            && g.cast_window().is_none()
        {
            break;
        }
        if n == "Broodlord" && x > 0 && matches!(g.pending(), Decision::PickTargets { .. }) {
            g.submit(
                A,
                Action::PickTargets {
                    targets: vec![Target::Object(g.battlefield[mana])],
                },
            )
            .unwrap();
        } else {
            advance(&mut g)
        }
    }
    assert!(
        matches!(g.pending(), Decision::Priority { .. })
            && g.stack.is_empty()
            && g.cast_window().is_none(),
        "{n}"
    );
    let a = g.player(A);
    let b = g.player(B);
    let z = x as i32;
    let tokens = |sub: &str| {
        g.battlefield
            .iter()
            .filter(|&&o| {
                g.obj(o).controller == A
                    && g.obj(o).token
                    && g.characteristics(o).types.has_subtype(sub)
            })
            .count()
    };
    let size = |o| {
        let v = g.card_view(o);
        (v.power.unwrap(), v.toughness.unwrap())
    };
    let find = |name: &str| {
        *g.battlefield
            .iter()
            .find(|&&o| g.obj(o).card.name == name)
            .expect(name)
    };
    match n {
        "Aether Tide" | "Scorched Earth" => {
            assert_eq!((a.hand.len(), a.graveyard.len()), (2 - x, 3 + x), "{n}");
            if n == "Aether Tide" {
                assert_eq!(b.hand.len(), x)
            } else {
                assert_eq!(b.graveyard.len(), x)
            }
        }
        "Back in Town" | "Entreat the Dead" => {
            assert_eq!(a.graveyard.len(), 3 - x);
            assert_eq!(g.battlefield.len(), mana + 2 + x)
        }
        "Better Offer" if x == 0 => {
            assert!(b.graveyard.iter().any(|&id| g.obj(id).card.name == ROCK))
        }
        "Better Offer" => {
            let o = find(ROCK);
            assert_eq!((g.obj(o).controller, size(o)), (A, (z, z)))
        }
        "Black Sun's Zenith" => {
            assert_eq!(size(first), (4 - z, 4 - z));
            assert_eq!(a.library.len(), 11)
        }
        "Broodlord" | "Tyrant Guard" => {
            assert_eq!(size(find(n)), (3 + z, 3 + z));
            if n == "Broodlord" {
                assert_eq!(size(find(BEAR)), (2 + z, 2 + z))
            }
        }
        "Conflagrate" | "Electrodominance" => assert_eq!(b.life, 20 - z),
        "Crackle with Power" => assert_eq!(b.life, 20 - z * 5),
        "Devastating Onslaught" => assert_eq!(tokens("Bear"), x),
        "Disorder in the Court" => assert_eq!((b.exile.len(), tokens("Clue")), (x, x)),
        "Erebos's Intervention" => assert_eq!((size(first), a.life), ((4 - z, 4 - z), 20 + z)),
        "Glimpse the Sun God" | "Reality Spasm" | "Word of Binding" => {
            for (j, &id) in enemies.iter().enumerate() {
                assert_eq!(g.obj(id).tapped, j < x, "{n} X={x}")
            }
        }
        "Goblin Negotiation" | "Hell to Pay" => {
            assert_eq!(b.graveyard.len(), usize::from(x > 0));
            assert_eq!(
                tokens(if n == "Hell to Pay" {
                    "Treasure"
                } else {
                    "Goblin"
                }),
                x.saturating_sub(1)
            )
        }
        "Lullmage's Domination" => assert_eq!(
            (g.obj(first).controller, g.obj(enemies[1]).controller),
            (A, B)
        ),
        "Pest Infestation" => assert_eq!((b.graveyard.len(), tokens("Pest")), (x, 2 * x)),
        "Release the Gremlins" => assert_eq!((b.graveyard.len(), tokens("Gremlin")), (x, x)),
        "Rock Slide" => assert_eq!(g.obj(first).damage, z),
        _ => unreachable!(),
    }
}
