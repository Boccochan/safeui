// App 5: admin table with search, status filter, row action menu (anchored dropdown), pagination.
const people = [
  { id: "r1", name: "Alice Smith", role: "Admin", st: "Active" },
  { id: "r2", name: "Bob Jones", role: "Editor", st: "Invited" },
  { id: "r3", name: "Chika Ito", role: "Viewer", st: "Active" },
  { id: "r4", name: "Daichi Mori", role: "Editor", st: "Disabled" },
];
const rowOf = (p) =>
  row({ id: p.id, gap: space(2), align: "center", children: [
    text({ id: `${p.id}-n`, content: p.name, cols: 12 }),
    text({ id: `${p.id}-r`, content: p.role, cols: 6, variant: "caption" }),
    button({ id: `${p.id}-menu`, label: "...", onPress: `menu-${p.id}` }),
  ] });
const page = (extra) =>
  stack({ id: "root", fill: true, padding: space(3), gap: space(2), children: [
    text({ id: "title", content: "Members", variant: "heading" }),
    input({ id: "q", placeholder: "Search", cols: 24, bind: "q", onInput: "search" }),
    select({ id: "st", options: ["All", "Active", "Invited"], bind: "st", onSelect: "filter" }),
    ...people.map(rowOf),
    row({ id: "pager", fill: true, justify: "between", align: "center", gap: space(2), children: [
      button({ id: "prev", label: "Prev", onPress: "prev" }),
      text({ id: "pg", content: "1 / 3", variant: "caption" }),
      button({ id: "nextp", label: "Next", onPress: "nextp" }),
    ] }),
    ...extra,
  ] });
const admin = machine({
  id: "admin-table",
  initial: "list",
  context: { q: "", st: "All" },
  states: {
    list: { view: page([]), on: { search: "list", filter: "list", prev: "list", nextp: "list", "menu-r1": "menu", "menu-r2": "menu", "menu-r3": "menu", "menu-r4": "menu" } },
    menu: {
      view: page([
        layer({ id: "actions", layer: "dropdown", anchor: "r2-menu", side: "bottom-end", mayCover: "all", padding: space(2), gap: space(1), background: color("white"), border: color("text"), children: [
          button({ id: "edit", label: "Edit", onPress: "close" }),
          button({ id: "remove", label: "Remove", onPress: "close", background: color("danger"), color: color("white") }),
        ] }),
      ]),
      on: { close: "list", search: "menu", filter: "menu", prev: "menu", nextp: "menu", "menu-r2": "list" },
    },
  },
});
