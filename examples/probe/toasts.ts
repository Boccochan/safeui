// Probe 15: two toasts at the same time in the same corner.
const toasts = machine({
  id: "toasts",
  initial: "idle",
  states: {
    idle: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Inbox", variant: "heading" }),
        button({ id: "sync", label: "Sync", onPress: "sync" }),
      ] }),
      on: { sync: "both" },
    },
    both: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Inbox", variant: "heading" }),
        button({ id: "sync", label: "Sync", onPress: "sync" }),
        layer({ id: "toast-a", layer: "toast", place: "bottom-end", padding: space(3), background: color("success"), children: [text({ id: "ta", content: "3 new messages", color: color("white") })] }),
        layer({ id: "toast-b", layer: "toast", place: "bottom-end", padding: space(3), background: color("warning"), children: [text({ id: "tb", content: "1 failed to sync", color: color("white") })] }),
      ] }),
      on: { sync: "both" },
      after: { ms: 3000, to: "idle" },
    },
  },
});
