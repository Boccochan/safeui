// Inbox (promoted from apps2): opening a message marks it read and counts the unread ones down
// (guarded transitions), the detail text comes from a table keyed by the opened id (`val` map), and
// read/unread rows are styled by `when`.
const rowFor = (n, who, subject, key) =>
  row({ id: `row${n}`, fill: true, gap: space(2), align: "center", padding: space(2), children: [
    text({ id: `f${n}u`, content: who, cols: 8, variant: "heading", when: { key, is: "equals", value: "unread" } }),
    text({ id: `f${n}r`, content: who, cols: 8, when: { key, is: "notEquals", value: "unread" } }),
    button({ id: `o${n}`, label: subject, onPress: `open${n}` }),
  ] });
const read = (n, key) => [
  { if: { key, is: "equals", value: "unread" }, to: "reading", set: { open: `m${n}`, ...marks(key) } },
  { to: "reading", set: { open: `m${n}` } },
];
const marks = (key) => (key === "r1" ? { r1: "read", unread: "-1" } : key === "r2" ? { r2: "read", unread: "-1" } : { r3: "read", unread: "-1" });
const flag = () => choice({ value: "unread", options: ["unread", "read"] });
const inbox = machine({
  id: "inbox",
  initial: "list",
  context: {
    open: choice({ value: "m1", options: ["m1", "m2", "m3"] }),
    r1: flag(), r2: flag(), r3: flag(),
    unread: int({ value: 3, min: 0, max: 3 }),
  },
  states: {
    list: {
      view: stack({ id: "root", fill: true, padding: space(3), gap: space(2), children: [
        text({ id: "title", content: "Inbox", variant: "heading" }),
        rowFor(1, "Aiko", "Lunch tomorrow?", "r1"),
        rowFor(2, "GitHub", "New pull request", "r2"),
        rowFor(3, "Bank", "Statement ready", "r3"),
        text({ id: "count", content: [val({ key: "unread" }), " unread"], variant: "caption", color: color("text"), cols: 9 }),
        text({ id: "zero", content: "All caught up", variant: "caption", color: color("success"), when: { key: "unread", is: "atMost", n: 0 } }),
      ] }),
      on: { open1: read(1, "r1"), open2: read(2, "r2"), open3: read(3, "r3") },
    },
    reading: {
      view: stack({ id: "root", fill: true, padding: space(3), gap: space(3), children: [
        button({ id: "back", label: "Back", onPress: "back" }),
        text({ id: "subj", content: [val({ key: "open", map: { m1: "Lunch tomorrow?", m2: "New pull request", m3: "Statement ready" } })], variant: "heading", cols: 18 }),
        text({ id: "from", content: ["From ", val({ key: "open", map: { m1: "Aiko", m2: "GitHub", m3: "Bank" } })], variant: "caption", color: color("text"), cols: 12 }),
      ] }),
      on: { back: "list" },
    },
  },
});
