// A tiny design tool (think Figma, small): a canvas with three shapes you can drag, select, nudge, recolour, resize, hide
// and reset. The checker proves from the declared ranges that no shape can ever leave the canvas, whatever you drag or type.
const W = 280;
const H = 260;

// ids: a = Card (rectangle, resizable), b = Dot (ellipse), c = Title (label)
const SHAPES = [
  { id: "a", name: "Card", x: "ax", y: "ay", w: "aw", h: "ah", fillKey: "ca", x0: 20, y0: 20, maxX: 160, maxY: 160 },
  { id: "b", name: "Dot", x: "bx", y: "by", w: 40, h: 40, fillKey: "cb", x0: 200, y0: 120, maxX: 240, maxY: 220 },
  { id: "c", name: "Title", x: "cx", y: "cy", w: 80, h: 24, fillKey: null, x0: 40, y0: 150, maxX: 200, maxY: 236 },
];
const key = (k) => ({ key: k });
const dim = (d) => (typeof d === "string" ? key(d) : d);

const canvasShapes = SHAPES.flatMap((s) => [
  shape({
    id: `shape-${s.id}`, form: s.id === "b" ? "ellipse" : "rect", x: key(s.x), y: key(s.y), w: dim(s.w), h: dim(s.h),
    ...(s.fillKey ? { fillBy: key(s.fillKey) } : { fill: "text" }),
    label: s.id === "c" ? "Hello" : s.name, onPress: "pick", arg: s.id, draggable: true, onMoved: "moved",
    when: { key: `v${s.id}`, is: "nonempty" },
  }),
  // a small handle at the top-left corner marks the selection
  shape({
    id: `handle-${s.id}`, x: key(s.x), y: key(s.y), w: 8, h: 8, fill: "warning",
    when: { all: [{ key: `v${s.id}`, is: "nonempty" }, { key: "selected", is: "equals", value: s.id }] },
  }),
]);

const on = (id, nodeChildren) => nodeChildren;
const forSelected = (build) =>
  SHAPES.map((s, i) => ({ ...(i < SHAPES.length - 1 ? { if: { key: "selected", is: "equals", value: s.id } } : { if: { key: "selected", is: "equals", value: s.id } }), to: "edit", set: build(s) }))
    .concat([{ to: "edit" }]);
const nudge = (axis, delta) =>
  forSelected((s) =>
    axis === "x"
      ? { [s.x]: fn((cur) => Math.max(0, Math.min(s.maxX, cur + delta))) }
      : { [s.y]: fn((cur) => Math.max(0, Math.min(s.maxY, cur + delta))) });

const layerButtons = SHAPES.flatMap((s) => [
  button({ id: `layer-${s.id}`, label: s.name, onPress: "pick", arg: s.id, compact: true, when: { key: "selected", is: "notEquals", value: s.id } }),
  button({ id: `layer-${s.id}-on`, label: s.name, onPress: "pick", arg: s.id, compact: true, background: color("primary"), color: color("white"), when: { key: "selected", is: "equals", value: s.id } }),
]);

const props = (s) => {
  const when = { all: [{ key: "selected", is: "equals", value: s.id }, { key: `v${s.id}`, is: "nonempty" }] };
  const field = (k, label) => row({ id: `row-${k}`, gap: space(2), align: "center", when, children: [text({ id: `lbl-${k}`, content: label, cols: 8 }), input({ id: `in-${k}`, label, bind: k, onInput: "edit", cols: 5 })] });
  return [
    field(s.x, "X"),
    field(s.y, "Y"),
    ...(typeof s.w === "string" ? [field(s.w, "Width"), field(s.h, "Height")] : []),
    ...(s.fillKey ? [select({ id: `fill-${s.id}`, options: ["primary", "danger", "success"], bind: s.fillKey, onSelect: "edit", when })] : []),
  ];
};

const designer = machine({
  id: "designer",
  initial: "edit",
  context: {
    selected: t.choice({ value: "none", options: ["none", "a", "b", "c"] }),
    ax: t.int({ value: 20, min: 0, max: 160 }), ay: t.int({ value: 20, min: 0, max: 160 }),
    aw: t.int({ value: 100, min: 40, max: 120 }), ah: t.int({ value: 70, min: 20, max: 100 }),
    bx: t.int({ value: 200, min: 0, max: 240 }), by: t.int({ value: 120, min: 0, max: 220 }),
    cx: t.int({ value: 40, min: 0, max: 200 }), cy: t.int({ value: 150, min: 0, max: 236 }),
    ca: t.choice({ value: "primary", options: ["primary", "danger", "success"] }),
    cb: t.choice({ value: "danger", options: ["primary", "danger", "success"] }),
    va: "on", vb: "on", vc: "on",
  },
  scenarios: [
    {
      name: "select the card, nudge it, recolour it",
      steps: [
        { expect: { ctx: { selected: "none" }, hidden: ["handle-a", "row-ax"] } },
        { press: "pick", arg: "a" },
        { expect: { ctx: { selected: "a" }, visible: ["handle-a", "row-ax", "fill-a", "layer-a-on"], hidden: ["handle-b", "row-bx"] } },
        { press: "right" }, { press: "right" }, { press: "down" },
        { expect: { ctx: { ax: "40", ay: "30" } } },
        { press: "edit" },
      ],
    },
    {
      name: "a shape cannot be nudged out of the canvas",
      steps: [
        { press: "pick", arg: "b" },
        { press: "right" }, { press: "right" }, { press: "right" }, { press: "right" }, { press: "right" },
        { expect: { ctx: { bx: "240" } } },
        { press: "left" }, { press: "left" },
        { expect: { ctx: { bx: "220" } } },
      ],
    },
    {
      name: "hide the title and bring everything back",
      steps: [
        { press: "pick", arg: "c" },
        { press: "del" },
        { expect: { ctx: { vc: "", selected: "none" }, hidden: ["shape-c", "handle-c"] } },
        { press: "restore" },
        { expect: { ctx: { vc: "on" }, visible: ["shape-c"] } },
      ],
    },
    {
      name: "reset puts the selected shape back",
      steps: [
        { press: "pick", arg: "a" },
        { press: "right" }, { press: "down" },
        { press: "reset" },
        { expect: { ctx: { ax: "20", ay: "20" } } },
      ],
    },
  ],
  states: {
    edit: {
      view: stack({
        id: "root", padding: space(4), gap: space(2),
        children: [
          text({ id: "title", content: "Designer", variant: "heading", cols: 12 }),
          canvas({ id: "canvas", width: W, height: H, label: "Design canvas", children: canvasShapes }),
          row({ id: "layers", gap: space(1), children: layerButtons }),
          row({
            id: "tools", gap: space(1),
            children: [
              button({ id: "left", label: "<", onPress: "left", compact: true }),
              button({ id: "right", label: ">", onPress: "right", compact: true }),
              button({ id: "up", label: "^", onPress: "up", compact: true }),
              button({ id: "down", label: "v", onPress: "down", compact: true }),
            ],
          }),
          row({
            id: "tools2", gap: space(1),
            children: [
              button({ id: "reset", label: "Reset", onPress: "reset", compact: true }),
              button({ id: "del", label: "Hide", onPress: "del", compact: true }),
              button({ id: "restore", label: "Show all", onPress: "restore", compact: true }),
            ],
          }),
          ...SHAPES.flatMap(props),
        ],
      }),
      on: {
        pick: { to: "edit", set: { selected: "$arg" } },
        moved: "edit",
        edit: "edit",
        left: nudge("x", -10),
        right: nudge("x", 10),
        up: nudge("y", -10),
        down: nudge("y", 10),
        reset: forSelected((s) => ({ [s.x]: s.x0, [s.y]: s.y0 })),
        del: forSelected((s) => ({ [`v${s.id}`]: "", selected: "none" })),
        restore: { to: "edit", set: { va: "on", vb: "on", vc: "on" } },
      },
    },
  },
});
