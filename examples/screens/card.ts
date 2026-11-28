const card = machine({
  id: "card",
  initial: "idle",
  states: {
    idle: {
      view: stack({
        id: "root",
        padding: space(4),
        gap: space(3),
        children: [
          stack({
            id: "panel",
            padding: space(4),
            gap: space(2),
            border: color("primary"),
            radius: radius(2),
            children: [
              text({ id: "title", content: "Plan", color: color("primary") }),
              text({ id: "body", content: "Pro, billed monthly" }),
              row({
                id: "actions",
                gap: space(3),
                children: [
                  button({ id: "upgrade", label: "Upgrade", onPress: "upgrade", background: color("primary"), color: color("white"), radius: radius(1) }),
                  button({ id: "later", label: "Later", onPress: "later", radius: radius(1) }),
                ],
              }),
            ],
          }),
        ],
      }),
      on: { upgrade: "idle", later: "idle" },
    },
  },
});
