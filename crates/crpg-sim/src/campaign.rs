//! The campaign: campaign-scope state and every area's history (ADR-0039 A2, T184).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{self, AtomicBool};
use std::sync::Arc;

use crpg_core::{EntityId, Ulid};
use crpg_data::DataValue;
use serde::de::{Error as _, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::continuation::{ContinuationError, QuestProgress, ScriptContinuation};
use crate::history::{stage_entry, HistoryError, HistoryWorld, Recorded};
use crate::operation::{
    travel_destination, Applied, Entry, HandlerRefusal, Operation, OperationRefusal,
    OperationRegistry, Store, StoreSet, AREA_SAME_AREA, AREA_UNKNOWN_DESTINATION,
};
use crate::world::World;

/// The refusal of an operation in an area the campaign does not hold.
pub(crate) const CAMPAIGN_UNKNOWN_AREA: &str = "campaign.unknown_area";

/// The refusal of an operation on a staged state no campaign batch built (F0i-1).
const CAMPAIGN_NO_BATCH: &str = "campaign.no_batch";

/// The refusal of an unordered or duplicated variable list.
const VARIABLE_ORDER: &str = "campaign variables must be strictly ascending by name";

/// Campaign-scope authoritative state (ADR-0039 A2.1, A2.3): today the
/// campaign variables (A2.2). Never a field of an area `World`. A new field
/// joins `is_empty`, `store_differs`, a `Store` variant and the wire shape
/// in one change (A2.6).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CampaignState {
    /// Campaign variables by symbolic name, ascending.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        deserialize_with = "ascending_variables"
    )]
    variables: BTreeMap<String, DataValue>,
}

impl CampaignState {
    /// The empty state; equal to `default()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the state holds nothing (the A2.5 absence rule).
    pub fn is_empty(&self) -> bool {
        let CampaignState { variables } = self;
        variables.is_empty()
    }

    /// One variable's value.
    pub fn variable(&self, name: &str) -> Option<&DataValue> {
        self.variables.get(name)
    }

    /// Every variable, ascending by name.
    pub fn variables(&self) -> &BTreeMap<String, DataValue> {
        &self.variables
    }

    /// Sets `name` to `value`; returns the value it replaced.
    pub fn set_variable(&mut self, name: &str, value: DataValue) -> Option<DataValue> {
        self.variables.insert(name.to_owned(), value)
    }

    /// Removes `name`; returns its value.
    pub fn remove_variable(&mut self, name: &str) -> Option<DataValue> {
        self.variables.remove(name)
    }

    /// Whether `store`'s field differs between `self` and `staged`; `false`
    /// for every store this state does not hold (A1.4, A2.6).
    pub(crate) fn store_differs(&self, staged: &CampaignState, store: Store) -> bool {
        let CampaignState { variables } = self;
        match store {
            Store::CampaignVariables => *variables != staged.variables,
            Store::Entities
            | Store::Transforms
            | Store::Timeline
            | Store::Rng
            | Store::Tick
            | Store::Combatants
            | Store::Combat
            | Store::Interners
            | Store::Area
            | Store::Creatures
            | Store::Movers
            | Store::Nav
            | Store::Continuations
            | Store::Dialogues
            | Store::Quests => false,
        }
    }

    /// Whether `staged` differs from `self` in script state only (A2.6, T185):
    /// the campaign half of a script batch's guard, beside
    /// `World::script_only_change`. It names every field, so a new field fails
    /// to build here until its author says whether a script batch may change it.
    pub(crate) fn script_only_change(&self, staged: &CampaignState) -> bool {
        let CampaignState {
            // Not script state: only an operation or `restore` writes a variable.
            variables,
        } = self;
        *variables == staged.variables
    }
}

/// A JSON object of variables whose names are strictly ascending in the
/// document; refuses with `VARIABLE_ORDER` otherwise (a duplicate included).
fn ascending_variables<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, DataValue>, D::Error> {
    struct Ascending;

    impl<'de> Visitor<'de> for Ascending {
        type Value = BTreeMap<String, DataValue>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a map of campaign variables")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut variables = BTreeMap::new();
            while let Some(name) = map.next_key::<String>()? {
                if variables
                    .last_key_value()
                    .is_some_and(|(last, _): (&String, &DataValue)| name <= *last)
                {
                    return Err(A::Error::custom(VARIABLE_ORDER));
                }
                let value = map.next_value::<DataValue>()?;
                variables.insert(name, value);
            }
            Ok(variables)
        }
    }

    d.deserialize_map(Ascending)
}

/// The campaign (ADR-0039 A2.3): campaign-scope state and every area's
/// history wrapper, each with its own journal, keyed by the wrapper's own
/// area (`None`: the one legacy unbound area). No call removes an area.
#[derive(Debug, Clone, PartialEq)]
pub struct Campaign {
    /// The campaign-scope state.
    state: CampaignState,
    /// Every held area's wrapper, keyed by the wrapper's own area.
    areas: BTreeMap<Option<Ulid>, HistoryWorld>,
}

/// Why a campaign could not be built; `Display` is `<Variant> at campaign`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampaignError {
    /// A campaign holds at least one area.
    NoArea,
    /// The areas are not strictly ascending by area, the unbound one first.
    AreaOrder,
    /// The campaign already holds this area.
    DuplicateArea {
        /// The held area (`None`: the unbound area).
        area: Option<Ulid>,
    },
}

impl fmt::Display for CampaignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            CampaignError::NoArea => "NoArea",
            CampaignError::AreaOrder => "AreaOrder",
            CampaignError::DuplicateArea { .. } => "DuplicateArea",
        };
        write!(f, "{name} at campaign")
    }
}

impl std::error::Error for CampaignError {}

/// Why the campaign's quest store could not be read (T185). `Display` is
/// `<Variant> at campaign`; no source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampaignQuestError {
    /// The campaign holds more than one area while quest progress is still
    /// stored per area (until F0c-2d), so no one store is the campaign's.
    SeveralAreas,
}

impl fmt::Display for CampaignQuestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            CampaignQuestError::SeveralAreas => "SeveralAreas",
        };
        write!(f, "{name} at campaign")
    }
}

impl std::error::Error for CampaignQuestError {}

impl Campaign {
    /// One area, empty campaign state.
    pub fn new(area: HistoryWorld) -> Self {
        let mut areas = BTreeMap::new();
        areas.insert(area.world().area(), area);
        Self {
            state: CampaignState::new(),
            areas,
        }
    }

    /// Rebuilds a campaign from saved parts (A2.4, A2.5): `NoArea`, then
    /// `AreaOrder`; refuses, never sorts.
    pub fn restore(state: CampaignState, areas: Vec<HistoryWorld>) -> Result<Self, CampaignError> {
        if areas.is_empty() {
            return Err(CampaignError::NoArea);
        }
        let ascending = areas
            .windows(2)
            .all(|pair| pair[0].world().area() < pair[1].world().area());
        if !ascending {
            return Err(CampaignError::AreaOrder);
        }
        let areas = areas
            .into_iter()
            .map(|area| (area.world().area(), area))
            .collect();
        Ok(Self { state, areas })
    }

    /// Adds an area at its first load; `DuplicateArea` if held.
    pub fn insert_area(&mut self, area: HistoryWorld) -> Result<(), CampaignError> {
        let key = area.world().area();
        if self.areas.contains_key(&key) {
            return Err(CampaignError::DuplicateArea { area: key });
        }
        self.areas.insert(key, area);
        Ok(())
    }

    /// The campaign-scope state, read-only.
    pub fn state(&self) -> &CampaignState {
        &self.state
    }

    /// One held area's wrapper.
    pub fn area(&self, area: Option<Ulid>) -> Option<&HistoryWorld> {
        self.areas.get(&area)
    }

    /// Runs `change` on one held area's wrapper (its typed operations:
    /// `tick`, `spawn`, …); `None` without running it if the area is not held.
    /// Panics with "area_mut must keep the wrapper's area" if `change` left
    /// the wrapper bound to another area. A closure here reaches one area's
    /// `HistoryWorld` only, never campaign state; the campaign's script batch
    /// is [`run_script`](Self::run_script).
    pub fn area_mut<R>(
        &mut self,
        area: Option<Ulid>,
        change: impl FnOnce(&mut HistoryWorld) -> R,
    ) -> Option<R> {
        let held = self.areas.get_mut(&area)?;
        let result = change(held);
        assert_eq!(
            held.world().area(),
            area,
            "area_mut must keep the wrapper's area"
        );
        Some(result)
    }

    /// Every held area's wrapper, ascending by area, the unbound one first.
    pub fn areas(&self) -> impl Iterator<Item = &HistoryWorld> + '_ {
        self.areas.values()
    }

    /// Every quest's state, ascending by quest (ADR-0039 A2.5). Until F0c-2d
    /// this is the only held area's store; `SeveralAreas` when more than one
    /// area is held.
    pub fn quests(&self) -> Result<&[QuestProgress], CampaignQuestError> {
        Ok(self.quest_area()?.world().quests())
    }

    /// One quest's state, if set; the same store and refusal as `quests`.
    pub fn quest_state(&self, quest: Ulid) -> Result<Option<Ulid>, CampaignQuestError> {
        Ok(self.quest_area()?.world().quest_state(quest))
    }

    /// The campaign's script batch (ADR-0039 A2.5, T185, F0i-1). Runs `script`
    /// once on a staged clone of `area`'s world and of the campaign state and
    /// commits it as one journaled operation when it changed script state
    /// plus the stores its accepted operations declared: quest progress,
    /// continuation records, the spawn or despawn of holders (their drained
    /// `Spawned`/`Despawned`, in drain order) and no campaign field the
    /// operations did not declare. `None` without running `script` when `area`
    /// is not held; `Some(Err(NotScriptChange))` when an operation was
    /// refused; when, after an operation call, `script` leaves a state built
    /// by `StagedState::new`; when it leaves a state of another batch; or for
    /// a change outside script state and the declared sets of the operations
    /// it applied; a commit refusal is returned unchanged. Any refusal commits
    /// nothing anywhere. The staged campaign state is published only after the
    /// commit.
    pub fn run_script<R>(
        &mut self,
        area: Option<Ulid>,
        script: impl FnOnce(&mut StagedState) -> R,
    ) -> Option<Result<R, HistoryError>> {
        let held = self.areas.get_mut(&area)?;
        let mark = BatchMark::default();
        let mut staged = StagedState {
            world: held.world().clone(),
            campaign: self.state.clone(),
            record: Some(OperationRecord {
                mark: mark.clone(),
                events: Vec::new(),
                declared: StoreSet::EMPTY,
                refused: false,
            }),
        };
        let result = script(&mut staged);
        let StagedState {
            world,
            campaign,
            record,
        } = staged;
        // Reading 4: (a) plain after a call, (b) another batch's state, (c) latched.
        let (events, declared) = match record {
            None if !mark.is_set() => (Vec::new(), StoreSet::EMPTY),
            Some(OperationRecord {
                mark: own,
                events,
                declared,
                refused: false,
            }) if own == mark => (events, declared),
            _ => return Some(Err(HistoryError::NotScriptChange)),
        };
        let campaign_ok = self.state.script_only_change(&campaign)
            || Store::ALL.into_iter().all(|store| {
                declared.contains(store) || !self.state.store_differs(&campaign, store)
            });
        if let Err(error) = held.commit_page_batch(world, events, declared, campaign_ok) {
            return Some(Err(error));
        }
        self.state = campaign;
        Some(Ok(result))
    }

    /// The area whose `World` holds the campaign's quest progress until F0c-2d:
    /// the only held area. A campaign always holds one or more (`new`,
    /// `restore`'s `NoArea`, no removal), so any other count is several.
    fn quest_area(&self) -> Result<&HistoryWorld, CampaignQuestError> {
        let mut held = self.areas.values();
        match (held.next(), held.next()) {
            (Some(only), None) => Ok(only),
            _ => Err(CampaignQuestError::SeveralAreas),
        }
    }

    /// A1.3 steps 1, 2 and 4–7 for one operation whose actor is in `area`
    /// (T184c). Steps 1–2 refuse as the registry does; an area the campaign
    /// does not hold is `Precondition(Rule("campaign.unknown_area"))`; else the
    /// area's `apply_checked` runs with the campaign's state, staged and
    /// published only after the area's commit (AT26). `area.travel` (T184d)
    /// runs over the actor's area and the destination instead, and returns
    /// `CampaignApplied::Travel`. A refusal commits nothing anywhere.
    pub fn apply_operation(
        &mut self,
        area: Option<Ulid>,
        registry: &OperationRegistry,
        operation: &Operation,
    ) -> Result<CampaignApplied, OperationRefusal> {
        let (entry, call) = registry.check(operation)?;
        let Some(history) = self.areas.get_mut(&area) else {
            return Err(OperationRefusal::Precondition(HandlerRefusal::Rule(
                CAMPAIGN_UNKNOWN_AREA,
            )));
        };
        if let Entry::Travel = entry {
            return self
                .travel(area, operation, call)
                .map(CampaignApplied::Travel);
        }
        history
            .apply_checked(
                entry,
                call,
                operation,
                Some(&mut self.state),
                registry.rules(),
            )
            .map(CampaignApplied::Area)
    }

    /// `area.travel` steps 4–7 (T184d): the destination must be held and
    /// another area, then the source's `apply_travel` runs over both
    /// wrappers. A refusal leaves every area and the state byte-identical.
    fn travel(
        &mut self,
        area: Option<Ulid>,
        operation: &Operation,
        call: String,
    ) -> Result<EntityId, OperationRefusal> {
        // A2.6, the transfer site: campaign state belongs to the campaign and never
        // moves with an entity (A2.4); a field travel must move or refuse is
        // classified here.
        let CampaignState { variables: _ } = &self.state;
        let to = Some(travel_destination(operation));
        if !self.areas.contains_key(&to) {
            return Err(OperationRefusal::Precondition(HandlerRefusal::Rule(
                AREA_UNKNOWN_DESTINATION,
            )));
        }
        if to == area {
            return Err(OperationRefusal::Precondition(HandlerRefusal::Rule(
                AREA_SAME_AREA,
            )));
        }
        let mut destination = self.areas.remove(&to).expect("held: checked above");
        let result = self
            .areas
            .get_mut(&area)
            .expect("held: checked by apply_operation")
            .apply_travel(&mut destination, operation, call);
        self.areas.insert(to, destination);
        result
    }
}

/// What [`Campaign::apply_operation`] returns (T184c).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampaignApplied {
    /// Any operation but travel: the area wrapper's result.
    Area(Applied),
    /// `area.travel` (T184d): the traveller's new id in the destination.
    Travel(EntityId),
}

/// One script batch's staged state (ADR-0039 A2.5, T185): a clone of one
/// held area's `World` and of the campaign state. `Campaign::run_script`
/// builds it; a page slice clones it and assigns it back whole or drops it;
/// only the batch commits, after its guard judged the result. The quest
/// methods keep their signatures when quest progress moves into campaign
/// state (F0c-2d).
#[derive(Debug, Clone, PartialEq)]
pub struct StagedState {
    /// The staged area world.
    world: World,
    /// The staged campaign state.
    campaign: CampaignState,
    /// The batch's operation record; `None` outside a batch.
    record: Option<OperationRecord>,
}

/// The mark every batch state of one `Campaign::run_script` shares (F0i-1).
/// Any operation call on any of them sets it; `run_script` keeps a handle and
/// reads it after the closure, whatever state the closure left. Equal only to
/// itself and its clones.
#[derive(Debug, Clone, Default)]
struct BatchMark(Arc<AtomicBool>);

impl BatchMark {
    /// Records that a call ran on a state of this batch.
    fn set(&self) {
        self.0.store(true, atomic::Ordering::Relaxed);
    }

    /// Whether a call ran on a state of this batch.
    fn is_set(&self) -> bool {
        self.0.load(atomic::Ordering::Relaxed)
    }
}

impl PartialEq for BatchMark {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What a batch's operations recorded (F0i-1).
#[derive(Debug, Clone, PartialEq)]
struct OperationRecord {
    /// The batch this record belongs to.
    mark: BatchMark,
    /// Page events pending before each accepted call, then its events.
    events: Vec<Recorded>,
    /// The union of the accepted calls' declared sets.
    declared: StoreSet,
    /// Set by any refused call: the batch commits nothing.
    refused: bool,
}

impl StagedState {
    /// A staged state owning `world` and `campaign`, outside any batch: it
    /// stages script state, and `apply_operation` refuses on it (F0i-1).
    pub fn new(world: World, campaign: CampaignState) -> Self {
        Self {
            world,
            campaign,
            record: None,
        }
    }

    /// The staged area world, read-only.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// The two staged halves, by value. (Unchanged, T185.)
    pub fn into_parts(self) -> (World, CampaignState) {
        (self.world, self.campaign)
    }

    /// Every staged quest state, ascending by quest.
    pub fn quests(&self) -> &[QuestProgress] {
        self.world.quests()
    }

    /// One quest's staged state, if set.
    pub fn quest_state(&self, quest: Ulid) -> Option<Ulid> {
        self.world.quest_state(quest)
    }

    /// Stages `quest` at `state`, keeping the ascending order; returns the
    /// state it replaced. Enqueues nothing.
    pub fn set_quest_state(&mut self, quest: Ulid, state: Ulid) -> Option<Ulid> {
        self.world.set_quest_state(quest, state)
    }

    /// Stages the removal of `quest`'s entry; returns its state.
    pub fn remove_quest(&mut self, quest: Ulid) -> Option<Ulid> {
        self.world.remove_quest(quest)
    }

    /// Stages a continuation holder for `c`; enqueues one `Spawned`.
    pub fn spawn_continuation(&mut self, c: ScriptContinuation) -> EntityId {
        self.world.spawn_continuation(c)
    }

    /// Replaces a holder's record, returning the old one; a non-holder is
    /// `NotContinuation` and nothing changes.
    pub fn set_continuation(
        &mut self,
        entity: EntityId,
        c: ScriptContinuation,
    ) -> Result<ScriptContinuation, ContinuationError> {
        self.world.set_continuation(entity, c)
    }

    /// Stages a despawn; enqueues one `Despawned` when `entity` was live.
    pub fn despawn(&mut self, entity: EntityId) -> bool {
        self.world.despawn(entity)
    }

    /// A1.3 steps 1, 2 and 4–6 for one server-authority call on this staged
    /// state (ADR-0039 A1.7, F0i-1); step 3 is the page pass's. Steps 1–2 are
    /// the registry's; a state not built by `Campaign::run_script` (or cloned
    /// from one) is then `Precondition(Rule("campaign.no_batch"))`;
    /// `area.travel` is `Precondition(Rule("area.no_campaign"))`; steps 4–6
    /// are `HistoryWorld::apply_operation`'s, with the campaign attached. On
    /// success the call's events and declared set are recorded for the
    /// batch's one commit. A refusal changes nothing but marks the batch
    /// refused, so it commits nothing. After any call, a batch whose closure
    /// leaves a state built by `new` commits nothing either.
    pub fn apply_operation(
        &mut self,
        registry: &OperationRegistry,
        operation: &Operation,
    ) -> Result<Applied, OperationRefusal> {
        if let Some(record) = self.record.as_ref() {
            record.mark.set();
        }
        let outcome = self.stage_operation(registry, operation);
        if let (Err(_), Some(record)) = (&outcome, self.record.as_mut()) {
            record.refused = true;
        }
        outcome
    }

    /// Steps 1, 2 and 4–6 of `apply_operation`, recording on success.
    fn stage_operation(
        &mut self,
        registry: &OperationRegistry,
        operation: &Operation,
    ) -> Result<Applied, OperationRefusal> {
        let (entry, call) = registry.check(operation)?;
        let Some(record) = self.record.as_mut() else {
            return Err(OperationRefusal::Precondition(HandlerRefusal::Rule(
                CAMPAIGN_NO_BATCH,
            )));
        };
        let mut before = self.world.clone();
        let page = before.events_mut().drain();
        let staged = stage_entry(
            &before,
            Some(&self.campaign),
            entry,
            call,
            operation,
            registry.rules(),
        )?;
        record.events.extend(
            page.into_iter()
                .map(|envelope| Recorded::Page(envelope.payload)),
        );
        record
            .events
            .extend(staged.events.into_iter().map(Recorded::Run));
        record.declared = Store::ALL
            .into_iter()
            .filter(|store| staged.declared.contains(*store))
            .fold(record.declared, StoreSet::with);
        self.world = staged.world;
        if let Some(state) = staged.state {
            self.campaign = state;
        }
        Ok(staged.applied)
    }
}

/// The campaign's wire shape: `state` omitted when empty.
#[derive(Serialize)]
struct CampaignOut<'a> {
    /// The campaign-scope state.
    #[serde(skip_serializing_if = "no_state")]
    state: &'a CampaignState,
    /// Every area's wrapper, ascending by key.
    areas: Vec<&'a HistoryWorld>,
}

/// Whether the state is omitted from the wire form.
fn no_state(state: &&CampaignState) -> bool {
    state.is_empty()
}

/// The campaign's decoded wire shape, before `restore` judges it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CampaignIn {
    /// The campaign-scope state; absent is empty.
    #[serde(default)]
    state: CampaignState,
    /// Every area's wrapper, as written.
    areas: Vec<HistoryWorld>,
}

impl Serialize for Campaign {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        CampaignOut {
            state: &self.state,
            areas: self.areas.values().collect(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Campaign {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let CampaignIn { state, areas } = CampaignIn::deserialize(deserializer)?;
        Campaign::restore(state, areas).map_err(D::Error::custom)
    }
}

/// BLAKE3 over the campaign's canonical stream: when the state is not empty,
/// `{"state":` + the state's JSON + `}`, then each area wrapper's JSON in
/// ascending key order. With an empty state and one area the stream is the
/// bytes [`history_hash`](crate::history_hash) hashes, so the two are equal
/// (ADR-0039 A2.5, AT10). Non-finite floats are rejected up front for the
/// same `null`-collision reason as `history_hash`; fix the producer instead of
/// scrubbing.
pub fn campaign_hash(campaign: &Campaign) -> [u8; 32] {
    for area in campaign.areas.values() {
        for (_, transform) in area.world().transforms().iter() {
            for value in transform.position.iter().chain(transform.velocity.iter()) {
                assert!(
                    value.is_finite(),
                    "world state holds only finite floats; see doc comment"
                );
            }
        }
    }
    let mut hasher = blake3::Hasher::new();
    if !campaign.state.is_empty() {
        let state = serde_json::to_vec(&campaign.state).expect("campaign state serializes");
        hasher.update(b"{\"state\":");
        hasher.update(&state);
        hasher.update(b"}");
    }
    for area in campaign.areas.values() {
        let bytes = serde_json::to_vec(area)
            .expect("history serialization must not fail after finite check");
        hasher.update(&bytes);
    }
    hasher.finalize().into()
}

#[cfg(test)]
mod tests;
