// App 12: smart-home thermostat. Temperature +/- (int), mode select, power toggle, schedule list.
const thermostat = machine({
  id: "thermostat",
  initial: "on",
  context: { temp: int({ value: 21, min: 16, max: 30 }), mode: "Heat", power: "on" },
  states: {
    on: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), align: "center", children: [
        row({ id: "head", fill: true, justify: "between", align: "center", gap: space(2), children: [
          text({ id: "title", content: "Living room", variant: "heading" }),
          toggle({ id: "power", label: "Power", bind: "power", onToggle: "power" }),
        ] }),
        text({ id: "temp", content: [val({ key: "temp" }), " C"], variant: "heading", cols: 5 }),
        row({ id: "adjust", gap: space(4), children: [
          button({ id: "down", label: "-", onPress: "down" }),
          button({ id: "up", label: "+", onPress: "up", background: color("primary"), color: color("white") }),
        ] }),
        select({ id: "mode", options: ["Heat", "Cool", "Auto"], bind: "mode", onSelect: "mode" }),
        stack({ id: "sched", fill: true, gap: space(1), padding: space(3), background: color("surface"), radius: radius(2), children: [
          text({ id: "s1", content: "06:30  Warm up  22 C", variant: "caption", color: color("text") }),
          text({ id: "s2", content: "22:00  Night    18 C", variant: "caption", color: color("text") }),
        ] }),
      ] }),
      on: { up: { to: "on", set: { temp: "+1" } }, down: { to: "on", set: { temp: "-1" } }, mode: "on", power: "on" },
    },
  },
});
