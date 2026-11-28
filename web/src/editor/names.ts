// Display names come from prayog-core (names.rs) via wasm; this is only a cached accessor.
import { object_names_json } from "../wasm/prayog_wasm";
import type { Scene } from "./schema";

let lastKey = "";
let lastNames: Record<string, string> = {};

/** id -> friendly name for every object (label if set, else derived). Falls back to ids if wasm is not ready. */
export function displayNames(scene: Scene): Record<string, string> {
  const key = JSON.stringify(scene.objects);
  if (key === lastKey) return lastNames;
  let names: Record<string, string> = {};
  try {
    names = JSON.parse(object_names_json(JSON.stringify({ version: scene.version, duration: scene.duration, objects: scene.objects })));
  } catch { /* wasm not initialised yet */ }
  lastKey = key;
  lastNames = names;
  return names;
}

export const nameOf = (scene: Scene, id: string): string => displayNames(scene)[id] ?? id;
