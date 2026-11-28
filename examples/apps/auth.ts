// App 8: auth flow. login -> 2FA code -> failure with remaining attempts -> locked.
const frame = (title, body) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [text({ id: "title", content: title, variant: "heading" }), ...body] });
const auth = machine({
  id: "auth",
  initial: "login",
  context: { email: "", pw: "", code: "", tries: int({ value: 3, min: 0, max: 3 }) },
  states: {
    login: {
      view: frame("Sign in", [
        input({ id: "email", placeholder: "Email", cols: 24, bind: "email", onInput: "edit" }),
        input({ id: "pw", placeholder: "Password", cols: 24, bind: "pw", onInput: "edit" }),
        text({ id: "hint", content: "Password needs 8+ characters", variant: "caption", color: color("danger"), when: { key: "pw", is: "shorterThan", n: 8 } }),
        button({ id: "go", label: "Sign in", onPress: "go", background: color("primary"), color: color("white"), when: { key: "pw", is: "nonempty" } }),
      ]),
      on: { edit: "login", go: "twofa" },
    },
    twofa: {
      view: frame("Enter code", [
        text({ id: "sent", content: "We sent a 6-digit code", color: color("text") }),
        input({ id: "code", placeholder: "123456", cols: 8, bind: "code", onInput: "edit" }),
        text({ id: "left", content: ["Attempts left: ", val({ key: "tries" })], variant: "caption", color: color("text"), cols: 18 }),
        button({ id: "verify", label: "Verify", onPress: "verify", background: color("primary"), color: color("white"), when: { key: "code", is: "nonempty" } }),
      ]),
      on: { edit: "twofa", verify: { to: "failed", set: { tries: "-1" } } },
    },
    failed: {
      view: frame("Wrong code", [
        text({ id: "msg", content: ["Attempts left: ", val({ key: "tries" })], color: color("danger"), cols: 18 }),
        button({ id: "retry", label: "Try again", onPress: "retry", when: { key: "tries", is: "atLeast", n: 1 } }),
        text({ id: "locked", content: "Too many attempts. Try later.", color: color("danger"), when: { key: "tries", is: "atMost", n: 0 } }),
      ]),
      on: { retry: "twofa" },
    },
  },
});
