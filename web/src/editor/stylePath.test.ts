import { describe, expect, it } from "vitest";
import { getPath, setPath } from "./stylePath";

describe("style paths", () => {
  it("sets nested values, prunes emptied parents and returns undefined for an empty style", () => {
    let s = setPath(undefined, "shadow.dy", 9);
    expect(s).toEqual({ shadow: { dy: 9 } });
    s = setPath(s, "preset", "raised");
    expect(getPath(s, "shadow.dy")).toBe(9);
    s = setPath(s, "shadow.dy", undefined);
    expect(s).toEqual({ preset: "raised" });
    expect(setPath(s, "preset", undefined)).toBeUndefined();
  });
  it("keeps gradient stops as a padded list", () => {
    const s = setPath(undefined, "gradient.stops.1", "#ff0000");
    expect(s).toEqual({ gradient: { stops: ["lighter:0.25", "#ff0000"] } });
    expect(setPath(s, "gradient.stops.1", undefined)).toBeUndefined();
    expect(setPath(undefined, "gradient.stops.0", "#00ff00")).toEqual({ gradient: { stops: ["#00ff00", "darker:0.18"] } });
  });
});
