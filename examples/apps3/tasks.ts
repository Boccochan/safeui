// A list the user can reorder by dragging rows. `reorder` lowers into things the checker already proves: one int key per
// row (its position, all different), derived pixel positions, draggable shapes that snap to whole rows, and one reducer
// that moves the dragged row to where it was dropped and shifts the others. The checker runs that reducer over every
// combination of positions and every dragged row, and requires the result to stay a permutation.
const rows = reorder({ id: "tasks", labels: ["Write", "Test", "Ship"], width: 160, rowHeight: 32 }, "list");

const tasks = machine({
  id: "tasks",
  initial: "list",
  context: { ...rows.context },
  derived: { ...rows.derived },
  scenarios: [
    {
      name: "drag the first task to the end, then the last to the front",
      steps: [
        { expect: { ctx: { "tasks-0": "0", "tasks-1": "1", "tasks-2": "2" } } },
        { press: "tasks-grab", arg: "0" },
        { input: { "tasks-0": "2" } },
        { press: "tasks-moved" },
        { expect: { ctx: { "tasks-0": "2", "tasks-1": "0", "tasks-2": "1" } } },
        { press: "tasks-grab", arg: "0" },
        { input: { "tasks-0": "0" } },
        { press: "tasks-moved" },
        { expect: { ctx: { "tasks-0": "0", "tasks-1": "1", "tasks-2": "2" } } },
        { press: "tasks-grab", arg: "1" },
        { input: { "tasks-1": "1" } },
        { press: "tasks-moved" },
        { expect: { ctx: { "tasks-0": "0", "tasks-1": "1", "tasks-2": "2" } } },
      ],
    },
  ],
  states: {
    list: {
      view: stack({
        id: "root", padding: space(4), gap: space(2),
        children: [
          text({ id: "title", content: "Tasks", variant: "heading", cols: 12 }),
          canvas({ id: "tasks-canvas", width: 160, height: rows.height, label: "Task list", children: rows.shapes }),
        ],
      }),
      on: { ...rows.on },
    },
  },
});
