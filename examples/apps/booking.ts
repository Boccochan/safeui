// App 9: booking. A 7-column date grid, time slot select, confirm, sold-out state.
// GAP (written naturally): a month grid needs 5 rows x 7 equal cells; days are written out by hand and
// the selected day highlight needs a state per day.
const cell = (n, sel) =>
  button({ id: `d${n}`, label: `${n}`, onPress: "pick", background: sel ? color("primary") : color("surface"), color: sel ? color("white") : color("text") });
const week = (id, a, first) =>
  row({ id, gap: space(1), children: [cell(a, first), cell(a + 1, false), cell(a + 2, false), cell(a + 3, false), cell(a + 4, false), cell(a + 5, false), cell(a + 6, false)] });
const month = (d1, d8) =>
  stack({ id: "grid", gap: space(1), children: [
    row({ id: "dow", gap: space(1), children: ["M", "T", "W", "T", "F", "S", "S"].map((d, i) => text({ id: `dow${i}`, content: d, cols: 4, variant: "caption", align: "center" })) }),
    week("w1", 1, d1),
    week("w2", 8, d8),
    week("w3", 15, false),
  ] });
const page = (d1, d8, extra) =>
  stack({ id: "root", fill: true, padding: space(3), gap: space(3), children: [
    text({ id: "title", content: "December 2026", variant: "heading" }),
    month(d1, d8),
    select({ id: "slot", options: ["10:00", "13:00", "16:00"], bind: "slot", onSelect: "slot" }),
    ...extra,
  ] });
const booking = machine({
  id: "booking",
  initial: "pick",
  context: { slot: "10:00" },
  states: {
    pick: { view: page(false, false, [text({ id: "hint", content: "Pick a day", variant: "caption", color: color("text") })]), on: { pick: "chosen", slot: "pick" } },
    chosen: { view: page(true, false, [button({ id: "book", label: "Book 1 Dec", onPress: "book", background: color("primary"), color: color("white") })]), on: { book: "pick", slot: "chosen", pick: "full" } },
    full: { view: page(false, true, [text({ id: "full", content: "Sold out. Try another day.", color: color("danger") })]), on: { pick: "chosen", slot: "full" } },
  },
});
