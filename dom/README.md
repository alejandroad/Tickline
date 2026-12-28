# @tickline/dom

Draws a [Tickline](https://github.com/alejandroad/Tickline) chart in the browser:
the chart as SVG, a card with the values under the pointer, keyboard focus that
moves from point to point, and a table of every point. No dependencies, about
6 KB gzipped.

Tickline's Rust crate computes the chart and writes it as JSON with
`Scene::to_json`. This package only draws it, so the browser does no layout
and every host shows the same chart.

```ts
import { render } from "@tickline/dom";
import "@tickline/dom/tickline.css";

const chart = render(element, JSON.parse(json), {
  onPick: ({ label }) => console.log(label), // "Squat, 5 Jan 2026: 140 kg"
});

chart.update(nextScene); // new data, or the same data at a new width
chart.destroy();
```

`render` adds the chart at the end of `element`: the SVG, a "Show as table"
button, the table, and a note for screen readers.

## Installing

It isn't on npm yet. Install the package file from a GitHub release:

```sh
npm install https://github.com/alejandroad/Tickline/releases/download/v1.0.0/tickline-dom-1.0.0.tgz
```

Your lockfile records its checksum, and `pnpm add` and `yarn add` take the same
address.

## What it does

| For | It gives |
|-----|----------|
| Pointer | A ring on every series at the nearest place, and a card with their values. A click picks the nearest point. Touch works too: a tap keeps the card, and a sideways drag moves it. |
| Keyboard | One tab stop, then the keys below. |
| Screen readers | The chart is a list box named by its title and described by its summary, and each point is an option with its words. When `update` brings new data, the new summary is read out. |
| Anyone | "Show as table" lists every point, with the axes' names as headings. |

| Key | Moves to |
|-----|----------|
| <kbd>←</kbd> <kbd>→</kbd> | The series' previous or next point |
| <kbd>↑</kbd> <kbd>↓</kbd> | The previous or next point of any series, so the others at the same place |
| <kbd>Page Up</kbd> <kbd>Page Down</kbd> | A tenth of the points back or on |
| <kbd>Home</kbd> <kbd>End</kbd> | The first or last point |

<kbd>Enter</kbd> or <kbd>Space</kbd> picks the point, and <kbd>Esc</kbd> hides
the card. On a chart that reads down, such as horizontal bars, the two pairs of
arrows trade places.

## Colours

A chart has the colours of its theme in Rust, and needs no CSS. To let it follow
the page, make it with `Theme::css()`: each colour is then a CSS variable, and
switching the page between light and dark recolours the chart where it stands.

`tickline.css` sets those variables, to the values of `Theme::light()` and
`Theme::dark()`. Dark follows the reader's system. If your page chooses for
itself, put the class `light` or `dark`, or `data-theme="light"` or `"dark"`, on
`<html>` or on any element around the chart. Paper is always light.

To use your own colours, set the variables in your stylesheet. Yours win,
whichever file comes first:

```css
:root {
  --tl-series-0: rebeccapurple;
}
```

They are `--tl-ink`, `--tl-muted`, `--tl-grid`, `--tl-surface`, `--tl-series-0`
to `7` and `--tl-level-0` to `4`. `--tl-surface` is what the chart sits on: it
fills the card, and rings the markers.

Every shape also takes its colour from the CSS `color` property, so one rule
recolours a series' line, area, dots, legend, ring and place in the card:

```css
.tl-series-0 {
  color: rebeccapurple;
}
```

## The stylesheet

`tickline.css` is optional. Apart from the colours, it gives the card a shadow,
styles the button and the table, adapts the chart to high-contrast mode, hides
the screen reader note from view, and animates a chart's first drawing for
readers who have not asked for less motion.

These are the classes to style by, besides those the
[crate](https://github.com/alejandroad/Tickline#readme) gives to shapes:

| Class | On |
|-------|----|
| `tl-crosshair`, `tl-ring` | The line across the chart, and the ring on each point |
| `tl-tip`, `tl-card` | The card, and the box behind its words |
| `tl-point` | Each point's focus target; `[aria-selected="true"]` when picked |
| `tl-toggle`, `tl-table` | The table's button and the table |
| `tl-live` | The note for screen readers |
| `tl-enter` | The shapes, while the first drawing is animated |

## Resizing

A scene is laid out for one width. When the element resizes, ask Tickline for
a scene at the new width and pass it to `update`. The focused point, a pick and
an open table stay.

```ts
new ResizeObserver(async ([entry]) => {
  chart.update(await sceneFor(entry.contentRect.width)); // debounce this
}).observe(element);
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

Any 1.x of this package draws scenes from any 1.x of the `tickline` crate. When a
newer crate writes a shape that this package does not know, the shape is skipped
with a warning in the console, and keys it does not know are ignored. A scene
whose `version` is higher than 1 throws an error that asks you to update the
package.

## Licence

MIT
