// M4: a list with a declared maximum. The row template runs for every index; the checker lays the screen
// out for every row count (0..8), including the empty message and the full list.
const people = ["Ann", "Bo", "Cy", "Di", "Ed", "Flo", "Gus", "Hal"];
const pagedTable = machine({
  id: "paged-table",
  initial: "table",
  context: { rows: int({ value: 3, min: 0, max: 8 }) },
  states: {
    table: {
      view: stack({
        id: "root", padding: space(4), gap: space(3),
        children: [
          text({ id: "title", content: "People", variant: "heading" }),
          list({
            id: "rows", count: "rows", max: 8, gap: space(1),
            item: (i) => row({ id: `row-${i}`, gap: space(4), align: "center", children: [
              text({ id: `name-${i}`, content: people[i], cols: 6 }),
              button({ id: `del-${i}`, label: "Delete", onPress: "del" }),
            ] }),
            empty: text({ id: "none", content: "Nobody here yet", cols: 16, color: color("text") }),
          }),
          button({ id: "add", label: "Add", onPress: "add" }),
        ],
      }),
      on: {
        add: { to: "table", set: { rows: "+1" } },
        del: { to: "table", set: { rows: "-1" } },
      },
    },
  },
});
