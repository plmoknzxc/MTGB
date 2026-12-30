//! Cards in an opponent's hand are inspected, not cast. Compare the entire
//! legal discard menu to printed hand characteristics, then discard one and
//! verify both players' zones (including misses and Thoughtseize's life cost).
use super::*;
type Name = &'static str;
const SIZE: usize = 12;

#[derive(Clone, Copy)]
enum Filter {
    Nonland,
    Noncreature,
    Small,
    CreatureWalker,
    ArtifactCreature,
}
#[derive(Clone, Copy)]
struct Spell {
    name: Name,
    filter: Filter,
    loss: i32,
}
#[derive(Clone, Copy, Default)]
struct Held {
    name: Name,
    value: u32,
    land: bool,
    creature: bool,
    walker: bool,
    artifact: bool,
    plain_discard: bool,
}
#[derive(Clone, Copy)]
pub struct Case {
    spell: Spell,
    cards: [Held; SIZE],
    count: usize,
}

fn value(cost: &str) -> Option<u32> {
    if cost == "no cost" {
        return Some(0);
    }
    cost.split_whitespace()
        .map(|symbol| {
            if symbol == "X" {
                Some(0)
            } else if let Ok(n) = symbol.parse::<u32>() {
                Some(n)
            } else if let Some(c) = symbol.strip_prefix('2') {
                matches!(c, "W" | "U" | "B" | "R" | "G").then_some(2)
            } else if symbol.chars().all(|c| "WUBRGPCS".contains(c)) {
                Some(1)
            } else {
                None
            }
        })
        .sum()
}

fn held(name: Name, s: Name) -> Option<Held> {
    let mut card = Held {
        name,
        ..Default::default()
    };
    let split = s.lines().any(|v| v == "AlternateMode:Split");
    let mut faces = 0;
    for face in s.split("\nALTERNATE\n") {
        let kinds = face.lines().find_map(|l| l.strip_prefix("Types:"))?;
        let has = |t: &str| kinds.split_whitespace().any(|v| v == t);
        if ![
            "Creature",
            "Land",
            "Planeswalker",
            "Artifact",
            "Enchantment",
            "Battle",
            "Instant",
            "Sorcery",
        ]
        .iter()
        .any(|c| has(c))
        {
            return None;
        }
        card.land |= has("Land");
        card.creature|=has("Creature")||face.contains("CharacteristicDefining$ True | ExcludeZone$ Battlefield | SetPower$ 1 | SetToughness$ 1 | AddType$ Creature");
        card.artifact |= has("Artifact");
        card.walker |= has("Planeswalker");
        card.value += value(face.lines().find_map(|l| l.strip_prefix("ManaCost:"))?)?;
        faces += 1;
        if !split {
            break;
        }
    }
    if split && faces != 2 {
        return None;
    }
    // Keep madness, graveyard replacement effects and discard triggers in
    // the option checks. Choose a witness with a normal discard destination.
    card.plain_discard = !s.lines().any(|l| {
        l.starts_with("R:")
            || l.starts_with("T:")
            || l.starts_with("K:Madness")
            || l.starts_with("K:Dredge")
            || l.starts_with("K:Recover")
    });
    Some(card)
}

fn spell(name: Name, s: Name) -> Option<Spell> {
    let a = s.lines().find(|l| l.starts_with("A:SP$ Discard | "))?;
    let mut filter = None;
    let mut loss = 0;
    let mut reveal = false;
    let mut one = false;
    let mut target = false;
    for part in a
        .split(" | ")
        .skip(1)
        .take_while(|v| !v.starts_with("SpellDescription$ "))
    {
        match part {
            "ValidTgts$ Opponent" | "ValidTgts$ Player" => target = true,
            "NumCards$ 1" => one = true,
            "Mode$ RevealYouChoose" => reveal = true,
            "DiscardValid$ Card.nonLand" => filter = Some(Filter::Nonland),
            "DiscardValid$ Card.nonCreature+nonLand" => filter = Some(Filter::Noncreature),
            "DiscardValid$ Card.nonLand+cmcLE3" => filter = Some(Filter::Small),
            "DiscardValid$ Creature,Planeswalker" => filter = Some(Filter::CreatureWalker),
            "DiscardValid$ Card.Artifact,Card.Creature" => filter = Some(Filter::ArtifactCreature),
            x if x.starts_with("TgtPrompt$ ") => {}
            x if x.starts_with("SubAbility$ ") => {
                let tag = format!(
                    "SVar:{}:DB$ LoseLife | Defined$ You | LifeAmount$ ",
                    x.strip_prefix("SubAbility$ ")?
                );
                loss = s.lines().find_map(|v| v.strip_prefix(&tag))?.parse().ok()?;
            }
            _ => return None,
        }
    }
    if !reveal
        || !one
        || !target
        || !s.lines().all(|l| {
            l.is_empty()
                || [
                    "Name:",
                    "Types:Sorcery",
                    "ManaCost:",
                    "A:SP$ Discard | ",
                    "SVar:",
                    "Oracle:",
                ]
                .iter()
                .any(|t| l.starts_with(t))
        })
    {
        return None;
    }
    Some(Spell {
        name,
        filter: filter?,
        loss,
    })
}
impl Filter {
    fn matches(self, c: Held) -> bool {
        match self {
            Self::Nonland => !c.land,
            Self::Noncreature => !c.land && !c.creature,
            Self::Small => !c.land && c.value <= 3,
            Self::CreatureWalker => c.creature || c.walker,
            Self::ArtifactCreature => c.artifact || c.creature,
        }
    }
}
impl Case {
    fn with(spell: Spell, input: &[Held]) -> Self {
        let mut cards = [Held::default(); SIZE];
        cards[..input.len()].copy_from_slice(input);
        Self {
            spell,
            cards,
            count: input.len(),
        }
    }
    fn hand(&self) -> &[Held] {
        &self.cards[..self.count]
    }
    pub fn family(&self) -> &'static str {
        if !self.hand().iter().any(|c| self.spell.filter.matches(*c)) {
            return "hand-miss";
        }
        match self.spell.filter {
            Filter::Nonland => "hand-nonland",
            Filter::Small => "hand-value",
            Filter::Noncreature => "hand-noncreature",
            Filter::CreatureWalker => "hand-creature-walker",
            Filter::ArtifactCreature => "hand-artifact-creature",
        }
    }
    pub fn key(&self, seats: usize) -> String {
        let mut k = format!("{seats}|{}|{}", self.family(), self.spell.name);
        for c in self.hand() {
            k.push('|');
            k.push_str(c.name);
        }
        k
    }
}
pub fn matrix() -> Vec<Case> {
    let mut subjects = vec![];
    let mut spells = vec![];
    for p in practice::CARDS {
        // An unsupported cost/face must not silently drop a card from the audit.
        assert!(!p.name.contains('|'), "invalid hand key: {}", p.name);
        subjects.push(
            held(p.name, p.script)
                .unwrap_or_else(|| panic!("unknown hand characteristics for {}", p.name)),
        );
        if let Some(s) = spell(p.name, p.script) {
            spells.push(s)
        }
    }
    eprintln!(
        "hand roles {} probes, {} subjects",
        spells.len(),
        subjects.len()
    );
    assert_eq!(
        subjects.len(),
        practice::CARDS.len(),
        "hand filter did not classify the full catalog"
    );
    assert!(subjects.len() > SIZE && spells.len() >= 5);
    let by_value = *spells
        .iter()
        .find(|s| matches!(s.filter, Filter::Small))
        .unwrap();
    let by_class: Vec<_> = spells
        .iter()
        .copied()
        .filter(|s| !matches!(s.filter, Filter::Small))
        .collect();
    let mut out = vec![];
    // Fixed-size hands permit one mana-value and one type check on every
    // card without the cost of millions of unrelated spell pairs.
    for (i, chunk) in subjects.chunks(SIZE - 1).enumerate() {
        for current in [by_value, by_class[i % by_class.len()]] {
            let mut cards = chunk.to_vec();
            let eligible = |c: &Held| current.filter.matches(*c);
            if cards.iter().any(eligible) && !cards.iter().any(|c| eligible(c) && c.plain_discard) {
                cards.push(
                    *subjects
                        .iter()
                        .find(|c| eligible(c) && c.plain_discard)
                        .unwrap(),
                );
            }
            out.push(Case::with(current, &cards));
        }
    }
    for s in spells {
        let mut miss = subjects
            .iter()
            .copied()
            .filter(|c| !s.filter.matches(*c))
            .take(6)
            .collect::<Vec<_>>();
        out.push(Case::with(s, &miss));
        miss.push(
            *subjects
                .iter()
                .find(|c| s.filter.matches(**c) && c.plain_discard)
                .unwrap(),
        );
        out.push(Case::with(s, &miss));
    }
    out
}
impl Case {
    pub fn check(self, db: &mut CardDb, seats: usize, row: &mut Value) {
        let other = seats - 1;
        let mut players = vec![json!({"life":20,"library":["Island","Island"]}); seats];
        players[0]["hand"] = json!([self.spell.name]);
        players[other]["hand"] = json!(self.hand().iter().map(|c| c.name).collect::<Vec<_>>());
        let scenario = serde_json::from_value(
            json!({"name":"hand","players":players,"start":{"turn":5,"active":0,"phase":"main1"}}),
        )
        .unwrap();
        let mut g: Game = scenario::build(db, &scenario).unwrap().into();
        for color in 0..6 {
            g.players[0]
                .pool
                .add_n(Mana::new(color, None, ManaVia::Effect), 6);
        }
        let seat = g.players[other].id;
        let before = g.players[other].hand.clone();
        assert_eq!(before.len(), self.count, "incomplete scenario hand");
        row["inspected"] = json!(self.count);
        let mut eligible = vec![];
        let mut selected = None;
        for (&o, &c) in before.iter().zip(self.hand()) {
            assert_eq!(g.obj(o).card.name, c.name, "initial hand identity");
            if self.spell.filter.matches(c) {
                eligible.push(o);
                if c.plain_discard {
                    selected = Some(o)
                }
            }
        }
        row["eligible"] = json!(eligible.len());
        row["stage"] = json!("target player");
        let a = menu_targets(
            &g,
            card(&g, self.spell.name),
            &[Target::Player(seat)],
            &[],
            row,
        )
        .expect("missing hand spell");
        send(&mut g, a);
        row["stage"] = json!("resolve discard");
        for _ in 0..seats + 2 {
            if !matches!(g.pending(), Decision::Priority { .. }) || g.stack.is_empty() {
                break;
            }
            send(&mut g, Action::Pass);
        }
        row["stage"] = json!("eligible hand cards");
        if let Decision::PickCards {
            player,
            options,
            min,
            max,
            ..
        } = g.pending()
        {
            assert_eq!(player, A);
            assert_eq!(min, eligible.len().min(1));
            assert_eq!(max.min(options.len()), eligible.len().min(1));
            let menu = practice::menu(&g, &Selection::default(), false).unwrap();
            let shown: Vec<_> = menu
                .choices
                .iter()
                .filter_map(|c| match c.answer {
                    Answer::Toggle(o) => Some(o),
                    _ => None,
                })
                .collect();
            for list in [&options, &shown] {
                for &o in &before {
                    assert_eq!(
                        list.contains(&o),
                        eligible.contains(&o),
                        "eligibility for {}",
                        g.obj(o).card.name
                    )
                }
                assert_eq!(list.len(), eligible.len(), "unexpected option count");
            }
            let cards = selected.into_iter().collect::<Vec<_>>();
            let mut path = vec![];
            let rejected = |actor, cards: Vec<ObjectId>| {
                let mut probe = g.clone();
                payment::submit(&mut probe, actor, Action::PickCards { cards }).is_err()
            };
            assert!(
                rejected(seat, cards.clone()),
                "target player chose their own discard"
            );
            if let Some(&wrong) = before.iter().find(|o| !eligible.contains(o)) {
                assert!(rejected(A, vec![wrong]), "accepted illegal discard");
            }
            if let Some(o) = selected {
                assert!(rejected(A, vec![]), "skipped mandatory discard");
                let choice = menu
                    .choices
                    .iter()
                    .find(|c| matches!(c.answer,Answer::Toggle(id) if id==o))
                    .unwrap();
                path.push(choice.key.clone());
            }
            path.push("ok".to_owned());
            row["paths"].as_array_mut().unwrap().push(json!(path));
            let selected_menu = practice::menu(
                &g,
                &Selection {
                    cards: cards.clone(),
                    ..Default::default()
                },
                false,
            )
            .unwrap();
            let action = selected_menu
                .choices
                .into_iter()
                .find_map(|c| match c.answer {
                    Answer::Submit(a @ Action::PickCards { .. }) if c.key == "ok" => Some(a),
                    _ => None,
                })
                .expect("missing discard confirmation");
            send(&mut g, action);
        } else {
            assert!(
                eligible.is_empty(),
                "missing discard decision: {:?}",
                g.pending()
            );
        }
        row["stage"] = json!("discard outcome");
        settle(&mut g);
        if let Some(chosen) = selected {
            row["discarded"] = json!(g.obj(chosen).card.name);
            assert_eq!(g.players[other].graveyard.len(), 1);
            assert_eq!(
                g.obj(g.players[other].graveyard[0]).card.name,
                g.obj(chosen).card.name
            );
        } else {
            assert!(g.players[other].graveyard.is_empty())
        }
        for o in before {
            assert_eq!(g.players[other].hand.contains(&o), Some(o) != selected);
        }
        assert_eq!(
            g.players[other].hand.len(),
            self.count - selected.is_some() as usize
        );
        assert_eq!(g.player(A).life, 20 - self.spell.loss);
        assert_eq!(g.player(A).graveyard.len(), 1);
        assert_eq!(g.obj(g.player(A).graveyard[0]).card.name, self.spell.name);
        assert!(g.player(A).hand.is_empty());
        for (i, p) in g.players.iter().enumerate().skip(1) {
            assert_eq!(p.life, 20);
            if i != other {
                assert!(p.hand.is_empty() && p.graveyard.is_empty());
            }
        }
    }
}
