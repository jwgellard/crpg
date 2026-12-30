//! The `create` operation (C5, K3, R4(f), R10): one recipe per kind, compiled
//! against the private stage.
//!
//! Every recipe builds typed documents at their current tag with `_note`
//! absent, so the stage's own structural checks (`apply_batch`) decide what is
//! valid. Commands come in the order the contract gives: the object's
//! documents and inserts, then parent edits, then locale writes in key order,
//! then the `set` entries in key order.

use std::collections::{BTreeMap, BTreeSet};

use crpg_core::{Fx16_16, Ulid};
use crpg_data::{
    canonical_json, Ability, ActionPoolTemplate, ActionsDocument, Area, Bounds, Creature,
    DamageEntry, DataValue, DefenseWire, Dialogue, DialogueBody, DialogueNode, Document, Effect,
    EffectAimWire, EffectModifierWire, EffectOpWire, EffectTargetWire, Encounter,
    EncounterParticipant, Faction, IndexEntry, Item, JsonValue, LocaleDocument, ObjectKind,
    OutcomeBandWire, OutcomeTable, OutcomeWire, PackageId, PlacementsDocument, PolicyWire, Prop,
    Quest, QuestState, QuestTransition, RefreshWire, Ruleset, SourcePath, StatDecl, StatKindWire,
    ValueType, VarDecl, VariableScope, VariablesDocument, World,
};

use crate::intent::hints::join_words;
use crate::intent::{fields, navigate, refs, schema, units, Built, CompileCtx, OpCode, OpError};
use crate::{CampaignDocument, CreateOp, EditCommand, EditError, EditTarget, Op, Ref, SetOp};
use crate::{TextOp, MAX_BATCH_COMMANDS};

/// The `create` kinds, in C5's spelling.
const KINDS: [&str; 19] = [
    "world",
    "area",
    "creature",
    "item",
    "prop",
    "faction",
    "dialogue",
    "dialogue-line",
    "dialogue-choice",
    "dialogue-end",
    "quest",
    "quest-state",
    "encounter",
    "ability",
    "outcome-table",
    "effect",
    "ruleset",
    "variable",
    "actions",
];

/// The `unknown_kind` hint for `create`'s `kind` member.
const KIND_HINT: &str = "create with kind one of: ability, actions, area, creature, dialogue, dialogue-choice, dialogue-end, dialogue-line, effect, encounter, faction, item, outcome-table, prop, quest, quest-state, ruleset, variable, world";

/// The variable types a `variable` recipe takes.
const VALUE_TYPES: [&str; 6] = ["bool", "integer", "unsigned", "fixed", "text", "object_ref"];

/// The campaign's variable declarations.
const VARIABLES_PATH: &str = "variables/campaign_state.json";

/// Compiles `create`; no other operation reaches here.
pub(crate) fn compile_op(
    ctx: &CompileCtx<'_>,
    op: &Op,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    match op {
        Op::Create(create) => compile_create(ctx, create, fresh),
        other => Err(OpError::new(
            ctx.op,
            OpCode::UnknownOp,
            format!("/ops/{}/op", ctx.op),
            format!("unknown operation {}", other.name()),
            "create, delete, rename, set, add, remove, text, place, move, start, connect, on and import are the operations",
        )),
    }
}

// --- shared helpers ----------------------------------------------------------

/// The member pointer `/ops/<i>/<member>`.
pub(crate) fn member(ctx: &CompileCtx<'_>, name: &str) -> String {
    format!("/ops/{}/{}", ctx.op, schema::escape_token(name))
}

/// Whether `text` is a short name (Reading 25): `^[a-z0-9]+(-[a-z0-9]+)*$`,
/// 1 to 64 bytes.
pub(crate) fn is_short_name(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// A parsed logical path, or `None`.
pub(crate) fn source_path(text: &str) -> Option<SourcePath> {
    text.parse().ok()
}

/// The canonical bytes of a JSON text value.
pub(crate) fn text_bytes(text: &str) -> Vec<u8> {
    canonical_json(&JsonValue::Text(text.to_owned())).expect("text canonicalizes")
}

/// The canonical bytes of an id as written in a document.
pub(crate) fn id_bytes(id: Ulid) -> Vec<u8> {
    text_bytes(&id.to_string())
}

/// The `edit` refusal of a staged batch (B-C5).
pub(crate) fn edit_error(op: usize, error: EditError) -> OpError {
    OpError {
        op,
        code: OpCode::Edit,
        pointer: format!("/ops/{op}"),
        message: error.to_string(),
        hint: Some(
            "set the field the message names to a value of its type, or remove it".to_owned(),
        ),
        edit: Some(error),
    }
}

/// The `handle_reused` refusal.
pub(crate) fn handle_reused(op: usize, op_name: &str, name: &str) -> OpError {
    OpError::new(
        op,
        OpCode::HandleReused,
        format!("/ops/{op}/as"),
        format!("@{name} is already bound in this list"),
        format!("{op_name} with another as name"),
    )
}

/// B-C4: an `as` name is a short name and not yet bound.
pub(crate) fn check_handle(ctx: &CompileCtx<'_>, handle: Option<&String>) -> Result<(), OpError> {
    let Some(handle) = handle else {
        return Ok(());
    };
    if !is_short_name(handle) {
        return Err(OpError::new(
            ctx.op,
            OpCode::BadValue,
            member(ctx, "as"),
            "as is not a short name: lowercase letters, digits and single hyphens",
            format!(
                "{} with an as name of lowercase letters, digits and single hyphens",
                ctx.op_name
            ),
        ));
    }
    if ctx.handles.contains_key(handle) {
        return Err(handle_reused(ctx.op, ctx.op_name, handle));
    }
    Ok(())
}

/// Draws `count` ids in order; none left is `ids_exhausted` (B-C1).
pub(crate) fn draw(
    ctx: &CompileCtx<'_>,
    fresh: &mut dyn Iterator<Item = Ulid>,
    count: usize,
) -> Result<Vec<Ulid>, OpError> {
    let mut ids = Vec::with_capacity(count);
    for _ in 0..count {
        match fresh.next() {
            Some(id) => ids.push(id),
            None => {
                return Err(OpError::new(
                    ctx.op,
                    OpCode::IdsExhausted,
                    format!("/ops/{}", ctx.op),
                    "the caller supplied no more new ids",
                    "pass more new ids: each created object takes one",
                ))
            }
        }
    }
    Ok(ids)
}

/// Resolves a reference and requires one of `allowed` kinds (B-F2).
pub(crate) fn resolve_kind(
    ctx: &CompileCtx<'_>,
    reference: &Ref,
    pointer: &str,
    allowed: &[ObjectKind],
) -> Result<Ulid, OpError> {
    let (id, kind) = refs::resolve_ref(ctx, reference, pointer)?;
    if !allowed.contains(&kind) {
        return Err(wrong_kind(ctx, reference, kind, pointer, allowed));
    }
    Ok(id)
}

/// The `wrong_ref_kind` refusal for a reference of kind `found`.
pub(crate) fn wrong_kind(
    ctx: &CompileCtx<'_>,
    reference: &Ref,
    found: ObjectKind,
    pointer: &str,
    allowed: &[ObjectKind],
) -> OpError {
    let words: Vec<String> = allowed.iter().map(|kind| kind.word().to_owned()).collect();
    let joined = join_words(&words);
    OpError::new(
        ctx.op,
        OpCode::WrongRefKind,
        pointer,
        format!("{reference} is of kind {}; expected {joined}", found.word()),
        format!("{} with a reference to {joined}", ctx.op_name),
    )
}

/// A `bad_value` at `pointer`.
pub(crate) fn bad_value(
    ctx: &CompileCtx<'_>,
    pointer: impl Into<String>,
    message: impl Into<String>,
    expected: &str,
) -> OpError {
    OpError::new(
        ctx.op,
        OpCode::BadValue,
        pointer,
        message,
        format!("{} with {expected}", ctx.op_name),
    )
}

/// The document and index entry of an object in a stage.
pub(crate) fn doc_at(stage: &CampaignDocument, id: Ulid) -> Option<(&Document, &IndexEntry)> {
    let entry = stage.campaign().index.get(&id)?;
    Some((stage.campaign().documents.get(&entry.path)?, entry))
}

/// The `slug` member of the object at `id`.
pub(crate) fn slug_of(stage: &CampaignDocument, id: Ulid) -> Option<String> {
    let entry = stage.campaign().index.get(&id)?;
    let bytes = stage.canonical_files().get(&entry.path)?;
    let value = crpg_data::parse_json(bytes).ok()?;
    match navigate(&value, &format!("{}/slug", entry.pointer))? {
        JsonValue::Text(text) => Some(text.clone()),
        _ => None,
    }
}

/// Whether an object of `kind` already has short name `slug`.
pub(crate) fn slug_taken(stage: &CampaignDocument, kind: ObjectKind, slug: &str) -> bool {
    stage
        .campaign()
        .index
        .iter()
        .filter(|(_, entry)| entry.kind == kind)
        .any(|(id, _)| slug_of(stage, *id).as_deref() == Some(slug))
}

/// The campaign's default locale document (Reading 14).
pub(crate) fn default_locale_doc(stage: &CampaignDocument) -> Option<&LocaleDocument> {
    let documents = &stage.campaign().documents;
    if let Some(Document::Locale(locale)) = source_path("locale/en.json")
        .as_ref()
        .and_then(|path| documents.get(path))
    {
        if locale.locale == "en" {
            return Some(locale);
        }
    }
    documents
        .values()
        .filter_map(|document| match document {
            Document::Locale(locale) => Some(locale),
            _ => None,
        })
        .min_by(|a, b| a.locale.cmp(&b.locale))
}

/// The words a locale key has in the default locale.
pub(crate) fn default_text(stage: &CampaignDocument, key: &str) -> Option<String> {
    default_locale_doc(stage)?.strings.get(key).cloned()
}

/// Whether a locale key appears in any locale document.
fn key_used(stage: &CampaignDocument, key: &str) -> bool {
    stage
        .campaign()
        .documents
        .values()
        .any(|document| match document {
            Document::Locale(locale) => locale.strings.contains_key(key),
            _ => false,
        })
}

/// `<word>.<slug>`, made free by appending `-2`, `-3`, … (Reading 14).
pub(crate) fn free_key(stage: &CampaignDocument, word: &str, slug: &str) -> String {
    let base = format!("{word}.{slug}");
    let mut candidate = base.clone();
    let mut n = 2_u64;
    while key_used(stage, &candidate) {
        candidate = format!("{base}-{n}");
        n += 1;
    }
    candidate
}

/// `<prefix>.<slug>.<n>` with the least unused `n` from 1 (Reading 14).
fn numbered_key(stage: &CampaignDocument, prefix: &str, slug: &str) -> (u64, String) {
    let mut n = 1_u64;
    loop {
        let candidate = format!("{prefix}.{slug}.{n}");
        if !key_used(stage, &candidate) {
            return (n, candidate);
        }
        n += 1;
    }
}

/// The campaign manifest id.
fn campaign_id(stage: &CampaignDocument) -> Ulid {
    stage
        .campaign()
        .documents
        .values()
        .find_map(|document| match document {
            Document::Campaign(campaign) => Some(campaign.id),
            _ => None,
        })
        .expect("a campaign is always present")
}

/// The one object of `kind` (B-K2, B-K7): none is `unknown_ref`, several
/// `ambiguous_ref`, at `member`.
fn the_one(ctx: &CompileCtx<'_>, kind: ObjectKind, name: &str) -> Result<Ulid, OpError> {
    let ids: Vec<Ulid> = ctx
        .stage
        .campaign()
        .index
        .iter()
        .filter(|(_, entry)| entry.kind == kind)
        .map(|(id, _)| *id)
        .collect();
    match ids.as_slice() {
        [one] => Ok(*one),
        [] => Err(OpError::new(
            ctx.op,
            OpCode::UnknownRef,
            member(ctx, name),
            format!("the campaign has no {}", kind.word()),
            "create the object first, or use an id that exists",
        )),
        many => Err(OpError::new(
            ctx.op,
            OpCode::AmbiguousRef,
            member(ctx, name),
            format!("the campaign has {} {}s", many.len(), kind.word()),
            "rename one of them, or refer to it by @name or by id",
        )),
    }
}

/// One locale write to make once the documents exist.
struct TextWrite {
    /// The locale key (writes run in key order).
    key: String,
    /// The object holding the key.
    id: Ulid,
    /// Object-relative pointer of the text field.
    field: &'static str,
    /// The words.
    text: String,
}

/// A private copy of the stage that an operation builds on, with the commands
/// it has staged so far.
pub(crate) struct Stager {
    /// The copy.
    pub stage: CampaignDocument,
    /// The staged commands.
    pub commands: Vec<EditCommand>,
}

impl Stager {
    /// Starts from the operation's stage.
    pub(crate) fn new(ctx: &CompileCtx<'_>) -> Self {
        Stager {
            stage: ctx.stage.clone(),
            commands: Vec::new(),
        }
    }

    /// The operation context over this copy.
    pub(crate) fn inner<'a>(&'a self, ctx: &'a CompileCtx<'_>) -> CompileCtx<'a> {
        CompileCtx {
            stage: &self.stage,
            handles: ctx.handles,
            schemas: ctx.schemas,
            op: ctx.op,
            op_name: ctx.op_name,
        }
    }

    /// Stages `commands`; a refusal is the `edit` code.
    pub(crate) fn push(
        &mut self,
        ctx: &CompileCtx<'_>,
        commands: Vec<EditCommand>,
    ) -> Result<(), OpError> {
        self.stage
            .apply_batch(commands.clone())
            .map_err(|error| edit_error(ctx.op, error))?;
        self.commands.extend(commands);
        Ok(())
    }

    /// Stages one document.
    pub(crate) fn create_document(
        &mut self,
        ctx: &CompileCtx<'_>,
        path: &str,
        document: Document,
    ) -> Result<(), OpError> {
        let path = source_path(path).ok_or_else(|| {
            bad_value(
                ctx,
                format!("/ops/{}", ctx.op),
                format!("{path} is not a valid path"),
                "a shorter short name",
            )
        })?;
        self.push(ctx, vec![EditCommand::CreateDocument { path, document }])
    }

    /// Writes one text field in the default locale (B-L1), through the same
    /// compilation `text` uses.
    pub(crate) fn text(
        &mut self,
        ctx: &CompileCtx<'_>,
        id: Ulid,
        field: &str,
        text: &str,
    ) -> Result<(), OpError> {
        let op = Op::Text(TextOp {
            what: Ref::Id(id),
            field: Some(field.to_owned()),
            locale: None,
            value: text.to_owned(),
        });
        let commands = {
            let inner = self.inner(ctx);
            fields::compile_op(&inner, &op, &mut std::iter::empty())?
        };
        self.push(ctx, commands)
    }

    /// Stages `set` entries on the new object or package, each as its own
    /// batch (B-C1).
    fn apply_sets(
        &mut self,
        ctx: &CompileCtx<'_>,
        sets: &BTreeMap<String, JsonValue>,
        what: &Ref,
    ) -> Result<(), OpError> {
        for (key, value) in sets {
            let op = Op::Set(SetOp {
                what: what.clone(),
                field: key.clone(),
                value: value.clone(),
            });
            let result = {
                let inner = self.inner(ctx);
                fields::compile_op(&inner, &op, &mut std::iter::empty())
            };
            let commands = result.map_err(|error| set_pointer(ctx, key, error))?;
            self.push(ctx, commands)?;
        }
        Ok(())
    }

    /// Finishes a recipe: locale writes in key order, then `set` entries.
    fn finish(
        mut self,
        ctx: &CompileCtx<'_>,
        sets: &BTreeMap<String, JsonValue>,
        what: &Ref,
        mut texts: Vec<TextWrite>,
        handles: Vec<(String, Ulid)>,
    ) -> Result<Built, OpError> {
        texts.sort_by(|a, b| a.key.cmp(&b.key));
        for write in texts {
            self.text(ctx, write.id, write.field, &write.text)?;
        }
        self.apply_sets(ctx, sets, what)?;
        if self.commands.len() > MAX_BATCH_COMMANDS {
            return Err(OpError::new(
                ctx.op,
                OpCode::TooLarge,
                format!("/ops/{}", ctx.op),
                "the list compiles to more than 1024 commands",
                format!(
                    "split the list before operation {} and apply the parts as separate plans",
                    ctx.op
                ),
            ));
        }
        Ok(Built {
            commands: self.commands,
            handles,
        })
    }
}

/// Rewrites a `set` entry's failure pointer from the synthetic `set`
/// operation's members to `/ops/<i>/set/<escape(key)>` plus the path inside
/// the value (B-C1).
fn set_pointer(ctx: &CompileCtx<'_>, key: &str, mut error: OpError) -> OpError {
    let base = format!("/ops/{}", ctx.op);
    let entry = format!("{base}/set/{}", schema::escape_token(key));
    if error.pointer == format!("{base}/field") {
        error.pointer = entry;
    } else if let Some(rest) = error.pointer.strip_prefix(&format!("{base}/value")) {
        if rest.is_empty() || rest.starts_with('/') {
            error.pointer = format!("{entry}{rest}");
        }
    }
    error
}

// --- create -----------------------------------------------------------------

/// The members each kind takes, in W1's order (`kind` is always present).
fn takes(kind: &str) -> &'static [&'static str] {
    match kind {
        "world" | "item" | "prop" | "faction" | "outcome-table" | "effect" => {
            &["as", "slug", "name", "set"]
        }
        "area" => &["as", "slug", "name", "parent", "set"],
        "creature" => &["as", "slug", "name", "rules", "set"],
        "dialogue" => &["as", "slug", "name", "speaker", "text", "set"],
        "dialogue-line" => &["as", "parent", "speaker", "text", "after", "next", "set"],
        "dialogue-choice" => &["as", "parent", "text", "after", "next", "set"],
        "dialogue-end" => &["as", "parent", "after", "set"],
        "quest" => &["as", "slug", "name", "style", "set"],
        "quest-state" => &["as", "name", "parent", "terminal", "set"],
        "encounter" => &["as", "slug", "name", "rules", "with", "set"],
        "ability" => &["as", "slug", "name", "rules", "set"],
        "ruleset" => &["as", "slug", "name", "from", "set"],
        "actions" => &["slug", "set"],
        _ => &["slug", "type", "value"],
    }
}

/// The members `create` holds, in W1's order.
fn present(create: &CreateOp) -> Vec<&'static str> {
    let mut out = Vec::new();
    let mut note = |name: &'static str, held: bool| {
        if held {
            out.push(name);
        }
    };
    note("as", create.handle.is_some());
    note("slug", create.slug.is_some());
    note("name", create.name.is_some());
    note("parent", create.parent.is_some());
    note("set", !create.set.is_empty());
    note("rules", create.rules.is_some());
    note("from", create.from.is_some());
    note("with", !create.with.is_empty());
    note("speaker", create.speaker.is_some());
    note("text", create.text.is_some());
    note("after", create.after.is_some());
    note("next", create.next.is_some());
    note("style", create.style.is_some());
    note("terminal", create.terminal.is_some());
    note("type", create.value_type.is_some());
    note("value", create.value.is_some());
    out
}

/// Compiles `create`.
fn compile_create(
    ctx: &CompileCtx<'_>,
    create: &CreateOp,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let kind = create.kind.replace('_', "-");
    if !KINDS.contains(&kind.as_str()) {
        return Err(OpError::new(
            ctx.op,
            OpCode::UnknownKind,
            member(ctx, "kind"),
            format!("unknown kind {}", create.kind),
            KIND_HINT,
        ));
    }
    let taken = takes(&kind);
    if let Some(extra) = present(create)
        .into_iter()
        .find(|name| !taken.contains(name))
    {
        let mut known = vec!["kind".to_owned()];
        known.extend(taken.iter().map(|name| (*name).to_owned()));
        return Err(OpError::new(
            ctx.op,
            OpCode::UnknownField,
            member(ctx, extra),
            format!("create has no member {extra}"),
            format!("create with one of its members: {}", join_words(&known)),
        ));
    }
    check_handle(ctx, create.handle.as_ref())?;
    match kind.as_str() {
        "world" | "creature" | "item" | "prop" | "faction" | "outcome-table" | "effect" => {
            compile_plain(ctx, create, &kind, fresh)
        }
        "area" => compile_area(ctx, create, fresh),
        "dialogue" => compile_dialogue(ctx, create, fresh),
        "dialogue-line" | "dialogue-choice" | "dialogue-end" => {
            compile_node(ctx, create, &kind, fresh)
        }
        "quest" => compile_quest(ctx, create, fresh),
        "quest-state" => compile_quest_state(ctx, create, fresh),
        "encounter" => compile_encounter(ctx, create, fresh),
        "ability" => compile_ability(ctx, create, fresh),
        "ruleset" => compile_ruleset(ctx, create, fresh),
        "actions" => compile_actions(ctx, create),
        _ => compile_variable(ctx, create),
    }
}

/// The short name of a new object (Reading 25): an explicit one is checked and
/// must be free; an omitted one is the `as` name, else the kind's default
/// word, made free by appending `-2`, `-3`, ….
fn pick_slug(
    ctx: &CompileCtx<'_>,
    stage: &CampaignDocument,
    create: &CreateOp,
    object_kind: ObjectKind,
    default_word: &str,
    paths: &dyn Fn(&str) -> Vec<String>,
) -> Result<String, OpError> {
    let taken = |slug: &str| {
        slug_taken(stage, object_kind, slug)
            || paths(slug).iter().any(|path| {
                source_path(path).is_some_and(|path| stage.campaign().documents.contains_key(&path))
            })
    };
    if let Some(slug) = &create.slug {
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
                format!(
                    "a {} with short name {slug} already exists",
                    object_kind.word()
                ),
                &format!("a short name no other {} uses", object_kind.word()),
            ));
        }
        return Ok(slug.clone());
    }
    let base = create
        .handle
        .clone()
        .unwrap_or_else(|| default_word.to_owned());
    let mut candidate = base.clone();
    let mut n = 2_u64;
    while taken(&candidate) {
        candidate = format!("{base}-{n}");
        n += 1;
    }
    Ok(candidate)
}

/// The display text of a new object: `name`, else the slug.
fn display(create: &CreateOp, slug: &str) -> String {
    create.name.clone().unwrap_or_else(|| slug.to_owned())
}

/// The handles an object with `as` binds, plus its children.
fn handles_of(create: &CreateOp, main: Ulid, children: &[(&str, Ulid)]) -> Vec<(String, Ulid)> {
    let Some(handle) = &create.handle else {
        return Vec::new();
    };
    let mut out = vec![(handle.clone(), main)];
    for (suffix, id) in children {
        out.push((format!("{handle}.{suffix}"), *id));
    }
    out
}

/// The ruleset a recipe uses: `rules`, else the campaign's one ruleset.
fn pick_ruleset(ctx: &CompileCtx<'_>, create: &CreateOp) -> Result<Ulid, OpError> {
    match &create.rules {
        Some(rules) => resolve_kind(ctx, rules, &member(ctx, "rules"), &[ObjectKind::Ruleset]),
        None => the_one(ctx, ObjectKind::Ruleset, "rules"),
    }
}

/// `world`, `creature`, `item`, `prop`, `faction`, `outcome-table` and
/// `effect`: one document (B-K1, B-K3, B-K8).
fn compile_plain(
    ctx: &CompileCtx<'_>,
    create: &CreateOp,
    kind: &str,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let (object_kind, directory, word) = match kind {
        "world" => (ObjectKind::World, "worlds", "world"),
        "creature" => (ObjectKind::Creature, "creatures", "creature"),
        "item" => (ObjectKind::Item, "items", "item"),
        "prop" => (ObjectKind::Prop, "props", "prop"),
        "faction" => (ObjectKind::Faction, "factions", "faction"),
        "outcome-table" => (ObjectKind::OutcomeTable, "outcome_tables", "outcome_table"),
        _ => (ObjectKind::Effect, "effects", "effect"),
    };
    let slug = pick_slug(ctx, ctx.stage, create, object_kind, kind, &|slug| {
        vec![format!("{directory}/{slug}.json")]
    })?;
    // A creature's placeholder stats (Reading 15).
    let stats = if kind == "creature" {
        creature_stats(ctx, create)?
    } else {
        BTreeMap::new()
    };
    let ids = draw(ctx, fresh, if kind == "effect" { 2 } else { 1 })?;
    let id = ids[0];
    let key = free_key(ctx.stage, word, &slug);
    let document = match kind {
        "world" => Document::World(World {
            id,
            slug: slug.clone(),
            name: key.clone(),
            note: None,
            areas: Vec::new(),
            variables: Vec::new(),
        }),
        "creature" => Document::Creature(Creature {
            id,
            slug: slug.clone(),
            name: key.clone(),
            note: None,
            stats,
            tags: Vec::new(),
            faction: None,
            inventory: Vec::new(),
            model: None,
            equipped: None,
        }),
        "item" => Document::Item(Item {
            id,
            slug: slug.clone(),
            name: key.clone(),
            note: None,
            stats: BTreeMap::new(),
            tags: Vec::new(),
            model: None,
            equip: None,
        }),
        "prop" => Document::Prop(Prop {
            id,
            slug: slug.clone(),
            name: key.clone(),
            note: None,
            tags: Vec::new(),
            model: None,
        }),
        "faction" => Document::Faction(Faction {
            id,
            slug: slug.clone(),
            name: key.clone(),
            note: None,
            relations: Vec::new(),
        }),
        "outcome-table" => Document::OutcomeTable(OutcomeTable {
            id,
            slug: slug.clone(),
            name: key.clone(),
            note: None,
            bands: vec![
                OutcomeBandWire {
                    min_margin: i64::MIN,
                    outcome: OutcomeWire::Success,
                },
                OutcomeBandWire {
                    min_margin: 1,
                    outcome: OutcomeWire::Failure,
                },
            ],
            natural_rules: Vec::new(),
        }),
        _ => Document::Effect(Effect {
            id,
            slug: slug.clone(),
            name: key.clone(),
            note: None,
            aim: EffectAimWire::Slf,
            mod_type: slug.clone(),
            policy: PolicyWire::StackAll,
            modifiers: vec![EffectModifierWire {
                id: ids[1],
                target: EffectTargetWire::Roll,
                op: EffectOpWire::Add,
                value: 0,
                priority: 0,
                name: None,
                condition: None,
            }],
            duration_rounds: 1,
            grants: None,
            lifetime: None,
        }),
    };
    let mut stager = Stager::new(ctx);
    stager.create_document(ctx, &format!("{directory}/{slug}.json"), document)?;
    let texts = vec![TextWrite {
        key,
        id,
        field: "/name",
        text: display(create, &slug),
    }];
    stager.finish(
        ctx,
        &create.set,
        &Ref::Id(id),
        texts,
        handles_of(create, id, &[]),
    )
}

/// A creature's stats (Reading 15, B-K3): `1` for every non-derived `int` and
/// `fixed` stat of `rules`, else of every ruleset in path order.
fn creature_stats(
    ctx: &CompileCtx<'_>,
    create: &CreateOp,
) -> Result<BTreeMap<String, Fx16_16>, OpError> {
    let documents = &ctx.stage.campaign().documents;
    let rulesets: Vec<&crpg_data::Ruleset> = match &create.rules {
        Some(rules) => {
            let id = resolve_kind(ctx, rules, &member(ctx, "rules"), &[ObjectKind::Ruleset])?;
            match doc_at(ctx.stage, id) {
                Some((Document::Ruleset(ruleset), _)) => vec![ruleset.as_ref()],
                _ => Vec::new(),
            }
        }
        None => documents
            .values()
            .filter_map(|document| match document {
                Document::Ruleset(ruleset) => Some(ruleset.as_ref()),
                _ => None,
            })
            .collect(),
    };
    let mut stats = BTreeMap::new();
    for ruleset in rulesets {
        for stat in &ruleset.stats {
            if stat.derived.is_none()
                && matches!(stat.kind, StatKindWire::Int | StatKindWire::Fixed)
            {
                stats
                    .entry(stat.name.clone())
                    .or_insert_with(|| Fx16_16::from_raw(65_536));
            }
        }
    }
    Ok(stats)
}

/// `area` (B-K2).
fn compile_area(
    ctx: &CompileCtx<'_>,
    create: &CreateOp,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let slug = pick_slug(ctx, ctx.stage, create, ObjectKind::Area, "area", &|slug| {
        vec![
            format!("areas/{slug}/area.json"),
            format!("areas/{slug}/placements.json"),
        ]
    })?;
    let world = match &create.parent {
        Some(parent) => resolve_kind(ctx, parent, &member(ctx, "parent"), &[ObjectKind::World])?,
        None => the_one(ctx, ObjectKind::World, "parent")?,
    };
    let id = draw(ctx, fresh, 1)?[0];
    let key = free_key(ctx.stage, "area", &slug);
    let metres = |n: i32| Fx16_16::from_raw(n * 65_536);
    let mut stager = Stager::new(ctx);
    stager.create_document(
        ctx,
        &format!("areas/{slug}/area.json"),
        Document::Area(Area {
            id,
            slug: slug.clone(),
            name: key.clone(),
            note: None,
            bounds: Bounds {
                min: [metres(0), metres(0), metres(0)],
                max: [metres(16), metres(4), metres(16)],
            },
            neighbours: Vec::new(),
            ambience: None,
        }),
    )?;
    stager.create_document(
        ctx,
        &format!("areas/{slug}/placements.json"),
        Document::Placements(PlacementsDocument {
            area: id,
            placements: Vec::new(),
            note: None,
        }),
    )?;
    stager.push(
        ctx,
        vec![EditCommand::InsertValue {
            target: EditTarget::Object(world),
            pointer: "/areas/-".to_owned(),
            value: id_bytes(id),
        }],
    )?;
    let texts = vec![TextWrite {
        key,
        id,
        field: "/name",
        text: display(create, &slug),
    }];
    stager.finish(
        ctx,
        &create.set,
        &Ref::Id(id),
        texts,
        handles_of(create, id, &[]),
    )
}

// --- dialogue ---------------------------------------------------------------

/// The kinds a dialogue speaker may be.
const SPEAKERS: [ObjectKind; 2] = [ObjectKind::Creature, ObjectKind::Placement];

/// A required member is missing: `bad_value` "create needs <member>".
fn needs(ctx: &CompileCtx<'_>, name: &str, expected: &str) -> OpError {
    bad_value(
        ctx,
        member(ctx, name),
        format!("{} needs {name}", ctx.op_name),
        expected,
    )
}

/// `dialogue` (B-K4).
fn compile_dialogue(
    ctx: &CompileCtx<'_>,
    create: &CreateOp,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let slug = pick_slug(
        ctx,
        ctx.stage,
        create,
        ObjectKind::Dialogue,
        "dialogue",
        &|slug| vec![format!("dialogue/{slug}.json")],
    )?;
    let Some(speaker) = &create.speaker else {
        return Err(needs(
            ctx,
            "speaker",
            "a speaker, a reference to a creature or placement",
        ));
    };
    let speaker = resolve_kind(ctx, speaker, &member(ctx, "speaker"), &SPEAKERS)?;
    let ids = draw(ctx, fresh, 3)?;
    let (id, line, end) = (ids[0], ids[1], ids[2]);
    let key = free_key(ctx.stage, "dialogue", &slug);
    let (_, line_key) = numbered_key(ctx.stage, "dialogue_node", &slug);
    let mut stager = Stager::new(ctx);
    stager.create_document(
        ctx,
        &format!("dialogue/{slug}.json"),
        Document::Dialogue(Dialogue {
            id,
            slug: slug.clone(),
            name: key.clone(),
            note: None,
            entry: line,
            nodes: vec![
                DialogueNode {
                    id: line,
                    body: DialogueBody::NpcLine {
                        speaker,
                        text_key: line_key.clone(),
                        conditions: Vec::new(),
                        on_enter: Vec::new(),
                        next: Some(end),
                    },
                },
                DialogueNode {
                    id: end,
                    body: DialogueBody::End,
                },
            ],
        }),
    )?;
    let texts = vec![
        TextWrite {
            key,
            id,
            field: "/name",
            text: display(create, &slug),
        },
        TextWrite {
            key: line_key,
            id: line,
            field: "/body/text_key",
            text: create.text.clone().unwrap_or_else(|| "...".to_owned()),
        },
    ];
    stager.finish(
        ctx,
        &create.set,
        &Ref::Id(id),
        texts,
        handles_of(create, id, &[("line", line), ("end", end)]),
    )
}

/// The dialogue holding a node, from the node's document.
fn dialogue_of(stage: &CampaignDocument, node: Ulid) -> Option<Ulid> {
    let entry = stage.campaign().index.get(&node)?;
    stage
        .campaign()
        .index
        .iter()
        .find(|(_, other)| {
            other.path == entry.path
                && other.pointer.is_empty()
                && other.kind == ObjectKind::Dialogue
        })
        .map(|(id, _)| *id)
}

/// The body of a dialogue node.
fn node_body(stage: &CampaignDocument, node: Ulid) -> Option<&DialogueBody> {
    let (document, _) = doc_at(stage, node)?;
    match document {
        Document::Dialogue(dialogue) => dialogue
            .nodes
            .iter()
            .find(|candidate| candidate.id == node)
            .map(|candidate| &candidate.body),
        _ => None,
    }
}

/// `dialogue-line`, `dialogue-choice` and `dialogue-end` (B-K5).
fn compile_node(
    ctx: &CompileCtx<'_>,
    create: &CreateOp,
    kind: &str,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let parent = match &create.parent {
        Some(parent) => Some(resolve_kind(
            ctx,
            parent,
            &member(ctx, "parent"),
            &[ObjectKind::Dialogue],
        )?),
        None => None,
    };
    let speaker = if kind == "dialogue-line" {
        let Some(speaker) = &create.speaker else {
            return Err(needs(
                ctx,
                "speaker",
                "a speaker, a reference to a creature or placement",
            ));
        };
        Some(resolve_kind(
            ctx,
            speaker,
            &member(ctx, "speaker"),
            &SPEAKERS,
        )?)
    } else {
        None
    };
    // `after` must be a line or a choice of the dialogue.
    let mut after = None;
    if let Some(reference) = &create.after {
        let pointer = member(ctx, "after");
        let id = resolve_kind(ctx, reference, &pointer, &[ObjectKind::DialogueNode])?;
        let wanted = || {
            bad_value(
                ctx,
                &pointer,
                format!("{reference} is not a line or a choice of that dialogue"),
                "a line or a choice of the dialogue",
            )
        };
        if !matches!(
            node_body(ctx.stage, id),
            Some(DialogueBody::NpcLine { .. } | DialogueBody::PlayerChoice { .. })
        ) {
            return Err(wanted());
        }
        if parent.is_some() && dialogue_of(ctx.stage, id) != parent {
            return Err(wanted());
        }
        after = Some(id);
    }
    let next = match &create.next {
        Some(reference) => Some(resolve_kind(
            ctx,
            reference,
            &member(ctx, "next"),
            &[ObjectKind::DialogueNode],
        )?),
        None => None,
    };
    let dialogue = match parent.or_else(|| after.and_then(|id| dialogue_of(ctx.stage, id))) {
        Some(dialogue) => dialogue,
        None => {
            return Err(needs_one(ctx));
        }
    };
    let dialogue_slug = slug_of(ctx.stage, dialogue).unwrap_or_default();

    // The node's continuation (B-K5).
    let old_next = after.and_then(|id| match node_body(ctx.stage, id) {
        Some(DialogueBody::NpcLine { next, .. }) => *next,
        Some(DialogueBody::PlayerChoice { next, .. }) => Some(*next),
        _ => None,
    });
    let body_next = match kind {
        "dialogue-line" => Some(next.or(old_next)),
        "dialogue-choice" => {
            let target = next.or(old_next).or_else(|| first_end(ctx.stage, dialogue));
            match target {
                Some(target) => Some(Some(target)),
                None => {
                    return Err(bad_value(
                        ctx,
                        member(ctx, "next"),
                        "the dialogue has no end for the choice to continue to",
                        "next, a reference to a dialogue node",
                    ))
                }
            }
        }
        _ => None,
    };
    let id = draw(ctx, fresh, 1)?[0];

    let mut texts = Vec::new();
    let body = match kind {
        "dialogue-line" => {
            let (_, key) = numbered_key(ctx.stage, "dialogue_node", &dialogue_slug);
            texts.push(TextWrite {
                key: key.clone(),
                id,
                field: "/body/text_key",
                text: create.text.clone().unwrap_or_else(|| "...".to_owned()),
            });
            DialogueBody::NpcLine {
                speaker: speaker.expect("a line has a speaker"),
                text_key: key,
                conditions: Vec::new(),
                on_enter: Vec::new(),
                next: body_next.flatten(),
            }
        }
        "dialogue-choice" => {
            let (_, key) = numbered_key(ctx.stage, "dialogue_node", &dialogue_slug);
            texts.push(TextWrite {
                key: key.clone(),
                id,
                field: "/body/text_key",
                text: create.text.clone().unwrap_or_else(|| "...".to_owned()),
            });
            DialogueBody::PlayerChoice {
                text_key: key,
                conditions: Vec::new(),
                on_select: Vec::new(),
                next: body_next.flatten().expect("a choice has a next"),
            }
        }
        _ => DialogueBody::End,
    };
    let node = DialogueNode { id, body };
    let mut stager = Stager::new(ctx);
    let mut commands = vec![EditCommand::InsertValue {
        target: EditTarget::Object(dialogue),
        pointer: "/nodes/-".to_owned(),
        value: canonical_json(&node).expect("a node canonicalizes"),
    }];
    if let Some(after) = after {
        commands.push(EditCommand::SetValue {
            target: EditTarget::Object(after),
            pointer: "/body/next".to_owned(),
            value: id_bytes(id),
        });
    }
    stager.push(ctx, commands)?;
    stager.finish(
        ctx,
        &create.set,
        &Ref::Id(id),
        texts,
        handles_of(create, id, &[]),
    )
}

/// "create needs parent or after".
fn needs_one(ctx: &CompileCtx<'_>) -> OpError {
    bad_value(
        ctx,
        member(ctx, "parent"),
        "create needs parent or after",
        "parent, a reference to a dialogue, or after, a node of it",
    )
}

/// The first `End` node of a dialogue, in node order.
fn first_end(stage: &CampaignDocument, dialogue: Ulid) -> Option<Ulid> {
    match doc_at(stage, dialogue)? {
        (Document::Dialogue(dialogue), _) => dialogue
            .nodes
            .iter()
            .find(|node| matches!(node.body, DialogueBody::End))
            .map(|node| node.id),
        _ => None,
    }
}

// --- quests -----------------------------------------------------------------

/// One quest state of a recipe: handle suffix, locale-key role, display text,
/// whether it is terminal, and the indexes of the states it moves to.
type StateSpec = (&'static str, &'static str, bool, &'static [usize]);

/// Simple quest: Started → Completed.
const SIMPLE: [StateSpec; 2] = [
    ("started", "Started", false, &[1]),
    ("completed", "Completed", true, &[]),
];

/// Offered quest: Offered → {Accepted, Declined}, Accepted → Ready,
/// Ready → Completed.
const OFFERED: [StateSpec; 5] = [
    ("offered", "Offered", false, &[1, 4]),
    ("accepted", "Accepted", false, &[2]),
    ("ready", "Ready to hand in", false, &[3]),
    ("completed", "Completed", true, &[]),
    ("declined", "Declined", true, &[]),
];

/// `quest` (B-K6).
fn compile_quest(
    ctx: &CompileCtx<'_>,
    create: &CreateOp,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let slug = pick_slug(
        ctx,
        ctx.stage,
        create,
        ObjectKind::Quest,
        "quest",
        &|slug| vec![format!("quests/{slug}.json")],
    )?;
    let specs: &[StateSpec] = match create.style.as_deref() {
        None | Some("simple") => &SIMPLE,
        Some("offered") => &OFFERED,
        Some(other) => {
            return Err(OpError::new(
                ctx.op,
                OpCode::UnknownKind,
                member(ctx, "style"),
                format!("unknown quest style {other}"),
                "create with style simple or offered",
            ))
        }
    };
    let ids = draw(ctx, fresh, 1 + specs.len())?;
    let id = ids[0];
    let key = free_key(ctx.stage, "quest", &slug);
    let mut states = Vec::new();
    let mut texts = vec![TextWrite {
        key: key.clone(),
        id,
        field: "/name",
        text: display(create, &slug),
    }];
    let mut children = Vec::new();
    for (index, (role, text, terminal, moves)) in specs.iter().enumerate() {
        let state = ids[1 + index];
        let state_key = free_key(ctx.stage, "quest_state", &format!("{slug}.{role}"));
        states.push(QuestState {
            id: state,
            name: state_key.clone(),
            terminal: *terminal,
            on_enter: Vec::new(),
            transitions: moves
                .iter()
                .map(|target| QuestTransition {
                    target: ids[1 + target],
                    note: None,
                })
                .collect(),
        });
        texts.push(TextWrite {
            key: state_key,
            id: state,
            field: "/name",
            text: (*text).to_owned(),
        });
        children.push((*role, state));
    }
    let mut stager = Stager::new(ctx);
    stager.create_document(
        ctx,
        &format!("quests/{slug}.json"),
        Document::Quest(Quest {
            id,
            slug: slug.clone(),
            name: key,
            note: None,
            entry: ids[1],
            states,
        }),
    )?;
    stager.finish(
        ctx,
        &create.set,
        &Ref::Id(id),
        texts,
        handles_of(create, id, &children),
    )
}

/// `quest-state` (B-K6).
fn compile_quest_state(
    ctx: &CompileCtx<'_>,
    create: &CreateOp,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let Some(parent) = &create.parent else {
        return Err(needs(ctx, "parent", "parent, a reference to a quest"));
    };
    let quest = resolve_kind(ctx, parent, &member(ctx, "parent"), &[ObjectKind::Quest])?;
    let quest_slug = slug_of(ctx.stage, quest).unwrap_or_default();
    let id = draw(ctx, fresh, 1)?[0];
    let (n, key) = numbered_key(ctx.stage, "quest_state", &quest_slug);
    let state = QuestState {
        id,
        name: key.clone(),
        terminal: create.terminal.unwrap_or(false),
        on_enter: Vec::new(),
        transitions: Vec::new(),
    };
    let mut stager = Stager::new(ctx);
    stager.push(
        ctx,
        vec![EditCommand::InsertValue {
            target: EditTarget::Object(quest),
            pointer: "/states/-".to_owned(),
            value: canonical_json(&state).expect("a state canonicalizes"),
        }],
    )?;
    let texts = vec![TextWrite {
        key,
        id,
        field: "/name",
        text: create.name.clone().unwrap_or_else(|| format!("State {n}")),
    }];
    stager.finish(
        ctx,
        &create.set,
        &Ref::Id(id),
        texts,
        handles_of(create, id, &[]),
    )
}

// --- rules recipes ----------------------------------------------------------

/// `encounter` (B-K7).
fn compile_encounter(
    ctx: &CompileCtx<'_>,
    create: &CreateOp,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let slug = pick_slug(
        ctx,
        ctx.stage,
        create,
        ObjectKind::Encounter,
        "encounter",
        &|slug| vec![format!("encounters/{slug}.json")],
    )?;
    let ruleset = pick_ruleset(ctx, create)?;
    if create.with.is_empty() {
        return Err(needs(ctx, "with", "with, a list of one or more placements"));
    }
    let mut participants: Vec<EncounterParticipant> = Vec::new();
    for (index, reference) in create.with.iter().enumerate() {
        let pointer = format!("{}/{index}", member(ctx, "with"));
        let placement = resolve_kind(ctx, reference, &pointer, &[ObjectKind::Placement])?;
        if participants.iter().any(|seen| seen.placement == placement) {
            return Err(bad_value(
                ctx,
                pointer,
                format!("{reference} is listed more than once in with"),
                "each placement once in with",
            ));
        }
        participants.push(EncounterParticipant {
            placement,
            initiative: 0,
        });
    }
    let id = draw(ctx, fresh, 1)?[0];
    let key = free_key(ctx.stage, "encounter", &slug);
    let mut stager = Stager::new(ctx);
    stager.create_document(
        ctx,
        &format!("encounters/{slug}.json"),
        Document::Encounter(Encounter {
            id,
            slug: slug.clone(),
            name: key.clone(),
            note: None,
            ruleset,
            participants,
            respawns: None,
            engage: None,
        }),
    )?;
    let texts = vec![TextWrite {
        key,
        id,
        field: "/name",
        text: display(create, &slug),
    }];
    stager.finish(
        ctx,
        &create.set,
        &Ref::Id(id),
        texts,
        handles_of(create, id, &[]),
    )
}

/// The ability documents a ruleset lists, in its `abilities` order.
fn ruleset_abilities(stage: &CampaignDocument, ruleset: Ulid) -> Vec<Ability> {
    let Some((Document::Ruleset(ruleset), _)) = doc_at(stage, ruleset) else {
        return Vec::new();
    };
    ruleset
        .abilities
        .iter()
        .filter_map(|id| match doc_at(stage, *id) {
            Some((Document::Ability(ability), _)) => Some(ability.clone()),
            _ => None,
        })
        .collect()
}

/// `ability` (B-K8): a copy of the ruleset's first listed ability.
fn compile_ability(
    ctx: &CompileCtx<'_>,
    create: &CreateOp,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let slug = pick_slug(
        ctx,
        ctx.stage,
        create,
        ObjectKind::Ability,
        "ability",
        &|slug| vec![format!("abilities/{slug}.json")],
    )?;
    let ruleset = pick_ruleset(ctx, create)?;
    let Some(source) = ruleset_abilities(ctx.stage, ruleset).into_iter().next() else {
        return Err(bad_value(
            ctx,
            member(ctx, "rules"),
            "the ruleset lists no ability to copy",
            "rules, a ruleset that lists an ability",
        ));
    };
    let id = draw(ctx, fresh, 1)?[0];
    let key = free_key(ctx.stage, "ability", &slug);
    let mut ability = source;
    ability.id = id;
    ability.slug = slug.clone();
    ability.name = key.clone();
    let mut stager = Stager::new(ctx);
    stager.create_document(
        ctx,
        &format!("abilities/{slug}.json"),
        Document::Ability(ability),
    )?;
    stager.push(
        ctx,
        vec![EditCommand::InsertValue {
            target: EditTarget::Object(ruleset),
            pointer: "/abilities/-".to_owned(),
            value: id_bytes(id),
        }],
    )?;
    let texts = vec![TextWrite {
        key,
        id,
        field: "/name",
        text: display(create, &slug),
    }];
    stager.finish(
        ctx,
        &create.set,
        &Ref::Id(id),
        texts,
        handles_of(create, id, &[]),
    )
}

/// `ruleset` (K3, B-K9): a copy of a ruleset already in the campaign, or
/// without `from` the minimal set of T216 (B2).
fn compile_ruleset(
    ctx: &CompileCtx<'_>,
    create: &CreateOp,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let slug = pick_slug(
        ctx,
        ctx.stage,
        create,
        ObjectKind::Ruleset,
        "ruleset",
        &|slug| vec![format!("rulesets/{slug}.json")],
    )?;
    let Some(from) = &create.from else {
        return compile_blank_ruleset(ctx, create, &slug, fresh);
    };
    let source_id = resolve_kind(ctx, from, &member(ctx, "from"), &[ObjectKind::Ruleset])?;
    let Some((Document::Ruleset(source), _)) = doc_at(ctx.stage, source_id) else {
        return Err(bad_value(
            ctx,
            member(ctx, "from"),
            "from is not a ruleset document",
            "from, a reference to a ruleset",
        ));
    };
    let package: PackageId = slug.parse().map_err(|_| {
        bad_value(
            ctx,
            member(ctx, "slug"),
            format!("{slug} is not a package name"),
            "a slug usable as a package name",
        )
    })?;

    // What to copy, in first-use order over the abilities (B-ID).
    let abilities = ruleset_abilities(ctx.stage, source_id);
    let mut tables: Vec<Ulid> = Vec::new();
    let mut effects: Vec<Ulid> = Vec::new();
    for ability in &abilities {
        let table = ability.outcome_table;
        if matches!(
            doc_at(ctx.stage, table),
            Some((Document::OutcomeTable(_), _))
        ) && !tables.contains(&table)
        {
            tables.push(table);
        }
    }
    for ability in &abilities {
        if let Some(effect) = ability.effect {
            if matches!(doc_at(ctx.stage, effect), Some((Document::Effect(_), _)))
                && !effects.contains(&effect)
            {
                effects.push(effect);
            }
        }
    }
    let ids = draw(
        ctx,
        fresh,
        1 + abilities.len() + tables.len() + effects.len(),
    )?;
    let id = ids[0];
    let ability_ids: Vec<Ulid> = ids[1..1 + abilities.len()].to_vec();
    let table_ids: Vec<Ulid> =
        ids[1 + abilities.len()..1 + abilities.len() + tables.len()].to_vec();
    let effect_ids: Vec<Ulid> = ids[1 + abilities.len() + tables.len()..].to_vec();
    let mut remap: BTreeMap<Ulid, Ulid> = BTreeMap::new();
    for (old, new) in abilities.iter().map(|a| a.id).zip(&ability_ids) {
        remap.insert(old, *new);
    }
    for (old, new) in tables.iter().zip(&table_ids) {
        remap.insert(*old, *new);
    }
    for (old, new) in effects.iter().zip(&effect_ids) {
        remap.insert(*old, *new);
    }
    let mapped = |old: Ulid| remap.get(&old).copied().unwrap_or(old);

    let mut stager = Stager::new(ctx);
    let mut texts = Vec::new();
    let mut seen_keys = BTreeSet::new();
    let mut key_for = |stager: &Stager, word: &str, copy_slug: &str| {
        let mut key = free_key(&stager.stage, word, copy_slug);
        while !seen_keys.insert(key.clone()) {
            key.push_str("-x");
        }
        key
    };
    let copy_text = |stager: &Stager, source_name: &str, source_slug: &str| {
        default_text(&stager.stage, source_name).unwrap_or_else(|| source_slug.to_owned())
    };

    // The ruleset.
    let key = key_for(&stager, "ruleset", &slug);
    let mut copy = source.clone();
    copy.id = id;
    copy.slug = slug.clone();
    copy.name = key.clone();
    copy.package = package;
    copy.abilities = source.abilities.iter().map(|old| mapped(*old)).collect();
    stager.create_document(
        ctx,
        &format!("rulesets/{slug}.json"),
        Document::Ruleset(copy),
    )?;
    texts.push(TextWrite {
        key,
        id,
        field: "/name",
        text: display(create, &slug),
    });

    // Its abilities, outcome tables and effects.
    for (ability, new) in abilities.iter().zip(&ability_ids) {
        let copy_slug = format!("{slug}-{}", ability.slug);
        let key = key_for(&stager, "ability", &copy_slug);
        let text = copy_text(&stager, &ability.name, &ability.slug);
        let mut copy = ability.clone();
        copy.id = *new;
        copy.slug = copy_slug.clone();
        copy.name = key.clone();
        copy.outcome_table = mapped(ability.outcome_table);
        copy.effect = ability.effect.map(mapped);
        stager.create_document(
            ctx,
            &format!("abilities/{copy_slug}.json"),
            Document::Ability(copy),
        )?;
        texts.push(TextWrite {
            key,
            id: *new,
            field: "/name",
            text,
        });
    }
    for (old, new) in tables.iter().zip(&table_ids) {
        let Some((Document::OutcomeTable(table), _)) = doc_at(ctx.stage, *old) else {
            continue;
        };
        let copy_slug = format!("{slug}-{}", table.slug);
        let key = key_for(&stager, "outcome_table", &copy_slug);
        let text = copy_text(&stager, &table.name, &table.slug);
        let mut copy = table.clone();
        copy.id = *new;
        copy.slug = copy_slug.clone();
        copy.name = key.clone();
        stager.create_document(
            ctx,
            &format!("outcome_tables/{copy_slug}.json"),
            Document::OutcomeTable(copy),
        )?;
        texts.push(TextWrite {
            key,
            id: *new,
            field: "/name",
            text,
        });
    }
    for (old, new) in effects.iter().zip(&effect_ids) {
        let Some((Document::Effect(effect), _)) = doc_at(ctx.stage, *old) else {
            continue;
        };
        let copy_slug = format!("{slug}-{}", effect.slug);
        let key = key_for(&stager, "effect", &copy_slug);
        let text = copy_text(&stager, &effect.name, &effect.slug);
        let mut copy = effect.clone();
        copy.id = *new;
        copy.slug = copy_slug.clone();
        copy.name = key.clone();
        stager.create_document(
            ctx,
            &format!("effects/{copy_slug}.json"),
            Document::Effect(copy),
        )?;
        texts.push(TextWrite {
            key,
            id: *new,
            field: "/name",
            text,
        });
    }
    stager.finish(
        ctx,
        &create.set,
        &Ref::Id(id),
        texts,
        handles_of(create, id, &[]),
    )
}

/// A child slug made free against `kind`'s objects and `directory`'s
/// documents by appending `-2`, `-3`, … (T216 B6).
fn free_child_slug(
    stage: &CampaignDocument,
    kind: ObjectKind,
    directory: &str,
    base: &str,
) -> String {
    let taken = |slug: &str| {
        slug_taken(stage, kind, slug)
            || source_path(&format!("{directory}/{slug}.json"))
                .is_some_and(|path| stage.campaign().documents.contains_key(&path))
    };
    let mut candidate = base.to_owned();
    let mut n = 2_u64;
    while taken(&candidate) {
        candidate = format!("{base}-{n}");
        n += 1;
    }
    candidate
}

/// The ruleset without `from`: the minimal set of three documents, a ruleset
/// with one ability and one outcome table (T216 B2–B8).
fn compile_blank_ruleset(
    ctx: &CompileCtx<'_>,
    create: &CreateOp,
    slug: &str,
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Built, OpError> {
    let package: PackageId = slug.parse().map_err(|_| {
        bad_value(
            ctx,
            member(ctx, "slug"),
            format!("{slug} is not a package name"),
            "a slug usable as a package name",
        )
    })?;
    let ability_slug = free_child_slug(
        ctx.stage,
        ObjectKind::Ability,
        "abilities",
        &format!("{slug}-ability"),
    );
    let table_slug = free_child_slug(
        ctx.stage,
        ObjectKind::OutcomeTable,
        "outcome_tables",
        &format!("{slug}-outcome-table"),
    );
    let ids = draw(ctx, fresh, 4)?;
    let (id, pool_id, ability_id, table_id) = (ids[0], ids[1], ids[2], ids[3]);
    let ruleset_key = free_key(ctx.stage, "ruleset", slug);
    let ability_key = free_key(ctx.stage, "ability", &ability_slug);
    let table_key = free_key(ctx.stage, "outcome_table", &table_slug);
    let mut stager = Stager::new(ctx);
    stager.create_document(
        ctx,
        &format!("rulesets/{slug}.json"),
        Document::Ruleset(Box::new(minimal_ruleset(
            id,
            pool_id,
            ability_id,
            slug,
            &ruleset_key,
            package,
        ))),
    )?;
    stager.create_document(
        ctx,
        &format!("abilities/{ability_slug}.json"),
        Document::Ability(minimal_ability(
            ability_id,
            table_id,
            &ability_slug,
            &ability_key,
        )),
    )?;
    stager.create_document(
        ctx,
        &format!("outcome_tables/{table_slug}.json"),
        Document::OutcomeTable(minimal_table(table_id, &table_slug, &table_key)),
    )?;
    let texts = vec![
        TextWrite {
            key: ruleset_key,
            id,
            field: "/name",
            text: display(create, slug),
        },
        TextWrite {
            key: ability_key,
            id: ability_id,
            field: "/name",
            text: ability_slug.clone(),
        },
        TextWrite {
            key: table_key,
            id: table_id,
            field: "/name",
            text: table_slug.clone(),
        },
    ];
    stager.finish(
        ctx,
        &create.set,
        &Ref::Id(id),
        texts,
        handles_of(create, id, &[]),
    )
}

/// The minimal ruleset document (T216 B3).
fn minimal_ruleset(
    id: Ulid,
    pool_id: Ulid,
    ability_id: Ulid,
    slug: &str,
    name: &str,
    package: PackageId,
) -> Ruleset {
    Ruleset {
        id,
        slug: slug.to_owned(),
        name: name.to_owned(),
        note: None,
        package,
        version: "0.1.0".parse().expect("0.1.0 is a version"),
        stats: vec![
            StatDecl {
                name: "health".to_owned(),
                kind: StatKindWire::Int,
                derived: None,
            },
            StatDecl {
                name: "attribute".to_owned(),
                kind: StatKindWire::Int,
                derived: None,
            },
        ],
        health_stat: "health".to_owned(),
        attributes: vec!["attribute".to_owned()],
        pools: vec![ActionPoolTemplate {
            id: pool_id,
            max: 1,
            refresh: RefreshWire::OnTurnStart,
        }],
        abilities: vec![ability_id],
        round_ticks: None,
        initiative: None,
        creature_persistence: None,
        late_join: None,
        effects_on_exit: None,
        movement: None,
        preview: None,
        slots: None,
        item_totals: None,
        rests: None,
        options: None,
        choices: None,
        progressions: None,
        creation: None,
        damage_routes: None,
    }
}

/// The minimal ability document (T216 B4).
fn minimal_ability(id: Ulid, table: Ulid, slug: &str, name: &str) -> Ability {
    Ability {
        id,
        slug: slug.to_owned(),
        name: name.to_owned(),
        note: None,
        dice: "1d1".to_owned(),
        attribute: "attribute".to_owned(),
        outcome_table: table,
        damage: vec![DamageEntry {
            outcome: OutcomeWire::Success,
            amount: 0,
            dice: None,
            route: None,
        }],
        cost: 1,
        extra_costs: Vec::new(),
        ends_turn: true,
        effect: None,
        defense: DefenseWire::ActorAttribute,
        natural_die: None,
        requires_target: true,
        allow_self_target: false,
        recovery_ticks: None,
        repeats_in_real_time: None,
        bonus_stats: None,
        range: None,
        item_costs: None,
        target_bonus_stats: None,
        reaction: None,
    }
}

/// The minimal outcome table document (T216 B5).
fn minimal_table(id: Ulid, slug: &str, name: &str) -> OutcomeTable {
    OutcomeTable {
        id,
        slug: slug.to_owned(),
        name: name.to_owned(),
        note: None,
        bands: vec![
            OutcomeBandWire {
                min_margin: i64::MIN,
                outcome: OutcomeWire::Success,
            },
            OutcomeBandWire {
                min_margin: 1,
                outcome: OutcomeWire::Failure,
            },
        ],
        natural_rules: Vec::new(),
    }
}

// --- actions (T214a) --------------------------------------------------------

/// `actions` (B1, B2): one empty `crpg.actions/1` package at
/// `actions/<slug>.json`; the slug is the namespace and the file name. The
/// recipe draws no id, writes no text and binds no handle.
fn compile_actions(ctx: &CompileCtx<'_>, create: &CreateOp) -> Result<Built, OpError> {
    let Some(slug) = &create.slug else {
        return Err(needs(ctx, "slug", "slug, the package's namespace"));
    };
    if !crpg_data::is_id_part(slug) {
        return Err(bad_value(
            ctx,
            member(ctx, "slug"),
            "slug is not a namespace: 1 to 32 bytes of a-z, 0-9 and _, starting with a-z",
            "a slug of 1 to 32 bytes of a-z, 0-9 and _, starting with a-z",
        ));
    }
    if crpg_data::is_engine_namespace(slug) {
        let words: Vec<String> = crpg_data::ENGINE_NAMESPACES
            .iter()
            .map(|word| (*word).to_owned())
            .collect();
        return Err(bad_value(
            ctx,
            member(ctx, "slug"),
            format!("slug {slug} is an engine namespace"),
            &format!(
                "a slug that is not an engine namespace: {}",
                join_words(&words)
            ),
        ));
    }
    let path_text = format!("actions/{slug}.json");
    let path = source_path(&path_text).expect("an actions file name is a valid path");
    if ctx.stage.campaign().documents.contains_key(&path) {
        return Err(bad_value(
            ctx,
            member(ctx, "slug"),
            format!("an actions document actions/{slug}.json already exists"),
            "a slug no other actions document uses",
        ));
    }
    if let Some(other) = ctx
        .stage
        .campaign()
        .documents
        .iter()
        .find_map(|(path, document)| match document {
            Document::Actions(actions) if actions.namespace.as_str() == slug.as_str() => Some(path),
            _ => None,
        })
    {
        return Err(bad_value(
            ctx,
            member(ctx, "slug"),
            format!("namespace {slug} is already declared by {}", other.as_str()),
            "a slug no actions document declares as its namespace",
        ));
    }
    let mut stager = Stager::new(ctx);
    stager.create_document(
        ctx,
        &path_text,
        Document::Actions(ActionsDocument {
            note: None,
            namespace: slug.clone(),
            actions: Vec::new(),
            checks: Vec::new(),
            operations: Vec::new(),
            triggers: Vec::new(),
        }),
    )?;
    let what = Ref::Slug {
        kind: "actions".to_owned(),
        slug: slug.clone(),
    };
    stager.finish(ctx, &create.set, &what, Vec::new(), Vec::new())
}

// --- variables (R10) --------------------------------------------------------

/// `variable` (B-K10): one campaign-scope declaration.
fn compile_variable(ctx: &CompileCtx<'_>, create: &CreateOp) -> Result<Built, OpError> {
    let Some(name) = &create.slug else {
        return Err(needs(ctx, "slug", "slug, the variable's name"));
    };
    if !is_short_name(name) {
        return Err(bad_value(
            ctx,
            member(ctx, "slug"),
            "slug is not a short name: lowercase letters, digits and single hyphens",
            "a slug of lowercase letters, digits and single hyphens",
        ));
    }
    let path = source_path(VARIABLES_PATH).expect("a valid path");
    let existing = match ctx.stage.campaign().documents.get(&path) {
        Some(Document::Variables(variables)) => Some(variables),
        _ => None,
    };
    if existing.is_some_and(|variables| variables.variables.iter().any(|v| &v.name == name)) {
        return Err(bad_value(
            ctx,
            member(ctx, "slug"),
            format!("a variable named {name} already exists"),
            "a name no other variable uses",
        ));
    }
    let Some(word) = &create.value_type else {
        return Err(needs(
            ctx,
            "type",
            "type one of: bool, fixed, integer, object_ref, text, unsigned",
        ));
    };
    let Some(value_type) = VALUE_TYPES
        .contains(&word.as_str())
        .then_some(match word.as_str() {
            "bool" => ValueType::Bool,
            "integer" => ValueType::Integer,
            "unsigned" => ValueType::Unsigned,
            "fixed" => ValueType::Fixed,
            "text" => ValueType::Text,
            _ => ValueType::ObjectRef,
        })
    else {
        return Err(OpError::new(
            ctx.op,
            OpCode::UnknownKind,
            member(ctx, "type"),
            format!("unknown variable type {word}"),
            "create with type one of: bool, fixed, integer, object_ref, text, unsigned",
        ));
    };
    let Some(value) = &create.value else {
        return Err(needs(ctx, "value", "value, the variable's starting value"));
    };
    let default = variable_default(ctx, word, value)?;
    let declaration = VarDecl {
        name: name.clone(),
        value_type,
        default,
        scope: VariableScope::Campaign,
        replicated: None,
    };
    let command = match existing {
        Some(_) => EditCommand::InsertValue {
            target: EditTarget::Document(path),
            pointer: "/variables/-".to_owned(),
            value: canonical_json(&declaration).expect("a declaration canonicalizes"),
        },
        None => EditCommand::CreateDocument {
            path,
            document: Document::Variables(VariablesDocument {
                campaign: campaign_id(ctx.stage),
                variables: vec![declaration],
                note: None,
            }),
        },
    };
    Ok(Built {
        commands: vec![command],
        handles: Vec::new(),
    })
}

/// A variable's starting value as the tagged `DataValue` (B-K10).
fn variable_default(
    ctx: &CompileCtx<'_>,
    word: &str,
    value: &JsonValue,
) -> Result<DataValue, OpError> {
    let pointer = member(ctx, "value");
    let refuse = |message: &str, expected: &str| {
        bad_value(ctx, pointer.clone(), message.to_owned(), expected)
    };
    match word {
        "bool" => match value {
            JsonValue::Bool(flag) => Ok(DataValue::Bool(*flag)),
            _ => Err(refuse("expected true or false", "true or false")),
        },
        "integer" => match value {
            JsonValue::Integer(number) => Ok(DataValue::Integer(*number)),
            _ => Err(refuse("expected a whole number", "a whole number")),
        },
        "unsigned" => match value {
            JsonValue::Integer(number) if *number >= 0 => Ok(DataValue::Unsigned(*number as u64)),
            JsonValue::Unsigned(number) => Ok(DataValue::Unsigned(*number)),
            _ => Err(refuse(
                "expected a whole number of zero or more",
                "a whole number of zero or more",
            )),
        },
        "fixed" => match units::decimal_raw(value) {
            Ok(raw) => Ok(DataValue::Fixed(raw)),
            Err(_) => Err(units::decimal_error(ctx.op, &pointer, value, ctx.op_name)),
        },
        "text" => match value {
            JsonValue::Text(text) | JsonValue::Decimal(text) => Ok(DataValue::Text(text.clone())),
            _ => Err(refuse("expected text", "text")),
        },
        _ => {
            let text = match value {
                JsonValue::Text(text) | JsonValue::Decimal(text) => text,
                _ => {
                    return Err(refuse(
                        "expected a reference: @name, <kind>:<slug> or an id",
                        "a reference such as @name, <kind>:<slug> or an id",
                    ))
                }
            };
            let Some(reference) = Ref::parse(text) else {
                return Err(refuse(
                    "expected a reference: @name, <kind>:<slug> or an id",
                    "a reference such as @name, <kind>:<slug> or an id",
                ));
            };
            let (id, _) = refs::resolve_ref(ctx, &reference, &pointer)?;
            Ok(DataValue::ObjectRef(id))
        }
    }
}
