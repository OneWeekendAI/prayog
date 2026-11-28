import init, { Engine, validate_json, ui_schema_json, validate_expr, import_svg } from "./wasm/prayog_wasm";
import type { Schema } from "./editor/schema";

export { Engine, validate_json, validate_expr, import_svg };
export const loadWasm = () => init();
export const getSchema = (): Schema => JSON.parse(ui_schema_json());
