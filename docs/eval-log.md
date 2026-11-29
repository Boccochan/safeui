# AI dogfooding log

## 2026-11-28 round 1 (3 screens written by fresh sub-agents, library API + CLI only)
Tasks: login screen with error toast; list with confirm modal; profile form with success toast.
Result: all three reached exit 0 in 1-2 checker runs. Independent re-check and browser oracle agreed (51 rectangles).

What the run exposed (all fixed afterwards):
- Dead buttons passed: `reset` sent an event no state handled -> new SUI0107 (buttons under a `mayCover` layer are exempt).
- `...rows` of a top-level const array was SUI0105 -> array spread of known consts is evaluated.
- No way to express an auto-dismissing toast without timers -> declared `after: { ms, to }` on states.
- `safeui components` omitted `layer`/`mayCover`/`place` -> spec rewritten and tested against view.ts.

Still open (not fixed):
- No input/field component, no row (horizontal) stack, no list/scroll; forms cannot capture anything.
- Palette has no success/warning colour (rules decision for the human).
- Layer width/height are raw pixel numbers.
- Only one fixed-instruction run per task: this is anecdotal, not a measured success rate.

## 2026-11-28 round 2: what rendering the real screens exposed (fixed)
Gallery of round-1 screens showed: invisible modal/toast boxes, toast overlapping body text unnoticed, no colours.
- Layers got padding/gap/background/border/scrim and auto-size (SUI0108 when an explicit size is too small).
- Occlusion now covers text, buttons and inputs; `mayCover: "all"` and `scrim: true` mark intentional cover.
- Added `row` and `input`; palette gained success/warning/text/white and rules.yaml `colors` (hex) drive rendering.
- The oracle caught a real renderer bug (invalid `font` shorthand made text fall back to a different font).
- examples/screens/{login,confirm,profile}.ts are clean, and all 88 predicted rectangles match Edge.
Not re-run with fresh agents yet (costs money); the new vocabulary is untested by an AI author.
Known visual limits: no vertical centring/alignment inside rows, no column alignment between rows, no text wrapping.

## 2026-11-28 round 3: fresh agents, new vocabulary
Same three tasks, written by new sub-agents using row/input/layer styling/scrim/after.
Result: all three exit 0 on the FIRST check run (3 runs total, 0 diagnostics); independent re-check and the browser oracle (70 rectangles) agree, and the rendered screens look designed (coloured buttons, inputs, scrim + bordered dialog, toasts that do not cover the form).
Observations from the agents:
- A clean pass does not tell an author that overlays stay clear of content; two agents said they could not verify it. (The checker does test it; the message is not surfaced when nothing fails.)
- Inputs have no `value`; typing is only an event (statechart cannot hold the text).
- No text size/weight, no borders/radius on rows.
- The scrim makes covered buttons inert, so SUI0107 deliberately does not fire for them (one agent expected it to).
Added after the round: stack/row `align`, text `cols` (SUI0109), stack/row `padding`.
Caveat: only 3 tasks x 1 run, all written by the same model family as the library's author; this is evidence of usability, not a success rate.

## 2026-11-28 round 4: input values
Fixed the biggest gap from round 3: inputs can hold values. Machines declare `context` (string data); an input's `bind` names a key; `applyInput` is the pure update; renderToHtml takes the context. SUI0110 flags unknown keys. Input boxes are fixed-size, so layout (and the browser oracle, 88 rectangles) is unaffected.
Not covered: derived/computed values, non-string data, validation messages depending on the value, and text that changes width with the value.

## 2026-11-28 live eval run 2: after helper-function support (issue #19)
Same 10 tasks, same cap, run on a scratch merge of the eval runner (#18) and this change, with the runner prompt changed from "literals or top-level consts" to "literals, top-level consts or pure helper functions".
Result: **10/10 passed**, total cost **$1.55** (run 1: $1.56).

| | run 1 (no helpers) | run 2 (helpers) |
|---|---|---|
| first-draft SUI0105 | 7 / 10 | 1 / 10 |
| tasks clean on the first `check` | 1 / 10 | 5 / 10 |
| check runs total | 21 | 18 |

Remaining diagnostics were real design feedback (SUI0107 dead button x4, SUI0100 x1, SUI0103 duplicate id x1) except one SUI0105 in `settings-rows`, which took 4 runs and $0.28, the most expensive task.
Caveats: still one run per task; the prompt wording changed between runs, so the comparison is "with the prompt that allows helpers and an evaluator that supports them" against "neither"; the two effects are not separated.

## 2026-11-28 live eval run 1 (cargo xtask evals, issue #8)
10 tasks x 1 run, fresh headless agents, library API + CLI only, $1 cap each.
Result: **10/10 passed** (independent re-check exit 0), total cost **$1.56** (about $0.16 per screen, 4-8 turns, 23-59 s).
Check runs per task: 1 (once), 2 (eight times), 3 (once). Diagnostics met: SUI0105 x7, SUI0107 x2, SUI0100 x1.
The dominant first-draft failure is SUI0105 (7 of 10): agents naturally wrote helper functions (`form(...)`, `resultRow(n)`, `screen(...)`) to build views, which the static evaluator cannot follow, then rewrote everything as duplicated literals. Cause and fix idea: support pure helper functions / string concatenation / `.map` in the evaluator (tracked in the follow-up issue).
Caveats: one run per task, same model family as the library author, tasks use only vocabulary already on main.

## 2026-11-28 contrast check (issue #4)
New SUI0111/SUI0112. Run against the round-3 AI-written screens it flags a real, previously invisible problem: `primary` (#1a73e8) text on the `surface` card (#f1f3f4) is 4.05:1, below the 4.5:1 minimum, and an amber "Saving..." note is 4.17:1. Every agent had picked those pairings and the screens looked fine to the eye in the gallery.

## 2026-11-28 probe screens (issue #11): 13 screens built to find gaps, not to ship
The maintainer's own screens come later; this round used synthetic "probe" screens in `examples/probe/` (the catalogue of 29 ideas is in issue #11; 13 were written). Method: write the screen the natural way, `safeui check`, `safeui layout`, render with `tools/oracle/gallery.mjs`, compare with the browser oracle (199 rectangles, 4 mismatches, all the Japanese wrap case below).
`cargo xtask oracle` does not scan `examples/probe`; the probes are kept as evidence and are NOT part of `cargo verify`.

Check results: 6 of 13 screens failed `check` (SUI0111 x6, SUI0100 x4, SUI0115 x1); 7 passed. The passes were the interesting part:

| probe | check | what was really wrong | issue |
|---|---|---|---|
| toasts (2 toasts, same place) | exit 0 | toast-b fully hides toast-a (same rectangle) | #24 |
| table (4 columns + button) | exit 0 | row is 376px wide in a 360px viewport, button clipped | #25 |
| dropdown-anchor | SUI0100 x4 | correct diagnostics, but no way to place under the button | #27 |
| japanese (wrap) | SUI0115 | no way to show a long Japanese paragraph | #26 |
| shell / dashboard / table | exit 0 | cannot right-align, columns are not equal width, numbers cannot be right-aligned | #28 |
| settings-controls / progress / cart / password | exit 0 or SUI0111 | no toggle/progress, string-only context (a wrong total passes), `when` cannot compare values | #29 |
| contrast | SUI0111 x3 | working as intended (white on surface 1.11:1, warning on surface 4.17:1) | none |
| nested-modal, async-states | exit 0 | no problem found (two scrims stack; 4 async states are reachable) | none |

Take-aways: the diagnostics that exist are accurate; the weak spot is silent passes (layer-vs-layer, base overflow) and vocabulary gaps (anchoring, alignment, values). All written by one model family, one run each: this finds gaps, it does not measure a success rate.

## 2026-11-28 probe follow-up (issue #29): the cart probe is now expressible
Probe 20 (`examples/probe/cart.ts`) could not link the total to the quantity and a wrong total passed. With ADR 0005 option A (bounded `int` context, `set` transitions, `val` text, numeric `when`) the same screen is `examples/screens/cart.ts`: the checker renders `Total: $...` for every quantity 0..9 (10 variants of text, 2 `when` variants), fails SUI0109 if the fixed box is too narrow for the widest value (e.g. raising max to 99), and the browser oracle matches all rectangles. Remaining limits: one int per `val` (no sums of several keys), no decimals/currency, at most 256 value combinations per text.

## 2026-11-28 realistic apps (issue #45): 12 genres, written naturally, then checked
Method: for each genre the AI wrote one multi-state screen in `examples/apps/` with the whole current vocabulary (fill/justify, anchor, toggle, select, progress, int context, val, numeric when), ran `safeui check`, `safeui layout`, the browser oracle (585 rectangles, 3 mismatches, all in the calendar) and looked at the gallery. `examples/apps` is not part of `cargo verify`.
Result: 8 of 12 pass `check` as written after fixing my own syntax slips (missing `}`), 4 hit real library limits first. All 12 render; the oracle agrees everywhere except the calendar overflow.

| app | result | what was really missing | issue |
|---|---|---|---|
| auth (login, 2FA, attempts, lock) | pass | nothing: `shorterThan`, int `set`, `val`, `atLeast` worked together | none |
| profile-settings (toggles, select, modal, toast) | pass | nothing | none |
| thermostat (int +/-, select, toggle) | pass | nothing | none |
| fitness (progress bound to int, `val` text) | pass | bars are horizontal only (the mini chart is three progress rows) | none yet |
| player (progress, volume int, track list) | pass after rewrite | `===`, `&&`, `!`, `undefined` gave SUI0105 | #46 |
| checkout (qty +/- with val, modal, toast) | pass, total missing | no grand total over two ints | #47 |
| todo (toggles, filter select, add) | pass, wrong count passes | "N left" is a literal; the filter does nothing | #47, #53 |
| transfer (amount, confirm modal, toast) | pass with a substitute | cannot compare input text with the balance | #49 |
| admin-table (anchored row menu, pager) | pass after adding 3 events | one event per row, one state per menu | #48 |
| chat (bubbles, composer) | pass, layout ok | composer cannot be pinned to the bottom | #51 |
| tictactoe (3x3 board) | SUI0105 / SUI0116 | spreads, 9 `when` conditions, no string `set`, no win logic | #46, #49, #50 |
| booking (7-column calendar) | SUI0118 + SUI0107 x59 | buttons are >= 40px wide so 7 columns overflow 360px; one event per day | #52, #48 |

Take-aways: the dynamic-state core (modals, toasts, anchored menus, int context, conditional views) held up on realistic screens; what blocks authors is the static evaluator rejecting ordinary JS (#46), derived values (#47), parameterised events (#48) and string-valued state (#49). Layout vocabulary gaps (#51, #52) are smaller. One run per genre by the library's own author: this finds gaps, it is not a success rate.

## 2026-11-28 realistic apps, round 2 (issue #64): 12 new genres
Same method as round 1, now with the vocabulary added by #46-#53 (fill/fillHeight, arg events, choice/int, `val` sums and counts, `when` logic, numeric input, compact buttons). 12 screens in `examples/apps2/`; oracle 956 rectangles, 0 mismatches; `cargo verify` unaffected (apps2 is outside it).
Result: 6 of 12 passed `check` as first written once my own syntax slips (missing `}`) and miscounted `cols` were fixed; 5 hit real limits; 1 (kanban) passes only as needs_review (6 `when` atoms, sampled). The new vocabulary composed well: fillHeight pinned the recorder button, `choice`+`$arg` drove the quiz/inbox/gallery, `val` sums priced the tickets, `all/any` guarded Buy/Send.

| app | result | what was missing | issue |
|---|---|---|---|
| dashboard | SUI0111 | danger text on the surface card is 4.29:1 | #70 |
| insurance wizard | SUI0124 | 121 x 6 combinations for two independent `val`s | #65 |
| inbox | pass, static | no per-id content lookup, read state is a literal | #69 |
| cooking timer | pass, wrong | `after` cannot `set`, the countdown never moves | #67 |
| delivery tracking | SUI0107 x2 | state implies `stage`, but all `stage` variants are checked | #66 |
| quiz | pass, wrong | no guarded transition: score never changes | #68 |
| gallery | pass | no image/icon, tiles are coloured buttons | #71 |
| kanban | needs_review | every card is placed in every column behind `when` (sampled) | #69 |
| weather | pass | no unit conversion (needs fractions / branch on choice) | #69 |
| flashcards | pass | none (my `space(5)` was off-scale: caught by SUI0002) | none |
| tickets | pass | none | none |
| voice memo | pass, wrong | elapsed seconds cannot tick (same as #67) | #67 |

Take-aways: a screen that checks clean is not always right. Four of the passing screens are wrong in a way the checker cannot see (timer, quiz, score, read state), because transitions cannot count, branch or read data. These are semantic gaps (guards, `after`+`set`, lookups), not layout gaps: layout and occlusion held up on every screen. One run per genre by the library's author; this finds gaps, it is not a success rate.

## 2026-11-28 palette: danger text on surface (issue #70)
`danger` #d93025 failed WCAG on the `surface` card (4.29:1) in the dashboard probe. The maintainer chose option A: `danger` is now #c5221f in `safeui.rules.yaml`, `examples/rules.yaml` and the default theme (5.21:1 on surface, 5.80:1 on white; white button labels on it rise from 4.77 to 5.80). No palette names were added. After the change no screen in examples/screens, examples/apps or examples/apps2 reports SUI0111.

## 2026-11-28 apps2 rewritten with the new vocabulary (issues #65-#71)
The four screens that passed `check` while being wrong are now correct and live in `examples/screens/` (so `cargo verify`'s traceability, the browser oracle and the review job cover them): `cooking-timer` (countdown via `after`+`set`, stops at 0 by a guarded `after`), `quiz` (the answer button's arg decides state and score in one guarded transition), `inbox` (opening marks read and counts unread down, detail text from a `val` map table, read styling by `when`), `voice-memo` (ticking seconds, auto-stop at 59 s, controls pinned to the bottom). `weather` (unit conversion with `div`), `insurance-wizard` (independent text parts, `with` per step), `dashboard`, `flashcards` and `tickets` were promoted too: 9 screens, oracle 1836 rectangles total, 0 mismatches.
Findings while rewriting (both fixed here): (1) a guard sees the context before the transition's `set`, so a quiz cannot test the answer it just stored; guards may now test the button arg through the reserved key `$arg` (SUI-SPEC-M-GUARD-ARG). (2) The state invariants caught a real bug in my own first draft of the wizard: `review -> done -> age` did not reset `step` (SUI0127). Still not promoted: kanban (7 `when` atoms only checked by sampling) and gallery tiles are coloured buttons (images exist now, an example with real images is `examples/screens/photos.ts`).

## 2026-11-29 live eval tasks for the new vocabulary (issue #8, not run yet)
`evals/live/` now has 20 tasks: the 10 original ones plus 10 that need the vocabulary added since (countdown-timer, quiz-score, cart-total, tab-switcher, calendar-picker, thermostat-int, chat-pinned, inbox-read, photo-grid, password-validation). The runner prompt lists the new globals (toggle, select, progress, image, icon, int, choice, val, radius). Nothing was run: `cargo xtask evals --yes` costs real money (about $0.16 per task last time, so roughly $3-4 for 20 tasks x 1 run with the $1 per-task cap).
Also: the guide (docs/guide.md) and README now describe the whole vocabulary; guard conditions narrow the source range in the SUI0127 invariant check (a guard `secs >= 2` makes `secs - 1` provably stay in `[1, 9]`); a test keeps safeui.rules.yaml and examples/rules.yaml identical.

## 2026-11-29 renderers and TypeScript annotations
The live eval agents write ordinary TypeScript (`(n: number) =>`). `safeui check` accepts that, but the gallery, oracle and review scripts ran the file as plain JavaScript and died with `SyntaxError: Unexpected token ':'`, so no screenshot was produced for typed screens. They now strip type annotations first (`node:module` `stripTypeScriptTypes`, Node >= 22.13).
## 2026-11-29 live eval run 3 (issue #8): 20 tasks x 1 run, new vocabulary
Same runner (`cargo xtask evals --yes`, fresh headless agents, library API + CLI only, $1 cap per task). 10 original tasks plus 10 written for the vocabulary added since (timers, guards, ints, choice, fill/fillHeight, images, ...).
Result: **20/20 passed** (independent re-check exit 0), total cost **$3.68** (about $0.18 per screen, 4-9 turns, 15-57 s). Check runs: 1 for 11 tasks, 2 for 7, 3 for 2 (31 runs total, 1.55 per task; run 2 of the earlier set was 1.8). Diagnostics the agents met: SUI0123 x3 tasks, SUI0111 x2, SUI0107 x2, SUI0118 x2, SUI0116 x2, SUI0127, SUI0124, SUI0105, SUI0101 x1 each.

| diagnostic | tasks | what the agents said |
|---|---|---|
| SUI0123 on a string `set` | chat-pinned, profile-form, thermostat-int | the runtime `applyEvent` allows `set` on string keys, the checker does not: clearing an input after send / Reset / a power toggle cannot be expressed (#82) |
| SUI0111 primary on surface | countdown-timer, thermostat-int | primary text on the surface card is 4.05:1 (#86, palette decision) |
| SUI0116 / state explosion | settings-rows, inbox-read | button labels cannot follow a value, so On/Off rows need 8 `when`s or 8 states (#83) |
| SUI0127 message | countdown-timer | "secs can become 0..9" did not tell the agent that a guard fixes it (#84) |
| SUI0105 computed key | settings-rows | `{ [key]: v }` is not evaluated (#85) |
| gallery/oracle SyntaxError | all (except 1) | agents write TypeScript type annotations; the renderers ran raw source (fixed: SUI-SPEC-ORACLE-TS) |

Caveats: one run per task, so this is a lower-variance estimate of usability, not a rate with a confidence interval; the agents are the same model family as the library author; the tasks say what to build but not how. All 20 screens rendered (gallery in `.eval-runs/`, not committed). The previous set (10 tasks) was 10/10 at $1.55.
Honest read: the library is easy to write for on the first or second try once the vocabulary is listed; what slows agents is semantic gaps (strings cannot be set, labels are static), not layout. Issue #8's "several runs per task" criterion is left to `--runs N`.

## 2026-11-29 palette: primary text on surface (issue #86)
`primary` #1a73e8 failed WCAG on the `surface` card (4.05:1) and two live-eval agents hit it first. The maintainer chose option A: `primary` is now #1967d2 (4.82:1 on surface, 5.37:1 on white; white button labels on it rise from 4.51 to 5.37). Changed in `safeui.rules.yaml`, `examples/rules.yaml` and the default theme; the SUI0111 help now lists `primary` among the passing colours on a surface. The amber `warning` text on surface (#b06000, 4.17:1) is still below 4.5:1 and not yet in use in a passing pair; that is a separate palette question.

## 2026-11-29 palette: warning text on surface
`warning` #b06000 was 4.17:1 on the `surface` card (below 4.5:1), the same trap as `primary` and `danger` before. Changed to #a35a00 (4.69:1 on surface, 5.22:1 on white; white button labels on a warning background rise from 4.65 to 5.22) in `safeui.rules.yaml`, `examples/rules.yaml` and the default theme. With this every palette colour passes as text on both `white` and `surface` (primary 4.82, danger 5.21, success 4.51, warning 4.69, text 14.46).

## 2026-11-29 live eval run 4: the same 20 tasks after the fixes from run 3
Same runner and tasks as run 3, on main after #82-#86 (string `set`, button labels with `val`, SUI0127 help, computed keys, primary/danger/warning contrast).
Result: **20/20 passed**, total cost **$3.63** (run 3: $3.68), 30 check runs (1.50 per task; run 3: 31, 1.55). 13 tasks passed on the first check (run 3: 11).

What changed where it mattered: chat-pinned, profile-form, settings-rows, thermostat-int each needed 2-3 checks and met SUI0123/SUI0116/SUI0111 in run 3; in run 4 all four passed on the first check with no diagnostics (the agents used `set: { draft: "" }`, `val` map button labels and the new palette). countdown-timer still met SUI0127 once but said the help "was concrete and fixable as is" (that was the #84 change).
New friction (issues #95-#98): calendar-picker took 5 checks and $0.28 (highlighting one of 21 days needs 21 `when` atoms, over the 16 limit: 22 hand-written states in the end, #95; `$arg` guards do not narrow invariants, #96; `String(n)` is SUI0105, #98); wizard-steps hit SUI0124 on `val` of a string key and the help did not say "use choice" (#97).
Caveats unchanged: one run per task, same model family as the library author, the difference between 31 and 30 check runs is noise; the evidence is the per-task story above, not the totals.

## 2026-11-29 live eval run 5: after M1-M8 (staging, resources, routes, scenarios, ...)
Same runner (`cargo xtask evals --yes`, fresh headless agents, $1 cap per task), 20 earlier tasks plus three new ones for the new vocabulary (todo-resource-list: resource + list + scenarios; booking-validation: derived validation; shop-routes: routes, titles, redirect). The `components` spec was first extended with a `features` section describing the new vocabulary.
Result: **23/23 passed**, total cost **$4.77** (an earlier 3-task trial of the new tasks: $0.75). 14 of the 20 old tasks passed with the first check; none regressed after the move from the static evaluator to staging. New tasks: booking-validation 1 check, shop-routes 1 (2 in the trial: SUI0118, SUI0124), todo-resource-list 3 (SUI0130, SUI0136, SUI0140: the agents wrote a script error, forgot a sign-in button, and wrote a scenario that did not hold, then fixed each from the message). countdown-timer met SUI0140 (its own scenario).
Caveats unchanged: one run per task, same model family as the library author. Takeaway: the new vocabulary is writable in 1-3 checks from the `components` text alone; the most useful diagnostics were SUI0136 and SUI0140 because they name the missing button or the failing step.

## 2026-11-29 live eval run 6: a whole app from one description (shop-app)
One fresh headless agent, one task (`evals/live/shop-app.md`, about 200 words): a complete shop as ONE machine with URLs, a network-loaded list in a scroll area, cart arithmetic, a checkout form with a cross-field rule, an island, a guarded admin area, a redirect, a not-found page, titles, an offline banner, three scenarios and two screen sizes. Budget cap $4; it used **$0.40** (first attempt $0.42), 11 turns, 87 s.
Result: **passed**, 4 check runs (1st: SUI0136 missing retry/sign-in buttons and SUI0153 island without a contract test; then SUI0140 a scenario that did not hold; SUI0105 a schema mismatch once; last run 0 findings). The delivered file is 221 lines with routes + redirect + guard + notFound, resource with failure kinds, list in a scroll viewport, fn reducer, input/select/toggle, environment, island, overflow policy, scenarios and titles, and the checker reports 0 diagnostics at the repository rules. The gallery rendered 162 state variants.
Tool bug found by the run: the gallery wrote one PNG per variant named after the full variant label; with many `when` atoms the path exceeded the Windows 260 character limit and the run crashed after the agent had finished. Gallery and review now use a readable prefix plus a hash.
Caveats unchanged: one run, same model family as the library author, a task description that names the pages and rules but not the syntax; the agent did not use `derived`, response schemas or `nest` because the description did not require them (the showcase covers those). Takeaway: an application-sized description is writable in a handful of checks, and SUI0136/SUI0140 were again the useful diagnostics.
