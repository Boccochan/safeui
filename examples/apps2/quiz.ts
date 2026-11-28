// App 6: quiz. Question, four choices, right/wrong feedback, score, result screen.
const choiceBtn = (id, label) => button({ id, label, onPress: "answer", arg: label });
const question = (n, q, a, b, c, d, extra) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
    row({ id: "head", fill: true, justify: "between", gap: space(2), children: [
      text({ id: "qn", content: ["Question ", val({ key: "n" }), " / 3"], variant: "caption", color: color("text"), cols: 14 }),
      text({ id: "score", content: ["Score ", val({ key: "score" })], variant: "caption", color: color("text"), cols: 9 }),
    ] }),
    progress({ id: "prog", bind: "n", max: 3, cols: 30 }),
    text({ id: "q", content: q, variant: "heading", cols: 24, wrap: true }),
    choiceBtn("a", a), choiceBtn("b", b), choiceBtn("c", c), choiceBtn("d", d),
    ...extra,
  ] });
const quiz = machine({
  id: "quiz",
  initial: "q1",
  context: { n: int({ value: 1, min: 1, max: 3 }), score: int({ value: 0, min: 0, max: 3 }), picked: choice({ value: "none", options: ["none", "Paris", "Berlin", "Rome", "Madrid", "4", "5", "6", "7", "Mars", "Venus", "Earth", "Saturn"] }) },
  states: {
    q1: { view: question(1, "Capital of France?", "Paris", "Berlin", "Rome", "Madrid", []), on: { answer: { to: "f1", set: { picked: "$arg" } } } },
    f1: { view: question(1, "Capital of France?", "Paris", "Berlin", "Rome", "Madrid", [
      text({ id: "right", content: "Correct!", color: color("success"), when: { key: "picked", is: "equals", value: "Paris" } }),
      text({ id: "wrong", content: "Not quite.", color: color("danger"), when: { key: "picked", is: "notEquals", value: "Paris" } }),
      button({ id: "next", label: "Next", onPress: "next", background: color("primary"), color: color("white") }),
    ]), on: { answer: "f1", next: { to: "q2", set: { n: 2 } } } },
    q2: { view: question(2, "2 + 2 = ?", "4", "5", "6", "7", []), on: { answer: { to: "f2", set: { picked: "$arg" } } } },
    f2: { view: question(2, "2 + 2 = ?", "4", "5", "6", "7", [
      button({ id: "next", label: "Finish", onPress: "next", background: color("primary"), color: color("white") }),
    ]), on: { answer: "f2", next: { to: "result", set: { n: 3 } } } },
    result: { view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), align: "center", children: [
      text({ id: "title", content: "Done!", variant: "heading" }),
      text({ id: "final", content: ["You scored ", val({ key: "score" }), " / 3"], cols: 16 }),
      button({ id: "again", label: "Play again", onPress: "again" }),
    ] }), on: { again: { to: "q1", set: { n: 1, score: 0 } } } },
  },
});
