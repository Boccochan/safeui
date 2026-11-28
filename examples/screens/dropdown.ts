// A dropdown anchored under the "More" button (SUI-SPEC-M-ANCHOR); it covers the content below on purpose.
const page = (more, extra) =>
  stack({ id: "root", padding: space(4), gap: space(3), children: [
    text({ id: "title", content: "Project", variant: "heading" }),
    row({ id: "bar", gap: space(3), children: [button({ id: "more", label: "More", onPress: more }), button({ id: "share", label: "Share", onPress: "share" })] }),
    text({ id: "body", content: "Last edited today", color: color("text") }),
    button({ id: "delete", label: "Delete project", onPress: "share", background: color("danger"), color: color("white") }),
    ...extra,
  ] });
const dropdown = machine({
  id: "dropdown",
  initial: "closed",
  states: {
    closed: { view: page("open", []), on: { open: "open", share: "closed" } },
    open: {
      view: page("close", [
        layer({ id: "menu", layer: "dropdown", anchor: "more", side: "bottom-start", mayCover: ["body", "delete"], padding: space(2), gap: space(1), background: color("white"), border: color("text"), children: [
          button({ id: "rename", label: "Rename", onPress: "close" }),
          button({ id: "dup", label: "Duplicate", onPress: "close" }),
        ] }),
      ]),
      on: { close: "closed", share: "closed" },
    },
  },
});
