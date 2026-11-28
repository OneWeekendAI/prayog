import { render } from "solid-js/web";
import "../ui";
import PlayerApp from "./PlayerApp";
import { loadSceneFont } from "../font";
import { loadWasm, validate_json } from "../wasm";
import { playerParams } from "./params";
import { hasNarration, narrationUrlFor, type PlayableScene } from "./player";

/** Standalone embeddable player: player.html?scene=<url>[&t=<seconds>][&autoplay=1]. No editor chrome. */
const root = document.getElementById("root")!;
const fail = (msg: string) => {
  root.innerHTML = "";
  const d = document.createElement("div");
  d.className = "ui-error";
  d.setAttribute("role", "alert");
  d.textContent = msg;
  root.append(d);
};

const p = playerParams(location.search);
if (!p.scene) {
  fail("Open this page with ?scene=<URL of a Prayog scene JSON>.");
} else {
  try {
    await loadSceneFont();
    await loadWasm();
    const r = await fetch(p.scene);
    if (!r.ok) throw new Error(`could not load the scene (${r.status})`);
    const json = await r.text();
    const errs: string[] = JSON.parse(validate_json(json));
    if (errs.length) throw new Error(`the scene is not valid: ${errs[0]}`);
    const audioUrl = p.narration || (hasNarration(JSON.parse(json) as PlayableScene) ? narrationUrlFor(p.scene) : undefined);
    render(() => <PlayerApp json={json} autoplay={p.autoplay} start={p.start} audioUrl={audioUrl} />, root);
  } catch (e) {
    fail((e as Error).message);
  }
}
