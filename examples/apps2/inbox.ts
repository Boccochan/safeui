// App 3: mail inbox. Folder tabs, unread markers, open a message, compose modal, delete confirm.
const mails = [
  { id: "m1", from: "Aiko", subject: "Lunch tomorrow?", unread: true },
  { id: "m2", from: "GitHub", subject: "New pull request", unread: true },
  { id: "m3", from: "Bank", subject: "Statement ready", unread: false },
];
const item = (m) =>
  row({ id: m.id, fill: true, gap: space(2), align: "center", padding: space(2), background: m.unread ? color("surface") : color("white"), children: [
    text({ id: `${m.id}-f`, content: m.from, cols: 8, variant: m.unread ? "heading" : "body" }),
    button({ id: `${m.id}-o`, label: m.subject, onPress: "open", arg: m.id }),
  ] });
const list = (extra) =>
  stack({ id: "root", fill: true, padding: space(3), gap: space(2), children: [
    row({ id: "head", fill: true, justify: "between", align: "center", gap: space(2), children: [
      text({ id: "title", content: "Inbox", variant: "heading" }),
      button({ id: "compose", label: "Compose", onPress: "compose", background: color("primary"), color: color("white"), size: "compact" }),
    ] }),
    select({ id: "folder", options: ["Inbox", "Sent", "Trash"], bind: "folder", onSelect: "folder" }),
    ...mails.map(item),
    text({ id: "count", content: [val({ count: ["u1", "u2"] }), " unread"], variant: "caption", color: color("text"), cols: 10 }),
    ...extra,
  ] });
const inbox = machine({
  id: "inbox",
  initial: "list",
  context: { folder: choice({ value: "Inbox", options: ["Inbox", "Sent", "Trash"] }), u1: "on", u2: "on", to: "", body: "", open: choice({ value: "m1", options: ["m1", "m2", "m3"] }) },
  states: {
    list: { view: list([]), on: { open: { to: "reading", set: { open: "$arg" } }, compose: "composing", folder: "list" } },
    reading: {
      view: stack({ id: "root", fill: true, padding: space(3), gap: space(3), children: [
        button({ id: "back", label: "Back", onPress: "back" }),
        text({ id: "subj", content: ["Message ", val({ key: "open" })], variant: "heading", cols: 14 }),
        text({ id: "bodyt", content: "See you at 12:30 at the usual place.", cols: 24, wrap: true }),
        button({ id: "del", label: "Delete", onPress: "ask", background: color("danger"), color: color("white") }),
      ] }),
      on: { back: "list", ask: "confirm" },
    },
    confirm: {
      view: stack({ id: "root", fill: true, padding: space(3), gap: space(3), children: [
        text({ id: "subj", content: "Message", variant: "heading" }),
        layer({ id: "dlg", layer: "modal", place: "center", scrim: true, padding: space(4), gap: space(3), background: color("white"), border: color("danger"), children: [
          text({ id: "dlg-t", content: "Move to trash?" }),
          row({ id: "dlg-a", gap: space(3), children: [
            button({ id: "no", label: "Cancel", onPress: "cancel" }),
            button({ id: "yes", label: "Delete", onPress: "yes", background: color("danger"), color: color("white") }),
          ] }),
        ] }),
      ] }),
      on: { cancel: "reading", yes: "list" },
    },
    composing: {
      view: list([
        layer({ id: "compose-sheet", layer: "modal", place: "center", scrim: true, padding: space(4), gap: space(3), background: color("white"), border: color("text"), children: [
          text({ id: "c-t", content: "New message", variant: "heading" }),
          input({ id: "to", placeholder: "To", cols: 20, bind: "to", onInput: "edit" }),
          input({ id: "body", placeholder: "Message", cols: 20, bind: "body", onInput: "edit" }),
          row({ id: "c-a", gap: space(3), children: [
            button({ id: "discard", label: "Discard", onPress: "discard" }),
            button({ id: "send", label: "Send", onPress: "send", background: color("primary"), color: color("white"), when: { all: [{ key: "to", is: "nonempty" }, { key: "body", is: "nonempty" }] } }),
          ] }),
        ] }),
      ]),
      on: { edit: "composing", discard: "list", send: "list", open: "composing", compose: "composing", folder: "composing" },
    },
  },
});
