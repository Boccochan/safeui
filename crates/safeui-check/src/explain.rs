//! Long-form explanations per diagnostic code (SUI-SPEC-CLI-EXPLAIN).

pub struct Explanation {
    pub code: &'static str,
    pub title: &'static str,
    pub why: &'static str,
    pub bad: &'static str,
    pub good: &'static str,
}

pub const ALL: &[Explanation] = &[
    Explanation {
        code: "SUI0000",
        title: "syntax error",
        why: "The file does not parse, so no other check could run.",
        bad: "color('primary';",
        good: "color('primary');",
    },
    Explanation {
        code: "SUI0001",
        title: "color not in palette",
        why: "Colors come only from the palette in rules.yaml so the UI stays consistent.",
        bad: "color('hotpink')",
        good: "color('primary')",
    },
    Explanation {
        code: "SUI0002",
        title: "space step not in scale",
        why: "Spacing uses a fixed scale (space_steps in rules.yaml); off-scale values cause visual drift.",
        bad: "space(5)",
        good: "space(4)",
    },
    Explanation {
        code: "SUI0003",
        title: "forbidden API",
        why: "Effects, timers and DOM globals make behaviour unpredictable and cannot be checked statically.",
        bad: "useEffect(() => {}, [])",
        good: "declare a statechart transition and a declared command instead",
    },
    Explanation {
        code: "SUI0004",
        title: "forbidden property",
        why: "Raw style/className bypass tokens; the checker cannot verify them.",
        bad: "{ style: 'color: red' }",
        good: "{ color: color('danger') }",
    },
    Explanation {
        code: "SUI0100",
        title: "layer covers an interactive element",
        why: "A dynamic layer (toast, dropdown, modal) overlaps a button in some reachable state, making it unclickable. The repro_path lists the events that reach that state.",
        bad: "layer({ id: 'notice', layer: 'toast', place: 'top-start', width: 200, height: 60, children: [] })",
        good: "place: 'bottom-end', or mayCover: ['pay'] if covering is intended",
    },
    Explanation {
        code: "SUI0101",
        title: "unreachable state",
        why: "No sequence of events reaches this state from the initial state, so it is dead code or a missing transition.",
        bad: "orphan: { view: ..., on: {} } with no transition into it",
        good: "add `go: 'orphan'` to a reachable state's `on`, or delete the state",
    },
    Explanation {
        code: "SUI0102",
        title: "undeclared state",
        why: "`initial` or a transition target names a state that is not in `states`.",
        bad: "initial: 'start' when only idle/open exist",
        good: "initial: 'idle'",
    },
    Explanation {
        code: "SUI0103",
        title: "duplicate node id",
        why: "Node ids must be unique within a state's view; diagnostics and diffs address nodes by id.",
        bad: "two nodes with id 'pay'",
        good: "ids 'pay' and 'pay-note'",
    },
    Explanation {
        code: "SUI0104",
        title: "unknown layer name",
        why: "Layer names are an ordered set in rules.yaml (`layers`).",
        bad: "layer: 'popup'",
        good: "layer: 'toast'",
    },
    Explanation {
        code: "SUI0105",
        title: "needs review: machine does not match the schema",
        why: "The file ran, but a machine it declared does not fit the machine schema (a wrong field type, an unsupported value). The checker never guesses what was meant, so it asks a human instead.",
        bad: "layer({ ..., mayCover: \"some\" })",
        good: "layer({ ..., mayCover: [\"pay\"] })  // or \"all\"",
    },
    Explanation {
        code: "SUI0131",
        title: "a set function fails on an input of its domain",
        why: "`set: { key: fn(...) }` is run by the checker on every (cur, arg) the declared domain allows (cur: the int's range narrowed by `with`; arg: the args of the buttons that send the event). It must not throw, loop, change its input, or return anything but an integer inside the int's range and the target state's `with`. The message names the failing input.",
        bad: "set: { qty: fn((cur) => cur + 1) }  // fails on [9] when qty is 0..9",
        good: "set: { qty: fn((cur) => Math.min(9, cur + 1)) }",
    },
    Explanation {
        code: "SUI0132",
        title: "needs review: function checked on a sample",
        why: "The domain of the function has more than 4096 inputs, so the checker ran an evenly spaced sample (both ends included), not every input. That is not a proof.",
        bad: "t.int({ value: 0, min: 0, max: 100000 }) with a set function",
        good: "narrow the range (or `with` on the state) so it can be checked exhaustively, or record a review",
    },
    Explanation {
        code: "SUI0140",
        title: "a scenario fails",
        why: "A scenario is a deterministic script of presses, answers from the environment and elapsed time, with expectations on the state, the context and which nodes are shown. The simulator applies the same rules as the run time; the message names the failing step and the repro path lists the steps so far.",
        bad: "{ press: \"pay\" } in a state that does not handle `pay`",
        good: "handle the event in `on`, or correct the script",
    },
    Explanation {
        code: "SUI0139",
        title: "a request can start while another is in flight",
        why: "A button that sends the resource's load event is shown while the resource is loading. Pressing it again starts a second request; without a declared policy nobody knows which answer wins, and a slow old answer can overwrite a newer one.",
        bad: "button({ onPress: \"load\" }) shown while todos is loading, and resource({ load: \"load\" })",
        good: "resource({ load: \"load\", concurrency: \"latest\" }) (or cancel / queue), or hide the button while loading",
    },
    Explanation {
        code: "SUI0138",
        title: "a list's length does not fit its maximum",
        why: "A list shows at most `max` items and its length is an int in context. If that int can be negative, or can be larger than `max`, the screen can claim more items than the list can draw.",
        bad: "list({ count: \"rows\", max: 8, ... }) with rows: t.int({ value: 0, min: 0, max: 20 })",
        good: "rows: t.int({ value: 0, min: 0, max: 8 })",
    },
    Explanation {
        code: "SUI0135",
        title: "a resource is never started",
        why: "A resource starts when its `load` event fires. Without a `load` event, or when no state handles it, the request is never made and the screen stays idle.",
        bad: "resources: { todos: resource({}) }",
        good: "resources: { todos: resource({ load: \"load-todos\" }) } and `on: { \"load-todos\": \"list\" }`",
    },
    Explanation {
        code: "SUI0136",
        title: "an error or timeout with no way to retry",
        why: "When a request fails or times out the user must be able to try again; a button that sends the resource's `load` event must be shown in the error and in the timeout rendering.",
        bad: "an error message with no button",
        good: "button({ id: \"retry\", label: \"Retry\", onPress: \"load-todos\", when: { key: \"todos\", is: \"equals\", value: \"error\" } })",
    },
    Explanation {
        code: "SUI0137",
        title: "unbounded or invalid retry",
        why: "Automatic retries must have a declared upper bound, an integer from 0 to 10.",
        bad: "resource({ load: \"l\", retry: { max: 1000 } })",
        good: "resource({ load: \"l\", retry: { max: 3 } })",
    },
    Explanation {
        code: "SUI0134",
        title: "a resource state has no rendering",
        why: "A `resource` is loading, empty, ok, error or timeout, decided by the environment (network, time, server), not by the author. Every state that shows the resource must draw each of them, or one of them is a blank or broken screen in production.",
        bad: "only `when: { key: \"todos\", is: \"equals\", value: \"ok\" }` is rendered",
        good: "also render loading (spinner), empty (message), error and timeout (message + retry)",
    },
    Explanation {
        code: "SUI0133",
        title: "a derived option is never produced",
        why: "A `derived` key lists `options`, and the checker ran its function over the whole (finite) domain of the keys it reads: one option never comes out, so the state it stands for can never be shown.",
        bad: "derive({ from: [\"qty\"], options: [\"none\", \"some\", \"huge\"], fn: fn((c) => c.qty === 0 ? \"none\" : \"some\") })",
        good: "drop \"huge\" and the view that shows it, or fix the function",
    },
    Explanation {
        code: "SUI0130",
        title: "staging failed",
        why: "The file is executed in a deterministic sandbox to produce the machines. It threw, ran past the step budget, or used an ambient API (Date, eval, Function, Math.random, Intl, timers) that does not exist while staging.",
        bad: "const v = makeView();  // makeView is not defined",
        good: "const makeView = (title) => stack({ ... }); view: makeView(\"x\")",
    },
    Explanation {
        code: "SUI0106",
        title: "layer outside viewport",
        why: "The layer's rectangle does not fit in the configured viewport and would be clipped.",
        bad: "width: 500 in a 360px viewport",
        good: "width: 200",
    },
    Explanation {
        code: "SUI0107",
        title: "button event not handled",
        why: "A button sends its onPress event to the statechart. If the current state does not list that event in `on`, pressing the button silently does nothing.",
        bad: "button({ id: 'reset', label: 'Reset', onPress: 'reset' }) in a state whose on has no `reset`",
        good: "add `reset: 'editing'` to the state's `on` (the state itself is a valid no-op target)",
    },
    Explanation {
        code: "SUI0108",
        title: "layer content larger than its box",
        why: "A layer's children (plus padding) need more room than the explicit width/height, so content would overlap or be clipped.",
        bad: "layer({ ..., width: 40, height: 20, children: [text({ content: 'A long message' })] })",
        good: "omit width/height so the layer sizes itself to its content",
    },
    Explanation {
        code: "SUI0109",
        title: "text wider than its cols",
        why: "A text with a fixed `cols` box would be clipped when its content needs more columns (wide characters count 2).",
        bad: "text({ id: 'n', content: 'Project Gamma', cols: 8 })",
        good: "text({ id: 'n', content: 'Project Gamma', cols: 14 }) or omit cols",
    },
    Explanation {
        code: "SUI0110",
        title: "input bound to an undeclared context key",
        why: "An input's `bind` names a value in the machine's `context`. If the key is not declared there is no initial value and nothing to edit.",
        bad: "input({ id: 'name', bind: 'nmae' }) with context: { name: '' }",
        good: "input({ id: 'name', bind: 'name' })",
    },
    Explanation {
        code: "SUI0116",
        title: "too many conditional keys",
        why: "Each combination of `when` keys is checked as a separate view, so the count is capped (4 keys, 16 variants) to keep checking fast and reviewable.",
        bad: "a state whose nodes use `when` on five different context keys",
        good: "split the view across states, or reduce the number of conditional keys",
    },
    Explanation {
        code: "SUI0114",
        title: "unknown typography variant",
        why: "Text sizes come from a fixed set of variants so type stays consistent and measurable.",
        bad: "text({ id: 't', content: 'Hi', variant: 'huge' })",
        good: "variant: 'heading' (or body, caption)",
    },
    Explanation {
        code: "SUI0120",
        title: "layer anchor not found",
        why: "An anchored layer is placed next to a node of the base view; if no node has that id in the same state the position cannot be computed.",
        bad: "layer({ id: 'menu', anchor: 'more', ... }) in a state without a node id 'more'",
        good: "anchor to an existing base-view id, e.g. the button that opens the menu",
    },
    Explanation {
        code: "SUI0119",
        title: "fill inside a row that is not fill",
        why: "`fill` children share the leftover width of a row, which only exists when the row itself has a definite width (a `fill` row or root).",
        bad: "row({ id: 'r', gap: space(2), children: [stack({ id: 'a', fill: true, ... })] })",
        good: "row({ id: 'r', fill: true, gap: space(2), children: [stack({ id: 'a', fill: true, ... })] })",
    },
    Explanation {
        code: "SUI0118",
        title: "content wider than the viewport",
        why: "A node of the base view extends past the right edge of the viewport (rules.viewport.width), so part of it is clipped or needs horizontal scrolling.",
        bad: "a row of four 10-column texts and a button in a 360px viewport",
        good: "fewer or narrower columns, or a stack of shorter rows",
    },
    Explanation {
        code: "SUI0117",
        title: "layer covers another layer",
        why: "Two layers whose rectangles intersect hide each other (e.g. two toasts in the same `place`), and the lower one becomes unreadable without any other warning.",
        bad: "two layers with place: 'bottom-end' shown in the same state",
        good: "use different places, show one at a time, or list the covered layer's id in the upper layer's mayCover",
    },
    Explanation {
        code: "SUI0121",
        title: "invalid select",
        why: "A select is a group of exclusive choices stored in a context key. It needs at least one option, no duplicates, and an initial value that is one of the options, otherwise nothing is selected at first.",
        bad: "select({ id: 'plan', options: ['Free', 'Pro'], bind: 'plan', ... }) with context { plan: 'Team' }",
        good: "context: { plan: 'Free' }",
    },
    Explanation {
        code: "SUI0122",
        title: "invalid progress value",
        why: "A progress bar shows value out of max as a filled share of a fixed-width track; max must be positive and value must lie between 0 and max.",
        bad: "progress({ id: 'p', value: 12, max: 10 })",
        good: "progress({ id: 'p', value: 7, max: 10 })",
    },
    Explanation {
        code: "SUI0123",
        title: "invalid int context or set",
        why: "A bounded integer is declared as int({ value, min, max }) and changed only by `set` on a transition (\"+1\", \"-1\" or a number), clamped to its range; a choice takes one of its options; a plain string key (an input or toggle value) takes a text literal (\"\" clears it) or the pressed button's arg. The range must contain the initial value and every set key must be declared in `context`.",
        bad: "context: { qty: int({ value: 12, min: 0, max: 9 }) }",
        good: "context: { qty: int({ value: 1, min: 0, max: 9 }) }  with on: { inc: { to: 'cart', set: { qty: '+1' } } }",
    },
    Explanation {
        code: "SUI0124",
        title: "int-dependent text cannot be checked",
        why: "Text that shows an int (val({ key, times, plus })) changes with the value, so the checker renders it for every value in the int's range and needs a fixed `cols` box that fits the widest result. It must reference declared ints with integer factors and cannot wrap.",
        bad: "text({ id: 't', content: ['Total: $', val({ key: 'qty', times: 12 })] })  // no cols",
        good: "text({ id: 't', content: ['Total: $', val({ key: 'qty', times: 12 })], cols: 12 })",
    },
    Explanation {
        code: "SUI0125",
        title: "invalid fillHeight",
        why: "`fillHeight` makes the root stack as tall as the viewport so its children can be pushed to the bottom with `justify`. It is only defined on the root stack of a state, and the content must fit inside the viewport height.",
        bad: "a nested stack({ id: 'footer', fillHeight: true, ... })",
        good: "stack({ id: 'root', fill: true, fillHeight: true, justify: 'between', children: [top, footer] })",
    },
    Explanation {
        code: "SUI0126",
        title: "guarded transition without a default",
        why: "A transition may be a list of branches `{ if, to, set }`; the first whose condition holds is taken. If no branch is unconditional, some contexts have no target, so the event would silently do nothing.",
        bad: "answer: [{ if: { key: 'picked', is: 'equals', value: 'Paris' }, to: 'right' }]",
        good: "answer: [{ if: { key: 'picked', is: 'equals', value: 'Paris' }, to: 'right' }, { to: 'wrong' }]",
    },
    Explanation {
        code: "SUI0127",
        title: "state invariant not kept",
        why: "A state may declare `with: { stage: 4 }` (or [min, max], or options of a choice): what is true about the context whenever the machine is in that state. The checker only renders the variants that fit it, so every transition into the state must provably keep it.",
        bad: "run: { with: { secs: [1, 9] }, after: { ms: 1000, to: 'run', set: { secs: '-1' } } }  // secs can reach 0",
        good: "after: { ms: 1000, branches: [{ if: { key: 'secs', is: 'atLeast', n: 2 }, to: 'run', set: { secs: '-1' } }, { to: 'done' }] }  // a countdown that stops; or assign: advance: { to: 'arrived', set: { stage: 4 } }",
    },
    Explanation {
        code: "SUI0128",
        title: "unknown image asset or icon",
        why: "Images may only use assets listed in rules.yaml `assets` (name -> https URL or relative path), so a screen cannot pull arbitrary content; icons come from a fixed glyph set.",
        bad: "image({ id: 'p', asset: 'holiday-1', alt: 'Beach', width: 96, height: 96 }) with no such asset",
        good: "add `holiday-1: https://example.com/holiday-1.jpg` to rules.yaml assets, or use an existing name",
    },
    Explanation {
        code: "SUI0129",
        title: "image/icon without alternative text or with a bad size",
        why: "Pictures need `alt` (icons `label`) so they can be read aloud, and a fixed size between 1 and 2000 px so the layout stays predictable.",
        bad: "image({ id: 'p', asset: 'x', alt: '', width: 96, height: 96 })",
        good: "image({ id: 'p', asset: 'x', alt: 'Beach at sunset', width: 96, height: 96 })",
    },
    Explanation {
        code: "SUI0115",
        title: "text cannot wrap deterministically",
        why: "Wrapped text needs a `cols` box of at most 30 columns, and no word wider than the box (text with wide characters wraps between any two characters), otherwise the line count (and layout) is not predictable.",
        bad: "text({ id: 't', content: 'long copy', wrap: true })  // no cols",
        good: "text({ id: 't', content: 'long copy', cols: 20, wrap: true })",
    },
    Explanation {
        code: "SUI0111",
        title: "insufficient colour contrast",
        why: "Text must reach the WCAG contrast ratio (rules.min_contrast, default 4.5:1) against its background so people can read it.",
        bad: "text({ id: 't', content: 'Hi', color: color('white') }) on a `surface` background",
        good: "use a palette colour that passes (the diagnostic lists candidates), or change the background",
    },
    Explanation {
        code: "SUI0112",
        title: "needs review: contrast could not be computed",
        why: "A colour used for text or its background has no usable hex value in rules.colors, so the ratio cannot be calculated deterministically.",
        bad: "color('brand') with no `brand` entry in rules.colors",
        good: "add `brand: \"#0b57d0\"` to rules.colors",
    },
    Explanation {
        code: "SUI0113",
        title: "radius step not in scale",
        why: "Corner radii use a fixed scale (radius_steps in rules.yaml, one step = 4px) so cards and buttons stay consistent.",
        bad: "radius(7)",
        good: "radius(2)",
    },
];

pub fn explain(code: &str) -> Option<&'static Explanation> {
    ALL.iter().find(|e| e.code == code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_emitted_code_has_an_explanation() {
        // SUI-SPEC-CLI-EXPLAIN
        for c in [
            "SUI0000", "SUI0001", "SUI0002", "SUI0003", "SUI0004", "SUI0100", "SUI0101", "SUI0102",
            "SUI0103", "SUI0104", "SUI0105", "SUI0106", "SUI0107", "SUI0108", "SUI0109", "SUI0110",
            "SUI0116", "SUI0120", "SUI0121", "SUI0122", "SUI0123", "SUI0124", "SUI0125", "SUI0126",
            "SUI0127", "SUI0128", "SUI0129", "SUI0130", "SUI0131", "SUI0132", "SUI0133", "SUI0134",
            "SUI0135", "SUI0136", "SUI0137", "SUI0138", "SUI0139", "SUI0140", "SUI0114", "SUI0115",
            "SUI0111", "SUI0112", "SUI0113", "SUI0116", "SUI0119", "SUI0114", "SUI0115", "SUI0111",
            "SUI0112", "SUI0113", "SUI0116", "SUI0118", "SUI0114", "SUI0115", "SUI0111", "SUI0112",
            "SUI0113", "SUI0116", "SUI0117", "SUI0114", "SUI0115", "SUI0111", "SUI0112", "SUI0113",
        ] {
            assert!(explain(c).is_some(), "{c}");
        }
        assert!(explain("SUI9999").is_none());
    }
}
