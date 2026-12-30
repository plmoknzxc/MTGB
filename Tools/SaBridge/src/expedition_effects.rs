//! Expedition uses SA's typed abilities. No script text or parsed card is needed.
//! Grants are battlefield abilities, while the campaign marker lives in Command.
use super::Trait;
use mtg_engine::{
    campaign_objects::{CloneOpts, ObjEffect, Play, PlayFrom},
    card::{
        ability::{Condition, DiscardMode, Modes, Node},
        activated::Granted,
        cost::{
            change::{CostMod, SpellWay},
            parts::MorePart,
        },
        count::{turn_stats::MoreCount, CountExpr as C, MathOp, Qty, TurnStat},
        duration::Duration,
        effects::{
            flow::{
                CleanupOp, DelayedSpec, DigUntilSpec, EffectSpec, FlowEffect as Flow, MemProp,
                MemRef, RememberOp, RememberWhat, Store,
            },
            misc::{FetchSpec, TailEffect as Tail, TailStatic},
            params::{FxpEffect, TargetRuleKind},
            variants::{DigSpec, TokenSpec},
        },
        filter::{
            players_defined::XProp,
            props::{FProp, Stat},
            valid::{
                Alt, Base,
                Base::Type,
                Cmp, Prop,
                Prop::{OppCtrl, YouCtrl, YouOwn},
            },
        },
        keyword::additions::{Gate, GateKind, KwEffect},
        seat::{PlayerSet, SeatEffect, SeatProp, SeatTrigger},
        statics::{restrictions::StxStatic, Affected},
        trigger::{
            combat_state::TailTrigger,
            params::{TrxCond, TrxExt, TrxReplEvent},
        },
        Amount::Fixed as N,
        CardType::*,
        Defined::*,
        Effect as E, Keyword as K,
        Mod::*,
        TriggerMode as T,
        Who::{Defined as D, Slot},
        *,
    },
    mana::{Color, ManaCost},
    seat::planechase::PlanarFace,
    state::{Step, Zone, Zone::*},
};
use std::default::Default as StdDefault;
fn empty<A: StdDefault>() -> A {
    A::default()
}
fn marker(name: &str) -> CardDef {
    let mut d = CardDef {
        name: name.into(),
        mana_cost: empty(),
        types: empty(),
        colors: vec![],
        pt: None,
        keywords: vec![],
        spell: None,
        activated: vec![],
        mana_abilities: vec![],
        triggers: vec![],
        statics: vec![],
        replacements: vec![],
        tokens: empty(),
        ext: empty(),
        loyalty: None,
        defense: None,
        layout: Layout::Normal,
        faces: vec![],
        extra: empty(),
        seat: empty(),
        source: None,
        border: Border::Black,
    };
    d.ext.no_mana_cost = true;
    d
}
fn filter(base: Base, props: Vec<Prop>) -> ValidExpr {
    ValidExpr {
        alts: vec![Alt { base, props }],
    }
}
fn either(a: ValidExpr, b: ValidExpr) -> ValidExpr {
    ValidExpr {
        alts: a.alts.into_iter().chain(b.alts).collect(),
    }
}
fn creatures(p: Prop) -> ValidExpr {
    filter(Type(Creature), vec![p])
}
fn own() -> ValidExpr {
    creatures(YouCtrl)
}
fn enemy() -> ValidExpr {
    creatures(OppCtrl)
}
fn player(p: Prop) -> ValidExpr {
    filter(Base::Player, vec![p])
}
fn us() -> ValidExpr {
    player(Prop::You)
}
fn them() -> ValidExpr {
    player(Prop::Opponent)
}
fn card() -> ValidExpr {
    filter(Base::Card, vec![])
}
fn itself() -> ValidExpr {
    filter(Base::Card, vec![Prop::Itself])
}
fn leader(p: Prop) -> ValidExpr {
    filter(Type(Creature), vec![Prop::Seat(SeatProp::IsCommander), p])
}
fn controlled(who: Who) -> Prop {
    Prop::Seat(SeatProp::ControlledBy(Box::new(PlayerSet::Who(who))))
}
fn condition(c: Condition, mut t: TriggerDef) -> TriggerDef {
    t.ext.condition = Some(c.clone());
    for n in &mut t.ability.nodes {
        n.condition = Some(c.clone())
    }
    t
}
fn life_at_most(n: i32) -> Condition {
    Condition::Trx(Box::new(TrxCond::Life {
        active: false,
        cmp: Cmp::Le,
        rhs: N(n),
    }))
}
fn expr(c: C) -> Amount {
    Amount::Expr(Box::new(c))
}
fn mv(who: Who) -> Amount {
    expr(C::Of {
        who,
        qty: Qty::ManaValue,
    })
}
fn node(effect: E) -> Node {
    Node {
        effect,
        condition: None,
        optional: false,
    }
}
fn ability(effects: Vec<E>) -> Ability {
    Ability {
        nodes: effects.into_iter().map(node).collect(),
        ..empty()
    }
}
fn trigger(mode: T, effects: Vec<E>) -> TriggerDef {
    TriggerDef {
        mode,
        zones: vec![Command],
        ability: ability(effects),
        optional: false,
        ext: empty(),
    }
}
fn optional(mut t: TriggerDef) -> TriggerDef {
    t.optional = true;
    t
}
fn once(mut t: TriggerDef) -> TriggerDef {
    t.ext.trx = Some(Box::new(TrxExt {
        game_limit: Some(1),
        ..empty()
    }));
    t
}
fn phase(step: Step, player: ValidExpr) -> T {
    T::Phase {
        steps: vec![step],
        player: Some(player),
    }
}
fn upkeep() -> T {
    phase(Step::Upkeep, us())
}
fn end() -> T {
    phase(Step::End, us())
}
fn cast(valid: ValidExpr) -> T {
    T::SpellCast {
        or_copy: false,
        valid: Some(valid),
        activator: Some(us()),
    }
}
fn all_zones() -> Vec<Zone> {
    vec![
        Library,
        Hand,
        Battlefield,
        Graveyard,
        Exile,
        Stack,
        Command,
        Gone,
    ]
}
fn enters(v: ValidExpr) -> T {
    T::ChangesZone {
        origin: Some(all_zones()),
        destination: Some(vec![Battlefield]),
        valid: Some(v),
    }
}
fn target(valid: ValidExpr, min: u32, max: u32) -> TargetSlot {
    TargetSlot {
        valid,
        min,
        max,
        zone: Battlefield,
        count: None,
    }
}
fn aimed(mut t: TriggerDef, v: ValidExpr, min: u32, max: u32) -> TriggerDef {
    t.ability.slots.push(target(v, min, max));
    t
}
fn rule(def: StaticDef) -> StaticAbility {
    StaticAbility {
        def,
        condition: None,
        anywhere: false,
    }
}
fn continuous(v: ValidExpr, mods: Vec<Mod>) -> StaticAbility {
    rule(StaticDef::Continuous {
        affected: Affected {
            defined: None,
            valid: Some(v),
        },
        mods,
        cda: false,
    })
}
fn team(v: ValidExpr, n: i32, keys: Vec<K>) -> StaticAbility {
    let mut mods = vec![];
    if n != 0 {
        mods.extend([AddPower(N(n)), AddToughness(N(n))])
    }
    mods.extend(keys.into_iter().map(AddKeyword));
    continuous(v, mods)
}
fn grant(g: Granted) -> Mod {
    Grant(Box::new(g))
}
fn granted(mut t: TriggerDef) -> Mod {
    t.zones = vec![Battlefield];
    grant(Granted::Trigger(t))
}
fn replacement(event: ReplEvent, action: ReplAction) -> ReplacementDef {
    ReplacementDef {
        event,
        action,
        zones: vec![Command],
        condition: None,
        prevention: false,
    }
}
fn entry(v: ValidExpr, e: E) -> ReplacementDef {
    replacement(
        ReplEvent::Moved {
            origin: None,
            destination: Some(vec![Battlefield]),
            valid: Some(v),
        },
        ReplAction::Updated(ability(vec![e])),
    )
}
fn cost(n: u32) -> Cost {
    Cost {
        mana: ManaCost {
            generic: n,
            ..empty()
        },
        ..empty()
    }
}
fn price(valid: ValidExpr, activator: Option<ValidExpr>, change: i32) -> StaticAbility {
    rule(StaticDef::CostChange(Box::new(CostMod {
        raise: change > 0,
        valid,
        spell: Some(SpellWay::Any),
        ability: None,
        activator,
        target: None,
        amount: N(change.abs()),
        relative: false,
        mana: None,
        parts: None,
        first_only: false,
        your_turn: false,
        steps: vec![],
        cond: None,
        min_mana: 0,
        per_shard: None,
        optional: None,
        per_target: None,
        free: false,
        target_unless: false,
        colored_only: false,
    })))
}
fn restriction(v: StxStatic) -> StaticAbility {
    rule(StaticDef::Stx(Box::new(v)))
}
fn permission(v: TailStatic) -> StaticAbility {
    rule(StaticDef::Tail(Box::new(v)))
}
fn flow(f: Flow) -> E {
    E::Flow(Box::new(f))
}
fn seat(f: SeatEffect) -> E {
    E::Seat(Box::new(f))
}
fn tail(f: Tail) -> E {
    E::Tail(Box::new(f))
}
fn object(f: ObjEffect) -> E {
    E::Obj(Box::new(f))
}
fn fx(f: FxpEffect) -> E {
    E::Fxp(Box::new(f))
}
fn chooser(who: Who) -> E {
    fx(FxpEffect::TargetRule {
        slot: 0,
        rule: TargetRuleKind::Chooser(who),
    })
}
fn counter(who: Who) -> E {
    E::PutCounter {
        kind: CounterKind::P1P1,
        amount: N(1),
        who,
    }
}
fn draw(n: i32) -> E {
    E::Draw {
        amount: N(n),
        who: D(You),
    }
}
fn heal(n: i32) -> E {
    E::GainLife {
        amount: N(n),
        who: D(You),
    }
}
fn lose(n: i32) -> E {
    E::LoseLife {
        amount: N(n),
        who: D(You),
    }
}
fn hit(n: i32, to: Who) -> E {
    E::DealDamage {
        amount: N(n),
        to,
        source: None,
    }
}
fn buff(who: Who, k: K) -> E {
    E::Pump {
        power: N(0),
        toughness: N(0),
        keywords: vec![k],
        who,
        permanent: false,
    }
}
fn token(id: &str) -> E {
    E::Token {
        script: id.into(),
        amount: N(1),
        tapped: false,
    }
}
fn create(id: &str, owner: Who, extra: &[&str]) -> E {
    tail(Tail::Token(Box::new(TokenSpec {
        script: id.into(),
        extra: extra.iter().map(|s| s.to_string()).collect(),
        amount: N(1),
        owner,
        tapped: false,
        power: None,
        toughness: None,
        attacking: None,
        attach_to: None,
        pump_keywords: vec![],
        more: None,
    })))
}
fn pay(cost: Cost, payer: Who, kind: GateKind) -> E {
    E::Keyword(KwEffect::Gate(Box::new(Gate {
        cost,
        payer,
        x: None,
        kind,
        choose_x: None,
        times: None,
    })))
}
fn move_card(who: Who, to: Zone) -> E {
    E::Move {
        who,
        to,
        tapped: false,
        bottom: false,
        shuffle: false,
    }
}
fn hand_to_field(valid: ValidExpr, tapped: bool) -> E {
    let mut spec = FetchSpec {
        from: vec![Hand],
        valid,
        count: Some(N(1)),
        to: Battlefield,
        players: None,
        all_players: false,
        chooser: None,
        mandatory: false,
        random: false,
        shuffle: false,
        different_names: false,
        opts: empty(),
        alt: None,
        alt_if: None,
        rules: vec![],
        pool: None,
        shuffle_pile: false,
        attach_after: None,
        reveal_only: false,
        reveal_found: false,
    };
    spec.opts.tapped = tapped;
    tail(Tail::Fetch(Box::new(spec)))
}
fn reveal_until(who: Who, valid: ValidExpr, n: i32) -> E {
    flow(Flow::DigUntil(Box::new(DigUntilSpec {
        who,
        valid,
        amount: N(n),
        found_to: Battlefield,
        revealed_to: Library,
        revealed_bottom: true,
        revealed_random: false,
        shuffle: true,
        remember_found: None,
        remember_revealed: false,
        found_tapped: false,
        more: empty(),
    })))
}
fn remember(what: RememberWhat) -> E {
    flow(Flow::Remember(RememberOp {
        what,
        store: Store::Remember,
        clear_first: false,
        keep_events: false,
        onto: None,
    }))
}
fn remembered() -> Who {
    D(Mem(MemRef::Remembered))
}
fn clear() -> E {
    flow(Flow::Cleanup(CleanupOp {
        remembered: true,
        ..empty()
    }))
}
fn until_end(s: StaticAbility) -> EffectSpec {
    EffectSpec {
        name: None,
        statics: vec![s],
        triggers: vec![],
        replacements: vec![],
        duration: Duration::EndOfTurn,
        remember: vec![],
        imprint: None,
        exile_on_moved: None,
        forget_on_moved: None,
        owner: None,
        chosen_number: None,
        unique: false,
        more: empty(),
    }
}
fn impulse(n: i32, pump: bool) -> Vec<E> {
    let mut permit = until_end(rule(StaticDef::MayPlay {
        valid: filter(Base::Card, vec![Prop::Mem(MemProp::IsRemembered)]),
        zones: vec![Exile],
        free: false,
        extra: None,
        ext: empty(),
    }));
    permit.remember.push(remembered());
    if n == 1 {
        permit.exile_on_moved = Some(vec![Exile]);
    } else {
        permit.forget_on_moved = Some(vec![Exile]);
    }
    let mut v = vec![
        flow(Flow::Mark),
        E::Dig {
            who: D(You),
            dig: N(n),
            change: None,
            valid: None,
            to: Exile,
            rest_to: Library,
            optional: false,
            rest_random: false,
        },
        remember(RememberWhat::ChangedTo(Exile)),
    ];
    if pump {
        v.push(E::Pump {
            power: mv(remembered()),
            toughness: N(0),
            keywords: vec![],
            who: D(Itself),
            permanent: false,
        })
    }
    v.extend([flow(Flow::CreateEffect(Box::new(permit))), clear()]);
    v
}
fn reveal_top() -> E {
    tail(Tail::Dig(Box::new(DigSpec {
        who: D(You),
        dig: N(1),
        change: None,
        valid: Some(card()),
        to: Hand,
        rest_to: Library,
        to_top: false,
        rest_top: false,
        all_or_none: false,
        optional: false,
        rest_random: false,
        chooser: None,
        random: false,
        opts: empty(),
        from_bottom: false,
        rest_optional: false,
        reveal_chosen: true,
        reveal: true,
        looker: None,
        exiler: None,
        imprint_looked: false,
        rules: vec![],
        color_pairs: false,
    })))
}
fn mirror(can_cast: bool) -> TriggerDef {
    let match_value = filter(
        Base::Card,
        vec![Prop::F(Box::new(FProp::Stat {
            stat: Stat::Cmc,
            cmp: Cmp::Eq,
            rhs: mv(D(TriggeredSpell)),
        }))],
    );
    let mut t = optional(trigger(
        T::SpellCast {
            or_copy: false,
            valid: Some(card()),
            activator: Some(them()),
        },
        vec![
            flow(Flow::Peek {
                who: D(You),
                amount: N(1),
                reveal_valid: None,
                no_reveal: false,
                optional: false,
                remember_revealed: Some(Store::Remember),
                remember_peeked: false,
                looker: None,
                no_peek: true,
            }),
            E::Counter {
                who: D(TriggeredSpell),
            },
            clear(),
        ],
    ));
    let effect = &mut t.ability.nodes[1];
    if can_cast {
        effect.effect = object(ObjEffect::Play(Play {
            from: PlayFrom::Who(remembered()),
            spell: Some(match_value),
            free: true,
            amount: Some(N(1)),
            exile_after: false,
            copy: false,
            caster: None,
            optional: true,
            alt_cost: None,
            reduce: 0,
            raise: empty(),
            total_mv: None,
            repeats: false,
            any_mana: None,
            zone_regardless: false,
            controlled_by: None,
            face_down: false,
            mask_flip: false,
            haste_sacrifice: false,
            searching: None,
            lands: false,
        }));
    } else {
        effect.condition = Some(Condition::DefinedCount {
            who: remembered(),
            valid: match_value,
            cmp: Cmp::Ge,
            n: 1,
        });
    }
    t
}

pub(super) fn build(id: Trait, name: &str) -> CardDef {
    use Trait::*;
    let mut d = marker(name);
    let s = &mut d.statics;
    let t = &mut d.triggers;
    let r = &mut d.replacements;
    let own_leader = || leader(YouCtrl);
    let equipment = |mods| continuous(leader(YouOwn), mods);
    let small = || {
        filter(
            Base::Permanent,
            vec![Prop::NonType(Land), Prop::Cmc(Cmp::Le, 3)],
        )
    };
    let untap = |p| E::UntapAll {
        valid: filter(Type(Land), vec![p]),
    };
    let pn = || D(TriggeredPlayer);
    let crew = || D(TriggeredCardController);
    match id {
        BannerChampions => s.push(team(own(), 1, vec![K::Vigilance])),
        BannerChrysalis => s.push(team(
            filter(Type(Creature), vec![Prop::Token, YouCtrl]),
            0,
            vec![K::Flying],
        )),
        BannerFervor => s.push(team(own(), 0, vec![K::Haste])),
        BannerRites => s.push(continuous(
            own(),
            vec![grant(Granted::Mana(ManaAbility {
                cost: Cost {
                    tap: true,
                    ..empty()
                },
                produce: ManaProduce::AnyColor,
                amount: 1,
                ext: empty(),
            }))],
        )),
        BannerStensia => s.push(team(own(), 0, vec![K::FirstStrike])),
        BannerWar => s.push(team(own(), 0, vec![K::Menace])),
        CharmAscendancy => t.push(aimed(trigger(end(), vec![counter(Slot(0))]), own(), 0, 2)),
        CharmHighScore => {
            let mut a = trigger(end(), vec![draw(1)]);
            a.ability.nodes[0].condition = Some(Condition::Present {
                valid: filter(
                    Type(Creature),
                    vec![
                        Prop::F(Box::new(FProp::Extreme {
                            stat: Stat::Power,
                            least: false,
                            among: None,
                        })),
                        YouCtrl,
                    ],
                ),
                cmp: Cmp::Ge,
                n: 1,
            });
            t.push(a);
        }
        CharmGodPharaoh => t.push(trigger(
            end(),
            vec![E::LoseLife {
                amount: Amount::CountValid(filter(Type(Creature), vec![YouCtrl, Prop::Tapped])),
                who: D(Opponents),
            }],
        )),
        CharmFae => {
            let seen = |v| {
                C::Math(
                    Box::new(C::ThisTurn(TurnStat::Cast(v))),
                    MathOp::LimitMax(Box::new(C::Num(1))),
                )
            };
            let both = C::Math(
                Box::new(seen(own())),
                MathOp::Plus(Box::new(seen(filter(
                    Base::Card,
                    vec![Prop::NonType(Creature), YouCtrl],
                )))),
            );
            t.push(condition(
                Condition::Compare {
                    amount: expr(both),
                    cmp: Cmp::Ge,
                    n: 2,
                },
                trigger(
                    T::Phase {
                        steps: vec![Step::End],
                        player: None,
                    },
                    vec![create(
                        "c_a_clue_draw",
                        D(You),
                        &["c_a_food_sac", "c_a_treasure_sac"],
                    )],
                ),
            ));
        }
        CharmDead => {
            let deaths = expr(C::ThisTurn(TurnStat::DiedOrPutIntoGraveyard(
                filter(Type(Creature), vec![]),
                None,
            )));
            t.push(condition(
                Condition::Compare {
                    amount: deaths.clone(),
                    cmp: Cmp::Ge,
                    n: 1,
                },
                trigger(
                    end(),
                    vec![E::GainLife {
                        amount: deaths,
                        who: D(You),
                    }],
                ),
            ));
        }
        CharmTraveler => t.push(aimed(
            trigger(
                end(),
                vec![
                    flow(Flow::Mark),
                    move_card(Slot(0), Exile),
                    remember(RememberWhat::Changed),
                    move_card(remembered(), Battlefield),
                    clear(),
                ],
            ),
            own(),
            0,
            1,
        )),
        CharmWasteland => {
            r.push(replacement(
                ReplEvent::BeginPhase {
                    steps: vec![Step::Draw],
                    player: Some(us()),
                },
                ReplAction::Prevent,
            ));
            t.push(trigger(upkeep(), impulse(2, false)));
        }
        CharmWilderness => t.push(trigger(end(), vec![untap(YouCtrl)])),
        IdolDarkness => t.push(optional(trigger(
            upkeep(),
            vec![
                flow(Flow::Mark),
                reveal_top(),
                remember(RememberWhat::ChangedTo(Hand)),
                E::LoseLife {
                    amount: mv(remembered()),
                    who: D(You),
                },
                clear(),
            ],
        ))),
        IdolBroodhearts => t.push(trigger(
            upkeep(),
            vec![E::Surveil {
                amount: N(1),
                who: D(You),
            }],
        )),
        IdolDread => t.push(optional(trigger(
            upkeep(),
            vec![
                lose(1),
                flow(Flow::Amass {
                    subtype: "Zombie".into(),
                    amount: N(1),
                    remember: false,
                }),
            ],
        ))),
        IdolEmbers => t.push(trigger(upkeep(), vec![hit(1, D(Opponents))])),
        IdolLuck => t.push(trigger(upkeep(), impulse(1, false))),
        IdolIvory => t.push(condition(
            Condition::Compare {
                amount: expr(C::InZones {
                    zones: vec![Hand],
                    valid: filter(Base::Card, vec![YouCtrl]),
                    per: None,
                }),
                cmp: Cmp::Gt,
                n: 6,
            },
            trigger(upkeep(), vec![heal(3)]),
        )),
        IdolManyEyes => t.push(trigger(
            upkeep(),
            vec![E::Scry {
                amount: N(1),
                who: D(You),
            }],
        )),
        IdolRingcaller => t.push(trigger(upkeep(), vec![seat(SeatEffect::RingTempts)])),
        OmenBurgeoning => t.push(optional(trigger(
            T::LandPlayed {
                valid: Some(filter(Type(Land), vec![OppCtrl])),
            },
            vec![hand_to_field(filter(Type(Land), vec![]), false)],
        ))),
        OmenCounterbalance | OmenPowerbalance => t.push(mirror(matches!(id, OmenPowerbalance))),
        OmenDissipation => t.push(trigger(
            T::DamageDone {
                source: Some(filter(
                    Base::Permanent,
                    vec![OppCtrl, Prop::F(Box::new(FProp::InZone(Battlefield)))],
                )),
                target: Some(us()),
                combat: None,
            },
            vec![move_card(D(TriggeredSource), Hand)],
        )),
        OmenNightmares => t.push(trigger(
            T::Drawn {
                valid: Some(filter(Base::Card, vec![Prop::OppOwn])),
            },
            vec![hit(1, pn())],
        )),
        OmenSplendor => {
            let mut a = trigger(T::Drawn { valid: None }, vec![token("c_a_treasure_sac")]);
            a.ext.draw_number = Some(2);
            a.ext.trx = Some(Box::new(TrxExt {
                player: Some(them()),
                ..empty()
            }));
            t.push(a);
        }
        RelicAgility => s.push(price(filter(Base::Permanent, vec![]), Some(us()), -1)),
        RelicArts => s.push(price(
            filter(Base::Card, vec![Prop::NonType(Creature)]),
            Some(us()),
            -1,
        )),
        RelicEndlessWater => s.push(permission(TailStatic::HandSize {
            players: us(),
            set: Some(None),
            raise: None,
        })),
        RelicExploration | WrathfulTyranny => s.push(permission(TailStatic::LandPlays {
            players: if matches!(id, RelicExploration) {
                us()
            } else {
                them()
            },
            extra: Some(N(1)),
        })),
        RelicIchor => r.push(replacement(
            ReplEvent::Trx(Box::new(TrxReplEvent::ExtraPlanarDie {
                player: Some(us()),
            })),
            ReplAction::Modify(N(1)),
        )),
        RelicInsight => r.push(replacement(
            ReplEvent::Draw {
                player: Some(us()),
                not_first_in_draw_step: true,
            },
            ReplAction::Instead(ability(vec![draw(2)])),
        )),
        RelicMonuments | RelicPrisms => {
            use Color::*;
            let choose = flow(Flow::ChooseColor {
                chooser: D(You),
                options: vec![W, U, B, R, G],
                count: 1,
                random: false,
                min: 1,
                from_hand: None,
            });
            t.push(condition(
                Condition::Compare {
                    amount: expr(C::More(Box::new(MoreCount::YourTurns))),
                    cmp: Cmp::Eq,
                    n: 1,
                },
                trigger(upkeep(), vec![choose]),
            ));
            let v = filter(Base::Card, vec![Prop::Mem(MemProp::ChosenColor)]);
            if matches!(id, RelicPrisms) {
                t.push(trigger(cast(v), vec![heal(1)]));
            } else {
                s.push(price(v, Some(us()), -1));
            }
        }
        RelicObedience | WoundRightLeg => {
            let v = if matches!(id, RelicObedience) {
                either(enemy(), filter(Type(Artifact), vec![OppCtrl]))
            } else {
                either(filter(Type(Artifact), vec![YouCtrl]), own())
            };
            r.push(entry(
                v,
                E::Tap {
                    who: D(ReplacedCard),
                },
            ));
        }
        RelicStrength => s.push(team(own_leader(), 2, vec![K::Trample])),
        RelicTelepathy => s.push(restriction(StxStatic::LookAt {
            zone: Hand,
            cards: filter(Base::Card, vec![Prop::OppOwn]),
            viewers: filter(Base::Player, vec![]),
        })),
        RelicVigor | WrathfulVigor => t.push(trigger(
            enters(filter(
                Base::Permanent,
                vec![
                    Prop::Tapped,
                    if matches!(id, RelicVigor) {
                        YouCtrl
                    } else {
                        OppCtrl
                    },
                ],
            )),
            vec![E::Untap {
                who: D(TriggeredCard),
            }],
        )),
        ShieldCare => t.push(condition(
            life_at_most(5),
            trigger(upkeep(), vec![heal(3), draw(1)]),
        )),
        ShieldConvalescence => t.push(condition(
            life_at_most(10),
            trigger(upkeep(), vec![heal(1)]),
        )),
        ShieldFaith => {
            let mut a = team(own(), 0, vec![K::Vigilance, K::Lifelink, K::Hexproof]);
            a.condition = Some(Condition::Compare {
                amount: Amount::YourLife,
                cmp: Cmp::Le,
                n: 5,
            });
            s.push(a);
        }
        ShieldGhosts => s.push(permission(TailStatic::AttackTax {
            valid: filter(Type(Creature), vec![]),
            target: Some(us()),
            cost: cost(1).mana,
            x: None,
            per_attacker: false,
            parts: vec![],
        })),
        ShieldMachination => t.push(aimed(
            trigger(
                phase(Step::BeginCombat, us()),
                vec![buff(Slot(0), K::Indestructible)],
            ),
            own(),
            1,
            1,
        )),
        ShieldGods => s.push(team(us(), 0, vec![K::Hexproof])),
        SigilAbzan => t.push(aimed(
            trigger(
                T::AttackersDeclared { player: Some(us()) },
                vec![counter(Slot(0)), buff(Slot(0), K::Menace)],
            ),
            creatures(Prop::Attacking),
            1,
            1,
        )),
        SigilBrighthearth => t.push(trigger(
            T::AbilityCast {
                valid: None,
                activator: Some(us()),
            },
            vec![
                pay(cost(2), D(You), GateKind::IfPaid(None)),
                object(ObjEffect::CopySpell {
                    who: D(TriggeredSpell),
                    amount: N(1),
                    new_targets: true,
                    controller: None,
                    spec: empty(),
                }),
            ],
        )),
        SigilJeskai => t.push(trigger(
            T::DamageDoneOnce {
                source: Some(own()),
                target: Some(filter(Base::Player, vec![])),
                combat: Some(true),
            },
            vec![draw(1)],
        )),
        SigilMulticolor => t.push(aimed(
            trigger(
                cast(filter(Base::Card, vec![Prop::Multicolor])),
                vec![E::DealDamage {
                    amount: expr(C::Of {
                        who: D(TriggeredCard),
                        qty: Qty::Colors,
                    }),
                    to: Slot(0),
                    source: None,
                }],
            ),
            filter(Base::Any, vec![]),
            1,
            1,
        )),
        SigilBeanstalk => t.push(trigger(
            cast(filter(Base::Card, vec![Prop::Cmc(Cmp::Ge, 5)])),
            vec![draw(1)],
        )),
        SigilFlame => t.push(trigger(
            cast(either(
                filter(Type(Instant), vec![]),
                filter(Type(Sorcery), vec![]),
            )),
            vec![hit(2, D(Opponents))],
        )),
        SigilGoblin => t.push(trigger(
            cast(filter(Base::Card, vec![Prop::NonType(Creature)])),
            vec![token("r_1_1_goblin_haste")],
        )),
        SigilKingdom => t.push(aimed(
            trigger(
                enters(filter(Type(Land), vec![YouCtrl])),
                vec![counter(Slot(0))],
            ),
            own(),
            1,
            1,
        )),
        SigilMilitary => t.push(trigger(
            T::Tail(Box::new(TailTrigger::AttackersDeclared {
                player: Some(us()),
                attackers: Some(filter(Type(Creature), vec![])),
                amount: (Cmp::Ge, 2),
                attacked: None,
                one_target: false,
            })),
            vec![draw(1)],
        )),
        SigilMolten => t.push(aimed(
            trigger(
                cast(filter(Base::Card, vec![Prop::Colorless])),
                vec![hit(1, Slot(0))],
            ),
            either(filter(Type(Creature), vec![]), filter(Base::Player, vec![])),
            1,
            1,
        )),
        SigilVeil => {
            let phase_out = tail(Tail::Phases {
                who: Some(D(Mem(MemRef::TriggerRemembered))),
                all: None,
                toggle: false,
                opts: empty(),
            });
            let later = trigger(
                phase(Step::EndCombat, filter(Base::Player, vec![])),
                vec![phase_out],
            );
            t.push(trigger(
                T::Attacks { valid: Some(own()) },
                vec![flow(Flow::Delayed(Box::new(DelayedSpec {
                    target_controls: false,
                    trigger: later,
                    remember: vec![D(TriggeredAttacker)],
                    this_turn: false,
                    next_turn: false,
                    players: None,
                    amount: None,
                })))],
            ));
        }
        SigilWelcome => t.push(trigger(enters(own()), vec![heal(1)])),

        AmongMurderersConfession => s.push(equipment(vec![granted(trigger(
            enters(itself()),
            vec![tail(Tail::Suspect {
                who: D(Itself),
                on: true,
            })],
        ))])),
        EternalCrusadeCodexAstartes | NeonLidNinjutsuMastery | TrappedInTheLairMutagen => {
            let mut zones = vec![Hand, Command];
            let k = match id {
                EternalCrusadeCodexAstartes => {
                    zones.push(Stack);
                    K::Squad(cost(2))
                }
                NeonLidNinjutsuMastery => K::Ninjutsu(cost(3)),
                _ => K::Mutate(cost(3)),
            };
            let inner = team(creatures(YouOwn), 0, vec![k]);
            if matches!(id, EternalCrusadeCodexAstartes) {
                s.push(inner.clone());
            }
            s.push(restriction(StxStatic::InZones {
                zones,
                inner: Box::new(inner),
            }));
        }
        LostConnection => s.push(restriction(StxStatic::CantCast {
            valid: filter(Base::Card, vec![Prop::Seat(SeatProp::IsCommander)]),
            caster: Some(us()),
            steps: vec![],
            origin: Some(vec![Command]),
            sorcery_only: false,
        })),
        LostConnectionCommanderWeakened => s.push(team(own_leader(), -1, vec![])),
        PlanarRiftCommanderBoost => s.push(team(own_leader(), 2, vec![])),
        ZhalfirinWard | SpellwrightsPress => {
            let scroll = matches!(id, SpellwrightsPress);
            let item = |kind| {
                let mut p = vec![Prop::Not(Box::new(Prop::Seat(SeatProp::IsCommander)))];
                p.push(if scroll {
                    Prop::Not(Box::new(Prop::X(Box::new(XProp::CopiedSpell))))
                } else {
                    YouCtrl
                });
                p.push(Prop::F(Box::new(FProp::WasCast {
                    from: Some(Command),
                    by_you: scroll,
                    whose: scroll.then_some(true),
                })));
                filter(Type(kind), p)
            };
            if scroll {
                r.push(replacement(
                    ReplEvent::Counter {
                        valid: Some(either(item(Instant), item(Sorcery))),
                    },
                    ReplAction::Prevent,
                ));
            } else {
                t.push(trigger(
                    enters(either(item(Artifact), item(Creature))),
                    vec![E::Pump {
                        power: N(0),
                        toughness: N(0),
                        keywords: vec![K::Hexproof, K::Indestructible],
                        who: D(TriggeredCard),
                        permanent: true,
                    }],
                ));
            }
        }
        WoundArm => {
            let mut a = trigger(cast(card()), vec![hit(3, D(You))]);
            a.ext.nth_spell = Some((Cmp::Eq, 2));
            t.push(a);
        }
        WrathfulAggression => t.push(trigger(
            T::DamageDoneOnce {
                source: Some(enemy()),
                target: Some(us()),
                combat: Some(true),
            },
            vec![E::Draw {
                amount: N(1),
                who: D(Opponents),
            }],
        )),
        WrathfulEfficiency => s.push(price(
            filter(Base::Card, vec![Prop::Seat(SeatProp::IsCommander)]),
            Some(them()),
            -1,
        )),
        WrathfulFeasting => t.push(trigger(
            enters(enemy()),
            vec![E::GainLife {
                amount: N(1),
                who: D(Opponents),
            }],
        )),
        WrathfulFervor => s.push(team(enemy(), 0, vec![K::Haste])),
        WrathfulForesight => t.push(trigger(
            phase(Step::Upkeep, them()),
            vec![E::Scry {
                amount: N(1),
                who: D(Opponents),
            }],
        )),
        WrathfulKingdom => t.push(aimed(
            trigger(
                enters(filter(Type(Land), vec![OppCtrl])),
                vec![
                    chooser(crew()),
                    fx(FxpEffect::Placer {
                        inner: Box::new(counter(Slot(0))),
                        who: Some(crew()),
                    }),
                ],
            ),
            creatures(controlled(crew())),
            1,
            1,
        )),
        WrathfulMachination => t.push(aimed(
            trigger(
                phase(Step::BeginCombat, them()),
                vec![chooser(pn()), buff(Slot(0), K::Indestructible)],
            ),
            creatures(controlled(pn())),
            1,
            1,
        )),
        WrathfulResilience => t.push(trigger(
            phase(Step::Upkeep, them()),
            vec![E::GainLife {
                amount: N(1),
                who: D(Opponents),
            }],
        )),
        WrathfulStrength => s.push(team(leader(OppCtrl), 2, vec![K::Trample])),
        WrathfulWatching => s.push(team(enemy(), 1, vec![K::Vigilance])),
        WrathfulWildness => t.push(trigger(phase(Step::End, them()), vec![untap(OppCtrl)])),
        CursedAsceticism => s.push(team(enemy(), 0, vec![K::Hexproof])),
        CursedAssault => s.push(team(enemy(), 2, vec![K::Deathtouch])),
        CursedBargain => s.push(price(card(), Some(them()), -2)),
        CursedBerserker => s.push(team(
            filter(Type(Creature), vec![Prop::Attacking, OppCtrl]),
            0,
            vec![K::DoubleStrike],
        )),
        CursedCrusader => t.push(trigger(
            enters(enemy()),
            vec![E::PutCounterAll {
                kind: CounterKind::P1P1,
                amount: N(1),
                valid: creatures(controlled(crew())),
            }],
        )),
        CursedDemonic => t.push(condition(
            Condition::Present {
                valid: creatures(Prop::Seat(SeatProp::ActivePlayerCtrl)),
                cmp: Cmp::Eq,
                n: 1,
            },
            trigger(
                phase(Step::End, them()),
                vec![create("b_5_5_demon_flying", pn(), &[])],
            ),
        )),
        CursedDictator => t.push(trigger(
            T::ChangesZone {
                origin: Some(vec![Battlefield]),
                destination: Some(vec![Graveyard]),
                valid: Some(enemy()),
            },
            vec![E::Sacrifice {
                amount: N(1),
                valid: filter(Type(Creature), vec![]),
                who: D(You),
            }],
        )),
        CursedEternal => s.push(team(enemy(), 2, vec![K::Indestructible])),
        CursedGraceful => t.push(trigger(
            phase(Step::Upkeep, them()),
            vec![create("w_1_1_spirit_flying", pn(), &[])],
        )),
        CursedOverlord => {
            let copy = object(ObjEffect::CopyPermanent {
                who: Some(Slot(0)),
                choose: None,
                num: N(1),
                mods: empty(),
                controller: Some(pn()),
                tapped: false,
                attacking: None,
                at_eot: None,
                pump_keywords: vec![],
                pump_until: Duration::EndOfTurn,
                counters: None,
                token_remembers: None,
                at_eot_if: None,
                chooser: None,
                distinct_names: false,
                by_map: None,
            });
            t.push(aimed(
                trigger(
                    phase(Step::Upkeep, them()),
                    vec![
                        seat(SeatEffect::AskOptional { who: pn() }),
                        chooser(pn()),
                        copy,
                    ],
                ),
                filter(Base::Permanent, vec![Prop::NonType(Land), controlled(pn())]),
                0,
                1,
            ));
        }
        CursedRamp | CursedSummon => {
            let v = if matches!(id, CursedRamp) {
                filter(Type(Land), vec![])
            } else {
                small()
            };
            t.push(once(trigger(
                phase(Step::Upkeep, them()),
                vec![reveal_until(pn(), v, 1)],
            )));
        }
        HenzieDramaticEntrance => {
            s.push(price(filter(Base::Permanent, vec![]), Some(us()), 1));
            t.push(once(trigger(
                upkeep(),
                vec![reveal_until(D(You), small(), 2)],
            )));
        }
        HenzieStreetSmart => {
            let tax = price(filter(Base::Card, vec![YouCtrl]), None, 2);
            let payment = Cost {
                parts: vec![CostPart::More(MorePart::DrawBy { n: 1, who: pn() })],
                ..empty()
            };
            t.push(trigger(
                phase(Step::Draw, us()),
                vec![
                    pay(
                        payment,
                        pn(),
                        GateKind::Branch {
                            main: 1,
                            subs: 0,
                            main_when_paid: true,
                            subs_when: None,
                        },
                    ),
                    flow(Flow::CreateEffect(Box::new(until_end(tax)))),
                ],
            ));
        }
        HenzieSoModerate => {
            s.push(permission(TailStatic::CastLimit {
                valid: card(),
                caster: Some(us()),
                limit: 1,
                from_resolution: false,
            }));
            t.push(trigger(
                T::SpellCast {
                    or_copy: false,
                    valid: None,
                    activator: Some(us()),
                },
                vec![draw(1)],
            ));
        }
        HenzieTormentor => {
            s.push(rule(StaticDef::CantGainLife { player: them() }));
            s.push(permission(TailStatic::CantPreventDamage {
                source: Some(either(
                    filter(Base::Card, vec![YouCtrl]),
                    filter(Base::Card, vec![Prop::Seat(SeatProp::Emblem), YouCtrl]),
                )),
                combat: None,
                target: None,
            }));
        }
        HenzieConnections => {
            let mut a = trigger(phase(Step::Main1, us()), vec![]);
            let choices = vec![
                ability(vec![token("c_a_treasure_sac"), lose(1)]),
                ability(vec![draw(1), lose(2)]),
                ability(vec![token("c_3_2_shapeshifter_changeling"), lose(3)]),
            ];
            a.ability.modes = Some(Box::new(Modes {
                choices,
                min: 0,
                max: 1,
                count: None,
                ext: None,
            }));
            t.push(a);
        }
        NarsetChaoswalker => r.push(replacement(
            ReplEvent::Trx(Box::new(TrxReplEvent::Planeswalk {
                player: Some(us()),
                die_only: true,
            })),
            ReplAction::Instead(ability(vec![seat(SeatEffect::ChaosEnsues)])),
        )),
        NarsetDarkwalker | NarsetLightwalker | NarsetMatterwalker | NarsetMindwalker => {
            for face in [PlanarFace::Blank, PlanarFace::Chaos, PlanarFace::Planeswalk] {
                let walk = face == PlanarFace::Planeswalk;
                let roll = T::Seat(SeatTrigger::PlanarDice {
                    face: Some(face),
                    player: Some(us()),
                });
                t.push(match id {
                    NarsetDarkwalker if walk => aimed(
                        trigger(roll, vec![hit(3, Slot(0))]),
                        filter(Base::Any, vec![]),
                        1,
                        1,
                    ),
                    NarsetDarkwalker => trigger(roll, vec![hit(1, D(Opponents))]),
                    NarsetLightwalker if walk => trigger(roll, vec![heal(5)]),
                    NarsetLightwalker => condition(life_at_most(10), trigger(roll, vec![heal(1)])),
                    NarsetMatterwalker => {
                        let mut props = vec![YouOwn];
                        if !walk {
                            props.extend([Prop::NonType(Land), Prop::Cmc(Cmp::Le, 2)])
                        }
                        let mut a = trigger(
                            roll,
                            vec![hand_to_field(filter(Base::Permanent, props), !walk)],
                        );
                        a.ability.nodes[0].optional = true;
                        a
                    }
                    _ if walk => trigger(
                        roll,
                        vec![seat(SeatEffect::MayEach {
                            who: D(You),
                            node: Box::new(node(draw(1))),
                            remember: false,
                        })],
                    ),
                    _ => optional(trigger(
                        roll,
                        vec![
                            draw(1),
                            E::Discard {
                                amount: N(1),
                                who: D(You),
                                mode: DiscardMode::Choose,
                            },
                        ],
                    )),
                });
            }
        }
        TyvarAugmented => s.push(team(own_leader(), 2, vec![K::Hexproof])),
        TyvarBastion => s.push(team(own_leader(), 2, vec![K::Indestructible])),
        TyvarBloodsworn => s.push(team(own_leader(), 2, vec![K::Haste])),
        TyvarBrawler => s.push(equipment(vec![granted(trigger(
            upkeep(),
            impulse(1, true),
        ))])),
        TyvarCharlatan => {
            let clone = object(ObjEffect::Clone {
                copy_of: Some(Slot(0)),
                choose: None,
                target: D(Itself),
                mods: empty(),
                duration: Duration::Permanent,
                on_entry: false,
                entry_optional: false,
                tapped: false,
                pump_keywords: vec![],
                gain_this: false,
                opts: CloneOpts {
                    pump_until: Some(Duration::EndOfTurn),
                    ..empty()
                },
            });
            let mut ab = ability(vec![clone]);
            ab.slots.push(target(creatures(Prop::Other), 1, 1));
            s.push(equipment(vec![grant(Granted::Activated(Activated {
                cost: cost(3),
                ability: ab,
                sorcery_speed: false,
                zone: Battlefield,
                once_per_turn: false,
            }))]));
        }
        TyvarChef => {
            let bonus = |v| {
                let mut a = entry(v, counter(D(ReplacedCard)));
                a.zones = vec![Battlefield];
                grant(Granted::Replacement(a))
            };
            s.push(equipment(vec![
                bonus(itself()),
                bonus(filter(Type(Creature), vec![Prop::Other, YouCtrl])),
            ]));
        }
        TyvarCriminal => {
            let power = expr(C::InZones {
                zones: vec![Graveyard],
                valid: filter(Base::Card, vec![YouOwn]),
                per: None,
            });
            s.push(equipment(vec![
                AddKeyword(K::Menace),
                grant(Granted::Static(continuous(itself(), vec![AddPower(power)]))),
            ]));
        }
        TyvarCultist => {
            let upkeep_cost = E::Sacrifice {
                amount: N(1),
                valid: filter(Base::Permanent, vec![]),
                who: D(You),
            };
            s.push(equipment(vec![
                AddPower(N(3)),
                AddToughness(N(3)),
                AddKeyword(K::Flying),
                AddKeyword(K::Deathtouch),
                AddKeyword(K::Ward(Cost {
                    parts: vec![CostPart::PayLife(3)],
                    ..empty()
                })),
                granted(trigger(upkeep(), vec![upkeep_cost])),
            ]));
        }
        TyvarFlame => s.push(equipment(vec![granted(trigger(
            T::Attacks {
                valid: Some(itself()),
            },
            vec![buff(D(Itself), K::DoubleStrike)],
        ))])),
        TyvarSage => {
            let mut leaves = trigger(
                T::ChangesZone {
                    origin: Some(vec![Battlefield]),
                    destination: Some(all_zones()),
                    valid: Some(itself()),
                },
                vec![draw(1)],
            );
            leaves.ext.secondary_limit = true;
            s.push(equipment(vec![
                granted(trigger(enters(itself()), vec![draw(1)])),
                granted(leaves),
            ]));
        }
        // These participate in the initial deal, casting cost, party configuration,
        // opening battlefield or settlement. Never also issue an in-game trigger.
        WoundLeftLeg
        | WoundHead
        | RelicWisdom
        | CursedInsight
        | BreakingTheOldLawsPartnership
        | RestorationChamber1
        | RestorationChamber2
        | RestorationChamber3
        | RestorationChamber4
        | ContinuumEngine1
        | ContinuumEngine2
        | ContinuumEngine3
        | RelicRegeneration
        | RelicWealth
        | HenzieCity
        | HenzieTomb
        | HenzieField
        | NarsetPassage
        | NarsetTower
        | NarsetVault
        | NarsetWolfRun
        | TyvarBeacon
        | TyvarPalace
        | TyvarSanctum
        | TyvarWarRoom
        | GontiCurio
        | GontiDustyBauble
        | GontiIncomprehensibleContraption => {}
    }
    d
}
