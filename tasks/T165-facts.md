# T165 — fact sheet for F-rt-ai (an enemy that fights in real time)

## Requirements

- `CRPG_ENGINE_SPEC.md` §2.4/§6.1 states tick rate 10–20 Hz and turn-based plus real-time-with-pause combat (`docs/CRPG_ENGINE_SPEC.md:262`).
- Spec §3 says real-time-with-pause and turn-based are both a `Timeline`, advancing every tick in real time and on `EndTurn` in turn-based (`docs/CRPG_ENGINE_SPEC.md:320`).
- Spec §4.3 says a real-time system uses per-ability cooldown pools refreshing on tick (`docs/CRPG_ENGINE_SPEC.md:386`).
- Spec §6.1 Stage 1 is "move to nearest hostile, use the first affordable ability" (`docs/CRPG_ENGINE_SPEC.md:698`).
- Spec §6.2 (1) says AI may only use the same action-legality API as a player (`docs/CRPG_ENGINE_SPEC.md:723`).
- Spec §6.2 (2) says AI is server-side, budgeted, time-sliced (`docs/CRPG_ENGINE_SPEC.md:724`).
- ADR-0029 T1 says mode is per encounter, no per-world/area/campaign mode, and outside an encounter every entity is in real time (`docs/adr/0029-kernel-range-and-time-model.md:181`).
- ADR-0029 T2 says an encounter whose ruleset declares no `round_ticks` is TB-only and an RT request is rejected `ModeUnsupported` (`docs/adr/0029-kernel-range-and-time-model.md:186`).
- ADR-0029 T8 says in RT `UseAbility` from any live combatant replaces its order and never executes at once; `EndTurn` is rejected `WrongMode`; `legal_actions` in RT lists options for any live combatant (`docs/adr/0029-kernel-range-and-time-model.md:229`).
- ADR-0029 T15 says AI runs in the host between ticks and submits ordinary commands through `legal_actions`: in TB when an AI-controlled combatant becomes head, in RT when one is due with no order (`docs/adr/0029-kernel-range-and-time-model.md:266`).
- ADR-0029 Amendment S4 says the host AI is still handed its sides by the caller (`Host::drive_ai`); deriving them from S1 is the follow-up (`docs/adr/0029-kernel-range-and-time-model.md:600`).
- ADR-0033 (context) notes `crpg-ai` was an empty crate at the time and neither host nor wire had a driver (`docs/adr/0033-godot-bridge.md:40`).
- ADR-0036 W7 says AI moves through the same operations, submitted by the host (ADR-0029 T15) (`docs/adr/0036-movement-and-navigation.md:272`).

## Simulation

## AI

## Server host

## Godot client

## Campaign data

## Open follow-ups

## Agent log