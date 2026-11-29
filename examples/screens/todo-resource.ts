// M3 + M4: a list that comes from the network. The checker lays the screen out for loading, empty, every
// list length when ok, error (two kinds, each with its own recovery) and timeout.
const names = ["Buy milk", "Call Ann", "Pay rent", "Walk dog", "Book trip"];
const note = (id, content, value) =>
  text({ id, content, cols: 28, color: color("text"), when: { key: "todos", is: "equals", value } });
const retry = (id, label, onPress, value) =>
  button({ id, label, onPress, when: { key: "todos", is: "equals", value } });
const todoResource = machine({
  id: "todo-resource",
  initial: "list",
  context: { count: t.int({ value: 0, min: 0, max: 5 }) },
  environment: { online: choice({ value: "online", options: ["online", "offline"] }) },
  resources: {
    todos: resource({
      load: "load",
      request: { method: "GET", path: "/api/todos" },
      responses: {
        ok: {
          status: 200,
          body: { items: ["Buy milk", "Call Ann", "Pay rent"] },
          // the screen shows at most 5 rows of 12 columns: the contract says the server keeps to that
          schema: {
            type: "object",
            required: ["items"],
            properties: { items: { type: "array", maxItems: 5, items: { type: "string", minLength: 1, maxLength: 12 } } },
          },
        },
        empty: { status: 200, body: { items: [] } },
        "error.unauthorized": { status: 401, body: { error: "session expired" } },
        "error.network": { status: 503, body: { error: "unavailable" } },
      },
      retry: { max: 2 },
      errors: { unauthorized: { recover: "login" }, network: {} },
    }),
  },
  scenarios: [
    {
      name: "three todos arrive",
      steps: [
        { press: "load" },
        { expect: { state: "list", ctx: { todos: "loading" }, visible: ["loading"], hidden: ["todo-0", "empty"] } },
        { respond: "todos", as: "ok", with: { count: 3 } },
        { expect: { ctx: { todos: "ok", count: "3" }, visible: ["todo-0", "todo-2"], hidden: ["todo-3", "loading", "empty"] } },
      ],
    },
    {
      name: "the network drops while a list is shown",
      steps: [
        { press: "load" },
        { respond: "todos", as: "ok", with: { count: 2 } },
        { expect: { visible: ["todo-1"], hidden: ["offline"] } },
        { environment: { online: "offline" } },
        { expect: { visible: ["offline", "todo-1"] } },
        { environment: { online: "online" } },
        { expect: { hidden: ["offline"] } },
      ],
    },
    {
      name: "nothing to do",
      steps: [
        { press: "load" },
        { respond: "todos", as: "empty", with: { count: 0 } },
        { expect: { visible: ["empty"], hidden: ["todo-0", "loading"] } },
      ],
    },
    {
      name: "session expired, sign in, load again",
      steps: [
        { press: "load" },
        { respond: "todos", as: "error.unauthorized" },
        { expect: { visible: ["err-auth", "login"], hidden: ["retry-net"] } },
        { press: "login" },
        { press: "load" },
        { respond: "todos", as: "ok", with: { count: 5 } },
        { expect: { visible: ["todo-4"] } },
      ],
    },
  ],
  states: {
    list: {
      view: stack({
        id: "root", padding: space(4), gap: space(2),
        children: [
          text({ id: "title", content: "Todos", variant: "heading" }),
          text({ id: "offline", content: "You are offline", cols: 16, color: color("warning"), when: { key: "online", is: "equals", value: "offline" } }),
          note("loading", "Loading...", "loading"),
          list({
            id: "items", resource: "todos", count: "count", max: 5, gap: space(1),
            item: (i) => text({ id: `todo-${i}`, content: names[i], cols: 12 }),
            empty: text({ id: "empty", content: "Nothing to do", cols: 14, color: color("text") }),
          }),
          note("err-net", "Could not reach the server", "error.network"),
          note("err-auth", "Please sign in again", "error.unauthorized"),
          note("timeout", "The server is too slow", "timeout"),
          retry("retry-net", "Retry", "load", "error.network"),
          retry("login", "Sign in", "login", "error.unauthorized"),
          retry("retry-timeout", "Retry", "load", "timeout"),
        ],
      }),
      on: { load: "list", login: "list" },
    },
  },
});
