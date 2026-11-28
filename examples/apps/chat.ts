// App 3: chat. Bubbles left/right, composer pinned to the bottom, unread badge, sending/failed states.
// GAP (written naturally): the composer should sit at the bottom edge; there is no way to pin or fill height.
const bubble = (id, who, msg, mine) =>
  row({ id, fill: true, justify: mine ? "end" : "start", gap: space(0), children: [
    stack({ id: `${id}-b`, gap: space(1), padding: space(2), radius: radius(2), background: mine ? color("primary") : color("surface"), children: [
      text({ id: `${id}-m`, content: msg, color: mine ? color("white") : color("text"), cols: 20, wrap: true }),
      text({ id: `${id}-w`, content: who, variant: "caption", color: mine ? color("white") : color("text") }),
    ] }),
  ] });

const screen = (status) =>
  stack({ id: "root", fill: true, padding: space(3), gap: space(2), children: [
    row({ id: "head", fill: true, justify: "between", align: "center", gap: space(2), children: [
      text({ id: "title", content: "Aiko", variant: "heading" }),
      button({ id: "unread", label: "3", onPress: "read", background: color("danger"), color: color("white"), radius: radius(4) }),
    ] }),
    bubble("m1", "Aiko 9:41", "Are we still on for lunch tomorrow?", false),
    bubble("m2", "You 9:42", "Yes! 12:30 at the usual place.", true),
    ...status,
    row({ id: "composer", fill: true, gap: space(2), align: "center", children: [
      input({ id: "msg", placeholder: "Message", cols: 18, bind: "draft", onInput: "type" }),
      button({ id: "send", label: "Send", onPress: "send", background: color("primary"), color: color("white"), when: { key: "draft", is: "nonempty" } }),
    ] }),
  ] });

const chat = machine({
  id: "chat",
  initial: "idle",
  context: { draft: "" },
  states: {
    idle: { view: screen([]), on: { type: "idle", send: "sending", read: "idle" } },
    sending: { view: screen([text({ id: "st", content: "Sending...", variant: "caption", color: color("text") })]), on: { type: "sending", sent: "idle", failed: "failed", send: "sending", read: "sending" } },
    failed: { view: screen([row({ id: "fail", gap: space(2), align: "center", children: [text({ id: "st", content: "Not delivered", variant: "caption", color: color("danger") }), button({ id: "retry", label: "Retry", onPress: "send" })] })]), on: { type: "failed", send: "sending", read: "failed" } },
  },
});
