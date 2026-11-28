// App 8: kanban. Three columns; every card is placed in every column and shown only in its own (`when` equals).
// GAP (written naturally): board contents are data (which card is in which column) but views are static.
const cardIn = (id, label, key, colName, prev, next) =>
  stack({ id: `${id}-${colName}`, gap: space(1), padding: space(2), background: color("surface"), radius: radius(2), when: { key, is: "equals", value: colName }, children: [
    text({ id: `${id}-${colName}-t`, content: label, cols: 10, variant: "caption", color: color("text") }),
    row({ id: `${id}-${colName}-a`, gap: space(1), children: [
      button({ id: `${id}-${colName}-l`, label: "<", onPress: "move", arg: `${key}=${prev}`, size: "compact", when: { key, is: "notEquals", value: "todo" } }),
      button({ id: `${id}-${colName}-r`, label: ">", onPress: "move", arg: `${key}=${next}`, size: "compact", when: { key, is: "notEquals", value: "done" } }),
    ] }),
  ] });
const column = (name, title) =>
  stack({ id: name, fill: true, gap: space(2), children: [
    text({ id: `${name}-h`, content: title, variant: "heading", cols: 9 }),
    cardIn("k1", "Write spec", "c1", name, "todo", "doing"),
    cardIn("k2", "Review PR", "c2", name, "todo", "doing"),
  ] });
const kanban = machine({
  id: "kanban",
  initial: "board",
  context: { c1: choice({ value: "todo", options: ["todo", "doing", "done"] }), c2: choice({ value: "doing", options: ["todo", "doing", "done"] }) },
  states: {
    board: {
      view: stack({ id: "root", fill: true, padding: space(3), gap: space(3), children: [
        text({ id: "title", content: "Sprint", variant: "heading" }),
        row({ id: "cols", fill: true, gap: space(2), children: [column("todo", "To do"), column("doing", "Doing"), column("done", "Done")] }),
      ] }),
      on: { move: "board" },
    },
  },
});
