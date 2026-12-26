//! The `on` operation (E1; T053 B-10, T103 B-E1–B-E3): one event page written
//! as a `Graph` with a `Death` or `QuestStateChange` entry, `Check` nodes for
//! the `if` calls and `Action`/`Wait` nodes for the `do` steps, compiled
//! against the private stage.
//!
//! Checks run in the member order W1 lists (`as`, `slug`, `name`, `area`,
//! `when`, `if`, `do`), first failure wins; then the ids are drawn (the page,
//! one per `if` call, one per `do` step); then the commands are built.

use std::collections::{BTreeMap, BTreeSet};

use crpg_core::Ulid;
use crpg_data::{
    canonical_json, page_actions, page_checks, ActionCall, ActionSignature, DataValue, Document,
    Edge, EventGraph, JsonValue, Node, NodeBody, ObjectKind, Port, Subject, Trigger,
    TriggersDocument, ValueType, QUEST_IS, QUEST_SET,
};

use crate::intent::hints::join_words;
use crate::intent::recipes::{
    bad_value, check_handle, doc_at, draw, free_key, is_short_name, member, resolve_kind,
    slug_taken, source_path, wrong_kind, Stager,
};
use crate::intent::{refs, schema, units, Built, CompileCtx, OpCode, OpError};
use crate::{
    CampaignDocument, EditCommand, EditTarget, OnOp, Op, PageCall, PageStep, PageTrigger, Ref,
};

/// The kinds a death page's `subject` may be.
const SUBJECTS: [ObjectKind; 4] = [
    ObjectKind::Placement,
    ObjectKind::Creature,
    ObjectKind::Item,
    ObjectKind::Prop,
];

/// The checks, actions and triggers a page may use: the engine's built-ins and
/// the first actions document per namespace, in document key order (Reading 8).
struct Vocabulary {
    /// `if` calls: `page_checks()` then the kept documents' `checks`.
    checks: Vec<ActionSignature>,
    /// `do` calls: `page_actions()` then each kept document's `actions` and
    /// `operations` in key order.
    actions: Vec<ActionSignature>,
    /// `when.trigger`: each kept document's trigger ids in key order.
    triggers: Vec<String>,
}

/// Builds the vocabulary from the staged campaign.
fn vocabulary(stage: &CampaignDocument) -> Vocabulary {
    let mut checks = page_checks();
    let mut actions = page_actions();
    let mut triggers = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for document in stage.campaign().documents.values() {
        let Document::Actions(document) = document else {
            continue;
        };
        if !seen.insert(document.namespace.as_str()) {
            continue;
        }
        checks.extend(document.checks.iter().cloned());
        actions.extend(document.actions.iter().cloned());
        actions.extend(document.operations.iter().map(|op| op.action_signature()));
        triggers.extend(document.triggers.iter().map(|t| t.trigger_id.clone()));
    }
    Vocabulary {
        checks,
        actions,
        triggers,
    }
}

/// The `unknown_kind` hint for `when.trigger`.
fn trigger_hint(vocabulary: &Vocabulary) -> String {
    let mut words = vec!["death".to_owned(), "quest_state_change".to_owned()];
    words.extend(vocabulary.triggers.iter().cloned());
    format!("on with trigger {}", join_words(&words))
}

/// The `when` members a death page takes, in W1's order.
const DEATH_MEMBERS: [&str; 4] = ["trigger", "subject", "tag", "any"];

/// The `when` members a quest-state-change page takes, in W1's order.
const QUEST_MEMBERS: [&str; 3] = ["trigger", "quest", "state"];

/// Compiles `on`; no other operation reaches here.
pub(crate) fn compile_op(
    ctx: &CompileCtx<'_>,
    op: &Op,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    match op {
        Op::On(on) => compile_on(ctx, on, fresh),
        other => Err(OpError::new(
            ctx.op,
            OpCode::UnknownOp,
            format!("/ops/{}/op", ctx.op),
            format!("unknown operation {}", other.name()),
            "create, delete, rename, set, add, remove, text, place, move, start, connect, on and import are the operations",
        )),
    }
}

/// One compiled `do` step.
enum Step {
    /// An action node's call.
    Action(ActionCall),
    /// A wait node's ticks.
    Wait(u64),
}

/// The pointer of one entry of `when`.
fn when_member(ctx: &CompileCtx<'_>, name: &str) -> String {
    format!("{}/{}", member(ctx, "when"), schema::escape_token(name))
}

/// `on has no member <m>`, with the members the page's trigger takes.
fn foreign_member(ctx: &CompileCtx<'_>, name: &str, known: &[&str]) -> OpError {
    let words: Vec<String> = known.iter().map(|word| (*word).to_owned()).collect();
    OpError::new(
        ctx.op,
        OpCode::UnknownField,
        when_member(ctx, name),
        format!("on has no member {name}"),
        format!("on with one of its members: {}", join_words(&words)),
    )
}

/// A required member is missing: `bad_value` `on needs <name>` at `pointer`.
fn needs(ctx: &CompileCtx<'_>, pointer: String, name: &str, expected: &str) -> OpError {
    bad_value(ctx, pointer, format!("on needs {name}"), expected)
}

/// The short name of the page (Reading 25): an explicit one is checked and
/// must be free; an omitted one is the `as` name, else `graph`, made free by
/// appending `-2`, `-3`, ….
fn pick_slug(ctx: &CompileCtx<'_>, on: &OnOp) -> Result<String, OpError> {
    let taken = |slug: &str| slug_taken(ctx.stage, ObjectKind::Graph, slug);
    if let Some(slug) = &on.slug {
        if !is_short_name(slug) {
            return Err(bad_value(
                ctx,
                member(ctx, "slug"),
                "slug is not a short name: lowercase letters, digits and single hyphens",
                "a slug of lowercase letters, digits and single hyphens",
            ));
        }
        if taken(slug) {
            return Err(bad_value(
                ctx,
                member(ctx, "slug"),
                format!("a graph with short name {slug} already exists"),
                "a short name no other graph uses",
            ));
        }
        return Ok(slug.clone());
    }
    let base = on.handle.clone().unwrap_or_else(|| "graph".to_owned());
    let mut candidate = base.clone();
    let mut n = 2_u64;
    while taken(&candidate) {
        candidate = format!("{base}-{n}");
        n += 1;
    }
    Ok(candidate)
}

/// Whether the quest state `state` belongs to the quest `quest` (one quest per
/// document, so the same document).
fn state_of(ctx: &CompileCtx<'_>, quest: Ulid, state: Ulid) -> bool {
    let index = &ctx.stage.campaign().index;
    match (index.get(&quest), index.get(&state)) {
        (Some(a), Some(b)) => a.path == b.path,
        _ => false,
    }
}

/// The `state of another quest` refusal.
fn other_quest(ctx: &CompileCtx<'_>, pointer: String, state: &Ref) -> OpError {
    bad_value(
        ctx,
        pointer,
        format!("{state} is a state of another quest"),
        "state, a state of the same quest",
    )
}

/// The trigger of the page (B-E1).
fn trigger(
    ctx: &CompileCtx<'_>,
    when: &PageTrigger,
    vocabulary: &Vocabulary,
) -> Result<Trigger, OpError> {
    match when.trigger.as_str() {
        "death" => {
            // A member the trigger does not take is refused before the
            // exactly-one rule.
            if when.quest.is_some() {
                return Err(foreign_member(ctx, "quest", &DEATH_MEMBERS));
            }
            if when.state.is_some() {
                return Err(foreign_member(ctx, "state", &DEATH_MEMBERS));
            }
            // `any: false` and an empty tag count as not given.
            let tag = when.tag.as_ref().filter(|tag| !tag.is_empty());
            let given = usize::from(when.subject.is_some())
                + usize::from(tag.is_some())
                + usize::from(when.any);
            if given != 1 {
                return Err(bad_value(
                    ctx,
                    member(ctx, "when"),
                    "a death page needs exactly one of subject, tag or any",
                    "exactly one of subject, tag or any",
                ));
            }
            let subject = if let Some(reference) = &when.subject {
                let pointer = when_member(ctx, "subject");
                let (id, kind) = refs::resolve_ref(ctx, reference, &pointer)?;
                match kind {
                    ObjectKind::Placement => Subject::Placement { target: id },
                    ObjectKind::Creature | ObjectKind::Item | ObjectKind::Prop => {
                        Subject::Prefab { target: id }
                    }
                    other => return Err(wrong_kind(ctx, reference, other, &pointer, &SUBJECTS)),
                }
            } else if let Some(tag) = tag {
                Subject::Tag { tag: tag.clone() }
            } else {
                Subject::Any
            };
            Ok(Trigger::Death {
                subject: Some(subject),
            })
        }
        "quest_state_change" => {
            if when.subject.is_some() {
                return Err(foreign_member(ctx, "subject", &QUEST_MEMBERS));
            }
            if when.tag.is_some() {
                return Err(foreign_member(ctx, "tag", &QUEST_MEMBERS));
            }
            if when.any {
                return Err(foreign_member(ctx, "any", &QUEST_MEMBERS));
            }
            let Some(quest_ref) = &when.quest else {
                return Err(needs(
                    ctx,
                    when_member(ctx, "quest"),
                    "quest",
                    "quest, a reference to a quest",
                ));
            };
            let quest = resolve_kind(
                ctx,
                quest_ref,
                &when_member(ctx, "quest"),
                &[ObjectKind::Quest],
            )?;
            let Some(state_ref) = &when.state else {
                return Err(needs(
                    ctx,
                    when_member(ctx, "state"),
                    "state",
                    "state, a reference to a state of the quest",
                ));
            };
            let state = resolve_kind(
                ctx,
                state_ref,
                &when_member(ctx, "state"),
                &[ObjectKind::QuestState],
            )?;
            if !state_of(ctx, quest, state) {
                return Err(other_quest(ctx, when_member(ctx, "state"), state_ref));
            }
            Ok(Trigger::QuestStateChange {
                quest: Some(quest),
                state: Some(state),
            })
        }
        other if vocabulary.triggers.iter().any(|id| id == other) => {
            for (name, present) in [
                ("subject", when.subject.is_some()),
                ("tag", when.tag.is_some()),
                ("any", when.any),
                ("quest", when.quest.is_some()),
                ("state", when.state.is_some()),
            ] {
                if present {
                    return Err(foreign_member(ctx, name, &["trigger"]));
                }
            }
            Ok(Trigger::Custom {
                id: other.to_owned(),
            })
        }
        other => Err(OpError::new(
            ctx.op,
            OpCode::UnknownKind,
            when_member(ctx, "trigger"),
            format!("unknown trigger {other}"),
            trigger_hint(vocabulary),
        )),
    }
}

/// The `bad_value` for text that is not a reference.
fn bad_reference(ctx: &CompileCtx<'_>, pointer: &str) -> OpError {
    bad_value(
        ctx,
        pointer,
        "expected a reference: @name, <kind>:<slug> or an id",
        "a reference such as @name, <kind>:<slug> or an id",
    )
}

/// What a missing argument of a type asks for, for the hint.
fn describe(value_type: &ValueType) -> &'static str {
    match value_type {
        ValueType::Bool => "true or false",
        ValueType::Integer => "an integer",
        ValueType::Unsigned => "a non-negative integer",
        ValueType::Fixed => "a decimal number",
        ValueType::Text => "text",
        ValueType::ObjectRef => "a reference such as @name, <kind>:<slug> or an id",
        ValueType::List => "a value that is not a list",
        ValueType::Map => "a value that is not a map",
    }
}

/// Converts one non-reference argument by its declared `value_type` (B-E2):
/// `fixed` by B-U1, `integer`, `unsigned`, `bool` and `text` as JSON of that
/// kind (a `Decimal` is read as `Text`, B-S4); `list` and `map` are refused.
fn scalar(
    op: usize,
    op_name: &str,
    pointer: &str,
    value_type: &ValueType,
    value: &JsonValue,
) -> Result<DataValue, OpError> {
    let wrong = |message: &str| {
        OpError::new(
            op,
            OpCode::BadValue,
            pointer,
            message,
            format!("{op_name} with {}", describe(value_type)),
        )
    };
    match (value_type, value) {
        (ValueType::Fixed, _) => units::decimal_raw(value)
            .map(DataValue::Fixed)
            .map_err(|_| units::decimal_error(op, pointer, value, op_name)),
        (ValueType::Integer, JsonValue::Integer(number)) => Ok(DataValue::Integer(*number)),
        (ValueType::Integer, _) => Err(wrong("expected an integer")),
        (ValueType::Unsigned, JsonValue::Integer(number)) if *number >= 0 => {
            Ok(DataValue::Unsigned(*number as u64))
        }
        (ValueType::Unsigned, JsonValue::Unsigned(number)) => Ok(DataValue::Unsigned(*number)),
        (ValueType::Unsigned, _) => Err(wrong("expected a non-negative integer")),
        (ValueType::Bool, JsonValue::Bool(flag)) => Ok(DataValue::Bool(*flag)),
        (ValueType::Bool, _) => Err(wrong("expected true or false")),
        (ValueType::Text, JsonValue::Text(text) | JsonValue::Decimal(text)) => {
            Ok(DataValue::Text(text.clone()))
        }
        (ValueType::Text, _) => Err(wrong("expected text")),
        (ValueType::List, _) => Err(wrong("a page argument cannot be a list")),
        (ValueType::Map, _) => Err(wrong("a page argument cannot be a map")),
        (ValueType::ObjectRef, _) => Err(wrong("expected a reference")),
    }
}

/// Compiles one declared call (B-E2): the signature, the argument names, the
/// required arguments, then each argument's value in declaration order.
fn compile_call(
    ctx: &CompileCtx<'_>,
    section: &str,
    index: usize,
    call: &PageCall,
    signatures: &[ActionSignature],
    what: &str,
) -> Result<ActionCall, OpError> {
    let base = format!("{}/{index}", member(ctx, section));
    let Some(signature) = signatures
        .iter()
        .find(|signature| signature.action_id == call.call)
    else {
        let ids: Vec<String> = signatures
            .iter()
            .map(|signature| signature.action_id.clone())
            .collect();
        let hint = if what == "check" {
            format!("on with an if call of: {}", join_words(&ids))
        } else {
            format!("on with a do call of: {}, or a wait", join_words(&ids))
        };
        return Err(OpError::new(
            ctx.op,
            OpCode::UnknownKind,
            format!("{base}/call"),
            format!("unknown {what} {}", call.call),
            hint,
        ));
    };
    let mut members = vec!["call".to_owned()];
    members.extend(
        signature
            .parameters
            .iter()
            .map(|parameter| parameter.name.clone()),
    );
    for key in call.args.keys() {
        if !signature
            .parameters
            .iter()
            .any(|parameter| &parameter.name == key)
        {
            return Err(OpError::new(
                ctx.op,
                OpCode::UnknownField,
                format!("{base}/{}", schema::escape_token(key)),
                format!("on has no member {key}"),
                format!("on with one of its members: {}", join_words(&members)),
            ));
        }
    }
    for parameter in &signature.parameters {
        if parameter.required && !call.args.contains_key(&parameter.name) {
            return Err(needs(
                ctx,
                format!("{base}/{}", schema::escape_token(&parameter.name)),
                &parameter.name,
                &format!("{}, {}", parameter.name, describe(&parameter.value_type)),
            ));
        }
    }
    let quest_call = signature.action_id == QUEST_SET || signature.action_id == QUEST_IS;
    let mut quest: Option<Ulid> = None;
    let mut args = BTreeMap::new();
    for parameter in &signature.parameters {
        let Some(value) = call.args.get(&parameter.name) else {
            continue;
        };
        let pointer = format!("{base}/{}", schema::escape_token(&parameter.name));
        let data = if parameter.value_type == ValueType::ObjectRef {
            let text = match value {
                JsonValue::Text(text) | JsonValue::Decimal(text) => text,
                _ => return Err(bad_reference(ctx, &pointer)),
            };
            let Some(reference) = Ref::parse(text) else {
                return Err(bad_reference(ctx, &pointer));
            };
            let (id, kind) = refs::resolve_ref(ctx, &reference, &pointer)?;
            if quest_call && parameter.name == "quest" {
                if kind != ObjectKind::Quest {
                    return Err(wrong_kind(
                        ctx,
                        &reference,
                        kind,
                        &pointer,
                        &[ObjectKind::Quest],
                    ));
                }
                quest = Some(id);
            }
            if quest_call && parameter.name == "state" {
                if kind != ObjectKind::QuestState {
                    return Err(wrong_kind(
                        ctx,
                        &reference,
                        kind,
                        &pointer,
                        &[ObjectKind::QuestState],
                    ));
                }
                if quest.is_some_and(|quest| !state_of(ctx, quest, id)) {
                    return Err(other_quest(ctx, pointer, &reference));
                }
            }
            DataValue::ObjectRef(id)
        } else {
            scalar(ctx.op, ctx.op_name, &pointer, &parameter.value_type, value)?
        };
        args.insert(parameter.name.clone(), data);
    }
    Ok(ActionCall {
        action_id: signature.action_id.clone(),
        args,
    })
}

/// The campaign's entry area id (Reading 1): read from the staged campaign.
fn entry_area(stage: &CampaignDocument) -> Ulid {
    stage
        .campaign()
        .documents
        .values()
        .find_map(|document| match document {
            Document::Campaign(campaign) => Some(campaign.entry.area),
            _ => None,
        })
        .expect("a campaign is always present")
}

/// Resolves the entry area for an `on` with no `area` (B2): it must be an
/// indexed area. The unknown arm is written out so the author learns the
/// campaign entry area is missing, not that an object id was.
fn resolve_entry_area(ctx: &CompileCtx<'_>) -> Result<Ulid, OpError> {
    let area = entry_area(ctx.stage);
    let pointer = member(ctx, "area");
    match ctx.stage.campaign().index.get(&area) {
        None => Err(OpError::new(
            ctx.op,
            OpCode::UnknownRef,
            pointer,
            format!("the campaign entry area {area} does not exist"),
            "on with an entry area that exists, or give area on the page",
        )),
        Some(entry) if entry.kind != ObjectKind::Area => Err(wrong_kind(
            ctx,
            &Ref::Id(area),
            entry.kind,
            &pointer,
            &[ObjectKind::Area],
        )),
        Some(_) => Ok(area),
    }
}

/// Compiles `on` (B-E1–B-E3).
fn compile_on(
    ctx: &CompileCtx<'_>,
    on: &OnOp,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let vocabulary = vocabulary(ctx.stage);
    check_handle(ctx, on.handle.as_ref())?;
    let slug = pick_slug(ctx, on)?;
    let area = match &on.area {
        Some(reference) => resolve_kind(ctx, reference, &member(ctx, "area"), &[ObjectKind::Area])?,
        None => resolve_entry_area(ctx)?,
    };
    let entry = trigger(ctx, &on.when, &vocabulary)?;
    let checks = on
        .checks
        .iter()
        .enumerate()
        .map(|(index, call)| compile_call(ctx, "if", index, call, &vocabulary.checks, "check"))
        .collect::<Result<Vec<_>, _>>()?;
    if on.steps.is_empty() {
        return Err(needs(
            ctx,
            member(ctx, "do"),
            "do",
            "do, at least one call or wait",
        ));
    }
    let steps = on
        .steps
        .iter()
        .enumerate()
        .map(|(index, step)| match step {
            PageStep::Call(call) => {
                compile_call(ctx, "do", index, call, &vocabulary.actions, "action")
                    .map(Step::Action)
            }
            PageStep::Wait(ticks) => Ok(Step::Wait(*ticks)),
        })
        .collect::<Result<Vec<_>, _>>()?;

    // The ids: the page, then one per check, then one per step (B-ID).
    let ids = draw(ctx, fresh, 1 + checks.len() + steps.len())?;
    let id = ids[0];
    let key = free_key(ctx.stage, "graph", &slug);
    let check_count = checks.len();
    let mut nodes = Vec::with_capacity(ids.len() - 1);
    for (index, call) in checks.into_iter().enumerate() {
        nodes.push(Node {
            id: ids[1 + index],
            body: NodeBody::Check { call },
        });
    }
    for (index, step) in steps.into_iter().enumerate() {
        let body = match step {
            Step::Action(call) => NodeBody::Action { call },
            Step::Wait(ticks) => NodeBody::Wait { ticks },
        };
        nodes.push(Node {
            id: ids[1 + check_count + index],
            body,
        });
    }
    // `Ci -true-> Ci+1`, `Ck -true-> A1`, `Ai -next-> Ai+1`; no `false` edges.
    let edges = nodes
        .windows(2)
        .enumerate()
        .map(|(index, pair)| Edge {
            from: pair[0].id,
            port: if index < check_count {
                Port::True
            } else {
                Port::Next
            },
            to: pair[1].id,
        })
        .collect();
    let page = EventGraph {
        id,
        slug: slug.clone(),
        name: key,
        note: None,
        entry,
        start: nodes[0].id,
        nodes,
        edges,
        locals: Vec::new(),
    };

    let mut stager = Stager::new(ctx);
    let area_path = doc_at(ctx.stage, area)
        .map(|(_, entry)| entry.path.as_str().to_owned())
        .expect("a resolved area is indexed");
    let triggers = format!(
        "{}triggers.json",
        area_path
            .strip_suffix("area.json")
            .expect("an area document is stored as <area dir>/area.json")
    );
    let exists = source_path(&triggers)
        .is_some_and(|path| ctx.stage.campaign().documents.contains_key(&path));
    if exists {
        let path = source_path(&triggers).expect("a valid path");
        stager.push(
            ctx,
            vec![EditCommand::InsertValue {
                target: EditTarget::Document(path),
                pointer: "/graphs/-".to_owned(),
                value: canonical_json(&page).expect("a page canonicalizes"),
            }],
        )?;
    } else {
        stager.create_document(
            ctx,
            &triggers,
            Document::Triggers(TriggersDocument {
                area,
                graphs: vec![page],
                note: None,
            }),
        )?;
    }
    stager.text(
        ctx,
        id,
        "/name",
        on.name.as_deref().unwrap_or(slug.as_str()),
    )?;
    let handles = on
        .handle
        .iter()
        .map(|handle| (handle.clone(), id))
        .collect();
    Ok(Built {
        commands: stager.commands,
        handles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A call-free conversion: no stage is needed for a scalar argument.
    fn convert(value_type: ValueType, value: JsonValue) -> Result<DataValue, OpError> {
        scalar(3, "on", "/ops/3/do/0/n", &value_type, &value)
    }

    fn refusal(value_type: ValueType, value: JsonValue) -> OpError {
        convert(value_type, value).expect_err("must refuse")
    }

    #[test]
    fn fixed_goes_through_the_decimal_reader() {
        assert_eq!(
            convert(ValueType::Fixed, JsonValue::Text("1.5".to_owned())),
            Ok(DataValue::Fixed(crpg_core::Fx16_16::from_raw(98_304)))
        );
        assert_eq!(
            convert(ValueType::Fixed, JsonValue::Integer(2)),
            Ok(DataValue::Fixed(crpg_core::Fx16_16::from_raw(131_072)))
        );
        let inexact = refusal(ValueType::Fixed, JsonValue::Text("0.1".to_owned()));
        assert_eq!(inexact.code, OpCode::BadUnit);
        assert_eq!(inexact.op, 3);
        assert_eq!(inexact.pointer, "/ops/3/do/0/n");
        assert_eq!(inexact.message, "0.1 is not exact in 16 fractional bits");
        assert_eq!(
            inexact.hint.as_deref(),
            Some("on with 0.0999908447265625 or 0.100006103515625 instead")
        );
        let not_a_number = refusal(ValueType::Fixed, JsonValue::Bool(true));
        assert_eq!(not_a_number.code, OpCode::BadValue);
        assert_eq!(not_a_number.message, "expected a decimal number");
    }

    #[test]
    fn integers_are_json_integers() {
        assert_eq!(
            convert(ValueType::Integer, JsonValue::Integer(-3)),
            Ok(DataValue::Integer(-3))
        );
        for value in [
            JsonValue::Unsigned(u64::MAX),
            JsonValue::Text("3".to_owned()),
            JsonValue::Bool(true),
        ] {
            let error = refusal(ValueType::Integer, value);
            assert_eq!(error.code, OpCode::BadValue);
            assert_eq!(error.message, "expected an integer");
            assert_eq!(error.hint.as_deref(), Some("on with an integer"));
        }
    }

    #[test]
    fn unsigned_are_non_negative_json_integers() {
        assert_eq!(
            convert(ValueType::Unsigned, JsonValue::Integer(0)),
            Ok(DataValue::Unsigned(0))
        );
        assert_eq!(
            convert(ValueType::Unsigned, JsonValue::Integer(7)),
            Ok(DataValue::Unsigned(7))
        );
        assert_eq!(
            convert(ValueType::Unsigned, JsonValue::Unsigned(u64::MAX)),
            Ok(DataValue::Unsigned(u64::MAX))
        );
        for value in [
            JsonValue::Integer(-1),
            JsonValue::Text("7".to_owned()),
            JsonValue::Null,
        ] {
            let error = refusal(ValueType::Unsigned, value);
            assert_eq!(error.code, OpCode::BadValue);
            assert_eq!(error.message, "expected a non-negative integer");
            assert_eq!(
                error.hint.as_deref(),
                Some("on with a non-negative integer")
            );
        }
    }

    #[test]
    fn bools_and_text_are_json_of_their_kind() {
        assert_eq!(
            convert(ValueType::Bool, JsonValue::Bool(false)),
            Ok(DataValue::Bool(false))
        );
        let error = refusal(ValueType::Bool, JsonValue::Integer(1));
        assert_eq!(error.code, OpCode::BadValue);
        assert_eq!(error.message, "expected true or false");
        assert_eq!(error.hint.as_deref(), Some("on with true or false"));

        assert_eq!(
            convert(ValueType::Text, JsonValue::Text("hi".to_owned())),
            Ok(DataValue::Text("hi".to_owned()))
        );
        // A bare fraction is the quoted string (B-S4).
        assert_eq!(
            convert(ValueType::Text, JsonValue::Decimal("1.5".to_owned())),
            Ok(DataValue::Text("1.5".to_owned()))
        );
        let error = refusal(ValueType::Text, JsonValue::Integer(5));
        assert_eq!(error.code, OpCode::BadValue);
        assert_eq!(error.message, "expected text");
        assert_eq!(error.hint.as_deref(), Some("on with text"));
    }

    #[test]
    fn lists_and_maps_are_refused() {
        let error = refusal(ValueType::List, JsonValue::List(Vec::new()));
        assert_eq!(error.code, OpCode::BadValue);
        assert_eq!(error.message, "a page argument cannot be a list");
        assert_eq!(
            error.hint.as_deref(),
            Some("on with a value that is not a list")
        );
        let error = refusal(ValueType::Map, JsonValue::Map(BTreeMap::new()));
        assert_eq!(error.code, OpCode::BadValue);
        assert_eq!(error.message, "a page argument cannot be a map");
        assert_eq!(
            error.hint.as_deref(),
            Some("on with a value that is not a map")
        );
    }

    #[test]
    fn describe_covers_every_type() {
        assert_eq!(
            describe(&ValueType::ObjectRef),
            "a reference such as @name, <kind>:<slug> or an id"
        );
        assert_eq!(describe(&ValueType::Fixed), "a decimal number");
    }

    #[test]
    fn a_reference_is_never_a_scalar() {
        // `compile_call` resolves object references itself; the scalar
        // converter refuses one rather than guessing.
        let error = refusal(ValueType::ObjectRef, JsonValue::Text("@q".to_owned()));
        assert_eq!(error.code, OpCode::BadValue);
        assert_eq!(error.message, "expected a reference");
        assert_eq!(
            error.hint.as_deref(),
            Some("on with a reference such as @name, <kind>:<slug> or an id")
        );
    }
}
