// Spec: SUI-SPEC-UI-RENDER. The renderer is the only place raw CSS is produced.
// Text, buttons and inputs get fixed boxes (SUI-SPEC-M-LAYOUT metrics) so the checker's predicted
// geometry is a contract the real browser can be compared against (SUI-SPEC-ORACLE).
import { resolveText, whenHolds, type View } from "./view.ts";

/** Palette name -> CSS colour. rules.yaml `colors` overrides these defaults. */
export type Theme = Readonly<Record<string, string>>;
export const defaultTheme: Theme = {
  primary: "#1967d2",
  surface: "#f5f5f5",
  danger: "#c5221f",
  success: "#188038",
  warning: "#a35a00",
  text: "#202124",
  white: "#ffffff",
};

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

const FONT = "font:13px 'Courier New',monospace";

// Keep identical to VARIANTS in crates/safeui-check/src/machine_check.rs.
const VARIANTS = {
  body: { size: 13, cell: 8, line: 20, weight: 400 },
  heading: { size: 18, cell: 11, line: 28, weight: 700 },
  caption: { size: 11, cell: 7, line: 16, weight: 400 },
} as const;

export function renderToHtml(
  v: View,
  theme: Theme = defaultTheme,
  ctx: Readonly<Record<string, string>> = {},
  parent: "root" | "stack" | "row" = "root",
): string {
  const col = (token: unknown): string => {
    const name = String(token);
    return esc(theme[name] ?? name);
  };
  if (v.when) {
    if (!whenHolds(v.when, ctx)) return "";
  }
  const render = (n: View, inside: "stack" | "row" = "stack"): string => renderToHtml(n, theme, ctx, inside);
  const id = `data-safeui-id="${esc(v.id)}"`;
  switch (v.kind) {
    case "stack":
    case "row": {
      const dir = v.kind === "row" ? "row" : "column";
      const bg = v.background ? `;background:${col(v.background)}` : "";
      const items = { start: "flex-start", center: "center", end: "flex-end" }[v.align ?? "start"];
      const ring = v.border ? `;box-shadow:inset 0 0 0 1px ${col(v.border)}` : "";
      const rad = v.radius !== undefined ? `;border-radius:${v.radius}px` : "";
      const width = !v.fill
        ? "width:max-content"
        : parent === "root"
          ? "width:100%"
          : parent === "row"
            ? "flex:1 1 0;min-width:0"
            : "align-self:stretch";
      const just = v.justify ? `;justify-content:${{ start: "flex-start", center: "center", end: "flex-end", between: "space-between" }[v.justify]}` : "";
      const tall = v.kind === "stack" && v.fillHeight ? ";height:100vh" : "";
      const css = `display:flex;flex-direction:${dir};align-items:${items}${just}${tall};box-sizing:border-box;${width};padding:${Number(v.padding ?? 0)}px;gap:${v.gap}px${bg}${ring}${rad}`;
      // Layers are overlays: emitted after the flow content, outside the flex box.
      const flow = v.children.filter((c) => c.kind !== "layer").map((c) => render(c, v.kind === "row" ? "row" : "stack")).join("");
      const overlays = v.children.filter((c) => c.kind === "layer").map((c) => render(c)).join("");
      if (v.kind === "stack" && v.scroll !== undefined) {
        // a block viewport (so children keep their size instead of shrinking) around the flex column
        const box = `display:block;box-sizing:border-box;${width};height:${v.scroll}px;overflow-y:auto;scrollbar-width:none;padding:${Number(v.padding ?? 0)}px${bg}${ring}${rad}`;
        const inner = `display:flex;flex-direction:column;align-items:${items};gap:${v.gap}px;width:max-content;min-width:100%`;
        return `<div ${id} data-safeui-scroll style="${box};anchor-name:${dashed(v.id)}"><div style="${inner}">${flow}</div></div>${overlays}`;
      }
      return `<div ${id} style="${css};anchor-name:${dashed(v.id)}">${flow}</div>${overlays}`;
    }
    case "text": {
      const t = VARIANTS[v.variant ?? "body"];
      const content = resolveText(v.content, ctx);
      const color = v.color ? `;color:${col(v.color)}` : "";
      const font = `font:${t.weight} ${t.size}px/${t.line}px 'Courier New',monospace`;
      const box = v.wrap
        ? `width:${t.cell * (v.cols ?? 1)}px;height:auto;white-space:normal;overflow:hidden${[...content].length !== cells(content) ? ";line-break:anywhere;word-break:break-all" : ""}`
        : `width:${t.cell * (v.cols ?? cells(content))}px;height:${t.line}px;white-space:nowrap;overflow:hidden${v.overflow === "ellipsis" ? ";text-overflow:ellipsis" : ""}`;
      const ta = v.align && v.align !== "start" ? `;text-align:${v.align === "end" ? "right" : "center"}` : "";
      const css = `display:block;box-sizing:border-box;${box};${font}${color}${ta}`;
      const wideWrap = v.wrap && [...content].length !== cells(content);
      // Fallback CJK fonts are not 2 cells wide, so each wide character gets an explicit 2-cell box.
      const body = wideWrap
        ? [...content]
            .map((ch) => (cells(ch) > 1 ? `<span style="display:inline-block;width:${2 * t.cell}px">${esc(ch)}</span>` : esc(ch)))
            .join("")
        : esc(content);
      return `<span ${id} style="${css};anchor-name:${dashed(v.id)}">${body}</span>`;
    }
    case "button": {
      const bg = v.background ? col(v.background) : "#e8e8e8";
      const fg = v.color ? col(v.color) : "inherit";
      const rad = v.radius !== undefined ? `border-radius:${v.radius}px;` : "";
      const compact = v.size === "compact";
      const label = resolveText(v.label, ctx);
      const css = `display:block;box-sizing:border-box;width:${8 * (v.cols ?? cells(label)) + (compact ? 16 : 32)}px;height:${compact ? 32 : 40}px;margin:0;padding:0;border:0;background:${bg};color:${fg};${rad}${FONT};white-space:nowrap;overflow:hidden`;
      return `<button ${id} style="${css};anchor-name:${dashed(v.id)}" data-safeui-on-press="${esc(v.onPress)}"${v.arg !== undefined ? ` data-safeui-arg="${esc(String(v.arg))}"` : ""}>${esc(label)}</button>`;
    }
    case "input": {
      const css = `display:block;box-sizing:border-box;width:${8 * (v.cols ?? 20) + 16}px;height:40px;margin:0;padding:0 8px;border:1px solid #9aa0a6;background:#fff;${FONT}`;
      const ph = (v.placeholder ? ` placeholder="${esc(v.placeholder)}"` : "") + ((v.label ?? v.placeholder) ? ` aria-label="${esc(v.label ?? v.placeholder ?? "")}"` : "");
      const on = v.onInput ? ` data-safeui-on-input="${esc(v.onInput)}"` : "";
      const bound = v.bind ? ` data-safeui-bind="${esc(v.bind)}" value="${esc(ctx[v.bind] ?? "")}"` : "";
      return `<input ${id} style="${css};anchor-name:${dashed(v.id)}"${ph}${on}${bound}>`;
    }
    case "toggle": {
      const on = (ctx[v.bind] ?? "") !== "";
      const css = `display:flex;align-items:center;gap:8px;box-sizing:border-box;width:${28 + 8 * cells(v.label)}px;height:40px;margin:0;padding:0;border:0;background:transparent;${FONT};white-space:nowrap;overflow:hidden`;
      const box = `display:block;flex:none;box-sizing:border-box;width:20px;height:20px;border:2px solid ${col("text")};background:${on ? col("primary") : "#fff"}`;
      return `<button ${id} role="switch" aria-checked="${on}" style="${css};anchor-name:${dashed(v.id)}" data-safeui-bind="${esc(v.bind)}" data-safeui-on-toggle="${esc(v.onToggle)}"><span style="${box}"></span><span>${esc(v.label)}</span></button>`;
    }
    case "select": {
      const sel = ctx[v.bind] ?? "";
      const total = v.options.reduce((n, o) => n + 8 * cells(o) + 32, 0);
      const opts = v.options
        .map((o) => {
          const on = o === sel;
          const css = `display:block;box-sizing:border-box;width:${8 * cells(o) + 32}px;height:40px;margin:0;padding:0;border:0;background:${on ? col("primary") : "#e8e8e8"};color:${on ? col("white") : "inherit"};${FONT};white-space:nowrap;overflow:hidden`;
          return `<button role="radio" aria-checked="${on}" style="${css}" data-safeui-option="${esc(o)}">${esc(o)}</button>`;
        })
        .join("");
      return `<div ${id} role="radiogroup" style="display:flex;box-sizing:border-box;width:${total}px;height:40px;anchor-name:${dashed(v.id)}" data-safeui-bind="${esc(v.bind)}" data-safeui-on-select="${esc(v.onSelect)}">${opts}</div>`;
    }
    case "progress": {
      const w = 8 * (v.cols ?? 20);
      const value = v.bind !== undefined ? Number(ctx[v.bind] ?? 0) : (v.value ?? 0);
      const fill = Math.round((w * Math.min(Math.max(value, 0), v.max)) / v.max);
      const css = `display:block;position:relative;box-sizing:border-box;width:${w}px;height:12px;background:${col("surface")};overflow:hidden;anchor-name:${dashed(v.id)}`;
      return `<div ${id} role="progressbar" aria-valuemin="0" aria-valuemax="${v.max}" aria-valuenow="${value}" style="${css}"><div style="width:${fill}px;height:12px;background:${col("primary")}"></div></div>`;
    }
    case "canvas": {
      const css = `display:block;position:relative;box-sizing:border-box;width:${v.width}px;height:${v.height}px;overflow:hidden;background:${col("surface")};touch-action:none;anchor-name:${dashed(v.id)}`;
      const zoom = v.zoom ? Number(ctx[v.zoom.key] ?? 100) / 100 : 1;
      const px = v.panX ? Number(ctx[v.panX.key] ?? 0) : 0;
      const py = v.panY ? Number(ctx[v.panY.key] ?? 0) : 0;
      const content = `position:absolute;left:0;top:0;width:${v.contentWidth ?? v.width}px;height:${v.contentHeight ?? v.height}px;transform-origin:0 0;transform:translate(${-px * zoom}px,${-py * zoom}px) scale(${zoom})`;
      const view = v.zoom ? ` data-safeui-zoom="${esc(v.zoom.key)}"` : "";
      return `<div ${id} data-safeui-scroll${view} role="group" aria-label="${esc(v.label ?? v.id)}" style="${css}"><div data-safeui-content style="${content}">${v.children.map((c) => render(c)).join("")}</div></div>`;
    }
    case "shape": {
      const dim = (d: number | { readonly key: string }): number => (typeof d === "number" ? d : Number(ctx[d.key] ?? 0));
      const fill = v.fillBy !== undefined ? col(ctx[v.fillBy.key] ?? "") : v.fill !== undefined ? col(v.fill) : "transparent";
      const round = v.form === "ellipse" ? ";border-radius:50%" : "";
      const css = `position:absolute;box-sizing:border-box;left:${dim(v.x)}px;top:${dim(v.y)}px;width:${dim(v.w)}px;height:${dim(v.h)}px;background:${fill}${round};overflow:hidden;display:flex;align-items:center;justify-content:center;${FONT};color:${col("white")};white-space:nowrap${v.draggable ? ";cursor:grab;touch-action:none" : ""};anchor-name:${dashed(v.id)}`;
      const press = v.onPress ? ` role="button" tabindex="0" data-safeui-on-press="${esc(v.onPress)}"${v.arg !== undefined ? ` data-safeui-arg="${esc(String(v.arg))}"` : ""}` : "";
      const dragKeys = v.draggable === undefined || v.draggable === false ? undefined : v.draggable === true ? { x: typeof v.x === "object" ? v.x.key : undefined, y: typeof v.y === "object" ? v.y.key : undefined } : v.draggable;
      const drag = dragKeys && (dragKeys.x !== undefined || dragKeys.y !== undefined) ? ` data-safeui-drag${dragKeys.x !== undefined ? ` data-safeui-x="${esc(dragKeys.x)}"` : ""}${dragKeys.y !== undefined ? ` data-safeui-y="${esc(dragKeys.y)}"` : ""}${v.onMoved ? ` data-safeui-on-moved="${esc(v.onMoved)}"` : ""}${v.onGrab ? ` data-safeui-on-grab="${esc(v.onGrab)}"` : ""}${typeof v.draggable === "object" && v.draggable.unit ? ` data-safeui-unit="${v.draggable.unit}"` : ""}` : "";
      const shown = v.label === undefined ? "" : resolveText(v.label, ctx);
      const name = shown ? ` aria-label="${esc(shown)}"` : "";
      const inner = v.children === undefined ? "" : v.children.map((c) => render(c)).join("");
      return `<div ${id}${press}${drag}${name} style="${css}">${esc(shown)}${inner}</div>`;
    }
    case "island": {
      const css = `display:block;box-sizing:border-box;width:${v.width}px;height:${v.height}px;overflow:hidden;background:${col("surface")};anchor-name:${dashed(v.id)}`;
      const events = v.events && v.events.length > 0 ? ` data-safeui-island-events="${esc(v.events.join(" "))}"` : "";
      return `<div ${id} role="${esc(v.role ?? "application")}" aria-label="${esc(v.label)}" data-safeui-island="${esc(v.component)}"${events} style="${css}"></div>`;
    }
    case "image": {
      const url = theme["asset:" + v.asset];
      const box = `display:block;box-sizing:border-box;width:${v.width}px;height:${v.height}px;anchor-name:${dashed(v.id)}`;
      return url !== undefined
        ? `<img ${id} src="${esc(url)}" alt="${esc(v.alt)}" width="${v.width}" height="${v.height}" style="${box};object-fit:cover">`
        : `<div ${id} role="img" aria-label="${esc(v.alt)}" style="${box};background:${col("surface")}"></div>`;
    }
    case "icon": {
      const path = ICON_PATHS[v.name] ?? ICON_PATHS.star;
      return `<svg ${id} role="img" aria-label="${esc(v.label)}" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="${col("text")}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" style="display:block;anchor-name:${dashed(v.id)}"><path d="${path}"/></svg>`;
    }
    case "layer": {
      const pad = Number(v.padding ?? 0);
      const gap = Number(v.gap ?? 0);
      const size =
        (v.width !== undefined ? `width:${v.width}px;` : "width:max-content;") +
        (v.height !== undefined ? `height:${v.height}px;` : "");
      const bg = v.background ? `background:${col(v.background)};` : "";
      const ring = v.border ? `inset 0 0 0 1px ${col(v.border)},` : "";
      const lrad = v.radius !== undefined ? `border-radius:${v.radius}px;` : "";
      const css = `position:fixed;display:flex;flex-direction:column;align-items:flex-start;box-sizing:border-box;${size}padding:${pad}px;gap:${gap}px;${bg}${lrad}box-shadow:${ring}0 2px 8px rgba(0,0,0,.25);${v.anchor ? anchorCss(v.anchor, v.side ?? "bottom-start") : placeCss(v.place ?? "center")}`;
      const scrim = v.scrim
        ? `<div data-safeui-scrim style="position:fixed;left:0;top:0;right:0;bottom:0;background:rgba(0,0,0,.45)"></div>`
        : "";
      const inner = v.children.filter((c) => c.kind !== "layer").map((c) => render(c)).join("");
      return `${scrim}<div ${id} data-safeui-layer="${esc(v.layer)}" style="${css}">${inner}</div>`;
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

const dashed = (id: string): string => `--safeui-${id.replace(/[^A-Za-z0-9_-]/g, "_")}`;
// CSS anchor positioning: every node is an anchor (see `anchor-name` on rendered nodes); 4px gap.
function anchorCss(anchor: string, side: string): string {
  const a = dashed(anchor);
  const v = side.startsWith("bottom") ? `top:calc(anchor(bottom) + 4px)` : `bottom:calc(anchor(top) + 4px)`;
  const h = side.endsWith("start") ? `left:anchor(left)` : `right:anchor(right)`;
  return `position-anchor:${a};${v};${h}`;
}

const ICON_PATHS: Readonly<Record<string, string>> = {
  search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zm9 16-4-4",
  close: "M6 6l12 12M18 6 6 18",
  check: "M5 13l4 4L19 7",
  menu: "M4 6h16M4 12h16M4 18h16",
  star: "M12 3l2.9 6 6.1.9-4.5 4.4 1.1 6.2L12 17.5 6.4 20.5l1.1-6.2L3 9.9 9.1 9z",
  user: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zm-8 9a8 8 0 0 1 16 0",
  mail: "M4 6h16v12H4zm0 0 8 7 8-7",
  home: "M4 11l8-7 8 7v9h-5v-6H9v6H4z",
  settings: "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6zm0-6v3m0 12v3M3 12h3m12 0h3",
  plus: "M12 5v14M5 12h14",
  minus: "M5 12h14",
  "arrow-left": "M19 12H5m6-6-6 6 6 6",
  "arrow-right": "M5 12h14m-6-6 6 6-6 6",
};
