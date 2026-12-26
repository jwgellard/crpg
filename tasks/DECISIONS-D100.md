# Decision D100: the T203 contract and `crpgc new`

Date: 2026-12-26. The user took the recommended option on all five questions.

1. **Attack odds (T203 Decision 1, A).** The server answers a preview for any target the seat can currently see. An author who wants enemy numbers secret turns the preview off in the ruleset.
2. **Refusals (T203 Decision 2, A).** A game rule's refusal carries the rule's short name; a combat refusal says only "not allowed now". Authors name a rule after what the player did or can see, never after hidden state.
3. **Replicated variables (T203 Decision 3, A).** Every seat is granted every replicated declaration until a later row adds per-seat limits. This changes ADR-0039 A1.10's wording; the ADR has a dated note.
4. **Ability lists (T203 Decision 4, A).** A seat receives the ability list of its own creatures only. Names and sides of visible creatures, and the ruleset's ability names, are sent as T203 says.
5. **`crpgc new` (T172 question 5, a).** It offers every document family that has a create recipe, plus `new campaign` from K1. Row T217.

With items 1 to 4 answered, `tasks/T203.md` is approved. Every part is S-set, so the finished code comes to the user before it merges.

## Agent log
- 2026-12-26 (UTC) · claude-code/opus-5.6 (manager) + D100 · Recorded the user's five answers of session 151, so T203a can be built and T217 has its scope.
