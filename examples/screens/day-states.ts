// Guards on the button arg narrow the invariant check (SUI-SPEC-M-GUARD-ARG-NARROW): each branch only
// receives the buttons whose arg it tests, so `day: "$arg"` provably lands inside `with: { day: ... }`.
const days = ["Mon", "Tue", "Wed"];
const pick = (d) => button({ id: `b-${d}`, label: d, onPress: "pick", arg: d });
const page = (label) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
    text({ id: "title", content: label, variant: "heading" }),
    row({ id: "days", gap: space(2), children: days.map(pick) }),
    button({ id: "clear", label: "Clear", onPress: "clear" }),
  ] });
const dayStates = machine({
  id: "day-states",
  initial: "none",
  context: { day: choice({ value: "Mon", options: days }) },
  states: {
    none: { view: page("Pick a day"), on: { pick: [
      { if: { key: "$arg", is: "equals", value: "Mon" }, to: "mon", set: { day: "$arg" } },
      { if: { key: "$arg", is: "equals", value: "Tue" }, to: "tue", set: { day: "$arg" } },
      { to: "wed", set: { day: "$arg" } },
    ], clear: "none" } },
    mon: { with: { day: "Mon" }, view: page("Monday"), on: { pick: [
      { if: { key: "$arg", is: "equals", value: "Tue" }, to: "tue", set: { day: "$arg" } },
      { if: { key: "$arg", is: "equals", value: "Wed" }, to: "wed", set: { day: "$arg" } },
      { to: "mon" },
    ], clear: "none" } },
    tue: { with: { day: "Tue" }, view: page("Tuesday"), on: { pick: [
      { if: { key: "$arg", is: "equals", value: "Mon" }, to: "mon", set: { day: "$arg" } },
      { if: { key: "$arg", is: "equals", value: "Wed" }, to: "wed", set: { day: "$arg" } },
      { to: "tue" },
    ], clear: "none" } },
    wed: { with: { day: "Wed" }, view: page("Wednesday"), on: { pick: [
      { if: { key: "$arg", is: "equals", value: "Mon" }, to: "mon", set: { day: "$arg" } },
      { if: { key: "$arg", is: "equals", value: "Tue" }, to: "tue", set: { day: "$arg" } },
      { to: "wed" },
    ], clear: "none" } },
  },
});
