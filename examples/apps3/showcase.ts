// A small shop that uses every part of the library once: routes (guard, nest, redirect, titles), a resource with
// failure kinds, a request contract and JSON Schema, a list in a scroll viewport, fn reducers, a derived validation,
// inputs/toggle/select, environment keys, an island, data text with a declared overflow, scenarios and viewports.
const NAMES = ["Tea", "Coffee", "Cocoa", "Matcha", "Chai", "Yerba"];
const PRICE = 12;

const note = (id, content, resourceKey, value, tone = "text") =>
  text({ id, content, cols: 30, color: color(tone), when: { key: resourceKey, is: "equals", value } });
const only = (key, value, node) => ({ ...node, when: { key, is: "equals", value } });
const frame = (title, children) =>
  stack({
    id: "root", padding: space(4), gap: space(2),
    children: [
      text({ id: "offline", content: "You are offline", cols: 16, color: color("warning"), when: { key: "online", is: "equals", value: "offline" } }),
      text({ id: "title", content: title, variant: "heading", cols: 20 }),
      ...children,
    ],
  });
const nav = (current) =>
  row({
    id: "nav", gap: space(2),
    children: [
      button({ id: "go-home", label: "Shop", onPress: "to-home", size: "compact" }),
      button({ id: "go-cart", label: "Cart", onPress: "to-cart", size: "compact" }),
      button({ id: "go-about", label: "About", onPress: "to-about", size: "compact" }),
    ].filter((b) => b.id !== `go-${current}`),
  });

const shop = machine({
  id: "shop",
  initial: "home",
  context: {
    items: t.int({ value: 0, min: 0, max: 5 }),
    products: t.int({ value: 0, min: 0, max: 6 }),
    name: t.text({ value: "", maxLen: 16, narrow: true }),
    shipping: t.choice({ value: "standard", options: ["standard", "express"] }),
    agree: "",
  },
  environment: {
    online: choice({ value: "online", options: ["online", "offline"] }),
    role: choice({ value: "guest", options: ["guest", "member", "admin"] }),
  },
  derived: {
    order: t.derive({
      from: ["items", "shipping"],
      options: ["ok", "emptyCart", "tooManyForExpress"],
      fn: fn((c) => (c.items === 0 ? "emptyCart" : c.shipping === "express" && c.items > 3 ? "tooManyForExpress" : "ok")),
    }),
  },
  resources: {
    catalog: resource({
      load: "load",
      retry: { max: 2 },
      concurrency: "latest",
      request: { method: "GET", path: "/api/products" },
      errors: { unauthorized: { recover: "to-login" }, network: {} },
      responses: {
        ok: {
          status: 200,
          body: { items: ["Tea", "Coffee", "Cocoa"] },
          schema: { type: "object", required: ["items"], properties: { items: { type: "array", maxItems: 6, items: { type: "string", minLength: 1, maxLength: 8 } } } },
        },
        empty: { status: 200, body: { items: [] } },
        "error.unauthorized": { status: 401, body: { error: "session expired" } },
        "error.network": { status: 503, body: { error: "unavailable" } },
      },
    }),
  },
  routes: [
    { path: "/", state: "home", title: "Shop" },
    { path: "/shop", redirect: "/" },
    { path: "/cart", state: "cart", title: "Cart" },
    { path: "/checkout", state: "checkout", title: "Checkout" },
    { path: "/about", state: "about", title: "About" },
    { path: "/login", state: "login", title: "Sign in" },
    ...nest(
      "/admin",
      [
        { path: "/", state: "admin", title: "Admin" },
        { path: "/orders", state: "orders", title: "Orders" },
      ],
      { guard: { reads: ["role"], fn: fn((c) => c.role === "admin"), else: "/login" } },
    ),
  ],
  notFound: "missing",
  scenarios: [
    {
      name: "browse, add two teas, check out",
      steps: [
        { press: "load" },
        { respond: "catalog", as: "ok", with: { products: 3 } },
        { expect: { visible: ["p-0", "p-2"], hidden: ["p-3", "loading"] } },
        { press: "add" },
        { press: "add" },
        { expect: { ctx: { items: "2" } } },
        { press: "to-cart" },
        { expect: { state: "cart", visible: ["total"] } },
        { press: "to-checkout" },
        { expect: { state: "checkout", ctx: { order: "ok" } } },
      ],
    },
    {
      name: "the session expires, sign in, load again",
      steps: [
        { press: "load" },
        { respond: "catalog", as: "error.unauthorized" },
        { expect: { visible: ["err-auth", "sign-in"], hidden: ["p-0"] } },
        { press: "to-login" },
        { expect: { state: "login" } },
        { press: "to-home" },
        { press: "load" },
        { respond: "catalog", as: "empty", with: { products: 0 } },
        { expect: { visible: ["none"] } },
      ],
    },
    {
      name: "express shipping has a limit",
      steps: [
        { press: "add" }, { press: "add" }, { press: "add" }, { press: "add" },
        { press: "to-checkout" },
        { press: "express" },
        { expect: { ctx: { order: "tooManyForExpress" }, visible: ["err-express"], hidden: ["pay"] } },
        { press: "standard" },
        { expect: { ctx: { order: "ok" } } },
      ],
    },
    {
      name: "the network drops",
      steps: [
        { environment: { online: "offline" } },
        { expect: { visible: ["offline"] } },
        { environment: { online: "online" } },
        { expect: { hidden: ["offline"] } },
      ],
    },
  ],
  states: {
    home: {
      view: frame("Shop", [
        nav("home"),
        note("loading", "Loading products...", "catalog", "loading"),
        stack({
          id: "viewport", scroll: 120, gap: space(1),
          children: [
            list({
              id: "products", resource: "catalog", count: "products", max: 6, gap: space(1),
              item: (i) => row({
                id: `p-${i}`, gap: space(2), align: "center",
                children: [text({ id: `pn-${i}`, content: NAMES[i], cols: 8 }), text({ id: `pp-${i}`, content: `$${PRICE}`, cols: 4 })],
              }),
              empty: text({ id: "none", content: "No products yet", cols: 16 }),
            }),
          ],
        }),
        note("err-net", "Could not reach the shop", "catalog", "error.network", "danger"),
        note("err-auth", "Please sign in again", "catalog", "error.unauthorized", "danger"),
        note("timeout", "The shop is too slow", "catalog", "timeout", "danger"),
        only("catalog", "idle", button({ id: "load-first", label: "Load products", onPress: "load" })),
        only("catalog", "error.network", button({ id: "retry-net", label: "Retry", onPress: "load" })),
        only("catalog", "timeout", button({ id: "retry-timeout", label: "Retry", onPress: "load" })),
        only("catalog", "error.unauthorized", button({ id: "sign-in", label: "Sign in", onPress: "to-login" })),
        button({ id: "add", label: "Add a tea to the cart", onPress: "add", background: color("primary"), color: color("white") }),
      ]),
      on: {
        load: "home",
        add: { to: "home", set: { items: fn((cur) => Math.min(5, cur + 1)) } },
        "to-home": "home", "to-cart": "cart", "to-about": "about", "to-login": "login", "to-checkout": "checkout",
      },
    },
    cart: {
      view: frame("Cart", [
        nav("cart"),
        text({ id: "total", content: ["Items: ", val({ key: "items" }), "  Total: $", val({ terms: [{ key: "items", times: PRICE }] })], cols: 28 }),
        button({ id: "add", label: "Add one more", onPress: "add" }),
        button({ id: "remove", label: "Remove one", onPress: "remove" }),
        button({ id: "checkout", label: "Checkout", onPress: "to-checkout", background: color("primary"), color: color("white"), when: { key: "items", is: "atLeast", n: 1 } }),
        text({ id: "empty-cart", content: "Your cart is empty", cols: 20, when: { key: "items", is: "atMost", n: 0 } }),
      ]),
      on: {
        add: { to: "cart", set: { items: fn((cur) => Math.min(5, cur + 1)) } },
        remove: { to: "cart", set: { items: "-1" } },
        "to-home": "home", "to-cart": "cart", "to-about": "about", "to-checkout": "checkout",
      },
    },
    checkout: {
      view: frame("Checkout", [
        input({ id: "name", label: "Your name", placeholder: "Name", bind: "name", onInput: "edit", cols: 18 }),
        select({ id: "shipping", options: ["standard", "express"], bind: "shipping", onSelect: "ship" }),
        toggle({ id: "agree", label: "I agree", bind: "agree", onToggle: "agree" }),
        note("err-empty", "Your cart is empty", "order", "emptyCart", "danger"),
        text({ id: "err-express", content: "Express shipping takes at most 3 items", cols: 38, color: color("danger"), when: { key: "order", is: "equals", value: "tooManyForExpress" } }),
        button({
          id: "pay", label: "Pay", onPress: "pay", background: color("primary"), color: color("white"),
          when: { all: [{ key: "order", is: "equals", value: "ok" }, { key: "name", is: "nonempty" }, { key: "agree", is: "nonempty" }] },
        }),
        button({ id: "back", label: "Back to the cart", onPress: "to-cart" }),
      ]),
      on: {
        edit: "checkout",
        ship: "checkout",
        express: { to: "checkout", set: { shipping: "express" } },
        standard: { to: "checkout", set: { shipping: "standard" } },
        agree: "checkout",
        pay: "done",
        "to-cart": "cart",
      },
    },
    done: {
      view: frame("Thank you", [
        text({ id: "thanks", content: ["Thanks, ", val({ key: "name" })], cols: 22, overflow: "ellipsis" }),
        button({ id: "again", label: "Shop again", onPress: "to-home" }),
      ]),
      on: { "to-home": "home" },
    },
    about: {
      view: frame("About", [
        nav("about"),
        island({ id: "map", component: "map", width: 240, height: 140, label: "Map of our shop", events: ["pick-shop"], tested: "tests/map.contract.ts" }),
      ]),
      on: { "pick-shop": "about", "to-home": "home", "to-cart": "cart", "to-about": "about" },
    },
    login: { view: frame("Sign in", [button({ id: "go-home", label: "Back to the shop", onPress: "to-home" })]), on: { "to-home": "home" } },
    admin: { view: frame("Admin", [button({ id: "go-orders", label: "Orders", onPress: "to-orders" })]), on: { "to-orders": "orders" } },
    orders: { view: frame("Orders", [text({ id: "n", content: "No orders yet", cols: 14 })]), on: {} },
    missing: { view: frame("Page not found", [button({ id: "go-home", label: "Home", onPress: "to-home" })]), on: { "to-home": "home" } },
  },
});
