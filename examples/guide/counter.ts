// Values, events and text that follows them (docs/guide.md sections 10-13). One screen, checked in CI.
const scoreboard = machine({
  id: "scoreboard",
  initial: "play",
  // typed context: a bounded int and an enum (changed only by transitions)
  context: {
    score: int({ value: 0, min: 0, max: 20 }),
    level: choice({ value: "Easy", options: ["Easy", "Hard"] }),
    secs: int({ value: 5, min: 0, max: 9 }),
  },
  states: {
    play: {
      // what is true in this state: the checker only renders variants that fit it
      with: { secs: [1, 9] },
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
        // text that shows values: checked for every value against the fixed `cols` box
        text({ id: "score", content: ["Score ", val({ key: "score" }), " / 20"], variant: "heading", cols: 14 }),
        progress({ id: "bar", bind: "score", max: 20, cols: 25 }),
        select({ id: "level", options: ["Easy", "Hard"], bind: "level", onSelect: "level" }),
        // one event for many buttons: the arg says which
        row({ id: "points", gap: space(2), children: [
          button({ id: "p1", label: "+1", onPress: "add", arg: 1 }),
          button({ id: "p5", label: "+5", onPress: "add", arg: 5 }),
        ] }),
        // show something only when a condition holds
        text({ id: "hard", content: "Hard mode: points count double", variant: "caption", color: color("text"), when: { key: "level", is: "equals", value: "Hard" } }),
        text({ id: "left", content: [val({ key: "secs" }), "s left"], variant: "caption", color: color("text"), cols: 8 }),
      ] }),
      on: {
        level: "play",
        // a transition may branch on the context or on the pressed button's arg
        add: [
          { if: { key: "level", is: "equals", value: "Hard" }, to: "play", set: { score: "+2" } },
          { to: "play", set: { score: "+1" } },
        ],
      },
      // a timeout can update values too, and branch to stop
      after: { ms: 1000, branches: [{ if: { key: "secs", is: "atLeast", n: 2 }, to: "play", set: { secs: "-1" } }, { to: "over", set: { secs: 0 } }] },
    },
    over: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
        text({ id: "end", content: ["Final score ", val({ key: "score" })], variant: "heading", cols: 16 }),
        button({ id: "again", label: "Again", onPress: "again", background: color("primary"), color: color("white") }),
      ] }),
      on: { again: { to: "play", set: { score: 0, secs: 5 } } },
    },
  },
});
