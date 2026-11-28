// A bounded int changed by transitions and shown by a bound progress bar (SUI-SPEC-M-INT-CONTEXT).
const stepper = machine({
  id: "stepper",
  initial: "main",
  context: { step: int({ value: 2, min: 0, max: 5 }) },
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Setup progress", variant: "heading" }),
        progress({ id: "bar", bind: "step", max: 5, cols: 25 }),
        row({ id: "actions", gap: space(3), children: [
          button({ id: "back", label: "Back", onPress: "back" }),
          button({ id: "next", label: "Next", onPress: "next", background: color("primary"), color: color("white") }),
          button({ id: "reset", label: "Reset", onPress: "reset" }),
        ] }),
      ] }),
      on: {
        back: { to: "main", set: { step: "-1" } },
        next: { to: "main", set: { step: "+1" } },
        reset: { to: "main", set: { step: 0 } },
      },
    },
  },
});
