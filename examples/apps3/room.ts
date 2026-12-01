// A live room: who is here and what the price is, delivered over a socket. The connection is a value of the app
// (idle, connecting, open, reconnecting, closed, failed) that every screen showing it must render in full; each
// message kind declares the one bounded value it carries and the reducer that applies it, and the checker runs those
// reducers over every payload. Reconnection is bounded, so a dead server ends in `failed` with a way to try again.
const room = machine({
  id: "room",
  initial: "live",
  context: {
    online: t.int({ value: 0, min: 0, max: 9 }),
    price: t.int({ value: 25, min: 0, max: 49 }),
    trend: t.choice({ value: "flat", options: ["flat", "up", "down"] }),
  },
  sockets: {
    feed: socket({
      open: "join",
      retry: { max: 2 },
      messages: {
        presence: { payload: t.int({ value: 0, min: 0, max: 9 }), update: { reads: [], writes: ["online"], fn: fn((_c, n) => ({ online: n })) } },
        price: {
          payload: t.int({ value: 25, min: 0, max: 49 }),
          update: { reads: ["price"], writes: ["price", "trend"], fn: fn((c, n) => ({ price: n, trend: n > c.price ? "up" : n < c.price ? "down" : "flat" })) },
        },
        // the server may also say how the day is going; a mood outside the list is never accepted
        mood: { payload: t.choice({ value: "flat", options: ["flat", "up", "down"] }), update: { reads: [], writes: ["trend"], fn: fn((_c, m) => ({ trend: m })) } },
      },
    }),
  },
  scenarios: [
    {
      name: "connect, receive, lose the connection and give up",
      steps: [
        { expect: { ctx: { feed: "idle" }, visible: ["join"], hidden: ["feed-open"] } },
        { press: "join" },
        { expect: { ctx: { feed: "connecting" }, visible: ["feed-connecting"], hidden: ["join"] } },
        { socket: "feed", as: "open" },
        { message: "feed.presence", with: 3 },
        { message: "feed.price", with: 40 },
        { expect: { ctx: { feed: "open", online: "3", price: "40", trend: "up" }, visible: ["feed-open", "price"] } },
        { message: "feed.price", with: 10 },
        { expect: { ctx: { price: "10", trend: "down" } } },
        { socket: "feed", as: "drop" },
        { expect: { ctx: { feed: "reconnecting" }, visible: ["feed-reconnecting"] } },
        { socket: "feed", as: "open" },
        { socket: "feed", as: "drop" },
        { socket: "feed", as: "drop" },
        { socket: "feed", as: "drop" },
        { expect: { ctx: { feed: "failed" }, visible: ["feed-failed", "join"] } },
        { press: "join" },
        { socket: "feed", as: "open" },
        { socket: "feed", as: "close" },
        { expect: { ctx: { feed: "closed" }, visible: ["feed-closed", "join"] } },
      ],
    },
  ],
  states: {
    live: {
      view: stack({
        id: "root", padding: space(4), gap: space(2),
        children: [
          text({ id: "title", content: "Live room", variant: "heading", cols: 12 }),
          button({ id: "join", label: "Join", onPress: "join", when: { any: [{ key: "feed", is: "equals", value: "idle" }, { key: "feed", is: "equals", value: "closed" }, { key: "feed", is: "equals", value: "failed" }] } }),
          text({ id: "feed-connecting", content: "Connecting...", cols: 16, when: { key: "feed", is: "equals", value: "connecting" } }),
          text({ id: "feed-open", content: ["Online: ", val({ key: "online" })], cols: 16, when: { key: "feed", is: "equals", value: "open" } }),
          text({ id: "feed-reconnecting", content: "Reconnecting, the numbers may be old", cols: 36, color: color("warning"), when: { key: "feed", is: "equals", value: "reconnecting" } }),
          text({ id: "feed-closed", content: "The room was closed", cols: 22, when: { key: "feed", is: "equals", value: "closed" } }),
          text({ id: "feed-failed", content: "Could not connect", cols: 20, color: color("danger"), when: { key: "feed", is: "equals", value: "failed" } }),
          text({ id: "price", content: ["Price ", val({ key: "price" }), " (", val({ key: "trend" }), ")"], cols: 24 }),
        ],
      }),
      on: { join: "live" },
    },
  },
});
