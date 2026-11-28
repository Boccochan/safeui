// App 4: to-do list. Check rows, filter tabs, remaining count, add input.
// GAP (written naturally): the list is dynamic (add/remove items) but views are static data;
// the "N left" count and the checkbox of each row would need per-row state.
const rows = [
  { id: "t1", label: "Buy milk", key: "c1" },
  { id: "t2", label: "Write report", key: "c2" },
  { id: "t3", label: "Call dentist", key: "c3" },
];
const item = (r) =>
  row({ id: r.id, gap: space(2), align: "center", children: [
    toggle({ id: `${r.id}-chk`, label: r.label, bind: r.key, onToggle: `flip-${r.key}` }),
  ] });
const todo = machine({
  id: "todo",
  initial: "all",
  context: { c1: "", c2: "on", c3: "", filter: "All", draft: "" },
  states: {
    all: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Today", variant: "heading" }),
        select({ id: "filter", options: ["All", "Open", "Done"], bind: "filter", onSelect: "filter" }),
        ...rows.map(item),
        row({ id: "add", gap: space(2), align: "center", children: [
          input({ id: "draft", placeholder: "New task", cols: 16, bind: "draft", onInput: "type" }),
          button({ id: "addbtn", label: "Add", onPress: "add", background: color("primary"), color: color("white"), when: { key: "draft", is: "nonempty" } }),
        ] }),
        text({ id: "left", content: "2 tasks left", variant: "caption", color: color("text") }),
      ] }),
      on: { "flip-c1": "all", "flip-c2": "all", "flip-c3": "all", filter: "all", type: "all", add: "all" },
    },
  },
});
