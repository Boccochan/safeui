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
