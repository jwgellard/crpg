//! Hint tables (C9): the `diagnostic_hint` map (B-H2) and the shared helpers
//! that build operation hints, including the Levenshtein neighbour picker.

use crpg_data::DiagnosticCode;

use crate::intent::schema::NoFieldInfo;

/// Joins a list of words `a`, `a or b`, `a, b or c`.
pub(crate) fn join_words(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} or {second}"),
        _ => {
            let (last, rest) = words.split_last().expect("non-empty");
            let mut out = rest.join(", ");
            out.push_str(" or ");
            out.push_str(last);
            out
        }
    }
}

/// Levenshtein edit distance between two byte strings.
fn levenshtein(a: &str, b: &str) -> usize {
    let a = a.as_bytes();
    let b = b.as_bytes();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            current[j + 1] = (previous[j + 1] + 1)
                .min(current[j] + 1)
                .min(previous[j] + cost);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

/// The `unknown_field` hint: up to three member names of the object where the
/// walk stopped, nearest the failing token, ties lexical, each as the parent
/// pointer plus `/name`.
pub(crate) fn field_hint(op_name: &str, info: &NoFieldInfo) -> String {
    let mut ranked: Vec<(usize, String)> = info
        .members
        .iter()
        .map(|member| {
            (
                levenshtein(&info.failing, member),
                format!("{}/{}", info.stop_pointer, member),
            )
        })
        .collect();
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let names: Vec<String> = ranked.into_iter().take(3).map(|(_, name)| name).collect();
    format!("{op_name} with field {}", join_words(&names))
}

/// The operation that fixes a validation finding, for I6 and W4 (C9). An
/// exhaustive `match` (no wildcard) over `DiagnosticCode` as T053a leaves it:
/// `None` for the fifteen structural codes, `Some` for every other code.
pub(crate) fn diagnostic_hint(code: DiagnosticCode) -> Option<&'static str> {
    match code {
        DiagnosticCode::Io
        | DiagnosticCode::InvalidPackageId
        | DiagnosticCode::InvalidPath
        | DiagnosticCode::InvalidDigest
        | DiagnosticCode::Malformed
        | DiagnosticCode::UnsupportedSchema
        | DiagnosticCode::Layout
        | DiagnosticCode::EngineIncompatible
        | DiagnosticCode::DuplicateId
        | DiagnosticCode::PackageKindConflict
        | DiagnosticCode::CandidateConflict
        | DiagnosticCode::UnresolvedPackage
        | DiagnosticCode::InvalidLock
        | DiagnosticCode::AssetsLockMismatch
        | DiagnosticCode::ContentLimit => None,
        DiagnosticCode::DuplicateSlug => {
            Some("rename one of them to a short name no other object of its kind uses")
        }
        DiagnosticCode::DanglingReference => {
            Some("set the reference to an existing object, or create the object it names")
        }
        DiagnosticCode::WrongReferenceKind => {
            Some("set the reference to an object of the kind the problem names")
        }
        DiagnosticCode::ForeignReference => {
            Some("set the reference to a node of the same dialogue or graph")
        }
        DiagnosticCode::AggregateOwnerMismatch => {
            Some("set the aggregate's area to the area whose directory holds it")
        }
        DiagnosticCode::GraphPortMismatch => {
            Some("remove the edge, then add one with a port its node allows")
        }
        DiagnosticCode::DuplicateGraphPort => Some("remove one of the two edges"),
        DiagnosticCode::UnreachableNode => Some("connect a reachable node to it, or delete it"),
        DiagnosticCode::QuestNoCompletionPath => {
            Some("connect a state to a terminal state, or set terminal on one")
        }
        DiagnosticCode::MissingAsset => {
            Some("import the asset, or set the field to an imported asset")
        }
        DiagnosticCode::MissingLocaleKey => Some("text the field to give it words in this locale"),
        DiagnosticCode::ValueTypeMismatch => {
            Some("set the default to a value of the declared type")
        }
        DiagnosticCode::UnknownStat => Some("set the ability's stat to one its rules list"),
        DiagnosticCode::MissingStat => Some("set the missing stat on the creature"),
        DiagnosticCode::InvalidStatValue => Some("set the stat to a value the problem allows"),
        DiagnosticCode::InvalidCost => Some("set the cost to at most the pool's maximum"),
        DiagnosticCode::UnknownPool => Some("set the pool to one of its rules' pools"),
        DiagnosticCode::RealTimeFieldsWithoutRoundTicks => {
            Some("remove the real-time fields, or set round_ticks on the rules")
        }
        DiagnosticCode::UnknownKind => {
            Some("remove the entry, or set its kind to one the schema defines")
        }
        DiagnosticCode::ReservedKind => Some("remove the entry until its data family exists"),
        DiagnosticCode::DuplicateBinding => Some("remove the second binding"),
        DiagnosticCode::UnknownOutcome => Some("set the label to an outcome the rules produce"),
        DiagnosticCode::UnknownTag => Some("set the tag to one an ability or item carries"),
        DiagnosticCode::UnknownGroup => Some("set the group to one a stat uses"),
        DiagnosticCode::UnknownVariant => Some("set the label to a variant the stat declares"),
        DiagnosticCode::FormatMismatch => Some("set a format that suits the stat's kind"),
        DiagnosticCode::RangeWithoutMovement => {
            Some("remove the range, or set movement on the rules")
        }
        DiagnosticCode::UnknownOverrideField => {
            Some("remove the override, or set the field on the placement itself")
        }
        DiagnosticCode::OverrideTypeMismatch => {
            Some("set the override again with a value of the field's type")
        }
        DiagnosticCode::QuestMoveNotAllowed => {
            Some("connect the two quest states, or set the action to a state the quest can move to")
        }
        DiagnosticCode::InvalidActionCall => {
            Some("set the call's quest and state to object ids, as quest.set and quest.is declare")
        }
        DiagnosticCode::SeatNotCreature => Some("set the slot's placement to a placed creature"),
        DiagnosticCode::MissingSeatPlan => {
            Some("set players on the campaign to the slots and the creatures each controls")
        }
        DiagnosticCode::ImplicitSeatPlan => {
            Some("set players on the campaign to choose what each player controls")
        }
        DiagnosticCode::UnsupportedTrigger => {
            Some("set the page's trigger to a death or a quest-state change")
        }
        DiagnosticCode::MissingSubject => {
            Some("set the page's subject: the creature or quest it is about")
        }
        DiagnosticCode::UnsupportedNode => {
            Some("remove the step, or replace it with an action, check or wait")
        }
        DiagnosticCode::UnknownAction => {
            Some("set the call to an action the engine or a declared package provides")
        }
        DiagnosticCode::MixedAreaEncounter => {
            Some("move every participant into one area, or remove the others")
        }
        DiagnosticCode::SeveralStartEncounters => Some(
            "set an engage trigger on every entry-area encounter but the one that opens the game",
        ),
        DiagnosticCode::NotExecuted => {
            Some("remove the value, or keep it for a later engine version")
        }
        DiagnosticCode::DuplicateNamespace => {
            Some("set the namespace of one of the two documents to another name")
        }
        DiagnosticCode::DuplicateRelation => {
            Some("remove one of the two relations to the same faction")
        }
        DiagnosticCode::UnsupportedVariableScope => Some(
            "set the variable's scope to campaign or area, or remove the argument that names it",
        ),
        DiagnosticCode::MisplacedEffect => {
            Some("set the effect's lifetime to suit where it is used, or name another effect")
        }
        DiagnosticCode::UnknownDamageRoute => {
            Some("set the entry's route to a damage route the ruleset declares, or remove it so damage lands on health")
        }
    }
}
