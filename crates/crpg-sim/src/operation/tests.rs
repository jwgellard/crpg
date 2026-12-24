//! Crate-private unit tests of the combat built-ins (T182d C11).
//!
//! They read `builtin_table` and `Entry::Combat`, which are not public.

use super::builtins::{builtin_table, CombatVerb};
use super::*;

use crate::combat::CombatAction;
use crate::world::{EntityMeta, World};

/// The verb the built-in table registers for `operation`'s id.
fn verb_of(operation: &Operation) -> CombatVerb {
    let (_, entry) = builtin_table()
        .into_iter()
        .find(|(signature, _)| signature.action_id == operation.id)
        .expect("the table holds the operation's id");
    match entry {
        Entry::Combat(verb) => verb,
        Entry::Handler(_) => panic!("a combat id is not a handler"),
    }
}

/// C11 `verb_action_inverts_the_adapter` (C-2).
#[test]
fn verb_action_inverts_the_adapter() {
    let mut world = World::new(0);
    let a = world.spawn(EntityMeta {});
    let b = world.spawn(EntityMeta {});
    let actions = [
        CombatAction::UseAbility {
            actor: a,
            ability: crpg_core::Ulid::from_u128(5),
            target: b,
        },
        CombatAction::EndTurn { actor: a },
        CombatAction::Stop { actor: a },
    ];
    let verbs = [
        CombatVerb::UseAbility,
        CombatVerb::EndTurn,
        CombatVerb::Stop,
    ];
    for (action, expected) in actions.into_iter().zip(verbs) {
        let operation = action.to_operation();
        let verb = verb_of(&operation);
        assert_eq!(verb, expected);
        assert_eq!(verb.action(&operation), action);
    }
}

/// The table is ascending by id and holds exactly the four built-ins (T182e added `rest.take`).
#[test]
fn the_table_is_ascending_and_complete() {
    let ids: Vec<String> = builtin_table()
        .into_iter()
        .map(|(signature, _)| signature.action_id)
        .collect();
    assert_eq!(
        ids,
        [COMBAT_END_TURN, COMBAT_STOP, COMBAT_USE_ABILITY, REST_TAKE]
    );
}
