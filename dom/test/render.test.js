// Tests against the Rust crate's own snapshot: the same scene, drawn by the
// SVG writer in Rust and by this package, must give the same shapes.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { render } from "../src/index.ts";

const snapshot = (name) => readFileSync(new URL(`../../tests/snapshots/${name}`, import.meta.url), "utf8");
const scene = JSON.parse(snapshot("small-line.json"));

function setup(s = scene, options) {
  const { window } = new JSDOM("<!DOCTYPE html><body></body>");
  const parent = window.document.body;
  const chart = render(parent, s, options);
  const svg = parent.querySelector("svg");
  const points = [...svg.querySelectorAll(".tl-point")];
  const key = (target, key) => target.dispatchEvent(new window.KeyboardEvent("keydown", { key, bubbles: true }));
  const pointer = (type, clientX, clientY) =>
    svg.dispatchEvent(new window.MouseEvent(type, { clientX, clientY, bubbles: true }));
  return { window, document: window.document, parent, chart, svg, points, key, pointer };
}

const attributes = (e) => Object.fromEntries([...e.attributes].map((a) => [a.name, a.value]));

test("draws the same shapes as the Rust SVG writer", () => {
  const { svg } = setup();
  const rust = new JSDOM(snapshot("small-line.svg"), { contentType: "image/svg+xml" }).window.document;
  const expected = [...rust.documentElement.children].filter((e) => !["title", "desc"].includes(e.localName));
  const drawn = [...svg.querySelector('g[aria-hidden="true"]').children];
  assert.equal(drawn.length, expected.length);
  drawn.forEach((e, i) => {
    assert.equal(e.localName, expected[i].localName);
    assert.deepEqual(attributes(e), attributes(expected[i]));
    assert.equal(e.textContent, expected[i].textContent);
  });
  for (const name of ["width", "height", "viewBox", "font-size", "font-family", "class"]) {
    assert.equal(svg.getAttribute(name), rust.documentElement.getAttribute(name), name);
  }
});

test("is a list of points with a name and a description", () => {
  const { svg, points, document } = setup();
  assert.equal(svg.getAttribute("role"), "listbox");
  assert.equal(document.getElementById(svg.getAttribute("aria-labelledby")).textContent, "Squat");
  assert.equal(document.getElementById(svg.getAttribute("aria-describedby")).textContent, scene.summary);
  assert.deepEqual(
    points.map((p) => [p.getAttribute("role"), p.getAttribute("aria-label")]),
    [
      ["option", "Squat, 1: 100"],
      ["option", "Squat, 2: 105"],
      ["option", "Record, 2: 105"],
      ["option", "Squat, 3: 102.5"],
    ],
  );
  assert.deepEqual(
    points.map((p) => p.getAttribute("tabindex")),
    ["0", "-1", "-1", "-1"],
  );
});

test("the keyboard moves the focus from point to point", () => {
  const { points, document, key, svg } = setup();
  points[0].focus();
  assert.equal(document.activeElement, points[0]);
  assert.equal(svg.querySelector(".tl-cursor").getAttribute("visibility"), "visible");

  const steps = [
    ["ArrowRight", 1],
    ["ArrowDown", 2],
    ["End", 3],
    ["ArrowRight", 3],
    ["ArrowLeft", 2],
    ["Home", 0],
    ["ArrowUp", 0],
    ["PageDown", 1],
  ];
  for (const [name, expected] of steps) {
    key(document.activeElement, name);
    assert.equal(document.activeElement, points[expected], name);
    assert.deepEqual(
      points.map((p) => p.getAttribute("tabindex")),
      points.map((_, i) => (i === expected ? "0" : "-1")),
      name,
    );
  }
  assert.equal(svg.querySelector(".tl-crosshair").getAttribute("x1"), "128.5");

  points[1].blur();
  assert.equal(svg.querySelector(".tl-cursor").getAttribute("visibility"), "hidden");
});

test("Enter and Space pick the focused point", () => {
  const picks = [];
  const { points, key } = setup(scene, { onPick: (p) => picks.push(p) });
  points[0].focus();
  key(points[0], "Enter");
  key(points[0], "End");
  key(points[3], " ");
  assert.deepEqual(
    picks.map((p) => [p.index, p.label, p.point.yText]),
    [
      [0, "Squat, 1: 100", "100"],
      [3, "Squat, 3: 102.5", "102.5"],
    ],
  );
  assert.equal(points[0].getAttribute("aria-selected"), null);
  assert.equal(points[3].getAttribute("aria-selected"), "true");
});

test("the crosshair snaps to the nearest point, and a click picks it", () => {
  const picks = [];
  // jsdom lays nothing out, so a client pixel is a scene pixel here.
  const { svg, pointer, points } = setup(scene, { onPick: (p) => picks.push(p.index) });
  const cursor = svg.querySelector(".tl-cursor");

  pointer("pointermove", 236, 60);
  assert.equal(cursor.getAttribute("visibility"), "visible");
  assert.equal(svg.querySelector(".tl-crosshair").getAttribute("x1"), "228");
  assert.equal(svg.querySelector(".tl-tip text").textContent, "Squat, 3: 102.5");

  pointer("pointermove", 120, 10);
  assert.equal(svg.querySelector(".tl-tip text").textContent, "Squat, 2: 105");

  pointer("click", 30, 90);
  assert.deepEqual(picks, [0]);
  assert.equal(points[0].getAttribute("tabindex"), "0");

  svg.dispatchEvent(new svg.ownerDocument.defaultView.MouseEvent("pointerleave"));
  assert.equal(cursor.getAttribute("visibility"), "hidden");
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
  assert.equal(table.querySelector("caption").textContent, "Squat");
  const rows = [...table.querySelectorAll("tr")].map((tr) => [...tr.children].map((c) => c.textContent));
  assert.deepEqual(rows, [
    ["Series", "x", "y"],
    ["Squat", "1", "100"],
    ["Squat", "2", "105"],
    ["Record", "2", "105"],
    ["Squat", "3", "102.5"],
  ]);

  toggle.click();
  assert.equal(table.hidden, true);
  assert.equal(toggle.textContent, "Show as table");
});

test("an update keeps the focus and the table, and announces new data", () => {
  const { chart, parent, document, points, key } = setup();
  const live = parent.querySelector(".tl-live");
  parent.querySelector(".tl-toggle").click();
  points[0].focus();
  key(points[0], "End");

  chart.update({ ...scene, width: 480 }); // a resize
  assert.equal(live.textContent, "");
  let now = [...parent.querySelectorAll(".tl-point")];
  assert.equal(document.activeElement, now[3]);
  assert.equal(parent.querySelector("svg").getAttribute("width"), "480");

  const fewer = { ...scene, summary: "Squat: 1 point, 1: 100.", points: scene.points.slice(0, 1) };
  chart.update(fewer);
  assert.equal(live.textContent, "Squat: 1 point, 1: 100.");
  now = [...parent.querySelectorAll(".tl-point")];
  assert.equal(now.length, 1);
  assert.equal(document.activeElement, now[0]);
  assert.equal(parent.querySelectorAll(".tl-table tbody tr").length, 1);
});

test("a pick survives a resize but not new data", () => {
  const { chart, parent, points, key } = setup();
  points[3].focus();
  key(points[3], "Enter");
  chart.update({ ...scene, height: 200 });
  assert.equal(parent.querySelectorAll('[aria-selected="true"]').length, 1);
  chart.update({ ...scene, points: scene.points.map((p) => ({ ...p, yText: "0" })) });
  assert.equal(parent.querySelectorAll('[aria-selected="true"]').length, 0);
});

test("an empty chart is an image with nothing to focus", () => {
  const empty = { ...scene, title: "", summary: "No data.", items: [], points: [], series: [] };
  const { svg, parent } = setup(empty);
  assert.equal(svg.getAttribute("role"), "img");
  assert.equal(svg.querySelector("title").textContent, "No data.");
  assert.equal(svg.querySelector("desc"), null);
  assert.equal(svg.getAttribute("aria-describedby"), null);
  assert.equal(parent.querySelectorAll("[tabindex]").length, 0);
  assert.equal(parent.querySelector(".tl-toggle").hidden, true);
});

test("sets no style anywhere, for a strict content security policy", () => {
  const { parent, points, pointer } = setup();
  points[0].focus();
  pointer("pointermove", 100, 50);
  parent.querySelector(".tl-toggle").click();
  assert.deepEqual([...parent.querySelectorAll("[style]")], []);
});

test("destroy removes everything", () => {
  const { chart, parent } = setup();
  chart.destroy();
  assert.equal(parent.children.length, 0);
});

test("draws every chart in the gallery", async (t) => {
  // The gallery's JSON, when `cargo run --example gallery` has written it.
  const dir = new URL("../../target/gallery/", import.meta.url);
  let names;
  try {
    names = (await import("node:fs")).readdirSync(dir).filter((n) => n.endsWith(".json"));
  } catch {
    t.skip("run `cargo run --example gallery` first");
    return;
  }
  for (const name of names) {
    const s = JSON.parse(readFileSync(new URL(name, dir), "utf8"));
    const { svg, points } = setup(s);
    assert.equal(svg.querySelector('g[aria-hidden="true"]').children.length, s.items.length, name);
    assert.equal(points.length, s.points.length, name);
  }
});
