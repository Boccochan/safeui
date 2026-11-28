// Screens built with pure helper functions, template literals and .map: the checker evaluates them
// statically (SUI-SPEC-M-HELPERS) instead of asking for duplicated literals.
const projects = [
  { name: "Project Alpha", id: "alpha" },
  { name: "Project Beta", id: "beta" },
  { name: "Project Gamma", id: "gamma" },
];

function projectRow(p, n) {
  return row({
    id: `row-${p.id}`,
    gap: space(4),
    align: "center",
    children: [
      text({ id: `name-${n + 1}`, content: p.name, cols: 14 }),
      button({ id: `delete-${p.id}`, label: "Delete", onPress: "ask" }),
    ],
  });
}

const heading = (title) => text({ id: "heading", content: title, variant: "heading" });

const list = () =>
  stack({
    id: "root",
    padding: space(4),
    gap: space(3),
    children: [heading("Projects"), ...projects.map(projectRow)],
  });

const helpers = machine({
  id: "helpers",
  initial: "list",
  states: {
    list: { view: list(), on: { ask: "list" } },
  },
});
