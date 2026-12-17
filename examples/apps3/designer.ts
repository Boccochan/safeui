// A small design tool (think Figma, small). Everything below is the library's ordinary vocabulary:
//  - a canvas with a zoomable, pannable window onto a bigger content area;
//  - shapes you drag (snapping to a 10px grid), select, nudge, resize with a corner handle, recolour, retitle, hide;
//  - a group (a badge made of two shapes that moves as one) and a dynamic row of stars;
//  - undo, written once as a whole-store reducer, and keyboard shortcuts (ctrl+z, arrows, Delete, ctrl+0/=/-).
// The checker proves from the declared ranges that no shape can ever leave the content area, whatever you drag or type,
// and runs every reducer over its whole domain.
const G = 10; // px per grid step
const CW = 400; // content size
const CH = 300;

// The grid positions (and sizes) are small ints; the pixel values the canvas draws are derived from them.
const SHAPES = [
  { id: "a", name: "Card", x: ["ax", 0, 26, 2], y: ["ay", 0, 20, 2], w: ["aw", 4, 10, 10], h: ["ah", 2, 8, 7] },
  { id: "b", name: "Dot", x: ["bx", 0, 36, 20], y: ["by", 0, 26, 12], w: 40, h: 40 },
  { id: "c", name: "Title", x: ["cx", 0, 30, 4], y: ["cy", 0, 27, 15], w: 100, h: 24 },
  { id: "g", name: "Badge", x: ["gx", 0, 34, 25], y: ["gy", 0, 27, 3], w: 60, h: 30 },
];
const gridKeys = SHAPES.flatMap((s) => [s.x, s.y, s.w, s.h].filter((d) => Array.isArray(d)));
const px = (k) => `p${k}`; // the derived pixel value of a grid key
const ints = Object.fromEntries(gridKeys.map(([k, lo, hi, v]) => [k, t.int({ value: v, min: lo, max: hi })]));
const prevInts = Object.fromEntries(SHAPES.flatMap((s) => [[`u${s.x[0]}`, t.int({ value: s.x[3], min: s.x[1], max: s.x[2] })], [`u${s.y[0]}`, t.int({ value: s.y[3], min: s.y[1], max: s.y[2] })]]));
const derivedPx = Object.fromEntries(
  gridKeys.map(([k, lo, hi]) => [px(k), t.derive({ from: [k], min: lo * G, max: hi * G, fn: fn((c) => c[k] * G) })]),
);
// the resize handle sits on the card's bottom-right corner: its position follows the card's grid values
derivedPx.hx = t.derive({ from: ["ax", "aw"], min: (0 + 4) * G - 6, max: (26 + 10) * G - 6, fn: fn((c) => (c.ax + c.aw) * G - 6) });
derivedPx.hy = t.derive({ from: ["ay", "ah"], min: (0 + 2) * G - 6, max: (20 + 8) * G - 6, fn: fn((c) => (c.ay + c.ah) * G - 6) });

const key = (k) => ({ key: k });
const dim = (d) => (Array.isArray(d) ? key(px(d[0])) : d);
const grab = { onPress: "pick", onGrab: "grab", onMoved: "moved" };
const seen = (s) => ({ key: `v${s.id}`, is: "nonempty" });

const marker = (s) =>
  shape({ id: `handle-${s.id}`, x: dim(s.x), y: dim(s.y), w: 8, h: 8, fill: "warning", when: { all: [seen(s), { key: "selected", is: "equals", value: s.id }] } });

const canvasShapes = [
  shape({
    id: "shape-a", form: "rect", x: dim(SHAPES[0].x), y: dim(SHAPES[0].y), w: dim(SHAPES[0].w), h: dim(SHAPES[0].h), fillBy: key("ca"), label: "Card",
    arg: "a", draggable: { x: "ax", y: "ay", unit: G }, ...grab, when: seen(SHAPES[0]),
  }),
  marker(SHAPES[0]),
  // the corner handle drags the card's width and height (not its own position)
  shape({
    id: "resize-a", x: key("hx"), y: key("hy"), w: 12, h: 12, fill: "text", draggable: { x: "aw", y: "ah", unit: G }, onMoved: "moved",
    when: { all: [seen(SHAPES[0]), { key: "selected", is: "equals", value: "a" }] },
  }),
  shape({ id: "shape-b", form: "ellipse", x: dim(SHAPES[1].x), y: dim(SHAPES[1].y), w: 40, h: 40, fillBy: key("cb"), label: "Dot", arg: "b", draggable: { x: "bx", y: "by", unit: G }, ...grab, when: seen(SHAPES[1]) }),
  marker(SHAPES[1]),
  // a text shape whose words come from the context
  shape({ id: "shape-c", form: "label", x: dim(SHAPES[2].x), y: dim(SHAPES[2].y), w: 100, h: 24, fill: "text", label: [val({ key: "ttl" })], arg: "c", draggable: { x: "cx", y: "cy", unit: G }, ...grab, when: seen(SHAPES[2]) }),
  marker(SHAPES[2]),
  // a group: two shapes that move as one, positions relative to the group
  shape({
    id: "shape-g", form: "group", x: dim(SHAPES[3].x), y: dim(SHAPES[3].y), w: 60, h: 30, fill: "success", arg: "g", draggable: { x: "gx", y: "gy", unit: G }, ...grab, when: seen(SHAPES[3]),
    children: [shape({ id: "badge-bar", x: 4, y: 4, w: 52, h: 8, fill: "white" }), shape({ id: "badge-dot", form: "ellipse", x: 40, y: 16, w: 12, h: 12, fill: "warning" })],
  }),
  marker(SHAPES[3]),
  // a dynamic row of stars: as many as `stars` says
  ...each({ count: "stars", max: 4, item: (i) => shape({ id: `star-${i}`, form: "ellipse", x: 8 + i * 24, y: 8, w: 16, h: 16, fill: "warning" }) }),
];

// ---- behaviour -------------------------------------------------------------------------------------------------------
const pick = (s) => ({ if: { key: "selected", is: "equals", value: s.id } });
const branches = (build) => [...SHAPES.map((s) => ({ ...pick(s), to: "edit", ...build(s) })), { to: "edit" }];
// what undo restores: the position before the last grab, nudge or reset
const record = (s) => ({ update: { reads: [s.x[0], s.y[0]], writes: [`u${s.x[0]}`, `u${s.y[0]}`], fn: fn((c) => ({ [`u${s.x[0]}`]: c[s.x[0]], [`u${s.y[0]}`]: c[s.y[0]] })) } });
const restore = (s) => ({ update: { reads: [`u${s.x[0]}`, `u${s.y[0]}`], writes: [s.x[0], s.y[0]], fn: fn((c) => ({ [s.x[0]]: c[`u${s.x[0]}`], [s.y[0]]: c[`u${s.y[0]}`] })) } });
const step = (axis, d) => branches((s) => {
  const [k, lo, hi] = axis === "x" ? s.x : s.y;
  return { set: { [k]: fn((cur) => Math.max(lo, Math.min(hi, cur + d))) }, ...record(s) };
});
const bounded = (k, lo, hi, d) => ({ to: "edit", set: { [k]: fn((cur) => Math.max(lo, Math.min(hi, cur + d))) } });

const properties = (s) => {
  const when = { all: [{ key: "selected", is: "equals", value: s.id }, seen(s)] };
  const field = (k, label) => row({ id: `row-${k}`, gap: space(2), align: "center", when, children: [text({ id: `lbl-${k}`, content: label, cols: 8 }), input({ id: `in-${k}`, label, bind: k, onInput: "edit", cols: 4 })] });
  return [
    field(s.x[0], "X"),
    field(s.y[0], "Y"),
    ...(Array.isArray(s.w) ? [field(s.w[0], "Width"), field(s.h[0], "Height")] : []),
    ...(s.id === "c" ? [row({ id: "row-ttl", gap: space(2), align: "center", when, children: [text({ id: "lbl-ttl", content: "Text", cols: 8 }), input({ id: "in-ttl", label: "Title text", bind: "ttl", onInput: "edit", cols: 10 })] })] : []),
    ...(s.id === "a" ? [select({ id: "fill-a", options: ["primary", "danger", "success"], bind: "ca", onSelect: "edit", when })] : []),
    ...(s.id === "b" ? [select({ id: "fill-b", options: ["primary", "danger", "success"], bind: "cb", onSelect: "edit", when })] : []),
  ];
};

const designer = machine({
  id: "designer",
  initial: "edit",
  context: {
    selected: t.choice({ value: "none", options: ["none", "a", "b", "c", "g"] }),
    ...ints,
    ...prevInts,
    zoom: t.int({ value: 100, min: 25, max: 200 }),
    panx: t.int({ value: 0, min: 0, max: CW }),
    pany: t.int({ value: 0, min: 0, max: CH }),
    stars: t.int({ value: 2, min: 0, max: 4 }),
    ttl: t.text({ value: "Hello", maxLen: 12 }),
    ca: t.choice({ value: "primary", options: ["primary", "danger", "success"] }),
    cb: t.choice({ value: "danger", options: ["primary", "danger", "success"] }),
    va: "on", vb: "on", vc: "on", vg: "on",
    saved: t.choice({ value: "ok", options: ["ok", "failed"] }),
  },
  derived: derivedPx,
  // the layout, colours, title and zoom survive a reload. Version 1 stored the zoom as a factor (1.5); version 2 as a percent.
  storage: {
    name: "designer",
    version: 2,
    keys: [...gridKeys.map(([k]) => k), "zoom", "stars", "ttl", "ca", "cb"],
    status: "saved",
    migrate: [{ from: 1, samples: [{ zoom: 1.5, ttl: "Old" }, { zoom: 0.5 }, { ttl: "Only a title" }], fn: fn((old) => ({ ...(typeof old.zoom === "number" ? { zoom: Math.max(25, Math.min(200, Math.round(old.zoom * 100))) } : {}), ...(typeof old.ttl === "string" ? { ttl: old.ttl.slice(0, 12) } : {}) })) }],
  },
  scenarios: [
    {
      name: "select the card, nudge it, undo the nudge",
      steps: [
        { expect: { ctx: { selected: "none", pax: "20" }, hidden: ["handle-a", "row-ax", "resize-a"] } },
        { press: "pick", arg: "a" },
        { expect: { ctx: { selected: "a" }, visible: ["handle-a", "resize-a", "row-ax", "fill-a", "layer-a-on"], hidden: ["handle-b", "row-bx"] } },
        { press: "right" }, { press: "right" }, { press: "down" },
        { expect: { ctx: { ax: "4", ay: "3", pax: "40", pay: "30", hx: "134" } } },
        { press: "undo" },
        { expect: { ctx: { ax: "4", ay: "2" } } },
      ],
    },
    {
      name: "shortcuts: arrows nudge, ctrl+z undoes, ctrl+= zooms, Delete hides",
      steps: [
        { press: "pick", arg: "b" },
        { key: "ArrowRight" }, { key: "ArrowRight" },
        { expect: { ctx: { bx: "22" } } },
        { key: "ctrl+z" },
        { expect: { ctx: { bx: "21" } } },
        { key: "ctrl+=" },
        { expect: { ctx: { zoom: "125" } } },
        { key: "ctrl+0" },
        { expect: { ctx: { zoom: "100" } } },
        { key: "Delete" },
        { expect: { ctx: { vb: "", selected: "none" }, hidden: ["shape-b"] } },
        { press: "restore" },
        { expect: { visible: ["shape-b"] } },
      ],
    },
    {
      name: "a drag is undoable and the card cannot be resized past its limits",
      steps: [
        { press: "grab", arg: "a" },
        { press: "moved" },
        { press: "pick", arg: "a" },
        { press: "right" },
        { press: "undo" },
        { expect: { ctx: { ax: "2" } } },
        { press: "wider" }, { press: "wider" }, { press: "wider" }, { press: "wider" },
        { expect: { ctx: { aw: "10" } } },
      ],
    },
    {
      name: "the work survives a reload, old data is migrated, bad data is ignored, a full disk is reported",
      steps: [
        { press: "pick", arg: "b" }, { press: "right" }, { press: "right" },
        { key: "ctrl+=" },
        { press: "more-stars" },
        { reload: "stored" },
        { expect: { ctx: { bx: "22", zoom: "125", stars: "3", selected: "none", saved: "ok" } } },
        { reload: "empty" },
        { expect: { ctx: { bx: "20", zoom: "100", stars: "2" } } },
        { reload: { version: 1, values: { zoom: 1.5, ttl: "Old" } } },
        { expect: { ctx: { zoom: "150", ttl: "Old", bx: "20" } } },
        { reload: { version: 2, values: { zoom: 9999, bx: 7, ttl: "a title that is far too long" } } },
        { expect: { ctx: { zoom: "100", bx: "7", ttl: "Hello" } } },
        { reload: "corrupt" },
        { expect: { ctx: { zoom: "100", bx: "20" } } },
        { reload: "full" },
        { press: "more-stars" },
        { expect: { ctx: { saved: "failed" }, visible: ["not-saved"] } },
      ],
    },
    {
      name: "rename and copy",
      steps: [
        { press: "rename" },
        { expect: { ctx: { selected: "c" }, focus: "in-ttl", visible: ["in-ttl"] } },
        { press: "copy-title" },
        { expect: { copied: "Hello" } },
      ],
    },
    {
      name: "stars and the group",
      steps: [
        { expect: { visible: ["star-0", "star-1", "badge-bar"], hidden: ["star-2"] } },
        { press: "more-stars" }, { press: "more-stars" }, { press: "more-stars" },
        { expect: { ctx: { stars: "4" }, visible: ["star-3"] } },
        { press: "fewer-stars" },
        { expect: { hidden: ["star-3"] } },
      ],
    },
  ],
  states: {
    edit: {
      view: stack({
        id: "root", padding: space(4), gap: space(2),
        children: [
          text({ id: "title", content: "Designer", variant: "heading", cols: 12 }),
          canvas({
            id: "canvas", width: 280, height: 260, contentWidth: CW, contentHeight: CH, label: "Design canvas",
            zoom: key("zoom"), panX: key("panx"), panY: key("pany"), children: canvasShapes,
          }),
          text({ id: "zoom-label", content: ["Zoom ", val({ key: "zoom" }), "%"], cols: 10, variant: "caption" }),
          text({ id: "not-saved", content: "Could not save your work", cols: 26, color: color("danger"), variant: "caption", when: { key: "saved", is: "equals", value: "failed" } }),
          row({
            id: "layers", gap: space(1),
            children: SHAPES.flatMap((s) => [
              button({ id: `layer-${s.id}`, label: s.name, onPress: "pick", arg: s.id, size: "compact", when: { key: "selected", is: "notEquals", value: s.id } }),
              button({ id: `layer-${s.id}-on`, label: s.name, onPress: "pick", arg: s.id, size: "compact", background: color("primary"), color: color("white"), when: { key: "selected", is: "equals", value: s.id } }),
            ]),
          }),
          row({
            id: "tools", gap: space(1),
            children: [
              button({ id: "left", label: "<", onPress: "left", size: "compact" }),
              button({ id: "right", label: ">", onPress: "right", size: "compact" }),
              button({ id: "up", label: "^", onPress: "up", size: "compact" }),
              button({ id: "down", label: "v", onPress: "down", size: "compact" }),
              button({ id: "undo", label: "Undo", onPress: "undo", size: "compact" }),
              button({ id: "reset", label: "Reset", onPress: "reset", size: "compact" }),
            ],
          }),
          row({
            id: "tools2", gap: space(1),
            children: [
              button({ id: "del", label: "Hide", onPress: "del", size: "compact" }),
              button({ id: "restore", label: "Show all", onPress: "restore", size: "compact" }),
              button({ id: "more-stars", label: "+*", onPress: "more-stars", size: "compact" }),
              button({ id: "fewer-stars", label: "-*", onPress: "fewer-stars", size: "compact" }),
              button({ id: "wider", label: "Wider", onPress: "wider", size: "compact" }),
            ],
          }),
          row({
            id: "text-tools", gap: space(1),
            children: [
              button({ id: "rename", label: "Rename", onPress: "rename", size: "compact" }),
              button({ id: "copy-title", label: "Copy title", onPress: "copy-title", size: "compact" }),
            ],
          }),
          row({
            id: "view", gap: space(1),
            children: [
              button({ id: "zout", label: "-", onPress: "zout", size: "compact" }),
              button({ id: "zin", label: "+", onPress: "zin", size: "compact" }),
              button({ id: "zreset", label: "1:1", onPress: "zreset", size: "compact" }),
              button({ id: "pan-left", label: "<", onPress: "pan-left", size: "compact" }),
              button({ id: "pan-right", label: ">", onPress: "pan-right", size: "compact" }),
              button({ id: "pan-up", label: "^", onPress: "pan-up", size: "compact" }),
              button({ id: "pan-down", label: "v", onPress: "pan-down", size: "compact" }),
            ],
          }),
          ...SHAPES.flatMap(properties),
        ],
      }),
      keys: {
        "ctrl+z": "undo", Delete: "del",
        ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down",
        "ctrl+0": "zreset", "ctrl+=": "zin", "ctrl+-": "zout",
      },
      on: {
        pick: { to: "edit", set: { selected: "$arg" } },
        // select the title and put the cursor in its field; copy the title text to the clipboard
        rename: { to: "edit", set: { selected: "c" }, focus: "in-ttl" },
        "copy-title": { to: "edit", copy: "ttl" },
        grab: branches((s) => ({ ...record(s), set: { selected: s.id } })).map((b, i) => (i < SHAPES.length ? { ...b, if: { key: "$arg", is: "equals", value: SHAPES[i].id } } : b)),
        moved: "edit",
        edit: "edit",
        left: step("x", -1), right: step("x", 1), up: step("y", -1), down: step("y", 1),
        undo: branches((s) => restore(s)),
        reset: branches((s) => ({ set: { [s.x[0]]: s.x[3], [s.y[0]]: s.y[3] }, ...record(s) })),
        del: branches((s) => ({ set: { [`v${s.id}`]: "", selected: "none" } })),
        restore: { to: "edit", set: { va: "on", vb: "on", vc: "on", vg: "on" } },
        wider: { to: "edit", set: { aw: fn((cur) => Math.min(10, cur + 1)) } },
        "more-stars": { to: "edit", set: { stars: "+1" } },
        "fewer-stars": { to: "edit", set: { stars: "-1" } },
        zin: { to: "edit", set: { zoom: fn((cur) => Math.min(200, cur + 25)) } },
        zout: { to: "edit", set: { zoom: fn((cur) => Math.max(25, cur - 25)) } },
        zreset: { to: "edit", set: { zoom: 100, panx: 0, pany: 0 } },
        "pan-left": bounded("panx", 0, CW, -40), "pan-right": bounded("panx", 0, CW, 40),
        "pan-up": bounded("pany", 0, CH, -40), "pan-down": bounded("pany", 0, CH, 40),
      },
    },
  },
});
