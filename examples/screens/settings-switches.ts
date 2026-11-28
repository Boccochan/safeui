// Button labels that follow a value (SUI-SPEC-M-BUTTON-LABEL): each row's button says On or Off by its
// choice, in one fixed-width box, so the rows need no `when` pairs and the layout stays static.
const row_ = (id, label, key, ev) =>
  row({ id, fill: true, justify: "between", align: "center", gap: space(2), children: [
    text({ id: `${id}-l`, content: label, cols: 14 }),
    button({ id: `${id}-b`, label: [val({ key, map: { off: "Off", on: "On" } })], cols: 3, onPress: ev, background: color("surface") }),
  ] });
const flag = (v) => choice({ value: v, options: ["off", "on"] });
const settings = machine({
  id: "settings-switches",
  initial: "main",
  context: { mail: flag("on"), sound: flag("off"), dark: flag("off"), sync: flag("on") },
  states: {
    main: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Settings", variant: "heading" }),
        row_("r1", "Notifications", "mail", "t-mail"),
        row_("r2", "Sound", "sound", "t-sound"),
        row_("r3", "Dark mode", "dark", "t-dark"),
        row_("r4", "Auto sync", "sync", "t-sync"),
      ] }),
      on: {
        "t-mail": [{ if: { key: "mail", is: "equals", value: "on" }, to: "main", set: { mail: "off" } }, { to: "main", set: { mail: "on" } }],
        "t-sound": [{ if: { key: "sound", is: "equals", value: "on" }, to: "main", set: { sound: "off" } }, { to: "main", set: { sound: "on" } }],
        "t-dark": [{ if: { key: "dark", is: "equals", value: "on" }, to: "main", set: { dark: "off" } }, { to: "main", set: { dark: "on" } }],
        "t-sync": [{ if: { key: "sync", is: "equals", value: "on" }, to: "main", set: { sync: "off" } }, { to: "main", set: { sync: "on" } }],
      },
    },
  },
});
