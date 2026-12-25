//! The campaign: campaign-scope state and every area's history (ADR-0039 A2, T184).

use std::collections::BTreeMap;

use crpg_data::DataValue;

/// Campaign-scope authoritative state (ADR-0039 A2.1, A2.3): today the
/// campaign variables (A2.2). Never a field of an area `World`. A new field
/// joins `is_empty`, `store_differs`, a `Store` variant and the wire shape
/// in one change (A2.6).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CampaignState {
    /// Campaign variables by symbolic name, ascending.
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
}
