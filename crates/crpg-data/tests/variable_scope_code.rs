#![forbid(unsafe_code)]
//! T194a: the `unsupported_variable_scope` diagnostic code's wire shape.

use crpg_data::DiagnosticCode;
use serde_json::json;

/// V-1.
#[test]
fn unsupported_variable_scope_wire_spelling_and_place() {
    assert_eq!(
        DiagnosticCode::UnsupportedVariableScope.as_str(),
        "unsupported_variable_scope"
    );
    assert_eq!(
        DiagnosticCode::UnsupportedVariableScope.to_string(),
        "unsupported_variable_scope"
    );
    assert_eq!(
        serde_json::to_value(DiagnosticCode::UnsupportedVariableScope).unwrap(),
        json!("unsupported_variable_scope")
    );
    assert_eq!(
        serde_json::from_value::<DiagnosticCode>(json!("unsupported_variable_scope")).unwrap(),
        DiagnosticCode::UnsupportedVariableScope
    );
    assert!(DiagnosticCode::DuplicateRelation < DiagnosticCode::UnsupportedVariableScope);
}
