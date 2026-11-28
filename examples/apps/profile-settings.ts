// App 7: settings/profile. Toggles, language select, danger zone with delete confirm modal, save toast.
const lang = select({ id: "lang", options: ["English", "日本語"], bind: "lang", onSelect: "pick" });
const base = (extra) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
    text({ id: "title", content: "Settings", variant: "heading" }),
    input({ id: "name", placeholder: "Display name", cols: 24, bind: "name", onInput: "edit" }),
    lang,
    toggle({ id: "mail", label: "Email updates", bind: "mail", onToggle: "flip-mail" }),
    toggle({ id: "dark", label: "Dark mode", bind: "dark", onToggle: "flip-dark" }),
    button({ id: "save", label: "Save changes", onPress: "save", background: color("primary"), color: color("white") }),
    stack({ id: "danger", fill: true, gap: space(2), padding: space(3), border: color("danger"), radius: radius(2), children: [
      text({ id: "d-t", content: "Danger zone", variant: "caption", color: color("danger") }),
      button({ id: "delete", label: "Delete account", onPress: "ask", background: color("danger"), color: color("white") }),
    ] }),
    ...extra,
  ] });
const settings = machine({
  id: "profile-settings",
  initial: "main",
  context: { name: "Yasuhiro", lang: "English", mail: "on", dark: "" },
  states: {
    main: { view: base([]), on: { edit: "main", pick: "main", "flip-mail": "main", "flip-dark": "main", save: "saved", ask: "confirm" } },
    saved: {
      view: base([layer({ id: "toast", layer: "toast", place: "bottom-end", padding: space(3), background: color("success"), children: [text({ id: "t", content: "Saved", color: color("white") })] })]),
      on: { edit: "main", pick: "main", "flip-mail": "main", "flip-dark": "main", save: "saved", ask: "confirm" },
      after: { ms: 2500, to: "main" },
    },
    confirm: {
      view: base([layer({ id: "dlg", layer: "modal", place: "center", scrim: true, padding: space(4), gap: space(3), background: color("white"), border: color("danger"), children: [
        text({ id: "dlg-t", content: "Delete your account?", variant: "heading" }),
        text({ id: "dlg-b", content: "This cannot be undone.", color: color("text") }),
        row({ id: "dlg-a", gap: space(3), children: [
          button({ id: "no", label: "Cancel", onPress: "cancel" }),
          button({ id: "yes", label: "Delete", onPress: "cancel", background: color("danger"), color: color("white") }),
        ] }),
      ] })]),
      on: { cancel: "main", edit: "confirm", pick: "confirm", "flip-mail": "confirm", "flip-dark": "confirm", save: "confirm", ask: "confirm" },
    },
  },
});
