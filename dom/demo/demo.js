// Draws the gallery's charts. From the repository's root:
//   cargo run --example gallery && (cd dom && npm run build)
//   python3 -m http.server   then open http://localhost:8000/dom/demo/
import { render } from "../dist/index.js";

const charts = ["results-over-time", "strength-curve", "pace-curve", "weekly-volume", "training-calendar", "sparkline", "empty"];
const main = document.querySelector("main");

for (const name of charts) {
  const section = main.appendChild(document.createElement("section"));
  section.appendChild(document.createElement("h2")).textContent = name;
  const response = await fetch(`../../target/gallery/${name}.json`);
  if (!response.ok) {
    section.append("Run `cargo run --example gallery` first.");
    continue;
  }
  const note = document.createElement("p");
  render(section, await response.json(), { onPick: ({ label }) => (note.textContent = `Picked ${label}`) });
  section.append(note);
}
