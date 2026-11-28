// App 7: photo gallery. Thumbnail grid, tap to open a lightbox modal, prev/next, count.
// There is no image component: thumbnails are coloured tiles with a caption.
const tile = (n, bg) =>
  button({ id: `t${n}`, label: `Photo ${n}`, onPress: "open", arg: n, background: bg, color: color("white") });
const grid = (extra) =>
  stack({ id: "root", fill: true, padding: space(3), gap: space(2), children: [
    row({ id: "head", fill: true, justify: "between", align: "center", gap: space(2), children: [
      text({ id: "title", content: "Holiday", variant: "heading" }),
      text({ id: "count", content: "6 photos", variant: "caption", color: color("text") }),
    ] }),
    row({ id: "r1", gap: space(1), children: [tile(1, color("primary")), tile(2, color("success")), tile(3, color("warning"))] }),
    row({ id: "r2", gap: space(1), children: [tile(4, color("danger")), tile(5, color("primary")), tile(6, color("success"))] }),
    ...extra,
  ] });
const gallery = machine({
  id: "gallery",
  initial: "grid",
  context: { cur: int({ value: 1, min: 1, max: 6 }) },
  states: {
    grid: { view: grid([]), on: { open: { to: "box", set: { cur: "$arg" } } } },
    box: {
      view: grid([
        layer({ id: "lightbox", layer: "modal", place: "center", scrim: true, padding: space(4), gap: space(3), background: color("white"), border: color("text"), children: [
          text({ id: "lb-t", content: ["Photo ", val({ key: "cur" }), " of 6"], variant: "heading", cols: 14 }),
          progress({ id: "lb-p", bind: "cur", max: 6, cols: 24 }),
          row({ id: "lb-a", gap: space(3), children: [
            button({ id: "prev", label: "<", onPress: "prev", when: { key: "cur", is: "atLeast", n: 2 } }),
            button({ id: "close", label: "Close", onPress: "close" }),
            button({ id: "next", label: ">", onPress: "next", when: { key: "cur", is: "atMost", n: 5 } }),
          ] }),
        ] }),
      ]),
      on: { prev: { to: "box", set: { cur: "-1" } }, next: { to: "box", set: { cur: "+1" } }, close: "grid", open: "box" },
    },
  },
});
