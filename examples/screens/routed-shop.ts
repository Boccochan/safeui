// M5: URLs are a projection of state. `/` is the list, `/items/:id` a detail page, `/shop/:tab` a tab.
// The checker prints every URL of every route and reads it back: it must match only its own route.
const routedShop = machine({
  id: "routed-shop",
  initial: "home",
  context: {
    id: t.int({ value: 1, min: 1, max: 20 }),
    tab: t.choice({ value: "new", options: ["new", "sale", "all"] }),
  },
  environment: { role: choice({ value: "guest", options: ["guest", "member", "admin"] }) },
  routes: [
    { path: "/", state: "home", title: "Shop" },
    { path: "/home", redirect: "/" },
    { path: "/items/:id", state: "detail", title: "Item" },
    { path: "/shop/:tab", state: "tabs", title: "Shop tabs" },
    { path: "/about", state: "about", title: "About us" },
    { path: "/login", state: "login", title: "Sign in" },
    ...nest(
      "/admin",
      [
        { path: "/", state: "admin", title: "Admin" },
        { path: "/users", state: "users", title: "Users" },
      ],
      { guard: { reads: ["role"], fn: fn((c) => c.role === "admin"), else: "/login" } },
    ),
  ],
  notFound: "missing",
  states: {
    home: {
      view: stack({ id: "root", padding: space(4), gap: space(2), children: [
        text({ id: "title", content: "Shop", variant: "heading" }),
        button({ id: "open", label: "Open item", onPress: "open" }),
      ] }),
      on: { open: "detail" },
    },
    detail: {
      view: stack({ id: "root", padding: space(4), gap: space(2), children: [
        text({ id: "name", content: ["Item ", val({ key: "id" })], cols: 10 }),
        button({ id: "back", label: "Back", onPress: "back" }),
      ] }),
      on: { back: "home" },
    },
    tabs: {
      view: stack({ id: "root", padding: space(4), gap: space(2), children: [
        text({ id: "which", content: ["Tab: ", val({ key: "tab" })], cols: 10 }),
        button({ id: "home", label: "Home", onPress: "home" }),
      ] }),
      on: { home: "home" },
    },
    about: {
      view: stack({ id: "root", padding: space(4), gap: space(2), children: [text({ id: "t", content: "About", cols: 5 })] }),
      on: {},
    },
    login: {
      view: stack({ id: "root", padding: space(4), gap: space(2), children: [text({ id: "t", content: "Please sign in", cols: 14 })] }),
      on: {},
    },
    users: {
      view: stack({ id: "root", padding: space(4), gap: space(2), children: [text({ id: "t", content: "All users", cols: 9 })] }),
      on: {},
    },
    admin: {
      view: stack({ id: "root", padding: space(4), gap: space(2), children: [text({ id: "t", content: "Admin area", cols: 10 })] }),
      on: {},
    },
    missing: {
      view: stack({ id: "root", padding: space(4), gap: space(2), children: [text({ id: "t", content: "Page not found", cols: 14 })] }),
      on: {},
    },
  },
});
