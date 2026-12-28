import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { render } from "../src/index.ts";

const theme = {
  ink: "#111111",
  muted: "#666666",
  grid: "#eeeeee",
  surface: "#ffffff",
  "series-0": "#8800ff",
  "series-1": "#dd1188",
};

/** Two lines with three points each, 100 pixels apart. */
const scene = {
  version: 1,
  width: 320,
  height: 200,
  fontSize: 12,
  fontFamily: "system-ui, sans-serif",
  title: "Lifts",
  summary: "Squat and Bench: 3 points each.",
  xLabel: "Day",
  yLabel: "Load",
  theme,
  plot: { x: 4000, y: 3000, w: 27000, h: 14000 },
  horizontal: false,
  skipped: 0,
  series: ["Squat", "Bench"],
  items: [
    line("tl-axis", "muted", [[4000, 17000], [31000, 17000]]),
    line("tl-line tl-series-0 squat", "series-0", [[5000, 6000], [15000, 5000], [25000, 4000]]),
    line("tl-line tl-series-1", "series-1", [[5000, 12000], [15000, 11000], [25000, 10000]]),
  ],
  points: [
    datum(5000, 6000, 0, "Mon", "100 kg"),
    datum(5000, 12000, 1, "Mon", "60 kg"),
    datum(15000, 5000, 0, "Tue", "105 kg"),
    datum(15000, 11000, 1, "Tue", "62.5 kg"),
    datum(25000, 4000, 0, "Wed", "110 kg"),
    datum(25000, 10000, 1, "Wed", "65 kg"),
  ],
};

/** Two bars that lie down, under each other. */
const lying = {
  ...scene,
  horizontal: true,
  series: [""],
  xLabel: "Sets",
  yLabel: "Lift",
  items: [bar(4000, 4000, 20000, 4000), bar(4000, 10000, 10000, 4000)],
  points: [datum(24000, 6000, 0, "20", "Squat"), datum(14000, 12000, 0, "10", "Bench")],
};

function line(name, stroke, points) {
  return { type: "line", class: name, stroke, strokeWidth: 250, points };
}

function bar(x, y, w, h) {
  return { type: "rect", class: "tl-bar tl-series-0", fill: "series-0", x, y, w, h };
}

function datum(x, y, series, xText, yText) {
  return { x, y, series, row: 0, xText, yText };
}

function setup(s = scene, options) {
  const { window } = new JSDOM("<!DOCTYPE html><body></body>");
  const parent = window.document.body;
  const chart = render(parent, s, options);
  const svg = parent.querySelector("svg");
  const points = [...svg.querySelectorAll(".tl-point")];
  const key = (name, init) => {
    const event = new window.KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true, ...init });
    window.document.activeElement.dispatchEvent(event);
    return event;
  };
  // jsdom lays nothing out, so a client pixel is a scene pixel here.
  const pointer = (type, clientX, clientY) =>
    svg.dispatchEvent(new window.MouseEvent(type, { clientX, clientY, bubbles: true }));
  return { window, document: window.document, parent, chart, svg, points, key, pointer };
}

const attributes = (e) => Object.fromEntries([...e.attributes].map((a) => [a.name, a.value]));
const texts = (parent, selector) => [...parent.querySelectorAll(selector)].map((e) => e.textContent);
const drawing = (svg) => [...svg.querySelector("g").children];

/** The card's lines of text, each as "name value", from top to bottom. */
function card(svg) {
  const rows = new Map();
  for (const t of svg.querySelectorAll(".tl-tip text")) {
    const y = t.getAttribute("y");
    // The value is written before the name, so that it can be measured.
    rows.set(y, [t.textContent, ...(rows.get(y) ?? [])]);
  }
  return [...rows.values()].map((row) => row.join(" "));
}

// The gallery holds what the Rust side writes for one of everything, as JSON
// and as SVG. Without it, the tests below that compare the two cannot run.
const gallery = new URL("../../target/gallery/", import.meta.url);
const names = existsSync(gallery)
  ? readdirSync(gallery).flatMap((n) => (n.endsWith(".json") ? [n.slice(0, -".json".length)] : []))
  : [];
const missing = names.length ? false : "no gallery: run `cargo run --example gallery` in the repository's root";
if (missing) {
  console.error(`\n  NOT COMPARED WITH RUST: ${missing}\n`);
  if (process.env.CI) throw new Error(missing);
}
const read = (name) => readFileSync(new URL(name, gallery), "utf8");
const scenes = names.map((name) => [name, JSON.parse(read(`${name}.json`))]);

test("draws every chart in the gallery as the Rust SVG writer does", { skip: missing }, () => {
  // A gradient's id is its own business, as long as its shapes use it.
  const plain = (elements) => {
    const ids = elements.filter((e) => e.id).map((e) => e.id);
    assert.equal(new Set(ids).size, ids.length, "every id once");
    const name = (value) => ids.reduce((v, id, i) => (v === id ? `fade-${i}` : v.replace(`url(#${id})`, `url(#fade-${i})`)), value);
    const tree = (e) => ({
      tag: e.localName,
      attributes: Object.fromEntries(Object.entries(attributes(e)).map(([k, v]) => [k, name(v)])),
      inside: e.children.length ? [...e.children].map(tree) : e.textContent,
    });
    return elements.map(tree);
  };
  for (const [name, s] of scenes) {
    const rust = new JSDOM(read(`${name}.svg`), { contentType: "image/svg+xml" }).window.document.documentElement;
    const { svg } = setup(s);
    const expected = [...rust.children].filter((e) => !["title", "desc"].includes(e.localName));
    assert.deepEqual(plain(drawing(svg)), plain(expected), name);
    for (const { name: attribute, value } of rust.attributes) {
      if (attribute !== "xmlns" && attribute !== "role") assert.equal(svg.getAttribute(attribute), value, name);
    }
    assert.equal(svg.querySelector("title").textContent, rust.querySelector("title").textContent, name);
    assert.equal(svg.querySelector("desc")?.textContent, rust.querySelector("desc")?.textContent, name);
  }
});

test("the stylesheet has the colours of Rust's light and dark themes", { skip: missing }, () => {
  const css = readFileSync(new URL("../tickline.css", import.meta.url), "utf8");
  const blocks = [...css.matchAll(/:where\((.*)\) \{([^}]*)\}/g)].map(([, selector, body]) => [
    selector,
    Object.fromEntries([...body.matchAll(/--tl-([\w-]+): ([^;]+);/g)].map(([, name, value]) => [name, value])),
  ]);
  const { theme: light } = JSON.parse(read("lines-light.json"));
  const { theme: dark } = JSON.parse(read("lines-dark.json"));
  assert.deepEqual(blocks, [
    [':root, .light, [data-theme="light"]', light],
    [':root:not(.light, [data-theme="light"])', dark],
    ['.dark, [data-theme="dark"]', dark],
  ]);
});

test("the card stays in the chart and off its point, at every point of the gallery", { skip: missing }, () => {
  for (const [name, s] of scenes) {
    const { svg, points } = setup(s);
    points.forEach((point, i) => {
      point.focus();
      assert.ok(svg.querySelector(".tl-ring"), name);
      const tip = svg.querySelector(".tl-tip");
      if (!tip) {
        assert.match(name, /sparkline/, "only a sparkline has no room");
        return;
      }
      const [x, y] = tip.getAttribute("transform").match(/[\d.-]+/g).map(Number);
      const box = attributes(tip.querySelector(".tl-card"));
      const [right, bottom] = [x + Number(box.width), y + Number(box.height)];
      assert.ok(x >= 0 && y >= 0 && right <= s.width && bottom <= s.height, `${name}: point ${i} leaves the chart`);
      const [px, py] = [s.points[i].x / 100, s.points[i].y / 100];
      assert.ok(px < x || px > right || py < y || py > bottom, `${name}: point ${i} is covered`);
    });
  }
});

test("paints with the scene's theme, or with a colour as it is", () => {
  const circle = (fill, more) => ({ type: "circle", class: "tl-dot", fill, x: 150, y: -5, r: 300, ...more });
  const css = { ...theme, "series-0": "var(--tl-series-0, #8800ff)" };
  const items = [circle("series-0"), circle("hotpink", { stroke: "surface", strokeWidth: 200 }), circle("ink", { opacity: [60, 60] })];
  const { svg } = setup({ ...scene, theme: css, items });
  const dot = { class: "tl-dot", fill: "currentColor", cx: "1.5", cy: "-0.05", r: "3" };
  assert.deepEqual(drawing(svg).map(attributes), [
    { ...dot, color: "var(--tl-series-0, #8800ff)" },
    { ...dot, color: "hotpink", stroke: "#ffffff", "stroke-width": "2" },
    { ...dot, color: "#111111", opacity: "0.6" },
  ]);
});

test("charts on one page share no gradient", () => {
  const { parent, svg } = setup({ ...lying, items: lying.items.map((i) => ({ ...i, opacity: [64, 100], sideways: true })) });
  render(parent, { ...lying, items: [{ ...lying.items[0], opacity: [100, 64] }] });
  assert.equal(svg.querySelectorAll("linearGradient").length, 1, "two like bars share one");
  const ids = [...parent.querySelectorAll("[id]")].map((e) => e.id);
  assert.equal(new Set(ids).size, ids.length);
  for (const shape of parent.querySelectorAll(".tl-bar[fill]")) {
    const [, id] = shape.getAttribute("fill").match(/^url\(#(.*)\) currentColor$/);
    assert.equal(shape.closest("svg").querySelector("linearGradient").id, id);
  }
});

test("skips shapes and keys from a later version, and warns once", (t) => {
  const warn = t.mock.method(console, "warn", () => {});
  const star = { type: "star", class: "tl-star", fill: "ink", spikes: 5 };
  const items = [star, { ...scene.items[0], glow: true }, star];
  const { svg, chart } = setup({ ...scene, items, mood: "calm" });
  assert.equal(drawing(svg).length, 1);
  chart.update({ ...scene, items });
  assert.equal(warn.mock.callCount(), 1);
  assert.match(warn.mock.calls[0].arguments[0], /"star".*newer @tickline\/dom/);
});

test("refuses a scene of another version, and changes nothing", () => {
  const { window } = new JSDOM("");
  const { body } = window.document;
  assert.throws(() => render(body, { ...scene, version: 2 }), /version 1 scenes, not version 2\. Update @tickline\/dom\./);
  assert.throws(() => render(body, { ...scene, version: undefined }), /Update the tickline crate\./);
  assert.equal(body.children.length, 0);

  const { chart, svg } = setup();
  assert.throws(() => chart.update({ ...scene, version: 2, width: 999 }), /Update/);
  assert.equal(svg.getAttribute("width"), "320");
});

test("is a list of points with a name and a description", () => {
  const { svg, points, document } = setup();
  assert.equal(svg.getAttribute("role"), "listbox");
  assert.equal(document.getElementById(svg.getAttribute("aria-labelledby")).textContent, "Lifts");
  assert.equal(document.getElementById(svg.getAttribute("aria-describedby")).textContent, scene.summary);
  assert.deepEqual(
    points.map((p) => [p.getAttribute("role"), p.getAttribute("aria-label"), p.getAttribute("tabindex")]),
    [
      ["option", "Squat, Mon: 100 kg", "0"],
      ["option", "Bench, Mon: 60 kg", "-1"],
      ["option", "Squat, Tue: 105 kg", "-1"],
      ["option", "Bench, Tue: 62.5 kg", "-1"],
      ["option", "Squat, Wed: 110 kg", "-1"],
      ["option", "Bench, Wed: 65 kg", "-1"],
    ],
  );
  assert.deepEqual(
    setup(lying).points.map((p) => p.getAttribute("aria-label")),
    ["Squat: 20", "Bench: 10"],
  );
});

function walk({ points, document, key }, steps) {
  points[0].focus();
  for (const [name, expected] of steps) {
    assert.ok(key(name).defaultPrevented, name);
    assert.equal(points.indexOf(document.activeElement), expected, name);
    assert.deepEqual(
      points.map((p) => p.getAttribute("tabindex")),
      points.map((_, i) => (i === expected ? "0" : "-1")),
      name,
    );
  }
}

test("left and right follow a series, up and down visit every point", () => {
  const chart = setup();
  walk(chart, [
    ["ArrowRight", 2],
    ["ArrowDown", 3],
    ["ArrowRight", 5],
    ["ArrowRight", 5],
    ["ArrowLeft", 3],
    ["ArrowUp", 2],
    ["ArrowLeft", 0],
    ["ArrowUp", 0],
    ["End", 5],
    ["PageUp", 4],
    ["PageDown", 5],
    ["Home", 0],
  ]);
  assert.equal(chart.svg.querySelector(".tl-crosshair").getAttribute("x1"), "50");
  assert.equal(chart.key("ArrowLeft", { altKey: true }).defaultPrevented, false, "back a page");

  chart.key("Escape");
  assert.equal(chart.svg.querySelector(".tl-tip"), null);
  chart.key("End");
  assert.ok(chart.svg.querySelector(".tl-tip"));
  chart.document.activeElement.blur();
  assert.equal(chart.svg.querySelector(".tl-cursor").children.length, 0);
});

test("on a chart that reads down, up and down follow a series", () => {
  const two = { ...lying, points: lying.points.flatMap((p) => [p, { ...p, x: p.x + 100, series: 1 }]) };
  walk(setup(two), [
    ["ArrowDown", 2],
    ["ArrowRight", 3],
    ["ArrowUp", 1],
    ["ArrowLeft", 0],
  ]);
});

test("Enter and Space pick the focused point", () => {
  const picks = [];
  const { points, key } = setup(scene, { onPick: (p) => picks.push(p) });
  points[0].focus();
  key("Enter");
  key("End");
  key(" ");
  assert.deepEqual(picks, [
    { index: 0, label: "Squat, Mon: 100 kg", point: scene.points[0] },
    { index: 5, label: "Bench, Wed: 65 kg", point: scene.points[5] },
  ]);
  assert.deepEqual([points[0].getAttribute("aria-selected"), points[0].getAttribute("stroke")], [null, null]);
  assert.deepEqual([points[5].getAttribute("aria-selected"), points[5].getAttribute("stroke")], ["true", "#111111"]);
});

test("the pointer snaps to the nearest point across, then up or down", () => {
  const picks = [];
  const { svg, pointer, window } = setup(scene, { onPick: (p) => picks.push(p.index) });
  const nearest = () => svg.querySelector('.tl-ring[r="4.5"]');

  pointer("pointermove", 160, 40);
  assert.deepEqual([nearest().getAttribute("cx"), nearest().getAttribute("cy")], ["150", "50"]);
  pointer("pointermove", 190, 190);
  assert.deepEqual([nearest().getAttribute("cx"), nearest().getAttribute("cy")], ["150", "110"]);
  pointer("click", 10, 40);
  assert.deepEqual(picks, [0]);

  svg.dispatchEvent(new window.MouseEvent("pointerleave"));
  assert.equal(svg.querySelector(".tl-cursor").children.length, 0);
});

test("where points meet, the pointer snaps to the one on top", () => {
  const { svg, pointer } = setup({ ...scene, points: [scene.points[0], { ...scene.points[0], series: 1 }] });
  pointer("pointermove", 50, 60);
  assert.match(svg.querySelector('.tl-ring[r="4.5"]').getAttribute("class"), /tl-series-1/);
});

test("on a chart that reads down, the pointer snaps up or down first", () => {
  const { svg, pointer } = setup(lying);
  pointer("pointermove", 235, 110);
  assert.equal(svg.querySelector(".tl-ring").getAttribute("cy"), "120");
});

test("a tap keeps its card, though the finger has left", () => {
  const { svg, points, pointer, document, window } = setup();
  pointer("pointerdown", 150, 50);
  svg.dispatchEvent(new window.MouseEvent("pointerleave"));
  pointer("click", 150, 50);
  assert.equal(document.activeElement, points[2]);
  assert.ok(svg.querySelector(".tl-tip"));
});

test("moving the focus shows the focused point, wherever the pointer rests", () => {
  const { svg, points, pointer, key } = setup();
  pointer("pointermove", 250, 40);
  points[0].focus();
  key("ArrowDown");
  assert.equal(svg.querySelector('.tl-ring[r="4.5"]').getAttribute("cy"), "120");
});

test("the card has a row for each series there, and marks the nearest", () => {
  const { svg, pointer } = setup();
  pointer("pointermove", 150, 105);
  assert.deepEqual(card(svg), ["Tue", "Squat 105 kg", "Bench 62.5 kg"]);
  const fill = (text) => [...svg.querySelectorAll(".tl-tip text")].find((e) => e.textContent === text).getAttribute("fill");
  assert.deepEqual(["Tue", "Squat", "Bench"].map(fill), [theme.muted, theme.muted, theme.ink]);

  // Swatches and rings carry the series' classes, so one rule recolours all.
  const look = (selector) => [...svg.querySelectorAll(selector)].map((e) => [e.getAttribute("class"), e.getAttribute("color")]);
  assert.deepEqual(look(".tl-tip .tl-swatch"), [
    ["tl-swatch tl-series-0 squat", "#8800ff"],
    ["tl-swatch tl-series-1", "#dd1188"],
  ]);
  assert.deepEqual(look(".tl-ring"), [
    ["tl-ring tl-series-0 squat", "#8800ff"],
    ["tl-ring tl-series-1", "#dd1188"],
  ]);
});

test("a lone series without a name has a card of two lines", () => {
  const { svg, pointer } = setup(lying);
  pointer("pointermove", 100, 60);
  assert.deepEqual(card(svg), ["Squat", "20"]);
  assert.equal(svg.querySelector(".tl-tip .tl-swatch"), null);
  assert.equal(svg.querySelector(".tl-crosshair"), null, "bars need no line");
});

test("the crosshair crosses the way the chart reads", () => {
  const { svg, pointer } = setup({ ...lying, items: [] });
  pointer("pointermove", 100, 60);
  const { x1, x2, y1, y2 } = attributes(svg.querySelector(".tl-crosshair"));
  assert.deepEqual([x1, x2, y1, y2], ["40", "310", "60", "60"]);
});

test("a series drawn twice at a point has one row", () => {
  const { svg, points } = setup({ ...scene, points: scene.points.flatMap((p) => [p, { ...p }]) });
  points[3].focus();
  assert.deepEqual(card(svg), ["Mon", "Squat 100 kg", "Bench 60 kg"]);
});

test("a full card says how many rows it left out, and never the nearest", () => {
  const many = {
    ...scene,
    height: 400,
    series: Array.from({ length: 11 }, (_, i) => `Series ${i}`),
    points: Array.from({ length: 11 }, (_, i) => datum(15000, 3000 + i * 1000, i, "Tue", `${i}`)),
  };
  const { svg, points } = setup(many);
  points[0].focus();
  assert.equal(card(svg).length, 10);
  assert.deepEqual([card(svg)[1], card(svg)[9]], ["Series 0 0", "+3 more"]);
  points[10].focus();
  assert.deepEqual([card(svg)[8], card(svg)[9]], ["Series 10 10", "+3 more"]);

  const low = setup({ ...many, height: 120 });
  low.points[0].focus();
  assert.deepEqual([card(low.svg).length, card(low.svg).at(-1)], [5, "+8 more"], "fewer rows in a low chart");
  assert.equal(low.svg.querySelectorAll(".tl-ring").length, 11, "but every ring");
});

test("a sparkline has only the ring", () => {
  const { svg, points } = setup({ ...scene, height: 32 });
  points[0].focus();
  assert.ok(svg.querySelector(".tl-ring"));
  assert.equal(svg.querySelector(".tl-tip, .tl-crosshair"), null);
});

test("a calendar's day gets an outline", () => {
  const day = { type: "rect", class: "tl-cell tl-level-1", fill: "#c299fe", x: 5000, y: 5000, w: 1000, h: 1000, radii: [200, 200, 200, 200] };
  const { svg, points } = setup({ ...scene, series: [""], items: [day], points: [datum(5500, 5500, 0, "Mon 5 Jan", "13 sets")] });
  points[0].focus();
  const { x, y, width, height, rx, stroke } = attributes(svg.querySelector(".tl-ring"));
  assert.deepEqual([x, y, width, height, rx, stroke], ["48.5", "48.5", "13", "13", "3.5", theme.ink]);
  assert.equal(svg.querySelector(".tl-crosshair"), null);
});

test("shows every point as a table", () => {
  const { parent, document } = setup();
  const toggle = parent.querySelector(".tl-toggle");
  const table = document.getElementById(toggle.getAttribute("aria-controls"));
  assert.equal(table.hidden, true);
  assert.equal(toggle.getAttribute("aria-expanded"), "false");

  toggle.click();
  assert.equal(table.hidden, false);
  assert.equal(toggle.getAttribute("aria-expanded"), "true");
  assert.equal(toggle.textContent, "Hide table");
  assert.equal(table.querySelector("caption").textContent, "Lifts");
  const rows = [...table.querySelectorAll("tr")].map((tr) => texts(tr, "th, td"));
  assert.equal(rows.length, 7);
  assert.deepEqual(rows.slice(0, 3), [
    ["Series", "Day", "Load"],
    ["Squat", "Mon", "100 kg"],
    ["Bench", "Mon", "60 kg"],
  ]);

  toggle.click();
  assert.equal(table.hidden, true);
  assert.equal(toggle.textContent, "Show as table");
});

test("the table of a chart that reads down has its categories first", () => {
  const { parent } = setup(lying);
  parent.querySelector(".tl-toggle").click();
  assert.deepEqual(
    [...parent.querySelectorAll("tr")].map((tr) => texts(tr, "th, td")),
    [
      ["Lift", "Sets"],
      ["Squat", "20"],
      ["Bench", "10"],
    ],
  );
});

test("an update keeps the focus and the table, and announces new data", () => {
  const { chart, parent, document, points, key } = setup();
  const live = parent.querySelector(".tl-live");
  parent.querySelector(".tl-toggle").click();
  points[0].focus();
  key("End");

  chart.update({ ...scene, width: 480 }); // a resize
  assert.equal(live.textContent, "");
  let now = [...parent.querySelectorAll(".tl-point")];
  assert.equal(document.activeElement, now[5]);
  assert.equal(parent.querySelector("svg").getAttribute("width"), "480");
  assert.ok(parent.querySelector(".tl-tip"), "the card is back");

  chart.update({ ...scene, summary: "Squat: 1 point.", points: scene.points.slice(0, 1) });
  assert.equal(live.textContent, "Squat: 1 point.");
  now = [...parent.querySelectorAll(".tl-point")];
  assert.equal(now.length, 1);
  assert.equal(document.activeElement, now[0]);
  assert.equal(parent.querySelectorAll(".tl-table tbody tr").length, 1);
});

test("a pick survives a resize but not new data", () => {
  const { chart, parent, points, key } = setup();
  points[3].focus();
  key("Enter");
  chart.update({ ...scene, height: 220 });
  assert.equal(parent.querySelectorAll('[aria-selected="true"]').length, 1);
  chart.update({ ...scene, points: scene.points.map((p) => ({ ...p, yText: "0" })) });
  assert.equal(parent.querySelectorAll('[aria-selected="true"]').length, 0);
});

test("only the first drawing is animated, and once", () => {
  const { chart, svg, window } = setup();
  assert.equal(svg.querySelector("g").getAttribute("class"), "tl-enter");
  chart.update({ ...scene, width: 480 });
  assert.equal(svg.querySelector("g").getAttribute("class"), null);

  // Else hiding the chart and showing it again would start it over.
  const flat = setup(lying).svg.querySelector("g");
  assert.equal(flat.getAttribute("class"), "tl-enter tl-across");
  flat.firstChild.dispatchEvent(new window.Event("animationend", { bubbles: true }));
  assert.equal(flat.getAttribute("class"), null);
});

test("an empty chart is an image with nothing to focus", () => {
  const empty = { ...scene, title: "", summary: "No data.", items: [], points: [], series: [] };
  const { svg, parent, pointer } = setup(empty);
  assert.equal(svg.getAttribute("role"), "img");
  assert.equal(svg.querySelector("title").textContent, "No data.");
  assert.equal(svg.querySelector("desc"), null);
  assert.equal(svg.getAttribute("aria-describedby"), null);
  assert.equal(parent.querySelectorAll("[tabindex]").length, 0);
  assert.equal(parent.querySelector(".tl-toggle").hidden, true);
  pointer("pointermove", 10, 10);
  pointer("click", 10, 10);
  assert.equal(svg.querySelector(".tl-cursor").children.length, 0);
});

test("sets no style anywhere, for a strict content security policy", () => {
  const { parent, points, pointer } = setup();
  points[0].focus();
  pointer("pointermove", 100, 50);
  parent.querySelector(".tl-toggle").click();
  assert.equal(parent.querySelectorAll("[style], style").length, 0);
});

test("destroy removes everything", () => {
  const { chart, parent } = setup();
  chart.destroy();
  assert.equal(parent.children.length, 0);
});
