// Quiz (promoted from apps2): the answer button's arg decides the next state and the score in one
// guarded transition; the progress bar and the score are real ints.
const pick = (id, label) => button({ id, label, onPress: "answer", arg: label });
const frame = (q, a, b, c, extra) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
    row({ id: "head", fill: true, justify: "between", gap: space(2), children: [
      text({ id: "qn", content: ["Question ", val({ key: "n" }), " / 2"], variant: "caption", color: color("text"), cols: 14 }),
      text({ id: "score", content: ["Score ", val({ key: "score" })], variant: "caption", color: color("text"), cols: 9 }),
    ] }),
    progress({ id: "prog", bind: "n", max: 2, cols: 30 }),
    text({ id: "q", content: q, variant: "heading", cols: 24, wrap: true }),
    pick("a", a), pick("b", b), pick("c", c),
    ...extra,
  ] });
const quiz = machine({
  id: "quiz",
  initial: "q1",
  context: { n: int({ value: 1, min: 1, max: 2 }), score: int({ value: 0, min: 0, max: 2 }) },
  states: {
    q1: {
      with: { n: 1 },
      view: frame("Capital of France?", "Paris", "Berlin", "Rome", []),
      on: { answer: [{ if: { key: "$arg", is: "equals", value: "Paris" }, to: "right1", set: { score: "+1" } }, { to: "wrong1" }] },
    },
    right1: {
      with: { n: 1 },
      view: frame("Capital of France?", "Paris", "Berlin", "Rome", [
        text({ id: "ok", content: "Correct!", color: color("success") }),
        button({ id: "next", label: "Next", onPress: "next", background: color("primary"), color: color("white") }),
      ]),
      on: { answer: "right1", next: { to: "q2", set: { n: 2 } } },
    },
    wrong1: {
      with: { n: 1 },
      view: frame("Capital of France?", "Paris", "Berlin", "Rome", [
        text({ id: "no", content: "Not quite.", color: color("danger") }),
        button({ id: "next", label: "Next", onPress: "next", background: color("primary"), color: color("white") }),
      ]),
      on: { answer: "wrong1", next: { to: "q2", set: { n: 2 } } },
    },
    q2: {
      with: { n: 2 },
      view: frame("2 + 2 = ?", "3", "4", "5", []),
      on: { answer: [{ if: { key: "$arg", is: "equals", value: "4" }, to: "done", set: { score: "+1" } }, { to: "done" }] },
    },
    done: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), align: "center", children: [
        text({ id: "title", content: "Done!", variant: "heading" }),
        text({ id: "final", content: ["You scored ", val({ key: "score" }), " / 2"], cols: 16 }),
        text({ id: "perfect", content: "Perfect!", color: color("success"), when: { key: "score", is: "atLeast", n: 2 } }),
        button({ id: "again", label: "Play again", onPress: "again" }),
      ] }),
      on: { again: { to: "q1", set: { n: 1, score: 0 } } },
    },
  },
});
