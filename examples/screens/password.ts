// Signup with value-dependent validation (SUI-SPEC-M-WHEN-VALUES): a length hint and a mismatch message.
const password = machine({
  id: "password",
  initial: "form",
  context: { pw: "", pw2: "" },
  states: {
    form: {
      view: stack({ id: "root", padding: space(4), gap: space(2), children: [
        text({ id: "title", content: "Choose a password", variant: "heading" }),
        input({ id: "pw", placeholder: "Password", cols: 24, bind: "pw", onInput: "edit" }),
        text({ id: "short", content: "At least 8 characters", variant: "caption", color: color("danger"), when: { key: "pw", is: "shorterThan", n: 8 } }),
        input({ id: "pw2", placeholder: "Repeat password", cols: 24, bind: "pw2", onInput: "edit" }),
        text({ id: "mismatch", content: "Passwords do not match", variant: "caption", color: color("danger"), when: { key: "pw2", is: "differs", from: "pw" } }),
        button({ id: "go", label: "Create account", onPress: "go", background: color("primary"), color: color("white") }),
      ] }),
      on: { edit: "form", go: "form" },
    },
  },
});
