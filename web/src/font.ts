/** The text face of the canvas: the SAME file prayog-raster bakes into PNG/MP4 (DejaVu Sans), so the live preview, the
 *  editor and the export agree on text widths. `loadSceneFont()` must finish before the first draw. */
import fontUrl from "./assets/DejaVuSans.ttf?url";

export const SCENE_FONT = "PrayogDejaVu";
/** CSS font-family list for canvas text (system fallback only while the file loads). */
export const SCENE_FONT_STACK = `"${SCENE_FONT}", "DejaVu Sans", sans-serif`;

export interface FontDeps {
  FontFace?: new (family: string, source: string) => { load(): Promise<unknown> };
  fonts?: { add(f: unknown): unknown };
  url?: string;
}

let loading: Promise<boolean> | undefined;

/** Load and register the scene font once. Resolves true when the face is available (false: fallback font in use). */
export function loadSceneFont(deps: FontDeps = {}): Promise<boolean> {
  const Ctor = deps.FontFace ?? (typeof FontFace !== "undefined" ? FontFace : undefined);
  const set = deps.fonts ?? (typeof document !== "undefined" ? document.fonts : undefined);
  if (!Ctor || !set) return Promise.resolve(false);
  if (deps.FontFace === undefined) loading ??= start(Ctor, set, deps.url ?? fontUrl);
  else return start(Ctor, set, deps.url ?? fontUrl); // injected deps (tests): never cached
  return loading;
}

async function start(Ctor: NonNullable<FontDeps["FontFace"]>, set: NonNullable<FontDeps["fonts"]>, url: string): Promise<boolean> {
  try {
    const face = new Ctor(SCENE_FONT, `url(${url})`);
    await face.load();
    set.add(face);
    return true;
  } catch (e) {
    console.warn("Could not load the scene font; text widths will differ from the export.", e);
    return false;
  }
}
