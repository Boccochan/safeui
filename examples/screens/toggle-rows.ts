// Computed property keys (SUI-SPEC-M-EVAL-COMPUTED-KEY): one helper builds the `set` for any row key.
const flip = (key) => [
  { if: { key, is: "equals", value: "on" }, to: "main", set: { [key]: "off" } },
  { to: "main", set: { [key]: "on" } },
];
const rows = ["mail", "sound", "dark"];
const lineFor = (key) =>
  toggle({ id: `t-${key}`, label: key, bind: key, onToggle: `t-${key}` });
const rowsMachine = machine({
  id: "toggle-rows",
  initial: "main",
  context: { mail: choice({ value: "on", options: ["off", "on"] }), sound: choice({ value: "off", options: ["off", "on"] }), dark: choice({ value: "off", options: ["off", "on"] }) },
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: rows.map(lineFor) }),
      on: { "t-mail": flip("mail"), "t-sound": flip("sound"), "t-dark": flip("dark") },
    },
  },
});
