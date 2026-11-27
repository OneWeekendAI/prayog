import { createSignal, For, Show, type JSX } from "solid-js";
import { Icon } from "./icons";

export interface TileItem {
  id: string;
  /** Accessible name and caption. */
  label: string;
  /** What the tile shows (an image, a swatch...). */
  preview: JSX.Element;
  title?: string;
}

/** A grid of big, keyboard-reachable tiles (search results, gallery pickers). */
export function TileGrid(props: { items: TileItem[]; onPick: (id: string) => void; label: string; busy?: string; columns?: number }) {
  return (
    <div class="ui-tilegrid" role="group" aria-label={props.label} style={props.columns ? { "grid-template-columns": `repeat(${props.columns}, 1fr)` } : undefined}>
      <For each={props.items}>
        {(t) => (
          <button type="button" class="ui-tile" title={t.title ?? t.label} aria-label={t.label} aria-busy={props.busy === t.id ? "true" : undefined} disabled={!!props.busy} data-tile={t.id} onClick={() => props.onPick(t.id)}>
            <span class="ui-tile-preview">{t.preview}</span>
            <span class="ui-tile-label">{t.label}</span>
          </button>
        )}
      </For>
    </div>
  );
}

/** Click-to-choose or drag-and-drop a file. `onFile` gets the chosen file. */
export function FileDrop(props: { label: string; accept: string; hint?: string; onFile: (f: File) => void; error?: string }) {
  const [over, setOver] = createSignal(false);
  let input!: HTMLInputElement;
  const take = (files: FileList | null | undefined) => {
    const f = files?.[0];
    if (f) props.onFile(f);
  };
  return (
    <div class="ui-filedrop-wrap">
      <div
        class="ui-filedrop"
        classList={{ over: over() }}
        data-testid="file-drop"
        onDragOver={(e) => { e.preventDefault(); setOver(true); }}
        onDragLeave={() => setOver(false)}
        onDrop={(e) => { e.preventDefault(); setOver(false); take(e.dataTransfer?.files); }}
      >
        <Icon name="upload" size={28} />
        <button type="button" class="ui-btn secondary md" onClick={() => input.click()}>{props.label}</button>
        <span class="ui-hint">or drop a file here</span>
        <input ref={input} type="file" accept={props.accept} aria-label={props.label} hidden onChange={(e) => { take(e.currentTarget.files); e.currentTarget.value = ""; }} />
      </div>
      <Show when={props.hint}><span class="ui-hint">{props.hint}</span></Show>
      <Show when={props.error}><span class="ui-error" role="alert">{props.error}</span></Show>
    </div>
  );
}
