// App 2: bank transfer. Amount input with "exceeds balance" error, confirm modal, success toast.
// GAP (written naturally): "amount > balance" compares an input string with an int; `when` has no such comparison.
const transfer = machine({
  id: "transfer",
  initial: "form",
  context: { to: "", amount: "" },
  states: {
    form: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
        row({ id: "head", fill: true, justify: "between", align: "center", gap: space(2), children: [
          text({ id: "title", content: "Send money", variant: "heading" }),
          text({ id: "bal", content: "Balance $1,240", variant: "caption", color: color("text") }),
        ] }),
        input({ id: "to", placeholder: "Recipient", cols: 24, bind: "to", onInput: "edit" }),
        input({ id: "amount", placeholder: "Amount", cols: 12, bind: "amount", onInput: "edit" }),
        text({ id: "err", content: "Enter an amount of at least 1 character", variant: "caption", color: color("danger"), when: { key: "amount", is: "empty" } }),
        button({ id: "send", label: "Send", onPress: "send", background: color("primary"), color: color("white"), when: { key: "amount", is: "nonempty" } }),
      ] }),
      on: { edit: "form", send: "confirm" },
    },
    confirm: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Send money", variant: "heading" }),
        text({ id: "hint", content: "Review the details", color: color("text") }),
        layer({ id: "dialog", layer: "modal", place: "center", scrim: true, padding: space(4), gap: space(3), background: color("white"), border: color("text"), children: [
          text({ id: "d-t", content: "Confirm transfer?", variant: "heading" }),
          row({ id: "d-actions", gap: space(3), children: [
            button({ id: "cancel", label: "Cancel", onPress: "cancel" }),
            button({ id: "ok", label: "Confirm", onPress: "ok", background: color("primary"), color: color("white") }),
          ] }),
        ] }),
      ] }),
      on: { cancel: "form", ok: "sent" },
    },
    sent: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "Done", variant: "heading" }),
        button({ id: "again", label: "New transfer", onPress: "again" }),
        layer({ id: "toast", layer: "toast", place: "bottom-end", padding: space(3), background: color("success"), children: [text({ id: "t", content: "Transfer sent", color: color("white") })] }),
      ] }),
      on: { again: "form" },
      after: { ms: 3000, to: "form" },
    },
  },
});
