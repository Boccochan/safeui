// M2 form: cross-field validation as a pure function. The checker runs `verdict` on every
// (guests, nights, room) combination (8 x 14 x 3), so every error state is known to be reachable and drawn.
const capacity = { single: 1, double: 2, suite: 4 };
const verdict = fn((c: { guests: number; nights: number; room: string }) =>
  c.guests > capacity[c.room as keyof typeof capacity]
    ? "tooManyGuests"
    : c.room === "suite" && c.nights < 2
      ? "suiteMinTwoNights"
      : "ok",
);
const note = (id: string, content: string, key: string, value: string) =>
  text({ id, content, cols: 40, color: color("danger"), variant: "caption", when: { key: "check", is: "equals", value } });
const bookingForm = machine({
  id: "booking-form",
  initial: "edit",
  context: {
    guests: t.int({ value: 1, min: 1, max: 8 }),
    nights: t.int({ value: 1, min: 1, max: 14 }),
    room: t.choice({ value: "single", options: ["single", "double", "suite"] }),
  },
  derived: {
    check: t.derive({ from: ["guests", "nights", "room"], options: ["ok", "tooManyGuests", "suiteMinTwoNights"], fn: verdict }),
  },
  states: {
    edit: {
      view: stack({
        id: "root", fill: true, padding: space(4), gap: space(3),
        children: [
          text({ id: "title", content: "Book a stay", variant: "heading" }),
          row({ id: "guests-row", gap: space(2), align: "center", children: [
            text({ id: "guests-l", content: ["Guests: ", val({ key: "guests" })], cols: 12 }),
            button({ id: "g-", label: "-", onPress: "g-" }),
            button({ id: "g+", label: "+", onPress: "g+" }),
          ] }),
          row({ id: "nights-row", gap: space(2), align: "center", children: [
            text({ id: "nights-l", content: ["Nights: ", val({ key: "nights" })], cols: 12 }),
            button({ id: "n-", label: "-", onPress: "n-" }),
            button({ id: "n+", label: "+", onPress: "n+" }),
          ] }),
          select({ id: "room", options: ["single", "double", "suite"], bind: "room", onSelect: "room" }),
          note("err-guests", "This room is too small for the guests", "check", "tooManyGuests"),
          note("err-suite", "A suite needs at least two nights", "check", "suiteMinTwoNights"),
          button({ id: "book", label: "Book", onPress: "book", background: color("primary"), color: color("white"), when: { key: "check", is: "equals", value: "ok" } }),
        ],
      }),
      on: {
        "g-": { to: "edit", set: { guests: fn((cur: number) => Math.max(1, cur - 1)) } },
        "g+": { to: "edit", set: { guests: fn((cur: number) => Math.min(8, cur + 1)) } },
        "n-": { to: "edit", set: { nights: "-1" } },
        "n+": { to: "edit", set: { nights: "+1" } },
        room: { to: "edit", set: { room: "$arg" } },
        book: "done",
      },
    },
    done: {
      view: stack({ id: "root", fill: true, padding: space(4), gap: space(3), children: [text({ id: "ok", content: "Booked", variant: "heading" })] }),
      on: {},
    },
  },
});
