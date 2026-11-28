import { button, color, input, layer, machine, row, space, stack, text } from "@safeui/ui";

export const newsletter = machine({
  id: "newsletter",
  initial: "form",
  context: { email: "" },
  states: {
    form: {
      view: stack({
        id: "root",
        padding: space(4),
        gap: space(3),
        children: [
          text({ id: "title", content: "Subscribe", variant: "heading", color: color("primary") }),
          input({ id: "email", placeholder: "Email", cols: 24, bind: "email", onInput: "edit" }),
          row({
            id: "actions",
            gap: space(3),
            children: [
              button({ id: "send", label: "Subscribe", onPress: "send", background: color("primary"), color: color("white") }),
              button({ id: "clear", label: "Clear", onPress: "clear" }),
            ],
          }),
        ],
      }),
      on: { edit: "form", send: "thanks", clear: "form" },
    },
    thanks: {
      view: stack({
        id: "root",
        padding: space(4),
        gap: space(3),
        children: [
          text({ id: "msg", content: "Thank you!", color: color("text") }),
          button({ id: "again", label: "Back", onPress: "again" }),
          layer({
            id: "toast",
            layer: "toast",
            place: "bottom-end",
            padding: space(3),
            background: color("success"),
            children: [text({ id: "toast-msg", content: "Subscribed", color: color("white") })],
          }),
        ],
      }),
      on: { again: "form" },
      after: { ms: 3000, to: "form" },
    },
  },
});
