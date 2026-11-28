// (promoted from apps2) flashcards. Front/back flip, known/not-yet buttons, remaining count, progress.
const side = (front, word, extra) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), align: "center", children: [
    row({ id: "head", fill: true, justify: "between", gap: space(2), children: [
      text({ id: "left", content: [val({ key: "left" }), " left"], variant: "caption", color: color("text"), cols: 8 }),
      text({ id: "known", content: ["Known ", val({ key: "known" })], variant: "caption", color: color("text"), cols: 10 }),
    ] }),
    progress({ id: "prog", bind: "known", max: 5, cols: 30 }),
    stack({ id: "card", gap: space(2), padding: space(6), background: front ? color("surface") : color("primary"), radius: radius(3), children: [
      text({ id: "word", content: word, variant: "heading", color: front ? color("text") : color("white"), cols: 14, align: "center" }),
    ] }),
    ...extra,
  ] });
const flash = machine({
  id: "flashcards",
  initial: "front",
  context: { left: int({ value: 5, min: 0, max: 5 }), known: int({ value: 0, min: 0, max: 5 }) },
  states: {
    front: { view: side(true, "ephemeral", [button({ id: "flip", label: "Show meaning", onPress: "flip" })]), on: { flip: "back" } },
    back: { view: side(false, "short-lived", [
      row({ id: "judge", gap: space(3), children: [
        button({ id: "again", label: "Not yet", onPress: "again", when: { key: "left", is: "atLeast", n: 1 } }),
        button({ id: "got", label: "Got it", onPress: "got", background: color("success"), color: color("white"), when: { key: "left", is: "atLeast", n: 1 } }),
      ] }),
    ]), on: { again: "front", got: { to: "front", set: { left: "-1", known: "+1" } } } },
  },
});
