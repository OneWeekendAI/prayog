// Dotted-path access into an object's `style` (`shadow.dy`, `gradient.stops.1`), used by the generated Style section.
type Rec = Record<string, unknown>;

const STOP_PAD = ["lighter:0.25", "darker:0.18", "darker:0.4"];

export function getPath(root: unknown, path: string): unknown {
  let cur: unknown = root;
  for (const p of path.split(".")) {
    if (cur === null || typeof cur !== "object") return undefined;
    cur = (cur as Rec)[p];
  }
  return cur;
}

/** A copy of `style` with `path` set (or removed when `value` is undefined); empty parents are pruned.
 *  Returns undefined when nothing is left, so the caller can drop `style` entirely. */
export function setPath(style: Rec | undefined, path: string, value: unknown): Rec | undefined {
  const root: Rec = JSON.parse(JSON.stringify(style ?? {}));
  const parts = path.split(".");
  const walk = (node: Rec, i: number): void => {
    const k = parts[i];
    if (i === parts.length - 1) {
      if (value === undefined) delete node[k];
      else node[k] = value;
      return;
    }
    // `gradient.stops.N`: stops is a list of colours, padded with the engine's default stops
    if (k === "stops") {
      const idx = Number(parts[i + 1]);
      const list = Array.isArray(node.stops) ? ([...node.stops] as string[]) : [];
      if (value === undefined) {
        list.length = Math.min(list.length, idx);
      } else {
        while (list.length < idx) list.push(STOP_PAD[list.length] ?? STOP_PAD[2]);
        list[idx] = String(value);
        while (list.length < 2) list.push(STOP_PAD[list.length]); // the engine needs at least two stops
      }
      if (list.length >= 2) node.stops = list;
      else delete node.stops;
      return;
    }
    const child: Rec = node[k] && typeof node[k] === "object" ? (node[k] as Rec) : {};
    node[k] = child;
    walk(child, i + 1);
    if (Object.keys(child).length === 0) delete node[k];
  };
  walk(root, 0);
  return Object.keys(root).length ? root : undefined;
}
