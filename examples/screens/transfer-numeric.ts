// A numeric amount input edits an int; errors compare it with the balance and combine conditions with
// all/any/not (SUI-SPEC-M-WHEN-LOGIC).
const transfer = machine({
  id: "transfer-numeric",
  initial: "form",
  context: {
    amount: int({ value: 0, min: 0, max: 9999 }),
    balance: int({ value: 1240, min: 0, max: 9999 }),
    to: "",
  },
  states: {
    form: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [
        row({ id: "head", fill: true, justify: "between", align: "center", gap: space(2), children: [
          text({ id: "title", content: "Send money", variant: "heading" }),
          text({ id: "bal", content: ["Balance $", val({ key: "balance" })], variant: "caption", color: color("text"), cols: 14 }),
        ] }),
        input({ id: "to", placeholder: "Recipient", cols: 24, bind: "to", onInput: "edit" }),
        input({ id: "amount", placeholder: "Amount", cols: 12, bind: "amount", onInput: "edit" }),
        text({ id: "over", content: "More than your balance", variant: "caption", color: color("danger"), when: { key: "amount", is: "above", than: "balance" } }),
        text({ id: "zero", content: "Enter an amount", variant: "caption", color: color("danger"), when: { key: "amount", is: "atMost", n: 0 } }),
        button({
          id: "send", label: "Send", onPress: "send", background: color("primary"), color: color("white"),
          when: { all: [
            { key: "amount", is: "atLeast", n: 1 },
            { key: "amount", is: "notAbove", than: "balance" },
            { any: [{ key: "to", is: "nonempty" }, { not: { key: "to", is: "empty" } }] },
          ] },
        }),
      ] }),
      on: { edit: "form", send: "form" },
    },
  },
});
