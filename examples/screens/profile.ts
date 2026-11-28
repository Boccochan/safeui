const fields = [
  text({ id: "heading", content: "Profile", color: color("primary") }),
  text({ id: "name-label", content: "Name" }),
  input({ id: "name", placeholder: "Your name", cols: 28, bind: "name", onInput: "edit" }),
  text({ id: "bio-label", content: "Bio" }),
  input({ id: "bio", placeholder: "A short bio", cols: 28, bind: "bio", onInput: "edit" }),
];

const profile = machine({
  id: "profile",
  initial: "editing",
  context: { name: "Ada Lovelace", bio: "Analyst" },
  states: {
    editing: {
      view: stack({
        id: "root",
        padding: space(4),
        gap: space(3),
        children: [
          ...fields,
          row({
            id: "actions",
            gap: space(3),
            children: [
              button({ id: "save", label: "Save", onPress: "save", background: color("primary"), color: color("white") }),
              button({ id: "reset", label: "Reset", onPress: "reset" }),
            ],
          }),
        ],
      }),
      on: { save: "saving", reset: "editing", edit: "editing" },
    },
    saving: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [...fields, text({ id: "saving", content: "Saving...", color: color("warning") })] }),
      on: { done: "saved", edit: "saving" },
    },
    saved: {
      view: stack({
        id: "root",
        padding: space(4),
        gap: space(3),
        children: [
          ...fields,
          row({
            id: "actions",
            gap: space(3),
            children: [
              button({ id: "save", label: "Save", onPress: "save", background: color("primary"), color: color("white") }),
              button({ id: "reset", label: "Reset", onPress: "reset" }),
            ],
          }),
          layer({
            id: "toast",
            layer: "toast",
            place: "bottom-end",
            padding: space(3),
            background: color("success"),
            children: [text({ id: "toast-msg", content: "Profile saved", color: color("white") })],
          }),
        ],
      }),
      on: { dismiss: "editing", save: "saving", reset: "editing", edit: "saved" },
      after: { ms: 3000, to: "editing" },
    },
  },
});
