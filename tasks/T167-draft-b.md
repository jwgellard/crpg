# T167-draft-b — blind contract draft for M6 authoring data prerequisites (`crpg-data`)

Status: **draft, blind, not approved.** A Claude architect writes the final contract; the user approves it. Nothing here is approved.

## Task

Give `crpg-data` the data prerequisites ADR-0038 §D (`docs/adr/0038-authoring-ux.md:454–477`)
requires before the M6 editor tasks, in five small parts (T167a–T167e) in this
order: D1 authoring annotations in the generated schemas; D2 a placeable `prop`
kind (Q1 recommended, accepted `tasks/T101.md:3`); D3 an optional model asset
reference on creature, item and prop; D5 `QuestTransition` loses `condition`
with a migration; D6 typed per-placement overrides with a migration; D7 tags on
placements (creatures and items already carry them,
`crates/crpg-data/src/document.rs:121`, `:149`) while the IR trigger subject
half is T053's. Terrain (D4) stays T063's. Every part is `crpg-data` only; no
new dependency (`tools/lint/deps.py:48`); schema versions and migrations are
S-set (`docs/IMPLEMENTATION_PLAN.md:94`). Nothing here is approved: a Claude
architect writes the final contract and the user approves it.

## Parts

SKELETON — to fill.

## Readings

SKELETON — to fill.

## Interface

SKELETON — to fill.

## Behaviour

SKELETON — to fill.

## Errors

SKELETON — to fill.

## Tests

SKELETON — to fill.

## What must not change

SKELETON — to fill.

## Dependency edges

SKELETON — to fill.

## Out of scope

SKELETON — to fill.

## Open questions (each with a recommendation)

SKELETON — to fill.

## Agent log

- 2026-12-01 (UTC) · opencode-go/muse-spark-1.3-contributor + T167 draft b · Skeleton with every section heading so the draft can be filled one section per edit.
