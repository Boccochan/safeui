// Spec: SUI-SPEC-UI-RENDER. The renderer is the only place raw CSS is produced.
// Text and buttons get fixed boxes (SUI-SPEC-M-LAYOUT metrics) so the checker's predicted
// geometry is a contract the real browser can be compared against (SUI-SPEC-ORACLE).
import type { View } from "./view.ts";

const esc = (s: string): string =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

// Display cells; keep identical to `cells` in crates/safeui-check/src/machine_check.rs.
export const cells = (s: string): number =>
  [...s].reduce((n, ch) => {
    const c = ch.codePointAt(0) ?? 0;
    const wide =
      (c >= 0x1100 && c <= 0x115f) || (c >= 0x2e80 && c <= 0xa4cf) || (c >= 0xac00 && c <= 0xd7a3) ||
      (c >= 0xf900 && c <= 0xfaff) || (c >= 0xfe30 && c <= 0xfe6f) || (c >= 0xff00 && c <= 0xff60) ||
      (c >= 0xffe0 && c <= 0xffe6) || (c >= 0x1f300 && c <= 0x1f64f) || (c >= 0x1f900 && c <= 0x1f9ff) ||
      (c >= 0x20000 && c <= 0x3fffd);
    return n + (wide ? 2 : 1);
  }, 0);

export function renderToHtml(v: View): string {
  const id = `data-safeui-id="${esc(v.id)}"`;
  switch (v.kind) {
    case "stack": {
      const bg = v.background ? `;background:${esc(String(v.background))}` : "";
      const css = `display:flex;flex-direction:column;align-items:flex-start;width:max-content;gap:${v.gap}px${bg}`;
      return `<div ${id} style="${css}">${v.children.filter((c) => c.kind !== "layer").map(renderToHtml).join("")}</div>${v.children.filter((c) => c.kind === "layer").map(renderToHtml).join("")}`;
    }
    case "text": {
      const color = v.color ? `;color:${esc(String(v.color))}` : "";
      const css = `display:block;box-sizing:border-box;width:${8 * cells(v.content)}px;height:20px;font:13px/20px 'Courier New',monospace;white-space:nowrap;overflow:hidden${color}`;
      return `<span ${id} style="${css}">${esc(v.content)}</span>`;
    }
    case "layer": {
      const pos = `position:fixed;box-sizing:border-box;width:${v.width}px;height:${v.height}px;${placeCss(v.place)}`;
      return `<div ${id} data-safeui-layer="${esc(v.layer)}" style="${pos}">${v.children.map(renderToHtml).join("")}</div>`;
    }
    case "button": {
      const css = `display:block;box-sizing:border-box;width:${8 * cells(v.label) + 32}px;height:40px;margin:0;padding:0;border:0;font:13px 'Courier New',monospace;white-space:nowrap;overflow:hidden`;
      return `<button ${id} style="${css}" data-safeui-on-press="${esc(v.onPress)}">${esc(v.label)}</button>`;
    }
  }
}

// Mirrors SUI-SPEC-M-LAYOUT placement (16px margin) so the checker's geometry matches the DOM.
function placeCss(p: string): string {
  switch (p) {
    case "top-start": return "top:16px;left:16px";
    case "top-end": return "top:16px;right:16px";
    case "bottom-start": return "bottom:16px;left:16px";
    case "bottom-end": return "bottom:16px;right:16px";
    default: return "top:50%;left:50%;transform:translate(-50%,-50%)";
  }
}
