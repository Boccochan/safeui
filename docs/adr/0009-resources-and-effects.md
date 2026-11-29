# ADR 0009: resources and effects as data (M3)

- Status: **accepted for slice 1** (no new dependency, no new language); later slices are listed and will be
  amended here. Builds on ADR 0006 section 3.4 / 3.10, ADR 0008.

## User and job
An AI agent builds "list, create, delete" screens that talk to an API. What must be true in CI: the screen
is right when the API is slow, fails, times out, answers empty, answers the maximum, answers out of order,
or the session expired; and that is shown without a server, a browser, or a clock.

## Options (user view)
1. **Let authors call `fetch` and write loading flags by hand** (what everyone does). Nothing to check: the
   states a screen can be in are whatever the author remembered.
2. **A resource is a declared choice whose values the environment owns** (chosen). The author declares the
   resource; its states are a closed set; the checker varies it like any choice, so every state of every
   screen that shows it is laid out and checked, and a missing rendering is an error. Requests, contracts
   and scenarios attach to the same declaration in later slices.
3. **Model the whole network protocol first, then screens.** Most complete, but delivers nothing checkable
   for months; and the screen-level guarantee is the part users need first.

Option 2 first; option 3 is reached by adding to the declaration, not by replacing it.

## Decision
- `resources: { todos: resource({ ... }) }` in a `machine`. Each resource is a context key whose values are
  the closed set `idle | loading | empty | ok | error | timeout` (the UI projection of the closed sum
  `ok(T) | error(E) | timeout | cancelled`; `ok` splits into `empty`/`ok` because the empty list is a screen).
- The environment owns the value: a `set` on a resource key is an error (SUI0123), like a derived key.
- **Every state that shows a resource must render every state of it.** A state whose view has a `when` on
  the resource key must have, for each of `loading`, `empty`, `ok`, `error`, `timeout`, at least one node
  shown under `key equals <that value>`; otherwise SUI0134 names the missing one. (`idle` may be blank.)
  Because the key is an ordinary choice for the checker, overflow, occlusion, contrast and variants are
  checked in each of those renderings for free.
- Later slices (each its own spec and PR): request template + response schema (contract); typed result
  events and the protocol checks (every response variant handled, bounded retries/timeouts, no command leaks
  across a screen change); scenarios and the virtual clock; providers (scenario, record/replay, MSW adapter);
  ordering exploration; contract tests; environment parameters (permissions, flags, device) in the matrix.

## Consequences
- The 4-state rendering rule becomes a checked fact the first day; authors cannot forget the error screen.
- The values are data in the IR, so the compiled client (M5) and the MSW adapter can use the same declaration.
- Risk: the six states are a fixed vocabulary; domain-specific failure kinds (401 vs 422) will extend the
  closed set per resource in the contract slice rather than by free strings.
