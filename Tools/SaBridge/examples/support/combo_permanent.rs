//! Resolve permanent spells under another permanent's trigger, then target
//! the new object and return it to its owner. Do not assume the card in hand,
//! spell and permanent share an id. Activated abilities are not tested here.
use super::*;
use mtg_engine::Zone;
type Name = &'static str;

#[derive(Clone, Copy)]
pub struct Case {
    name: Name,
    creature: bool,
    observer: Name,
    shroud: bool,
    pt: Option<(i32, i32)>,
}

fn candidate(name: Name, script: Name) -> Option<Case> {
    let mut lines = script.lines();
    lines.next()?;
    let cost = lines.next()?.strip_prefix("ManaCost:")?;
    if cost.is_empty()
        || cost.split_whitespace().count() > 6
        || !cost.split_whitespace().all(|p| {
            matches!(p, "W" | "U" | "B" | "R" | "G" | "C") || p.parse::<u8>().is_ok_and(|v| v <= 12)
        })
    {
        return None;
    }
    let types = lines.next()?.strip_prefix("Types:")?;
    let has = |s| types.split_whitespace().any(|t| t == s);
    if has("Land")
        || has("Aura")
        || has("Saga")
        || has("Class")
        || has("Room")
        || !(has("Creature") || has("Artifact") || has("Enchantment") || has("Planeswalker"))
    {
        return None;
    }
    let creature = has("Creature");
    let mut pt = None;
    let mut shroud = false;
    for l in lines {
        if let Some(v) = l.strip_prefix("PT:") {
            let (p, t) = v.split_once('/')?;
            let t = t.parse::<i32>().ok()?;
            if t <= 0 {
                return None;
            }
            pt = Some((p.parse().ok()?, t));
        } else if let Some(k) = l.strip_prefix("K:") {
            if k == "Shroud" {
                shroud = true;
            } else if !matches!(
                k.split(':').next()?,
                "Flying"
                    | "Haste"
                    | "Trample"
                    | "First Strike"
                    | "Double Strike"
                    | "Vigilance"
                    | "Reach"
                    | "Menace"
                    | "Lifelink"
                    | "Indestructible"
                    | "Hexproof"
                    | "Deathtouch"
                    | "Defender"
                    | "Flash"
                    | "Prowess"
                    | "Equip"
                    | "Crew"
                    | "Ward"
                    | "Landwalk"
                    | "Partner"
                    | "Devoid"
                    | "Changeling"
                    | "Infect"
                    | "Toxic"
                    | "Fear"
                    | "Shadow"
                    | "Bushido"
                    | "Exalted"
                    | "Cumulative upkeep"
                    | "Echo"
                    | "Unblockable"
                    | "Skulk"
                    | "Flanking"
                    | "Poisonous"
                    | "Persist"
                    | "Undying"
                    | "Wither"
                    | "Annihilator"
                    | "Provoke"
                    | "TypeCycling"
                    | "Cycling"
                    | "Mountainwalk"
                    | "Swampwalk"
                    | "Islandwalk"
                    | "Forestwalk"
                    | "Plainswalk"
                    | "Horsemanship"
                    | "Banding"
                    | "Intimidate"
                    | "Training"
                    | "Afflict"
                    | "Unearth"
                    | "Ninjutsu"
                    | "Boast"
                    | "Encore"
                    | "Mentor"
                    | "Renown"
                    | "Melee"
                    | "Battle cry"
                    | "Outlast"
                    | "Madness"
                    | "Scavenge"
                    | "Embalm"
                    | "Eternalize"
            ) {
                return None;
            }
        } else if let Some(t) = l.strip_prefix("T:Mode$ ") {
            if !matches!(
                t.split(" | ").next()?,
                "Attacks"
                    | "Blocks"
                    | "AttacksOrBlocks"
                    | "AttackerBlocked"
                    | "AttackerUnblocked"
                    | "DamageDone"
                    | "Phase"
                    | "LifeLost"
                    | "Discarded"
                    | "Drawn"
                    | "BecomesTapped"
                    | "Untaps"
            ) {
                return None;
            }
        } else if let Some(t) = l.strip_prefix("S:Mode$ ") {
            if !matches!(
                t.split(" | ").next()?,
                "CantAttack"
                    | "CantBlock"
                    | "MustAttack"
                    | "MustBlock"
                    | "CantAttackUnless"
                    | "CantBlockBy"
            ) {
                return None;
            }
        } else if !["A:AB$ ", "SVar:", "Oracle:", "Loyalty:", "Colors:"]
            .iter()
            .any(|prefix| l.starts_with(prefix))
        {
            return None;
        }
    }
    if creature != pt.is_some() {
        return None;
    }
    let observer = if !creature {
        "Monastery Swiftspear"
    } else if name.len() % 2 == 0 {
        "Soul Warden"
    } else {
        "Essence Warden"
    };
    Some(Case {
        name,
        creature,
        observer,
        pt,
        shroud,
    })
}
pub fn matrix() -> Vec<Case> {
    let out: Vec<_> = practice::CARDS
        .iter()
        .filter_map(|c| candidate(c.name, c.script))
        .collect();
    assert!(!out.is_empty());
    out
}
impl Case {
    pub fn family(&self) -> &'static str {
        if self.shroud {
            "resolve-shroud"
        } else if self.creature {
            "resolve-life"
        } else {
            "resolve-prowess"
        }
    }
    pub fn key(&self, seats: usize) -> String {
        format!(
            "{seats}|{}|{}|{}|Disperse",
            self.family(),
            self.name,
            self.observer
        )
    }
    pub fn check(self, db: &mut CardDb, seats: usize, row: &mut Value) {
        let watch = [self.observer];
        let (us, them): (&[_], &[_]) = if self.creature {
            (&[], &watch)
        } else {
            (&watch, &[])
        };
        let mut g = game(db, seats, &[self.name, "Disperse"], us, them);
        let observer = g.battlefield[0];
        let id = card(&g, self.name);
        cast(&mut g, self.name, &[], &[], row);
        let stack = g.obj(id).moved_to.unwrap();
        let target = g.obj(stack).moved_to.expect("no permanent");
        assert_eq!(g.obj(target).zone, Zone::Battlefield);
        assert_eq!(g.obj(target).controller, A);
        assert_eq!(g.obj(target).card.name, self.name);
        if let Some((p, t)) = self.pt {
            let view = g.card_view(target);
            assert_eq!((view.power, view.toughness), (Some(p), Some(t)));
        } else {
            let view = g.card_view(observer);
            assert_eq!((view.power, view.toughness), (Some(2), Some(3)));
        }
        let life = |g: &Game| {
            for (j, p) in g.players.iter().enumerate() {
                assert_eq!(
                    p.life,
                    20 + i32::from(self.creature && j == seats - 1),
                    "life at seat {j}"
                )
            }
        };
        life(&g);
        if self.shroud {
            let spell = card(&g, "Disperse");
            assert!(g
                .check_action(A, &Action::cast(spell, vec![Target::Object(target)]))
                .is_err());
            assert!(menu_cast(&g, spell, &[target], &[], row).is_none());
            assert!(g.battlefield.contains(&target));
        } else {
            cast(&mut g, "Disperse", &[target], &[], row);
            let returned = g.obj(target).moved_to.unwrap();
            assert!(g.player(A).hand.contains(&returned));
            assert_eq!(g.obj(returned).card.name, self.name);
            assert_ne!(returned, id);
            assert!(!g.battlefield.contains(&target));
            if !self.creature {
                let view = g.card_view(observer);
                assert_eq!((view.power, view.toughness), (Some(3), Some(4)));
            }
            life(&g);
        }
    }
}
