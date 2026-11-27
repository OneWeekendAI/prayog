import { createEffect, createMemo, createSignal, createUniqueId, For, Show, type JSX } from "solid-js";

/* ---------- Field wrapper ---------- */
export interface FieldProps {
  label: string;
  hint?: string;
  error?: string;
  /** id of the control the label points at */
  for?: string;
  /** Extra props on the label (used by NumberField scrubbing). */
  labelProps?: JSX.HTMLAttributes<HTMLLabelElement>;
  name?: string;
  children: JSX.Element;
}

export function Field(props: FieldProps) {
  return (
    <div class={`ui-field ${props.error ? "has-error" : ""}`} data-field={props.name}>
      <label class={`ui-label ${props.labelProps ? "scrub" : ""}`} for={props.for} {...props.labelProps}>
        {props.label}
      </label>
      {props.children}
      <Show when={props.hint && !props.error}>
        <span class="ui-hint" id={props.for ? `${props.for}-hint` : undefined}>{props.hint}</span>
      </Show>
      <Show when={props.error}>
        <span class="ui-error" role="alert" id={props.for ? `${props.for}-err` : undefined}>{props.error}</span>
      </Show>
    </div>
  );
}

const describe = (id: string, p: { hint?: string; error?: string }) =>
  p.error ? `${id}-err` : p.hint ? `${id}-hint` : undefined;

/* ---------- TextField ---------- */
export interface TextFieldProps {
  label: string;
  value: string;
  onChange: (v: string) => void;
  hint?: string;
  error?: string;
  placeholder?: string;
  name?: string;
  multiline?: boolean;
  disabled?: boolean;
  /** Receives focus when a Dialog opens. */
  autofocus?: boolean;
}
export function TextField(props: TextFieldProps) {
  const id = createUniqueId();
  return (
    <Field label={props.label} hint={props.hint} error={props.error} for={id} name={props.name}>
      <input
        id={id}
        class="ui-input"
        type="text"
        value={props.value}
        placeholder={props.placeholder}
        disabled={props.disabled}
        data-autofocus={props.autofocus ? "" : undefined}
        aria-invalid={props.error ? "true" : undefined}
        aria-describedby={describe(id, props)}
        onInput={(e) => props.onChange(e.currentTarget.value)}
      />
    </Field>
  );
}

/* ---------- NumberField ---------- */
export const clamp = (v: number, min?: number, max?: number) =>
  Math.min(max ?? Infinity, Math.max(min ?? -Infinity, v));
const decimals = (step: number) => {
  const s = String(step);
  return s.includes(".") ? s.length - s.indexOf(".") - 1 : 0;
};
/** Round to the step's precision to avoid 0.30000000000000004. */
export const snap = (v: number, step: number) => {
  const d = Math.max(decimals(step), 6);
  return Number(v.toFixed(d));
};

export interface NumberFieldProps {
  label: string;
  value: number | undefined;
  onChange: (v: number | undefined) => void;
  step?: number;
  min?: number;
  max?: number;
  hint?: string;
  error?: string;
  name?: string;
  /** Empty input means "unset" and calls onChange(undefined). */
  allowEmpty?: boolean;
  placeholder?: string;
  disabled?: boolean;
  /** Hide the label visually-wrapped Field (for compact grids); label still used for aria. */
  compact?: boolean;
}

export function NumberField(props: NumberFieldProps) {
  const id = createUniqueId();
  const step = () => props.step ?? 1;
  const text = (v: number | undefined) => (v === undefined || Number.isNaN(v) ? "" : String(snap(v, step())));
  const [draft, setDraft] = createSignal(text(props.value));
  const [editing, setEditing] = createSignal(false);
  createEffect(() => {
    const t = text(props.value);
    if (!editing()) setDraft(t);
  });

  const commitValue = (v: number | undefined) => {
    if (v === undefined) props.onChange(undefined);
    else props.onChange(snap(clamp(v, props.min, props.max), step()));
  };
  const commitText = (s: string) => {
    if (s.trim() === "") {
      if (props.allowEmpty) commitValue(undefined);
      else setDraft(text(props.value));
      return;
    }
    const n = Number(s);
    if (!Number.isFinite(n)) {
      setDraft(text(props.value));
      return;
    }
    const c = snap(clamp(n, props.min, props.max), step());
    setDraft(String(c));
    props.onChange(c);
  };
  const bump = (dir: number, shift: boolean) => {
    const base = props.value ?? props.min ?? 0;
    const next = snap(clamp(base + dir * step() * (shift ? 10 : 1), props.min, props.max), step());
    setDraft(String(next));
    props.onChange(next);
  };

  // Drag the label horizontally to scrub (4px per step, Shift = x10, Alt = /10).
  let startX = 0;
  let startVal = 0;
  const scrub = {
    onPointerDown: (e: PointerEvent) => {
      if (props.disabled) return;
      startX = e.clientX;
      startVal = props.value ?? props.min ?? 0;
      (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
      e.preventDefault();
    },
    onPointerMove: (e: PointerEvent) => {
      if (!((e.currentTarget as HTMLElement).hasPointerCapture?.(e.pointerId) ?? e.buttons === 1)) return;
      const mult = e.shiftKey ? 10 : e.altKey ? 0.1 : 1;
      const v = startVal + Math.round((e.clientX - startX) / 4) * step() * mult;
      commitValue(v);
    },
  } as unknown as JSX.HTMLAttributes<HTMLLabelElement>;

  return (
    <Field label={props.label} hint={props.hint} error={props.error} for={id} labelProps={scrub} name={props.name}>
      <input
        id={id}
        class="ui-input"
        type="text"
        inputmode="decimal"
        value={draft()}
        placeholder={props.placeholder}
        disabled={props.disabled}
        aria-invalid={props.error ? "true" : undefined}
        aria-describedby={describe(id, props)}
        onFocus={() => setEditing(true)}
        onInput={(e) => setDraft(e.currentTarget.value)}
        onBlur={(e) => {
          setEditing(false);
          commitText(e.currentTarget.value);
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowUp" || e.key === "ArrowDown") {
            e.preventDefault();
            bump(e.key === "ArrowUp" ? 1 : -1, e.shiftKey);
          } else if (e.key === "Enter") {
            commitText(e.currentTarget.value);
          }
        }}
      />
    </Field>
  );
}

/* ---------- Slider ---------- */
export interface SliderProps {
  label: string;
  value: number;
  onChange: (v: number) => void;
  min: number;
  max: number;
  step?: number;
  hint?: string;
  error?: string;
  name?: string;
}
export function Slider(props: SliderProps) {
  const id = createUniqueId();
  const step = () => props.step ?? 1;
  return (
    <Field label={props.label} hint={props.hint} error={props.error} for={id} name={props.name}>
      <div class="ui-slider">
        <input
          id={id}
          type="range"
          min={props.min}
          max={props.max}
          step={step()}
          value={props.value}
          aria-describedby={describe(id, props)}
          onInput={(e) => props.onChange(parseFloat(e.currentTarget.value))}
        />
        <input
          class="ui-input"
          type="number"
          aria-label={`${props.label} (number)`}
          min={props.min}
          max={props.max}
          step={step()}
          value={props.value}
          onChange={(e) => {
            const n = parseFloat(e.currentTarget.value);
            if (Number.isFinite(n)) props.onChange(snap(clamp(n, props.min, props.max), step()));
          }}
        />
      </div>
    </Field>
  );
}

/* ---------- RangeField (min..max pair) ---------- */
export interface RangeFieldProps {
  label: string;
  value: [number, number];
  onChange: (v: [number, number]) => void;
  step?: number;
  hint?: string;
  error?: string;
  name?: string;
}
export function RangeField(props: RangeFieldProps) {
  return (
    <Field label={props.label} hint={props.hint} error={props.error} name={props.name}>
      <div class="ui-row" role="group" aria-label={props.label}>
        <NumberField
          label="Min"
          value={props.value[0]}
          step={props.step}
          max={props.value[1]}
          onChange={(v) => v !== undefined && props.onChange([v, props.value[1]])}
        />
        <NumberField
          label="Max"
          value={props.value[1]}
          step={props.step}
          min={props.value[0]}
          onChange={(v) => v !== undefined && props.onChange([props.value[0], v])}
        />
      </div>
    </Field>
  );
}

/* ---------- Select ---------- */
export interface Option<T extends string = string> {
  value: T;
  label: string;
  disabled?: boolean;
}
export interface SelectProps {
  label: string;
  value: string;
  options: Option[];
  onChange: (v: string) => void;
  hint?: string;
  error?: string;
  name?: string;
  disabled?: boolean;
}
export function Select(props: SelectProps) {
  const id = createUniqueId();
  return (
    <Field label={props.label} hint={props.hint} error={props.error} for={id} name={props.name}>
      <select
        id={id}
        class="ui-select"
        value={props.value}
        disabled={props.disabled}
        aria-invalid={props.error ? "true" : undefined}
        aria-describedby={describe(id, props)}
        onChange={(e) => props.onChange(e.currentTarget.value)}
      >
        <For each={props.options}>{(o) => <option value={o.value} selected={o.value === props.value} disabled={o.disabled}>{o.label}</option>}</For>
      </select>
    </Field>
  );
}

/* ---------- SegmentedControl ---------- */
export interface SegmentedProps {
  label: string;
  value: string;
  options: Option[];
  onChange: (v: string) => void;
  name?: string;
  hint?: string;
  error?: string;
}
export function SegmentedControl(props: SegmentedProps) {
  const move = (dir: number) => {
    const i = props.options.findIndex((o) => o.value === props.value);
    const n = props.options[(i + dir + props.options.length) % props.options.length];
    props.onChange(n.value);
  };
  return (
    <Field label={props.label} hint={props.hint} error={props.error} name={props.name}>
      <div
        class="ui-seg"
        role="radiogroup"
        aria-label={props.label}
        onKeyDown={(e) => {
          if (e.key === "ArrowRight" || e.key === "ArrowDown") (e.preventDefault(), move(1));
          if (e.key === "ArrowLeft" || e.key === "ArrowUp") (e.preventDefault(), move(-1));
        }}
      >
        <For each={props.options}>
          {(o) => (
            <button
              type="button"
              role="radio"
              aria-checked={o.value === props.value}
              tabindex={o.value === props.value ? 0 : -1}
              onClick={() => props.onChange(o.value)}
            >
              {o.label}
            </button>
          )}
        </For>
      </div>
    </Field>
  );
}

/* ---------- Switch ---------- */
export interface SwitchProps {
  label: string;
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
  name?: string;
}
export function Switch(props: SwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      class="ui-switch"
      data-field={props.name}
      aria-checked={props.checked}
      disabled={props.disabled}
      onClick={() => props.onChange(!props.checked)}
    >
      <span class="track" aria-hidden="true" />
      <span>{props.label}</span>
    </button>
  );
}

/* ---------- ColorField ---------- */
const FALLBACK_PALETTE = ["#58c4dd", "#ff8a65", "#ffd166", "#6bd68f", "#b794f6", "#ff6b9d", "#e8eaed", "#8b93a1"];
/** Palette swatches come from the --palette-N tokens. */
export function readPalette(): string[] {
  if (typeof document === "undefined") return FALLBACK_PALETTE;
  const cs = getComputedStyle(document.documentElement);
  return FALLBACK_PALETTE.map((f, i) => cs.getPropertyValue(`--palette-${i + 1}`).trim() || f);
}
const HEX = /^#[0-9a-fA-F]{6}$/;

export interface ColorFieldProps {
  label: string;
  value: string | undefined;
  onChange: (v: string | undefined) => void;
  hint?: string;
  error?: string;
  name?: string;
  /** Allow clearing back to the default colour. */
  allowEmpty?: boolean;
}
export function ColorField(props: ColorFieldProps) {
  const id = createUniqueId();
  const palette = createMemo(readPalette);
  const [draft, setDraft] = createSignal(props.value ?? "");
  createEffect(() => setDraft(props.value ?? ""));
  const [bad, setBad] = createSignal(false);
  const commit = (s: string) => {
    const v = s.trim();
    if (v === "" && props.allowEmpty) return (setBad(false), props.onChange(undefined));
    const full = /^#[0-9a-fA-F]{3}$/.test(v) ? "#" + [...v.slice(1)].map((c) => c + c).join("") : v;
    if (HEX.test(full)) {
      setBad(false);
      props.onChange(full.toLowerCase());
    } else setBad(true);
  };
  return (
    <Field label={props.label} hint={props.hint} error={props.error ?? (bad() ? "Use a colour like #58c4dd" : undefined)} for={id} name={props.name}>
      <div class="ui-row">
        <span class="ui-colorchip fixed" style={{ background: props.value ?? "transparent" }} aria-hidden="true" />
        <input
          id={id}
          class="ui-input mono"
          value={draft()}
          placeholder={props.allowEmpty ? "default" : "#rrggbb"}
          aria-invalid={bad() ? "true" : undefined}
          onInput={(e) => {
            setDraft(e.currentTarget.value);
            if (HEX.test(e.currentTarget.value.trim())) commit(e.currentTarget.value);
          }}
          onBlur={(e) => commit(e.currentTarget.value)}
          onKeyDown={(e) => e.key === "Enter" && commit(e.currentTarget.value)}
        />
      </div>
      <div class="ui-swatches" role="group" aria-label={`${props.label} palette`}>
        <For each={palette()}>
          {(c) => (
            <button
              type="button"
              class="ui-swatch"
              style={{ background: c }}
              aria-label={`Colour ${c}`}
              aria-pressed={props.value?.toLowerCase() === c.toLowerCase()}
              onClick={() => (setBad(false), props.onChange(c))}
            />
          )}
        </For>
      </div>
    </Field>
  );
}

/* ---------- ExprField ---------- */
export interface ExprFieldProps {
  label: string;
  value: string;
  onChange: (v: string) => void;
  /** Returns "" when valid, else an error message (e.g. the wasm engine's validate_expr). */
  validate?: (s: string) => string;
  hint?: string;
  error?: string;
  name?: string;
}
export function ExprField(props: ExprFieldProps) {
  const id = createUniqueId();
  const own = createMemo(() => (props.validate ? props.validate(props.value) : ""));
  return (
    <Field label={props.label} hint={props.hint} error={own() || props.error} for={id} name={props.name}>
      <input
        id={id}
        class="ui-input mono"
        type="text"
        spellcheck={false}
        autocomplete="off"
        value={props.value}
        aria-invalid={own() || props.error ? "true" : undefined}
        aria-describedby={describe(id, { hint: props.hint, error: own() || props.error })}
        onInput={(e) => props.onChange(e.currentTarget.value)}
      />
    </Field>
  );
}

