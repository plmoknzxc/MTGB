//! Check zone changes independently of the SA move result, including the
//! controller of triggered abilities, whether a card changes identity, and
//! whether the affected cards really belong to the appropriate player's zone.
use super::*;
use mtg_engine::Zone;

type Name = &'static str;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Move {
    Destroy,
    Exile,
    Bounce,
    Top,
    Blink,
    Revive,
    Recover,
}

#[derive(Clone, Copy)]
struct Spell {
    name: Name,
    effect: Move,
    filter: Name,
}

// Restrict the expected result to unambiguous scripts. A spell that also
// grants life, chooses a second target, or has a mandatory additional cost
// needs a different oracle. Never infer legality by asking SA itself.
fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(" | ").find_map(|arg| arg.strip_prefix(key))
}

fn spell(name: Name, s: Name) -> Option<Spell> {
    if s.contains("ALTERNATE") || s.contains("AlternateMode:") {
        return None;
    }
    let mut lines = s.lines();
    lines.next()?;
    let mana = lines.next()?.strip_prefix("ManaCost:")?;
    if !mana
        .split_whitespace()
        .all(|p| matches!(p, "W" | "U" | "B" | "R" | "G") || p.parse::<u8>().is_ok_and(|n| n <= 10))
    {
        return None;
    }
    if !matches!(lines.next()?, "Types:Sorcery" | "Types:Instant") {
        return None;
    }
    let line = lines.next()?;
    let filter = field(line, "ValidTgts$ ")?;
    let mut args = line.split(" | ");
    let api = args.next()?;
    let effect = match (api, field(line, "Origin$ "), field(line, "Destination$ ")) {
        ("A:SP$ Destroy", None, None) => Move::Destroy,
        ("A:SP$ ChangeZone", Some("Battlefield"), Some("Hand")) => Move::Bounce,
        ("A:SP$ ChangeZone", Some("Battlefield"), Some("Library"))
            if field(line, "LibraryPosition$ ") == Some("0") =>
        {
            Move::Top
        }
        ("A:SP$ ChangeZone", Some("Battlefield"), Some("Exile"))
            if field(line, "SubAbility$ ") == Some("DBReturn") =>
        {
            Move::Blink
        }
        ("A:SP$ ChangeZone", Some("Battlefield"), Some("Exile")) => Move::Exile,
        ("A:SP$ ChangeZone", Some("Graveyard"), Some("Battlefield")) => Move::Revive,
        ("A:SP$ ChangeZone", Some("Graveyard"), Some("Hand")) => Move::Recover,
        _ => return None,
    };
    for arg in args {
        if !matches!(
            arg.split_once("$ ")?.0,
            "Origin"
                | "Destination"
                | "ValidTgts"
                | "TgtPrompt"
                | "TgtZone"
                | "LibraryPosition"
                | "SpellDescription"
                | "NoRegen"
        ) && !(effect == Move::Blink
            && matches!(arg, "RememberChanged$ True" | "SubAbility$ DBReturn"))
        {
            return None;
        }
    }
    if effect == Move::Blink {
        let sub = lines.next()?;
        if !sub.starts_with("SVar:DBReturn:DB$ ChangeZone | Defined$ Remembered | Origin$ Exile | Destination$ Battlefield | ")
            || !matches!(sub.split("Destination$ Battlefield | ").nth(1)?,"SubAbility$ DBCleanup"|"GainControl$ True | SubAbility$ DBCleanup")
            || lines.next()? != "SVar:DBCleanup:DB$ Cleanup | ClearRemembered$ True" {return None;}
    }
    if !lines.all(|l| l.starts_with("Oracle:") || l.starts_with("K:Flashback:") || l.is_empty()) {
        return None;
    }
    match filter {
        "Creature"
        | "Creature,Planeswalker"
        | "Creature,Vehicle"
        | "Creature,Enchantment"
        | "Permanent.nonLand"
        | "Permanent.nonToken"
        | "Permanent"
        | "Creature.YouOwn"
        | "Permanent.YouOwn"
        | "Creature.YouCtrl"
        | "Permanent.YouCtrl"
        | "Creature.powerGE4"
        | "Creature.powerLE2"
        | "Creature.powerLE3"
        | "Creature.toughnessGE4"
        | "Creature.withFlying"
        | "Creature.nonLegendary"
        | "Creature.nonArtifact"
        | "Creature.nonBlack"
        | "Creature.nonArtifact+nonBlack" => Some(Spell {
            name,
            filter,
            effect,
        }),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum When {
    Enters,
    Leaves,
    Dies,
}

#[derive(Clone, Copy, Default)]
struct Trigger {
    draw: usize,
    life: i32,
    when: Option<When>,
    token: Option<(Name, usize)>,
}

impl Trigger {
    fn count(self, enters: bool, leaves: bool, dies: bool) -> usize {
        usize::from(match self.when {
            Some(When::Enters) => enters,
            Some(When::Leaves) => leaves,
            Some(When::Dies) => dies,
            None => false,
        })
    }

    fn check_tokens(self, g: &Game, owner: PlayerId, times: usize) {
        if let Some((name, n)) = self.token {
            let tokens = g
                .battlefield
                .iter()
                .map(|&id| g.obj(id))
                .filter(|o| o.token && o.card.name == name)
                .collect::<Vec<_>>();
            assert_eq!(tokens.len(), n * times, "triggered token count");
            assert!(tokens
                .iter()
                .all(|o| o.owner == owner && o.controller == owner));
        }
    }
}

fn tokens(line: Name) -> Option<(Subject, usize)> {
    if !line.split(" | ").skip(1).all(|a| {
        a.starts_with("TokenScript$ ")
            || a.starts_with("TokenAmount$ ")
            || a.starts_with("SpellDescription$ ")
            || a == "TokenOwner$ You"
    }) {
        return None;
    }
    let n: usize = field(line, "TokenAmount$ ").unwrap_or("1").parse().ok()?;
    let spec = practice::token_by_key(field(line, "TokenScript$ ")?)?;
    if n == 0 || n > 10 || spec.script.contains("T:Mode$") {
        return None;
    }
    Some((
        subject(practice::token_object_name(&spec)?, spec.script)?,
        n,
    ))
}

#[derive(Clone, Copy)]
enum Maker {
    Copy(Name, bool),
    Tokens(Name, usize),
}

impl Maker {
    fn name(self) -> Name {
        match self {
            Self::Copy(n, _) | Self::Tokens(n, _) => n,
        }
    }
}

fn maker(name: Name, s: Name) -> Option<(Maker, Option<Subject>)> {
    let mut lines = s.lines().skip(1);
    let mana = lines.next()?.strip_prefix("ManaCost:")?;
    if !mana.split_whitespace().all(|p| {
        matches!(p, "W" | "U" | "B" | "R" | "G" | "GU") || p.parse::<u8>().is_ok_and(|n| n <= 10)
    }) || !matches!(lines.next()?, "Types:Instant" | "Types:Sorcery")
    {
        return None;
    }
    let line = lines.next()?;
    if !lines.all(|l| {
        l.starts_with("Oracle:")
            || l.starts_with("K:Flashback:")
            || matches!(l, "" | "K:Jump-start" | "K:Retrace")
    }) {
        return None;
    }
    match line.split(" | ").next()? {
        "A:SP$ Token" => {
            let (host, n) = tokens(line)?;
            Some((Maker::Tokens(name, n), Some(host)))
        }
        "A:SP$ CopyPermanent"
            if line.split(" | ").skip(1).all(|a| {
                a.starts_with("TgtPrompt$ ")
                    || a.starts_with("SpellDescription$ ")
                    || matches!(
                        a,
                        "ValidTgts$ Creature"
                            | "ValidTgts$ Creature.YouCtrl"
                            | "NumCopies$ 1"
                            | "AddKeywords$ Flying"
                            | "AddKeywords$ Haste"
                            | "AtEOT$ Exile"
                            | "NonLegendary$ True"
                    )
            }) =>
        {
            Some((
                Maker::Copy(name, field(line, "ValidTgts$ ")? == "Creature.YouCtrl"),
                None,
            ))
        }
        _ => None,
    }
}
#[derive(Clone, Copy)]
struct Subject {
    name: Name,
    power: i32,
    toughness: i32,
    black: bool,
    artifact: bool,
    legendary: bool,
    flying: bool,
    indestructible: bool,
    returns: i32,
    trigger: Trigger,
}

fn subject(name: Name, s: Name) -> Option<Subject> {
    let mut lines = s.lines();
    lines.next()?;
    let mana = lines.next()?.strip_prefix("ManaCost:")?;
    let mut ty = lines.next()?;
    if ty.starts_with("Colors:") {
        ty = lines.next()?;
    }
    let ty = ty.strip_prefix("Types:")?;
    if !ty.split_whitespace().any(|w| w == "Creature")
        || s.contains("ALTERNATE")
        || s.contains("AlternateMode:")
    {
        return None;
    }
    let (p, t) = lines.next()?.strip_prefix("PT:")?.split_once('/')?;
    let mut host = Subject {
        name,
        power: p.parse().ok()?,
        toughness: t.parse().ok()?,
        black: mana.contains('B'),
        artifact: ty.split_whitespace().any(|w| w == "Artifact"),
        legendary: ty.split_whitespace().any(|w| w == "Legendary"),
        flying: false,
        indestructible: false,
        returns: 0,
        trigger: Trigger::default(),
    };
    if host.toughness <= 0 {
        return None;
    }
    let mut effect = None;
    for line in lines {
        if line.starts_with("Oracle:") {
            break;
        }
        match line {
            "K:Indestructible" => host.indestructible = true,
            "K:Flying" => host.flying = true,
            "K:Persist" => host.returns = -1,
            "K:Undying" => host.returns = 1,
            "K:Deathtouch"
            | "K:Lifelink"
            | "K:Vigilance"
            | "K:Trample"
            | "K:Defender"
            | "K:Reach"
            | "K:First Strike"
            | "K:Double Strike"
            | "K:Haste"
            | "K:Flash"
            | "K:Menace"
            | "K:Infect"
            | "K:Wither"
            | "K:Horsemanship"
            | "K:Banding"
            | "K:Fear"
            | "K:Shadow"
            | "K:Exalted"
            | "K:Changeling"
            | "K:Convoke"
            | "K:CARDNAME can't block."
            | "K:CARDNAME can't block creatures without flying." => {}
            _ if [
                "K:Cycling:",
                "K:TypeCycling:",
                "K:Landwalk:",
                "K:Echo:",
                "K:Evoke:",
                "K:Morph:",
                "K:Bushido:",
                "K:Affinity:",
                "A:AB$ ",
            ]
            .iter()
            .any(|k| line.starts_with(k)) => {}
            _ if line.starts_with("T:Mode$ ChangesZone | ")
                && effect.is_none()
                && field(line, "ValidCard$ ") == Some("Card.Self")
                && line.split(" | ").all(|a| {
                    matches!(
                        a.split("$ ").next(),
                        Some(
                            "T:Mode"
                                | "Origin"
                                | "Destination"
                                | "ValidCard"
                                | "Execute"
                                | "TriggerDescription"
                        )
                    )
                }) =>
            {
                host.trigger.when = match (field(line, "Origin$ "), field(line, "Destination$ ")) {
                    (Some("Battlefield"), Some("Graveyard")) => Some(When::Dies),
                    (Some("Battlefield"), Some("Any")) => Some(When::Leaves),
                    (Some("Any"), Some("Battlefield")) => Some(When::Enters),
                    _ => return None,
                };
                effect = Some(field(line, "Execute$ ")?);
            }
            _ if line.starts_with("SVar:") => {}
            _ => return None,
        }
    }
    if host.returns < 0 && host.toughness == 1 {
        return None;
    }
    if let Some(label) = effect {
        let node = s.lines().find_map(|l| {
            l.strip_prefix("SVar:")?
                .strip_prefix(label)?
                .strip_prefix(":DB$ ")
        })?;
        let script = node.split(" | SubAbility$ ").next()?;
        match script.split(" | ").collect::<Vec<_>>().as_slice() {
            ["Draw"] | ["Draw", "Defined$ You"] => host.trigger.draw = 1,
            ["Draw", "Defined$ You", n] | ["Draw", n] => {
                host.trigger.draw = n.strip_prefix("NumCards$ ")?.parse().ok()?
            }
            ["GainLife", "Defined$ You", n] | ["GainLife", n] => {
                host.trigger.life = n.strip_prefix("LifeAmount$ ")?.parse().ok()?
            }
            ["LoseLife", "Defined$ You", n] | ["LoseLife", n] => {
                host.trigger.life = -n.strip_prefix("LifeAmount$ ")?.parse::<i32>().ok()?
            }
            ["Token", ..] => {
                let (token, n) = tokens(script)?;
                host.trigger.token = Some((token.name, n));
            }
            ["Investigate"] => host.trigger.token = Some(("Clue Token", 1)),
            _ => return None,
        }
        if node != script
            || host.trigger.draw > 3
            || host.trigger.life == 0 && host.trigger.draw == 0 && host.trigger.token.is_none()
        {
            return None;
        }
    }
    Some(host)
}

impl Subject {
    fn permits(self, s: Spell, own: bool) -> bool {
        match s.filter {
            "Creature.YouCtrl" | "Permanent.YouCtrl" | "Creature.YouOwn" | "Permanent.YouOwn" => {
                own
            }
            "Creature.powerGE4" => self.power >= 4,
            "Creature.powerLE2" => self.power <= 2,
            "Creature.powerLE3" => self.power <= 3,
            "Creature.toughnessGE4" => self.toughness >= 4,
            "Creature.withFlying" => self.flying,
            "Creature.nonArtifact" => !self.artifact,
            "Creature.nonLegendary" => !self.legendary,
            "Creature.nonBlack" => !self.black,
            "Creature.nonArtifact+nonBlack" => !self.black && !self.artifact,
            "Creature"
            | "Creature,Planeswalker"
            | "Creature,Vehicle"
            | "Creature,Enchantment"
            | "Permanent.nonLand"
            | "Permanent.nonToken"
            | "Permanent" => true,
            _ => unreachable!(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Case {
    host: Subject,
    own: bool,
    first: Spell,
    follow: Option<Spell>,
    replacement: Option<Name>,
    maker: Option<Maker>,
    observer: Option<Name>,
}

// Independent expectations for simultaneous departures. A creature that
// leaves at the same time must still witness deaths using last known info.
// "Other", "you control" and "each opponent" are distinct even on one board.
const OBSERVERS: &[Name] = &[
    "Zulaport Cutthroat",
    "Poison-Tip Archer",
    "Sultai Flayer",
    "Vindictive Vampire",
    "Grim Haruspex",
    "Midnight Reaper",
    "Moonlit Wake",
    "Moldervine Reclamation",
    "Dark Prophecy",
];

fn sweep(name: Name, s: Name) -> Option<Spell> {
    let mut lines = s.lines().skip(2);
    if !matches!(lines.next()?, "Types:Sorcery" | "Types:Instant") {
        return None;
    }
    let line = lines.next()?.split_once(" | SpellDescription$ ")?.0;
    if !lines.all(|l| l.starts_with("Oracle:") || l.is_empty()) {
        return None;
    }
    let effect = match line {
        "A:SP$ DestroyAll | ValidCards$ Creature"
        | "A:SP$ DestroyAll | ValidCards$ Creature | NoRegen$ True" => Move::Destroy,
        "A:SP$ ChangeZoneAll | ChangeType$ Creature | Origin$ Battlefield | Destination$ Hand" => {
            Move::Bounce
        }
        "A:SP$ ChangeZoneAll | ChangeType$ Creature | Origin$ Battlefield | Destination$ Exile" => {
            Move::Exile
        }
        _ => return None,
    };
    Some(Spell {
        name,
        effect,
        filter: "Creature",
    })
}

pub fn matrix() -> Vec<Case> {
    let mut subjects = vec![];
    let mut spells = vec![];
    let mut makers = vec![];
    let mut sweeps = vec![];
    for p in practice::CARDS {
        if let Some(host) = subject(p.name, p.script) {
            subjects.push(host);
        }
        if let Some(action) = spell(p.name, p.script) {
            spells.push(action);
        }
        if let Some(action) = maker(p.name, p.script) {
            makers.push(action);
        }
        if let Some(action) = sweep(p.name, p.script) {
            sweeps.push(action);
        }
    }
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    let kill = spells.iter().copied().find(|s| s.name == "Murder").unwrap();
    for (idx, host) in subjects.iter().copied().enumerate() {
        let mut add = |own, first, follow, replacement| {
            let c = Case {
                host,
                own,
                first,
                follow,
                replacement,
                maker: None,
                observer: None,
            };
            if seen.insert(c.key(2)) {
                out.push(c);
            }
        };
        let choose = |kind: Move, own: bool, legal: bool, offset: usize| {
            let pool = spells
                .iter()
                .filter(|&&s| s.effect == kind && host.permits(s, own) == legal)
                .copied()
                .collect::<Vec<_>>();
            assert!(
                !pool.is_empty(),
                "empty {:?} spell group for {} {own} {legal}",
                kind,
                host.name
            );
            pool[(idx + offset) % pool.len()]
        };
        let restricted = spells
            .iter()
            .filter(|&&s| {
                matches!(s.effect, Move::Destroy | Move::Exile) && !host.permits(s, false)
            })
            .collect::<Vec<_>>();
        let own = idx % 2 == 0;
        if !restricted.is_empty() {
            add(false, *restricted[idx % restricted.len()], None, None);
        }
        let kind = [
            Move::Destroy,
            Move::Bounce,
            Move::Top,
            Move::Exile,
            Move::Blink,
        ][idx % 5];
        add(own, choose(kind, own, true, 0), None, None);
        if host.returns != 0 || host.indestructible || host.trigger.when.is_some() {
            for own in [true, false] {
                for kind in [Move::Destroy, Move::Exile, Move::Blink, Move::Bounce] {
                    add(own, choose(kind, own, true, usize::from(own)), None, None);
                }
                for effect in ["Leyline of the Void", "Rest in Peace"] {
                    add(own, kill, None, Some(effect));
                }
            }
            if host.returns != 0 {
                add(own, kill, Some(kill), None);
                add(!own, kill, Some(choose(Move::Blink, !own, true, 0)), None);
            }
        }
        if host.returns == 0
            && !host.indestructible
            && (host.trigger.when.is_some() || idx % 3 == 0)
        {
            for kind in [Move::Recover, Move::Revive] {
                add(true, kill, Some(choose(kind, true, true, 0)), None);
            }
        }
    }
    // Each producer is exercised with all five ways a token might depart.
    // Rotate the copy sources, testing both our own and the last seat's
    // creatures, and explicitly include the death / re-entry boundaries.
    let removals = [
        "Murder",
        "Final Death",
        "Excommunicate",
        "Unsummon",
        "Cloudshift",
    ]
    .map(|n| spells.iter().copied().find(|s| s.name == n).unwrap());
    let mut add_token = |maker, host, own| {
        for first in removals {
            let c = Case {
                host,
                own,
                first,
                follow: None,
                replacement: None,
                maker: Some(maker),
                observer: None,
            };
            if seen.insert(c.key(2)) {
                out.push(c);
            }
        }
    };
    let mut copiers = vec![];
    for (maker, token) in makers {
        if let Some(host) = token {
            add_token(maker, host, true);
        } else {
            copiers.push(maker);
        }
    }
    let remote = copiers
        .iter()
        .copied()
        .filter(|c| matches!(c, Maker::Copy(_, false)))
        .collect::<Vec<_>>();
    for (i, host) in subjects.iter().copied().enumerate() {
        if !host.legendary
            && (host.trigger.when.is_some() || host.indestructible || host.returns != 0)
        {
            add_token(copiers[i % copiers.len()], host, true);
            add_token(remote[i % remote.len()], host, false);
        }
    }
    let destroys = sweeps
        .iter()
        .copied()
        .filter(|s| s.effect == Move::Destroy)
        .collect::<Vec<_>>();
    for (i, host) in subjects.iter().copied().enumerate() {
        let special = host.trigger.when.is_some() || host.returns != 0 || host.indestructible;
        if !special && i % 5 != 0 {
            continue;
        }
        let mut add = |first, observer| {
            let c = Case {
                host,
                own: false,
                first,
                follow: None,
                replacement: None,
                maker: None,
                observer: Some(observer),
            };
            if seen.insert(c.key(2)) {
                out.push(c);
            }
        };
        for first in sweeps.iter().copied().filter(|s| s.effect != Move::Destroy) {
            add(first, OBSERVERS[i % OBSERVERS.len()]);
        }
        for j in 0..if special { 3 } else { 1 } {
            add(
                destroys[(i + j) % destroys.len()],
                OBSERVERS[(i + 3 * j) % OBSERVERS.len()],
            );
        }
    }
    eprintln!(
        "zone {} subjects, {} spells, {} pairs",
        subjects.len(),
        spells.len(),
        out.len()
    );
    assert!(subjects.len() > 700 && spells.len() > 22 && out.len() > 1600);
    out
}

impl Case {
    pub fn family(&self) -> Name {
        if self.observer.is_some() {
            return "zone-sweep";
        }
        if let Some(maker) = self.maker {
            return match maker {
                Maker::Copy(..) => "zone-copy",
                Maker::Tokens(..) => "zone-token",
            };
        }
        if self.replacement.is_some() {
            return "zone-replacement";
        }
        if let Some(s) = self.follow {
            return match s.effect {
                Move::Recover => "zone-recover",
                Move::Revive => "zone-revive",
                _ => "zone-returns",
            };
        }
        if !self.host.permits(self.first, self.own) {
            return "zone-illegal";
        }
        match self.first.effect {
            Move::Destroy => "zone-destroy",
            Move::Exile => "zone-exile",
            Move::Top => "zone-top",
            Move::Bounce => "zone-bounce",
            Move::Blink => "zone-blink",
            _ => unreachable!(),
        }
    }
    pub fn key(&self, seats: usize) -> String {
        let mut key = format!(
            "{seats}|{}|{}|{}|{}",
            self.family(),
            self.host.name,
            self.own,
            self.first.name
        );
        if let Some(x) = self.follow {
            key.push('|');
            key.push_str(x.name);
        }
        if let Some(n) = self.replacement {
            key.push('|');
            key.push_str(n);
        }
        if let Some(maker) = self.maker {
            key.push('|');
            key.push_str(maker.name());
        }
        if let Some(n) = self.observer {
            key.push('|');
            key.push_str(n);
        }
        key
    }
    fn check_sweep(self, db: &mut CardDb, seats: usize, row: &mut Value, observer: Name) {
        let last = seats - 1;
        let host = self.host;
        let mut players =
            vec![json!({"life":20,"library":vec!["Island";8],"battlefield":[host.name]}); seats];
        players[0]["hand"] = json!([self.first.name]);
        players[last]["battlefield"] = json!([host.name, observer]);
        let scenario: scenario::Scenario = serde_json::from_value(
            json!({"name":"sweep","players":players,"start":{"turn":5,"active":0,"phase":"main1"}}),
        )
        .unwrap();
        let mut g: Game = scenario::build(db, &scenario).unwrap().into();
        for color in 0..6 {
            g.players[0]
                .pool
                .add_n(Mana::new(color, None, ManaVia::Effect), 6);
        }
        let previous = g.battlefield.clone();
        assert_eq!(previous.len(), seats + 1);
        cast(&mut g, self.first.name, &[], &[], row);
        row["stage"] = json!("simultaneous departures");
        let destroyed = self.first.effect == Move::Destroy;
        let dies = destroyed && !host.indestructible;
        let returns = dies && host.returns != 0;
        let enchantment = matches!(
            observer,
            "Moonlit Wake" | "Dark Prophecy" | "Moldervine Reclamation"
        );
        for old in previous {
            let witness = g.obj(old).card.name == observer;
            let owner = g.obj(old).owner;
            if (witness && enchantment) || (!witness && destroyed && host.indestructible) {
                assert!(g.battlefield.contains(&old));
                continue;
            }
            assert_eq!(g.obj(old).zone, Zone::Gone);
            let new = g.obj(old).moved_to.unwrap();
            let p = g.player(owner);
            assert_eq!(g.obj(new).owner, owner);
            match self.first.effect {
                Move::Destroy if !witness && returns => {
                    assert_eq!(g.obj(new).zone, Zone::Gone);
                    let live = g.obj(new).moved_to.unwrap();
                    assert!(g.battlefield.contains(&live));
                    assert_eq!(g.obj(live).controller, owner);
                    assert_eq!(
                        g.card_view(live).toughness,
                        Some(host.toughness + host.returns)
                    );
                }
                Move::Destroy => assert!(p.graveyard.contains(&new)),
                Move::Exile => assert!(p.exile.contains(&new)),
                Move::Bounce => assert!(p.hand.contains(&new)),
                _ => unreachable!(),
            }
        }
        row["stage"] = json!("last seat death triggers");
        let per = i32::from(dies);
        let all = per * seats as i32;
        let (life, draw, other) = if !destroyed {
            (0, 0, 0)
        } else {
            match observer {
                "Moonlit Wake" => (all, 0, 0),
                "Zulaport Cutthroat" => (1 + per, 0, -(1 + per)),
                "Poison-Tip Archer" => (0, 0, -all),
                "Sultai Flayer" => (4 + 4 * i32::from(dies && host.toughness >= 4), 0, 0),
                "Vindictive Vampire" => (per, 0, -per),
                "Grim Haruspex" => (0, per, 0),
                "Midnight Reaper" => (-(1 + per), 1 + per, 0),
                "Moldervine Reclamation" => (per, per, 0),
                "Dark Prophecy" => (-per, per, 0),
                _ => unreachable!(),
            }
        };
        let trigger = host.trigger;
        let times = trigger.count(returns, !destroyed || dies, dies);
        for p in &g.players {
            let observing = p.id.0 as usize == last;
            assert_eq!(
                p.life,
                20 + trigger.life * times as i32 + if observing { life } else { other },
                "life seat {:?}",
                p.id
            );
            assert_eq!(
                p.library.len(),
                8 - trigger.draw * times - if observing { draw as usize } else { 0 },
                "draw seat {:?}",
                p.id
            );
            if let Some((name, n)) = trigger.token {
                assert_eq!(
                    g.battlefield
                        .iter()
                        .filter(|&&c| {
                            let o = g.obj(c);
                            o.card.name == name && o.token && o.controller == p.id
                        })
                        .count(),
                    n * times,
                    "tokens seat {:?}",
                    p.id
                );
            }
        }
    }
    fn check_token(self, db: &mut CardDb, seats: usize, row: &mut Value, maker: Maker) {
        let (n, sources) = match maker {
            Maker::Copy(..) => (1, vec![self.host.name]),
            Maker::Tokens(_, n) => (n, vec![]),
        };
        let hand = [maker.name(), self.first.name];
        let mut g = if self.own {
            game(db, seats, &hand, &sources, &[])
        } else {
            game(db, seats, &hand, &[], &sources)
        };
        let original = g.battlefield.first().copied();
        let trigger = self.host.trigger;
        let mut times = trigger.count(true, false, false);
        cast(&mut g, maker.name(), original.as_slice(), &[], row);
        row["stage"] = json!("token identity");
        let tokens = g
            .battlefield
            .iter()
            .copied()
            .filter(|&c| g.obj(c).token && g.obj(c).card.name == self.host.name)
            .collect::<Vec<_>>();
        assert_eq!(tokens.len(), n, "token count");
        for &id in &tokens {
            assert_eq!(g.obj(id).controller, A);
            assert_eq!(g.obj(id).owner, A);
            assert_eq!(g.copied_permanent(id), original);
            let view = g.card_view(id);
            assert_eq!(view.power, Some(self.host.power));
            assert_eq!(view.toughness, Some(self.host.toughness));
        }
        trigger.check_tokens(&g, A, times);
        let id = *tokens.last().unwrap();
        let destroy = self.first.effect == Move::Destroy;
        let stays = destroy && self.host.indestructible;
        cast(&mut g, self.first.name, &[id], &[], row);
        row["stage"] = json!("token departure");
        times += trigger.count(false, !stays, destroy && !stays);
        trigger.check_tokens(&g, A, times);
        if let Some(source) = original {
            assert!(g.battlefield.contains(&source) && !g.obj(source).token);
            assert_eq!(
                g.obj(source).controller,
                if self.own {
                    A
                } else {
                    PlayerId((seats - 1) as u8)
                }
            );
        }
        for &token in &tokens {
            assert_eq!(g.battlefield.contains(&token), token != id || stays);
        }
        assert_eq!(
            g.battlefield
                .iter()
                .filter(|&&c| g.obj(c).token && g.obj(c).card.name == self.host.name)
                .count(),
            n - usize::from(!stays),
            "token reappeared"
        );
        for p in &g.players {
            assert!(
                p.library
                    .iter()
                    .chain(&p.exile)
                    .chain(&p.graveyard)
                    .chain(&p.hand)
                    .all(|&c| !g.obj(c).token),
                "token remained outside the battlefield"
            );
            let triggers = if p.id == A { times } else { 0 };
            assert_eq!(p.life, 20 + trigger.life * triggers as i32);
            assert_eq!(p.library.len(), 4 - trigger.draw * triggers);
        }
    }
    pub fn check(self, db: &mut CardDb, seats: usize, row: &mut Value) {
        if let Some(observer) = self.observer {
            return self.check_sweep(db, seats, row, observer);
        }
        if let Some(maker) = self.maker {
            return self.check_token(db, seats, row, maker);
        }
        let mut hand = vec![self.first.name];
        if let Some(second) = self.follow {
            hand.push(second.name);
        }
        let mut us = vec![];
        let mut them = vec![];
        if let Some(rep) = self.replacement {
            us.push(rep);
        }
        if self.own {
            us.push(self.host.name);
        } else {
            them.push(self.host.name);
        }
        let mut g = game(db, seats, &hand, &us, &them);
        let owner = if self.own {
            A
        } else {
            PlayerId((seats - 1) as u8)
        };
        let mut target = *g
            .battlefield
            .iter()
            .find(|&&c| g.obj(c).card.name == self.host.name)
            .unwrap();
        let mut lives: Vec<_> = g.players.iter().map(|p| p.life).collect();
        let mut libs: Vec<_> = g.players.iter().map(|p| p.library.len()).collect();
        let mut returned = false;
        let mut times = 0;
        for action in std::iter::once(self.first).chain(self.follow) {
            let effect = action.effect;
            let source = card(&g, action.name);
            let legal = self.host.permits(action, self.own);
            row["stage"] = json!(format!("legality {} {}", action.name, action.filter));
            let cmd = Action::cast(source, vec![Target::Object(target)]);
            assert_eq!(g.check_action(A, &cmd).is_ok(), legal, "engine legality");
            if !legal {
                assert!(
                    menu_cast(&g, source, &[target], &[], row).is_none(),
                    "menu offered illegal target"
                );
                assert!(
                    payment::submit(&mut g, A, cmd).is_err(),
                    "illegal target accepted"
                );
                assert!(g.player(A).hand.contains(&source));
                assert!(g.battlefield.contains(&target));
                return;
            }
            cast(&mut g, action.name, &[target], &[], row);
            let blocked = self.host.indestructible && effect == Move::Destroy;
            let replace = effect == Move::Destroy
                && matches!(
                    (self.replacement, self.own),
                    (Some("Rest in Peace"), _) | (Some("Leyline of the Void"), false)
                );
            let dies = effect == Move::Destroy && !blocked && !replace;
            let revive = dies && !returned && self.host.returns != 0;
            let enters = matches!(effect, Move::Blink | Move::Revive) || revive;
            let expected = match effect {
                Move::Destroy if blocked || revive => Zone::Battlefield,
                Move::Destroy if replace => Zone::Exile,
                Move::Destroy => Zone::Graveyard,
                Move::Bounce | Move::Recover => Zone::Hand,
                Move::Exile => Zone::Exile,
                Move::Top => Zone::Library,
                Move::Blink | Move::Revive => Zone::Battlefield,
            };
            let moves = if blocked {
                0
            } else if revive || effect == Move::Blink {
                2
            } else {
                1
            };
            for _ in 0..moves {
                let old = target;
                target = g.obj(old).moved_to.expect("missing successor");
                assert_ne!(target, old);
                assert_eq!(g.obj(old).zone, Zone::Gone);
                assert_eq!(g.obj(target).moved_from, Some(old));
            }
            let obj = g.obj(target);
            assert_eq!(obj.zone, expected);
            assert_eq!(obj.owner, owner);
            assert_eq!(obj.card.name, self.host.name);
            assert_eq!(
                g.battlefield.contains(&target),
                expected == Zone::Battlefield
            );
            if expected == Zone::Battlefield {
                assert_eq!(obj.controller, owner);
                let adjustment = if revive { self.host.returns } else { 0 };
                let view = g.card_view(target);
                assert_eq!(view.power, Some(self.host.power + adjustment));
                assert_eq!(view.toughness, Some(self.host.toughness + adjustment));
                assert_eq!(obj.damage, 0);
            }
            let trigger = self.host.trigger;
            if trigger.count(
                enters,
                matches!(
                    effect,
                    Move::Destroy | Move::Exile | Move::Bounce | Move::Top | Move::Blink
                ) && !blocked,
                dies,
            ) > 0
            {
                times += 1;
                lives[owner.0 as usize] += trigger.life;
                libs[owner.0 as usize] -= trigger.draw;
            }
            trigger.check_tokens(&g, owner, times);
            if expected == Zone::Library {
                libs[owner.0 as usize] += 1;
                assert_eq!(g.player(owner).library.last(), Some(&target));
            }
            for p in &g.players {
                assert_eq!(p.life, lives[p.id.0 as usize], "life seat {:?}", p.id);
                assert_eq!(
                    p.library.len(),
                    libs[p.id.0 as usize],
                    "library seat {:?}",
                    p.id
                );
                assert_eq!(
                    p.hand.contains(&target),
                    p.id == owner && expected == Zone::Hand
                );
                assert_eq!(
                    p.exile.contains(&target),
                    p.id == owner && expected == Zone::Exile
                );
                assert_eq!(
                    p.graveyard.contains(&target),
                    p.id == owner && expected == Zone::Graveyard
                );
            }
            returned = revive;
        }
    }
}
