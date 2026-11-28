import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { loadSceneFont, SCENE_FONT, SCENE_FONT_STACK } from "./font";

const sha = (p: string) => createHash("sha256").update(readFileSync(p)).digest("hex");

describe("scene font", () => {
  it("is byte-identical to the font prayog-raster draws the export with", () => {
    const web = join(process.cwd(), "src/assets/DejaVuSans.ttf");
    const raster = join(process.cwd(), "../crates/prayog-raster/assets/DejaVuSans.ttf");
    expect(sha(web)).toBe(sha(raster));
  });

  it("is loaded through FontFace and registered before drawing", async () => {
    const log: string[] = [];
    class Face {
      constructor(public family: string, public source: string) { log.push(`new ${family} ${source}`); }
      async load() { log.push("load"); return this; }
    }
    const fonts = { add: (f: unknown) => { log.push(`add ${(f as Face).family}`); } };
    const ok = await loadSceneFont({ FontFace: Face, fonts, url: "/f.ttf" });
    expect(ok).toBe(true);
    expect(log).toEqual([`new ${SCENE_FONT} url(/f.ttf)`, "load", `add ${SCENE_FONT}`]);
  });

  it("canvas text uses the scene font first, and survives a failed load", async () => {
    expect(SCENE_FONT_STACK.startsWith(`"${SCENE_FONT}"`)).toBe(true);
    class Bad { constructor(_f: string, _s: string) {} async load() { throw new Error("404"); } }
    expect(await loadSceneFont({ FontFace: Bad, fonts: { add() {} } })).toBe(false);
  });
});
