// App shell: full-width header with the account button pushed to the right, sidebar + content,
// and a row of equal-width stat cards (SUI-SPEC-M-FILL).
const stat = (id, label, value) =>
  stack({ id, fill: true, gap: space(1), padding: space(3), background: color("surface"), radius: radius(2), children: [
    text({ id: `${id}-l`, content: label, variant: "caption", color: color("text") }),
    text({ id: `${id}-v`, content: value, variant: "heading", color: color("text") }),
  ] });
const shell = machine({
  id: "shell",
  initial: "home",
  states: {
    home: {
      view: stack({
        id: "root", fill: true, gap: space(0),
        children: [
          row({ id: "header", fill: true, justify: "between", gap: space(4), padding: space(3), background: color("primary"), align: "center", children: [
            text({ id: "logo", content: "SafeUI", variant: "heading", color: color("white") }),
            button({ id: "account", label: "Account", onPress: "go" }),
          ] }),
          row({ id: "body", fill: true, gap: space(4), children: [
            stack({ id: "side", gap: space(2), padding: space(3), background: color("surface"), children: [
              button({ id: "nav1", label: "Home", onPress: "go" }),
              button({ id: "nav2", label: "Reports", onPress: "go" }),
            ] }),
            stack({ id: "content", fill: true, gap: space(3), padding: space(3), children: [
              text({ id: "h", content: "Welcome back", variant: "heading" }),
              row({ id: "cards", fill: true, gap: space(2), children: [stat("s1", "Visitors", "12,400"), stat("s2", "Orders", "318")] }),
            ] }),
          ] }),
        ],
      }),
      on: { go: "home" },
    },
  },
});
