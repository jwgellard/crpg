//! The event-page interpreter (T053b): runs the pages matching the events the
//! host hands in, inside D17's slice budgets, commits each slice atomically,
//! suspends at `wait` into T052's world-owned [`ScriptContinuation`] and
//! resumes it when due.
//!
//! The interpreter keeps no state between [`Interpreter::advance`] calls: it
//! reads only the events passed in and the holders
//! [`World::due_continuations`] reports at the start of the call. It never
//! reads or drains the world's event queue; the host drains once and passes
//! `&[ScriptEvent]`, with [`ScriptEvent::from_sim`] as the one bridge from
//! [`SimEvent`]. Nothing is polled, and each slice is atomic against a staged
//! copy of the live [`World`]: a completion or `wait` publishes the staged
//! world, a fault drops it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use crpg_core::{EntityId, Ulid};
use crpg_data::{
    ActionCall, ActionSignatureStore, DataValue, Edge, EventGraph, Node, NodeBody, Port, Quest,
    SignatureError, Subject, Trigger, QUEST_IS, QUEST_SET,
};
use crpg_sim::{CampaignState, ScriptContinuation, SimEvent, StagedState, World};

use crate::bindings::HandlerError;
use crate::pages::{PageContext, PageEffect, PageVocabulary, MAX_PAGE_EFFECTS};

/// Maximum dispatches per `advance` slice (D17).
pub const MAX_NODE_DISPATCHES: u32 = 1024;
/// Maximum execution units per `advance` slice (D17).
pub const MAX_EXECUTION_UNITS: u32 = 100_000;
/// Maximum slices per `advance` (Reading 11).
pub const MAX_SLICES_PER_ADVANCE: u32 = 256;

/// The per-call budgets of one [`Interpreter::advance`] run.
///
/// Each value may only be lowered below its default, never raised; build one
/// with [`Limits::lowered`] or take [`Limits::DEFAULT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    dispatches: u32,
    units: u32,
    slices: u32,
}

impl Limits {
    /// The three constants above.
    pub const DEFAULT: Limits = Limits {
        dispatches: MAX_NODE_DISPATCHES,
        units: MAX_EXECUTION_UNITS,
        slices: MAX_SLICES_PER_ADVANCE,
    };

    /// The three lowered limits, or `None` if any value is `0` or above its
    /// [`Limits::DEFAULT`] value.
    pub fn lowered(dispatches: u32, units: u32, slices: u32) -> Option<Limits> {
        if dispatches == 0 || dispatches > MAX_NODE_DISPATCHES {
            return None;
        }
        if units == 0 || units > MAX_EXECUTION_UNITS {
            return None;
        }
        if slices == 0 || slices > MAX_SLICES_PER_ADVANCE {
            return None;
        }
        Some(Limits {
            dispatches,
            units,
            slices,
        })
    }

    /// The per-slice node dispatch bound.
    pub fn dispatches(self) -> u32 {
        self.dispatches
    }

    /// The per-slice execution-unit bound.
    pub fn units(self) -> u32 {
        self.units
    }

    /// The per-`advance` slice bound.
    pub fn slices(self) -> u32 {
        self.slices
    }
}

/// One placement's subject facts; the host builds them from the campaign,
/// `tags` as `Placement::effective_tags(prefab's tags)` (T167d, R6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacementFacts {
    /// The placement.
    pub placement: Ulid,
    /// Its prefab.
    pub prefab: Ulid,
    /// Its effective tags, in any order (sorted and de-duplicated on intake).
    pub tags: Vec<String>,
}

/// The placement → (prefab, sorted distinct tags) index a page's subject
/// matching reads. Private fields; only [`SubjectIndex::new`] constructs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubjectIndex {
    by_placement: BTreeMap<Ulid, (Ulid, Vec<String>)>,
}

/// Two facts named the same placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DuplicatePlacement {
    /// The repeated placement.
    pub placement: Ulid,
}

impl fmt::Display for DuplicatePlacement {
    /// Renders `DuplicatePlacement at script/subjects`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DuplicatePlacement at script/subjects")
    }
}

impl std::error::Error for DuplicatePlacement {}

impl SubjectIndex {
    /// Builds the index; the lexically first repeated placement is a
    /// [`DuplicatePlacement`]. Tags are sorted and de-duplicated.
    pub fn new(facts: Vec<PlacementFacts>) -> Result<Self, DuplicatePlacement> {
        let mut facts = facts;
        facts.sort_by_key(|fact| fact.placement);
        for pair in facts.windows(2) {
            if pair[0].placement == pair[1].placement {
                return Err(DuplicatePlacement {
                    placement: pair[0].placement,
                });
            }
        }
        let mut by_placement = BTreeMap::new();
        for fact in facts {
            let mut tags = fact.tags;
            tags.sort();
            tags.dedup();
            by_placement.insert(fact.placement, (fact.prefab, tags));
        }
        Ok(Self { by_placement })
    }

    /// Whether `placement` is indexed.
    fn contains_placement(&self, placement: Ulid) -> bool {
        self.by_placement.contains_key(&placement)
    }

    /// The prefab of `placement`, if indexed.
    fn prefab_of(&self, placement: Ulid) -> Option<Ulid> {
        self.by_placement.get(&placement).map(|(prefab, _)| *prefab)
    }

    /// The sorted distinct tags of `placement`; empty when unindexed.
    fn tags_of(&self, placement: Ulid) -> &[String] {
        self.by_placement
            .get(&placement)
            .map(|(_, tags)| tags.as_slice())
            .unwrap_or(&[])
    }
}

/// One event the host hands the interpreter. The interpreter never reads the
/// world's queue; the host drains it and passes this slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptEvent {
    /// A placed entity died.
    Died {
        /// The entity that died.
        entity: EntityId,
        /// Its placement.
        placement: Ulid,
    },
    /// A quest entered a state.
    QuestEntered {
        /// The quest.
        quest: Ulid,
        /// The state it entered.
        state: Ulid,
    },
}

impl ScriptEvent {
    /// The one bridge from a [`SimEvent`]: a `Died` whose entity still has a
    /// placement (combatant first, then creature record); `Spawned` and
    /// `Despawned` map to `None`.
    pub fn from_sim(event: &SimEvent, world: &World) -> Option<ScriptEvent> {
        match event {
            SimEvent::Died { entity } => {
                let placement = world
                    .combatants()
                    .get(*entity)
                    .map(|combatant| combatant.placement())
                    .or_else(|| {
                        world
                            .creatures()
                            .get(*entity)
                            .map(|record| record.placement())
                    })?;
                Some(ScriptEvent::Died {
                    entity: *entity,
                    placement,
                })
            }
            SimEvent::Spawned { .. } | SimEvent::Despawned { .. } => None,
        }
    }
}

/// What a death trigger's subject matches.
#[derive(Debug, Clone, PartialEq, Eq)]
enum DeathSubject {
    /// Exactly this placement.
    Placement(Ulid),
    /// Any placement of this prefab.
    Prefab(Ulid),
    /// Any placement carrying this tag (exact, case-sensitive).
    Tag(String),
    /// Every death of a placed creature.
    Any,
}

/// A compiled trigger matcher.
#[derive(Debug, Clone, PartialEq, Eq)]
enum TriggerMatcher {
    /// A death page.
    Death(DeathSubject),
    /// A `QuestStateChange` page, both fields resolved.
    Quest { quest: Ulid, state: Ulid },
}

impl TriggerMatcher {
    fn matches(&self, event: &ScriptEvent, index: &SubjectIndex) -> bool {
        match (self, event) {
            (Self::Death(subject), ScriptEvent::Died { placement, .. }) => match subject {
                DeathSubject::Placement(target) => placement == target,
                DeathSubject::Prefab(target) => index.prefab_of(*placement) == Some(*target),
                DeathSubject::Tag(tag) => index.tags_of(*placement).contains(tag),
                DeathSubject::Any => true,
            },
            (Self::Quest { quest, state }, ScriptEvent::QuestEntered { quest: q, state: s }) => {
                quest == q && state == s
            }
            _ => false,
        }
    }
}

/// One compiled, validated page.
#[derive(Debug)]
struct Page {
    graph: Ulid,
    start: Ulid,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    node_index: BTreeMap<Ulid, usize>,
    matcher: TriggerMatcher,
}

impl Page {
    fn node(&self, id: Ulid) -> &Node {
        &self.nodes[self.node_index[&id]]
    }

    fn edge_to(&self, from: Ulid, port: &Port) -> Option<Ulid> {
        self.edges
            .iter()
            .find(|edge| edge.from == from && edge.port == *port)
            .map(|edge| edge.to)
    }

    fn is_wait(&self, id: Ulid) -> bool {
        match self.node_index.get(&id) {
            Some(index) => matches!(self.nodes[*index].body, NodeBody::Wait { .. }),
            None => false,
        }
    }
}

/// The frozen interpreter: compiled pages, quest rules, subject index and
/// vocabulary. Constructed only by [`Interpreter::new`]; there is no mutator.
pub struct Interpreter {
    pages: Vec<Page>,
    quests: BTreeMap<Ulid, Quest>,
    subjects: SubjectIndex,
    vocabulary: PageVocabulary,
}

impl fmt::Debug for Interpreter {
    /// Shows the page and quest ids only; never handler addresses.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Interpreter")
            .field(
                "pages",
                &self.pages.iter().map(|page| page.graph).collect::<Vec<_>>(),
            )
            .field("quests", &self.quests.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

/// One startup problem, positioned by page (or quest) and pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageProblem {
    /// The page (or quest) the problem is about.
    pub object: Ulid,
    /// A pointer relative to that object; empty is the root.
    pub pointer: String,
    /// What failed.
    pub code: ProblemCode,
}

/// Why a page or the quest set could not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemCode {
    /// Two pages share an id.
    DuplicateGraph,
    /// Two quests share an id.
    DuplicateQuest,
    /// Two nodes of one page share an id.
    DuplicateNode,
    /// `start` names no node.
    MissingStart,
    /// The trigger is neither `Death` nor `QuestStateChange`.
    UnsupportedTrigger,
    /// A required subject, quest or state field is missing.
    MissingSubject,
    /// A placement subject names no indexed placement.
    UnknownPlacement,
    /// A quest names no supplied quest.
    UnknownQuest,
    /// A state names no state of its quest.
    UnknownQuestState,
    /// A node body the interpreter does not run.
    UnsupportedNode,
    /// A call fails its declared signature.
    Call(SignatureError),
    /// A `quest.set` names a state its quest can never reach.
    QuestMoveNeverAllowed,
    /// An edge endpoint is not a node of the page.
    DanglingEdge,
    /// An edge port its source does not take.
    PortMismatch,
    /// A `(from, port)` pair an earlier edge already used.
    DuplicatePort,
}

/// The snake-case code a [`PageProblem`] displays.
fn problem_code_str(code: &ProblemCode) -> &'static str {
    match code {
        ProblemCode::DuplicateGraph => "duplicate_graph",
        ProblemCode::DuplicateQuest => "duplicate_quest",
        ProblemCode::DuplicateNode => "duplicate_node",
        ProblemCode::MissingStart => "missing_start",
        ProblemCode::UnsupportedTrigger => "unsupported_trigger",
        ProblemCode::MissingSubject => "missing_subject",
        ProblemCode::UnknownPlacement => "unknown_placement",
        ProblemCode::UnknownQuest => "unknown_quest",
        ProblemCode::UnknownQuestState => "unknown_quest_state",
        ProblemCode::UnsupportedNode => "unsupported_node",
        ProblemCode::Call(error) => error.code.as_str(),
        ProblemCode::QuestMoveNeverAllowed => "quest_move_never_allowed",
        ProblemCode::DanglingEdge => "dangling_edge",
        ProblemCode::PortMismatch => "port_mismatch",
        ProblemCode::DuplicatePort => "duplicate_port",
    }
}

impl fmt::Display for PageProblem {
    /// Renders `<code> at <pointer>`, with the root shown as `/`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let pointer = if self.pointer.is_empty() {
            "/"
        } else {
            self.pointer.as_str()
        };
        write!(f, "{} at {pointer}", problem_code_str(&self.code))
    }
}

impl std::error::Error for PageProblem {
    /// The wrapped signature error for [`ProblemCode::Call`], else `None`.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.code {
            ProblemCode::Call(error) => Some(error),
            _ => None,
        }
    }
}

/// The report of one [`Interpreter::advance`] call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvanceReport {
    /// Each slice in run order.
    pub slices: Vec<SliceReport>,
    /// Committed quest events, in order.
    pub raised: Vec<ScriptEvent>,
    /// Firing slices skipped at the [`Limits::slices`] cap.
    pub skipped_firings: usize,
    /// Due holders left un-resumed at the cap.
    pub deferred_resumes: usize,
}

/// One slice's accounting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliceReport {
    /// The page that ran.
    pub graph: Ulid,
    /// What started it.
    pub cause: SliceCause,
    /// How it ended.
    pub outcome: SliceOutcome,
    /// Node dispatches charged.
    pub dispatches: u32,
    /// Execution units charged.
    pub units: u32,
}

/// What started a slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliceCause {
    /// The event at this position in the event sequence.
    Event {
        /// The event index.
        index: usize,
    },
    /// A due continuation.
    Resume {
        /// The holder.
        holder: EntityId,
    },
}

/// How a slice ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SliceOutcome {
    /// The page ran to its end.
    Completed,
    /// The page paused in a `wait`.
    Suspended {
        /// The holder entity.
        holder: EntityId,
        /// Ticks left, as authored.
        remaining: u64,
    },
    /// The slice failed; its staged world was dropped.
    Faulted(Fault),
}

/// Why a slice faulted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// A per-slice budget was exceeded.
    Budget {
        /// The node that tripped the budget.
        node: Ulid,
        /// Which budget.
        limit: BudgetLimit,
    },
    /// A handler returned an error.
    Handler {
        /// The node whose handler failed.
        node: Ulid,
        /// The error.
        error: HandlerError,
    },
    /// An action returned more than [`MAX_PAGE_EFFECTS`] effects.
    EffectLimit {
        /// The node whose handler over-produced.
        node: Ulid,
    },
    /// A `quest.set` the quest rules refuse.
    QuestMoveRefused {
        /// The node that proposed the move.
        node: Ulid,
        /// The quest.
        quest: Ulid,
        /// Its state before the move.
        from: Option<Ulid>,
        /// The refused target.
        to: Ulid,
    },
    /// A due holder whose record does not resume.
    StaleContinuation {
        /// The holder.
        holder: EntityId,
    },
}

/// Which per-slice budget a [`Fault::Budget`] reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetLimit {
    /// [`MAX_NODE_DISPATCHES`].
    NodeDispatches,
    /// [`MAX_EXECUTION_UNITS`].
    ExecutionUnits,
}

impl fmt::Display for BudgetLimit {
    /// Renders the variant name.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NodeDispatches => f.write_str("NodeDispatches"),
            Self::ExecutionUnits => f.write_str("ExecutionUnits"),
        }
    }
}

impl fmt::Display for Fault {
    /// Renders `<VariantName> at script/page`, without fields.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Budget { .. } => "Budget",
            Self::Handler { .. } => "Handler",
            Self::EffectLimit { .. } => "EffectLimit",
            Self::QuestMoveRefused { .. } => "QuestMoveRefused",
            Self::StaleContinuation { .. } => "StaleContinuation",
        };
        write!(f, "{name} at script/page")
    }
}

impl std::error::Error for Fault {
    /// The handler error for [`Fault::Handler`], else `None`.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Handler { error, .. } => Some(error),
            _ => None,
        }
    }
}

/// How a slice's execution ended, before commit or rollback.
enum ExecutionEnd {
    Completed,
    Suspended { holder: EntityId, remaining: u64 },
    Faulted(Fault),
}

/// Reads the `ObjectRef` argument named `name`.
fn object_ref(call: &ActionCall, name: &str) -> Option<Ulid> {
    match call.args.get(name) {
        Some(DataValue::ObjectRef(id)) => Some(*id),
        _ => None,
    }
}

/// Whether a source node body takes `port`.
fn port_allowed(body: &NodeBody, port: &Port) -> bool {
    match body {
        NodeBody::Check { .. } => matches!(port, Port::True | Port::False),
        NodeBody::Action { .. } | NodeBody::Wait { .. } => matches!(port, Port::Next),
        _ => false,
    }
}

/// A page's compiled subject matcher (assumes a validated trigger).
fn compile_matcher(entry: &Trigger) -> TriggerMatcher {
    match entry {
        Trigger::Death { subject } => {
            let subject = subject
                .as_ref()
                .expect("a validated death page has a subject");
            TriggerMatcher::Death(match subject {
                Subject::Placement { target } => DeathSubject::Placement(*target),
                Subject::Prefab { target } => DeathSubject::Prefab(*target),
                Subject::Tag { tag } => DeathSubject::Tag(tag.clone()),
                Subject::Any => DeathSubject::Any,
            })
        }
        Trigger::QuestStateChange { quest, state } => TriggerMatcher::Quest {
            quest: quest.expect("a validated quest page has a quest"),
            state: state.expect("a validated quest page has a state"),
        },
        _ => unreachable!("unsupported triggers are refused at startup"),
    }
}

fn node_by_id(graph: &EventGraph, id: Ulid) -> &Node {
    graph
        .nodes
        .iter()
        .find(|node| node.id == id)
        .expect("an edge endpoint is a node")
}

/// Checks one node, in the B-2 item-4 order.
fn check_node(
    gid: Ulid,
    j: usize,
    node: &Node,
    quest_rules: &BTreeMap<Ulid, Quest>,
    vocabulary: &PageVocabulary,
) -> Option<PageProblem> {
    match &node.body {
        NodeBody::Condition { .. }
        | NodeBody::Branch { .. }
        | NodeBody::Sequence { .. }
        | NodeBody::CallScript { .. }
        | NodeBody::CallGraph { .. } => Some(PageProblem {
            object: gid,
            pointer: format!("/nodes/{j}/body/kind"),
            code: ProblemCode::UnsupportedNode,
        }),
        NodeBody::Action { call } => check_call(gid, j, call, vocabulary.actions(), quest_rules),
        NodeBody::Check { call } => check_call(gid, j, call, vocabulary.checks(), quest_rules),
        NodeBody::Wait { .. } => None,
    }
}

/// Validates one call, then the quest/state arguments of `quest.set`/`quest.is`.
fn check_call(
    gid: Ulid,
    j: usize,
    call: &ActionCall,
    store: &ActionSignatureStore,
    quest_rules: &BTreeMap<Ulid, Quest>,
) -> Option<PageProblem> {
    if let Err(error) = store.validate_call(store.identity(), call) {
        return Some(PageProblem {
            object: gid,
            pointer: format!("/nodes/{j}/body/call{}", error.pointer),
            code: ProblemCode::Call(error),
        });
    }
    if call.action_id != QUEST_SET && call.action_id != QUEST_IS {
        return None;
    }
    let quest = object_ref(call, "quest").expect("a validated quest call has a quest");
    let state = object_ref(call, "state").expect("a validated quest call has a state");
    let Some(rule) = quest_rules.get(&quest) else {
        return Some(PageProblem {
            object: gid,
            pointer: format!("/nodes/{j}/body/call/args/quest"),
            code: ProblemCode::UnknownQuest,
        });
    };
    if !rule.states.iter().any(|entry| entry.id == state) {
        return Some(PageProblem {
            object: gid,
            pointer: format!("/nodes/{j}/body/call/args/state"),
            code: ProblemCode::UnknownQuestState,
        });
    }
    if call.action_id == QUEST_SET {
        let never = !rule.allows_move(None, state)
            && rule
                .states
                .iter()
                .all(|entry| !rule.allows_move(Some(entry.id), state));
        if never {
            return Some(PageProblem {
                object: gid,
                pointer: format!("/nodes/{j}/body/call/args/state"),
                code: ProblemCode::QuestMoveNeverAllowed,
            });
        }
    }
    None
}

impl Interpreter {
    /// Validates and freezes the pages, quest rules, subject index and
    /// vocabulary, or returns every problem ascending by object then pointer.
    ///
    /// Pages sharing an id give one [`ProblemCode::DuplicateGraph`] and are
    /// not checked further; quests sharing an id give one
    /// [`ProblemCode::DuplicateQuest`] and are left out of the quest rules.
    /// Every other page gives at most one problem, the first of B-2's order:
    /// duplicate node, missing start, trigger, nodes in authored order, edges
    /// in authored order.
    pub fn new(
        pages: Vec<EventGraph>,
        quests: &[Quest],
        subjects: SubjectIndex,
        vocabulary: PageVocabulary,
    ) -> Result<Self, Vec<PageProblem>> {
        let mut problems: Vec<PageProblem> = Vec::new();

        let mut sorted_page_ids: Vec<Ulid> = pages.iter().map(|page| page.id).collect();
        sorted_page_ids.sort();
        let mut duplicate_graphs = BTreeSet::new();
        for pair in sorted_page_ids.windows(2) {
            if pair[0] == pair[1] {
                duplicate_graphs.insert(pair[0]);
            }
        }

        let mut sorted_quest_ids: Vec<Ulid> = quests.iter().map(|quest| quest.id).collect();
        sorted_quest_ids.sort();
        let mut duplicate_quests = BTreeSet::new();
        for pair in sorted_quest_ids.windows(2) {
            if pair[0] == pair[1] {
                duplicate_quests.insert(pair[0]);
            }
        }

        let mut quest_rules = BTreeMap::new();
        for quest in quests {
            if !duplicate_quests.contains(&quest.id) {
                quest_rules.insert(quest.id, quest.clone());
            }
        }

        for graph in &duplicate_graphs {
            problems.push(PageProblem {
                object: *graph,
                pointer: String::new(),
                code: ProblemCode::DuplicateGraph,
            });
        }
        for quest in &duplicate_quests {
            problems.push(PageProblem {
                object: *quest,
                pointer: String::new(),
                code: ProblemCode::DuplicateQuest,
            });
        }

        let mut compiled: Vec<Page> = Vec::new();
        for graph in pages {
            if duplicate_graphs.contains(&graph.id) {
                continue;
            }
            if let Some(problem) = check_page(&graph, &subjects, &quest_rules, &vocabulary) {
                problems.push(problem);
            } else {
                compiled.push(Page {
                    graph: graph.id,
                    start: graph.start,
                    node_index: graph
                        .nodes
                        .iter()
                        .enumerate()
                        .map(|(index, node)| (node.id, index))
                        .collect(),
                    nodes: graph.nodes,
                    edges: graph.edges,
                    matcher: compile_matcher(&graph.entry),
                });
            }
        }
        compiled.sort_by_key(|page| page.graph);

        if problems.is_empty() {
            Ok(Interpreter {
                pages: compiled,
                quests: quest_rules,
                subjects,
                vocabulary,
            })
        } else {
            problems.sort_by(|left, right| {
                (left.object, left.pointer.as_str()).cmp(&(right.object, right.pointer.as_str()))
            });
            Err(problems)
        }
    }

    /// Runs every slice the `events` and due continuations schedule, in
    /// order, until the [`Limits::slices`] cap, against the staged state,
    /// and reports the outcome. Each slice stages on a whole clone of
    /// `staged`, assigned back whole on completion or a `wait` and dropped
    /// on a fault (ADR-0039 A2.5).
    pub fn advance_staged(
        &self,
        staged: &mut StagedState,
        events: &[ScriptEvent],
        limits: Limits,
    ) -> AdvanceReport {
        let slice_limit = limits.slices() as usize;
        let mut report = AdvanceReport {
            slices: Vec::new(),
            raised: Vec::new(),
            skipped_firings: 0,
            deferred_resumes: 0,
        };

        let mut fifo: VecDeque<(usize, ScriptEvent)> = events
            .iter()
            .enumerate()
            .map(|(index, event)| (index, *event))
            .collect();
        let mut next_index = events.len();
        let due = staged.world().due_continuations();
        let mut due_pos = 0usize;

        loop {
            if let Some((index, event)) = fifo.pop_front() {
                let matches = self.matching(&event);
                for (position, page_index) in matches.iter().enumerate() {
                    if report.slices.len() >= slice_limit {
                        report.skipped_firings += matches.len() - position;
                        for (_, remaining) in &fifo {
                            report.skipped_firings += self.matching(remaining).len();
                        }
                        report.deferred_resumes += due.len() - due_pos;
                        return report;
                    }
                    let (outcome, dispatches, units, held) =
                        self.run_fresh_slice(staged, *page_index, limits);
                    report.slices.push(SliceReport {
                        graph: self.pages[*page_index].graph,
                        cause: SliceCause::Event { index },
                        outcome,
                        dispatches,
                        units,
                    });
                    for event in held {
                        report.raised.push(event);
                        fifo.push_back((next_index, event));
                        next_index += 1;
                    }
                }
            } else if due_pos < due.len() {
                if report.slices.len() >= slice_limit {
                    report.deferred_resumes += due.len() - due_pos;
                    return report;
                }
                let holder = due[due_pos];
                due_pos += 1;
                let (graph, outcome, dispatches, units, held) =
                    self.run_resume(staged, holder, limits);
                report.slices.push(SliceReport {
                    graph,
                    cause: SliceCause::Resume { holder },
                    outcome,
                    dispatches,
                    units,
                });
                for event in held {
                    report.raised.push(event);
                    fifo.push_back((next_index, event));
                    next_index += 1;
                }
            } else {
                break;
            }
        }

        report
    }

    /// Transitional (ADR-0039 A2.5): the `&mut World` adapter over
    /// [`advance_staged`](Self::advance_staged) with an empty campaign
    /// state, kept for `crpg-server`'s page pass until F0f and deleted by
    /// F0c-2b2. A panic leaves `world` unchanged.
    pub fn advance(
        &self,
        world: &mut World,
        events: &[ScriptEvent],
        limits: Limits,
    ) -> AdvanceReport {
        let mut staged = StagedState::new(world.clone(), CampaignState::new());
        let report = self.advance_staged(&mut staged, events, limits);
        *world = staged.into_parts().0;
        report
    }

    /// The indices of every page (ascending id) matching `event`.
    fn matching(&self, event: &ScriptEvent) -> Vec<usize> {
        let mut matches = Vec::new();
        for (index, page) in self.pages.iter().enumerate() {
            if page.matcher.matches(event, &self.subjects) {
                matches.push(index);
            }
        }
        matches
    }

    /// The page index for a graph id, if it is a page here.
    fn page_index(&self, graph: Ulid) -> Option<usize> {
        self.pages
            .binary_search_by_key(&graph, |page| page.graph)
            .ok()
    }

    /// Runs a fresh slice of `page_index`.
    fn run_fresh_slice(
        &self,
        staged: &mut StagedState,
        page_index: usize,
        limits: Limits,
    ) -> (SliceOutcome, u32, u32, Vec<ScriptEvent>) {
        let page = &self.pages[page_index];
        let mut slice = staged.clone();
        let (end, dispatches, units, held) =
            self.execute(&mut slice, page, page.start, None, limits);
        match end {
            ExecutionEnd::Completed => {
                *staged = slice;
                (SliceOutcome::Completed, dispatches, units, held)
            }
            ExecutionEnd::Suspended { holder, remaining } => {
                *staged = slice;
                (
                    SliceOutcome::Suspended { holder, remaining },
                    dispatches,
                    units,
                    held,
                )
            }
            ExecutionEnd::Faulted(fault) => {
                (SliceOutcome::Faulted(fault), dispatches, units, Vec::new())
            }
        }
    }

    /// Resumes the due holder, or removes it as a stale continuation.
    fn run_resume(
        &self,
        staged: &mut StagedState,
        holder: EntityId,
        limits: Limits,
    ) -> (Ulid, SliceOutcome, u32, u32, Vec<ScriptEvent>) {
        let Some(record) = staged.world().continuations().get(holder).copied() else {
            staged.despawn(holder);
            return (
                Ulid::NIL,
                SliceOutcome::Faulted(Fault::StaleContinuation { holder }),
                0,
                0,
                Vec::new(),
            );
        };
        let graph = record.graph;
        let stale = match self.page_index(graph) {
            Some(index) => !self.pages[index].is_wait(record.node),
            None => true,
        };
        if stale {
            staged.despawn(holder);
            return (
                graph,
                SliceOutcome::Faulted(Fault::StaleContinuation { holder }),
                0,
                0,
                Vec::new(),
            );
        }
        let page = &self.pages[self.page_index(graph).expect("the page exists")];
        let Some(start) = page.edge_to(record.node, &Port::Next) else {
            // A `wait` with no `next` edge completes immediately on resume.
            let mut slice = staged.clone();
            slice.despawn(holder);
            *staged = slice;
            return (graph, SliceOutcome::Completed, 0, 0, Vec::new());
        };
        let mut slice = staged.clone();
        let (end, dispatches, units, held) =
            self.execute(&mut slice, page, start, Some(holder), limits);
        match end {
            ExecutionEnd::Completed => {
                slice.despawn(holder);
                *staged = slice;
                (graph, SliceOutcome::Completed, dispatches, units, held)
            }
            ExecutionEnd::Suspended {
                holder: h,
                remaining,
            } => {
                *staged = slice;
                (
                    graph,
                    SliceOutcome::Suspended {
                        holder: h,
                        remaining,
                    },
                    dispatches,
                    units,
                    held,
                )
            }
            ExecutionEnd::Faulted(fault) => {
                staged.despawn(holder);
                (
                    graph,
                    SliceOutcome::Faulted(fault),
                    dispatches,
                    units,
                    Vec::new(),
                )
            }
        }
    }

    /// Walks a slice's nodes, charging budgets and applying effects on the
    /// staged state.
    fn execute(
        &self,
        staged: &mut StagedState,
        page: &Page,
        start: Ulid,
        resumed: Option<EntityId>,
        limits: Limits,
    ) -> (ExecutionEnd, u32, u32, Vec<ScriptEvent>) {
        let mut dispatches = 0u32;
        let mut units = 0u32;
        let mut held: Vec<ScriptEvent> = Vec::new();
        let mut node_id = start;
        loop {
            dispatches += 1;
            if dispatches > limits.dispatches() {
                return (
                    ExecutionEnd::Faulted(Fault::Budget {
                        node: node_id,
                        limit: BudgetLimit::NodeDispatches,
                    }),
                    dispatches,
                    units,
                    held,
                );
            }
            units += 1;
            if units > limits.units() {
                return (
                    ExecutionEnd::Faulted(Fault::Budget {
                        node: node_id,
                        limit: BudgetLimit::ExecutionUnits,
                    }),
                    dispatches,
                    units,
                    held,
                );
            }
            let node = page.node(node_id);
            match &node.body {
                NodeBody::Check { call } => {
                    let result = {
                        let context = PageContext::new(&*staged);
                        self.vocabulary.check_handler(&call.action_id)(&context, call)
                    };
                    match result {
                        Err(error) => {
                            return (
                                ExecutionEnd::Faulted(Fault::Handler {
                                    node: node_id,
                                    error,
                                }),
                                dispatches,
                                units,
                                held,
                            );
                        }
                        Ok(passed) => {
                            let port = if passed { Port::True } else { Port::False };
                            match page.edge_to(node_id, &port) {
                                Some(to) => node_id = to,
                                None => return (ExecutionEnd::Completed, dispatches, units, held),
                            }
                        }
                    }
                }
                NodeBody::Action { call } => {
                    let effects = {
                        let context = PageContext::new(&*staged);
                        self.vocabulary.effect_handler(&call.action_id)(&context, call)
                    };
                    match effects {
                        Err(error) => {
                            return (
                                ExecutionEnd::Faulted(Fault::Handler {
                                    node: node_id,
                                    error,
                                }),
                                dispatches,
                                units,
                                held,
                            );
                        }
                        Ok(effects) => {
                            if effects.len() > MAX_PAGE_EFFECTS {
                                return (
                                    ExecutionEnd::Faulted(Fault::EffectLimit { node: node_id }),
                                    dispatches,
                                    units,
                                    held,
                                );
                            }
                            for effect in effects {
                                units += 1;
                                if units > limits.units() {
                                    return (
                                        ExecutionEnd::Faulted(Fault::Budget {
                                            node: node_id,
                                            limit: BudgetLimit::ExecutionUnits,
                                        }),
                                        dispatches,
                                        units,
                                        held,
                                    );
                                }
                                match self.apply_effect(staged, effect, node_id) {
                                    Ok(Some(event)) => held.push(event),
                                    Ok(None) => {}
                                    Err(fault) => {
                                        return (
                                            ExecutionEnd::Faulted(fault),
                                            dispatches,
                                            units,
                                            held,
                                        );
                                    }
                                }
                            }
                            match page.edge_to(node_id, &Port::Next) {
                                Some(to) => node_id = to,
                                None => return (ExecutionEnd::Completed, dispatches, units, held),
                            }
                        }
                    }
                }
                NodeBody::Wait { ticks } => {
                    let holder = match resumed {
                        Some(holder) => {
                            staged
                                .set_continuation(
                                    holder,
                                    ScriptContinuation {
                                        graph: page.graph,
                                        node: node_id,
                                        remaining: *ticks,
                                    },
                                )
                                .expect("a resumed holder holds a continuation");
                            holder
                        }
                        None => staged.spawn_continuation(ScriptContinuation {
                            graph: page.graph,
                            node: node_id,
                            remaining: *ticks,
                        }),
                    };
                    return (
                        ExecutionEnd::Suspended {
                            holder,
                            remaining: *ticks,
                        },
                        dispatches,
                        units,
                        held,
                    );
                }
                _ => unreachable!("unsupported node bodies are refused at startup"),
            }
        }
    }

    /// Applies one effect on the staged world, returning the quest event to
    /// hold, or the fault that refused it.
    fn apply_effect(
        &self,
        staged: &mut StagedState,
        effect: PageEffect,
        node: Ulid,
    ) -> Result<Option<ScriptEvent>, Fault> {
        match effect {
            PageEffect::SetQuestState { quest, state } => {
                let from = staged.quest_state(quest);
                let Some(rule) = self.quests.get(&quest) else {
                    return Err(Fault::QuestMoveRefused {
                        node,
                        quest,
                        from,
                        to: state,
                    });
                };
                if !rule.states.iter().any(|entry| entry.id == state) {
                    return Err(Fault::QuestMoveRefused {
                        node,
                        quest,
                        from,
                        to: state,
                    });
                }
                if from == Some(state) {
                    return Ok(None);
                }
                if !rule.allows_move(from, state) {
                    return Err(Fault::QuestMoveRefused {
                        node,
                        quest,
                        from,
                        to: state,
                    });
                }
                staged.set_quest_state(quest, state);
                Ok(Some(ScriptEvent::QuestEntered { quest, state }))
            }
        }
    }
}

/// Checks one page in B-2's order, returning its first problem.
fn check_page(
    graph: &EventGraph,
    subjects: &SubjectIndex,
    quest_rules: &BTreeMap<Ulid, Quest>,
    vocabulary: &PageVocabulary,
) -> Option<PageProblem> {
    let gid = graph.id;

    let mut seen_nodes = BTreeSet::new();
    for (j, node) in graph.nodes.iter().enumerate() {
        if !seen_nodes.insert(node.id) {
            return Some(PageProblem {
                object: gid,
                pointer: format!("/nodes/{j}/id"),
                code: ProblemCode::DuplicateNode,
            });
        }
    }
    let node_ids: BTreeSet<Ulid> = graph.nodes.iter().map(|node| node.id).collect();

    if !node_ids.contains(&graph.start) {
        return Some(PageProblem {
            object: gid,
            pointer: "/start".to_owned(),
            code: ProblemCode::MissingStart,
        });
    }

    if let Some(problem) = check_trigger(graph, subjects, quest_rules) {
        return Some(problem);
    }

    for (j, node) in graph.nodes.iter().enumerate() {
        if let Some(problem) = check_node(gid, j, node, quest_rules, vocabulary) {
            return Some(problem);
        }
    }

    let mut seen_ports: Vec<(Ulid, Port)> = Vec::new();
    for (i, edge) in graph.edges.iter().enumerate() {
        if !node_ids.contains(&edge.from) || !node_ids.contains(&edge.to) {
            return Some(PageProblem {
                object: gid,
                pointer: format!("/edges/{i}"),
                code: ProblemCode::DanglingEdge,
            });
        }
        if !port_allowed(&node_by_id(graph, edge.from).body, &edge.port) {
            return Some(PageProblem {
                object: gid,
                pointer: format!("/edges/{i}/port"),
                code: ProblemCode::PortMismatch,
            });
        }
        if seen_ports.contains(&(edge.from, edge.port.clone())) {
            return Some(PageProblem {
                object: gid,
                pointer: format!("/edges/{i}/port"),
                code: ProblemCode::DuplicatePort,
            });
        }
        seen_ports.push((edge.from, edge.port.clone()));
    }

    None
}

/// Checks a trigger, returning its problem if any.
fn check_trigger(
    graph: &EventGraph,
    subjects: &SubjectIndex,
    quest_rules: &BTreeMap<Ulid, Quest>,
) -> Option<PageProblem> {
    let gid = graph.id;
    match &graph.entry {
        Trigger::Death { subject } => match subject {
            None => Some(PageProblem {
                object: gid,
                pointer: "/entry/subject".to_owned(),
                code: ProblemCode::MissingSubject,
            }),
            Some(Subject::Placement { target }) => {
                if !subjects.contains_placement(*target) {
                    Some(PageProblem {
                        object: gid,
                        pointer: "/entry/subject/target".to_owned(),
                        code: ProblemCode::UnknownPlacement,
                    })
                } else {
                    None
                }
            }
            Some(Subject::Prefab { .. }) | Some(Subject::Tag { .. }) | Some(Subject::Any) => None,
        },
        Trigger::QuestStateChange { quest, state } => {
            let Some(quest) = quest else {
                return Some(PageProblem {
                    object: gid,
                    pointer: "/entry/quest".to_owned(),
                    code: ProblemCode::MissingSubject,
                });
            };
            let Some(state) = state else {
                return Some(PageProblem {
                    object: gid,
                    pointer: "/entry/state".to_owned(),
                    code: ProblemCode::MissingSubject,
                });
            };
            let Some(rule) = quest_rules.get(quest) else {
                return Some(PageProblem {
                    object: gid,
                    pointer: "/entry/quest".to_owned(),
                    code: ProblemCode::UnknownQuest,
                });
            };
            if !rule.states.iter().any(|entry| entry.id == *state) {
                Some(PageProblem {
                    object: gid,
                    pointer: "/entry/state".to_owned(),
                    code: ProblemCode::UnknownQuestState,
                })
            } else {
                None
            }
        }
        _ => Some(PageProblem {
            object: gid,
            pointer: "/entry/kind".to_owned(),
            code: ProblemCode::UnsupportedTrigger,
        }),
    }
}
