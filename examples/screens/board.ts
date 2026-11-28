// Thirteen cells each shown as a button or a mark by its own `when`: 13 independent conditions are 2^13 =
// 8192 combinations, more than the exhaustive cap (4096), so they are checked by sampling
// (SUI-SPEC-M-WHEN-SAMPLED); every cell has the same box size so the variants cannot disturb each other.
const cell = (i) =>
  stack({ id: `cell${i}`, gap: space(0), children: [
    button({ id: `b${i}`, label: " ", onPress: "play", when: { key: `c${i}`, is: "empty" } }),
    button({ id: `m${i}`, label: "X", onPress: "play", background: color("primary"), color: color("white"), when: { key: `c${i}`, is: "nonempty" } }),
  ] });
const trio = (id, a) => row({ id, gap: space(1), children: [cell(a), cell(a + 1), cell(a + 2)] });
const board = machine({
  id: "board",
  initial: "main",
  context: { c0: "", c1: "", c2: "", c3: "", c4: "", c5: "", c6: "", c7: "", c8: "", c9: "", c10: "", c11: "", c12: "" },
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(2), align: "center", children: [
        text({ id: "title", content: "Board", variant: "heading" }),
        stack({ id: "grid", gap: space(1), children: [trio("r1", 0), trio("r2", 3), trio("r3", 6), trio("r4", 9), row({ id: "r5", gap: space(1), children: [cell(12)] })] }),
      ] }),
      on: { play: "main" },
    },
  },
});
