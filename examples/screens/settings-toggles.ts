// Settings with toggles bound to context (SUI-SPEC-M-TOGGLE): one state, the value lives in context.
const settings = machine({
  id: "settings-toggles",
  initial: "main",
  context: { email: "on", push: "" },
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Notifications", variant: "heading" }),
        toggle({ id: "email", label: "Email me", bind: "email", onToggle: "flip" }),
        toggle({ id: "push", label: "Push notifications", bind: "push", onToggle: "flip" }),
        text({ id: "note", content: "Push is off", variant: "caption", color: color("text"), when: { key: "push", is: "empty" } }),
        button({ id: "save", label: "Save", onPress: "save", background: color("primary"), color: color("white") }),
      ] }),
      on: { flip: "main", save: "main" },
    },
  },
});
