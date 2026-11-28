// Probe 26: contrast traps. warning/success/primary text on surface, white on warning, white on surface, text on danger.
const contrast = machine({
  id: "contrast",
  initial: "main",
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        stack({ id: "card", gap: space(2), padding: space(3), background: color("surface"), children: [
          text({ id: "warn", content: "Storage almost full", color: color("warning") }),
          text({ id: "ok", content: "Backup finished", color: color("success") }),
          text({ id: "link", content: "Learn more", color: color("primary") }),
        ] }),
        button({ id: "b1", label: "Upgrade", onPress: "go", background: color("warning"), color: color("white") }),
        button({ id: "b2", label: "Dismiss", onPress: "go", background: color("surface"), color: color("white") }),
        button({ id: "b3", label: "Delete", onPress: "go", background: color("danger"), color: color("text") }),
      ] }),
      on: { go: "main" },
    },
  },
});
