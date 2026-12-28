/**
 * Draws a Tickline scene in the browser.
 *
 * The chart is SVG. Pointing at it shows a card with the values there, the
 * keyboard moves from point to point, and "Show as table" lists every point.
 * It sets attributes and classes only, never a `style`, so it works under a
 * strict content security policy.
 *
 * @module
 */

/**
 * A chart, as Tickline's `Scene::to_json` writes it. Coordinates are whole
 * hundredths of a pixel from the top left; sizes are whole pixels.
 */
export interface Scene {
  /** The version of the format: 1. */
  readonly version: number;
  readonly width: number;
  readonly height: number;
  /** The font size labels were measured at, in pixels. */
  readonly fontSize: number;
  /** The font labels were measured in, as a CSS `font-family`. */
  readonly fontFamily: string;
  /** The colours that an item's `fill` and `stroke` stand for. */
  readonly theme: Theme;
  /** The plot area: inside the axes, where the marks are. */
  readonly plot: Rect;
  /** Whether the chart reads down instead of across, as horizontal bars do. */
  readonly horizontal: boolean;
  /** What names the chart, or `""`. The title it shows is one of the items. */
  readonly title: string;
  /** What the chart shows, in a few sentences. */
  readonly summary: string;
  /** The x axis's name: a heading of the table. */
  readonly xLabel: string;
  /** The y axis's name: a heading of the table. */
  readonly yLabel: string;
  /** How many data points could not be drawn. */
  readonly skipped: number;
  /** Series names, by {@link Datum.series}. `""` for an unnamed series. */
  readonly series: readonly string[];
  /** The shapes, in paint order. */
  readonly items: readonly Item[];
  /** Every drawn data point: left to right, or top to bottom when `horizontal`. */
  readonly points: readonly Datum[];
}

/**
 * The colours a chart is drawn in. Each is a CSS colour, under the name that
 * an item's `fill` and `stroke` use: also `series-0`, `series-1` and so on,
 * and a calendar's shades from `level-0`, an empty day.
 */
export interface Theme {
  /** Titles and values. */
  readonly ink: string;
  /** Tick labels, axis names and legends. */
  readonly muted: string;
  /** Grid lines. */
  readonly grid: string;
  /** What the chart sits on. */
  readonly surface: string;
  readonly [paint: string]: string;
}

/** A rectangle with its top left at `(x, y)`. */
export interface Rect {
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
  /** The radius of each corner, clockwise from the top left. Square when left out. */
  readonly radii?: readonly [number, number, number, number];
}

/** A shape, and how to paint it: with a name from the {@link Theme}, or else a CSS colour. */
export type Item = {
  /** Space-separated CSS classes, such as `tl-line tl-series-0 squat`. */
  readonly class: string;
  readonly fill?: string;
  readonly stroke?: string;
  /** In hundredths of a pixel. */
  readonly strokeWidth?: number;
  readonly dashed?: boolean;
  /** How solid it is, in percent, at its top and at its bottom. */
  readonly opacity?: readonly [number, number];
  /** Whether it fades from left to right instead. */
  readonly sideways?: boolean;
} & (
  | { readonly type: "line" | "polygon"; readonly points: readonly (readonly [number, number])[] }
  | ({ readonly type: "rect" } & Rect)
  | { readonly type: "circle"; readonly x: number; readonly y: number; readonly r: number }
  | {
      readonly type: "text";
      readonly x: number;
      /** The baseline. */
      readonly y: number;
      readonly anchor: "start" | "middle" | "end";
      /** The font size, in pixels. */
      readonly size: number;
      readonly bold?: boolean;
      readonly text: string;
    }
);

/** A drawn data point: where it is, and what it says. */
export interface Datum {
  readonly x: number;
  readonly y: number;
  /** Its series: an index into {@link Scene.series}. */
  readonly series: number;
  /** Its place in the data its mark was given, from 0. */
  readonly row: number;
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

type Attrs = Record<string, string | number | null | undefined>;

const NS = "http://www.w3.org/2000/svg";

/** The most rows in the card, and the space inside its edges. */
const ROWS = 8;
const PAD = 10;

/** The classes of bars and of a calendar's days. */
const BLOCK = /^tl-(bar|cell)\b/;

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
 *
 * Throws when the scene is of a version this package cannot draw.
 */
export function render(parent: Element, scene: Scene, options: Options = {}): Chart {
  check(scene);
  const id = `tl-${++charts}`;
  const root = svg(parent, "svg", {
    class: "tl",
    display: "block",
    direction: "ltr",
    "font-variant": "tabular-nums",
    "stroke-linecap": "round",
    "stroke-linejoin": "round",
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
  let cursor: SVGElement; // the crosshair, the rings and the card
  let active = 0; // the point that holds the tab stop
  let hover = -1; // the point under the pointer
  let picked = -1;
  let shown = -1; // the point the cursor is at
  let warned = false;

  function draw(): void {
    root.replaceChildren();
    set(root, {
      width: s.width,
      height: s.height,
      viewBox: `0 0 ${s.width} ${s.height}`,
      "font-family": s.fontFamily,
      "font-size": s.fontSize,
      role: s.points.length ? "listbox" : "img",
      "aria-describedby": s.title ? `${id}-desc` : null,
    });
    svg(root, "title", { id: `${id}-title` }, s.title || s.summary);
    if (s.title) svg(root, "desc", { id: `${id}-desc` }, s.summary);
    const drawing = svg(root, "g", { "aria-hidden": "true" });
    const fades = new Map<string, string>();
    for (const item of s.items) {
      if (!shape(drawing, s, item, fades, id) && !warned) {
        warned = true;
        console.warn(`Tickline: skipped an unknown "${item.type}" shape. A newer @tickline/dom may draw it.`);
      }
    }
    cursor = svg(root, "g", { class: "tl-cursor", "aria-hidden": "true", "pointer-events": "none" });
    shown = -1;
    const group = svg(root, "g", { class: "tl-points" });
    marks = s.points.map((d, i) =>
      svg(group, "circle", {
        class: "tl-point",
        role: "option",
        tabindex: i === active ? 0 : -1,
        cx: px(d.x),
        cy: px(d.y),
        r: 7,
        fill: "none",
        "stroke-width": 2,
        "pointer-events": "none",
        "aria-label": label(s, d),
        ...pickedLook(i === picked),
      }),
    );
    toggle.hidden = !marks.length;
  }

  const pickedLook = (on: boolean): Attrs => ({
    "aria-selected": on ? "true" : null,
    stroke: on ? s.theme.ink : null,
  });

  /** Shows the crosshair, rings and card at a point, or hides them for -1. */
  function show(i: number): void {
    if (i === shown) return;
    shown = i;
    cursor.replaceChildren();
    const d = s.points[i];
    if (!d) return;
    // Everything at the same place. A line and dots of one series count once.
    const [at] = words(s, d);
    const here = new Map<string, Datum>();
    for (const p of s.points) {
      const [place, value] = words(s, p);
      if (place === at) here.set(`${p.series} ${value}`, same(p, d) ? d : p);
    }
    const group = [...here.values()];
    for (const p of group) if (p !== d) ring(p, 3);
    ring(d, 4.5);
    let rows = Math.min(group.length, ROWS);
    while (rows && !card(d, group, rows)) rows--;
    // A chart with no room for the card, or with bars or days, needs no line.
    if (rows && !s.items.some((i) => BLOCK.test(i.class))) {
      const { x, y, w, h } = s.plot;
      const line = svg(cursor, "line", {
        class: "tl-crosshair",
        stroke: s.theme.muted,
        "stroke-opacity": 0.5,
        ...(s.horizontal
          ? { x1: px(x), x2: px(x + w), y1: px(d.y), y2: px(d.y) }
          : { x1: px(d.x), x2: px(d.x), y1: px(y), y2: px(y + h) }),
      });
      cursor.prepend(line); // under the rings
    }
  }

  /** The bar or the calendar's day that a point belongs to. */
  function block({ x, y }: Datum): (Item & Rect) | undefined {
    for (const i of s.items) {
      if (i.type !== "rect" || !BLOCK.test(i.class)) continue;
      if (x >= i.x && x <= i.x + i.w && y >= i.y && y <= i.y + i.h) return i;
    }
    return undefined;
  }

  /** The class and colour of a point's series, from the first item that has them. */
  function dress(kind: string, d: Datum): Attrs {
    const own = `tl-series-${d.series}`;
    const item = s.items.find((i) => i.class.split(" ").includes(own)) ?? block(d);
    return {
      class: item ? item.class.replace(/^\S+/, kind) : kind,
      color: paint(s, item?.fill ?? item?.stroke ?? "ink"),
    };
  }

  function ring(d: Datum, r: number): void {
    const { surface, ink } = s.theme;
    const day = block(d);
    if (day?.class.startsWith("tl-cell")) {
      const { x, y, w, h, radii: [radius] = [0] } = day;
      svg(cursor, "rect", {
        class: "tl-ring",
        x: px(x - 150),
        y: px(y - 150),
        width: px(w + 300),
        height: px(h + 300),
        rx: px(radius + 150),
        fill: "none",
        stroke: ink,
        "stroke-width": 1.5,
      });
      return;
    }
    const at = { cx: px(d.x), cy: px(d.y), fill: surface };
    svg(cursor, "circle", { ...at, r: r + 3 });
    svg(cursor, "circle", { ...dress("tl-ring", d), ...at, r, stroke: "currentColor", "stroke-width": r * 0.6 });
  }

  /**
   * The card for a point: where it is, and the value of everything there, in
   * at most `rows` rows. Returns whether it fits in the chart.
   */
  function card(d: Datum, group: readonly Datum[], rows: number): boolean {
    const { fontSize: size, theme } = s;
    const tip = svg(cursor, "g", { class: "tl-tip" });
    const box = svg(tip, "rect", { class: "tl-card", rx: 8, fill: theme.surface, stroke: theme.grid });
    let y = PAD + size * 0.8;
    const write = (x: number, text: string, fill: string, bold?: boolean): SVGElement =>
      svg(tip, "text", { x, y: round(y), fill, "font-weight": bold ? 600 : null }, text);

    let widest = width(write(PAD, cut(words(s, d)[0]), theme.muted), size);
    y += 2;
    const lone = group.length === 1 && !s.series[d.series];
    const from = Math.max(0, group.indexOf(d) - rows + 1);
    const values = group.slice(from, from + rows).map((p) => {
      y += size * 1.5;
      const value = write(PAD, words(s, p)[1], theme.ink, true);
      let wide = width(value, size);
      if (!lone) {
        const swatch = { x: PAD, y: round(y - size * 0.7), width: 8, height: 8, rx: 2.5, fill: "currentColor" };
        svg(tip, "rect", { ...dress("tl-swatch", p), ...swatch });
        const name = write(PAD + 14, cut(s.series[p.series] ?? ""), p === d ? theme.ink : theme.muted);
        wide += 14 + width(name, size) + 16;
      }
      widest = Math.max(widest, wide);
      return value;
    });
    if (rows < group.length) {
      y += size * 1.5;
      write(PAD, `+${group.length - rows} more`, theme.muted);
    }
    const w = Math.ceil(widest) + 2 * PAD;
    const h = Math.ceil(y) + PAD + 1;
    set(box, { width: w, height: h });
    if (!lone) for (const value of values) set(value, { x: w - PAD, "text-anchor": "end" });

    // Beside the bars and rings there, or else under or over the point. When
    // the chart reads down, the other way round.
    const blocks = group.map((p) => block(p) ?? { x: p.x - 600, y: p.y - 600, w: 1200, h: 1200 });
    const [left, top] = [d.x - 600, d.y - 600];
    const xs = s.horizontal ? [left, left + 1200] : blocks.flatMap((b) => [b.x, b.x + b.w]);
    const ys = s.horizontal ? blocks.flatMap((b) => [b.y, b.y + b.h]) : [top, top + 1200];
    const cx = within(px(d.x) - w / 2, s.width - w);
    const cy = within(px(d.y) - h / 2, s.height - h);
    const beside = [
      [px(Math.max(...xs)) + 8, cy],
      [px(Math.min(...xs)) - 8 - w, cy],
    ];
    const under = [
      [cx, px(Math.max(...ys)) + 8],
      [cx, px(Math.min(...ys)) - 8 - h],
    ];
    const spot = (s.horizontal ? [...under, ...beside] : [...beside, ...under]).find(
      ([x = 0, y = 0]) => x >= 0 && y >= 0 && x + w <= s.width && y + h <= s.height,
    );
    if (spot) set(tip, { transform: `translate(${spot.map(round).join(" ")})` });
    else tip.remove();
    return !!spot;
  }

  const focused = (): boolean => !!root.querySelector(":focus");
  const refresh = (): void => show(hover >= 0 ? hover : focused() ? active : -1);

  /** Moves the tab stop. */
  function move(i: number): void {
    marks[active]?.setAttribute("tabindex", "-1");
    active = i;
    marks[active]?.setAttribute("tabindex", "0");
  }

  /** The next point of the same series, or this one at the end. */
  function along(step: 1 | -1): number {
    const { series } = s.points[active]!;
    let i = active + step;
    while (s.points[i] && s.points[i]!.series !== series) i += step;
    return s.points[i] ? i : active;
  }

  function pick(i: number): void {
    const point = s.points[i];
    if (!point) return;
    const before = marks[picked];
    if (before) set(before, pickedLook(false));
    picked = i;
    move(i);
    set(marks[i]!, pickedLook(true));
    options.onPick?.({ point, index: i, label: label(s, point) });
  }

  function pointAt(e: MouseEvent): number {
    const r = root.getBoundingClientRect();
    const sx = r.width ? (100 * s.width) / r.width : 100;
    const sy = r.height ? (100 * s.height) / r.height : 100;
    return nearest(s, (e.clientX - r.left) * sx, (e.clientY - r.top) * sy);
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
    const heads = [s.xLabel, s.yLabel];
    if (s.horizontal) heads.reverse();
    row(html(table, "thead"), several ? ["Series", ...heads] : heads, true);
    const body = html(table, "tbody");
    for (const d of s.points) {
      row(body, several ? [s.series[d.series] ?? "", ...words(s, d)] : words(s, d), false);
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
  root.addEventListener("click", (e) => {
    const i = pointAt(e);
    // A finger is gone by now, and the card with it. Focus brings it back.
    if (hover < 0) marks[i]?.focus({ preventScroll: true });
    pick(i);
  });
  root.addEventListener("focusin", (e) => {
    const i = marks.indexOf(e.target as SVGElement);
    if (i >= 0) move(i);
    hover = -1; // a pointer at rest does not hide the focus
    refresh();
  });
  root.addEventListener("focusout", refresh);
  root.addEventListener("keydown", (e) => {
    const n = marks.length;
    // Alt and the left arrow go back a page; leave such keys to the browser.
    if (!n || e.altKey || e.ctrlKey || e.metaKey) return;
    const page = Math.max(1, Math.round(n / 10));
    // Along the chart, the arrows follow one series. Across it, they visit
    // every point, so all the series at one place.
    const [next, back, down, up] = s.horizontal
      ? ["ArrowDown", "ArrowUp", "ArrowRight", "ArrowLeft"]
      : ["ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp"];
    const to: Record<string, number> = {
      [next!]: along(1),
      [back!]: along(-1),
      [down!]: active + 1,
      [up!]: active - 1,
      PageDown: active + page,
      PageUp: active - page,
      Home: 0,
      End: n - 1,
    };
    const i = to[e.key];
    if (i !== undefined) {
      e.preventDefault();
      move(within(i, n - 1));
      marks[active]?.focus();
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      pick(active);
    } else if (e.key === "Escape") {
      show(-1);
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
  // The stylesheet animates this first drawing, and no later one.
  const first = root.querySelector("g")!;
  first.setAttribute("class", s.horizontal ? "tl-enter tl-across" : "tl-enter");
  first.addEventListener("animationend", () => first.removeAttribute("class"));

  return {
    update(next) {
      if (next === s) return;
      check(next);
      const hadFocus = focused();
      const before = s.points[picked];
      const after = next.points[picked];
      const changed = next.summary !== s.summary;
      s = next;
      active = within(active, s.points.length - 1);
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

function check({ version }: Scene): void {
  if (version === 1) return;
  const old = version > 1 ? "@tickline/dom" : "the tickline crate";
  throw new Error(`This @tickline/dom draws version 1 scenes, not version ${version}. Update ${old}.`);
}

/** Where a point is along the chart, and its value there. */
function words({ horizontal }: Scene, { xText, yText }: Datum): [string, string] {
  return horizontal ? [yText, xText] : [xText, yText];
}

/** A point's words: "Squat, 5 Jan 2026: 140", or "5 Jan 2026: 140" when its series has no name. */
function label(s: Scene, d: Datum): string {
  const name = s.series[d.series];
  return `${name ? `${name}, ` : ""}${words(s, d).join(": ")}`;
}

/**
 * The point a pointer at `(x, y)` snaps to: the nearest across, then up or
 * down, and the top one where several meet; the other way round when the chart
 * is horizontal. -1 when there are none.
 */
function nearest({ points, horizontal }: Scene, x: number, y: number): number {
  let best = -1;
  let least = [Infinity, Infinity];
  points.forEach((d, i) => {
    const gap = [Math.abs(d.x - x), Math.abs(d.y - y)];
    if (horizontal) gap.reverse();
    if (gap[0]! < least[0]! || (gap[0] === least[0] && gap[1]! <= least[1]!)) {
      best = i;
      least = gap;
    }
  });
  return best;
}

/** The CSS colour that an item's paint stands for. */
function paint({ theme }: Scene, name: string | undefined): string | undefined {
  return name && (theme[name] ?? name);
}

/**
 * Draws an item exactly as `Scene::to_svg` does. `fades` has the ids of the
 * gradients drawn so far. Returns false for a type it does not know.
 */
function shape(parent: Element, s: Scene, item: Item, fades: Map<string, string>, chart: string): boolean {
  const drawn = outline(s, item);
  if (!drawn) return false;
  const [tag, attrs, text] = drawn;
  const { fill, stroke, dashed } = item;
  const [top, bottom] = item.opacity ?? [100, 100];
  const name = { class: item.class, color: paint(s, fill ?? stroke) };
  let inside = fill ? "currentColor" : "none";
  if (fill && top !== bottom) {
    const key = [item.class, fill, top, bottom, item.sideways].join();
    const id = fades.get(key) ?? `${chart}-fade-${fades.size}`;
    if (!fades.has(key)) {
      fades.set(key, id);
      const fade = svg(parent, "linearGradient", { ...name, id, ...(item.sideways ? {} : { x2: 0, y2: 1 }) });
      svg(fade, "stop", { "stop-color": "currentColor", "stop-opacity": px(top) });
      svg(fade, "stop", { offset: 1, "stop-color": "currentColor", "stop-opacity": px(bottom) });
    }
    // A bar stays a bar if its gradient goes missing.
    inside = `url(#${id})${item.type === "rect" ? " currentColor" : ""}`;
  }
  const look = {
    fill: inside,
    stroke: fill ? paint(s, stroke) : "currentColor",
    "stroke-width": stroke && item.strokeWidth !== 100 ? px(item.strokeWidth ?? 0) : null,
    "paint-order": item.type === "text" && stroke ? "stroke" : null,
    "stroke-dasharray": dashed ? "4 4" : null,
    "stroke-linecap": dashed ? "butt" : null,
    opacity: top === bottom && top !== 100 ? px(top) : null,
  };
  svg(parent, tag, { ...name, ...attrs, ...look }, text);
  return true;
}

/** An item's element: its tag, where it goes, and its words. */
function outline(s: Scene, item: Item): [tag: string, attrs: Attrs, text?: string] | undefined {
  switch (item.type) {
    case "line":
    case "polygon": {
      const points = item.points.map(([x, y]) => `${px(x)},${px(y)}`).join(" ");
      return [item.type === "line" ? "polyline" : "polygon", { points }];
    }
    case "rect": {
      const { x, y, w, h, radii: [a, b, c, d] = [0, 0, 0, 0] } = item;
      if (a === b && b === c && c === d) {
        return ["rect", { x: px(x), y: px(y), width: px(w), height: px(h), rx: a ? px(a) : null }];
      }
      // Clockwise from the left end of the top edge.
      const turn = (r: number, dx: number, dy: number): string =>
        r ? `a${px(r)} ${px(r)} 0 0 1 ${px(r * dx)} ${px(r * dy)}` : "";
      const path =
        `M${px(x + a)} ${px(y)}h${px(w - a - b)}${turn(b, 1, 1)}v${px(h - b - c)}${turn(c, -1, 1)}` +
        `h${px(d + c - w)}${turn(d, -1, -1)}v${px(a + d - h)}${turn(a, 1, -1)}z`;
      return ["path", { d: path }];
    }
    case "circle":
      return ["circle", { cx: px(item.x), cy: px(item.y), r: px(item.r) }];
    case "text": {
      const attrs = {
        x: px(item.x),
        y: px(item.y),
        "text-anchor": item.anchor === "start" ? null : item.anchor,
        "font-size": item.size === s.fontSize ? null : item.size,
        "font-weight": item.bold ? 600 : null,
      };
      return ["text", attrs, item.text];
    }
    default:
      return undefined;
  }
}

function same(a: Datum, b: Datum): boolean {
  return a.series === b.series && a.xText === b.xText && a.yText === b.yText;
}

/** Hundredths to a whole: 150 is 1.5 pixels, and 36 percent is 0.36. */
function px(v: number): number {
  return v / 100;
}

function round(v: number): number {
  return Math.round(v * 100) / 100;
}

/** The nearest number from 0 to `most`. */
function within(v: number, most: number): number {
  return Math.max(0, Math.min(v, most));
}

/** A name short enough for the card. */
function cut(text: string): string {
  const letters = [...text];
  return letters.length > 28 ? `${letters.slice(0, 27).join("")}…` : text;
}

/** The text's width in pixels: measured by the browser, or estimated where it can't. */
function width(text: SVGElement, size: number): number {
  const t = text as SVGTextContentElement;
  const measured = typeof t.getComputedTextLength === "function" ? t.getComputedTextLength() : 0;
  return measured || (text.textContent ?? "").length * size * 0.6;
}

/** Sets attributes; one without a value is removed. */
function set<E extends Element>(e: E, attrs: Attrs): E {
  for (const [name, value] of Object.entries(attrs)) {
    if (value === null || value === undefined) e.removeAttribute(name);
    else e.setAttribute(name, String(value));
  }
  return e;
}

function svg(parent: Element, tag: string, attrs: Attrs = {}, text = ""): SVGElement {
  const e = set(parent.ownerDocument.createElementNS(NS, tag), attrs) as SVGElement;
  e.textContent = text;
  return parent.appendChild(e);
}

function html<K extends keyof HTMLElementTagNameMap>(
  parent: Element,
  tag: K,
  attrs: Attrs = {},
): HTMLElementTagNameMap[K] {
  return parent.appendChild(set(parent.ownerDocument.createElement(tag), attrs));
}
