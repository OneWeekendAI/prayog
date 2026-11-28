// Test helper: load the real wasm engine under Node/jsdom.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { initSync, ui_schema_json, validate_expr } from "./wasm/prayog_wasm";
import type { Schema } from "./editor/schema";

let ready = false;
export function realSchema(): Schema {
  if (!ready) {
    initSync({ module: readFileSync(join(process.cwd(), "src/wasm/prayog_wasm_bg.wasm")) });
    ready = true;
  }
  return JSON.parse(ui_schema_json());
}
export { validate_expr };
