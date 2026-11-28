// An enum in context (SUI-SPEC-M-CHOICE): buttons set it with their arg, a select shares it, text shows
// it. Every option is checked against the fixed `cols` box.
const days = ["Mon", "Tue", "Wed", "Thu", "Fri"];
const picker = machine({
  id: "day-picker",
  initial: "main",
  context: { day: choice({ value: "Mon", options: days }) },
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "shown", content: ["Selected: ", val({ key: "day" })], variant: "heading", cols: 13 }),
        row({ id: "days", gap: space(1), children: days.map((d) => button({ id: `d-${d}`, label: d, onPress: "pick", arg: d })) }),
        select({ id: "quick", options: ["Mon", "Fri"], bind: "day", onSelect: "quick" }),
        button({ id: "reset", label: "Reset", onPress: "reset" }),
      ] }),
      on: {
        pick: { to: "main", set: { day: "$arg" } },
        quick: "main",
        reset: { to: "main", set: { day: "Mon" } },
      },
    },
  },
});
