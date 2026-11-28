// A countdown: the timeout updates an int, so the value actually moves (SUI-SPEC-M-AFTER-SET).
const view = (running) =>
  stack({ id: "root", padding: space(4), gap: space(3), align: "center", children: [
    text({ id: "title", content: "Timer", variant: "heading" }),
    text({ id: "left", content: [val({ key: "secs" }), "s left"], variant: "heading", cols: 8 }),
    progress({ id: "bar", bind: "secs", max: 10, cols: 25 }),
    text({ id: "ring", content: "Time is up!", color: color("danger"), when: { key: "secs", is: "atMost", n: 0 } }),
    button({ id: "go", label: running ? "Pause" : "Start", onPress: "toggle", background: color("primary"), color: color("white") }),
    button({ id: "reset", label: "Reset", onPress: "reset" }),
  ] });
const countdown = machine({
  id: "countdown",
  initial: "idle",
  context: { secs: int({ value: 10, min: 0, max: 10 }) },
  states: {
    idle: { view: view(false), on: { toggle: "running", reset: { to: "idle", set: { secs: 10 } } } },
    running: {
      view: view(true),
      on: { toggle: "idle", reset: { to: "idle", set: { secs: 10 } } },
      after: { ms: 1000, to: "running", set: { secs: "-1" } },
    },
  },
});
