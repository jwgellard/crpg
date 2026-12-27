//! Host bootstrap: the one `start`/`attach` binding of a compiled definition
//! (T196b, T196c; ADR-0039 A3.4, A1.2).

use std::collections::BTreeSet;
use std::fmt;

use crpg_core::{EntityId, Ulid};
use crpg_game::{Digest, EntryEncounter, GameDefinition};
use crpg_nav::NavMesh;
use crpg_script::{Interpreter, Limits, PageProblem, PageVocabulary};
use crpg_sim::{
    EncounterMode, HandlerBinding, HistoryError, HistoryWorld, OperationRegistry, RegistryError,
    World,
};

use crate::nav::area_mesh;

use super::{
    ControlGrant, DisclosureGrants, EntityDisclosure, EntityFactGrant, FactGrants, Host,
    HostConfig, HostError, HostSettings,
};

/// What a hosting brings to `start` and `attach` (ADR-0039 A3.4, A3.7).
#[derive(Debug, Clone)]
pub struct Bootstrap {
    /// The hosting's settings: its preset (`single_player()` embedded,
    /// `multiplayer()` dedicated) with its own overrides. `attach` applies it.
    pub settings: HostSettings,
    /// Trusted handlers for the definition's declared operations; empty until F13.
    pub handlers: Vec<HandlerBinding>,
}

/// One seat's grants over the live world (A3.5), derived at `attach`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatGrant {
    /// The seat plan slot name.
    pub slot: String,
    /// The entities this slot controls.
    pub control: ControlGrant,
    /// What this slot may learn.
    pub disclosure: DisclosureGrants,
    /// The fact grants this slot receives.
    pub facts: FactGrants,
}

/// Why `Host::start` or `Host::attach` refused. `Display`: `Host` and
/// `Registry` delegate; every other variant is `<Variant> at host/bootstrap`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootstrapError {
    /// The host refused the step; the wrapped error's own text is the display.
    Host(HostError),
    /// The host is already attached to a definition.
    AlreadyAttached,
    /// The saved digest and the definition's digest differ.
    DigestMismatch {
        /// The digest the save carries.
        saved: Digest,
        /// The definition's digest.
        definition: Digest,
    },
    /// The operation registry refused the declared operations and handlers.
    Registry(RegistryError),
    /// The page interpreter refused the compiled pages.
    Pages(Vec<PageProblem>),
    /// The definition authors no bounds for the host's area.
    MissingBounds {
        /// The area that has no bounds.
        area: Ulid,
    },
    /// The opening encounter could not start.
    Opening {
        /// The encounter that could not start.
        encounter: Ulid,
        /// The sim's refusal.
        error: HistoryError,
    },
    /// No ruleset was available for a seat member's creature record.
    RecordRuleset {
        /// The placement that has no ruleset.
        placement: Ulid,
    },
    /// Registering a seat member's creature record failed.
    Record {
        /// The placement whose registration failed.
        placement: Ulid,
        /// The sim's refusal.
        error: HistoryError,
    },
}

impl fmt::Display for BootstrapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Host(error) => write!(f, "{error}"),
            Self::Registry(error) => write!(f, "{error}"),
            Self::AlreadyAttached => write!(f, "AlreadyAttached at host/bootstrap"),
            Self::DigestMismatch { .. } => write!(f, "DigestMismatch at host/bootstrap"),
            Self::Pages(_) => write!(f, "Pages at host/bootstrap"),
            Self::MissingBounds { .. } => write!(f, "MissingBounds at host/bootstrap"),
            Self::Opening { .. } => write!(f, "Opening at host/bootstrap"),
            Self::RecordRuleset { .. } => write!(f, "RecordRuleset at host/bootstrap"),
            Self::Record { .. } => write!(f, "Record at host/bootstrap"),
        }
    }
}

impl std::error::Error for BootstrapError {}

/// The definition binding held by an attached host (T196c and T196d extend
/// it).
#[derive(Debug)]
pub(super) struct Attachment {
    /// The definition's content digest.
    digest: Digest,
    /// The seat grants derived from the definition and the live world.
    seats: Vec<SeatGrant>,
    /// The union of every slot's controlled placements.
    pub(super) seated: BTreeSet<Ulid>,
}

/// The bundle id of the host-built operation registry: `u(0)`, so an attached
/// registry with no declared operation equals `OperationRegistry::builtins()`.
const HOST_OPERATION_BUNDLE: Ulid = Ulid::from_u128(0);

/// The read-only checks shared by `start` (C-1) and `attach` (B-1 steps 5–9):
/// the zero turn timer, the registry, the page interpreter, the area bounds
/// and the baked navigation mesh, first failure wins.
struct Prepared {
    registry: OperationRegistry,
    interpreter: Interpreter,
    mesh: NavMesh,
}

fn prepare(
    definition: &GameDefinition,
    settings: &HostSettings,
    handlers: Vec<HandlerBinding>,
    area: Ulid,
) -> Result<Prepared, BootstrapError> {
    if settings.turn_timer_ms == Some(0) {
        return Err(BootstrapError::Host(HostError::InvalidSettings));
    }
    let registry = OperationRegistry::new(
        HOST_OPERATION_BUNDLE,
        definition.operations().declared_signatures(),
        handlers,
    )
    .map_err(BootstrapError::Registry)?;
    let interpreter = definition
        .build_interpreter(PageVocabulary::builtin())
        .map_err(BootstrapError::Pages)?;
    let Some(bounds) = definition.area_bounds().get(&area) else {
        return Err(BootstrapError::MissingBounds { area });
    };
    let mesh = area_mesh(bounds.min, bounds.max)
        .map_err(|error| BootstrapError::Host(HostError::NavBake(error)))?;
    Ok(Prepared {
        registry,
        interpreter,
        mesh,
    })
}

/// The opening encounter (C-3, Decision 2 B): the first entry-area encounter
/// without `engage`, else the first whose `engage` is nonempty, else `None`.
/// Reads no world state; `opening(definition)` is recomputed by `start` and by
/// the install's seat derivation so they agree.
fn opening(definition: &GameDefinition) -> Option<EntryEncounter> {
    let encounters = definition.entry_encounters();
    if let Some(encounter) = encounters
        .iter()
        .find(|encounter| encounter.engage.is_none())
    {
        return Some(*encounter);
    }
    encounters
        .iter()
        .find(|encounter| matches!(encounter.engage, Some(count) if count > 0))
        .copied()
}

/// Derives the seat grants from the definition and the live world (C-6).
fn derive_seats(definition: &GameDefinition, world: &World) -> Vec<SeatGrant> {
    let (abilities, encounters) = match opening(definition) {
        Some(encounter) => {
            let mut abilities = definition
                .spec_tables()
                .encounter(encounter.id)
                .map(|spec| spec.ruleset.abilities.clone())
                .unwrap_or_default();
            abilities.sort();
            abilities.dedup();
            (abilities, vec![encounter.id])
        }
        None => (Vec::new(), Vec::new()),
    };

    let mut entities: Vec<EntityId> = world
        .combatants()
        .iter()
        .map(|(entity, _)| entity)
        .chain(world.creatures().iter().map(|(entity, _)| entity))
        .collect();
    entities.sort_unstable();
    let disclosures: Vec<EntityDisclosure> = entities
        .iter()
        .map(|&entity| EntityDisclosure {
            entity,
            present: true,
            health: true,
            spawn: true,
            despawn: true,
            died: true,
            action_actor: true,
            action_target: true,
            action_outcome: true,
            action_damage: true,
            turn_start: true,
        })
        .collect();

    definition
        .seats()
        .slots()
        .iter()
        .map(|seat| {
            let mut actors: Vec<EntityId> = world
                .combatants()
                .iter()
                .filter(|(_, state)| seat.controls.contains(&state.placement()))
                .map(|(entity, _)| entity)
                .chain(
                    world
                        .creatures()
                        .iter()
                        .filter(|(_, state)| seat.controls.contains(&state.placement()))
                        .map(|(entity, _)| entity),
                )
                .collect();
            actors.sort_unstable();
            let facts = actors
                .iter()
                .map(|&entity| EntityFactGrant {
                    entity,
                    pools: true,
                    effects: false,
                    stats: false,
                    tags: false,
                })
                .collect();
            SeatGrant {
                slot: seat.slot.clone(),
                control: ControlGrant {
                    actors: actors.clone(),
                },
                disclosure: DisclosureGrants {
                    entities: disclosures.clone(),
                    abilities: abilities.clone(),
                    encounters: encounters.clone(),
                    turn_round: true,
                    encounter_end: true,
                    turn_state: true,
                },
                facts: FactGrants {
                    entities: facts,
                    ..FactGrants::default()
                },
            }
        })
        .collect()
}

impl Host {
    /// Starts a fresh host at the definition's entry area (ADR-0039 A3.4;
    /// T196c C-1–C-8).
    ///
    /// The checks of `attach` (steps 5–9, against `entry.area`) run first,
    /// read-only, first failure wins. Then the entry area's world is created,
    /// the opening encounter starts, every seat member not already live is
    /// registered as a creature record, the sim journal is acknowledged, and
    /// the host is wrapped and installed through the same `attach` steps.
    pub fn start(
        definition: &GameDefinition,
        seed: u64,
        config: HostConfig,
        now_ms: u64,
        bootstrap: Bootstrap,
    ) -> Result<Host, BootstrapError> {
        let Bootstrap { settings, handlers } = bootstrap;
        let entry = definition.entry();
        let prepared = prepare(definition, &settings, handlers, entry.area)?;

        let mut history = HistoryWorld::new_in_area(seed, entry.area);

        let chosen = opening(definition);
        if let Some(encounter) = chosen {
            let tables = definition.spec_tables();
            let Some(spec) = tables.encounter(encounter.id) else {
                return Err(BootstrapError::Host(HostError::Invariant(
                    "opening has no spec",
                )));
            };
            let mode = if encounter.engage.is_none() {
                settings.initial_mode
            } else {
                EncounterMode::RealTime
            };
            history
                .start_encounter_in_mode(&spec, mode)
                .map_err(|error| BootstrapError::Opening {
                    encounter: encounter.id,
                    error,
                })?;
        }

        let record_ruleset = chosen.map(|encounter| encounter.ruleset).or_else(|| {
            let rulesets = definition.rulesets();
            if rulesets.len() == 1 {
                Some(rulesets[0])
            } else {
                None
            }
        });
        let mut seen: BTreeSet<Ulid> = BTreeSet::new();
        for seat in definition.seats().slots() {
            for &placement in &seat.controls {
                if !seen.insert(placement) {
                    continue;
                }
                let Some(placed) = definition.placed_creature(placement) else {
                    continue;
                };
                if placed.area() != entry.area {
                    continue;
                }
                let held = history
                    .world()
                    .combatants()
                    .iter()
                    .any(|(_, state)| state.placement() == placement)
                    || history
                        .world()
                        .creatures()
                        .iter()
                        .any(|(_, state)| state.placement() == placement);
                if held {
                    continue;
                }
                let Some(ruleset) = record_ruleset else {
                    return Err(BootstrapError::RecordRuleset { placement });
                };
                let Some(spec) = definition.creature_spec(placement, ruleset) else {
                    return Err(BootstrapError::Host(HostError::Invariant(
                        "seat member has no spec",
                    )));
                };
                history
                    .register_creature(&spec)
                    .map_err(|error| BootstrapError::Record { placement, error })?;
            }
        }

        history.acknowledge(history.last_sequence()).map_err(|_| {
            BootstrapError::Host(HostError::Invariant(
                "history refused the start acknowledgement",
            ))
        })?;
        let mut host = Host::from_history(history, config, now_ms).map_err(BootstrapError::Host)?;
        host.install(definition, now_ms, settings, prepared)?;
        Ok(host)
    }

    /// Binds this host to a compiled `definition` (ADR-0039 A3.4): the page
    /// interpreter, bounds and navigation mesh, settings, operation registry
    /// and attachment digest (T196b B-1, B-2; T196c C-6).
    ///
    /// Precedence, read-only, first failure wins: closed, already attached,
    /// `now_ms` before the last accepted time, a saved digest that differs from
    /// the definition's (`DigestMismatch`, T196e), a zero turn timer, the
    /// registry, the interpreter, the area's bounds, then the mesh bake. A
    /// refused call changes nothing.
    pub fn attach(
        &mut self,
        definition: &GameDefinition,
        now_ms: u64,
        bootstrap: Bootstrap,
    ) -> Result<(), BootstrapError> {
        if self.closed {
            return Err(BootstrapError::Host(HostError::Closed));
        }
        if self.is_attached() {
            return Err(BootstrapError::AlreadyAttached);
        }
        self.check_time(now_ms).map_err(BootstrapError::Host)?;
        if let Some(saved) = self.saved_digest {
            let digest = definition.identity().digest;
            if saved != digest {
                return Err(BootstrapError::DigestMismatch {
                    saved,
                    definition: digest,
                });
            }
        }
        let Bootstrap { settings, handlers } = bootstrap;
        let area = self
            .history
            .world()
            .area()
            .unwrap_or(definition.entry().area);
        let prepared = prepare(definition, &settings, handlers, area)?;
        self.install(definition, now_ms, settings, prepared)
    }

    /// B-2's install: bind the baked mesh, bind the interpreter, apply the
    /// settings, replace the registry, and record the attachment digest and
    /// seat grants.
    fn install(
        &mut self,
        definition: &GameDefinition,
        now_ms: u64,
        settings: HostSettings,
        prepared: Prepared,
    ) -> Result<(), BootstrapError> {
        let seats = derive_seats(definition, self.history.world());
        let seated: BTreeSet<Ulid> = definition
            .seats()
            .slots()
            .iter()
            .flat_map(|seat| seat.controls.iter().copied())
            .collect();
        let Prepared {
            registry,
            interpreter,
            mesh,
        } = prepared;
        self.bind_nav_mesh(mesh).map_err(BootstrapError::Host)?;
        self.bind_event_pages(interpreter, Limits::DEFAULT)
            .map_err(BootstrapError::Host)?;
        self.set_settings(settings, now_ms)
            .map_err(BootstrapError::Host)?;
        self.registry = registry;
        self.attached = Some(Attachment {
            digest: definition.identity().digest,
            seats,
            seated,
        });
        Ok(())
    }

    /// Whether [`attach`](Self::attach) has bound this host to a definition.
    pub fn is_attached(&self) -> bool {
        self.attached.is_some()
    }

    /// The attached definition's content digest, else the digest a version 2
    /// save carried (T196e E-3); `None` for a host that has neither.
    pub fn definition_digest(&self) -> Option<Digest> {
        self.attached
            .as_ref()
            .map(|attachment| attachment.digest)
            .or(self.saved_digest)
    }

    /// Records the digest a version 2 save carried (T196e E-2). Called only by
    /// `decode_host_save`, on a host that has just been restored.
    pub(crate) fn set_saved_digest(&mut self, digest: Digest) {
        self.saved_digest = Some(digest);
    }

    /// The E-5 gate: a host restored from a digest-bearing save refuses its
    /// operating entries until `attach` lifts it. Each gated entry calls it
    /// right after its own `Closed` check, before anything else.
    pub(super) fn require_attached(&self) -> Result<(), HostError> {
        if self.saved_digest.is_some() && self.attached.is_none() {
            Err(HostError::NotAttached)
        } else {
            Ok(())
        }
    }

    /// The seat grants derived at `start` or `attach` (T196c C-6), empty
    /// before the host is attached.
    pub fn seat_grants(&self) -> &[SeatGrant] {
        self.attached
            .as_ref()
            .map_or(&[], |attachment| attachment.seats.as_slice())
    }

    /// Every combatant and creature record with its placement, ascending by
    /// entity (T196c C-7).
    pub fn placements(&self) -> Vec<(EntityId, Ulid)> {
        let world = self.history.world();
        let mut pairs: Vec<(EntityId, Ulid)> = world
            .combatants()
            .iter()
            .map(|(entity, state)| (entity, state.placement()))
            .chain(
                world
                    .creatures()
                    .iter()
                    .map(|(entity, state)| (entity, state.placement())),
            )
            .collect();
        pairs.sort_unstable_by_key(|(entity, _)| *entity);
        pairs
    }

    /// The bound world's area, if any (T196c C-7).
    pub fn area(&self) -> Option<Ulid> {
        self.history.world().area()
    }
}
