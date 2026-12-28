// Draws the gallery's charts. From the repository's root:
//   cargo run --example gallery && (cd dom && npm run build)
//   python3 -m http.server   then open http://localhost:8000/dom/demo/
import { render } from "../dist/index.js";

const charts = [
  "area",
  "lines",
  "bars",
  "grouped-bars",
  "stacked-bars",
  "horizontal-bars",
  "records",
  "pace",
  "scatter",
  "share",
  "calendar",
  "sparkline",
  "empty",
];
const main = document.querySelector("main");

for (const name of charts) {
  const section = main.appendChild(document.createElement("section"));
  const response = await fetch(`../../target/gallery/${name}-light.json`);
  if (!response.ok) {
    section.append(`No ${name}: run \`cargo run --example gallery\` first.`);
    continue;
  }
  const note = document.createElement("p");
  render(section, followPage(await response.json()), {
    onPick: ({ label }) => (note.textContent = `Picked ${label}`),
  });
  section.append(note);
}

/** Names each colour as a CSS variable. In Rust, `Theme::css()` does this. */
function followPage(scene) {
  const theme = Object.entries(scene.theme).map(([name, colour]) => [name, `var(--tl-${name}, ${colour})`]);
  return { ...scene, theme: Object.fromEntries(theme) };
}

document.querySelector("#theme").addEventListener("click", () => {
  const { dataset } = document.documentElement;
  const dark = dataset.theme ? dataset.theme === "dark" : matchMedia("(prefers-color-scheme: dark)").matches;
  dataset.theme = dark ? "light" : "dark";
});
