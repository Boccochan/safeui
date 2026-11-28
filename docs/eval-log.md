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
