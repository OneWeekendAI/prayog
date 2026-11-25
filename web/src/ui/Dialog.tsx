import { createEffect, createUniqueId, onCleanup, Show, type JSX } from "solid-js";
import { Portal } from "solid-js/web";
import { IconButton } from "./Button";

const FOCUSABLE = 'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])';

export interface DialogProps {
  open: boolean;
  title: string;
  onClose: () => void;
  children: JSX.Element;
  /** Buttons shown at the bottom right. */
  footer?: JSX.Element;
  /** When false, Escape and a backdrop click do nothing (e.g. while a job runs). */
  dismissable?: boolean;
  width?: number;
}

/** Modal dialog: focus moves in, Tab stays inside, Escape closes, focus returns to the opener. */
export function Dialog(props: DialogProps) {
  const titleId = createUniqueId();
  let box: HTMLDivElement | undefined;
  let opener: HTMLElement | null = null;
  const dismiss = () => props.dismissable !== false && props.onClose();

  createEffect(() => {
    if (!props.open) return;
    opener = document.activeElement as HTMLElement | null;
    queueMicrotask(() => (box?.querySelector<HTMLElement>("[data-autofocus]") ?? box?.querySelector<HTMLElement>(FOCUSABLE) ?? box)?.focus());
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        dismiss();
      } else if (e.key === "Tab" && box) {
        const els = [...box.querySelectorAll<HTMLElement>(FOCUSABLE)];
        if (!els.length) return;
        const first = els[0], last = els[els.length - 1];
        if (e.shiftKey && document.activeElement === first) (e.preventDefault(), last.focus());
        else if (!e.shiftKey && document.activeElement === last) (e.preventDefault(), first.focus());
      }
    };
    document.addEventListener("keydown", onKey, true);
    onCleanup(() => {
      document.removeEventListener("keydown", onKey, true);
      opener?.focus?.();
    });
  });

  return (
    <Show when={props.open}>
      <Portal>
        <div class="ui-backdrop ui-text" onMouseDown={(e) => e.target === e.currentTarget && dismiss()}>
          <div ref={box} class="ui-dialog" role="dialog" aria-modal="true" aria-labelledby={titleId} tabindex="-1" style={{ width: `${props.width ?? 480}px` }}>
            <div class="ui-dialog-head">
              <h2 id={titleId}>{props.title}</h2>
              <Show when={props.dismissable !== false}>
                <IconButton icon="close" label="Close dialog" size="sm" onClick={props.onClose} />
              </Show>
            </div>
            <div class="ui-dialog-body">{props.children}</div>
            <Show when={props.footer}>
              <div class="ui-dialog-foot">{props.footer}</div>
            </Show>
          </div>
        </div>
      </Portal>
    </Show>
  );
}

export interface ProgressBarProps {
  /** 0..1; leave undefined for an indeterminate bar. */
  value?: number;
  label: string;
  /** Text shown under the bar, e.g. "120 / 360 frames, 8s left". */
  detail?: string;
}

export function ProgressBar(props: ProgressBarProps) {
  const pct = () => (props.value === undefined ? undefined : Math.round(Math.max(0, Math.min(1, props.value)) * 100));
  return (
    <div class="ui-progress-wrap">
      <div class="ui-progress" role="progressbar" aria-label={props.label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={pct()} classList={{ indeterminate: pct() === undefined }}>
        <div class="ui-progress-fill" style={{ width: pct() === undefined ? undefined : `${pct()}%` }} />
      </div>
      <Show when={props.detail}>
        <span class="ui-hint ui-progress-detail">{props.detail}</span>
      </Show>
    </div>
  );
}
