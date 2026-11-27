// Iconify (https://iconify.design) client: search icons and fetch one SVG. The browser asks the public API directly;
// every function rejects with a plain-language Error so the picker can point the user at "Upload" when offline.
export const ICONIFY = "https://api.iconify.design";

export interface Collection { prefix: string; name: string; licence?: string; licenceUrl?: string }
export interface IconifyHit { prefix: string; name: string }
export interface SearchResult { hits: IconifyHit[]; collections: Record<string, Collection> }

/** Collections offered in the filter (Iconify prefixes). */
export const COLLECTION_FILTERS: { value: string; label: string }[] = [
  { value: "", label: "All libraries" },
  { value: "lucide", label: "Lucide" },
  { value: "tabler", label: "Tabler" },
  { value: "material-symbols", label: "Material Symbols" },
  { value: "ph", label: "Phosphor" },
  { value: "heroicons", label: "Heroicons" },
  { value: "mdi", label: "Material Design Icons" },
  { value: "bi", label: "Bootstrap Icons" },
];

export const OFFLINE_MESSAGE = "Could not reach the icon library. Check your internet connection, or use the Upload tab to add an SVG file instead.";

async function get(url: string): Promise<Response> {
  let r: Response;
  try {
    r = await fetch(url);
  } catch {
    throw new Error(OFFLINE_MESSAGE);
  }
  if (!r.ok) throw new Error(r.status >= 500 ? OFFLINE_MESSAGE : `The icon library answered ${r.status}.`);
  return r;
}

export async function searchIcons(query: string, prefix: string, limit = 48): Promise<SearchResult> {
  const q = new URLSearchParams({ query, limit: String(limit) });
  if (prefix) q.set("prefix", prefix);
  const j = await (await get(`${ICONIFY}/search?${q}`)).json().catch(() => {
    throw new Error(OFFLINE_MESSAGE);
  });
  const hits: IconifyHit[] = ((j.icons as string[] | undefined) ?? []).map((s) => {
    const i = s.indexOf(":");
    return { prefix: s.slice(0, i), name: s.slice(i + 1) };
  });
  const collections: Record<string, Collection> = {};
  for (const [p, c] of Object.entries((j.collections ?? {}) as Record<string, { name?: string; license?: { title?: string; spdx?: string; url?: string } }>)) {
    collections[p] = { prefix: p, name: c.name ?? p, licence: c.license?.spdx ?? c.license?.title, licenceUrl: c.license?.url };
  }
  return { hits, collections };
}

export const previewUrl = (h: IconifyHit, colour = "#e8eaed") => `${ICONIFY}/${h.prefix}/${h.name}.svg?height=40&color=${encodeURIComponent(colour)}`;

/** The icon's SVG exactly as published (colours kept, `currentColor` stays). */
export async function fetchIconSvg(h: IconifyHit): Promise<string> {
  return (await get(`${ICONIFY}/${h.prefix}/${h.name}.svg`)).text();
}

/** Licence of a collection when the search did not carry it. */
export async function fetchLicence(prefix: string): Promise<string | undefined> {
  try {
    const j = await (await get(`${ICONIFY}/collection?prefix=${encodeURIComponent(prefix)}&info=true`)).json();
    return j?.info?.license?.spdx ?? j?.info?.license?.title;
  } catch {
    return undefined;
  }
}
