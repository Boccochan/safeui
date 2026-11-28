// Guarded transitions (SUI-SPEC-M-GUARDS): the answer decides the next state and the score, and the
// countdown stops at zero by a guarded `after`.
const pick = (id, label) => button({ id, label, onPress: "answer", arg: label });
const quiz = machine({
  id: "quiz-guarded",
  initial: "ask",
  context: {
    score: int({ value: 0, min: 0, max: 3 }),
    secs: int({ value: 3, min: 0, max: 3 }),
    picked: choice({ value: "none", options: ["none", "Paris", "Berlin", "Rome"] }),
  },
  states: {
    ask: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "score", content: ["Score ", val({ key: "score" })], variant: "caption", color: color("text"), cols: 9 }),
        text({ id: "q", content: "Capital of France?", variant: "heading" }),
        pick("a", "Paris"), pick("b", "Berlin"), pick("c", "Rome"),
        text({ id: "hurry", content: ["Hurry: ", val({ key: "secs" }), "s"], variant: "caption", color: color("danger"), cols: 10 }),
      ] }),
      on: {
        answer: [
          { if: { key: "picked", is: "equals", value: "Paris" }, to: "right", set: { score: "+1" } },
          { to: "wrong" },
        ],
      },
      after: {
        ms: 1000,
        branches: [
          { if: { key: "secs", is: "atLeast", n: 1 }, to: "ask", set: { secs: "-1" } },
          { to: "wrong" },
        ],
      },
    },
    right: { view: stack({ id: "root", padding: space(4), gap: space(3), children: [text({ id: "ok", content: "Correct!", color: color("success") }), button({ id: "again", label: "Again", onPress: "again" })] }), on: { again: { to: "ask", set: { secs: 3 } } } },
    wrong: { view: stack({ id: "root", padding: space(4), gap: space(3), children: [text({ id: "no", content: "Not quite.", color: color("danger") }), button({ id: "again", label: "Again", onPress: "again" })] }), on: { again: { to: "ask", set: { secs: 3, score: 0 } } } },
  },
});
