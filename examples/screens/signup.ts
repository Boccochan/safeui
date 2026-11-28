const signup = machine({
  id: "signup",
  initial: "form",
  context: { email: "" },
  states: {
    form: {
      view: stack({
        id: "root",
        padding: space(4),
        gap: space(2),
        children: [
          text({ id: "title", content: "Create account", variant: "heading" }),
          input({ id: "email", placeholder: "Email", cols: 24, bind: "email", onInput: "edit" }),
          text({ id: "required", content: "Email is required", variant: "caption", color: color("danger"), when: { key: "email", is: "empty" } }),
          button({ id: "next", label: "Continue", onPress: "next", background: color("primary"), color: color("white"), when: { key: "email", is: "nonempty" } }),
        ],
      }),
      on: { edit: "form", next: "form" },
    },
  },
});
