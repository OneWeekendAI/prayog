import { render } from "solid-js/web";
import "./ui";
import Gallery from "./ui/Gallery";
import Editor, { type SceneEntry } from "./editor/Editor";
import LivePlayer from "./live/LivePlayer";
import { isLive } from "./live/live";
import { loadSceneFont } from "./font";
import { getSchema, loadWasm } from "./wasm";
import demo from "./scenes/derivative-of-sin.json?raw";

// Every web/src/scenes/*.json, including ones saved by the MCP server.
const sceneFiles = import.meta.glob("./scenes/*.json", { query: "?raw", import: "default", eager: true }) as Record<string, string>;
const scenes: SceneEntry[] = Object.entries(sceneFiles)
  .map(([p, src]) => ({ name: p.replace(/^.*\//, "").replace(/\.json$/, ""), src }))
  .sort((a, b) => a.name.localeCompare(b.name));

// Text must use the export's font from the first frame: load it before anything draws.
await loadSceneFont();

const root = document.getElementById("root")!;
if (new URLSearchParams(location.search).has("gallery")) {
  render(() => <Gallery />, root);
} else if (isLive(location.search)) {
  await loadWasm();
  render(() => <LivePlayer />, root);
} else {
  await loadWasm();
  const schema = getSchema();
  render(() => <Editor schema={schema} demo={demo} scenes={scenes} />, root);
}
