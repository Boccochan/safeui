// `set` on plain string keys (SUI-SPEC-M-SET-STRING): Send clears the input, Reset clears every field,
// and the power toggle is driven by the machine instead of leaving it to the host.
const composer = machine({
  id: "message-composer",
  initial: "typing",
  context: { draft: "", name: "Yasuhiro", power: "on", last: "" },
  states: {
    typing: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Message", variant: "heading" }),
        input({ id: "name", placeholder: "Your name", cols: 20, bind: "name", onInput: "edit" }),
        input({ id: "draft", placeholder: "Say something", cols: 20, bind: "draft", onInput: "edit" }),
        text({ id: "sent", content: "Last message sent", variant: "caption", color: color("text"), when: { key: "last", is: "nonempty" } }),
        toggle({ id: "power", label: "Notifications", bind: "power", onToggle: "flip" }),
        row({ id: "actions", gap: space(3), children: [
          button({ id: "send", label: "Send", onPress: "send", background: color("primary"), color: color("white"), when: { key: "draft", is: "nonempty" } }),
          button({ id: "quiet", label: "Mute", onPress: "mute", arg: "off" }),
          button({ id: "reset", label: "Reset", onPress: "reset" }),
        ] }),
      ] }),
      on: {
        edit: "typing",
        flip: "typing",
        send: { to: "typing", set: { draft: "", last: "yes" } },
        mute: { to: "typing", set: { power: "$arg" } },
        reset: { to: "typing", set: { draft: "", name: "", last: "", power: "on" } },
      },
    },
  },
});
