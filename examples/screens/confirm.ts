const heading = text({ id: "heading", content: "Projects", color: color("primary") });
const rows = [
  row({ id: "row-1", gap: space(4), align: "center", children: [text({ id: "name-1", content: "Project Alpha", cols: 14 }), button({ id: "delete-1", label: "Delete", onPress: "ask" })] }),
  row({ id: "row-2", gap: space(4), align: "center", children: [text({ id: "name-2", content: "Project Beta", cols: 14 }), button({ id: "delete-2", label: "Delete", onPress: "ask" })] }),
  row({ id: "row-3", gap: space(4), align: "center", children: [text({ id: "name-3", content: "Project Gamma", cols: 14 }), button({ id: "delete-3", label: "Delete", onPress: "ask" })] }),
];

const confirm = machine({
  id: "confirm",
  initial: "list",
  states: {
    list: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [heading, ...rows] }),
      on: { ask: "confirming" },
    },
    confirming: {
      view: stack({
        id: "root",
        padding: space(4),
        gap: space(3),
        children: [
          heading,
          ...rows,
          layer({
            id: "dialog",
            layer: "modal",
            place: "center",
            scrim: true,
            padding: space(4),
            gap: space(4),
            background: color("white"),
            border: color("text"),
            children: [
              text({ id: "dialog-title", content: "Delete this project?" }),
              row({
                id: "dialog-actions",
                gap: space(3),
                children: [
                  button({ id: "cancel", label: "Cancel", onPress: "cancel" }),
                  button({ id: "confirm", label: "Confirm", onPress: "confirm", background: color("danger"), color: color("white") }),
                ],
              }),
            ],
          }),
        ],
      }),
      on: { cancel: "list", confirm: "list" },
    },
  },
});
