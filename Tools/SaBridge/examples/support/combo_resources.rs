//! Build cross-card mana, cost and cast/entry trigger checks from the script catalog.
//! Derive the price from printed pips and simple modifiers, independently of SA's
//! auto-payer. Never use an accepted payment as the expected price.
use super::*;

type Name = &'static str;
const PIPS: &str = "WUBRGC";

#[derive(Clone, Copy)]
struct Spell {
    name: Name,
    types: Name,
    generic: u32,
    mana: [u32; 6],
    draw: u32,
    gain: i32,
    creature: bool,
}
#[derive(Clone, Copy)]
struct Modifier {
    name: Name,
    filter: Name,
    amount: i32,
    personal: bool,
}
#[derive(Clone, Copy)]
struct Producer {
    script: Name,
    drain: i32,
    pain: i32,
    input: u32,
    flexible: bool,
    name: Name,
    mana: [u32; 6],
}
#[derive(Clone, Copy)]
struct Trigger {
    name: Name,
    filter: Name,
    gain: i32,
    drain: i32,
    draw: u32,
    enters: bool,
}

#[derive(Clone, Copy)]
pub struct Case {
    spell: Spell,
    source: Option<Producer>,
    manual: bool,
    tax: Option<Modifier>,
    reduction: Option<Modifier>,
    trigger: Option<Trigger>,
    opposing: bool,
}

fn field(line: Name, tag: &str) -> Option<Name> {
    line.split(" | ").find_map(|v| v.strip_prefix(tag))
}

fn exactly_one(script: Name, prefix: &str) -> Option<Name> {
    let mut lines = script.lines().filter(|s| s.starts_with(prefix));
    let line = lines.next()?;
    lines.next().is_none().then_some(line)
}

fn pip(s: &str) -> Option<usize> {
    (s.len() == 1).then(|| PIPS.find(s)).flatten()
}

fn vanilla_ability(line: &str) -> bool {
    matches!(
        line,
        "K:Flying"
            | "K:Trample"
            | "K:Vigilance"
            | "K:Haste"
            | "K:First Strike"
            | "K:Reach"
            | "K:Lifelink"
            | "K:Deathtouch"
            | "K:Defender"
            | "K:Flash"
            | "K:Menace"
            | "K:Prowess"
            | "K:Hexproof"
            | "K:Double Strike"
            | "K:Shroud"
            | "K:Banding"
            | "K:Infect"
            | "K:Exalted"
            | "K:Changeling"
            | "K:Horsemanship"
            | "K:Fear"
            | "K:Wither"
            | "K:Indestructible"
            | "K:Shadow"
            | "K:Intimidate"
            | "K:Flanking"
            | "K:Battle Cry"
            | "K:CARDNAME can't block."
            | "K:Skulk"
            | "K:Bushido:1"
    ) || line.starts_with("K:Protection from ")
        || line.starts_with("K:Landwalk:")
}

fn spell(name: Name, s: Name) -> Option<Spell> {
    let types = exactly_one(s, "Types:")?.strip_prefix("Types:")?;
    let creature = types.split_whitespace().any(|t| t == "Creature");
    let mut sp = Spell {
        name,
        types,
        creature,
        draw: 0,
        gain: 0,
        generic: 0,
        mana: [0; 6],
    };
    for v in exactly_one(s, "ManaCost:")?
        .strip_prefix("ManaCost:")?
        .split_whitespace()
    {
        if let Some(i) = pip(v) {
            sp.mana[i] += 1;
        } else {
            sp.generic = v.parse().ok()?;
        }
    }
    if creature {
        let (p, t) = exactly_one(s, "PT:")?
            .strip_prefix("PT:")?
            .split_once('/')?;
        p.parse::<i32>().ok()?;
        if t.parse::<u32>().ok()? == 0 {
            return None;
        }
    } else {
        if !types
            .split_whitespace()
            .any(|t| matches!(t, "Instant" | "Sorcery"))
        {
            return None;
        }
        let a = exactly_one(s, "A:SP$ ")?;
        if !a
            .split(" | ")
            .take_while(|l| !l.starts_with("SpellDescription$ "))
            .all(|f| {
                matches!(f, "A:SP$ Draw" | "A:SP$ GainLife" | "Defined$ You")
                    || f.starts_with("NumCards$ ")
                    || f.starts_with("LifeAmount$ ")
            })
        {
            return None;
        }
        if a.starts_with("A:SP$ Draw | ") {
            sp.draw = field(a, "NumCards$ ")?.parse().ok()?;
            if !(1..=3).contains(&sp.draw) {
                return None;
            }
        } else if a.starts_with("A:SP$ GainLife | ") {
            sp.gain = field(a, "LifeAmount$ ")?.parse().ok()?;
        } else {
            return None;
        }
    }
    if !s.lines().all(|l| {
        l.is_empty()
            || matches!(
                l.split(':').next(),
                Some("Name" | "Types" | "ManaCost" | "PT" | "Oracle")
            )
            || creature && vanilla_ability(l)
            || !creature && l.starts_with("A:SP$ ")
    }) {
        return None;
    }
    Some(sp)
}

fn producer(name: Name, s: Name) -> Option<Producer> {
    // Already on the battlefield. Ignore unrelated entry effects, but model
    // mana-triggered damage and life costs, and exclude unknown riders.
    let mut p = Producer {
        script: s,
        name,
        mana: [0; 6],
        drain: 0,
        pain: 0,
        input: 0,
        flexible: false,
    };
    for line in s.lines() {
        if line.starts_with("S:")
            || line.starts_with("R:") && !line.contains("Destination$ Battlefield")
            || line.starts_with("K:")
                && !vanilla_ability(line)
                && !line.starts_with("K:etbCounter:")
        {
            return None;
        }
        if !line.starts_with("T:")
            || line.contains("Mode$ ChangesZone") && line.contains("ValidCard$ Card.Self")
        {
            continue;
        }
        if !line.starts_with("T:Mode$ Taps") || !line.contains("ValidCard$ Card.Self") {
            return None;
        }
        let effect = exactly_one(s, &format!("SVar:{}:", field(line, "Execute$ ")?))?;
        let n = field(effect, "NumDmg$ ")?.parse::<i32>().ok()?;
        match field(effect, "Defined$ ")? {
            "You" => p.pain += n,
            "Player.Opponent" => p.drain += n,
            _ => return None,
        }
    }
    let mut best = None;
    for a in s.lines().filter(|l| l.starts_with("A:AB$ Mana | ")) {
        let mut branch = p;
        match field(a, "Cost$ ")? {
            "T" => (),
            "1 T" => branch.input = 1,
            "T PayLife<1>" => branch.pain += 1,
            _ => continue,
        }
        if !a
            .split(" | ")
            .skip(1)
            .take_while(|f| !f.starts_with("SpellDescription$ "))
            .all(|v| {
                ["Amount$ ", "Produced$ ", "Cost$ ", "SubAbility$ "]
                    .iter()
                    .any(|t| v.starts_with(t))
            })
        {
            continue;
        }
        if let Some(sub) = field(a, "SubAbility$ ") {
            let effect = exactly_one(
                s,
                &format!("SVar:{sub}:DB$ DealDamage | Defined$ You | NumDmg$ "),
            )?;
            branch.pain += field(effect, "NumDmg$ ")?.parse::<i32>().ok()?;
        }
        let amount = field(a, "Amount$ ").unwrap_or("1").parse::<u32>().ok()?;
        let words = field(a, "Produced$ ")?;
        let colors = if words == "Any" {
            Some("W U B R G")
        } else {
            words.strip_prefix("Combo ")
        };
        if let Some(list) = colors {
            if amount != 1 {
                continue;
            }
            let count = list.split_whitespace().count();
            let slot = name
                .bytes()
                .map(usize::from)
                .sum::<usize>()
                .checked_rem(count)?;
            let word = list.split_whitespace().nth(slot)?;
            branch.mana[pip(word)?] = 1;
            branch.flexible = true;
        } else {
            for word in words.split_whitespace() {
                branch.mana[pip(word)?] += amount;
            }
        }
        if !(1..=3).contains(&branch.mana.iter().sum::<u32>()) {
            continue;
        }
        if branch.flexible || branch.input > 0 {
            return Some(branch);
        }
        best = Some(branch);
    }
    if best.is_none() && !s.contains("A:AB$ Mana") {
        // Basic land subtypes confer their own mana abilities.
        let types = exactly_one(s, "Types:")?;
        if !types.contains("Land") {
            return None;
        }
        let basics: Vec<_> = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
            .iter()
            .enumerate()
            .filter(|(_, t)| types.split_whitespace().any(|w| w == **t))
            .map(|(i, _)| i)
            .collect();
        if !basics.is_empty() {
            p.mana[basics[name.len() % basics.len()]] = 1;
            p.flexible = basics.len() > 1;
            return Some(p);
        }
    }
    best
}

fn activate(g: &mut Game, id: ObjectId, mana: [u32; 6], row: &mut Value) {
    let key = format!("card:{}", id.0 + 1);
    let choice = practice::menu(g, &Selection::default(), false)
        .unwrap()
        .choices
        .into_iter()
        .find(|c| c.key == key)
        .expect("inactive source");
    let choices = if matches!(choice.answer, Answer::PermanentMenu(Some(o)) if o==id) {
        practice::menu(
            g,
            &Selection {
                permanent: Some(id),
                ..Default::default()
            },
            false,
        )
        .unwrap()
        .choices
    } else {
        vec![choice]
    };
    for c in choices {
        if let Answer::Submit(a @ Action::ActivateMana { source, .. }) = c.answer {
            if source != id {
                continue;
            }
            let mut trial = g.clone();
            payment::submit(&mut trial, A, a.clone()).unwrap();
            if trial.player(A).pool.counts() != mana {
                continue;
            }
            let path = if c.key == key {
                vec![key]
            } else {
                vec![key, c.key]
            };
            row["paths"].as_array_mut().unwrap().push(json!(path));
            send(g, a);
            return;
        }
    }
    panic!("no mana menu route to {mana:?}")
}

fn modifier(name: Name, s: Name) -> Option<Modifier> {
    let line = exactly_one(s, "S:Mode$ ")?;
    if s.lines()
        .any(|l| l.starts_with("T:") || l.starts_with("A:") || l.starts_with("R:"))
    {
        return None;
    }
    let sign = match line.split(" | ").next()? {
        "S:Mode$ RaiseCost" => 1,
        "S:Mode$ ReduceCost" => -1,
        _ => return None,
    };
    let filter = field(line, "ValidCard$ ")?;
    if !matches!(
        filter,
        "Card"
            | "Creature"
            | "Card.nonCreature"
            | "Instant,Sorcery"
            | "Artifact"
            | "Card.Red"
            | "Card.White"
            | "Card.Blue"
            | "Card.Black"
            | "Card.Green"
    ) {
        return None;
    }
    if field(line, "Type$ ") != Some("Spell")
        || !line
            .split(" | ")
            .skip(1)
            .take_while(|v| !v.starts_with("Description$ "))
            .all(|v| {
                matches!(
                    v,
                    "Type$ Spell"
                        | "Activator$ You"
                        | "Activator$ Player"
                        | "Amount$ 1"
                        | "Amount$ 2"
                ) || v.starts_with("ValidCard$ ")
            })
    {
        return None;
    }
    Some(Modifier {
        name,
        filter,
        amount: sign * field(line, "Amount$ ")?.parse::<i32>().ok()?,
        personal: field(line, "Activator$ ") == Some("You"),
    })
}

fn trigger(name: Name, s: Name) -> Option<Trigger> {
    let line = exactly_one(s, "T:Mode$ ")?;
    if s.lines()
        .any(|l| l.starts_with("S:") || l.starts_with("R:") || l.starts_with("A:AB$ Mana"))
    {
        return None;
    }
    let enters = line
        .starts_with("T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ ");
    if !(enters
        || line.starts_with("T:Mode$ SpellCast | ValidCard$ ")
            && line.contains("ValidActivatingPlayer$ You"))
    {
        return None;
    }
    let filter = field(line, "ValidCard$ ")?;
    if !matches!(
        filter,
        "Creature.Other+YouCtrl"
            | "Creature.Other"
            | "Creature.YouCtrl"
            | "Creature"
            | "Instant,Sorcery"
            | "Card.nonCreature"
            | "Artifact"
    ) {
        return None;
    }
    if !line
        .split(" | ")
        .skip(1)
        .take_while(|v| !v.starts_with("TriggerDescription$ "))
        .all(|v| {
            matches!(
                v,
                "Origin$ Any"
                    | "Destination$ Battlefield"
                    | "TriggerZones$ Battlefield"
                    | "ValidActivatingPlayer$ You"
            ) || v.starts_with("ValidCard$ ")
                || v.starts_with("Execute$ ")
        })
    {
        return None;
    }
    let effect = exactly_one(s, &format!("SVar:{}:", field(line, "Execute$ ")?))?
        .splitn(3, ':')
        .nth(2)?;
    if effect.split(" | ").count() != 3 {
        return None;
    }
    let mut t = Trigger {
        name,
        filter,
        enters,
        gain: 0,
        draw: 0,
        drain: 0,
    };
    match (effect.split(" | ").next()?, field(effect, "Defined$ ")?) {
        ("DB$ GainLife", "You") => t.gain = field(effect, "LifeAmount$ ")?.parse().ok()?,
        ("DB$ LoseLife", "You") => t.gain = -field(effect, "LifeAmount$ ")?.parse::<i32>().ok()?,
        ("DB$ Draw", "You") => t.draw = field(effect, "NumCards$ ")?.parse().ok()?,
        ("DB$ DealDamage", "Player.Opponent") => {
            t.drain = field(effect, "NumDmg$ ")?.parse().ok()?
        }
        ("DB$ LoseLife", "Player.Opponent") => {
            t.drain = field(effect, "LifeAmount$ ")?.parse().ok()?
        }
        _ => return None,
    };
    Some(t)
}

fn eligible(filter: Name, sp: Spell) -> bool {
    match filter {
        "Card" => true,
        "Creature" | "Creature.Other" | "Creature.Other+YouCtrl" | "Creature.YouCtrl" => {
            sp.creature
        }
        "Card.nonCreature" | "Instant,Sorcery" => !sp.creature,
        "Artifact" => sp.types.split_whitespace().any(|v| v == "Artifact"),
        _ => [
            "Card.White",
            "Card.Blue",
            "Card.Black",
            "Card.Red",
            "Card.Green",
        ]
        .iter()
        .position(|&v| v == filter)
        .is_some_and(|c| sp.mana[c] > 0),
    }
}

fn cost(c: Case) -> [u32; 6] {
    let mut p = c.spell.mana;
    let extra = c.tax.map_or(0, |m| m.amount);
    let less = c.reduction.map_or(0, |m| {
        if c.opposing && m.personal {
            0
        } else {
            m.amount
        }
    });
    p[5] += (c.spell.generic as i32 + extra + less).max(0) as u32;
    p
}

fn without_yield(sp: Spell, prod: Producer) -> Option<[u32; 6]> {
    // Use a matching colored pip first, then an unrestricted generic slot.
    let mut remainder = sp.mana;
    let mut generic = sp.generic;
    for (i, &n) in prod.mana.iter().enumerate() {
        generic = generic.checked_sub(n.saturating_sub(remainder[i]))?;
        remainder[i] = remainder[i].saturating_sub(n);
    }
    remainder[5] += generic;
    Some(remainder)
}

// A second sacrifice ability can remain live even when the producer is
// tapped. A tap-and-sacrifice or exert route may also have a larger yield.
// Check whether it independently covers all the pips of this cast.
fn reserve(c: Case, mut pool: [u32; 6]) -> Option<&'static str> {
    let prod = c.source?;
    for a in prod.script.lines().filter(|l| l.starts_with("A:AB$ ")) {
        let mut extra = [0; 6];
        let kind = match field(a, "Cost$ ") {
            Some("Sac<1/CARDNAME>") if c.manual => "sacrifice",
            Some("T Sac<1/CARDNAME>") if !c.manual => "sacrifice",
            Some("T Exert<1/CARDNAME>") if !c.manual && a.starts_with("A:AB$ ChooseColor | ") => {
                "exert"
            }
            _ => continue,
        };
        if kind == "exert" {
            let effect = exactly_one(
                prod.script,
                &format!(
                    "SVar:{}:DB$ Mana | Produced$ Chosen | ",
                    field(a, "SubAbility$ ")?
                ),
            )?;
            extra[prod.mana.iter().position(|n| *n > 0)?] =
                field(effect, "Amount$ ")?.parse().ok()?;
        } else {
            let amount = field(a, "Amount$ ").unwrap_or("1").parse::<u32>().ok()?;
            for w in field(a, "Produced$ ")?.split_whitespace() {
                extra[pip(w)?] += amount;
            }
        }
        for i in 0..6 {
            pool[i] += extra[i];
        }
        if pool.iter().zip(c.spell.mana).all(|(&v, n)| v >= n)
            && pool.iter().sum::<u32>() >= cost(c).iter().sum::<u32>()
        {
            return Some(kind);
        }
    }
    None
}

pub fn matrix() -> Vec<Case> {
    let mut spells = vec![];
    let mut sources = vec![];
    let mut taxes = vec![];
    let mut reductions = vec![];
    let mut triggers = vec![];
    for p in practice::CARDS {
        let (n, s) = (p.name, p.script);
        if s.contains("ALTERNATE") || s.contains("AlternateMode:") || n.contains('|') {
            continue;
        }
        if let Some(x) = spell(n, s) {
            spells.push(x);
        }
        if let Some(x) = producer(n, s) {
            sources.push(x);
        }
        if let Some(x) = modifier(n, s) {
            if x.amount > 0 {
                taxes.push(x)
            } else {
                reductions.push(x)
            }
        }
        if let Some(x) = trigger(n, s) {
            triggers.push(x);
        }
    }
    eprintln!(
        "resource roles {} spells, {} producers, {} reductions, {} taxes, {} triggers",
        spells.len(),
        sources.len(),
        reductions.len(),
        taxes.len(),
        triggers.len()
    );
    assert!(
        spells.len() > 500
            && sources.len() > 100
            && reductions.len() > 5
            && taxes.len() > 2
            && triggers.len() > 3
    );
    let mut out = vec![];
    let empty = |spell| Case {
        spell,
        source: None,
        tax: None,
        reduction: None,
        trigger: None,
        manual: false,
        opposing: false,
    };
    // Exercise every discovered producer with a spell it can actually help
    // pay for. Favor matching colored costs and use a deterministic fallback.
    for (i, &source) in sources.iter().enumerate() {
        let mut best = None;
        let mut best_count = 0;
        for &s in spells
            .iter()
            .cycle()
            .skip(i % spells.len())
            .take(spells.len())
        {
            if source.name == s.name || without_yield(s, source).is_none() {
                continue;
            }
            let count: u32 = source.mana.iter().zip(s.mana).map(|(&n, p)| p.min(n)).sum();
            if best.is_none() || count > best_count {
                best = Some(s);
                best_count = count;
            }
            if count == source.mana.iter().sum::<u32>() {
                break;
            }
        }
        let s = best.unwrap();
        for manual in [true, false] {
            out.push(Case {
                source: Some(source),
                manual,
                ..empty(s)
            });
        }
    }
    // Rotate compatible modifiers per printed spell, including opposing
    // personal reductions which must never discount our own spells.
    for (i, &s) in spells.iter().enumerate() {
        let applicable: Vec<_> = reductions
            .iter()
            .copied()
            .filter(|m| eligible(m.filter, s))
            .collect();
        let levies: Vec<_> = taxes
            .iter()
            .copied()
            .filter(|m| eligible(m.filter, s))
            .collect();
        let reduction = applicable[i % applicable.len()];
        let tax = levies[(i / applicable.len()) % levies.len()];
        out.push(Case {
            tax: Some(tax),
            reduction: Some(reduction),
            ..empty(s)
        });
        if reduction.personal && s.generic > 0 && i % 3 == 0 {
            out.push(Case {
                reduction: Some(reduction),
                opposing: true,
                ..empty(s)
            });
        }
        let effects: Vec<_> = triggers
            .iter()
            .copied()
            .filter(|t| eligible(t.filter, s) && t.draw + s.draw <= 4)
            .collect();
        if !effects.is_empty() {
            let trigger = effects[i % effects.len()];
            out.push(Case {
                trigger: Some(trigger),
                ..empty(s)
            });
        }
    }
    out
}

fn set_pool(g: &mut mtg_engine::Game, p: [u32; 6]) {
    g.players[0].pool = Default::default();
    for (color, n) in p.into_iter().enumerate() {
        if n > 0 {
            g.players[0]
                .pool
                .add_n(Mana::new(color, None, ManaVia::Effect), n);
        }
    }
}

impl Case {
    pub fn family(&self) -> &'static str {
        if let Some(p) = self.source {
            if p.input > 0 {
                return if self.manual {
                    "resource-filter"
                } else {
                    "resource-autofilter"
                };
            }
            if p.pain > 0 {
                return if self.manual {
                    "resource-pain"
                } else {
                    "resource-autopain"
                };
            }
            if p.flexible {
                return if self.manual {
                    "resource-color"
                } else {
                    "resource-autocolor"
                };
            }
            if self.manual {
                "resource-tap"
            } else {
                "resource-auto"
            }
        } else if let Some(t) = self.trigger {
            if t.enters {
                "resource-entry"
            } else {
                "resource-cast"
            }
        } else if self.opposing {
            "resource-other"
        } else {
            "resource-price"
        }
    }
    pub fn key(&self, seats: usize) -> String {
        let mut key = format!("{seats}|{}|{}", self.family(), self.spell.name);
        for name in [
            self.source.map(|p| p.name),
            self.tax.map(|m| m.name),
            self.reduction.map(|m| m.name),
            self.trigger.map(|t| t.name),
        ]
        .into_iter()
        .flatten()
        {
            key.push('|');
            key.push_str(name);
        }
        key
    }
    pub fn check(self, db: &mut CardDb, seats: usize, row: &mut Value) {
        let s = self.spell;
        let mut us = vec![];
        let mut others = vec![];
        if let Some(t) = self.trigger {
            us.push(t.name);
        }
        if let Some(p) = self.source {
            us.push(p.name);
        }
        if let Some(m) = self.tax {
            if m.personal {
                us.push(m.name)
            } else {
                others.push(m.name)
            }
        }
        if let Some(m) = self.reduction {
            if self.opposing {
                others.push(m.name)
            } else {
                us.push(m.name)
            }
        }
        let mut g = game(db, seats, &[s.name], &us, &others);
        let mut pool = cost(self);
        row["price"] = json!(pool);
        let mut source = None;
        if let Some(p) = self.source {
            pool = without_yield(s, p).unwrap();
            let id = *g
                .battlefield
                .iter()
                .find(|&&o| g.obj(o).card.name == p.name)
                .unwrap();
            source = Some(id);
            if self.manual {
                row["stage"] = json!("produce mana");
                set_pool(&mut g, [0, 0, 0, 0, 0, p.input]);
                activate(&mut g, id, p.mana, row);
                settle(&mut g);
                assert_eq!(g.player(A).pool.counts(), p.mana);
                assert!(g.obj(id).tapped);
                for (i, n) in pool.iter_mut().enumerate() {
                    if *n > 0 {
                        g.players[0]
                            .pool
                            .add_n(Mana::new(i, None, ManaVia::Effect), *n);
                    }
                    *n += p.mana[i];
                }
            } else {
                pool[5] += p.input;
                set_pool(&mut g, pool);
            }
        } else {
            set_pool(&mut g, pool);
        }
        row["stage"] = json!("exact cost");
        let id = card(&g, s.name);
        let a = menu_cast(&g, id, &[], &[], row).expect("exact-cost spell not available");
        if let Some(i) = pool.iter().rposition(|&n| n > 0) {
            row["stage"] = json!("one short");
            let mut short = g.clone();
            pool[i] -= 1;
            set_pool(&mut short, pool);
            if let Some(route) = reserve(self, pool) {
                row["alternate"] = json!(route);
                let alt = menu_cast(&short, id, &[], &[], row).expect("extra mana option missing");
                payment::submit(&mut short, A, alt).unwrap();
                assert_eq!(short.player(A).pool.total(), 0);
                if route == "sacrifice" {
                    assert!(short
                        .player(A)
                        .graveyard
                        .iter()
                        .any(|&o| short.obj(o).card.name == self.source.unwrap().name));
                } else {
                    assert!(short.obj(source.unwrap()).tapped);
                }
            } else {
                assert!(
                    short.check_action(A, &a).is_err(),
                    "insufficient mana accepted"
                );
                assert!(
                    menu_cast(&short, id, &[], &[], row).is_none(),
                    "offered unpaid cast"
                );
            }
        }
        row["stage"] = json!("pay");
        send(&mut g, a);
        assert_eq!(g.player(A).pool.total(), 0, "wrong amount charged");
        if let Some(i) = source {
            assert!(g.obj(i).tapped, "producer was not charged");
        }
        row["stage"] = json!("resolve spell and triggers");
        settle(&mut g);
        assert_eq!(
            g.player(A).life,
            20 + s.gain + self.trigger.map_or(0, |t| t.gain) - self.source.map_or(0, |p| p.pain)
        );
        let draw = s.draw + self.trigger.map_or(0, |t| t.draw);
        assert_eq!(g.player(A).hand.len(), draw as usize);
        assert_eq!(g.cards_drawn_this_turn(A) as u32, draw);
        let zone = if s.creature {
            &g.battlefield
        } else {
            &g.player(A).graveyard
        };
        assert!(zone.iter().any(|&o| g.obj(o).card.name == s.name));
        for p in g.players.iter().skip(1) {
            assert_eq!(
                p.life,
                20 - self.trigger.map_or(0, |t| t.drain) - self.source.map_or(0, |p| p.drain)
            );
            assert!(p.hand.is_empty());
            assert_eq!(p.pool.total(), 0);
        }
    }
}
