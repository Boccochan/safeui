// A plan picker: exclusive choices bound to context (SUI-SPEC-M-SELECT).
const plan = machine({
  id: "plan-select",
  initial: "main",
  context: { plan: "Free" },
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Choose a plan", variant: "heading" }),
        select({ id: "plan", options: ["Free", "Pro", "Team"], bind: "plan", onSelect: "pick" }),
        button({ id: "go", label: "Continue", onPress: "go", background: color("primary"), color: color("white") }),
      ] }),
      on: { pick: "main", go: "main" },
    },
  },
});
