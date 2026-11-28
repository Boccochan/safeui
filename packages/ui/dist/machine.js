export const machine = (m) => m;
/** Pure transition: unknown events leave the state unchanged. */
export function transition(m, state, event) {
    return m.states[state].on[event] ?? state;
}
/** States reachable from `initial`, sorted. Unreachable declared states are a bug. */
export function reachable(m) {
    const seen = new Set([m.initial]);
    const queue = [m.initial];
    for (let s = queue.shift(); s !== undefined; s = queue.shift()) {
        const st = m.states[s];
        const nexts = [...Object.values(st.on), ...(st.after ? [st.after.to] : [])];
        for (const next of nexts) {
            if (!seen.has(next)) {
                seen.add(next);
                queue.push(next);
            }
        }
    }
    return [...seen].sort();
}
/** Initial context of a machine (empty if none declared). */
export const initialContext = (m) => m.context ?? {};
/** Pure update: an input bound to `key` was edited to `value`. Other keys are untouched. */
export const applyInput = (ctx, key, value) => ({
    ...ctx,
    [key]: value,
});
