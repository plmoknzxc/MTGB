//! Match land entry scripts with landfall observers and extra land plays.
//! Also exercise the same-name observer in the last seat as a negative control.
use super::*;
use mtg_engine::Zone;
type Name = &'static str;

#[derive(Clone, Copy)]
enum Effect {
    Pump(i32, i32),
    Drain(i32),
    Life(i32),
    Token(Name),
    Draw,
    Mill,
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(" | ").find_map(|arg| arg.strip_prefix(key))
}

fn observer(name: Name, s: Name) -> Option<Effect> {
    let line=s.lines().find(|l|l.starts_with("T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Land.YouCtrl | TriggerZones$ Battlefield | Execute$ "))?;
    let label = field(line, "Execute$ ")?;
    let effect = s.lines().find_map(|l| {
        l.strip_prefix("SVar:")?
            .strip_prefix(label)?
            .strip_prefix(":DB$ ")
    })?;
    match name {
        "Tireless Tracker" => Some(Effect::Token("Clue Token")),
        "Ruin Crab" => Some(Effect::Mill),
        "Tatyova, Benthic Druid" => Some(Effect::Draw),
        "Kazandu Nectarpot" | "Jaddi Offshoot"
            if effect.starts_with("GainLife | Defined$ You | LifeAmount$ ") =>
        {
            Some(Effect::Life(field(effect, "LifeAmount$ ")?.parse().ok()?))
        }
        "Spitfire Lagac" | "Tunneling Geopede" => {
            Some(Effect::Drain(field(effect, "NumDmg$ ")?.parse().ok()?))
        }
        "Rampaging Baloths" | "Zendikar's Roil" | "Sporemound"
            if effect.starts_with("Token | TokenAmount$ 1 | ") =>
        {
            let spec = practice::token_by_key(field(effect, "TokenScript$ ")?)?;
            Some(Effect::Token(practice::token_object_name(&spec)?))
        }
        _ if effect.starts_with("Pump | Defined$ Self | NumAtt$ ")
            && !s.contains("S:Mode$")
            && !s.contains("AlternateMode:")
            && !s.contains("Condition")
            && s.matches("T:Mode$").count() == 1 =>
        {
            Some(Effect::Pump(
                field(effect, "NumAtt$ ")?.parse().ok()?,
                field(effect, "NumDef$ ")?.parse().ok()?,
            ))
        }
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum Tap {
    Fixed(bool),
    Opponents,
    Slow,
    Fast,
    Basic(Name),
    Other,
}

fn tap(script: Name) -> Tap {
    let mut expected = Tap::Fixed(false);
    for line in script
        .lines()
        .filter(|l| l.starts_with("R:Event$ Moved") && l.contains("Destination$ Battlefield"))
    {
        let Some(label) = field(line, "ReplaceWith$ ") else {
            return Tap::Other;
        };
        if line.contains("CheckSVar$") || line.contains("IsPresent$") {
            return Tap::Other;
        }
        let Some(body) = script.lines().find_map(|l| {
            l.strip_prefix("SVar:")?
                .strip_prefix(label)?
                .strip_prefix(":DB$ ")
        }) else {
            return Tap::Other;
        };
        expected = match body {
            "Tap | Defined$ Self | ETB$ True" => Tap::Fixed(true),
            _ if body.ends_with("ConditionSVarCompare$ LT2")
                && script.contains("PlayerCountOpponents$Amount") =>
            {
                Tap::Opponents
            }
            _ if matches!(
                field(body, "ConditionPresent$ "),
                Some("Land.YouCtrl" | "Land.YouCtrl+Other" | "Land.Basic+YouCtrl")
            ) && body.ends_with("ConditionCompare$ LT2") =>
            {
                Tap::Slow
            }
            _ if matches!(
                field(body, "ConditionPresent$ "),
                Some("Land.YouCtrl" | "Land.YouCtrl+Other")
            ) && body.ends_with("ConditionCompare$ GE3") =>
            {
                Tap::Fast
            }
            _ if body.ends_with("ConditionCompare$ EQ0")
                && field(body, "ConditionPresent$ ").is_some_and(|arg| {
                    arg.split(',').all(|t| {
                        matches!(
                            t,
                            "Land.Basic+YouCtrl"
                                | "Swamp.YouCtrl"
                                | "Mountain.YouCtrl"
                                | "Plains.YouCtrl"
                                | "Island.YouCtrl"
                                | "Forest.YouCtrl"
                        )
                    })
                }) =>
            {
                Tap::Basic(field(body, "ConditionPresent$ ").unwrap())
            }
            _ => Tap::Other,
        };
    }
    expected
}

#[derive(Clone, Copy)]
pub struct Case {
    land: Name,
    observer: Name,
    effect: Effect,
    tap: Tap,
    bonus: Option<(Name, usize)>,
    basics: usize,
    life: i32,
}

pub fn matrix() -> Vec<Case> {
    let mut observers = vec![];
    let mut grants = vec![];
    let mut lands = vec![];
    for p in practice::CARDS {
        if let Some(effect) = observer(p.name, p.script) {
            observers.push((p.name, effect));
        }
        // Only unconditional, finite extra plays. Exclude effects that also
        // react to this land or make a second choice on playing a card.
        if !p.script.contains("ValidCard$ Land")
            && !p.script.contains("T:Mode$ Land")
            && !p.script.contains("T:Mode$ SpellCast")
            && !p.script.contains("T:Mode$ CardPlayed")
        {
            let n = p.script.lines().find_map(|line| {
                line.strip_prefix("S:Mode$ Continuous | Affected$ You | AdjustLandPlays$ ")?
                    .split(" | Description$ ")
                    .next()?
                    .parse::<usize>()
                    .ok()
            });
            if let Some(n @ 1..=2) = n {
                grants.push((p.name, n));
            }
        }
        if p.script
            .lines()
            .nth(2)
            .and_then(|l| l.strip_prefix("Types:"))
            .is_some_and(|ty| ty.split_whitespace().any(|w| w == "Land"))
        {
            lands.push((p.name, p.script));
        }
    }
    let mut out = vec![];
    let mut keys = BTreeSet::new();
    for (i, (land, s)) in lands.iter().copied().enumerate() {
        let tap = tap(s);
        let life = if s.contains("T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ TrigGain") && s.lines().any(|l| {
            l.starts_with("SVar:TrigGain")
                && l.ends_with(":DB$ GainLife | Defined$ You | LifeAmount$ 1")
        }) {
            1
        } else {
            0
        };
        // For complex ETB text a Clue is an independent observable even if
        // the land obtains life, mills a card, buffs a creature or bounces.
        let complex = s
            .lines()
            .any(|l| l.starts_with("T:") || l.starts_with("S:") || l.starts_with("K:Hideaway"))
            && life == 0
            || matches!(tap, Tap::Other);
        let mut add = |entry: (Name, Effect), bonus, basics| {
            let c = Case {
                land,
                observer: entry.0,
                effect: entry.1,
                tap,
                bonus,
                basics,
                life,
            };
            if keys.insert(c.key(2)) {
                out.push(c);
            }
        };
        if complex {
            add(("Tireless Tracker", Effect::Token("Clue Token")), None, 0);
        } else {
            add(observers[i % observers.len()], None, 0);
            add(
                observers[(i + 7) % observers.len()],
                Some(grants[i % grants.len()]),
                0,
            );
        }
        if matches!(tap, Tap::Slow | Tap::Fast | Tap::Basic(_)) {
            for n in [1, 2, 3, 5] {
                let watcher = if complex {
                    ("Tireless Tracker", Effect::Token("Clue Token"))
                } else {
                    observers[(i + n) % observers.len()]
                };
                add(watcher, None, n);
            }
        }
    }
    eprintln!(
        "land: {} subjects {} observers {} grants {} cases",
        lands.len(),
        observers.len(),
        grants.len(),
        out.len()
    );
    assert!(lands.len() > 1000 && observers.len() >= 10 && grants.len() >= 3);
    out
}

fn menu(g: &Game, id: ObjectId, row: &mut Value) -> Option<Action> {
    let key = format!("card:{}", id.0 + 1);
    let start = practice::menu(g, &Selection::default(), false).unwrap();
    let answer = start.choices.into_iter().find(|c| c.key == key)?.answer;
    let mut path = vec![key];
    let action = match answer {
        Answer::Submit(a) => a,
        _ => {
            let state = match answer {
                Answer::HandMenu(Some(id)) => Selection {
                    hand_menu: Some(id),
                    ..Default::default()
                },
                Answer::CastPath(p) => p.selection(),
                _ => return None,
            };
            let choices = practice::menu(g, &state, false).unwrap().choices;
            let choice = choices.into_iter().find_map(|c| match c.answer {
                Answer::Submit(a @ Action::PlayLand { card, back: false }) if card == id => {
                    Some((c.key, a))
                }
                _ => None,
            })?;
            path.push(choice.0);
            choice.1
        }
    };
    if !matches!(action,Action::PlayLand{card,back:false} if card==id) {
        return None;
    }
    row["paths"].as_array_mut().unwrap().push(json!(path));
    Some(action)
}

impl Case {
    pub fn family(&self) -> Name {
        if self.bonus.is_some() {
            "land-extra"
        } else if matches!(
            self.tap,
            Tap::Slow | Tap::Fast | Tap::Basic(_) | Tap::Opponents
        ) {
            "land-condition"
        } else {
            "land-fall"
        }
    }
    pub fn key(&self, seats: usize) -> String {
        let mut k = format!(
            "{seats}|{}|{}|{}|{}",
            self.family(),
            self.land,
            self.observer,
            self.basics
        );
        if let Some((name, n)) = self.bonus {
            k.push_str(&format!("|{name}|{n}"));
        }
        k
    }
    pub fn check(self, db: &mut CardDb, seats: usize, row: &mut Value) {
        let count = 1 + self.bonus.map_or(0, |(_, n)| n);
        let mut hand = vec![self.land];
        hand.extend(vec!["Forest"; count]);
        let mut us = vec![self.observer];
        us.extend(&["Island", "Mountain", "Forest", "Plains", "Swamp"][..self.basics]);
        if let Some((name, _)) = self.bonus {
            us.push(name);
        }
        let mut players = vec![json!({"life":20,"library":vec!["Island";14]}); seats];
        players[0]["hand"] = json!(hand);
        players[0]["battlefield"] = json!(us);
        players[seats - 1]["battlefield"] = json!([self.observer]);
        let sc: scenario::Scenario = serde_json::from_value(
            json!({"name":"land","players":players,"start":{"turn":4,"active":0,"phase":"main1"}}),
        )
        .unwrap();
        let mut g: Game = scenario::build(db, &sc).unwrap().into();
        let initial = g
            .battlefield
            .iter()
            .copied()
            .filter(|&c| g.obj(c).card.name == self.observer)
            .map(|id| {
                let v = g.card_view(id);
                (id, v.power, v.toughness)
            })
            .collect::<Vec<_>>();
        assert_eq!(initial.len(), 2);
        for n in 1..=count {
            row["stage"] = json!(format!("land play {n}"));
            let id = card(&g, if n == 1 { self.land } else { "Forest" });
            let a = menu(&g, id, row).expect("missing play land menu");
            send(&mut g, a);
            settle(&mut g);
            row["stage"] = json!(format!("land entry {n}"));
            assert_eq!(g.obj(id).zone, Zone::Gone);
            let live = g.obj(id).moved_to.expect("missing land successor");
            assert_eq!(g.obj(live).owner, A);
            assert!(!g.player(A).hand.contains(&id));
            let expected = if n > 1 {
                Some(false)
            } else {
                match self.tap {
                    Tap::Fixed(b) => Some(b),
                    Tap::Slow => Some(self.basics < 2),
                    Tap::Fast => Some(self.basics >= 3),
                    Tap::Basic(types) => Some(
                        !["Island", "Mountain", "Forest", "Plains", "Swamp"][..self.basics]
                            .iter()
                            .any(|ty| types.contains(*ty) || types == "Land.Basic+YouCtrl"),
                    ),
                    Tap::Opponents => Some(seats < 3),
                    Tap::Other => None,
                }
            };
            let replaced = n == 1
                && matches!(
                    self.land,
                    "Balduvian Trading Post"
                        | "Heart of Yavimaya"
                        | "Kjeldoran Outpost"
                        | "Lake of the Dead"
                        | "Lotus Vale"
                        | "Scorched Ruins"
                        | "Soldevi Excavations"
                )
                && self.basics == 0;
            if replaced {
                assert!(
                    g.player(A).graveyard.contains(&live),
                    "unpaid entry must go straight to graveyard"
                );
            } else if g.battlefield.contains(&live) {
                assert_eq!(g.obj(live).controller, A);
                if let Some(tapped) = expected {
                    assert_eq!(g.obj(live).tapped, tapped, "land tapped");
                }
            } else {
                assert!(g.obj(live).moved_to.is_some());
            }
            row["stage"] = json!(format!("landfall {n}"));
            // Only Islands are in the library. A Storefront can bring in
            // another land without consuming another land play.
            let fetched = g
                .battlefield
                .iter()
                .filter(|&&c| {
                    g.obj(c).card.name == "Island" && g.obj(c).moved_from.is_some() && c != live
                })
                .count();
            for p in &g.players {
                let us = p.id == A;
                assert_eq!(p.lands_played, if us { n as u32 } else { 0 });
                let times = if us {
                    n + fetched - usize::from(replaced)
                } else {
                    0
                };
                let delta = if us { self.life } else { 0 };
                match self.effect {
                    Effect::Pump(x, y) => {
                        for &(id, power, toughness) in &initial {
                            if g.obj(id).controller != p.id {
                                continue;
                            }
                            let v = g.card_view(id);
                            assert_eq!(v.power, Some(power.unwrap() + x * times as i32));
                            assert_eq!(v.toughness, Some(toughness.unwrap() + y * times as i32));
                        }
                    }
                    Effect::Draw => {
                        assert_eq!(p.library.len(), 14 - times);
                        assert_eq!(p.life, 20 + delta + times as i32);
                    }
                    Effect::Life(amount) => assert_eq!(p.life, 20 + delta + times as i32 * amount),
                    Effect::Mill => {
                        let k = if us { 0 } else { 3 * n };
                        assert_eq!(p.library.len(), 14 - k);
                        assert_eq!(p.graveyard.len(), k);
                    }
                    Effect::Drain(amount) => assert_eq!(
                        p.life,
                        if us {
                            20 + delta
                        } else {
                            20 - amount * n as i32
                        }
                    ),
                    Effect::Token(name) => assert_eq!(
                        g.battlefield
                            .iter()
                            .filter(|&&id| {
                                let o = g.obj(id);
                                o.token
                                    && o.card.name == name
                                    && o.owner == p.id
                                    && o.controller == p.id
                            })
                            .count(),
                        times,
                        "landfall token seat {:?}",
                        p.id
                    ),
                }
            }
        }
        row["stage"] = json!("land limit");
        let spare = card(&g, "Forest");
        assert!(menu(&g, spare, row).is_none());
        // check_action only validates Cast and Activate. Submit the actual
        // PlayLand action as well as checking absence from the menu.
        assert!(payment::submit(
            &mut g,
            A,
            Action::PlayLand {
                card: spare,
                back: false
            }
        )
        .is_err());
    }
}
