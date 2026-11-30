//! T166a AP1: `approach_destination` without an encounter.
//!
//! The literal values are tasks/T166.md's
//! "T166a: crates/crpg-ai/tests/approach_unit.rs". The positive cases (and the
//! actor/target/ability gates of A-3) need an encounter fixture, which this
//! crate has none of (fact 7); they are proven against `decide` in T166b's
//! AR8. Every call here must stay read-only.

use crpg_ai::approach_destination;
use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_nav::{bake_box, NavMesh, NavRect};
use crpg_sim::{state_hash, EntityMeta, World};

/// A whole-metre rectangle in `x`/`z`.
fn rect(x0: i32, z0: i32, x1: i32, z1: i32) -> NavRect {
    NavRect {
        min_x: Fx16_16::from_int(x0),
        min_z: Fx16_16::from_int(z0),
        max_x: Fx16_16::from_int(x1),
        max_z: Fx16_16::from_int(z1),
    }
}

/// `M`: one cell, so every path on it is a straight two-point line.
fn mesh() -> NavMesh {
    bake_box(Fx16_16::ZERO, rect(-5, -5, 25, 25), &[]).expect("bakes")
}

/// Three plain entities spawned in order, so `e0 < e1 < e2`.
fn entities(world: &mut World) -> (EntityId, EntityId, EntityId) {
    (
        world.spawn(EntityMeta {}),
        world.spawn(EntityMeta {}),
        world.spawn(EntityMeta {}),
    )
}

#[test]
fn ap1_no_encounter_no_walk() {
    let mut world = World::new(7);
    let (e0, e1, e2) = entities(&mut world);
    let before = state_hash(&world);

    // A-3 gate 1: no encounter, whatever the ability, target or mesh.
    assert_eq!(
        approach_destination(&world, e0, Ulid::NIL, e1, Some(&mesh())),
        None
    );
    assert_eq!(approach_destination(&world, e0, Ulid::NIL, e1, None), None);

    // Control: another ability and the other pairs are `None` for the same
    // gate, not because of the actor, the target or the mesh.
    let any = Ulid::from_u128(103);
    assert_eq!(
        approach_destination(&world, e0, any, e2, Some(&mesh())),
        None
    );
    assert_eq!(approach_destination(&world, e2, any, e2, None), None);

    // A-4: every call above read only.
    assert_eq!(state_hash(&world), before);
}
