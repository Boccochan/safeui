// Cooking timer (promoted from apps2): the countdown really counts (`after` + `set`), stops at zero
// through a guarded `after`, and the step checklist shows how many steps are left.
const view = (running, finished) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
    text({ id: "title", content: "Pasta", variant: "heading" }),
    toggle({ id: "s1", label: "Boil water", bind: "a", onToggle: "flip-a" }),
    toggle({ id: "s2", label: "Cook 9 minutes", bind: "b", onToggle: "flip-b" }),
    toggle({ id: "s3", label: "Drain and serve", bind: "c", onToggle: "flip-c" }),
    text({ id: "left", content: [val({ count: ["a", "b", "c"], is: "empty" }), " steps left"], variant: "caption", color: color("text"), cols: 13 }),
    progress({ id: "bar", bind: "secs", max: 9, cols: 25 }),
    row({ id: "timer", gap: space(3), align: "center", children: [
      text({ id: "secs", content: [val({ key: "secs" }), "s"], variant: "heading", cols: 4 }),
      button({ id: "go", label: running ? "Pause" : "Start", onPress: "toggle", background: color("primary"), color: color("white"), when: { key: "secs", is: "atLeast", n: 1 } }),
      button({ id: "reset", label: "Reset", onPress: "reset" }),
    ] }),
    text({ id: "ring", content: "Time is up!", color: color("danger"), when: { key: "secs", is: "atMost", n: 0 } }),
  ] });
const flips = (to) => ({ "flip-a": to, "flip-b": to, "flip-c": to });
const timer = machine({
  id: "cooking-timer",
  initial: "idle",
  context: { a: "", b: "", c: "", secs: int({ value: 5, min: 0, max: 9 }) },
  states: {
    idle: { view: view(false, false), on: { toggle: "running", reset: { to: "idle", set: { secs: 5 } }, ...flips("idle") } },
    running: {
      view: view(true, false),
      on: { toggle: "idle", reset: { to: "idle", set: { secs: 5 } }, ...flips("running") },
      after: {
        ms: 1000,
        branches: [
          { if: { key: "secs", is: "atLeast", n: 1 }, to: "running", set: { secs: "-1" } },
          { to: "idle" },
        ],
      },
    },
  },
});
