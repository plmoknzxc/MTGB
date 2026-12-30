//! Creature Auras and Equipment, including re-equipping after the host leaves.
//! The expected modifiers come from a narrow grammar, not the game's layers.
use super::*;
use mtg_engine::card::Keyword;

#[derive(Clone, Copy, Default)]
struct Mod {
    name: &'static str,
    equip: bool,
    control: bool,
    power: i32,
    tough: i32,
    granted: &'static str,
}

fn mana(v: &str) -> bool {
    !v.is_empty()
        && v.chars()
            .all(|c| c.is_ascii_digit() || " WUBRG/".contains(c))
}

impl Mod {
    fn parse(p: &'static mtgb_sa::Printing) -> Option<Self> {
        let mut m = Self {
            name: p.name,
            ..Default::default()
        };
        let mut kind = None;
        let mut seen = false;
        let mut effect = None;
        for l in p.script.lines() {
            let (key, v) = l.split_once(':')?;
            match key {
                "Name" | "Oracle" => (),
                "Types" => {
                    kind = Some(match v {
                        "Artifact Equipment" | "Legendary Artifact Equipment" => true,
                        "Enchantment Aura" | "Legendary Enchantment Aura" => false,
                        _ => return None,
                    })
                }
                "ManaCost" if mana(v) => (),
                "K" if v == "Flash" || v.starts_with("Cycling:") => (),
                "K" if !seen => {
                    m.equip = match v {
                        "Enchant:Creature"
                        | "Enchant:Creature:creature"
                        | "Enchant:Creature,Vehicle"
                        | "Enchant:Artifact,Creature"
                        | "Enchant:Permanent" => false,
                        v if mana(v.strip_prefix("Equip:")?) => true,
                        _ => return None,
                    };
                    seen = true;
                }
                "S" if effect.is_none() => effect = Some(v.strip_prefix("Mode$ Continuous | ")?),
                _ => return None,
            }
        }
        if !seen || kind? != m.equip {
            return None;
        }
        let mut selector = false;
        for item in effect?.split('|') {
            let (k, v) = item.trim().split_once("$ ")?;
            match k {
                "Description" => (),
                "Affected"
                    if v == if m.equip {
                        "Creature.EquippedBy"
                    } else {
                        "Creature.EnchantedBy"
                    } =>
                {
                    selector = true
                }
                "AffectedDefined" if m.equip && v == "Equipped" => selector = true,
                "Affected" if selector && v == "Creature" => (),
                "AddPower" => m.power = v.parse().ok()?,
                "AddToughness" => m.tough = v.parse().ok()?,
                "GainControl" if !m.equip && v == "You" => m.control = true,
                "AddKeyword" if v.split(" & ").all(|s| Keyword::parse_simple(s).is_some()) => {
                    m.granted = v
                }
                _ => return None,
            }
        }
        (selector && (m.control || m.power != 0 || m.tough != 0 || !m.granted.is_empty()))
            .then_some(m)
    }
    fn has(self, k: &str) -> bool {
        self.granted.split(" & ").any(|v| v == k)
    }
}

#[derive(Clone, Copy)]
struct Host {
    name: &'static str,
    power: i32,
    tough: i32,
}

impl Host {
    fn parse(p: &'static mtgb_sa::Printing) -> Option<Self> {
        let mut pt = None;
        let mut creature = false;
        for l in p.script.lines() {
            let (key, v) = l.split_once(':')?;
            match key {
                "Name" | "Oracle" | "ManaCost" => (),
                "Types" if v.split_whitespace().any(|w| w == "Creature") => creature = true,
                "PT" => pt = Some(v.split_once('/')?),
                "K" if matches!(
                    v,
                    "Flying"
                        | "Reach"
                        | "Trample"
                        | "Vigilance"
                        | "First Strike"
                        | "Double Strike"
                        | "Deathtouch"
                        | "Menace"
                        | "Haste"
                        | "Indestructible"
                        | "Defender"
                        | "Lifelink"
                        | "Flash"
                        | "Fear"
                        | "Shadow"
                        | "Wither"
                        | "Infect"
                ) =>
                {
                    ()
                }
                _ => return None,
            }
        }
        let (pow, tough) = pt?;
        let h = Self {
            name: p.name,
            power: pow.parse().ok()?,
            tough: tough.parse().ok()?,
        };
        (creature && h.tough > 0 && h.name != "Grizzly Bears").then_some(h)
    }
    fn verify(self, g: &Game, id: ObjectId, mods: &[Mod]) {
        let view = g.card_view(id);
        assert_eq!(view.name, self.name);
        let mut expected = (self.power, self.tough);
        for m in mods {
            expected.0 += m.power;
            expected.1 += m.tough;
            for k in m.granted.split(" & ").filter(|s| !s.is_empty()) {
                let mut keyword = Keyword::parse_simple(k).unwrap();
                // Spectra Ward spares existing Auras, including itself.
                if m.name == "Spectra Ward" {
                    use mtg_engine::card::{
                        keyword::{ProtSpare, SpareWhat},
                        ValidExpr,
                    };
                    let Keyword::Protection(color) = keyword else {
                        panic!("expected protection")
                    };
                    let host = g
                        .battlefield
                        .iter()
                        .copied()
                        .find(|&o| g.obj(o).card.name == m.name)
                        .unwrap();
                    let spare = ProtSpare {
                        what: SpareWhat::Valid(ValidExpr::parse("Aura").unwrap()),
                        host: Some(host),
                    };
                    keyword = Keyword::ProtectionFrom(
                        ValidExpr::parse(&format!("Card.{}", color.word())).unwrap(),
                        Some(Box::new(spare)),
                    );
                }
                assert!(
                    view.keywords.contains(&keyword),
                    "missing {k} from {}: {:?}",
                    m.name,
                    view.keywords
                );
            }
        }
        if expected.1 <= 0 {
            assert!(!g.battlefield.contains(&id));
            assert!(g
                .player(view.owner)
                .graveyard
                .contains(&g.obj(id).moved_to.unwrap()));
        } else {
            assert!(g.battlefield.contains(&id));
            assert_eq!(
                (view.power, view.toughness),
                (Some(expected.0), Some(expected.1))
            );
            assert_eq!(
                view.controller,
                if mods.iter().any(|m| m.control) {
                    A
                } else {
                    view.owner
                }
            );
        }
    }
}
const BEAR: Host = Host {
    name: "Grizzly Bears",
    power: 2,
    tough: 2,
};

#[derive(Clone, Copy)]
pub struct Case {
    host: Host,
    effect: Mod,
    gear: Option<Mod>,
    enemy: bool,
}

pub fn matrix() -> Vec<Case> {
    let hosts = practice::CARDS
        .iter()
        .filter_map(Host::parse)
        .collect::<Vec<_>>();
    let (gear, auras): (Vec<_>, Vec<_>) = practice::CARDS
        .iter()
        .filter_map(Mod::parse)
        .partition(|m| m.equip);
    assert!(
        gear.len() > 40 && auras.len() > 75 && hosts.len() > 500,
        "role pool {} {} {}",
        gear.len(),
        auras.len(),
        hosts.len()
    );
    let mut rows = vec![];
    let mut keys = BTreeSet::new();
    let mut add = |host: Host, effect: Mod, gear: Option<Mod>, enemy: bool| {
        let c = Case {
            host,
            effect,
            gear,
            enemy,
        };
        if keys.insert(c.key(2)) {
            rows.push(c);
        }
    };
    // Every host has an interaction, every aura sees the last opponent, every
    // Equipment is tested alone and in combination where targeting permits.
    let all: Vec<_> = auras.iter().chain(&gear).copied().collect();
    for (i, &host) in hosts.iter().enumerate() {
        let m = all[i % all.len()];
        add(host, m, None, m.control || (!m.equip && i % 2 == 1));
    }
    let large = *hosts.iter().find(|h| h.tough >= 7).unwrap();
    for (i, &m) in auras.iter().enumerate() {
        add(large, m, None, true);
        if m.tough < 0 {
            add(*hosts.iter().find(|h| h.tough == 1).unwrap(), m, None, true);
        }
        if !m.control {
            add(large, m, None, false);
        }
        if !m.control {
            let e = gear[i % gear.len()];
            if !e.has("Shroud") {
                add(large, m, Some(e), false);
            }
        }
    }
    for (i, &m) in gear.iter().enumerate() {
        add(large, m, None, false);
        if !m.has("Shroud") {
            add(
                hosts[i % hosts.len()],
                *auras
                    .iter()
                    .cycle()
                    .skip(i)
                    .find(|m| !m.control && m.tough >= 0)
                    .unwrap(),
                Some(m),
                false,
            );
        }
    }
    rows
}

// Follow the actual activation and targeting menus. A submitted equip action
// must name our Equipment and exactly one creature we currently control.
fn equip(g: &mut Game, id: ObjectId, host: ObjectId, row: &mut Value) {
    row["stage"] = json!("equip target menu");
    let mut sel = Selection::default();
    let key = format!("card:{}", id.0 + 1);
    let mut path = vec![key.clone()];
    let mut answer = practice::menu(g, &sel, false)
        .unwrap()
        .choices
        .into_iter()
        .find(|c| c.key == key)
        .expect("missing equipment button")
        .answer;
    for _ in 0..5 {
        match answer {
            Answer::Submit(a @ Action::Activate { source, .. }) => {
                assert_eq!(source, id);
                if let Action::Activate { ref choices, .. } = a {
                    assert_eq!(choices.targets, vec![vec![Target::Object(host)]]);
                }
                row["paths"].as_array_mut().unwrap().push(json!(path));
                send(g, a);
                settle(g);
                assert_eq!(g.obj(id).attached_to, Some(host));
                return;
            }
            Answer::PermanentMenu(Some(i)) => sel.permanent = Some(i),
            Answer::AimLoyalty(i, n) => {
                sel = Selection {
                    aiming: Some((i, false)),
                    loyalty_index: Some(n),
                    ..Default::default()
                }
            }
            Answer::Aim(i, alt) => sel.aiming = Some((i, alt)),
            Answer::Pay(a) => sel.payment = Some(a),
            _ => panic!("unexpected equip path {path:?}"),
        };
        let menu = practice::menu(g, &sel, false).unwrap();
        let mut selected = None;
        for c in menu.choices {
            let ok = match &c.answer {
                Answer::Submit(Action::Activate {
                    source, choices, ..
                }) if *source == id => {
                    let targets = choices
                        .targets
                        .iter()
                        .flatten()
                        .copied()
                        .collect::<Vec<_>>();
                    let [Target::Object(t)] = targets.as_slice() else {
                        panic!("invalid equip target list {targets:?}")
                    };
                    assert_eq!(
                        g.card_view(*t).controller,
                        A,
                        "equipment menu includes foreign creature"
                    );
                    *t == host
                }
                Answer::Aim(i, _) | Answer::AimLoyalty(i, _) => *i == id,
                Answer::Pay(_) => true,
                _ => false,
            };
            if ok {
                selected = Some(c);
            }
        }
        let c = selected
            .unwrap_or_else(|| panic!("missing equip target {host:?} from {path:?} {}", menu.kind));
        path.push(c.key);
        answer = c.answer;
    }
    panic!("equip stalled");
}

// Follow hand -> stack -> battlefield, keeping the battlefield identity even
// if a state-based action immediately moves it to its owner's graveyard.
fn resolved(g: &Game, card: ObjectId) -> ObjectId {
    let stack = g.obj(card).moved_to.unwrap();
    g.obj(stack).moved_to.expect("spell did not resolve")
}

impl Case {
    pub fn family(&self) -> &'static str {
        if self.gear.is_some() {
            "attachmentLayers"
        } else if self.effect.equip {
            "attachmentEquip"
        } else if self.effect.control {
            "attachmentControl"
        } else if self.host.tough + self.effect.tough <= 0 {
            "attachmentLethal"
        } else {
            "attachmentAura"
        }
    }
    pub fn key(&self, seats: usize) -> String {
        let mut s = format!(
            "{seats}|{}|{}|{}|{}",
            self.family(),
            self.host.name,
            self.effect.name,
            if self.enemy { "opponent" } else { "own" }
        );
        if let Some(e) = self.gear {
            s.push('|');
            s.push_str(e.name);
        }
        s
    }
    pub fn check(self, db: &mut CardDb, seats: usize, row: &mut Value) {
        let m = self.effect;
        let owner = if self.enemy {
            PlayerId((seats - 1) as u8)
        } else {
            A
        };
        let own = if self.enemy {
            BEAR.name
        } else {
            self.host.name
        };
        let them = if self.enemy {
            self.host.name
        } else {
            BEAR.name
        };
        let mut hand = vec![
            m.name,
            if m.control {
                "Disenchant"
            } else {
                "Evacuation"
            },
        ];
        if self.gear.is_some() || m.equip {
            hand.push(BEAR.name);
        }
        if let Some(e) = self.gear {
            hand.push(e.name);
        }
        let mut g = game(db, seats, &hand, &[own], &[them]);
        let host = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == self.host.name)
            .unwrap();
        let other = *g
            .battlefield
            .iter()
            .find(|&&id| g.obj(id).card.name == BEAR.name)
            .unwrap();
        let mut mods = vec![];
        self.host.verify(&g, host, &mods);
        assert_eq!(g.obj(host).owner, owner);
        let mut gear = None;
        let mut aura = None;
        for e in self.gear.into_iter().chain([m]) {
            let spell = card(&g, e.name);
            if e.equip {
                cast(&mut g, e.name, &[], &[], row);
                let id = resolved(&g, spell);
                assert!(g.battlefield.contains(&id));
                assert_eq!(g.obj(id).attached_to, None);
                equip(&mut g, id, host, row);
                gear = Some((id, e));
            } else {
                cast(&mut g, e.name, &[host], &[], row);
                let id = resolved(&g, spell);
                if g.battlefield.contains(&host) {
                    assert!(g.battlefield.contains(&id));
                    assert_eq!(g.obj(id).attached_to, Some(host));
                }
                aura = Some(id);
            }
            mods.push(e);
            row["stage"] = json!("attached creature and unaffected opponent");
            self.host.verify(&g, host, &mods);
            BEAR.verify(&g, other, &[]);
        }
        if m.control {
            cast(&mut g, "Disenchant", &[aura.unwrap()], &[], row);
            self.host.verify(&g, host, &[]);
            assert_eq!(g.card_view(host).controller, owner);
        } else if g.battlefield.contains(&host) {
            cast(&mut g, "Evacuation", &[], &[], row);
            assert!(g
                .player(owner)
                .hand
                .contains(&g.obj(host).moved_to.unwrap()));
            assert!(!g.battlefield.contains(&host));
        }
        if let Some(id) = aura {
            row["stage"] = json!("aura moved to owner's graveyard");
            assert!(!g.battlefield.contains(&id));
            assert!(g.player(A).graveyard.contains(&g.obj(id).moved_to.unwrap()));
        }
        if let Some((id, e)) = gear {
            row["stage"] = json!("equipment survives unattached");
            assert!(g.battlefield.contains(&id));
            assert_eq!(g.obj(id).attached_to, None);
            // The old object cannot be reused. Cast another body and re-equip
            // an actual new battlefield identity through the same menu.
            {
                // Cast a separate bear from a deterministic spare instead of
                // requiring arbitrary host costs or casting restrictions.
                let card = card(&g, BEAR.name);
                cast(&mut g, BEAR.name, &[], &[], row);
                let replacement = resolved(&g, card);
                assert_ne!(host, replacement);
                BEAR.verify(&g, replacement, &[]);
                equip(&mut g, id, replacement, row);
                BEAR.verify(&g, replacement, &[e]);
            }
        }
    }
}
