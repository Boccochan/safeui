// Probe 5: progress bar. No bar component and text has no `background` -> what can an author do?
const progress = machine({
  id: "progress",
  initial: "half",
  states: {
    half: {
      view: stack({
        id: "root", padding: space(4), gap: space(2),
        children: [
          text({ id: "title", content: "Uploading", variant: "heading" }),
          row({ id: "bar", gap: space(0), children: [stack({ id: "done", gap: space(0), padding: space(2), background: color("primary"), children: [text({ id: "dt", content: "          ", color: color("primary") })] }), stack({ id: "rest", gap: space(0), padding: space(2), background: color("surface"), children: [text({ id: "rt", content: "          ", color: color("surface") })] })] }),
          text({ id: "pct", content: "50%", variant: "caption" }),
          button({ id: "next", label: "Advance", onPress: "next" }),
        ],
      }),
      on: { next: "half" },
    },
  },
});
