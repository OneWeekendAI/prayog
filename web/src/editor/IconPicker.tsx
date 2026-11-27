import { createEffect, createMemo, createSignal, on, onCleanup, Show } from "solid-js";
import { Dialog, FileDrop, Select, Tabs, TextField, TileGrid, Button } from "../ui";
import { import_svg } from "../wasm";
import { COLLECTION_FILTERS, fetchIconSvg, fetchLicence, previewUrl, searchIcons, type Collection, type IconifyHit } from "./iconify";
import type { IconImport } from "./store";

/** SVG text -> icon drawing, or a readable error. */
export function importSvgText(text: string, source?: string, licence?: string): { ok: true; icon: IconImport } | { ok: false; error: string } {
  if (!/<svg[\s>]/i.test(text)) return { ok: false, error: "That does not look like an SVG image. Choose a file that ends in .svg." };
  const r = JSON.parse(import_svg(text));
  if (!r.ok) return { ok: false, error: `This SVG could not be used: ${r.error}` };
  return { ok: true, icon: { paths: r.paths, view_box: r.view_box, multicolour: !!r.multicolour, source, licence } };
}

const key = (h: IconifyHit) => `${h.prefix}:${h.name}`;

/** Pick an icon from Iconify (search) or from a local .svg file. `onPick` gets the imported drawing. */
export function IconPicker(props: { open: boolean; replacing?: boolean; onClose: () => void; onPick: (icon: IconImport) => void }) {
  const [tab, setTab] = createSignal("search");
  const [query, setQuery] = createSignal("");
  const [prefix, setPrefix] = createSignal("");
  const [hits, setHits] = createSignal<IconifyHit[]>([]);
  const [cols, setCols] = createSignal<Record<string, Collection>>({});
  const [loading, setLoading] = createSignal(false);
  const [searched, setSearched] = createSignal(false);
  const [netError, setNetError] = createSignal("");
  const [busy, setBusy] = createSignal("");
  const [uploadError, setUploadError] = createSignal("");
  let seq = 0;

  createEffect(() => {
    if (props.open) return;
    // closed: forget the last attempt so reopening starts clean
    setNetError("");
    setUploadError("");
    setBusy("");
  });

  // debounced search
  createEffect(
    on([query, prefix, () => props.open], ([q, p, open]) => {
      if (!open) return;
      const text = q.trim();
      const mine = ++seq;
      if (!text) {
        setHits([]);
        setSearched(false);
        setLoading(false);
        setNetError("");
        return;
      }
      setLoading(true);
      const t = setTimeout(async () => {
        try {
          const r = await searchIcons(text, p);
          if (mine !== seq) return;
          setHits(r.hits);
          setCols(r.collections);
          setNetError("");
        } catch (e) {
          if (mine !== seq) return;
          setHits([]);
          setNetError((e as Error).message);
        }
        setSearched(true);
        setLoading(false);
      }, 300);
      onCleanup(() => clearTimeout(t));
    }),
  );

  const licenceLine = createMemo(() => {
    const used = [...new Set(hits().map((h) => h.prefix))];
    return used.map((p) => `${cols()[p]?.name ?? p}: ${cols()[p]?.licence ?? "see its website"}`).join("  |  ");
  });

  const pick = async (id: string) => {
    const h = hits().find((x) => key(x) === id);
    if (!h) return;
    setBusy(id);
    setNetError("");
    try {
      const svg = await fetchIconSvg(h);
      const licence = cols()[h.prefix]?.licence ?? (await fetchLicence(h.prefix));
      const r = importSvgText(svg, key(h), licence);
      if (!r.ok) setNetError(r.error);
      else props.onPick(r.icon);
    } catch (e) {
      setNetError((e as Error).message);
    }
    setBusy("");
  };

  const upload = async (f: File) => {
    setUploadError("");
    if (f.size > 1_000_000) return setUploadError("This file is too large (over 1 MB). Pick a simpler SVG.");
    const r = importSvgText(await f.text(), `file:${f.name}`);
    if (!r.ok) setUploadError(r.error);
    else props.onPick(r.icon);
  };

  return (
    <Dialog open={props.open} title={props.replacing ? "Replace icon" : "Add an icon"} onClose={props.onClose} width={640}>
      <Tabs label="Icon source" value={tab()} onChange={setTab} tabs={[{ id: "search", label: "Search" }, { id: "upload", label: "Upload SVG" }]} />
      <Show when={tab() === "search"}>
        <div class="icon-search-bar">
          <div class="icon-search-q">
            <TextField label="Search icons" value={query()} placeholder="heart, rocket, atom..." autofocus onChange={setQuery} />
          </div>
          <Select label="Library" value={prefix()} options={COLLECTION_FILTERS} onChange={setPrefix} />
        </div>
        <Show when={netError()}>
          <div class="ui-error" role="alert">{netError()}</div>
          <div><Button size="sm" onClick={() => setTab("upload")}>Upload an SVG instead</Button></div>
        </Show>
        <Show when={loading()}><span class="ui-hint" role="status">Searching...</span></Show>
        <Show when={!query().trim()}><span class="ui-hint">Type a word to search thousands of free icons.</span></Show>
        <Show when={searched() && !loading() && !netError() && hits().length === 0}><span class="ui-hint" role="status">No icons found. Try another word or library.</span></Show>
        <Show when={hits().length > 0}>
          <div class="icon-results">
            <TileGrid
              label="Icon results"
              busy={busy()}
              onPick={pick}
              items={hits().map((h) => ({ id: key(h), label: h.name, title: `${key(h)} (${cols()[h.prefix]?.licence ?? "licence on its website"})`, preview: <img src={previewUrl(h)} alt="" width="40" height="40" loading="lazy" /> }))}
            />
          </div>
          <span class="ui-icon-lic">Licences: {licenceLine()}. The licence is saved with the icon.</span>
        </Show>
      </Show>
      <Show when={tab() === "upload"}>
        <FileDrop label="Choose an SVG file" accept=".svg,image/svg+xml" hint="The drawing is copied into your lesson, so it works offline." error={uploadError()} onFile={upload} />
      </Show>
    </Dialog>
  );
}
