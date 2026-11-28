// A chat whose composer is pinned to the bottom edge: the root stack is as tall as the viewport and
// `justify: "between"` pushes the composer down (SUI-SPEC-M-FILL-HEIGHT).
const bubble = (id, msg, mine) =>
  row({ id, fill: true, justify: mine ? "end" : "start", gap: space(0), children: [
    stack({ id: `${id}-b`, gap: space(1), padding: space(2), radius: radius(2), background: mine ? color("primary") : color("surface"), children: [
      text({ id: `${id}-m`, content: msg, color: mine ? color("white") : color("text"), cols: 20, wrap: true }),
    ] }),
  ] });
const chat = machine({
  id: "chat-pinned",
  initial: "main",
  context: { draft: "" },
  states: {
    main: {
      view: stack({ id: "root", fill: true, fillHeight: true, justify: "between", padding: space(3), gap: space(2), children: [
        stack({ id: "top", fill: true, gap: space(2), children: [
          text({ id: "title", content: "Aiko", variant: "heading" }),
          bubble("m1", "Are we still on for lunch tomorrow?", false),
          bubble("m2", "Yes! 12:30 at the usual place.", true),
        ] }),
        row({ id: "composer", fill: true, gap: space(2), align: "center", children: [
          input({ id: "msg", placeholder: "Message", cols: 18, bind: "draft", onInput: "type" }),
          button({ id: "send", label: "Send", onPress: "send", background: color("primary"), color: color("white"), when: { key: "draft", is: "nonempty" } }),
        ] }),
      ] }),
      on: { type: "main", send: "main" },
    },
  },
});
