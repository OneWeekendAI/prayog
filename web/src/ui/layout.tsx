import { createSignal, createUniqueId, For, onCleanup, Show, type JSX } from "solid-js";
import { Icon, type IconName } from "./icons";

/* ---------- Section (collapsible) ---------- */
export function Section(props: { title: string; defaultOpen?: boolean; children: JSX.Element; actions?: JSX.Element }) {
  const [open, setOpen] = createSignal(props.defaultOpen ?? true);
  const id = createUniqueId();
  return (
    <section class={`ui-section ${open() ? "open" : ""}`}>
      <button type="button" class="ui-section-head" aria-expanded={open()} aria-controls={id} onClick={() => setOpen(!open())}>
        <Icon name="chevron" />
        <span style={{ flex: 1 }}>{props.title}</span>
        {props.actions}
      </button>
      <Show when={open()}>
        <div class="ui-section-body" id={id}>{props.children}</div>
      </Show>
    </section>
  );
}

/* ---------- Tabs ---------- */
export interface TabItem {
  id: string;
  label: string;
}
export function Tabs(props: { tabs: TabItem[]; value: string; onChange: (id: string) => void; label?: string }) {
  const onKey = (e: KeyboardEvent) => {
    const i = props.tabs.findIndex((t) => t.id === props.value);
    const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    props.onChange(props.tabs[(i + d + props.tabs.length) % props.tabs.length].id);
  };
  return (
    <div class="ui-tabs" role="tablist" aria-label={props.label} onKeyDown={onKey}>
      <For each={props.tabs}>
        {(t) => (
          <button
            type="button"
            role="tab"
            class="ui-tab"
            id={`tab-${t.id}`}
            aria-selected={t.id === props.value}
            tabindex={t.id === props.value ? 0 : -1}
            onClick={() => props.onChange(t.id)}
          >
            {t.label}
          </button>
        )}
      </For>
    </div>
  );
}

/* ---------- Tooltip ---------- */
export function Tooltip(props: { text: string; children: JSX.Element }) {
  const [show, setShow] = createSignal(false);
  const id = createUniqueId();
  return (
    <span
      class="ui-tip-wrap"
      aria-describedby={show() ? id : undefined}
      onPointerEnter={() => setShow(true)}
      onPointerLeave={() => setShow(false)}
      onFocusIn={() => setShow(true)}
      onFocusOut={() => setShow(false)}
      onKeyDown={(e) => e.key === "Escape" && setShow(false)}
    >
      {props.children}
      <Show when={show()}>
        <span class="ui-tip" role="tooltip" id={id}>{props.text}</span>
      </Show>
    </span>
  );
}

/* ---------- Toasts ---------- */
export type ToastKind = "info" | "success" | "error";
interface ToastItem {
  id: number;
  kind: ToastKind;
  message: string;
}
const [toasts, setToasts] = createSignal<ToastItem[]>([]);
let toastId = 0;
export function toast(message: string, kind: ToastKind = "info", ms = 3500) {
  const id = ++toastId;
  setToasts((l) => [...l, { id, kind, message }]);
  if (ms > 0) setTimeout(() => setToasts((l) => l.filter((t) => t.id !== id)), ms);
}
export const dismissAllToasts = () => setToasts([]);
export function Toaster() {
  return (
    <div class="ui-toasts" role="status" aria-live="polite">
      <For each={toasts()}>{(t) => <div class={`ui-toast ${t.kind}`}>{t.message}</div>}</For>
    </div>
  );
}

/* ---------- Menu (dropdown) ---------- */
export interface MenuItem {
  id: string;
  label: string;
  icon?: IconName;
  disabled?: boolean;
}
export function Menu(props: { label: string; icon?: IconName; items: MenuItem[]; onSelect: (id: string) => void; size?: "sm" | "md" }) {
  const [open, setOpen] = createSignal(false);
  const id = createUniqueId();
  let root!: HTMLDivElement;
  let trigger!: HTMLButtonElement;
  const close = (refocus = true) => {
    setOpen(false);
    if (refocus) trigger?.focus();
  };
  const onDoc = (e: PointerEvent) => {
    if (open() && !root.contains(e.target as Node)) close(false);
  };
  document.addEventListener("pointerdown", onDoc);
  onCleanup(() => document.removeEventListener("pointerdown", onDoc));
  const focusItem = (d: number) => {
    const els = [...root.querySelectorAll<HTMLButtonElement>('[role="menuitem"]:not(:disabled)')];
    const i = els.indexOf(document.activeElement as HTMLButtonElement);
    els[(i + d + els.length) % els.length]?.focus();
  };
  return (
    <div class="ui-menu-wrap" ref={root}>
      <button
        type="button"
        ref={trigger}
        class={`ui-btn secondary ${props.size ?? "md"}`}
        aria-haspopup="menu"
        aria-expanded={open()}
        aria-controls={id}
        onClick={() => {
          setOpen(!open());
          queueMicrotask(() => root.querySelector<HTMLButtonElement>('[role="menuitem"]')?.focus());
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" && !open()) {
            e.preventDefault();
            setOpen(true);
            queueMicrotask(() => focusItem(0));
          }
        }}
      >
        {props.icon && <Icon name={props.icon} />}
        {props.label}
      </button>
      <Show when={open()}>
        <div
          class="ui-menu"
          role="menu"
          id={id}
          onKeyDown={(e) => {
            if (e.key === "Escape") close();
            else if (e.key === "ArrowDown") (e.preventDefault(), focusItem(1));
            else if (e.key === "ArrowUp") (e.preventDefault(), focusItem(-1));
          }}
        >
          <For each={props.items}>
            {(it) => (
              <button
                type="button"
                role="menuitem"
                class="ui-menu-item"
                disabled={it.disabled}
                onClick={() => {
                  close();
                  props.onSelect(it.id);
                }}
              >
                {it.icon && <Icon name={it.icon} />}
                {it.label}
              </button>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}

/* ---------- Badge (small status pill) ---------- */

export function Badge(props: { label: string; tone?: "neutral" | "success" | "warning" | "danger"; pulse?: boolean }) {

  return (

    <span class={`ui-badge ${props.tone ?? "neutral"}${props.pulse ? " pulse" : ""}`} role="status" data-pulse={props.pulse ? "on" : "off"}>

      <span class="ui-badge-dot" aria-hidden="true" />

      {props.label}

    </span>

  );

}
