// App 11: tic-tac-toe. 3x3 board, turn indicator, win state.
// GAP (written naturally): a board needs a per-cell value (X/O/empty) = 9 string keys + 9 selects/toggles,
// and win detection (three in a row) is a logic condition across keys, which `when` cannot express.
const cellBtn = (k, ev) => button({ id: `c-${k}`, label: " ", onPress: ev });
const boardRow = (id, a, b, c) => row({ id, gap: space(1), children: [cellBtn(a, `play-${a}`), cellBtn(b, `play-${b}`), cellBtn(c, `play-${c}`)] });
const view = (turn) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), align: "center", children: [
    text({ id: "title", content: "Tic-tac-toe", variant: "heading" }),
    text({ id: "turn", content: `Turn: ${turn}`, color: color("text") }),
    stack({ id: "board", gap: space(1), children: [boardRow("r1", 0, 1, 2), boardRow("r2", 3, 4, 5), boardRow("r3", 6, 7, 8)] }),
    button({ id: "reset", label: "New game", onPress: "reset" }),
  ] });
const game = machine({
  id: "tictactoe",
  initial: "x",
  states: {
    x: { view: view("X"), on: { "play-0": "o", "play-1": "o", "play-2": "o", "play-3": "o", "play-4": "o", "play-5": "o", "play-6": "o", "play-7": "o", "play-8": "o", reset: "x" } },
    o: { view: view("O"), on: { "play-0": "x", "play-1": "x", "play-2": "x", "play-3": "x", "play-4": "x", "play-5": "x", "play-6": "x", "play-7": "x", "play-8": "x", reset: "x" } },
  },
});
