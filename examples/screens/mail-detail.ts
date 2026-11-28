// Data-driven text (SUI-SPEC-M-VAL-MAP): the opened message's subject comes from a table keyed by the
// chosen id, the read state changes the row style through `when`, and the temperature converts C to F.
const mailDetail = machine({
  id: "mail-detail",
  initial: "list",
  context: {
    open: choice({ value: "m1", options: ["m1", "m2", "m3"] }),
    r1: "", r2: "", r3: "",
    temp: int({ value: 21, min: -30, max: 45 }),
    unit: choice({ value: "C", options: ["C", "F"] }),
  },
  states: {
    list: {
      view: stack({ id: "root", fill: true, padding: space(3), gap: space(2), children: [
        text({ id: "title", content: "Inbox", variant: "heading" }),
        button({ id: "o1", label: "Lunch tomorrow?", onPress: "open", arg: "m1", background: color("white") }),
        button({ id: "o2", label: "New pull request", onPress: "open", arg: "m2", background: color("white") }),
        button({ id: "o3", label: "Statement ready", onPress: "open", arg: "m3", background: color("white") }),
        text({ id: "unread", content: [val({ count: ["r1", "r2", "r3"], is: "empty" }), " unread"], variant: "caption", color: color("text"), cols: 9 }),
        text({ id: "now", content: [val({ key: "temp" }), " deg C"], when: { key: "unit", is: "equals", value: "C" }, cols: 10 }),
        text({ id: "nowf", content: [val({ key: "temp", times: 9, div: 5, plus: 32 }), " deg F"], when: { key: "unit", is: "equals", value: "F" }, cols: 10 }),
        select({ id: "unit", options: ["C", "F"], bind: "unit", onSelect: "unit" }),
      ] }),
      on: { open: { to: "reading", set: { open: "$arg" } }, unit: "list" },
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
