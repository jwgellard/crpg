//! T171b1a: `RulesCatalog`, its registry and context plumbing and Fixture E
//! (ADR-0039 F3, contract `tasks/T171b1.md`, tests a1 to a4).

#[allow(dead_code)]
mod support;

use std::collections::{BTreeMap, BTreeSet};

use crpg_core::{Fx16_16, Ulid};
use crpg_data::{
    ActionSignature, ChoiceWire, CreationStepWire, CreationWire, Document, GrantWire, OptionWire,
    ProgressionWire, RestId,
};
use crpg_sim::{
    granted_only_abilities, Applied, Campaign, CampaignApplied, EntityMeta, HandlerBinding,
    HandlerRefusal, HistoryWorld, Operation, OperationContext, OperationHandler, OperationRegistry,
    RulesCatalog, Store, StoreSet, TargetRule,
};
use serde_json::json;
use support::{records, uid, Fixture};

fn u(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn q() -> Ulid {
    u(800)
}

#[test]
fn catalog_lookups_find_by_id() {
    let catalog = records::catalog();
    let ruleset = catalog.ruleset(u(102)).expect("ruleset 102");
    assert_eq!(ruleset.id, u(102));
    let item = catalog.item(u(173)).expect("item 173");
    assert_eq!(item.id, u(173));
    let effect = catalog.effect(u(151)).expect("effect 151");
    assert_eq!(effect.id, u(151));
    let creature = catalog.creature(u(121)).expect("creature 121");
    assert_eq!(creature.id, u(121));
    assert_eq!(catalog.rest(u(102), RestId(u(141))).unwrap().seconds, 3600);
    assert_eq!(catalog.rest(u(102), RestId(u(140))).unwrap().seconds, 28800);
    assert_eq!(catalog.rest(u(102), RestId(u(199))), None);
    let option = catalog.option(u(102), "drill").expect("option drill");
    assert_eq!(option.id, "drill");
    assert_eq!(catalog.option(u(102), "absent"), None);
    assert!(catalog.choice(u(102), "drill").is_none());
    assert!(catalog.progression(u(102), "drill").is_none());
    assert!(catalog.creation(u(102)).is_none());
    assert!(catalog.item(u(199)).is_none());

    // An absent ruleset answers None for every scoped lookup.
    assert_eq!(catalog.rest(u(999), RestId(u(141))), None);
    assert_eq!(catalog.option(u(999), "drill"), None);
    assert_eq!(catalog.choice(u(999), "drill"), None);
    assert_eq!(catalog.progression(u(999), "drill"), None);
    assert_eq!(catalog.creation(u(999)), None);
    assert_eq!(catalog.premade(u(999), u(121)), None);

    // A ruleset with every scoped list answers by id; absent lists answer None.
    let mut listed = ruleset.clone();
    let choice: ChoiceWire = serde_json::from_value(json!({
        "id": "pick",
        "name": "probe.pick",
        "kind": {
            "type": "options",
            "value": {"count": 1, "from": {"type": "list", "value": ["drill"]}}
        }
    }))
    .expect("choice");
    let progression: ProgressionWire = serde_json::from_value(json!({
        "id": "path",
        "name": "probe.path",
        "levels": [{"grants": []}]
    }))
    .expect("progression");
    let creation: CreationWire = serde_json::from_value(json!({
        "steps": [{"type": "choose", "value": "pick"}],
        "premades": [{"creature": uid(121), "answers": {}}]
    }))
    .expect("creation");
    listed.choices = Some(vec![choice]);
    listed.progressions = Some(vec![progression]);
    listed.creation = Some(creation);
    let one = [Document::Ruleset(Box::new(listed))];
    let listed = RulesCatalog::from_documents(one.iter());
    assert_eq!(listed.choice(u(102), "pick").unwrap().id, "pick");
    assert_eq!(listed.choice(u(102), "other"), None);
    assert_eq!(listed.progression(u(102), "path").unwrap().id, "path");
    assert_eq!(listed.progression(u(102), "other"), None);
    assert_eq!(listed.creation(u(102)).unwrap().steps.len(), 1);
    assert_eq!(listed.premade(u(102), u(121)).unwrap().creature, u(121));
    assert_eq!(listed.premade(u(102), u(122)), None);

    let standard = [Document::Ruleset(Box::new(Fixture::standard().ruleset))];
    let standard = RulesCatalog::from_documents(standard.iter());
    assert_eq!(standard.rest(u(102), RestId(u(141))), None);
    assert_eq!(standard.option(u(102), "drill"), None);
    assert_eq!(standard.choice(u(102), "pick"), None);
    assert_eq!(standard.progression(u(102), "path"), None);
    assert_eq!(standard.creation(u(102)), None);
    assert_eq!(standard.premade(u(102), u(121)), None);

    // First document per id wins across every kind; other kinds are ignored.
    let mut docs = records::documents();
    let mut later_ruleset = ruleset.clone();
    later_ruleset.slug = "later-ruleset".to_owned();
    docs.push(Document::Ruleset(Box::new(later_ruleset)));
    let mut later_item = catalog.item(u(170)).unwrap().clone();
    later_item
        .stats
        .insert("weight".to_owned(), Fx16_16::from_int(9));
    docs.push(Document::Item(later_item));
    let mut later_effect = catalog.effect(u(151)).unwrap().clone();
    later_effect.modifiers[0].value = 99;
    docs.push(Document::Effect(later_effect));
    let mut later_creature = catalog.creature(u(121)).unwrap().clone();
    later_creature
        .stats
        .insert("alpha".to_owned(), Fx16_16::from_int(99));
    docs.push(Document::Creature(later_creature));
    let mut other_kind = records::fixture().abilities[&u(108)].clone();
    other_kind.id = u(170);
    docs.push(Document::Ability(other_kind));
    let first = RulesCatalog::from_documents(docs.iter());
    assert_eq!(first.ruleset(u(102)).unwrap().slug, "probe-ruleset");
    assert_eq!(
        first.item(u(170)).unwrap().stats.get("weight"),
        Some(&Fx16_16::from_int(3))
    );
    assert_eq!(first.effect(u(151)).unwrap().modifiers[0].value, 1);
    assert_eq!(
        first.creature(u(121)).unwrap().stats.get("alpha"),
        Some(&Fx16_16::from_int(8))
    );
}

fn progression_granting(ability: Ulid) -> ProgressionWire {
    serde_json::from_value(json!({
        "id": "path",
        "name": "probe.path",
        "levels": [{
            "grants": [
                {"type": "ability", "value": ability.to_string()},
                {"type": "ability", "value": ability.to_string()}
            ]
        }]
    }))
    .expect("progression")
}

fn creation_granting(ability: Ulid) -> CreationWire {
    serde_json::from_value(json!({
        "steps": [
            {"type": "grant", "value": [{"type": "ability", "value": ability.to_string()}]}
        ]
    }))
    .expect("creation")
}

#[test]
fn granted_only_reads_every_grant_site() {
    let e = records::catalog().ruleset(u(102)).unwrap().clone();
    assert_eq!(granted_only_abilities(&e), BTreeSet::from([u(108)]));

    // Progression levels alone contribute too, once.
    let mut progression = e.clone();
    progression.progressions = Some(vec![progression_granting(u(103))]);
    assert_eq!(
        granted_only_abilities(&progression),
        BTreeSet::from([u(103), u(108)])
    );

    // Creation grant steps alone contribute too.
    let mut creation = e.clone();
    creation.creation = Some(creation_granting(u(103)));
    assert_eq!(
        granted_only_abilities(&creation),
        BTreeSet::from([u(103), u(108)])
    );

    // Both together, with a nested items grant adding nothing.
    let mut both = e.clone();
    both.progressions = Some(vec![progression_granting(u(103))]);
    let mut creation = creation_granting(u(103));
    let items: GrantWire = serde_json::from_value(json!({
        "type": "items",
        "value": {"inventory": [uid(170)]}
    }))
    .expect("items grant");
    creation.steps.push(CreationStepWire::Grant(vec![items]));
    both.creation = Some(creation);
    let extra: OptionWire = serde_json::from_value(json!({
        "id": "extra",
        "name": "probe.extra",
        "tags": [],
        "grants": [
            {"type": "ability", "value": uid(108)},
            {"type": "items", "value": {"inventory": [uid(171)]}}
        ]
    }))
    .expect("option");
    both.options.as_mut().unwrap().push(extra);
    assert_eq!(
        granted_only_abilities(&both),
        BTreeSet::from([u(103), u(108)])
    );

    assert_eq!(
        granted_only_abilities(&Fixture::standard().ruleset),
        BTreeSet::new()
    );
}

#[test]
fn rules_do_not_move_identity() {
    let attached = records::registry();
    let builtins = OperationRegistry::builtins();
    assert_eq!(attached.identity(), builtins.identity());
    assert_eq!(
        attached.ids().collect::<Vec<_>>(),
        builtins.ids().collect::<Vec<_>>()
    );
    assert_eq!(builtins.rules(), &RulesCatalog::empty());
    assert_eq!(RulesCatalog::default(), RulesCatalog::empty());

    let fresh = OperationRegistry::new(u(900), Vec::new(), Vec::new()).expect("registry");
    assert_eq!(fresh.rules(), &RulesCatalog::empty());
    let with_rules = fresh.clone().with_rules(records::catalog());
    assert_eq!(with_rules.identity(), fresh.identity());
    assert_eq!(
        with_rules.ids().collect::<Vec<_>>(),
        fresh.ids().collect::<Vec<_>>()
    );
    assert_eq!(
        with_rules.rules(),
        &records::catalog(),
        "the attached catalog is the one read"
    );
}

fn sig(id: &str) -> ActionSignature {
    ActionSignature {
        action_id: id.into(),
        parameters: vec![],
    }
}

fn ok_pre(_: &crpg_sim::World, _: &Operation) -> Result<(), HandlerRefusal> {
    Ok(())
}

/// Records `rules().ruleset(102).is_some()` and whether the read cost a unit:
/// 11 present and free, 12 present and charged, 1 absent and free, 2 absent
/// and charged.
fn inspect(ctx: &mut OperationContext<'_>, _: &Operation) -> Result<(), HandlerRefusal> {
    let before = ctx.units_left();
    let present = ctx.rules().ruleset(u(102)).is_some();
    let after = ctx.units_left();
    let code = match (present, before == after) {
        (true, true) => 11,
        (true, false) => 12,
        (false, true) => 1,
        (false, false) => 2,
    };
    ctx.stage(|world| {
        world.set_quest_state(q(), u(code));
    })?;
    Ok(())
}

fn registry(with_catalog: bool) -> OperationRegistry {
    let handler = OperationHandler {
        target: TargetRule::Forbidden,
        changes: StoreSet::EMPTY.with(Store::Quests),
        precondition: ok_pre,
        run: inspect,
    };
    let registry = OperationRegistry::new(
        u(900),
        vec![sig("test.inspect")],
        vec![HandlerBinding {
            id: "test.inspect".into(),
            handler,
        }],
    )
    .expect("the registry builds");
    if with_catalog {
        registry.with_rules(records::catalog())
    } else {
        registry
    }
}

fn operation(actor: crpg_core::EntityId) -> Operation {
    Operation {
        id: "test.inspect".into(),
        actor,
        target: None,
        args: BTreeMap::new(),
    }
}

fn history_with_actor(seed: u64) -> (HistoryWorld, crpg_core::EntityId) {
    let mut history = HistoryWorld::new(seed);
    let actor = history.spawn(EntityMeta {}).expect("actor spawns");
    (history, actor)
}

#[test]
fn handlers_see_the_registry_catalog() {
    // HistoryWorld::apply_operation, with and without the catalog.
    let (mut history, actor) = history_with_actor(7);
    assert_eq!(
        history.apply_operation(&registry(true), &operation(actor)),
        Ok(Applied::Done)
    );
    assert_eq!(history.world().quest_state(q()), Some(u(11)));

    let (mut history, actor) = history_with_actor(7);
    assert_eq!(
        history.apply_operation(&registry(false), &operation(actor)),
        Ok(Applied::Done)
    );
    assert_eq!(history.world().quest_state(q()), Some(u(1)));

    // Campaign's entry (`Campaign::apply_operation`), with and without.
    let (history, actor) = history_with_actor(7);
    let mut campaign = Campaign::new(history);
    assert_eq!(
        campaign.apply_operation(None, &registry(true), &operation(actor)),
        Ok(CampaignApplied::Area(Applied::Done))
    );
    assert_eq!(
        campaign.area(None).unwrap().world().quest_state(q()),
        Some(u(11))
    );

    let (history, actor) = history_with_actor(7);
    let mut campaign = Campaign::new(history);
    assert_eq!(
        campaign.apply_operation(None, &registry(false), &operation(actor)),
        Ok(CampaignApplied::Area(Applied::Done))
    );
    assert_eq!(
        campaign.area(None).unwrap().world().quest_state(q()),
        Some(u(1))
    );

    // The campaign batch (`StagedState::apply_operation`), with and without.
    let (history, actor) = history_with_actor(7);
    let mut campaign = Campaign::new(history);
    let result = campaign.run_script(None, |staged| {
        staged.apply_operation(&registry(true), &operation(actor))
    });
    assert_eq!(result, Some(Ok(Ok(Applied::Done))));
    assert_eq!(
        campaign.area(None).unwrap().world().quest_state(q()),
        Some(u(11))
    );

    let (history, actor) = history_with_actor(7);
    let mut campaign = Campaign::new(history);
    let result = campaign.run_script(None, |staged| {
        staged.apply_operation(&registry(false), &operation(actor))
    });
    assert_eq!(result, Some(Ok(Ok(Applied::Done))));
    assert_eq!(
        campaign.area(None).unwrap().world().quest_state(q()),
        Some(u(1))
    );
}
