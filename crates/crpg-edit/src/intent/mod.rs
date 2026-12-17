//! The authoring intent layer (ADR-0038 §C): one operation layer above
//! `EditCommand` that compiles an ordered list of operations into commands and
//! applies them with one `apply_batch`.
//!
//! T103c ships the core: the types, the compile/apply driver, reference
//! resolution, schema-derived field typing, author-unit decimals, the closed
//! error codes and both hint tables, and the `set`, `add`, `remove` and `text`
//! operations plus their plan codec. T103d adds `rename`, `delete` and
//! `import` (`objects.rs`). T103e adds `create` (`recipes.rs`) and `place`,
//! `move`, `start` and `connect` (`world.rs`). T103f adds `on` (`pages.rs`).
//!
//! `OpError` carries an `EditError` unchanged (Reading 9), so its `Err` variant
//! is necessarily large; that shape is the contract.
#![allow(clippy::result_large_err)]

mod fields;
mod hints;
mod objects;
mod pages;
mod recipes;
mod refs;
pub(crate) mod schema;
mod units;
mod world;

use std::collections::BTreeMap;
use std::fmt;

use crpg_core::Ulid;
use crpg_data::JsonValue;

use crate::{CampaignDocument, CommandReceipt, EditCommand, EditError};

/// A reference to an object (C4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ref {
    /// `@name`: bound earlier in the same list by `as` (or a recipe child, `@main.started`).
    Handle(String),
    /// `<kind>:<slug>`: the one object of that kind with that short name.
    Slug {
        /// Object-kind word (hyphens read as underscores).
        kind: String,
        /// Short name.
        slug: String,
    },
    /// A 26-character ULID.
    Id(Ulid),
}

impl Ref {
    /// `@` + a non-empty name → `Handle`; else text containing `:`, split at
    /// the first, → `Slug` (both sides non-empty); else 26 characters that
    /// `Ulid::from_str` accepts (either case) → `Id`; anything else `None`.
    pub fn parse(text: &str) -> Option<Ref> {
        if let Some(name) = text.strip_prefix('@') {
            return (!name.is_empty()).then(|| Ref::Handle(name.to_owned()));
        }
        if let Some((kind, slug)) = text.split_once(':') {
            return (!kind.is_empty() && !slug.is_empty()).then(|| Ref::Slug {
                kind: kind.to_owned(),
                slug: slug.to_owned(),
            });
        }
        if text.chars().count() == 26 {
            if let Ok(id) = text.parse::<Ulid>() {
                return Some(Ref::Id(id));
            }
        }
        None
    }
}

impl fmt::Display for Ref {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ref::Handle(name) => write!(f, "@{name}"),
            Ref::Slug { kind, slug } => write!(f, "{kind}:{slug}"),
            Ref::Id(id) => write!(f, "{id}"),
        }
    }
}

/// The thirteen operation words, in C3's order.
pub const OP_NAMES: [&str; 13] = [
    "create", "delete", "rename", "set", "add", "remove", "text", "place", "move", "start",
    "connect", "on", "import",
];

/// One C3 operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// `create`: a new object from its kind's recipe (C5, K3, R4(f), R10).
    Create(CreateOp),
    /// `delete`: an object or an `assets.lock` key (C8, A5).
    Delete(DeleteOp),
    /// `rename`: short name and/or display text.
    Rename(RenameOp),
    /// `set`: one field.
    Set(SetOp),
    /// `add`: insert into a list field.
    Add(AddOp),
    /// `remove`: a list member, map entry or optional field.
    Remove(RemoveOp),
    /// `text`: display text of one text field in one locale.
    Text(TextOp),
    /// `place`: a creature, item or prop in an area.
    Place(PlaceOp),
    /// `move`: reposition a placement.
    Move(MoveOp),
    /// `start`: make a placement the player start.
    Start(StartOp),
    /// `connect`: dialogue node → node, or quest state → state.
    Connect(ConnectOp),
    /// `on`: one event page (E1).
    On(OnOp),
    /// `import`: record an imported asset (A1, A3).
    Import(ImportOp),
}

impl Op {
    /// This operation's word in [`OP_NAMES`].
    pub fn name(&self) -> &'static str {
        match self {
            Op::Create(_) => "create",
            Op::Delete(_) => "delete",
            Op::Rename(_) => "rename",
            Op::Set(_) => "set",
            Op::Add(_) => "add",
            Op::Remove(_) => "remove",
            Op::Text(_) => "text",
            Op::Place(_) => "place",
            Op::Move(_) => "move",
            Op::Start(_) => "start",
            Op::Connect(_) => "connect",
            Op::On(_) => "on",
            Op::Import(_) => "import",
        }
    }
}

/// `create`: a new object from its kind's recipe (C5, K3, R4(f), R10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateOp {
    /// Object-kind word.
    pub kind: String,
    /// Bound name (plan `as`).
    pub handle: Option<String>,
    /// Short name.
    pub slug: Option<String>,
    /// Display text.
    pub name: Option<String>,
    /// Containing object.
    pub parent: Option<Ref>,
    /// Field values, pointer → value.
    pub set: BTreeMap<String, JsonValue>,
    /// The ruleset whose rules the recipe uses.
    pub rules: Option<Ref>,
    /// The ruleset to copy rules from (K3).
    pub from: Option<Ref>,
    /// Participants (`encounter`).
    pub with: Vec<Ref>,
    /// Dialogue speaker.
    pub speaker: Option<Ref>,
    /// Dialogue line text.
    pub text: Option<String>,
    /// Node to wire in after.
    pub after: Option<Ref>,
    /// Continuation node.
    pub next: Option<Ref>,
    /// Quest style.
    pub style: Option<String>,
    /// Whether a node is terminal.
    pub terminal: Option<bool>,
    /// Variable value type (plan `type`).
    pub value_type: Option<String>,
    /// Variable default.
    pub value: Option<JsonValue>,
}

/// `delete`: exactly one of `what` (an object) or `asset` (an `assets.lock` key).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteOp {
    /// The object to delete.
    pub what: Option<Ref>,
    /// The asset to forget.
    pub asset: Option<String>,
    /// Whether to remove the uses that block the delete.
    pub detach: bool,
}

/// `rename`: short name and/or display text; at least one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameOp {
    /// The object to rename.
    pub what: Ref,
    /// New short name.
    pub slug: Option<String>,
    /// New display text.
    pub name: Option<String>,
}

/// `set`: one field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetOp {
    /// The object.
    pub what: Ref,
    /// Object-relative RFC 6901 pointer.
    pub field: String,
    /// The value to write.
    pub value: JsonValue,
}

/// `add`: insert into a list field, appended unless `index` is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddOp {
    /// The object.
    pub what: Ref,
    /// Object-relative pointer to the list.
    pub field: String,
    /// The value to insert.
    pub value: JsonValue,
    /// Zero-based insertion index.
    pub index: Option<u64>,
}

/// `remove`: a list member, map entry or optional field; with `value`, the
/// first member of the list `field` equal to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveOp {
    /// The object.
    pub what: Ref,
    /// Object-relative pointer.
    pub field: String,
    /// The list member to remove, when present.
    pub value: Option<JsonValue>,
}

/// `text`: display text of one text field in one locale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextOp {
    /// The object.
    pub what: Ref,
    /// Object-relative pointer to the text field (default `/name`).
    pub field: Option<String>,
    /// Locale tag (default: the campaign's default locale).
    pub locale: Option<String>,
    /// The words.
    pub value: String,
}

/// `place`: a creature, item or prop in an area; decimals in metres and degrees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceOp {
    /// The prefab.
    pub what: Ref,
    /// The area.
    pub area: Ref,
    /// XYZ position, metres.
    pub at: [String; 3],
    /// XYZ rotation, degrees.
    pub rotation: Option<[String; 3]>,
    /// XYZ scale.
    pub scale: Option<[String; 3]>,
    /// Bound name.
    pub handle: Option<String>,
    /// Short name.
    pub slug: Option<String>,
    /// Display text.
    pub name: Option<String>,
    /// Author tags.
    pub tags: Vec<String>,
}

/// `move`: new position, rotation and/or scale of a placement; at least one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveOp {
    /// The placement.
    pub what: Ref,
    /// New position.
    pub at: Option<[String; 3]>,
    /// New rotation.
    pub rotation: Option<[String; 3]>,
    /// New scale.
    pub scale: Option<[String; 3]>,
}

/// `start`: make a placement the player start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartOp {
    /// The placement.
    pub what: Ref,
}

/// `connect`: dialogue node → node, or quest state → state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectOp {
    /// Source.
    pub from: Ref,
    /// Destination.
    pub to: Ref,
}

/// `on`: one event page (E1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnOp {
    /// Bound name.
    pub handle: Option<String>,
    /// Short name.
    pub slug: Option<String>,
    /// Display text.
    pub name: Option<String>,
    /// Owning area, when the page is area-scoped.
    pub area: Option<Ref>,
    /// Trigger and subject.
    pub when: PageTrigger,
    /// Checks (plan `if`).
    pub checks: Vec<PageCall>,
    /// Steps (plan `do`).
    pub steps: Vec<PageStep>,
}

/// A page's trigger and subject.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageTrigger {
    /// Trigger word.
    pub trigger: String,
    /// What dies (death pages).
    pub subject: Option<Ref>,
    /// A tag (death pages).
    pub tag: Option<String>,
    /// Whether anything dies (death pages).
    pub any: bool,
    /// The quest (quest_state_change pages).
    pub quest: Option<Ref>,
    /// The state (quest_state_change pages).
    pub state: Option<Ref>,
}

/// One declared call: `call` is a signature's `action_id`; `args` by parameter name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageCall {
    /// Action id.
    pub call: String,
    /// Arguments by parameter name.
    pub args: BTreeMap<String, JsonValue>,
}

/// One `do` step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageStep {
    /// Invoke a declared action.
    Call(PageCall),
    /// Wait a relative tick count.
    Wait(u64),
}

/// `import`: record an imported asset (A1, A3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOp {
    /// Source file path.
    pub file: String,
    /// Bound name (plan `as`).
    pub name: String,
    /// Asset class.
    pub class: String,
    /// Source digest, filled by the host.
    pub digest: Option<crpg_data::Digest>,
}

/// `compile`'s result (C2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    /// Every command, in operation order, then the order B-items give.
    pub commands: Vec<EditCommand>,
    /// Every handle bound in the list (name without `@`) → its id.
    pub handles: BTreeMap<String, Ulid>,
}

/// `apply_ops`'s result (C2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpReceipt {
    /// The single batch receipt.
    pub receipt: CommandReceipt,
    /// Every handle bound in the list.
    pub handles: BTreeMap<String, Ulid>,
}

/// The closed C9 code set; `as_str` and `Display` give the snake_case word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpCode {
    /// A plan named no operation word.
    UnknownOp,
    /// An operation named an unknown kind, class, trigger, action or reference kind.
    UnknownKind,
    /// A field pointer names no schema position.
    UnknownField,
    /// A reference names nothing in the stage.
    UnknownRef,
    /// A slug reference names more than one object.
    AmbiguousRef,
    /// A reference names an object of the wrong kind.
    WrongRefKind,
    /// A value is malformed for its field.
    BadValue,
    /// A decimal is within range but not exact in 16 fractional bits.
    BadUnit,
    /// A handle is bound twice in one list.
    HandleReused,
    /// The caller supplied no more new ids.
    IdsExhausted,
    /// The list compiles to more than 1024 commands.
    TooLarge,
    /// An object or asset is still used.
    Referenced,
    /// A field is read-only.
    Protected,
    /// A staged batch was refused by `EditError`.
    Edit,
    /// A plan document is not a plan.
    BadPlan,
}

impl OpCode {
    /// The stable snake_case wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            OpCode::UnknownOp => "unknown_op",
            OpCode::UnknownKind => "unknown_kind",
            OpCode::UnknownField => "unknown_field",
            OpCode::UnknownRef => "unknown_ref",
            OpCode::AmbiguousRef => "ambiguous_ref",
            OpCode::WrongRefKind => "wrong_ref_kind",
            OpCode::BadValue => "bad_value",
            OpCode::BadUnit => "bad_unit",
            OpCode::HandleReused => "handle_reused",
            OpCode::IdsExhausted => "ids_exhausted",
            OpCode::TooLarge => "too_large",
            OpCode::Referenced => "referenced",
            OpCode::Protected => "protected",
            OpCode::Edit => "edit",
            OpCode::BadPlan => "bad_plan",
        }
    }
}

/// One operation-list failure (C9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpError {
    /// Zero-based operation index; 0 for a failure outside any operation.
    pub op: usize,
    /// What failed.
    pub code: OpCode,
    /// RFC 6901 pointer into the plan document (Reading 8).
    pub pointer: String,
    /// Lowercase detail (Errors).
    pub message: String,
    /// Always `Some`; the Errors table's hint.
    pub hint: Option<String>,
    /// `Some` exactly when `code == OpCode::Edit`.
    pub edit: Option<EditError>,
}

impl OpError {
    /// Builds an error with a hint and no carried `EditError`.
    pub(crate) fn new(
        op: usize,
        code: OpCode,
        pointer: impl Into<String>,
        message: impl Into<String>,
        hint: impl Into<String>,
    ) -> Self {
        OpError {
            op,
            code,
            pointer: pointer.into(),
            message: message.into(),
            hint: Some(hint.into()),
            edit: None,
        }
    }
}

impl fmt::Display for OpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.pointer.is_empty() {
            write!(
                f,
                "op {}: {}: {}",
                self.op,
                self.code.as_str(),
                self.message
            )
        } else {
            write!(
                f,
                "op {}: {} at {}: {}",
                self.op,
                self.code.as_str(),
                self.pointer,
                self.message
            )
        }
    }
}

impl std::error::Error for OpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.edit
            .as_ref()
            .map(|error| error as &(dyn std::error::Error + 'static))
    }
}

/// The context one operation's compilation reads from: the private stage, the
/// handles bound so far, the schemas and the operation index.
pub(crate) struct CompileCtx<'a> {
    /// The private copy of the document, for reads.
    pub stage: &'a CampaignDocument,
    /// Handles bound so far (name without `@` → id).
    pub handles: &'a BTreeMap<String, Ulid>,
    /// The generated schemas.
    pub schemas: &'a schema::Schemas,
    /// Zero-based operation index.
    pub op: usize,
    /// The failing operation's word.
    pub op_name: &'static str,
}

/// What one operation compiled to: its commands and the handles it binds.
pub(crate) struct Built {
    /// The commands, in the order the B-items give.
    pub commands: Vec<EditCommand>,
    /// Handles to bind once the commands are staged (name without `@`).
    pub handles: Vec<(String, Ulid)>,
}

impl From<Vec<EditCommand>> for Built {
    fn from(commands: Vec<EditCommand>) -> Self {
        Built {
            commands,
            handles: Vec::new(),
        }
    }
}

/// Navigates a parsed `JsonValue` to the subtree at an RFC 6901 `pointer`.
pub(crate) fn navigate<'a>(value: &'a JsonValue, pointer: &str) -> Option<&'a JsonValue> {
    if pointer.is_empty() {
        return Some(value);
    }
    let mut current = value;
    for raw in pointer.split('/').skip(1) {
        let token = raw.replace("~1", "/").replace("~0", "~");
        match current {
            JsonValue::Map(map) => current = map.get(&token)?,
            JsonValue::List(list) => {
                let index: usize = token.parse().ok()?;
                current = list.get(index)?;
            }
            _ => return None,
        }
    }
    Some(current)
}

/// Reads a value from the stage's canonical bytes at an absolute pointer.
pub(crate) fn read_value(
    ctx: &CompileCtx<'_>,
    path: &crpg_data::SourcePath,
    pointer: &str,
) -> Option<JsonValue> {
    let bytes = ctx.stage.canonical_files().get(path)?;
    let value = crpg_data::parse_json(bytes).ok()?;
    navigate(&value, pointer).cloned()
}

/// Compiles `ops` against `doc`, pulling new ids from `fresh` (C2). Never
/// changes `doc`; may consume ids from `fresh` even when it fails.
pub fn compile(
    doc: &CampaignDocument,
    ops: &[Op],
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<Compiled, OpError> {
    let schemas = schema::Schemas::load();
    let mut stage = doc.clone();
    let mut handles: BTreeMap<String, Ulid> = BTreeMap::new();
    let mut commands = Vec::new();

    for (i, op) in ops.iter().enumerate() {
        let ctx = CompileCtx {
            stage: &stage,
            handles: &handles,
            schemas: &schemas,
            op: i,
            op_name: op.name(),
        };
        let Built {
            commands: built,
            handles: bound,
        } = match op {
            Op::Create(_) => recipes::compile_op(&ctx, op, fresh)?,
            Op::Place(_) | Op::Move(_) | Op::Start(_) | Op::Connect(_) => {
                world::compile_op(&ctx, op, fresh)?
            }
            Op::On(_) => pages::compile_op(&ctx, op, fresh)?,
            Op::Rename(_) | Op::Delete(_) | Op::Import(_) => {
                objects::compile_op(&ctx, op, fresh)?.into()
            }
            _ => fields::compile_op(&ctx, op, fresh)?.into(),
        };
        if commands.len() + built.len() > crate::MAX_BATCH_COMMANDS {
            return Err(OpError::new(
                i,
                OpCode::TooLarge,
                format!("/ops/{i}"),
                "the list compiles to more than 1024 commands",
                format!(
                    "split the list before operation {i} and apply the parts as separate plans"
                ),
            ));
        }
        if let Err(error) = stage.apply_batch(built.clone()) {
            return Err(recipes::edit_error(i, error));
        }
        commands.extend(built);
        for (name, id) in bound {
            if handles.insert(name.clone(), id).is_some() {
                return Err(recipes::handle_reused(i, op.name(), &name));
            }
        }
    }

    Ok(Compiled { commands, handles })
}

/// `compile`, then one `apply_batch` of every command (C2): one undo step.
pub fn apply_ops(
    doc: &mut CampaignDocument,
    ops: &[Op],
    fresh: &mut dyn Iterator<Item = Ulid>,
) -> Result<OpReceipt, OpError> {
    let compiled = compile(doc, ops, fresh)?;
    if compiled.commands.is_empty() {
        return Ok(OpReceipt {
            receipt: CommandReceipt {
                revision: doc.revision(),
                changes: Vec::new(),
                diagnostics: doc.validate(),
            },
            handles: compiled.handles,
        });
    }
    let last = ops.len().saturating_sub(1);
    match doc.apply_batch(compiled.commands) {
        Ok(receipt) => Ok(OpReceipt {
            receipt,
            handles: compiled.handles,
        }),
        Err(error) => Err(OpError {
            op: last,
            code: OpCode::Edit,
            pointer: format!("/ops/{last}"),
            message: error.to_string(),
            hint: Some(
                "set the field the message names to a value of its type, or remove it".to_owned(),
            ),
            edit: Some(error),
        }),
    }
}

/// The operation that fixes a validation finding, for I6 and W4 (C9).
pub fn diagnostic_hint(code: crpg_data::DiagnosticCode) -> Option<&'static str> {
    hints::diagnostic_hint(code)
}
