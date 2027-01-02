//! Private combat intents for `crpgc replay --campaign` (T016d, T017f) and
//! `crpgc play` (T146, T199d).
//!
//! The caller-owns-payload rule means this crate decides what a combat
//! payload means. This module decodes the version-1 grammar
//! (`{"combat": 1, "op": "init" | "attack" | "end"}`) onto exactly the two
//! public sim operations (`start_encounter`, `perform_action`) through a
//! transient borrowed spec that `GameDefinition::spec_tables` provides from
//! the compiled definition (T199d). It owns decode and bind glue only; combat
//! semantics stay in `crpg-sim`, replay semantics stay in `crpg-testkit`, and
//! validation semantics stay in `crpg-data`. Nothing outside this crate may
//! import it.
//!
//! `play` has no payloads: it asks `crpg_sim::legal_actions` for the options
//! and calls [`CombatAdapter::perform`], which performs the same identity
//! binding and reports the same [`Applied`] observation as the payload path.
//! Starting the encounter goes through [`CombatAdapter::start`], the same
//! spec assembly and binding assertions the `init` payload uses.

use std::collections::BTreeMap;
use std::str::FromStr;

use crpg_core::{EntityId, Ulid};
use crpg_game::GameDefinition;
use crpg_sim::{ActionOutcome, World};

/// Builds the caller-owned combat apply closure over a compiled definition.
///
/// The returned closure owns the definition, the placement-to-runtime map,
/// and the initialized flag, satisfying the existing `ApplyInput` lifetime.
/// Only `start_encounter` and `perform_action` mutate `World`; the action
/// result is discarded without naming further types.
pub(crate) fn combat_intents(definition: GameDefinition) -> crpg_testkit::ApplyInput {
    let mut adapter = CombatAdapter::new(definition);
    Box::new(move |world: &mut World, payload: &serde_json::Value| adapter.apply(world, payload))
}

/// What one decoded payload did to the world, for the T145 terminal viewer.
///
/// `apply` throws this away; `crpgc demo` reads it to print one block per
/// replay intent. It carries only authored identities plus the public sim
/// result, never sim-internal state.
pub(crate) enum Applied {
    /// The encounter was bound and published.
    Init,
    /// One authoritative ability use resolved.
    Attack {
        /// Authored placement of the acting combatant.
        actor: Ulid,
        /// Authored ability identity used.
        ability: Ulid,
        /// Authored placement of the targeted combatant.
        target: Ulid,
        /// Runtime entity of the target, for post-action health reads.
        target_entity: EntityId,
        /// The public sim result; `None` when an RT order was stored.
        outcome: Option<ActionOutcome>,
    },
    /// The acting combatant completed its turn.
    End {
        /// Authored placement of the acting combatant.
        actor: Ulid,
    },
}

/// Owned combat decode/bind state for one playback.
pub(crate) struct CombatAdapter {
    /// Owned compiled definition; the spec comes from its spec tables.
    definition: GameDefinition,
    /// Authored placement identity to runtime entity, bound at init.
    entities: BTreeMap<Ulid, EntityId>,
    /// Whether `init` has been accepted.
    initialized: bool,
}

impl CombatAdapter {
    /// Wraps a compiled definition in an uninitialized adapter.
    pub(crate) fn new(definition: GameDefinition) -> Self {
        Self {
            definition,
            entities: BTreeMap::new(),
            initialized: false,
        }
    }

    /// Binds and publishes `encounter` in `world`, exactly as the `init`
    /// payload does, and records the placement-to-runtime binding.
    ///
    /// `play` uses this instead of a payload; the assertions are the same
    /// ones replay depends on, so a terminal fight starts over content that
    /// the goldens already pin.
    pub(crate) fn start(&mut self, world: &mut World, encounter: Ulid) -> Result<(), String> {
        self.apply_init(world, encounter)
    }

    /// Performs one already-listed action and reports the same observation
    /// [`Self::step`] reports for a decoded payload.
    ///
    /// `play` obtains `action` from [`crpg_sim::legal_actions`], so this adds
    /// no rule: the controller still revalidates, and the adapter only maps
    /// runtime entities back to authored placements for printing. A `Stop`
    /// action is not produced by a turn-based encounter and reports the
    /// controller's own rejection; this method invents nothing.
    pub(crate) fn perform(
        &mut self,
        world: &mut World,
        action: &crpg_sim::CombatAction,
    ) -> Result<Applied, String> {
        if !self.initialized {
            return Err("combat not initialized".to_string());
        }
        let actor = match *action {
            crpg_sim::CombatAction::UseAbility { actor, .. }
            | crpg_sim::CombatAction::EndTurn { actor }
            | crpg_sim::CombatAction::Stop { actor } => actor,
        };
        let actor_placement = self.placement_of(actor)?;
        let outcome = crpg_sim::perform_action(world, action)
            .map_err(|error| format!("play failed: {error}"))?;
        match *action {
            crpg_sim::CombatAction::UseAbility {
                ability, target, ..
            } => Ok(Applied::Attack {
                actor: actor_placement,
                ability,
                target: self.placement_of(target)?,
                target_entity: target,
                outcome,
            }),
            crpg_sim::CombatAction::EndTurn { .. } => Ok(Applied::End {
                actor: actor_placement,
            }),
            crpg_sim::CombatAction::Stop { .. } => Err("play failed: unexpected stop".to_string()),
        }
    }

    /// Resolves one bound runtime entity back to its authored placement.
    fn placement_of(&self, entity: EntityId) -> Result<Ulid, String> {
        self.entities
            .iter()
            .find_map(|(placement, bound)| (*bound == entity).then_some(*placement))
            .ok_or_else(|| format!("unknown runtime identity: {entity:?}"))
    }

    /// Decodes one payload and executes only the public sim operation.
    fn apply(&mut self, world: &mut World, payload: &serde_json::Value) -> Result<(), String> {
        self.step(world, payload).map(|_| ())
    }

    /// Decodes one payload, executes the public sim operation, and reports
    /// what it did.
    ///
    /// Decode precedence, binding assertions, and sim calls are exactly the
    /// ones [`Self::apply`] has always used; the observation is additive and
    /// changes no behaviour.
    pub(crate) fn step(
        &mut self,
        world: &mut World,
        payload: &serde_json::Value,
    ) -> Result<Applied, String> {
        let object = payload
            .as_object()
            .ok_or_else(|| "malformed combat payload: expected object".to_string())?;
        if object.get("combat").and_then(|value| value.as_u64()) != Some(1) {
            return Err("unsupported combat payload version".to_string());
        }
        let op = object
            .get("op")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        if op != "init" && op != "attack" && op != "end" {
            return Err("unknown combat op".to_string());
        }
        let allowed: &[&str] = if op == "init" {
            &["combat", "op", "encounter"]
        } else if op == "attack" {
            &["combat", "op", "actor", "ability", "target"]
        } else {
            &["combat", "op", "actor"]
        };
        let mut extra: Vec<&String> = object
            .keys()
            .filter(|key| !allowed.contains(&key.as_str()))
            .collect();
        extra.sort();
        if let Some(field) = extra.first() {
            return Err(format!("malformed combat {op}: unknown field {field}"));
        }
        if op == "init" {
            let encounter = decode_ulid(object, op, "encounter")?;
            self.apply_init(world, encounter)?;
            return Ok(Applied::Init);
        }
        let actor = decode_ulid(object, op, "actor")?;
        if op == "end" {
            self.apply_end(world, actor)?;
            return Ok(Applied::End { actor });
        }
        let ability = decode_ulid(object, op, "ability")?;
        let target = decode_ulid(object, op, "target")?;
        let (target_entity, outcome) = self.apply_attack(world, actor, ability, target)?;
        Ok(Applied::Attack {
            actor,
            ability,
            target,
            target_entity,
            outcome,
        })
    }

    /// Binds the named encounter and publishes it through `start_encounter`.
    fn apply_init(&mut self, world: &mut World, encounter_id: Ulid) -> Result<(), String> {
        if self.initialized {
            return Err("duplicate combat init".to_string());
        }
        let (participants, expected_ability) = {
            let tables = self.definition.spec_tables();
            let spec = tables
                .encounter(encounter_id)
                .ok_or_else(|| format!("unknown encounter {encounter_id}"))?;
            let participants: Vec<Ulid> = spec
                .encounter
                .participants
                .iter()
                .map(|participant| participant.placement)
                .collect();
            let expected_ability = spec.ruleset.abilities.first().copied();
            crpg_sim::start_encounter(world, &spec)
                .map_err(|error| format!("init failed: {error}"))?;
            (participants, expected_ability)
        };
        let bound: Vec<(EntityId, Ulid)> = world
            .combatants()
            .iter()
            .map(|(entity, combatant)| (entity, combatant.placement()))
            .collect();
        if bound.len() != participants.len() {
            return Err(format!(
                "init failed: placement binding mismatch ({} combatants, {} participants)",
                bound.len(),
                participants.len()
            ));
        }
        for (index, (entity, placement)) in bound.iter().enumerate() {
            let expected = participants[index];
            if *placement != expected {
                return Err(format!(
                    "init failed: placement binding mismatch at index {index} (expected {expected}, found {placement})"
                ));
            }
            self.entities.insert(expected, *entity);
        }
        let definition_ability = world
            .combat()
            .ok_or_else(|| "init failed: missing encounter state".to_string())?
            .definition
            .ability;
        let expected_ability =
            expected_ability.ok_or_else(|| "init failed: ruleset lists no ability".to_string())?;
        if definition_ability != expected_ability {
            return Err(format!(
                "init failed: ability binding mismatch (expected {expected_ability}, found {definition_ability})"
            ));
        }
        self.initialized = true;
        Ok(())
    }

    /// Resolves bound placements and applies one authoritative action,
    /// returning the target entity and the public sim result.
    fn apply_attack(
        &mut self,
        world: &mut World,
        actor_placement: Ulid,
        ability: Ulid,
        target_placement: Ulid,
    ) -> Result<(EntityId, Option<ActionOutcome>), String> {
        if !self.initialized {
            return Err("combat not initialized".to_string());
        }
        let actor = self
            .entities
            .get(&actor_placement)
            .copied()
            .ok_or_else(|| format!("unknown combat identity actor: {actor_placement}"))?;
        let target = self
            .entities
            .get(&target_placement)
            .copied()
            .ok_or_else(|| format!("unknown combat identity target: {target_placement}"))?;
        let outcome = crpg_sim::perform_action(
            world,
            &crpg_sim::CombatAction::UseAbility {
                actor,
                ability,
                target,
            },
        )
        .map_err(|error| format!("attack failed: {error}"))?;
        Ok((target, outcome))
    }

    /// Completes the bound actor's turn without spending, drawing, damage,
    /// or effect. The initialized guard runs before identity resolution,
    /// exactly like `apply_attack`; sim turn-holding checks run last.
    fn apply_end(&mut self, world: &mut World, actor_placement: Ulid) -> Result<(), String> {
        if !self.initialized {
            return Err("combat not initialized".to_string());
        }
        let actor = self
            .entities
            .get(&actor_placement)
            .copied()
            .ok_or_else(|| format!("unknown combat identity actor: {actor_placement}"))?;
        crpg_sim::perform_action(world, &crpg_sim::CombatAction::EndTurn { actor })
            .map_err(|error| format!("end failed: {error}"))
            .and_then(require_end_outcome)
    }
}

/// Guards the defensive successful-result shape of an accepted `end`.
///
/// Pure: no World access, no sim backend, no public API. `None` (the only
/// result the controller returns for `EndTurn`) maps to `Ok(())`; an
/// impossible `Some(_)` maps to the exact internal-violation report. The
/// caller reports it and aborts playback; the already-successful call is
/// not claimed to have rolled back, so no cloning machinery exists for
/// this branch.
fn require_end_outcome<T>(outcome: Option<T>) -> Result<(), String> {
    match outcome {
        None => Ok(()),
        Some(_) => Err("end failed: unexpected outcome".to_string()),
    }
}

/// Decodes one required ULID string field in payload order.
fn decode_ulid(
    object: &serde_json::Map<String, serde_json::Value>,
    op: &str,
    field: &str,
) -> Result<Ulid, String> {
    let text = object
        .get(field)
        .and_then(|value| value.as_str())
        .ok_or_else(|| format!("malformed combat {op}: {field} must be a ULID string"))?;
    Ulid::from_str(text).map_err(|_| format!("malformed combat {op}: invalid {field}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crpg_data::{Document, Faction, FactionRelation, OverrideValue, SourcePath};
    use crpg_sim::Hostility;
    use serde_json::json;

    /// The checked-in fixture campaign root for `slug`.
    fn campaign_root(slug: &str) -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("campaigns")
            .join("fixtures")
            .join(slug)
    }

    /// Loads the checked-in combat campaign through the production collector
    /// and `crpg_game::compile`.
    fn load_combat_basic() -> GameDefinition {
        let files = crate::collect_campaign_files(&campaign_root("combat_basic"))
            .expect("combat_basic collects");
        assert_eq!(files.len(), 14);
        let definition = crpg_game::compile(&files, "0.1.0")
            .expect("combat_basic compiles")
            .definition;
        assert!(crpg_data::validate(definition.campaign()).is_empty());
        definition
    }

    /// Loads the checked-in srd campaign through the production collector
    /// and `crpg_game::compile`.
    fn load_combat_srd() -> GameDefinition {
        let files = crate::collect_campaign_files(&campaign_root("combat_srd"))
            .expect("combat_srd collects");
        assert_eq!(files.len(), 17);
        let definition = crpg_game::compile(&files, "0.1.0")
            .expect("combat_srd compiles")
            .definition;
        assert!(crpg_data::validate(definition.campaign()).is_empty());
        definition
    }

    /// The `combat_basic` files in memory, ready for in-memory edits.
    fn combat_basic_files() -> BTreeMap<SourcePath, Vec<u8>> {
        let files = crate::collect_campaign_files(&campaign_root("combat_basic"))
            .expect("combat_basic collects");
        assert_eq!(files.len(), 14);
        files
    }

    /// Rewrites one in-memory document through `read_document`/`write_document`.
    fn edit_files(
        files: &mut BTreeMap<SourcePath, Vec<u8>>,
        logical: &str,
        apply: impl FnOnce(&mut Document),
    ) {
        let key: SourcePath = logical.parse().expect("valid logical path");
        let bytes = files.get(&key).expect("document is present");
        let mut document = crpg_data::read_document(bytes).expect("document decodes");
        apply(&mut document);
        let written = crpg_data::write_document(&document).expect("document writes");
        files.insert(key, written);
    }

    /// Inserts one new in-memory document through `write_document`.
    fn put_files(files: &mut BTreeMap<SourcePath, Vec<u8>>, logical: &str, document: &Document) {
        let key: SourcePath = logical.parse().expect("valid logical path");
        let written = crpg_data::write_document(document).expect("document writes");
        files.insert(key, written);
    }

    fn hero() -> Ulid {
        Ulid::from_u128(14)
    }

    fn goblin() -> Ulid {
        Ulid::from_u128(15)
    }

    fn srd_hero() -> Ulid {
        Ulid::from_u128(34)
    }

    fn srd_goblin() -> Ulid {
        Ulid::from_u128(35)
    }

    fn srd_encounter() -> Ulid {
        Ulid::from_u128(44)
    }

    fn end_payload(actor: Ulid) -> serde_json::Value {
        json!({
            "combat": 1,
            "op": "end",
            "actor": actor.to_string(),
        })
    }

    fn ability() -> Ulid {
        Ulid::from_u128(19)
    }

    fn encounter() -> Ulid {
        Ulid::from_u128(21)
    }

    fn init_payload() -> serde_json::Value {
        json!({
            "combat": 1,
            "op": "init",
            "encounter": encounter().to_string(),
        })
    }

    fn attack_payload(actor: Ulid, target: Ulid) -> serde_json::Value {
        json!({
            "combat": 1,
            "op": "attack",
            "actor": actor.to_string(),
            "ability": ability().to_string(),
            "target": target.to_string(),
        })
    }

    /// Serialized full-world bytes for rollback comparison.
    fn world_bytes(world: &World) -> Vec<u8> {
        serde_json::to_vec(world).expect("world serializes")
    }

    #[test]
    fn init_publishes_binding_and_first_attack_succeeds() {
        let mut adapter = CombatAdapter::new(load_combat_basic());
        let mut world = World::new(0);
        adapter
            .apply(&mut world, &init_payload())
            .expect("init applies");
        assert!(adapter.initialized);
        assert_eq!(adapter.entities.len(), 2);
        let before = world_bytes(&world);
        // The goblin (initiative 9) holds the opening turn.
        adapter
            .apply(&mut world, &attack_payload(goblin(), hero()))
            .expect("opening attack applies");
        assert_ne!(before, world_bytes(&world));
        assert!(adapter.initialized);
        assert_eq!(adapter.entities.len(), 2);
    }

    #[test]
    fn decode_precedence_names_first_failure() {
        let mut adapter = CombatAdapter::new(load_combat_basic());
        let mut world = World::new(0);
        // Non-object beats everything.
        assert_eq!(
            adapter
                .apply(&mut world, &json!([1, 2]))
                .expect_err("array"),
            "malformed combat payload: expected object"
        );
        // Version beats op.
        assert_eq!(
            adapter
                .apply(&mut world, &json!({"op": "init"}))
                .expect_err("missing version"),
            "unsupported combat payload version"
        );
        assert_eq!(
            adapter
                .apply(&mut world, &json!({"combat": 2, "op": "init"}))
                .expect_err("wrong version"),
            "unsupported combat payload version"
        );
        assert_eq!(
            adapter
                .apply(&mut world, &json!({"combat": "1", "op": "init"}))
                .expect_err("string version"),
            "unsupported combat payload version"
        );
        // Unknown op beats unknown fields and missing ULIDs.
        assert_eq!(
            adapter
                .apply(&mut world, &json!({"combat": 1, "op": "retreat"}))
                .expect_err("unknown op"),
            "unknown combat op"
        );
        assert_eq!(
            adapter
                .apply(&mut world, &json!({"combat": 1}))
                .expect_err("missing op"),
            "unknown combat op"
        );
        // Unknown fields beat missing required fields; lexically smallest wins.
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "init", "zz": 0, "aa": 0})
                )
                .expect_err("extra fields"),
            "malformed combat init: unknown field aa"
        );
        // Required ULIDs in order: encounter for init; actor, ability, target.
        assert_eq!(
            adapter
                .apply(&mut world, &json!({"combat": 1, "op": "init"}))
                .expect_err("missing encounter"),
            "malformed combat init: encounter must be a ULID string"
        );
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "attack", "ability": ability().to_string(), "target": hero().to_string()}),
                )
                .expect_err("missing actor"),
            "malformed combat attack: actor must be a ULID string"
        );
        // Non-string and unparseable ULIDs keep their split reasons.
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "init", "encounter": 12})
                )
                .expect_err("numeric encounter"),
            "malformed combat init: encounter must be a ULID string"
        );
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "init", "encounter": "not-a-ulid!!!!!!!!!!!!!!!!"}),
                )
                .expect_err("bad encounter"),
            "malformed combat init: invalid encounter"
        );
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "attack", "actor": "bad", "ability": ability().to_string(), "target": hero().to_string()}),
                )
                .expect_err("bad actor"),
            "malformed combat attack: invalid actor"
        );
    }

    #[test]
    fn state_and_identity_precedence_with_rollback() {
        let mut adapter = CombatAdapter::new(load_combat_basic());
        let mut world = World::new(0);
        let pristine = world_bytes(&world);
        // Attack before init beats unknown identities.
        let unknown = Ulid::from_u128(999).to_string();
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "attack", "actor": unknown, "ability": ability().to_string(), "target": hero().to_string()}),
                )
                .expect_err("pre-init"),
            "combat not initialized"
        );
        assert_eq!(pristine, world_bytes(&world));
        assert!(!adapter.initialized);
        assert!(adapter.entities.is_empty());
        // Unknown encounter identity after successful decode.
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "init", "encounter": unknown})
                )
                .expect_err("unknown encounter"),
            format!("unknown encounter {unknown}")
        );
        assert_eq!(pristine, world_bytes(&world));
        assert!(!adapter.initialized);
        // Successful init publishes the binding.
        adapter
            .apply(&mut world, &init_payload())
            .expect("init applies");
        assert!(adapter.initialized);
        let bound = world_bytes(&world);
        // Duplicate init beats a second unknown-encounter lookup.
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "init", "encounter": unknown})
                )
                .expect_err("duplicate"),
            "duplicate combat init"
        );
        assert_eq!(bound, world_bytes(&world));
        assert_eq!(adapter.entities.len(), 2);
        // Actor resolves before target.
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "attack", "actor": unknown, "ability": ability().to_string(), "target": hero().to_string()}),
                )
                .expect_err("unknown actor"),
            format!("unknown combat identity actor: {unknown}")
        );
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "attack", "actor": goblin().to_string(), "ability": ability().to_string(), "target": unknown}),
                )
                .expect_err("unknown target"),
            format!("unknown combat identity target: {unknown}")
        );
        assert_eq!(bound, world_bytes(&world));
        assert_eq!(adapter.entities.len(), 2);
    }

    #[test]
    fn sim_rejections_preserve_full_state() {
        let mut adapter = CombatAdapter::new(load_combat_basic());
        let mut world = World::new(0);
        adapter
            .apply(&mut world, &init_payload())
            .expect("init applies");
        let bound = world_bytes(&world);
        // A well-formed but unknown ability reaches sim validation verbatim.
        let strange = Ulid::from_u128(999).to_string();
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "attack", "actor": goblin().to_string(), "ability": strange, "target": hero().to_string()}),
                )
                .expect_err("unknown ability"),
            "attack failed: UnknownAbility at combat/ability"
        );
        assert_eq!(bound, world_bytes(&world));
        assert_eq!(adapter.entities.len(), 2);
        // The hero acts out of turn on the opening tick.
        assert_eq!(
            adapter
                .apply(&mut world, &attack_payload(hero(), goblin()))
                .expect_err("out of turn"),
            "attack failed: OutOfTurn at combat/active"
        );
        assert_eq!(bound, world_bytes(&world));
        assert!(adapter.initialized);
    }

    #[test]
    fn multifault_rows_pin_decode_bind_sim_order() {
        let mut adapter = CombatAdapter::new(load_combat_basic());
        let mut world = World::new(0);
        // Unknown field beats a missing required ULID.
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "attack", "actor": "x", "extra": 0}),
                )
                .expect_err("field first"),
            "malformed combat attack: unknown field extra"
        );
        // Missing actor beats a missing ability/target.
        assert_eq!(
            adapter
                .apply(&mut world, &json!({"combat": 1, "op": "attack"}))
                .expect_err("actor first"),
            "malformed combat attack: actor must be a ULID string"
        );
        // Duplicate init beats the unknown-encounter identity on a second init.
        adapter
            .apply(&mut world, &init_payload())
            .expect("init applies");
        let unknown = Ulid::from_u128(999).to_string();
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "init", "encounter": unknown})
                )
                .expect_err("duplicate first"),
            "duplicate combat init"
        );
        // Unknown actor beats sim validation for a well-formed ability.
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "attack", "actor": unknown, "ability": ability().to_string(), "target": hero().to_string()}),
                )
                .expect_err("identity first"),
            format!("unknown combat identity actor: {unknown}")
        );
    }

    #[test]
    fn require_end_outcome_maps_shapes_exactly() {
        // Synthetic only: the controller never returns Some for EndTurn, so
        // no World corruption is arranged to force the unreachable arm.
        assert_eq!(require_end_outcome(None::<()>), Ok(()));
        assert_eq!(
            require_end_outcome(Some(())),
            Err("end failed: unexpected outcome".to_string())
        );
    }

    #[test]
    fn end_decode_precedence_names_first_failure() {
        let mut adapter = CombatAdapter::new(load_combat_basic());
        let mut world = World::new(0);
        // Non-object beats everything, even for end.
        assert_eq!(
            adapter
                .apply(&mut world, &json!([1, 2]))
                .expect_err("array"),
            "malformed combat payload: expected object"
        );
        // Version beats op.
        assert_eq!(
            adapter
                .apply(&mut world, &json!({"combat": 2, "op": "end", "actor": "x"}))
                .expect_err("wrong version"),
            "unsupported combat payload version"
        );
        // Op membership beats unknown fields and missing ULIDs.
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "rest", "actor": "x"})
                )
                .expect_err("unknown op"),
            "unknown combat op"
        );
        // Unknown fields beat a missing actor; lexically smallest wins.
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "end", "zz": 0, "aa": 0})
                )
                .expect_err("extra fields"),
            "malformed combat end: unknown field aa"
        );
        // Attack-only fields are unknown on end.
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "end", "actor": goblin().to_string(), "ability": "x"}),
                )
                .expect_err("ability is extra on end"),
            "malformed combat end: unknown field ability"
        );
        // Missing and non-string actors keep the must-be-string reason.
        assert_eq!(
            adapter
                .apply(&mut world, &json!({"combat": 1, "op": "end"}))
                .expect_err("missing actor"),
            "malformed combat end: actor must be a ULID string"
        );
        assert_eq!(
            adapter
                .apply(&mut world, &json!({"combat": 1, "op": "end", "actor": 12}))
                .expect_err("numeric actor"),
            "malformed combat end: actor must be a ULID string"
        );
        // Unparseable actor beats the initialized guard: decoding precedes it.
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "end", "actor": "bad"})
                )
                .expect_err("bad actor"),
            "malformed combat end: invalid actor"
        );
        assert!(!adapter.initialized);
    }

    #[test]
    fn end_guards_identity_and_sim_rejections_preserve_full_state() {
        let mut adapter = CombatAdapter::new(load_combat_basic());
        let mut world = World::new(0);
        let pristine = world_bytes(&world);
        // A valid actor before init fails the guard before binding lookup.
        assert_eq!(
            adapter
                .apply(&mut world, &end_payload(goblin()))
                .expect_err("pre-init"),
            "combat not initialized"
        );
        assert_eq!(pristine, world_bytes(&world));
        assert!(adapter.entities.is_empty());
        adapter
            .apply(&mut world, &init_payload())
            .expect("init applies");
        let bound = world_bytes(&world);
        // Syntactically valid but unbound identity.
        let unknown = Ulid::from_u128(999).to_string();
        assert_eq!(
            adapter
                .apply(
                    &mut world,
                    &json!({"combat": 1, "op": "end", "actor": unknown})
                )
                .expect_err("unknown actor"),
            format!("unknown combat identity actor: {unknown}")
        );
        assert_eq!(bound, world_bytes(&world));
        assert_eq!(adapter.entities.len(), 2);
        // The hero ends out of turn on the opening tick (goblin holds it).
        assert_eq!(
            adapter
                .apply(&mut world, &end_payload(hero()))
                .expect_err("out of turn"),
            "end failed: OutOfTurn at combat/active"
        );
        assert_eq!(bound, world_bytes(&world));
        assert_eq!(adapter.entities.len(), 2);
        assert!(adapter.initialized);
    }

    #[test]
    fn accepted_end_advances_without_rng_draw() {
        let mut adapter = CombatAdapter::new(load_combat_basic());
        let mut world = World::new(0);
        adapter
            .apply(&mut world, &init_payload())
            .expect("init applies");
        let rng_before = serde_json::to_value(&world).expect("world serializes")["rng"].clone();
        // The goblin holds the opening turn; ending it is accepted.
        adapter
            .apply(&mut world, &end_payload(goblin()))
            .expect("accepted end applies");
        let after = serde_json::to_value(&world).expect("world serializes");
        assert_eq!(after["rng"], rng_before, "an accepted end draws nothing");
        assert_eq!(adapter.entities.len(), 2);
        assert!(adapter.initialized);
        // Core ULID aliases normalize through decode: the lowercase hero
        // string names the same identity and ends the turn it now holds.
        let lower = hero().to_string().to_lowercase();
        assert_ne!(lower, hero().to_string());
        adapter
            .apply(
                &mut world,
                &json!({"combat": 1, "op": "end", "actor": lower}),
            )
            .expect("alias end applies");
    }

    #[test]
    fn srd_end_decodes_against_srd_content() {
        let mut adapter = CombatAdapter::new(load_combat_srd());
        let mut world = World::new(285);
        adapter
            .apply(
                &mut world,
                &json!({"combat": 1, "op": "init", "encounter": srd_encounter().to_string()}),
            )
            .expect("srd init applies");
        let bound = world_bytes(&world);
        assert_eq!(adapter.entities.len(), 2);
        // The hero ends out of turn while the goblin holds the srd opening.
        assert_eq!(
            adapter
                .apply(&mut world, &end_payload(srd_hero()))
                .expect_err("out of turn"),
            "end failed: OutOfTurn at combat/active"
        );
        assert_eq!(bound, world_bytes(&world));
        // The goblin's own end dispatches through the real sim.
        adapter
            .apply(&mut world, &end_payload(srd_goblin()))
            .expect("accepted srd end applies");
        assert_eq!(adapter.entities.len(), 2);
        assert!(adapter.initialized);
    }

    #[test]
    fn stat_override_reaches_the_started_fight() {
        let mut files = combat_basic_files();
        edit_files(&mut files, "areas/start/placements.json", |document| {
            let Document::Placements(placements) = document else {
                panic!("expected placements document");
            };
            let placement = placements
                .placements
                .iter_mut()
                .find(|placement| placement.id == hero())
                .expect("placement 0E is present");
            placement
                .overrides
                .insert("/stats/health".to_owned(), OverrideValue::Integer(983040));
        });
        let definition = crpg_game::compile(&files, "0.1.0")
            .expect("edited combat_basic compiles")
            .definition;
        let mut adapter = CombatAdapter::new(definition);
        let mut world = World::new(0);
        adapter
            .start(&mut world, encounter())
            .expect("encounter starts");
        let health = world
            .combatants()
            .iter()
            .find(|(_, combatant)| combatant.placement() == hero())
            .map(|(_, combatant)| combatant.health())
            .expect("hero combatant is present");
        assert_eq!(health, 15);
    }

    #[test]
    fn adapter_source_assembles_no_spec() {
        let source = include_str!("combat_apply.rs");
        let production = source
            .split_once("#[cfg(test)]")
            .map_or(source, |(before, _)| before);
        for needle in [
            "EncounterSpec {",
            "PlacementAndArea",
            "Document::Ability",
            "hostility: None",
        ] {
            assert!(
                !production.contains(needle),
                "production source contains {needle:?}"
            );
        }
    }

    #[test]
    fn faction_relation_reaches_the_started_fight() {
        let mut files = combat_basic_files();
        let red = Ulid::from_u128(23);
        let blue = Ulid::from_u128(24);
        put_files(
            &mut files,
            "factions/red.json",
            &Document::Faction(Faction {
                id: red,
                slug: "red".to_owned(),
                name: "fixture.goblin".to_owned(),
                note: None,
                relations: vec![FactionRelation {
                    faction: blue,
                    disposition: 0,
                }],
            }),
        );
        put_files(
            &mut files,
            "factions/blue.json",
            &Document::Faction(Faction {
                id: blue,
                slug: "blue".to_owned(),
                name: "fixture.hero".to_owned(),
                note: None,
                relations: vec![FactionRelation {
                    faction: red,
                    disposition: 0,
                }],
            }),
        );
        let definition = crpg_game::compile(&files, "0.1.0")
            .expect("factioned combat_basic compiles")
            .definition;
        assert!(crpg_data::validate(definition.campaign()).is_empty());
        let hostility = definition.relations().hostility().clone();
        assert_ne!(hostility, Hostility::default());
        let mut adapter = CombatAdapter::new(definition);
        let mut world = World::new(0);
        adapter
            .start(&mut world, encounter())
            .expect("encounter starts");
        assert_eq!(
            world
                .combat()
                .expect("combat state is present")
                .definition
                .hostility,
            hostility
        );
    }
}
