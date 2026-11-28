// A grand total over two quantities and an "N left" count over toggles (SUI-SPEC-M-VAL-SUM).
const cartTotal = machine({
  id: "cart-total",
  initial: "main",
  context: {
    beans: int({ value: 1, min: 0, max: 5 }),
    tea: int({ value: 2, min: 0, max: 5 }),
    a: "", b: "on", c: "",
  },
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        row({ id: "l1", gap: space(2), align: "center", children: [
          text({ id: "n1", content: "Beans $12", cols: 11 }),
          button({ id: "b-", label: "-", onPress: "b-" }),
          text({ id: "q1", content: [val({ key: "beans" })], cols: 2 }),
          button({ id: "b+", label: "+", onPress: "b+" }),
        ] }),
        row({ id: "l2", gap: space(2), align: "center", children: [
          text({ id: "n2", content: "Tea $8", cols: 11 }),
          button({ id: "t-", label: "-", onPress: "t-" }),
          text({ id: "q2", content: [val({ key: "tea" })], cols: 2 }),
          button({ id: "t+", label: "+", onPress: "t+" }),
        ] }),
        text({ id: "total", content: ["Total $", val({ terms: [{ key: "beans", times: 12 }, { key: "tea", times: 8 }] })], variant: "heading", cols: 10 }),
        toggle({ id: "ta", label: "Wash", bind: "a", onToggle: "fa" }),
        toggle({ id: "tb", label: "Dry", bind: "b", onToggle: "fb" }),
        toggle({ id: "tc", label: "Fold", bind: "c", onToggle: "fc" }),
        text({ id: "left", content: [val({ count: ["a", "b", "c"], is: "empty" }), " tasks left"], variant: "caption", color: color("text"), cols: 12 }),
      ] }),
      on: {
        "b-": { to: "main", set: { beans: "-1" } },
        "b+": { to: "main", set: { beans: "+1" } },
        "t-": { to: "main", set: { tea: "-1" } },
        "t+": { to: "main", set: { tea: "+1" } },
        fa: "main", fb: "main", fc: "main",
      },
    },
  },
});
