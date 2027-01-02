//! Stores, scopes and the handler's context (ADR-0039 A1.3 step 5, A1.4, A2.1).

use crpg_core::EntityId;
use crpg_rules::RefreshEvent;

use crate::campaign::CampaignState;
use crate::catalog::RulesCatalog;
use crate::operation::{HandlerRefusal, MAX_OPERATION_UNITS};
use crate::world::World;

/// The refusal of a campaign call on a context with no campaign attached.
pub(crate) const CAMPAIGN_ABSENT: &str = "campaign.absent";

/// The empty catalog a context built by `new` reads (Reading 2).
static EMPTY_RULES: RulesCatalog = RulesCatalog::empty();

/// One store of authoritative state (ADR-0039 A1.4, A2.1): one per area
/// `World` field except the drained event queue, in field order, then one
/// per `CampaignState` field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Store {
    /// The entity arena.
    Entities,
    /// Entity transforms.
    Transforms,
    /// The initiative timeline.
    Timeline,
    /// The deterministic RNG.
    Rng,
    /// The tick counter.
    Tick,
    /// Per-combatant encounter state.
    Combatants,
    /// The encounter-level state.
    Combat,
    /// The stat and tag interners.
    Interners,
    /// The area identity.
    Area,
    /// Persistent creature records.
    Creatures,
    /// Movement state.
    Movers,
    /// The bound navmesh revision.
    Nav,
    /// Paused script continuations.
    Continuations,
    /// Open dialogues.
    Dialogues,
    /// Quest states.
    Quests,
    /// Campaign variables (ADR-0039 A2.2), held by `CampaignState`.
    CampaignVariables,
}

impl Store {
    /// Every store, in declaration order.
    pub const ALL: [Store; 16] = [
        Store::Entities,
        Store::Transforms,
        Store::Timeline,
        Store::Rng,
        Store::Tick,
        Store::Combatants,
        Store::Combat,
        Store::Interners,
        Store::Area,
        Store::Creatures,
        Store::Movers,
        Store::Nav,
        Store::Continuations,
        Store::Dialogues,
        Store::Quests,
        Store::CampaignVariables,
    ];

    /// The A2.1 scope: `Quests` and `CampaignVariables` are Campaign,
    /// `Timeline`, `Combatants` and `Combat` are Encounter, every other store
    /// is Area.
    pub const fn scope(self) -> Scope {
        match self {
            Self::Quests | Self::CampaignVariables => Scope::Campaign,
            Self::Timeline | Self::Combatants | Self::Combat => Scope::Encounter,
            Self::Entities
            | Self::Transforms
            | Self::Rng
            | Self::Tick
            | Self::Interners
            | Self::Area
            | Self::Creatures
            | Self::Movers
            | Self::Nav
            | Self::Continuations
            | Self::Dialogues => Scope::Area,
        }
    }
}

/// How long a store's contents live (A2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Lives with the campaign.
    Campaign,
    /// Lives with the loaded area.
    Area,
    /// Lives with one encounter.
    Encounter,
}

/// A handler's declared change set (A1.4); bit `i` is `Store::ALL[i]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoreSet(u32);

const _: () = assert!(Store::ALL.len() <= 32, "a StoreSet holds one bit per store");

impl StoreSet {
    /// The set that declares no store.
    pub const EMPTY: StoreSet = StoreSet(0);

    /// This set plus `store`; idempotent.
    pub const fn with(self, store: Store) -> StoreSet {
        StoreSet(self.0 | (1u32 << (store as u8)))
    }

    /// Whether `store` is in this set.
    pub const fn contains(self, store: Store) -> bool {
        self.0 & (1u32 << (store as u8)) != 0
    }
}

/// What a running handler reads and stages through (A1.3 step 5).
///
/// Only `apply_operation` builds one, over its single staged clone, so a
/// handler cannot reach the live world. Each `read` and `stage` costs one unit
/// of the [`MAX_OPERATION_UNITS`] budget; the first call past it is refused
/// and exhaustion is sticky (T182c P-1).
#[derive(Debug)]
pub struct OperationContext<'w> {
    world: &'w mut World,
    campaign: Option<&'w mut CampaignState>,
    rules: &'w RulesCatalog,
    actor: EntityId,
    target: Option<EntityId>,
    units_left: u32,
    exhausted: bool,
}

impl<'w> OperationContext<'w> {
    /// A fresh context over the staged world with `MAX_OPERATION_UNITS` left.
    pub(crate) fn new(world: &'w mut World, actor: EntityId, target: Option<EntityId>) -> Self {
        Self {
            world,
            campaign: None,
            rules: &EMPTY_RULES,
            actor,
            target,
            units_left: MAX_OPERATION_UNITS,
            exhausted: false,
        }
    }

    /// Attaches the applying registry's rules catalog; free to read (Reading 2).
    pub(crate) fn with_rules(mut self, rules: &'w RulesCatalog) -> Self {
        self.rules = rules;
        self
    }

    /// The applying registry's rules catalog; costs no unit (Reading 2).
    pub fn rules(&self) -> &'w RulesCatalog {
        self.rules
    }

    /// `new` with `campaign` attached (T184c).
    pub(crate) fn with_campaign(
        world: &'w mut World,
        campaign: Option<&'w mut CampaignState>,
        actor: EntityId,
        target: Option<EntityId>,
    ) -> Self {
        let mut context = Self::new(world, actor, target);
        context.campaign = campaign;
        context
    }

    /// Whether a call was ever refused for want of a unit; sticky.
    pub(crate) fn exhausted(&self) -> bool {
        self.exhausted
    }
}

impl OperationContext<'_> {
    /// The operation's actor.
    pub fn actor(&self) -> EntityId {
        self.actor
    }

    /// The operation's target, when it has one.
    pub fn target(&self) -> Option<EntityId> {
        self.target
    }

    /// Units still available to this run.
    pub fn units_left(&self) -> u32 {
        self.units_left
    }

    /// Reads the staged world; costs one unit.
    ///
    /// Refused as `Budget`, without running `read`, when no unit is left.
    pub fn read<R>(&mut self, read: impl FnOnce(&World) -> R) -> Result<R, HandlerRefusal> {
        self.spend()?;
        Ok(read(self.world))
    }

    /// Hands the staged world to `change`; costs one unit.
    ///
    /// Refused as `Budget`, without running `change`, when no unit is left.
    /// Trusted: step 6 checks the result, the context does not (Reading 16).
    pub fn stage<R>(&mut self, change: impl FnOnce(&mut World) -> R) -> Result<R, HandlerRefusal> {
        self.spend()?;
        Ok(change(self.world))
    }

    /// Reads the staged campaign state; costs one unit.
    ///
    /// Refused as `Budget`, without running `read`, when no unit is left, and
    /// as `Rule("campaign.absent")` when no campaign is attached (T184c).
    pub fn read_campaign<R>(
        &mut self,
        read: impl FnOnce(&CampaignState) -> R,
    ) -> Result<R, HandlerRefusal> {
        self.spend()?;
        match self.campaign.as_deref() {
            Some(state) => Ok(read(state)),
            None => Err(HandlerRefusal::Rule(CAMPAIGN_ABSENT)),
        }
    }

    /// Hands the staged campaign state to `change`; costs one unit.
    ///
    /// Refused as `read_campaign` is. Trusted: step 6 checks the result, the
    /// context does not (T184c).
    pub fn stage_campaign<R>(
        &mut self,
        change: impl FnOnce(&mut CampaignState) -> R,
    ) -> Result<R, HandlerRefusal> {
        self.spend()?;
        match self.campaign.as_deref_mut() {
            Some(state) => Ok(change(state)),
            None => Err(HandlerRefusal::Rule(CAMPAIGN_ABSENT)),
        }
    }

    /// Applies `event` to every pool of `entity`'s record, in pool order;
    /// returns how many balances changed (T182e R-3).
    ///
    /// Costs one unit, as `read` and `stage` do, and is refused as `Budget`
    /// without touching a pool when none is left. An entity with no record is
    /// `Ok(0)`. Only a pool whose trigger matches `event` can change.
    pub(crate) fn refresh_record_pools(
        &mut self,
        entity: EntityId,
        event: RefreshEvent,
    ) -> Result<u32, HandlerRefusal> {
        self.spend()?;
        let Some(record) = self.world.creatures_mut().get_mut(entity) else {
            return Ok(0);
        };
        let mut changed = 0;
        for pool in &mut record.pools {
            if pool.refresh(event) {
                changed += 1;
            }
        }
        Ok(changed)
    }

    /// Takes one unit, or marks the budget exhausted and refuses.
    fn spend(&mut self) -> Result<(), HandlerRefusal> {
        match self.units_left.checked_sub(1) {
            Some(left) => {
                self.units_left = left;
                Ok(())
            }
            None => {
                self.exhausted = true;
                Err(HandlerRefusal::Budget)
            }
        }
    }
}
