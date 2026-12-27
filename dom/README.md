# @tickline/dom

Draws a [Tickline](https://github.com/alejandroad/Tickline) chart in the browser:
the chart as SVG, a crosshair that snaps to the nearest point, keyboard focus
that moves from point to point, and a table of every point. No dependencies,
about 4.5 KB gzipped.

Tickline's Rust crate computes the chart and writes it as JSON with
`Scene::to_json`. This package only draws it, so the browser does no layout
and every host shows the same chart.

```ts
import { render } from "@tickline/dom";

const chart = render(element, JSON.parse(json), {
  onPick: ({ label }) => console.log(label), // "Squat, 5 Jan 2026: 140"
});

chart.update(nextScene); // new data, or the same data at a new width
chart.destroy();
```

`render` adds the chart at the end of `element`: the SVG, a "Show as table"
button, the table, and a note for screen readers.

## Installing

It isn't on npm yet. Install the package file from a GitHub release:

```sh
npm install https://github.com/alejandroad/Tickline/releases/download/v0.1.0/tickline-dom-0.1.0.tgz
```

Your lockfile records its checksum, and `pnpm add` and `yarn add` take the same
address.

## What it does

| For | It gives |
|-----|----------|
| Pointer | A crosshair and the point's words, snapped to the nearest point. A click picks it. |
| Keyboard | One tab stop. Arrow keys move point by point; Home, End, Page Up and Page Down jump; Enter or Space picks. |
| Screen readers | The chart is a list box named by its title and described by its summary, and each point is an option with its words. When `update` brings new data, the new summary is read out. |
| Anyone | "Show as table" lists every point, with the axes' names as headings. |

## Resizing

A scene is laid out for one width. When the element resizes, ask Tickline for
a scene at the new width and pass it to `update`. The focused point, a pick and
an open table stay.

```ts
new ResizeObserver(async ([entry]) => {
  chart.update(await sceneFor(entry.contentRect.width)); // debounce this
}).observe(element);
```

## Styling

The chart looks right with no CSS: shapes carry plain SVG presentation
attributes. Colours come from `currentColor` and your stylesheet, by class:
`tl-line`, `tl-dot`, `tl-bar`, `tl-series-0`, `tl-cell`, `tl-level-4`, and the
roles you gave marks in Rust. This package adds:

| Class | On |
|-------|----|
| `tl-cursor`, `tl-crosshair`, `tl-ring`, `tl-tip` | The crosshair, its ring and the point's words |
| `tl-point` | Each point's focus target; `[aria-selected="true"]` when picked |
| `tl-toggle`, `tl-table` | The table's button and the table |
| `tl-live` | The note for screen readers |

The optional stylesheet hides the screen reader note from view and leaves the
focus ring to the crosshair:

```ts
import "@tickline/dom/tickline.css";
```

## Content security policy

It never sets a `style` attribute or adds a `<style>` element, only attributes
and classes, so it works under `style-src 'self'`. It never uses `innerHTML`.

## React

About 15 lines in your app:

```tsx
import { useEffect, useRef } from "react";
import { render, type Chart, type Scene } from "@tickline/dom";

export function TicklineChart({ scene }: { scene: Scene }) {
  const element = useRef<HTMLDivElement>(null);
  const chart = useRef<Chart | null>(null);
  useEffect(() => {
    const drawn = render(element.current!, scene);
    chart.current = drawn;
    return () => drawn.destroy();
  }, []); // later scenes go through update
  useEffect(() => chart.current?.update(scene), [scene]);
  return <div ref={element} />;
}
```

## Versions

Use the same minor version as the `tickline` crate: `@tickline/dom` 0.1 draws
scenes from `tickline` 0.1. The scene format may change between minor versions
until 1.0.

## Licence

MIT
