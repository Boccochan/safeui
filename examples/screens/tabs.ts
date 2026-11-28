// Tabs: a select picks which body is shown, via `when` equals (SUI-SPEC-M-WHEN-EQUALS).
const tabs = machine({
  id: "tabs",
  initial: "main",
  context: { tab: "Overview" },
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        select({ id: "tab", options: ["Overview", "Activity", "Billing"], bind: "tab", onSelect: "pick" }),
        text({ id: "o", content: "12 projects, 3 members", when: { key: "tab", is: "equals", value: "Overview" } }),
        stack({ id: "a", gap: space(1), when: { key: "tab", is: "equals", value: "Activity" }, children: [
          text({ id: "a1", content: "Alice pushed 2 commits" }),
          text({ id: "a2", content: "Bob opened an issue" }),
        ] }),
        button({ id: "pay", label: "Update card", onPress: "pay", when: { key: "tab", is: "equals", value: "Billing" } }),
        text({ id: "free", content: "Free plan", variant: "caption", color: color("text"), when: { key: "tab", is: "notEquals", value: "Billing" } }),
      ] }),
      on: { pick: "main", pay: "main" },
    },
  },
});
