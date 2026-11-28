// Probe 7: app shell. Header with the account button pushed to the right edge, sidebar left, content.
const shell = machine({
  id: "shell",
  initial: "home",
  states: {
    home: {
      view: stack({
        id: "root", gap: space(0),
        children: [
          row({ id: "header", gap: space(4), padding: space(3), background: color("primary"), align: "center", children: [
            text({ id: "logo", content: "SafeUI", variant: "heading", color: color("white") }),
            button({ id: "account", label: "Account", onPress: "go" }),
          ] }),
          row({ id: "body", gap: space(4), children: [
            stack({ id: "side", gap: space(2), padding: space(3), background: color("surface"), children: [
              button({ id: "nav1", label: "Home", onPress: "go" }),
              button({ id: "nav2", label: "Reports", onPress: "go" }),
              button({ id: "nav3", label: "Settings", onPress: "go" }),
            ] }),
            stack({ id: "content", gap: space(3), padding: space(3), children: [
              text({ id: "h", content: "Welcome back", variant: "heading" }),
              text({ id: "p", content: "Nothing new today.", color: color("text") }),
            ] }),
          ] }),
        ],
      }),
      on: { go: "home" },
    },
  },
});
