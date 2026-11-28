// Insurance quote wizard (promoted from apps2): numeric age input, plan choice, a premium computed over
// several ints, each step guaranteeing its progress value (`with`).
const frame = (step, body) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
    text({ id: "step", content: ["Step ", val({ key: "step" }), " of 4"], variant: "caption", color: color("text"), cols: 12 }),
    progress({ id: "prog", bind: "step", max: 4, cols: 30 }),
    ...body,
  ] });
const nav = (back, next, label) =>
  row({ id: "nav", gap: space(3), children: [
    button({ id: "back", label: "Back", onPress: back }),
    button({ id: "next", label, onPress: next, background: color("primary"), color: color("white") }),
  ] });
const wizard = machine({
  id: "insurance-wizard",
  initial: "age",
  context: {
    step: int({ value: 1, min: 1, max: 4 }),
    age: int({ value: 30, min: 0, max: 120 }),
    plan: choice({ value: "Basic", options: ["Basic", "Plus", "Max"] }),
    kids: int({ value: 0, min: 0, max: 5 }),
  },
  states: {
    age: {
      with: { step: 1 },
      view: frame(1, [
        text({ id: "q", content: "How old are you?", variant: "heading" }),
        input({ id: "age", placeholder: "Age", cols: 6, bind: "age", onInput: "edit" }),
        text({ id: "young", content: "Under 18 needs a guardian", variant: "caption", color: color("danger"), when: { key: "age", is: "atMost", n: 17 } }),
        button({ id: "next", label: "Next", onPress: "to-plan", background: color("primary"), color: color("white"), when: { key: "age", is: "atLeast", n: 18 } }),
      ]),
      on: { edit: "age", "to-plan": { to: "plan", set: { step: 2 } } },
    },
    plan: {
      with: { step: 2 },
      view: frame(2, [
        text({ id: "q", content: "Pick a plan", variant: "heading" }),
        select({ id: "plan", options: ["Basic", "Plus", "Max"], bind: "plan", onSelect: "pick" }),
        text({ id: "d1", content: "Covers the basics", variant: "caption", color: color("text"), when: { key: "plan", is: "equals", value: "Basic" } }),
        text({ id: "d2", content: "Adds dental", variant: "caption", color: color("text"), when: { key: "plan", is: "equals", value: "Plus" } }),
        text({ id: "d3", content: "Everything, worldwide", variant: "caption", color: color("text"), when: { key: "plan", is: "equals", value: "Max" } }),
        nav("to-age", "to-kids", "Next"),
      ]),
      on: { pick: "plan", "to-age": { to: "age", set: { step: 1 } }, "to-kids": { to: "kids", set: { step: 3 } } },
    },
    kids: {
      with: { step: 3 },
      view: frame(3, [
        text({ id: "q", content: "Children to cover", variant: "heading" }),
        row({ id: "counter", gap: space(3), align: "center", children: [
          button({ id: "dec", label: "-", onPress: "dec" }),
          text({ id: "n", content: [val({ key: "kids" })], cols: 2 }),
          button({ id: "inc", label: "+", onPress: "inc" }),
        ] }),
        nav("to-plan", "to-review", "Review"),
      ]),
      on: { dec: { to: "kids", set: { kids: "-1" } }, inc: { to: "kids", set: { kids: "+1" } }, "to-plan": { to: "plan", set: { step: 2 } }, "to-review": { to: "review", set: { step: 4 } } },
    },
    review: {
      with: { step: 4 },
      view: frame(4, [
        text({ id: "q", content: "Your quote", variant: "heading" }),
        text({ id: "who", content: ["Age ", val({ key: "age" }), ", ", val({ key: "kids" }), " kids"], cols: 20 }),
        text({ id: "plan", content: ["Plan ", val({ key: "plan" })], cols: 12 }),
        text({ id: "price", content: ["$", val({ terms: [{ key: "age", times: 2 }, { key: "kids", times: 15 }], plus: 40 }), " / month"], variant: "heading", cols: 14 }),
        nav("to-kids", "done", "Buy"),
      ]),
      on: { "to-kids": { to: "kids", set: { step: 3 } }, done: { to: "age", set: { step: 1 } } },
    },
  },
});
