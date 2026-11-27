import { createMemo, For, Match, Show, Switch as SolidSwitch } from "solid-js";
import {
  Button, ColorField, ExprField, Field, IconButton, NumberField, RangeField, Section, SegmentedControl, Select, Switch, TextField,
} from "../ui";
import { aspectOf, viewportForAspect } from "./layout";
import { fieldVisible, fromDegreesText, toDegreesText } from "./schema";
import type { FieldDesc, Scene, Schema } from "./schema";
import type { EditorStore, FieldTarget } from "./store";
import { displayNames } from "./names";
import type { FieldErrors } from "./errors";
import { getPath } from "./stylePath";

type Rec = Record<string, unknown>;

export interface InspectorProps {
  store: EditorStore;
  schema: Schema;
  errors: FieldErrors;
  validateExpr: (s: string) => string;
  /** Show the raw id and other advanced fields. */
  advanced?: boolean;
  /** Open the icon picker to swap the drawing of this icon. */
  onReplaceIcon?: (id: string) => void;
}

const empty = {};

/** One generated form control for a descriptor. No per-kind code lives here. */
export function FieldControl(props: {
  desc: FieldDesc;
  value: unknown;
  scene: Scene;
  onChange: (v: unknown) => void;
  error?: string;
  validateExpr: (s: string) => string;
  /** The object that owns this field (excluded from its own reference lists). */
  selfId?: string;
}) {
  const d = () => props.desc;
  const common = () => ({ label: d().label, hint: d().hint, error: props.error, name: d().key });
  const optional = () => !!d().optional;
  const nums = (): number[] | undefined => (Array.isArray(props.value) ? (props.value as number[]) : undefined);
  const objectOptions = createMemo(() => {
    const kinds = d().ref_kinds ?? [];
    const list = props.scene.objects.filter((o) => o.id !== props.selfId && (kinds.length === 0 || kinds.includes(o.type)));
    return [...(optional() || !props.value ? [{ value: "", label: optional() ? "None" : "Choose..." }] : []), ...list.map((o) => ({ value: o.id, label: displayNames(props.scene)[o.id] ?? o.id }))];
  });
  const trackerOptions = createMemo(() => [
    ...(props.value ? [] : [{ value: "", label: "Choose..." }]),
    ...Object.keys(props.scene.trackers).map((k) => ({ value: k, label: k })),
  ]);
  const setNum = (i: number, v: number | undefined, len: number, fallback: number[]) => {
    const a = [...(nums() ?? fallback)];
    while (a.length < len) a.push(fallback[a.length] ?? 0);
    a[i] = v ?? 0;
    props.onChange(a);
  };
  return (
    <SolidSwitch>
      <Match when={d().kind === "number"}>
        <NumberField {...common()} value={props.value as number | undefined} min={d().min} max={d().max} step={d().step}
          allowEmpty={optional()} placeholder={optional() ? "default" : undefined} onChange={props.onChange} />
      </Match>
      <Match when={d().kind === "range"}>
        <Show
          when={nums()}
          fallback={
            <Field {...common()}>
              <Button size="sm" icon="plus" onClick={() => props.onChange([-5, 5])}>Set range</Button>
            </Field>
          }
        >
          {(v) => (
            <div class="ui-field" data-field={d().key}>
              <div class="ui-row">
                <RangeField label={d().label} value={[v()[0], v()[1]]} step={d().step} hint={d().hint} error={props.error}
                  onChange={([a, b]) => props.onChange(v().length > 2 ? [a, b, v()[2]] : [a, b])} />
                <Show when={v().length > 2}>
                  <NumberField label="Tick spacing" value={v()[2]} min={0.001} step={0.1} onChange={(n) => setNum(2, n, 3, [0, 1, 1])} />
                </Show>
                <Show when={optional()}>
                  <IconButton class="fixed" icon="trash" label={`Clear ${d().label}`} size="sm" onClick={() => props.onChange(undefined)} />
                </Show>
              </div>
            </div>
          )}
        </Show>
      </Match>
      <Match when={d().kind === "rect"}>
        <div class="ui-field" data-field={d().key}>
          <span class="ui-label">{d().label}</span>
          <div class="ui-row">
            <NumberField label="Left" value={nums()?.[0]} onChange={(n) => setNum(0, n, 4, [0, 0, 100, 100])} />
            <NumberField label="Top" value={nums()?.[1]} onChange={(n) => setNum(1, n, 4, [0, 0, 100, 100])} />
          </div>
          <div class="ui-row">
            <NumberField label="Width" value={nums()?.[2]} min={1} onChange={(n) => setNum(2, n, 4, [0, 0, 100, 100])} />
            <NumberField label="Height" value={nums()?.[3]} min={1} onChange={(n) => setNum(3, n, 4, [0, 0, 100, 100])} />
          </div>
          <Show when={props.error}><span class="ui-error" role="alert">{props.error}</span></Show>
          <Show when={d().hint && !props.error}><span class="ui-hint">{d().hint}</span></Show>
        </div>
      </Match>
      <Match when={d().kind === "size"}>
        {(() => {
          const vp = () => (props.value as { w: number; h: number } | undefined) ?? (d().default as { w: number; h: number });
          const presetOf = () => aspectOf(vp());
          const set = (w: number, h: number) => props.onChange({ w, h });
          return (
            <div class="ui-field" data-field={d().key}>
              <Select label={d().label} name={d().key} value={presetOf()} hint={d().hint}
                options={[...(d().options ?? []), { value: "custom", label: "Custom" }]}
                onChange={(v) => { const n = viewportForAspect(v); if (n) set(n.w, n.h); }} />
              <div class="ui-row">
                <NumberField label="Width" value={vp().w} min={d().min} max={d().max} step={d().step} onChange={(n) => set(n ?? vp().w, vp().h)} />
                <NumberField label="Height" value={vp().h} min={d().min} max={d().max} step={d().step} onChange={(n) => set(vp().w, n ?? vp().h)} />
              </div>
            </div>
          );
        })()}
      </Match>
      <Match when={d().kind === "point2"}>
        <div class="ui-field" data-field={d().key}>
          <span class="ui-label">{d().label}</span>
          <div class="ui-row">
            <NumberField label="X" value={nums()?.[0]} onChange={(n) => setNum(0, n, 2, [0, 0])} />
            <NumberField label="Y" value={nums()?.[1]} onChange={(n) => setNum(1, n, 2, [0, 0])} />
          </div>
        </div>
      </Match>
      <Match when={d().kind === "expr"}>
        <ExprField {...common()} value={d().degrees ? toDegreesText(String(props.value ?? "")) : ((props.value as string | undefined) ?? "")} validate={(s) => (s || optional() ? (s ? props.validateExpr(s) : "") : "")}
          onChange={(s) => props.onChange(s === "" && optional() ? undefined : d().degrees ? fromDegreesText(s) : s)} />
      </Match>
      <Match when={d().kind === "expr2"}>
        {(() => {
          const pair = (): string[] => (Array.isArray(props.value) ? (props.value as string[]) : ((d().default as string[] | undefined) ?? ["0", "0"]));
          const set = (i: number, v: string) => {
            const a = [...pair()];
            a[i] = v;
            props.onChange(optional() && a.every((x) => x === "") ? undefined : a);
          };
          return (
            <div class="ui-field" data-field={d().key}>
              <span class="ui-label">{d().label}</span>
              <div class="ui-row">
                <ExprField label="X" value={pair()[0] ?? ""} validate={(x) => (x ? props.validateExpr(x) : "")} onChange={(v) => set(0, v)} />
                <ExprField label="Y" value={pair()[1] ?? ""} validate={(x) => (x ? props.validateExpr(x) : "")} onChange={(v) => set(1, v)} />
                <Show when={optional() && Array.isArray(props.value)}>
                  <IconButton class="fixed" icon="trash" label={`Clear ${d().label}`} size="sm" onClick={() => props.onChange(undefined)} />
                </Show>
              </div>
              <Show when={props.error}><span class="ui-error" role="alert">{props.error}</span></Show>
              <Show when={d().hint && !props.error}><span class="ui-hint">{d().hint}</span></Show>
            </div>
          );
        })()}
      </Match>
      <Match when={d().kind === "expr_range"}>
        {(() => {
          // two range ends, each a number or a formula in value names; plain numbers stay numbers in the scene
          const ends = (): (string | number)[] => (Array.isArray(props.value) ? (props.value as (string | number)[]) : ((d().default as (string | number)[] | undefined) ?? [0, 1]));
          const set = (i: number, v: string) => {
            const a = [...ends()];
            const t = v.trim();
            a[i] = t !== "" && Number.isFinite(Number(t)) ? Number(t) : v;
            props.onChange(optional() && a.every((x) => x === "") ? undefined : a);
          };
          return (
            <div class="ui-field" data-field={d().key}>
              <span class="ui-label">{d().label}</span>
              <div class="ui-row">
                <ExprField label="From" value={String(ends()[0] ?? "")} validate={(x) => (x ? props.validateExpr(x) : "")} onChange={(v) => set(0, v)} />
                <ExprField label="To" value={String(ends()[1] ?? "")} validate={(x) => (x ? props.validateExpr(x) : "")} onChange={(v) => set(1, v)} />
                <Show when={optional() && Array.isArray(props.value)}>
                  <IconButton class="fixed" icon="trash" label={`Clear ${d().label}`} size="sm" onClick={() => props.onChange(undefined)} />
                </Show>
              </div>
              <Show when={props.error}><span class="ui-error" role="alert">{props.error}</span></Show>
              <Show when={d().hint && !props.error}><span class="ui-hint">{d().hint}</span></Show>
            </div>
          );
        })()}
      </Match>
      <Match when={d().kind === "expr_points"}>
        {(() => {
          const list = (): string[][] => (Array.isArray(props.value) ? (props.value as string[][]) : []);
          const setAt = (i: number, j: number, v: string) => props.onChange(list().map((p, k) => (k === i ? p.map((c, m) => (m === j ? v : c)) : p)));
          return (
            <div class="ui-field" data-field={d().key}>
              <span class="ui-label">{d().label}</span>
              <For each={list()}>
                {(p, i) => (
                  <div class="ui-row" data-point={i()}>
                    <ExprField label={`Point ${i() + 1} X`} value={p[0] ?? ""} validate={(x) => (x ? props.validateExpr(x) : "")} onChange={(v) => setAt(i(), 0, v)} />
                    <ExprField label={`Point ${i() + 1} Y`} value={p[1] ?? ""} validate={(x) => (x ? props.validateExpr(x) : "")} onChange={(v) => setAt(i(), 1, v)} />
                    <IconButton class="fixed" icon="trash" label={`Remove point ${i() + 1}`} size="sm" onClick={() => props.onChange(list().filter((_, k) => k !== i()))} />
                  </div>
                )}
              </For>
              <Button size="sm" icon="plus" onClick={() => props.onChange([...list(), ["0", "0"]])}>Add point</Button>
              <Show when={props.error}><span class="ui-error" role="alert">{props.error}</span></Show>
              <Show when={d().hint && !props.error}><span class="ui-hint">{d().hint}</span></Show>
            </div>
          );
        })()}
      </Match>
      <Match when={d().kind === "pair"}>
        <div class="ui-field" data-field={d().key}>
          <span class="ui-label">{d().label}</span>
          <div class="ui-row">
            <NumberField label="On" value={nums()?.[0]} min={0.5} onChange={(n) => setNum(0, n, 2, (d().default as number[]) ?? [10, 8])} />
            <NumberField label="Off" value={nums()?.[1]} min={0} onChange={(n) => setNum(1, n, 2, (d().default as number[]) ?? [10, 8])} />
            <Show when={optional() && Array.isArray(props.value)}>
              <IconButton class="fixed" icon="trash" label={`Clear ${d().label}`} size="sm" onClick={() => props.onChange(undefined)} />
            </Show>
          </div>
          <Show when={d().hint}><span class="ui-hint">{d().hint}</span></Show>
        </div>
      </Match>
      <Match when={d().kind === "icon_data"}>
        {/* the imported drawing is data, not a form: show what it holds (the icon picker, V2b, replaces it) */}
        <div class="ui-field" data-field={d().key}>
          <span class="ui-label">{d().label}</span>
          <span class="ui-hint">{Array.isArray(props.value) ? (d().key === "paths" ? `${props.value.length} shape(s) imported from SVG` : props.value.join(" ")) : "not set"}</span>
        </div>
      </Match>
      <Match when={d().kind === "object_refs"}>
        {(() => {
          const list = (): string[] => (Array.isArray(props.value) ? (props.value as string[]) : []);
          const names = () => displayNames(props.scene);
          const toggle = (id: string, on: boolean) => props.onChange(on ? [...list(), id] : list().filter((x) => x !== id));
          return (
            <div class="ui-field" data-field={d().key}>
              <span class="ui-label">{d().label}</span>
              <For each={props.scene.objects.filter((o) => o.id !== props.selfId)}>
                {(o) => <Switch label={names()[o.id] ?? o.id} name={`${d().key}-${o.id}`} checked={list().includes(o.id)} onChange={(v) => toggle(o.id, v)} />}
              </For>
              <Show when={d().hint}><span class="ui-hint">{d().hint}</span></Show>
            </div>
          );
        })()}
      </Match>
      <Match when={d().kind === "transform"}>
        {(() => {
          type Tf = { translate?: string[]; rotate?: string; scale?: string; origin?: string[] };
          const tf = (): Tf => (props.value && typeof props.value === "object" ? (props.value as Tf) : {});
          const clean = (t: Tf) => {
            const o: Tf = {};
            if (t.translate && t.translate.some((x) => x !== "")) o.translate = t.translate.map((x) => x || "0");
            if (t.rotate) o.rotate = t.rotate;
            if (t.scale) o.scale = t.scale;
            if (t.origin && t.origin.some((x) => x !== "")) o.origin = t.origin.map((x) => x || "0");
            props.onChange(Object.keys(o).length ? o : undefined);
          };
          const pair = (k: "translate" | "origin") => tf()[k] ?? ["", ""];
          const setPair = (k: "translate" | "origin", i: number, v: string) => { const a = [...pair(k)]; a[i] = v; clean({ ...tf(), [k]: a }); };
          const v = (x: string) => (x ? props.validateExpr(x) : "");
          return (
            <div class="ui-field" data-field={d().key}>
              <span class="ui-label">{d().label}</span>
              <div class="ui-row">
                <ExprField label="Move X" value={pair("translate")[0] ?? ""} validate={v} onChange={(x) => setPair("translate", 0, x)} />
                <ExprField label="Move Y" value={pair("translate")[1] ?? ""} validate={v} onChange={(x) => setPair("translate", 1, x)} />
              </div>
              <div class="ui-row">
                <ExprField label="Turn (radians)" value={tf().rotate ?? ""} validate={v} onChange={(x) => clean({ ...tf(), rotate: x })} />
                <ExprField label="Scale" value={tf().scale ?? ""} validate={v} onChange={(x) => clean({ ...tf(), scale: x })} />
              </div>
              <div class="ui-row">
                <ExprField label="Centre X" value={pair("origin")[0] ?? ""} validate={v} onChange={(x) => setPair("origin", 0, x)} />
                <ExprField label="Centre Y" value={pair("origin")[1] ?? ""} validate={v} onChange={(x) => setPair("origin", 1, x)} />
              </div>
              <Show when={d().hint}><span class="ui-hint">{d().hint}</span></Show>
            </div>
          );
        })()}
      </Match>
      <Match when={d().kind === "color_map"}>
        {(() => {
          // name -> colour list: UI controls, never raw JSON. An empty map is written back as absent.
          const entries = (): [string, string][] =>
            props.value && typeof props.value === "object" && !Array.isArray(props.value) ? Object.entries(props.value as Record<string, string>) : [];
          const write = (e: [string, string][]) => props.onChange(e.length ? Object.fromEntries(e) : optional() ? undefined : {});
          const rename = (i: number, name: string) => {
            const n = name.trim();
            if (!n || entries().some(([k], j) => j !== i && k === n)) return;
            write(entries().map(([k, c], j): [string, string] => (j === i ? [n, c] : [k, c])));
          };
          const recolor = (i: number, c: string | undefined) => write(entries().map(([k, old], j): [string, string] => (j === i ? [k, c ?? old] : [k, old])));
          const add = () => {
            const used = new Set(entries().map(([k]) => k));
            let n = 1;
            while (used.has(`part${n}`)) n++;
            write([...entries(), [`part${n}`, "#ff8a65"]]);
          };
          return (
            <div class="ui-field" data-field={d().key}>
              <span class="ui-label">{d().label}</span>
              <For each={entries()}>
                {([name, colour], i) => (
                  <div class="ui-row" data-colour-row={name}>
                    <TextField label="Part" value={name} onChange={(v) => rename(i(), v)} />
                    <ColorField label="Colour" value={colour} onChange={(c) => recolor(i(), c)} />
                    <IconButton class="fixed" icon="trash" label={`Remove colour for ${name}`} size="sm" onClick={() => write(entries().filter((_, j) => j !== i()))} />
                  </div>
                )}
              </For>
              <Button size="sm" icon="plus" onClick={add}>Add part colour</Button>
              <Show when={d().hint}><span class="ui-hint">{d().hint}</span></Show>
            </div>
          );
        })()}
      </Match>
      <Match when={d().kind === "name_list"}>
        {/* a list of names typed as comma separated text; an empty list is written back as absent */}
        <TextField {...common()}
          value={Array.isArray(props.value) ? (props.value as string[]).join(", ") : ""}
          onChange={(v) => {
            const names = v.split(",").map((x) => x.trim()).filter((x) => x !== "");
            props.onChange(names.length ? names : optional() ? undefined : []);
          }} />
      </Match>
      <Match when={d().kind === "number_list"}>
        {(() => {
          // list of numbers with add/remove; an empty list is written back as absent when optional
          const list = (): number[] => (Array.isArray(props.value) ? (props.value as number[]) : []);
          const write = (a: number[]) => props.onChange(a.length === 0 && optional() ? undefined : a);
          return (
            <div class="ui-field" data-field={d().key}>
              <span class="ui-label">{d().label}</span>
              <For each={list()}>
                {(n, i) => (
                  <div class="ui-row" data-number={i()}>
                    <NumberField label={`${d().label} ${i() + 1}`} value={n} step={d().step} onChange={(v) => write(list().map((x, k) => (k === i() ? v ?? 0 : x)))} />
                    <IconButton class="fixed" icon="trash" label={`Remove ${d().label} ${i() + 1}`} size="sm" onClick={() => write(list().filter((_, k) => k !== i()))} />
                  </div>
                )}
              </For>
              <Button size="sm" icon="plus" onClick={() => write([...list(), list().length ? list()[list().length - 1] + 1 : 0])}>Add value</Button>
              <Show when={props.error}><span class="ui-error" role="alert">{props.error}</span></Show>
              <Show when={d().hint && !props.error}><span class="ui-hint">{d().hint}</span></Show>
            </div>
          );
        })()}
      </Match>
      <Match when={d().kind === "point_list"}>
        {(() => {
          const list = (): number[][] => (Array.isArray(props.value) ? (props.value as number[][]) : []);
          const write = (a: number[][]) => props.onChange(a.length === 0 && optional() ? undefined : a);
          const setAt = (i: number, j: number, v: number | undefined) => write(list().map((p, k) => (k === i ? [j === 0 ? v ?? 0 : p[0] ?? 0, j === 1 ? v ?? 0 : p[1] ?? 0] : p)));
          return (
            <div class="ui-field" data-field={d().key}>
              <span class="ui-label">{d().label}</span>
              <For each={list()}>
                {(p, i) => (
                  <div class="ui-row" data-point={i()}>
                    <NumberField label={`Point ${i() + 1} X`} value={p[0]} onChange={(v) => setAt(i(), 0, v)} />
                    <NumberField label={`Point ${i() + 1} Y`} value={p[1]} onChange={(v) => setAt(i(), 1, v)} />
                    <IconButton class="fixed" icon="trash" label={`Remove point ${i() + 1}`} size="sm" onClick={() => write(list().filter((_, k) => k !== i()))} />
                  </div>
                )}
              </For>
              <Button size="sm" icon="plus" onClick={() => write([...list(), [0, 0]])}>Add point</Button>
              <Show when={props.error}><span class="ui-error" role="alert">{props.error}</span></Show>
              <Show when={d().hint && !props.error}><span class="ui-hint">{d().hint}</span></Show>
            </div>
          );
        })()}
      </Match>
      <Match when={d().kind === "color"}>
        <ColorField {...common()} value={props.value as string | undefined} allowEmpty={optional()} onChange={props.onChange} />
      </Match>
      <Match when={d().kind === "text"}>
        <TextField {...common()} value={(props.value as string | undefined) ?? ""} onChange={props.onChange} />
      </Match>
      <Match when={d().kind === "enum"}>
        <Show
          when={(d().options?.length ?? 0) <= 3 && !optional()}
          fallback={
            <Select {...common()} value={(props.value as string | undefined) ?? ""}
              options={[...(optional() ? [{ value: "", label: "Default" }] : []), ...(d().options ?? [])]}
              onChange={(v) => props.onChange(v === "" ? undefined : v)} />
          }
        >
          <SegmentedControl {...common()} value={(props.value as string | undefined) ?? (d().default as string) ?? ""} options={d().options ?? []} onChange={props.onChange} />
        </Show>
      </Match>
      <Match when={d().kind === "object_ref"}>
        <Select {...common()} value={(props.value as string | undefined) ?? ""} options={objectOptions()}
          onChange={(v) => props.onChange(v === "" ? undefined : v)} />
      </Match>
      <Match when={d().kind === "tracker_ref"}>
        <Select {...common()} value={(props.value as string | undefined) ?? ""} options={trackerOptions()}
          onChange={(v) => props.onChange(v === "" ? undefined : v)} />
      </Match>
      <Match when={d().kind === "bool"}>
        <Switch label={d().label} name={d().key} checked={props.value === undefined ? !!d().default : !!props.value} onChange={props.onChange} />
      </Match>
    </SolidSwitch>
  );
}

function Form(props: InspectorProps & { fields: FieldDesc[]; target: FieldTarget; data: Rec; errs: Record<string, string> }) {
  return (
    <For each={props.fields.filter((f) => (props.advanced || !f.advanced) && fieldVisible(f, props.data))}>
      {(f) => (
        <FieldControl
          desc={f}
          scene={props.store.state.scene}
          value={props.data[f.key]}
          error={props.errs[f.key]}
          validateExpr={props.validateExpr}
          selfId={props.target.type === "object" ? props.target.id : undefined}
          onChange={(v) =>
            f.key === "viewport" && props.target.type === "scene"
              ? props.store.setViewport(props.schema, v as { w: number; h: number })
              : f.key === "id" && props.target.type === "object"
              ? props.store.renameObject(props.target.id, String(v))
              : props.store.setField(props.target, f.key, f.key === "label" && v === "" ? undefined : v)
          }
        />
      )}
    </For>
  );
}

const HEX6 = /^#[0-9a-f]{6}$/i;

/** The "Style" section: 2.5D look controls generated from the schema's `style_fields` for this kind.
 *  The preset dropdown is always shown; the fine controls follow the Advanced switch. Values a preset
 *  stands for are shown as the effective values; editing one writes an explicit override. */
function StyleSection(props: InspectorProps & { obj: Rec; id: string; fields: FieldDesc[] }) {
  const style = () => (props.obj.style && typeof props.obj.style === "object" ? (props.obj.style as Rec) : undefined);
  const presetValues = () => (props.schema.style_presets?.[String(style()?.preset ?? "")] as Rec | undefined);
  const value = (f: FieldDesc): unknown => {
    const v = getPath(style(), f.key) ?? getPath(presetValues(), f.key);
    // relative colours (lighter:0.3) come from presets and are not hex: leave the picker empty
    return f.kind === "color" && !(typeof v === "string" && HEX6.test(v)) ? undefined : v;
  };
  const shown = () =>
    props.fields
      .filter((f) => (props.advanced || !f.advanced) && fieldVisible(f, props.obj))
      .map((f) => (f.key === "preset" ? { ...f, optional: false, options: [{ value: "", label: "None" }, ...(f.options ?? [])] } : f));
  return (
    <Section title="Style" defaultOpen>
      <For each={shown()}>
        {(f) => (
          <FieldControl
            desc={f}
            scene={props.store.state.scene}
            value={value(f)}
            validateExpr={props.validateExpr}
            selfId={props.id}
            onChange={(v) => props.store.setStyleField(props.id, f.key, v === "" ? undefined : v)}
          />
        )}
      </For>
    </Section>
  );
}

function Trackers(props: { store: EditorStore }) {
  const names = () => Object.keys(props.store.state.scene.trackers);
  return (
    <Section title="Values that change over time" defaultOpen={false}>
      <span class="ui-hint">Named numbers you can use in formulas and animate on the timeline.</span>
      <For each={names()}>
        {(n) => (
          <div class="ui-row" data-tracker={n}>
            <TextField label="Name" value={n} onChange={(v) => props.store.renameTracker(n, v)} />
            <NumberField label="Starts at" value={props.store.state.scene.trackers[n]} step={0.1} onChange={(v) => props.store.setTracker(n, v ?? 0)} />
            <IconButton class="fixed" icon="trash" label={`Delete ${n}`} size="sm" onClick={() => props.store.setTracker(n, undefined)} />
          </div>
        )}
      </For>
      <Button size="sm" icon="plus" onClick={() => props.store.addTracker()}>Add value</Button>
    </Section>
  );
}

/** Generated form for the selected object, action, or the scene settings. */
export function Inspector(props: InspectorProps) {
  const sel = () => props.store.state.selection;
  const scene = () => props.store.state.scene;
  const obj = createMemo(() => {
    const s = sel();
    return s.type === "object" ? scene().objects.find((o) => o.id === s.id) : undefined;
  });
  const act = createMemo(() => {
    const s = sel();
    return s.type === "action" ? scene().timeline[s.index] : undefined;
  });
  return (
    <div class="inspector" aria-label="Inspector" role="region">
      <Show when={obj()}>
        {(o) => (
          <>
            <Section title={`${props.schema.objects[o().type]?.label ?? o().type}`}>
              <Show when={o().type === "icon" && props.onReplaceIcon}>
                <Button size="sm" icon="icon" onClick={() => props.onReplaceIcon!(o().id)}>Replace icon...</Button>
              </Show>
              <Form {...props} fields={props.schema.objects[o().type]?.fields ?? []} target={{ type: "object", id: o().id }}
                data={o() as Rec} errs={props.errors.objects[o().id] ?? empty} />
            </Section>
            <Show when={props.schema.objects[o().type]?.style_fields}>
              {(sf) => <StyleSection {...props} obj={o() as Rec} id={o().id} fields={sf()} />}
            </Show>
          </>
        )}
      </Show>
      <Show when={act()}>
        {(a) => {
          const idx = () => (sel() as { index: number }).index;
          return (
            <Section title="Action">
              <Select label="What happens" name="action" value={a().action}
                options={Object.entries(props.schema.actions).map(([value, k]) => ({ value, label: k.label }))}
                onChange={(k) => props.store.setActionKind(props.schema, idx(), k)} />
              <Form {...props} fields={props.schema.actions[a().action]?.fields ?? []} target={{ type: "action", index: idx() }}
                data={a() as Rec} errs={props.errors.actions[idx()] ?? empty} />
              <Button variant="danger" size="sm" icon="trash" onClick={() => props.store.deleteAction(idx())}>Delete action</Button>
            </Section>
          );
        }}
      </Show>
      <Show when={sel().type === "scene"}>
        <Section title="Scene settings">
          <Form {...props} fields={props.schema.scene} target={{ type: "scene" }} data={scene() as Rec} errs={props.errors.scene} />
          <Button size="sm" onClick={() => props.store.fitToCanvas(props.schema)}>Fit content to canvas</Button>
        </Section>
      </Show>
      <Trackers store={props.store} />
      <Show when={props.errors.general.length}>
        <Section title="Problems">
          <For each={props.errors.general}>{(e) => <span class="ui-error" role="alert">{e}</span>}</For>
        </Section>
      </Show>
    </div>
  );
}
