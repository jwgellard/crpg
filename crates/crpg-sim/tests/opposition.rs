//! T183b: fight liveness follows the hostility predicate (ADR-0039 A3.6,
//! Decision 1 A; contract B-1 to B-3; tests P1 to P11).
//!
//! Each of P1 to P9 is a named SA test of `tests/sides.rs` re-run with its
//! faction arrangement replaced by a peace arrangement (two factions that
//! regard each other as friendly), expecting exactly that SA test's faction
//! values, and with its control re-run under the one-way arrangement (the same
//! factions, only one regarding the other as friendly, so they stay opposed),
//! expecting exactly that SA test's no-faction control values. The standard
//! three-combatant fixture is used throughout: C (initiative 8) acts before B
//! (9) before A (10). Every expected value is worked out by hand from the
//! contract, never read from a run.

#[allow(dead_code)]
mod support;

use crpg_core::{EntityId, Ulid};
use crpg_sim::{
    fight_is_live, join_encounter, leave_encounter, perform_action, start_encounter_in_mode, tick,
    validate_action, CombatAction, CombatError, EncounterMode, Entrant, HistoryEvent, HistoryWorld,
    Hostility, World,
};
use support::creature::{add_outsider, enlist};
use support::rt::{make_lethal, use_action};
use support::surface::always_success;
use support::Fixture;

fn f1() -> Ulid {
    Ulid::from_u128(131)
}

fn f2() -> Ulid {
    Ulid::from_u128(132)
}

fn f3() -> Ulid {
    Ulid::from_u128(133)
}

fn pl(value: u128) -> Ulid {
    Ulid::from_u128(value)
}

fn peace(x: Ulid, y: Ulid) -> Hostility {
    Hostility::new([(x, y, 0), (y, x, 0)])
}

fn oneway(x: Ulid, y: Ulid) -> Hostility {
    Hostility::new([(x, y, 0)])
}

/// `Fixture::standard()` with every roll a success and lethal damage, plus C
/// (placement 113, creature 123, initiative 8).
fn three() -> Fixture {
    let mut fx = Fixture::standard();
    always_success(&mut fx);
    make_lethal(&mut fx, 99);
    add_outsider(&mut fx, 113, 123);
    enlist(&mut fx, 113, 8);
    fx
}

/// Sets the authored faction of creature `creature` (121 A, 122 B, 123 C,
/// 124 the fourth).
fn faction(fx: &mut Fixture, creature: u128, which: Ulid) {
    fx.creatures
        .get_mut(&pl(creature))
        .expect("the creature exists")
        .faction = Some(which);
}

/// A in `a`, B in `b`, C in `c`, with the encounter's table.
fn arrange(fx: &mut Fixture, a: Ulid, b: Ulid, c: Ulid, table: Hostility) {
    faction(fx, 121, a);
    faction(fx, 122, b);
    faction(fx, 123, c);
    fx.hostility = Some(table);
}

/// A in F1, C in F3, B in F2; the table is the caller's.
fn ac_vs_b(fx: &mut Fixture, table: Hostility) {
    arrange(fx, f1(), f2(), f3(), table);
}

/// A in F1, B in F3, C in F2; the table is the caller's.
fn ab_vs_c(fx: &mut Fixture, table: Hostility) {
    arrange(fx, f1(), f3(), f2(), table);
}

/// B in F1, C in F3, A in F2; the table is the caller's.
fn bc_vs_a(fx: &mut Fixture, table: Hostility) {
    arrange(fx, f2(), f1(), f3(), table);
}

fn peace_ac_vs_b(fx: &mut Fixture) {
    ac_vs_b(fx, peace(f1(), f3()));
}

fn oneway_ac_vs_b(fx: &mut Fixture) {
    ac_vs_b(fx, oneway(f1(), f3()));
}

fn peace_ab_vs_c(fx: &mut Fixture) {
    ab_vs_c(fx, peace(f1(), f3()));
}

fn oneway_ab_vs_c(fx: &mut Fixture) {
    ab_vs_c(fx, oneway(f1(), f3()));
}

fn peace_bc_vs_a(fx: &mut Fixture) {
    bc_vs_a(fx, peace(f1(), f3()));
}

fn oneway_bc_vs_a(fx: &mut Fixture) {
    bc_vs_a(fx, oneway(f1(), f3()));
}

fn rt(fx: &mut Fixture) {
    fx.ruleset.round_ticks = Some(4);
}

fn dead(world: &World, entity: EntityId) -> bool {
    world.combatants().get(entity).expect("combatant").dead()
}

fn active(world: &World) -> Option<EntityId> {
    world.combat().expect("encounter").active
}

fn round(world: &World) -> u32 {
    world.combat().expect("encounter").round
}

fn elapsed(world: &World) -> u64 {
    world
        .combat()
        .expect("encounter")
        .clock
        .expect("clock")
        .elapsed
}

/// One accepted turn-based strike.
fn strike(world: &mut World, fx: &Fixture, actor: EntityId, target: EntityId) {
    perform_action(world, &use_action(actor, fx.ability, target)).expect("the strike is accepted");
}

/// A real-time standing order, then ticks until `target` is dead.
fn rt_kill(world: &mut World, fx: &Fixture, actor: EntityId, target: EntityId) {
    let stored = perform_action(world, &use_action(actor, fx.ability, target))
        .expect("the order is accepted");
    assert!(stored.is_none(), "a real-time use stores an order");
    for _ in 0..20 {
        if dead(world, target) {
            return;
        }
        tick(world);
    }
    panic!("the target did not die within 20 ticks");
}

fn since(history: &HistoryWorld, after: u64) -> Vec<HistoryEvent> {
    history
        .read_after(after, 256)
        .expect("a page fits")
        .into_iter()
        .map(|envelope| envelope.payload)
        .collect()
}

fn ended(events: &[HistoryEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, HistoryEvent::EncounterEnded { .. }))
        .count()
}

/// Real time: C's order kills B; returns how many `EncounterEnded` the ticks
/// journaled, with the wrapper.
fn rt_kill_history(fx: &Fixture) -> (HistoryWorld, Vec<EntityId>, usize) {
    let (mut h, ids) = fx
        .start_history(1, EncounterMode::RealTime)
        .expect("the real-time start");
    let (b, c) = (ids[1], ids[2]);
    h.perform_action(&use_action(c, fx.ability, b))
        .expect("the order is accepted");
    let mut ends = 0;
    for _ in 0..20 {
        let before = h.last_sequence();
        h.tick().expect("the tick journals");
        ends += ended(&since(&h, before));
        if dead(h.world(), b) {
            break;
        }
    }
    assert!(dead(h.world(), b));
    (h, ids, ends)
}

#[test]
fn p1_allies_left_alone_end_a_turn_based_action() {
    let mut fx = three();
    peace_ac_vs_b(&mut fx);
    let (mut w, ids) = fx.start(1);
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    assert!(fight_is_live(&w));
    assert_eq!(active(&w), Some(c));
    strike(&mut w, &fx, c, b);
    assert!(dead(&w, b));
    assert_eq!(active(&w), None);
    assert!(!fight_is_live(&w));
    assert!(!dead(&w, a));
    assert!(!dead(&w, c));

    // Control, one way: A and C stay opposed, and A takes the next turn.
    let mut fx = three();
    oneway_ac_vs_b(&mut fx);
    let (mut w, ids) = fx.start(1);
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    assert!(fight_is_live(&w));
    assert_eq!(active(&w), Some(c));
    strike(&mut w, &fx, c, b);
    assert!(dead(&w, b));
    assert_eq!(active(&w), Some(a));
    assert!(fight_is_live(&w));
}

#[test]
fn p2_the_action_end_reads_the_table() {
    let mut fx = three();
    fx.abilities
        .get_mut(&fx.ability)
        .expect("the ability")
        .ends_turn = false;
    peace_ac_vs_b(&mut fx);
    let (mut w, ids) = fx.start(1);
    let (b, c) = (ids[1], ids[2]);
    strike(&mut w, &fx, c, b);
    assert_eq!(active(&w), None);
    assert!(!fight_is_live(&w));

    // Control, one way: A and C stay opposed, and C keeps its turn.
    let mut fx = three();
    fx.abilities
        .get_mut(&fx.ability)
        .expect("the ability")
        .ends_turn = false;
    oneway_ac_vs_b(&mut fx);
    let (mut w, ids) = fx.start(1);
    let (b, c) = (ids[1], ids[2]);
    strike(&mut w, &fx, c, b);
    assert_eq!(active(&w), Some(c));
    assert!(fight_is_live(&w));
}

#[test]
fn p3_allies_left_alone_end_a_real_time_fight() {
    let mut fx = three();
    rt(&mut fx);
    peace_ac_vs_b(&mut fx);
    let (mut h, _, ends) = rt_kill_history(&fx);
    assert_eq!(ends, 1, "the killing tick journals one EncounterEnded");
    assert!(!fight_is_live(h.world()));
    let clock = elapsed(h.world());
    for _ in 0..2 {
        h.tick().expect("a tick after the end");
    }
    assert_eq!(
        elapsed(h.world()),
        clock,
        "the clock stopped with only allies left"
    );

    // Control, one way: the fight goes on and the clock runs.
    let mut fx = three();
    rt(&mut fx);
    oneway_ac_vs_b(&mut fx);
    let (mut h, _, ends) = rt_kill_history(&fx);
    assert_eq!(ends, 0);
    assert!(fight_is_live(h.world()));
    let clock = elapsed(h.world());
    for _ in 0..2 {
        h.tick().expect("a tick");
    }
    assert_eq!(elapsed(h.world()), clock + 2);
}

#[test]
fn p4_rollover_gates_read_the_table() {
    // (a) The head leaves with the timeline not empty.
    let mut fx = three();
    peace_ab_vs_c(&mut fx);
    let (mut w, ids) = fx.start(1);
    let c = ids[2];
    assert_eq!(active(&w), Some(c));
    leave_encounter(&mut w, c).expect("the leave");
    assert_eq!(active(&w), None);
    assert!(!fight_is_live(&w));
    let mut fx0 = three();
    oneway_ab_vs_c(&mut fx0);
    let (mut w0, ids0) = fx0.start(1);
    leave_encounter(&mut w0, ids0[2]).expect("the leave");
    assert_eq!(active(&w0), Some(ids0[1]));
    assert!(fight_is_live(&w0));

    // (b) The last head leaves with the timeline empty.
    let mut fx = three();
    peace_bc_vs_a(&mut fx);
    let (mut w, ids) = fx.start(1);
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    perform_action(&mut w, &CombatAction::EndTurn { actor: c }).expect("C passes");
    perform_action(&mut w, &CombatAction::EndTurn { actor: b }).expect("B passes");
    assert_eq!(active(&w), Some(a));
    assert_eq!(round(&w), 0);
    leave_encounter(&mut w, a).expect("the leave");
    assert_eq!(active(&w), None);
    assert_eq!(round(&w), 0);
    assert!(!fight_is_live(&w));
    let mut fx0 = three();
    oneway_bc_vs_a(&mut fx0);
    let (mut w0, ids0) = fx0.start(1);
    let (a0, b0, c0) = (ids0[0], ids0[1], ids0[2]);
    perform_action(&mut w0, &CombatAction::EndTurn { actor: c0 }).expect("C passes");
    perform_action(&mut w0, &CombatAction::EndTurn { actor: b0 }).expect("B passes");
    assert_eq!(active(&w0), Some(a0));
    leave_encounter(&mut w0, a0).expect("the leave");
    assert_eq!(active(&w0), Some(c0));
    assert_eq!(round(&w0), 1);
}

#[test]
fn p5_real_time_leave_reads_the_table() {
    let mut fx = three();
    rt(&mut fx);
    peace_ab_vs_c(&mut fx);
    let (mut h, ids) = fx
        .start_history(1, EncounterMode::RealTime)
        .expect("the real-time start");
    let before = h.last_sequence();
    h.leave_encounter(ids[2]).expect("the leave");
    assert_eq!(ended(&since(&h, before)), 1);
    assert!(!fight_is_live(h.world()));

    // Control, one way: A and B stay opposed.
    let mut fx = three();
    rt(&mut fx);
    oneway_ab_vs_c(&mut fx);
    let (mut h, ids) = fx
        .start_history(1, EncounterMode::RealTime)
        .expect("the real-time start");
    let before = h.last_sequence();
    h.leave_encounter(ids[2]).expect("the leave");
    assert_eq!(ended(&since(&h, before)), 0);
    assert!(fight_is_live(h.world()));
}

#[test]
fn p6_a_finished_fight_ends_once() {
    // A kills C, so A and B (at peace) are all that is left; B leaving then
    // does not end the encounter a second time.
    let mut fx = three();
    rt(&mut fx);
    peace_ab_vs_c(&mut fx);
    let (mut h, ids) = fx
        .start_history(1, EncounterMode::RealTime)
        .expect("the real-time start");
    let (b, c) = (ids[1], ids[2]);
    h.perform_action(&use_action(ids[0], fx.ability, c))
        .expect("A's order");
    let before = h.last_sequence();
    h.tick().expect("the tick");
    assert!(dead(h.world(), c));
    assert_eq!(ended(&since(&h, before)), 1, "the killing tick ends it");
    assert!(!fight_is_live(h.world()));
    let before = h.last_sequence();
    h.leave_encounter(b).expect("the leave");
    assert_eq!(ended(&since(&h, before)), 0);
}

/// THREE in real time with a record R (placement 114, creature 124, F1) and
/// the arrangement `arrange` applied.
fn join_world(arrange: fn(&mut Fixture)) -> (World, Fixture, Vec<EntityId>, EntityId) {
    let mut fx = three();
    rt(&mut fx);
    add_outsider(&mut fx, 114, 124);
    arrange(&mut fx);
    faction(&mut fx, 124, f1());
    let mut w = World::new(1);
    let r = fx.register(&mut w, pl(114)).expect("the record registers");
    fx.with_spec(|spec| start_encounter_in_mode(&mut w, spec, EncounterMode::RealTime))
        .expect("the real-time start");
    let ids: Vec<EntityId> = w.combatants().iter().map(|(id, _)| id).collect();
    (w, fx, ids, r)
}

#[test]
fn p7_join_refused_once_only_allies_are_left() {
    let entrant = |entity| Entrant {
        entity,
        initiative: 5,
    };
    let (mut w, _, _, r) = join_world(peace_ab_vs_c);
    assert_eq!(join_encounter(&mut w, &entrant(r)), Ok(()));
    assert_eq!(w.combatants().get(r).expect("R").faction(), Some(f1()));

    let (mut w, fx, ids, r) = join_world(peace_ab_vs_c);
    rt_kill(&mut w, &fx, ids[0], ids[2]);
    assert_eq!(
        join_encounter(&mut w, &entrant(r)),
        Err(CombatError::EncounterTerminal)
    );

    // Control, one way: A and B stay opposed, so the join passes.
    let (mut w, fx, ids, r) = join_world(oneway_ab_vs_c);
    rt_kill(&mut w, &fx, ids[0], ids[2]);
    assert_eq!(join_encounter(&mut w, &entrant(r)), Ok(()));
}

#[test]
fn p8_real_time_validation_reads_the_table() {
    let mut fx = three();
    rt(&mut fx);
    peace_ab_vs_c(&mut fx);
    let (mut w, ids) = fx.start_rt(1, EncounterMode::RealTime);
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    rt_kill(&mut w, &fx, a, c);
    let refused = Err(CombatError::OutOfTurn {
        actor: a,
        active: None,
    });
    assert_eq!(
        validate_action(&w, &CombatAction::Stop { actor: a }),
        refused
    );
    assert_eq!(validate_action(&w, &use_action(a, fx.ability, b)), refused);

    // Control, one way: A and B are opposed and the fight is live.
    let mut fx = three();
    rt(&mut fx);
    oneway_ab_vs_c(&mut fx);
    let (mut w, ids) = fx.start_rt(1, EncounterMode::RealTime);
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    rt_kill(&mut w, &fx, a, c);
    assert_eq!(
        validate_action(&w, &CombatAction::Stop { actor: a }),
        Ok(())
    );
    assert!(matches!(
        validate_action(&w, &use_action(a, fx.ability, b)),
        Err(CombatError::InsufficientAction { .. })
    ));
    while !elapsed(&w).is_multiple_of(4) {
        tick(&mut w);
    }
    assert_eq!(validate_action(&w, &use_action(a, fx.ability, b)), Ok(()));
}

#[test]
fn p9_stage_three_stops_when_only_allies_are_left() {
    let mut fx = three();
    rt(&mut fx);
    peace_ab_vs_c(&mut fx);
    let (mut h, ids) = fx
        .start_history(1, EncounterMode::RealTime)
        .expect("the real-time start");
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    // Every key is 0, at or below elapsed + 1.
    h.perform_action(&use_action(a, fx.ability, c))
        .expect("A's order");
    h.perform_action(&use_action(b, fx.ability, c))
        .expect("B's order");
    let before = h.last_sequence();
    h.tick().expect("the tick");
    assert!(dead(h.world(), c));
    assert!(h.world().combatants().get(b).expect("B").order().is_some());
    let events = since(&h, before);
    assert!(!events
        .iter()
        .any(|event| matches!(event, HistoryEvent::OrderEnded { actor } if *actor == b)));
    assert_eq!(ended(&events), 1, "the pass reports the end once");

    // Control, one way: the pass goes on and B's order fails DeadTarget.
    let mut fx = three();
    rt(&mut fx);
    oneway_ab_vs_c(&mut fx);
    let (mut h, ids) = fx
        .start_history(1, EncounterMode::RealTime)
        .expect("the real-time start");
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    h.perform_action(&use_action(a, fx.ability, c))
        .expect("A's order");
    h.perform_action(&use_action(b, fx.ability, c))
        .expect("B's order");
    let before = h.last_sequence();
    h.tick().expect("the tick");
    assert!(dead(h.world(), c));
    assert!(h.world().combatants().get(b).expect("B").order().is_none());
    let events = since(&h, before);
    assert!(events
        .iter()
        .any(|event| matches!(event, HistoryEvent::OrderEnded { actor } if *actor == b)));
    assert_eq!(ended(&events), 0);
}

#[test]
fn p10_peace_alone_is_no_fight() {
    let mut fx = Fixture::standard();
    faction(&mut fx, 121, f1());
    faction(&mut fx, 122, f3());
    fx.hostility = Some(peace(f1(), f3()));
    let (mut w, ids) = fx.start(1);
    let (a, b) = (ids[0], ids[1]);
    assert!(!fight_is_live(&w));
    assert_eq!(active(&w), Some(b));
    perform_action(&mut w, &CombatAction::EndTurn { actor: b }).expect("B passes");
    assert_eq!(active(&w), None);
    assert!(!dead(&w, a));

    // Control, one way: A and B stay opposed.
    let mut fx = Fixture::standard();
    faction(&mut fx, 121, f1());
    faction(&mut fx, 122, f3());
    fx.hostility = Some(oneway(f1(), f3()));
    let (mut w, ids) = fx.start(1);
    let (a, b) = (ids[0], ids[1]);
    assert!(fight_is_live(&w));
    assert_eq!(active(&w), Some(b));
    perform_action(&mut w, &CombatAction::EndTurn { actor: b }).expect("B passes");
    assert_eq!(active(&w), Some(a));
}

#[test]
fn p11_liveness_checks_every_pair_of_sides() {
    let table = Hostility::new([
        (f1(), f2(), 0),
        (f2(), f1(), 0),
        (f2(), f3(), 0),
        (f3(), f2(), 0),
    ]);
    let mut fx = three();
    arrange(&mut fx, f1(), f2(), f3(), table);
    let (mut w, ids) = fx.start(1);
    let (b, c) = (ids[1], ids[2]);
    assert!(fight_is_live(&w), "A and C are opposed");
    assert_eq!(active(&w), Some(c));
    perform_action(&mut w, &CombatAction::EndTurn { actor: c }).expect("C passes");
    assert_eq!(active(&w), Some(b));
    assert!(fight_is_live(&w));

    // Every pair at peace: no opposition stands.
    let table = Hostility::new([
        (f1(), f2(), 0),
        (f2(), f1(), 0),
        (f2(), f3(), 0),
        (f3(), f2(), 0),
        (f1(), f3(), 0),
        (f3(), f1(), 0),
    ]);
    let mut fx = three();
    arrange(&mut fx, f1(), f2(), f3(), table);
    let (mut w, ids) = fx.start(1);
    let c = ids[2];
    assert!(!fight_is_live(&w));
    perform_action(&mut w, &CombatAction::EndTurn { actor: c }).expect("C passes");
    assert_eq!(active(&w), None);
}

#[test]
fn p11b_every_pair_is_scanned() {
    // f1 is at peace with both f2 and f3; only f2 and f3 are opposed. The
    // smallest side (f1) is not in the only opposed pair.
    let table = Hostility::new([
        (f1(), f2(), 0),
        (f2(), f1(), 0),
        (f1(), f3(), 0),
        (f3(), f1(), 0),
    ]);
    let mut fx = three();
    arrange(&mut fx, f1(), f2(), f3(), table);
    let (mut w, ids) = fx.start(1);
    let (b, c) = (ids[1], ids[2]);
    assert!(fight_is_live(&w), "B and C are opposed");
    assert_eq!(active(&w), Some(c));
    perform_action(&mut w, &CombatAction::EndTurn { actor: c }).expect("C passes");
    assert_eq!(active(&w), Some(b));
    assert!(fight_is_live(&w));
}
