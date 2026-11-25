import type { Scene } from "./schema";

export interface FieldErrors {
  objects: Record<string, Record<string, string>>;
  actions: Record<number, Record<string, string>>;
  scene: Record<string, string>;
  /** Errors that belong to no particular field. */
  general: string[];
}

const plain = (m: string) =>
  m
    .replace(/unknown tracker `([^`]+)` in `[^`]*`/, "`$1` is not a value you have defined (add it under Values, or check the spelling)")
    .replace(/unknown tracker `([^`]+)`/, "`$1` is not a defined value")
    .replace(/unknown graph id `([^`]+)`/, "there is no graph called `$1`")
    .replace(/unknown object id `([^`]+)`/, "there is no object called `$1`")
    .replace(/`on` = `([^`]+)` is not an axes object/, "`$1` is not an axes object; pick axes to draw on")
    .replace(/only `x` allowed, found `([^`]+)`/, "a graph formula can only use x, but it uses `$1`")
    .replace(/must have min < max and step > 0/, "needs a smaller first number, a larger second number and a spacing above 0")
    .replace(/start and duration must be >= 0/, "start and length cannot be negative");

/** Map core validation errors (plain strings) onto the field that caused them. */
export function mapErrors(errs: string[], scene: Scene): FieldErrors {
  const out: FieldErrors = { objects: {}, actions: {}, scene: {}, general: [] };
  const put = (bucket: Record<string, string>, key: string, msg: string) => {
    bucket[key] = bucket[key] ? `${bucket[key]}; ${msg}` : msg;
  };
  for (const e of errs) {
    const tl = /^timeline\[(\d+)\]: (.*)$/.exec(e);
    if (tl) {
      const i = Number(tl[1]);
      const key = /object id/.test(tl[2]) ? "target" : /tracker/.test(tl[2]) ? "tracker" : "start";
      put((out.actions[i] ??= {}), key, plain(tl[2]));
      continue;
    }
    if (/^duration must/.test(e)) { put(out.scene, "duration", "The length cannot be negative"); continue; }
    const dup = /^duplicate object id `([^`]+)`/.exec(e);
    if (dup) { put((out.objects[dup[1]] ??= {}), "id", `Another object is already called \`${dup[1]}\``); continue; }
    // "kind `id`: message", "kind `id` field: message", "object `id`: message"
    const m = /^(\w+) `([^`]+)`(?: (\w+))?: (.*)$/.exec(e);
    const obj = m && scene.objects.find((o) => o.id === m[2]);
    if (m && obj) {
      const [, , id, sub, msg] = m;
      let key = sub ?? "";
      if (!key) {
        const named = /(x_from|x_to|x_range|y_range|rect|length|`on`|needs `graph`)/.exec(msg);
        if (named) key = named[1] === "`on`" ? "on" : named[1] === "needs `graph`" ? "graph" : named[1];
        else if (/graph id|derivative chain|not a graph/.test(msg)) key = obj.type === "derivative_graph" ? "of" : "graph";
        else if (obj.type === "graph") key = "expr";
        else key = "id";
      }
      put((out.objects[id] ??= {}), key, plain(msg));
      continue;
    }
    out.general.push(plain(e));
  }
  return out;
}
