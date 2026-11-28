// App 4: cooking timer. Steps with checkboxes, a countdown per step driven by `after`, overall progress.
const stepRow = (id, label, key) => toggle({ id, label, bind: key, onToggle: `flip-${key}` });
const view = (secs, running) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
    text({ id: "title", content: "Pasta", variant: "heading" }),
    progress({ id: "overall", bind: "done", max: 3, cols: 30 }),
    stepRow("s1", "Boil water", "a"),
    stepRow("s2", "Cook 9 minutes", "b"),
    stepRow("s3", "Drain and serve", "c"),
    text({ id: "left", content: [val({ count: ["a", "b", "c"], is: "empty" }), " steps left"], variant: "caption", color: color("text"), cols: 13 }),
    row({ id: "timer", gap: space(3), align: "center", children: [
      text({ id: "secs", content: [val({ key: "secs" }), "s"], variant: "heading", cols: 4 }),
      button({ id: "go", label: running ? "Pause" : "Start", onPress: "toggle", background: color("primary"), color: color("white") }),
    ] }),
    text({ id: "ring", content: "Time is up!", color: color("danger"), when: { key: "secs", is: "atMost", n: 0 } }),
  ] });
const timer = machine({
  id: "cooking-timer",
  initial: "idle",
  context: { a: "", b: "", c: "", done: int({ value: 0, min: 0, max: 3 }), secs: int({ value: 5, min: 0, max: 540 }) },
  states: {
    idle: { view: view(0, false), on: { toggle: "running", "flip-a": "idle", "flip-b": "idle", "flip-c": "idle" } },
    running: { view: view(0, true), on: { toggle: "idle", "flip-a": "running", "flip-b": "running", "flip-c": "running" }, after: { ms: 1000, to: "running" } },
  },
});
