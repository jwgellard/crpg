//! Crate-private unit tests of the module and the shared fixtures they include (S1).

use super::*;

use crpg_core::{EntityId, Interners};
use crpg_rules::{
    DiceExpr, ModOp, ModTypeId, Modifier, ModifierTarget, Outcome, RefreshTrigger, ResourcePoolId,
    RollTag, SourceRef, StackingPolicy, StatValue,
};

use crate::creature::Entrant;
use crate::world::World;

// The fixtures are shared with `src/history/tests.rs` and the integration
// tests by path, so the duplicate-module lint is expected here.
#[cfg(test)]
#[path = "../../tests/support/mod.rs"]
#[allow(dead_code, clippy::duplicate_mod)]
mod support;

/// R12 (B9, B27, T138a): refresh bookkeeping across modes, with partial-refill
/// pools so a double or missed delivery shows as a wrong count.
#[cfg(test)]
mod rt_refresh_tests {
    use std::num::NonZeroU32;

    use super::support::rt::capable;
    use super::*;

    fn refill_one(id: Ulid, max: u32, trigger: RefreshTrigger) -> ResourcePool {
        ResourcePool::with_refill(ResourcePoolId(id), max, 0, trigger, NonZeroU32::new(1))
            .expect("a valid partial-refill pool")
    }

    /// Replaces every combatant's pools by empty partial-refill pools with
    /// the definition's identities and triggers.
    fn make_partial(world: &mut World, max: u32) {
        let templates = world.combat().expect("encounter").definition.pools.clone();
        let ids: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();
        for id in ids {
            let state = world.combatants_mut().get_mut(id).expect("combatant");
            state.action_pool = refill_one(templates[0].id, max, templates[0].refresh);
            for (slot, template) in state.extra_pools.iter_mut().zip(templates.iter().skip(1)) {
                *slot = refill_one(template.id, max, template.refresh);
            }
        }
    }

    fn zero_all(world: &mut World) {
        let ids: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();
        for id in ids {
            let state = world.combatants_mut().get_mut(id).expect("combatant");
            let current = state.action_pool.current();
            if current > 0 {
                state.action_pool.spend(current).expect("spend all");
            }
            for pool in state.extra_pools.iter_mut() {
                let current = pool.current();
                if current > 0 {
                    pool.spend(current).expect("spend all");
                }
            }
        }
    }

    fn balances(world: &World) -> Vec<(u32, u32)> {
        world
            .combatants()
            .iter()
            .map(|(_, state)| (state.action_pool.current(), state.extra_pools[0].current()))
            .collect()
    }

    #[test]
    fn clock_bound_is_the_largest_initiative_key() {
        assert_eq!(RT_CLOCK_MAX, i32::MAX as u64);
    }

    /// Eight rounds with the mode toggled in an irregular pattern: each alive
    /// combatant's `OnRoundStart` pool rises by exactly one per round, and its
    /// `OnTurnStart` pool follows the mode's turn-start rule.
    #[test]
    fn round_and_turn_start_pools_refresh_exactly_once() {
        use crpg_data::{ActionPoolTemplate, RefreshWire};
        let mut fixture = capable(4);
        fixture.ruleset.pools = vec![
            ActionPoolTemplate {
                id: Ulid::from_u128(105),
                max: 5,
                refresh: RefreshWire::OnRoundStart,
            },
            ActionPoolTemplate {
                id: Ulid::from_u128(106),
                max: 5,
                refresh: RefreshWire::OnTurnStart,
            },
        ];
        let (mut world, _) = fixture.start(1);
        make_partial(&mut world, 5);
        let pattern = [
            EncounterMode::RealTime,
            EncounterMode::TurnBased,
            EncounterMode::TurnBased,
            EncounterMode::RealTime,
            EncounterMode::RealTime,
            EncounterMode::RealTime,
            EncounterMode::TurnBased,
            EncounterMode::RealTime,
        ];
        for (index, wanted) in pattern.into_iter().enumerate() {
            let current = world.combat().expect("encounter").mode;
            request_mode(&mut world, wanted).expect("capable");
            let round = world.combat().expect("encounter").round;
            zero_all(&mut world);
            match current {
                EncounterMode::TurnBased => loop {
                    let state = world.combat().expect("encounter");
                    let actor = state.active.expect("a TB head");
                    if world.timeline().len() == 1 {
                        // The last turn: its end is the rollover.
                        zero_all(&mut world);
                    }
                    perform_action(&mut world, &CombatAction::EndTurn { actor }).expect("end");
                    if world.combat().expect("encounter").round != round {
                        break;
                    }
                },
                EncounterMode::RealTime => {
                    for _ in 0..4 {
                        crate::tick::tick(&mut world);
                    }
                }
            }
            let combat = world.combat().expect("encounter");
            assert_eq!(combat.round, round + 1, "boundary {index}");
            assert_eq!(combat.mode, wanted, "boundary {index}");
            let found = balances(&world);
            // The OnRoundStart pool: exactly +1 for everyone.
            assert!(
                found.iter().all(|(round_pool, _)| *round_pool == 1),
                "{index}: {found:?}"
            );
            // The OnTurnStart pool: everyone in RT, only the head in TB.
            let turn: Vec<u32> = found.iter().map(|(_, turn)| *turn).collect();
            match wanted {
                EncounterMode::RealTime => assert_eq!(turn, vec![1, 1], "boundary {index}"),
                EncounterMode::TurnBased => {
                    let head = combat.active.expect("head");
                    let expected: Vec<u32> = world
                        .combatants()
                        .iter()
                        .map(|(id, _)| u32::from(id == head))
                        .collect();
                    assert_eq!(turn, expected, "boundary {index}");
                }
            }
        }
    }

    /// `OnTick` counts: one delivery per advance that crosses a multiple, in
    /// RT ticks and in TB rollover jumps.
    #[test]
    fn on_tick_deliveries_are_counted_exactly() {
        use crpg_data::{ActionPoolTemplate, RefreshWire, TickPeriod};
        let tick_pool = |id: u128, period: u64| ActionPoolTemplate {
            id: Ulid::from_u128(id),
            max: 9,
            refresh: RefreshWire::OnTick(TickPeriod(period)),
        };
        let build = |periods: [u64; 3]| {
            let mut fixture = capable(4);
            fixture.ruleset.pools = vec![
                tick_pool(105, periods[0]),
                tick_pool(106, periods[1]),
                tick_pool(107, periods[2]),
            ];
            fixture
        };
        let current = |world: &World| -> Vec<Vec<u32>> {
            world
                .combatants()
                .iter()
                .map(|(_, state)| {
                    let mut all = vec![state.action_pool.current()];
                    all.extend(state.extra_pools.iter().map(|pool| pool.current()));
                    all
                })
                .collect()
        };

        // RT: periods 1, 3 and 4 over eight ticks.
        let fixture = build([1, 3, 4]);
        let (mut world, _) = fixture.start_rt(1, EncounterMode::RealTime);
        make_partial(&mut world, 9);
        for t in 1..=8_u32 {
            crate::tick::tick(&mut world);
            let expected = vec![t, t / 3, t / 4];
            for (index, balance) in current(&world).into_iter().enumerate() {
                assert_eq!(balance, expected, "combatant {index}, tick {t}");
            }
        }

        // TB: round_ticks 4 jumps; periods 1, 3 and 5 gain one per crossing
        // advance, however many multiples a jump passes (0..4, 4..8, 8..12
        // and 12..16 cross 5 at none, one, one and one of them).
        let fixture = build([1, 3, 5]);
        let (mut world, ids) = fixture.start(1);
        make_partial(&mut world, 9);
        for rollover in 1..=4_u32 {
            for actor in [ids[1], ids[0]] {
                perform_action(&mut world, &CombatAction::EndTurn { actor }).expect("end");
            }
            let expected = vec![rollover, rollover, [0, 1, 2, 3][rollover as usize - 1]];
            for (index, balance) in current(&world).into_iter().enumerate() {
                assert_eq!(balance, expected, "combatant {index}, rollover {rollover}");
            }
        }
    }
}

/// R7 (B22) and R5 (B14): the legacy-shape predicates and the synthetic
/// bonus identities, crate-private.
#[cfg(test)]
mod surface_tests {
    use super::support::Fixture;
    use super::*;

    /// A legacy-shaped definition from the standard fixture.
    fn legacy() -> CombatDefinition {
        let (world, _) = Fixture::standard().start(1);
        world.combat().expect("encounter").definition.clone()
    }

    fn dice(text: &str) -> DiceExpr {
        text.parse().expect("test dice parse")
    }

    /// Every ability-level departure from the legacy shape is non-legacy.
    #[test]
    fn ability_is_legacy_follows_its_table() {
        let base = legacy();
        let primary = base.pools[0].id;
        let entry = base.abilities[0].clone();
        assert!(ability_is_legacy(&entry, primary), "the baseline");
        type Edit = fn(&mut AbilityDefinition);
        let table: [(&str, Edit); 13] = [
            ("target stat", |e| {
                e.defense = AbilityDefense::TargetStat { stat: "x".into() }
            }),
            ("constant", |e| e.defense = AbilityDefense::Constant(1)),
            ("actor stat", |e| {
                e.defense = AbilityDefense::ActorStat { stat: "x".into() }
            }),
            ("ends turn", |e| e.ends_turn = false),
            ("effect", |e| e.effect = Some(Ulid::from_u128(1))),
            ("natural die", |e| e.natural_die = Some(0)),
            ("two costs", |e| {
                let first = e.costs[0];
                e.costs.push(first)
            }),
            ("other pool", |e| {
                e.costs[0].0 = ResourcePoolId(Ulid::from_u128(7))
            }),
            ("recovery", |e| e.recovery_ticks = Some(3)),
            ("repeats", |e| e.repeats_in_real_time = true),
            ("bonus stats", |e| e.bonus_stats.push("x".into())),
            ("damage dice", |e| {
                e.damage_dice.push((Outcome::Success, dice("1d4")))
            }),
            ("range", |e| e.range = Some(Fx16_16::from_raw(65536))),
        ];
        for (name, edit) in table {
            let mut changed = entry.clone();
            edit(&mut changed);
            assert!(!ability_is_legacy(&changed, primary), "{name}");
        }
    }

    /// Every definition-level departure from the legacy shape is non-legacy.
    #[test]
    fn definition_is_legacy_follows_its_table() {
        let base = legacy();
        assert!(definition_is_legacy(&base), "the baseline");
        type Edit = fn(&mut CombatDefinition);
        let table: [(&str, Edit); 7] = [
            ("derived", |d| {
                d.derived.push(DerivedStat {
                    name: "x".into(),
                    formula: IntFormula::Literal(1),
                })
            }),
            ("initiative", |d| {
                d.initiative = Some(InitiativeRule {
                    dice: dice("1d20"),
                    bonus_stats: Vec::new(),
                })
            }),
            ("second ability", |d| {
                let extra = d.abilities[0].clone();
                d.abilities.push(extra)
            }),
            ("second pool", |d| {
                let extra = d.pools[0];
                d.pools.push(extra)
            }),
            ("effects", |d| {
                d.effects.push(EffectDefinition {
                    effect: Ulid::from_u128(1),
                    aim: EffectAim::Slf,
                    mod_type: "x".into(),
                    policy: StackingPolicy::StackAll,
                    modifiers: Vec::new(),
                    duration_rounds: 1,
                    grants: Vec::new(),
                })
            }),
            ("bonus stats", |d| {
                d.abilities[0].bonus_stats.push("x".into())
            }),
            ("damage dice", |d| {
                d.abilities[0]
                    .damage_dice
                    .push((Outcome::Success, dice("1d4")))
            }),
        ];
        for (name, edit) in table {
            let mut changed = base.clone();
            edit(&mut changed);
            assert!(!definition_is_legacy(&changed), "{name}");
        }
    }

    fn view_of(ids: &[u128]) -> Vec<Modifier> {
        let tag = RollTag(Interners::new().intern_tag("probe"));
        ids.iter()
            .map(|id| Modifier {
                id: Ulid::from_u128(*id),
                source: SourceRef {
                    kind: "probe".to_owned(),
                    id: Ulid::from_u128(0),
                },
                target: ModifierTarget::Roll(tag),
                op: ModOp::Add(StatValue::Int(1)),
                mod_type: ModTypeId("probe".to_owned()),
                name: None,
                condition: None,
                priority: 0,
            })
            .collect()
    }

    /// B14: the k-th synthetic modifier takes the k-th smallest unused id
    /// from one.
    #[test]
    fn synthetic_bonus_ids_skip_the_ids_a_view_uses() {
        let tag = RollTag(Interners::new().intern_tag("probe"));
        let ability = Ulid::from_u128(103);
        let ids = |view: &[u128], count: usize| -> Vec<u128> {
            bonus_modifiers(ability, &vec![5; count], tag, &view_of(view))
                .iter()
                .map(|modifier| modifier.id.to_u128())
                .collect()
        };
        assert_eq!(ids(&[], 2), [1, 2]);
        assert_eq!(
            ids(&[1], 2),
            [2, 3],
            "an authored ...01 pushes the first to ...02"
        );
        assert_eq!(ids(&[1, 3], 3), [2, 4, 5]);
        assert_eq!(ids(&[2, 9], 1), [1]);
        let first = &bonus_modifiers(ability, &[4], tag, &[])[0];
        assert_eq!(first.mod_type.0, COMBAT_BONUS_MOD_TYPE);
        assert_eq!(first.source.kind, BONUS_SOURCE_KIND);
        assert_eq!(first.source.id, ability);
        assert_eq!(first.op, ModOp::Add(StatValue::Int(4)));
        assert_eq!(
            (first.name.clone(), first.condition.clone(), first.priority),
            (None, None, 0)
        );
        assert_eq!(first.target, ModifierTarget::Roll(tag));
    }
}

/// R9, R12 (B14, B19): the crate-private plan and projection, which no public
/// output exposes. A self-targeted view's bonus lists are invisible in the
/// margin (both rolls fold the same modifiers), so the plan is inspected.
#[cfg(test)]
mod draw_tests {
    use super::support::draws::{defend_opposed, grant, set_tags};
    use super::support::surface::{
        act, always_success, attach_to_ability, edit_ability, effect_doc, modifier, start,
    };
    use super::support::Fixture;
    use super::*;
    use serde_json::json;

    fn plan_of(
        world: &World,
        ability: Ulid,
        actor: EntityId,
        target: EntityId,
    ) -> (ActionPlan, Interners) {
        let definition = &world.combat().expect("encounter").definition;
        let entry = ability_entry(definition, ability).expect("listed").clone();
        let scratch = world.interners().clone();
        let plan = action_plan(world, scratch.clone(), &entry, actor, target).expect("plan");
        (plan, scratch)
    }

    fn ids_and_values(view: &[Modifier]) -> Vec<(u128, ModOp)> {
        view.iter()
            .map(|modifier| (modifier.id.to_u128(), modifier.op.clone()))
            .collect()
    }

    /// B14: one view for a self-targeted use holds the actor list and then
    /// the opposing list, under consecutive ids; two views otherwise.
    #[test]
    fn the_bonus_lists_concatenate_in_one_view_when_self_targeted() {
        let mut fixture = Fixture::standard();
        defend_opposed(&mut fixture, "1d8", &["beta"]);
        edit_ability(&mut fixture, |ability| {
            ability.allow_self_target = true;
            ability.bonus_stats = Some(vec!["alpha".to_owned()]);
        });
        let ability = fixture.ability;
        let (world, ids) = start(&fixture, 1);
        let (a, b) = (ids[0], ids[1]);
        let int = |value: i32| ModOp::Add(StatValue::Int(value));

        let (own, _) = plan_of(&world, ability, b, b);
        assert_eq!(
            ids_and_values(&own.actor_mods),
            vec![(1, int(6)), (2, int(7))],
            "B's alpha then B's beta, one view"
        );
        assert!(own.target_mods.is_empty());

        let (apart, _) = plan_of(&world, ability, b, a);
        assert_eq!(ids_and_values(&apart.actor_mods), vec![(1, int(6))]);
        assert_eq!(
            ids_and_values(&apart.target_mods),
            vec![(1, int(6))],
            "A's beta, in A's own view"
        );
    }

    /// B19: the projection is the placement tags plus the grants of every
    /// unexpired attachment, as scratch handles; the placement tags are
    /// carried sorted and distinct.
    #[test]
    fn the_tag_projection_follows_the_attachments() {
        let mut fixture = Fixture::standard();
        always_success(&mut fixture);
        let creature = fixture.creature_a;
        set_tags(&mut fixture, creature, &["zed", "ant", "zed"]);
        attach_to_ability(
            &mut fixture,
            grant(
                effect_doc(
                    141,
                    "target",
                    "probe-type",
                    "stack_all",
                    vec![modifier(142, json!({"type": "roll"}), "add", 1)],
                    2,
                ),
                &["hasted", "ant"],
            ),
        );
        let ability = fixture.ability;
        let (mut world, ids) = start(&fixture, 1);
        let (a, b) = (ids[0], ids[1]);
        assert_eq!(world.combatants().get(a).expect("A").tags(), ["ant", "zed"]);
        assert!(world.combatants().get(b).expect("B").tags().is_empty());

        act(&mut world, b, ability, a);
        let definition = world.combat().expect("encounter").definition.clone();
        let holder = world.combatants().get(a).expect("A").clone();
        let expires = holder.attached()[0].expires_round;
        let names = |round: u32| {
            let mut scratch = world.interners().clone();
            let tags = combatant_tags(&definition, &holder, round, &mut scratch);
            let mut found: Vec<String> = ["ant", "hasted", "zed"]
                .into_iter()
                .filter(|name| {
                    scratch
                        .tag(name)
                        .is_some_and(|handle| tags.contains(&handle))
                })
                .map(str::to_owned)
                .collect();
            found.sort();
            assert_eq!(found.len(), tags.len(), "no other tag");
            found
        };
        assert_eq!(names(0), ["ant", "hasted", "zed"], "while attached");
        assert_eq!(names(expires - 1), ["ant", "hasted", "zed"]);
        assert_eq!(names(expires), ["ant", "zed"], "after its expiry");
    }

    /// B19: the plan carries the projection for both participants, and the
    /// self-targeted case shares one projection.
    #[test]
    fn plan_carries_the_tag_projection_for_actor_and_target() {
        let mut fixture = Fixture::standard();
        always_success(&mut fixture);
        let creature_a = fixture.creature_a;
        let creature_b = fixture.creature_b;
        set_tags(&mut fixture, creature_a, &["zed", "ant", "zed"]);
        set_tags(&mut fixture, creature_b, &["solo"]);
        attach_to_ability(
            &mut fixture,
            grant(
                effect_doc(
                    141,
                    "target",
                    "probe-type",
                    "stack_all",
                    vec![modifier(142, json!({"type": "roll"}), "add", 1)],
                    2,
                ),
                &["hasted"],
            ),
        );
        let ability = fixture.ability;
        let (mut world, ids) = start(&fixture, 1);
        let (a, b) = (ids[0], ids[1]);

        // Attach the granting effect to A: B acts first.
        act(&mut world, b, ability, a);
        // A acts on B, attaching the effect to B too.
        act(&mut world, a, ability, b);

        let (plan, _scratch) = plan_of(&world, ability, b, a);
        // Actor (B): creature tags {solo} plus grant {hasted}.
        assert_eq!(plan.actor_tags.len(), 2);
        // Target (A): creature tags {ant, zed} plus grant {hasted}.
        assert_eq!(plan.target_tags.len(), 3);

        // Self-targeted case: one projection shared by both.
        let mut fixture = Fixture::standard();
        always_success(&mut fixture);
        let creature_b = fixture.creature_b;
        set_tags(&mut fixture, creature_b, &["solo"]);
        edit_ability(&mut fixture, |ability| ability.allow_self_target = true);
        attach_to_ability(
            &mut fixture,
            grant(
                effect_doc(
                    141,
                    "target",
                    "probe-type",
                    "stack_all",
                    vec![modifier(142, json!({"type": "roll"}), "add", 1)],
                    2,
                ),
                &["hasted"],
            ),
        );
        let ability = fixture.ability;
        let (mut world, ids) = start(&fixture, 2);
        let b = ids[1];
        act(&mut world, b, ability, b);
        let (plan, _scratch) = plan_of(&world, ability, b, b);
        assert_eq!(plan.actor_tags, plan.target_tags);
        assert_eq!(plan.actor_tags.len(), 2);
    }

    /// B14: the opposing synthetic bonus id skips ids already present in the
    /// target view.
    #[test]
    fn opposing_synthetic_bonus_ids_skip_the_target_views_ids() {
        let mut fixture = Fixture::standard();
        always_success(&mut fixture);
        defend_opposed(&mut fixture, "1d8", &["beta"]);
        attach_to_ability(
            &mut fixture,
            effect_doc(
                141,
                "target",
                "probe-type",
                "stack_all",
                vec![modifier(1, json!({"type": "dc"}), "add", 5)],
                3,
            ),
        );
        let ability = fixture.ability;
        let (mut world, ids) = start(&fixture, 1);
        let (a, b) = (ids[0], ids[1]);
        act(&mut world, b, ability, a);
        perform_action(&mut world, &CombatAction::EndTurn { actor: a }).expect("end");
        let (plan, _) = plan_of(&world, ability, b, a);
        let target_ids: Vec<u128> = plan.target_mods.iter().map(|m| m.id.to_u128()).collect();
        assert!(target_ids.contains(&1), "the effect modifier is present");
        assert!(target_ids.contains(&2), "the opposing synthetic skips id 1");
    }
}
/// T139b: the transition facts that join and leave settle with (B27, B30).
/// The facts are crate-visible, so these tests live beside the code; the
/// observable behaviour is in `tests/creature_join.rs` and
/// `tests/creature_exit.rs`.
#[cfg(test)]
mod join_leave_facts_tests {
    use crpg_core::{EntityId, Ulid};
    use crpg_data::LateJoinWire;

    use super::support::creature::{add_outsider, set_hooks};
    use super::support::rt::{capable, capable_trio};
    use super::support::Fixture;
    use super::*;

    fn bound(fixture: &Fixture) -> World {
        World::new_in_area(5, fixture.area)
    }

    fn begin(fixture: &Fixture, world: &mut World, mode: EncounterMode) {
        fixture
            .with_spec(|spec| start_encounter_with_members(world, spec, mode, &[]))
            .expect("the encounter starts");
    }

    fn ids(world: &World) -> Vec<EntityId> {
        world.combatants().iter().map(|(id, _)| id).collect()
    }

    fn end(world: &mut World, actor: EntityId) -> TransitionFacts {
        perform_action_tracked(world, &CombatAction::EndTurn { actor })
            .expect("the turn ends")
            .1
    }

    /// E7: B's `EndTurn` flushes the pending joiner, which becomes the head
    /// with one `TurnStart`, reported as `turn_started == (J, 0)`. Control:
    /// under `next_round` the same `EndTurn` reports A.
    #[test]
    fn e7_pending_flush_reports_the_joiner_as_head() {
        for (late, expect_joiner) in [
            (Some(LateJoinWire::AfterActive), true),
            (Some(LateJoinWire::NextRound), false),
        ] {
            let mut fixture = Fixture::standard();
            add_outsider(&mut fixture, 133, 143);
            set_hooks(&mut fixture, None, late, None);
            let mut world = bound(&fixture);
            let j = fixture
                .register(&mut world, Ulid::from_u128(133))
                .expect("registers");
            begin(&fixture, &mut world, EncounterMode::TurnBased);
            let (a, b) = (ids(&world)[0], ids(&world)[1]);
            join_encounter(
                &mut world,
                &Entrant {
                    entity: j,
                    initiative: 5,
                },
            )
            .expect("J joins");
            let facts = end(&mut world, b);
            let head = if expect_joiner { j } else { a };
            assert_eq!(
                facts,
                TransitionFacts {
                    turn_started: Some((head, 0)),
                    ..TransitionFacts::default()
                },
                "{late:?}"
            );
        }
    }

    /// E14: the facts of each leave. A non-head leave reports nothing; the
    /// head's reports the next head; the last combatant's reports the end of
    /// an unfinished encounter; a leave from a terminal encounter reports
    /// nothing; an RT leave below two alive reports the end; a leave at a
    /// boundary applies the pending switch.
    #[test]
    fn e14_leave_reports_what_it_settled() {
        let trio = Fixture::trio();
        let mut world = bound(&trio);
        begin(&trio, &mut world, EncounterMode::TurnBased);
        let (a, b, c) = (ids(&world)[0], ids(&world)[1], ids(&world)[2]);
        let encounter = world.combat().expect("combat").definition.encounter;

        // A non-head leave: nothing settles.
        let mut run = world.clone();
        assert_eq!(
            leave_encounter_tracked(&mut run, b),
            Ok(TransitionFacts::default())
        );
        // The head leaves: the next head starts its turn in the same round.
        let mut run = world.clone();
        assert_eq!(
            leave_encounter_tracked(&mut run, c),
            Ok(TransitionFacts {
                turn_started: Some((b, 0)),
                ..TransitionFacts::default()
            })
        );
        // Control: the despawn reports the same facts.
        let mut despawned = world.clone();
        assert_eq!(
            despawned.despawn_tracked(c),
            (
                true,
                TransitionFacts {
                    turn_started: Some((b, 0)),
                    ..TransitionFacts::default()
                }
            )
        );
        // The head leaves with one other alive: the encounter ends.
        let mut run = world.clone();
        leave_encounter_tracked(&mut run, a).expect("A leaves");
        assert_eq!(
            leave_encounter_tracked(&mut run, c),
            Ok(TransitionFacts {
                encounter_ended: Some((encounter, 0)),
                ..TransitionFacts::default()
            })
        );
        // The last combatant leaves: the unfinished encounter is released
        // and reported as ended once.
        let mut run = world.clone();
        leave_encounter_tracked(&mut run, a).expect("A leaves");
        leave_encounter_tracked(&mut run, b).expect("B leaves");
        assert!(run.combat().is_some());
        assert_eq!(
            leave_encounter_tracked(&mut run, c),
            Ok(TransitionFacts {
                encounter_ended: Some((encounter, 0)),
                ..TransitionFacts::default()
            })
        );
        assert!(run.combat().is_none());
        // A terminal encounter reports no second end.
        let mut run = world.clone();
        leave_encounter_tracked(&mut run, c).expect("C leaves");
        leave_encounter_tracked(&mut run, b).expect("B leaves, the head");
        assert_eq!(run.combat().expect("combat").active, None);
        assert_eq!(
            leave_encounter_tracked(&mut run, a),
            Ok(TransitionFacts::default())
        );
    }

    /// E14: RT drops below two alive on a leave and reports the end; a
    /// boundary leave applies a pending switch.
    #[test]
    fn e14_rt_and_boundary_leaves() {
        let rt = capable(8);
        let mut world = bound(&rt);
        begin(&rt, &mut world, EncounterMode::RealTime);
        let encounter = world.combat().expect("combat").definition.encounter;
        let leaver = ids(&world)[0];
        assert_eq!(
            leave_encounter_tracked(&mut world, leaver),
            Ok(TransitionFacts {
                encounter_ended: Some((encounter, 0)),
                ..TransitionFacts::default()
            })
        );

        // The active combatant is last on the timeline and leaves with a
        // switch pending: the rollover applies it.
        let trio = capable_trio(8);
        let mut world = bound(&trio);
        begin(&trio, &mut world, EncounterMode::TurnBased);
        let (a, b, c) = (ids(&world)[0], ids(&world)[1], ids(&world)[2]);
        end(&mut world, c);
        end(&mut world, b);
        assert_eq!(world.combat().expect("combat").active, Some(a));
        request_mode(&mut world, EncounterMode::RealTime).expect("requested");
        let facts = leave_encounter_tracked(&mut world, a).expect("A leaves");
        assert_eq!(
            facts.mode_changed.map(|(mode, _)| mode),
            Some(EncounterMode::RealTime)
        );
        assert_eq!(
            facts.round_started,
            facts.mode_changed.map(|(_, round)| round)
        );
        assert_eq!(facts.turn_started, None);
        assert_eq!(facts.encounter_ended, None);
        assert_eq!(
            world.combat().expect("combat").mode,
            EncounterMode::RealTime
        );
    }
}
