const form = [
  text({ id: "title", content: "Sign in", color: color("primary") }),
  input({ id: "email", placeholder: "Email", cols: 24, onInput: "edit" }),
  input({ id: "password", placeholder: "Password", cols: 24, onInput: "edit" }),
  button({ id: "submit", label: "Sign in", onPress: "submit", background: color("primary"), color: color("white") }),
];

const login = machine({
  id: "login",
  initial: "idle",
  states: {
    idle: {
      view: stack({ id: "root", padding: space(4), gap: space(4), children: [...form] }),
      on: { submit: "error", edit: "idle" },
    },
    error: {
      view: stack({
        id: "root",
        padding: space(4),
        gap: space(4),
        children: [
          ...form,
          layer({
            id: "toast",
            layer: "toast",
            place: "bottom-end",
            padding: space(3),
            background: color("danger"),
            children: [text({ id: "toast-msg", content: "Wrong password", color: color("white") })],
          }),
        ],
      }),
      on: { dismiss: "idle", submit: "error", edit: "idle" },
      after: { ms: 4000, to: "idle" },
    },
  },
});
