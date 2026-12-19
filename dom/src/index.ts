/**
 * Draws a Tickline scene in the browser.
 *
 * The chart is SVG. A crosshair snaps to the nearest point, the keyboard
 * moves from point to point, and "Show as table" lists every point. It sets
 * attributes and classes only, never a `style`, so it works under a strict
 * content security policy.
 *
 * @module
 */

/**
 * A chart, as Tickline's `Scene::to_json` writes it. Coordinates are whole
 * hundredths of a pixel from the top left; sizes are whole pixels.
 */
export interface Scene {
  readonly width: number;
  readonly height: number;
  /** The font size labels were measured at, in pixels. */
  readonly fontSize: number;
  /** The plot area: inside the axes, where the marks are. */
  readonly plot: Rect;
  /** The chart's title, or `""`. */
  readonly title: string;
  /** What the chart shows, in a few sentences. */
  readonly summary: string;
  /** The x axis's name: the table's first value heading. */
  readonly xLabel: string;
  /** The y axis's name: the table's second value heading. */
  readonly yLabel: string;
  /** How many data points could not be drawn. */
  readonly skipped: number;
  /** Series names, by {@link Datum.series}. `""` for an unnamed series. */
  readonly series: readonly string[];
  /** The shapes, in paint order. */
  readonly items: readonly Item[];
  /** Every drawn data point, sorted by x and then y. */
  readonly points: readonly Datum[];
}

/** A rectangle with its top left at `(x, y)`. */
export interface Rect {
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
}

/** A shape, and the CSS classes that style it. */
export type Item = { readonly class: string } & (
  | { readonly type: "line" | "polygon"; readonly points: readonly (readonly [number, number])[] }
  | ({ readonly type: "rect" } & Rect)
  | { readonly type: "circle"; readonly x: number; readonly y: number; readonly r: number }
  | {
      readonly type: "text";
      readonly x: number;
      /** The baseline. */
      readonly y: number;
      readonly anchor: "start" | "middle" | "end";
      readonly text: string;
    }
);

/** A drawn data point: where it is, and what it says. */
export interface Datum {
  readonly x: number;
  readonly y: number;
  /** Its series: an index into {@link Scene.series}. */
  readonly series: number;
  /** Its x value, formatted. */
  readonly xText: string;
  /** Its y value, formatted. */
  readonly yText: string;
}

/** A point the user picked. */
export interface Picked {
  readonly point: Datum;
  /** Its index in {@link Scene.points}. */
  readonly index: number;
  /** Its words: "Squat, 5 Jan 2026: 140". */
  readonly label: string;
}

/** How a chart behaves. */
export interface Options {
  /** Called when the user picks a point: a click, or Enter or Space on the focused point. */
  readonly onPick?: (picked: Picked) => void;
}

/** A chart on the page. */
export interface Chart {
  /**
   * Draws another scene in place: new data, or the same data at a new size.
   * The focused point and an open table stay, and a changed summary is
   * announced to screen readers.
   */
  update(scene: Scene): void;
  /** Removes the chart from the page. */
  destroy(): void;
}

type Attrs = Record<string, string | number | null>;

const NS = "http://www.w3.org/2000/svg";

/** The SVG writer's presentation attributes, so a chart looks right with no stylesheet. */
const STROKES: Record<string, Attrs> = {
  "tl-grid": { "stroke-opacity": 0.12 },
  "tl-axis": { "stroke-opacity": 0.4 },
  "tl-rule": { "stroke-dasharray": "4 3" },
};
const DATA_STROKE: Attrs = { "stroke-width": 1.5, "stroke-linejoin": "round" };
const LEVELS = [0.08, 0.3, 0.5, 0.75, 1];
const PICKED: Attrs = { "aria-selected": "true", stroke: "currentColor", "stroke-width": 2 };
const UNPICKED: Attrs = { "aria-selected": null, stroke: null, "stroke-width": null };

let charts = 0;

/**
 * Draws a scene at the end of `parent`: the SVG, then the table's toggle, the
 * table and a note for screen readers.
 *
 * ```ts
 * const chart = render(element, JSON.parse(json), {
 *   onPick: ({ label }) => console.log(label),
 * });
 * ```
 */
export function render(parent: Element, scene: Scene, options: Options = {}): Chart {
  const doc = parent.ownerDocument;
  const id = `tl-${++charts}`;
  const root = svg(parent, "svg", {
    class: "tl",
    display: "block",
    "font-family": "system-ui, sans-serif",
    "aria-labelledby": `${id}-title`,
  });
  const toggle = html(parent, "button", {
    type: "button",
    class: "tl-toggle",
    "aria-controls": `${id}-table`,
    "aria-expanded": "false",
  });
  const table = html(parent, "table", { class: "tl-table", id: `${id}-table`, hidden: "" });
  const live = html(parent, "p", { class: "tl-live", "aria-live": "polite" });
  toggle.textContent = "Show as table";

  let s = scene;
  let marks: SVGElement[] = [];
  let active = 0; // the point that holds the tab stop
  let hover = -1; // the point under the pointer
  let picked = -1;
  let cursor: SVGElement, line: SVGElement, ring: SVGElement;
  let tip: SVGElement, box: SVGElement, words: SVGElement;

  function draw(): void {
    root.replaceChildren();
    set(root, {
      width: s.width,
      height: s.height,
      viewBox: `0 0 ${s.width} ${s.height}`,
      "font-size": s.fontSize,
      role: s.points.length ? "listbox" : "img",
      "aria-describedby": s.title ? `${id}-desc` : null,
    });
    svg(root, "title", { id: `${id}-title` }).textContent = s.title || s.summary;
    if (s.title) svg(root, "desc", { id: `${id}-desc` }).textContent = s.summary;
    const drawing = svg(root, "g", { "aria-hidden": "true" });
    for (const item of s.items) shape(drawing, item);

    cursor = svg(root, "g", {
      class: "tl-cursor",
      "aria-hidden": "true",
      "pointer-events": "none",
      visibility: "hidden",
    });
    line = svg(cursor, "line", { class: "tl-crosshair", stroke: "currentColor", "stroke-opacity": 0.5 });
    ring = svg(cursor, "circle", { class: "tl-ring", r: 5, fill: "none", stroke: "currentColor", "stroke-width": 2 });
    tip = svg(cursor, "g", { class: "tl-tip" });
    // Canvas and CanvasText are the page's own background and text colours,
    // so the words stay readable in light and dark pages alike.
    box = svg(tip, "rect", { rx: 3, fill: "Canvas", stroke: "CanvasText", "stroke-opacity": 0.3 });
    words = svg(tip, "text", { fill: "CanvasText" });

    const group = svg(root, "g", { class: "tl-points" });
    marks = s.points.map((d, i) =>
      svg(group, "circle", {
        class: "tl-point",
        role: "option",
        tabindex: i === active ? 0 : -1,
        cx: px(d.x),
        cy: px(d.y),
        r: 4,
        fill: "none",
        "pointer-events": "none",
        "aria-label": label(s, d),
        ...(i === picked ? PICKED : {}),
      }),
    );
    toggle.hidden = !marks.length;
  }

  /** Shows the crosshair at a point, or hides it for -1. */
  function show(i: number): void {
    const d = s.points[i];
    if (!d) {
      set(cursor, { visibility: "hidden" });
      return;
    }
    const { plot, fontSize: size } = s;
    const x = px(d.x);
    set(line, { x1: x, x2: x, y1: px(plot.y), y2: px(plot.y + plot.h) });
    set(ring, { cx: x, cy: px(d.y) });
    // The point's words in a box at the top of the plot, or at the bottom
    // when the point is high up. Only when the plot has room for them.
    const h = size + 8;
    const room = px(plot.h) >= 3 * h;
    set(tip, { visibility: room ? null : "hidden" });
    if (room) {
      words.textContent = label(s, d);
      const w = round(width(words, size) + 10);
      let left = x + 8 + w > px(plot.x + plot.w) ? x - 8 - w : x + 8;
      left = Math.max(0, Math.min(left, s.width - w));
      const top = d.y < plot.y + plot.h / 2 ? px(plot.y + plot.h) - h - 2 : px(plot.y) + 2;
      set(box, { x: left, y: top, width: w, height: h });
      set(words, { x: left + 5, y: round(top + h / 2 + size * 0.35) });
    }
    set(cursor, { visibility: "visible" });
  }

  const focused = (): boolean => marks.includes(doc.activeElement as SVGElement);
  const refresh = (): void => show(hover >= 0 ? hover : focused() ? active : -1);

  /** Moves the tab stop. */
  function move(i: number): void {
    marks[active]?.setAttribute("tabindex", "-1");
    active = i;
    marks[active]?.setAttribute("tabindex", "0");
  }

  function pick(i: number): void {
    const point = s.points[i];
    if (!point) return;
    const before = marks[picked];
    if (before) set(before, UNPICKED);
    picked = i;
    move(i);
    set(marks[i]!, PICKED);
    options.onPick?.({ point, index: i, label: label(s, point) });
  }

  function pointAt(e: MouseEvent): number {
    const r = root.getBoundingClientRect();
    const sx = r.width ? (100 * s.width) / r.width : 100;
    const sy = r.height ? (100 * s.height) / r.height : 100;
    return nearest(s.points, (e.clientX - r.left) * sx, (e.clientY - r.top) * sy);
  }

  function fillTable(): void {
    const several = new Set(s.points.map((d) => d.series)).size > 1;
    table.replaceChildren();
    html(table, "caption").textContent = s.title || s.summary;
    const row = (parent: Element, cells: string[], head: boolean): void => {
      const tr = html(parent, "tr");
      cells.forEach((text, i) => {
        const cell = head || i === 0 ? html(tr, "th", { scope: head ? "col" : "row" }) : html(tr, "td");
        cell.textContent = text;
      });
    };
    row(html(table, "thead"), several ? ["Series", s.xLabel, s.yLabel] : [s.xLabel, s.yLabel], true);
    const body = html(table, "tbody");
    for (const d of s.points) {
      row(body, several ? [s.series[d.series] ?? "", d.xText, d.yText] : [d.xText, d.yText], false);
    }
  }

  const onPointer = (e: PointerEvent): void => {
    hover = pointAt(e);
    refresh();
  };
  root.addEventListener("pointermove", onPointer);
  root.addEventListener("pointerdown", onPointer);
  root.addEventListener("pointerleave", () => {
    hover = -1;
    refresh();
  });
  root.addEventListener("click", (e) => pick(pointAt(e)));
  root.addEventListener("focusin", (e) => {
    const i = marks.indexOf(e.target as SVGElement);
    if (i >= 0) move(i);
    refresh();
  });
  root.addEventListener("focusout", refresh);
  root.addEventListener("keydown", (e) => {
    const n = marks.length;
    const page = Math.max(1, Math.round(n / 10));
    const to: Record<string, number> = {
      ArrowRight: active + 1,
      ArrowDown: active + 1,
      ArrowLeft: active - 1,
      ArrowUp: active - 1,
      PageDown: active + page,
      PageUp: active - page,
      Home: 0,
      End: n - 1,
    };
    const next = to[e.key];
    if (next !== undefined) {
      e.preventDefault();
      move(clamp(next, n));
      marks[active]?.focus();
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      pick(active);
    }
  });
  toggle.addEventListener("click", () => {
    const open = table.hidden;
    if (open) fillTable();
    table.hidden = !open;
    toggle.setAttribute("aria-expanded", String(open));
    toggle.textContent = open ? "Hide table" : "Show as table";
  });

  draw();

  return {
    update(next) {
      if (next === s) return;
      const hadFocus = focused();
      const before = s.points[picked];
      const after = next.points[picked];
      const changed = next.summary !== s.summary;
      s = next;
      active = clamp(active, s.points.length);
      hover = -1;
      // A pick survives a resize, not new data.
      if (!(before && after && same(before, after))) picked = -1;
      draw();
      if (hadFocus) marks[active]?.focus();
      if (!table.hidden) fillTable();
      if (changed) live.textContent = s.summary;
    },
    destroy() {
      for (const e of [root, toggle, table, live]) e.remove();
    },
  };
}

/** A point's words: "Squat, 5 Jan 2026: 140", or "5 Jan 2026: 140" when its series has no name. */
function label(s: Scene, d: Datum): string {
  const name = s.series[d.series];
  return name ? `${name}, ${d.xText}: ${d.yText}` : `${d.xText}: ${d.yText}`;
}

/** The point a crosshair at `(x, y)` snaps to: the nearest in x, then in y. -1 when there are none. */
function nearest(points: readonly Datum[], x: number, y: number): number {
  const split = (before: (d: Datum) => boolean): number => {
    let lo = 0;
    let hi = points.length;
    while (lo < hi) {
      const mid = (lo + hi) >>> 1;
      if (before(points[mid]!)) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  };
  const after = split((d) => d.x < x);
  const gaps = [points[after - 1], points[after]].flatMap((d) => (d ? [Math.abs(d.x - x)] : []));
  if (!gaps.length) return -1;
  const gap = Math.min(...gaps);
  let best = -1;
  let bestDy = Infinity;
  for (let i = split((d) => d.x < x - gap), end = split((d) => d.x <= x + gap); i < end; i++) {
    const d = points[i]!;
    const dy = Math.abs(d.y - y);
    if (Math.abs(d.x - x) === gap && dy < bestDy) {
      best = i;
      bestDy = dy;
    }
  }
  return best;
}

function shape(parent: Element, item: Item): void {
  const kind = item.class.split(" ")[0] ?? "";
  const c = { class: item.class };
  switch (item.type) {
    case "line":
      svg(parent, "polyline", {
        ...c,
        points: path(item.points),
        fill: "none",
        stroke: "currentColor",
        ...(STROKES[kind] ?? DATA_STROKE),
      });
      break;
    case "polygon":
      svg(parent, "polygon", { ...c, points: path(item.points), fill: "currentColor" });
      break;
    case "rect": {
      // Calendar days shade from faint to full.
      const level = /\btl-level-(\d)\b/.exec(item.class)?.[1];
      svg(parent, "rect", {
        ...c,
        x: px(item.x),
        y: px(item.y),
        width: px(item.w),
        height: px(item.h),
        fill: "currentColor",
        "fill-opacity": level === undefined ? null : (LEVELS[Number(level)] ?? null),
      });
      break;
    }
    case "circle":
      svg(parent, "circle", { ...c, cx: px(item.x), cy: px(item.y), r: px(item.r), fill: "currentColor" });
      break;
    case "text":
      svg(parent, "text", {
        ...c,
        x: px(item.x),
        y: px(item.y),
        "text-anchor": item.anchor === "start" ? null : item.anchor,
        fill: "currentColor",
        "fill-opacity": kind === "tl-tick" ? 0.7 : null,
      }).textContent = item.text;
      break;
  }
}

function same(a: Datum, b: Datum): boolean {
  return a.series === b.series && a.xText === b.xText && a.yText === b.yText;
}

/** Scene units to pixels: hundredths of a pixel, so 150 is 1.5. */
function px(v: number): number {
  return v / 100;
}

function round(v: number): number {
  return Math.round(v * 100) / 100;
}

function clamp(i: number, n: number): number {
  return Math.max(0, Math.min(i, n - 1));
}

function path(points: readonly (readonly [number, number])[]): string {
  return points.map(([x, y]) => `${px(x)},${px(y)}`).join(" ");
}

/** The text's width in pixels: measured by the browser, or estimated where it can't. */
function width(text: SVGElement, size: number): number {
  const t = text as SVGTextContentElement;
  const measured = typeof t.getComputedTextLength === "function" ? t.getComputedTextLength() : 0;
  return measured || (text.textContent ?? "").length * size * 0.6;
}

/** Sets attributes; `null` removes one. */
function set<E extends Element>(e: E, attrs: Attrs): E {
  for (const [name, value] of Object.entries(attrs)) {
    if (value === null) e.removeAttribute(name);
    else e.setAttribute(name, String(value));
  }
  return e;
}

function svg(parent: Element, tag: string, attrs: Attrs = {}): SVGElement {
  return parent.appendChild(set(parent.ownerDocument.createElementNS(NS, tag), attrs)) as SVGElement;
}

function html<K extends keyof HTMLElementTagNameMap>(
  parent: Element,
  tag: K,
  attrs: Attrs = {},
): HTMLElementTagNameMap[K] {
  return parent.appendChild(set(parent.ownerDocument.createElement(tag), attrs));
}
