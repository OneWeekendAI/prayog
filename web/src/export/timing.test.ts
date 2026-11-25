import { describe, expect, it } from "vitest";
import { withoutHidden, bitrateFor, fileBase, frameCount, frameTime, frameTimestampUs, isKeyFrame, normalizeRange, scaleResolution } from "./timing";
import { avcLevel, candidates } from "./codecs";

describe("resolution scaling", () => {
  it("16:9 uses the preset as height", () => {
    const v = { w: 1280, h: 720 };
    expect(scaleResolution(v, "720p")).toEqual({ width: 1280, height: 720 });
    expect(scaleResolution(v, "1080p")).toEqual({ width: 1920, height: 1080 });
    expect(scaleResolution(v, "4k")).toEqual({ width: 3840, height: 2160 });
  });
  it("9:16 uses the preset as width", () => {
    const v = { w: 720, h: 1280 };
    expect(scaleResolution(v, "720p")).toEqual({ width: 720, height: 1280 });
    expect(scaleResolution(v, "1080p")).toEqual({ width: 1080, height: 1920 });
    expect(scaleResolution(v, "4k")).toEqual({ width: 2160, height: 3840 });
  });
  it("1:1 is square", () => {
    expect(scaleResolution({ w: 800, h: 800 }, "1080p")).toEqual({ width: 1080, height: 1080 });
  });
  it("always yields even sizes and keeps the aspect ratio closely", () => {
    const r = scaleResolution({ w: 1000, h: 563 }, "720p");
    expect(r.width % 2).toBe(0);
    expect(r.height % 2).toBe(0);
    expect(Math.abs(r.width / r.height - 1000 / 563)).toBeLessThan(0.01);
  });
});

describe("frame times", () => {
  const whole = { start: 0, end: 12 };
  it("frame i is exactly start + i / fps", () => {
    expect(frameTime(whole, 30, 0)).toBe(0);
    expect(frameTime(whole, 30, 45)).toBe(1.5);
    expect(frameTime({ start: 2.5, end: 4 }, 24, 12)).toBe(2.5 + 12 / 24);
    expect(frameTime(whole, 60, 359)).toBe(359 / 60);
  });
  it("counts frames for whole scene and sub-ranges", () => {
    expect(frameCount(whole, 30)).toBe(360);
    expect(frameCount(whole, 24)).toBe(288);
    expect(frameCount(whole, 60)).toBe(720);
    expect(frameCount({ start: 1, end: 3.5 }, 30)).toBe(75);
    expect(frameCount({ start: 0, end: 0.01 }, 30)).toBe(1);
  });
  it("last frame is inside the range", () => {
    const r = { start: 1, end: 3.55 };
    expect(frameTime(r, 30, frameCount(r, 30) - 1)).toBeLessThan(r.end);
  });
  it("timestamps are integer microseconds from zero", () => {
    expect(frameTimestampUs(30, 0)).toBe(0);
    expect(frameTimestampUs(30, 3)).toBe(100000);
    expect(frameTimestampUs(24, 1)).toBe(41667);
  });
  it("a keyframe every 2 seconds", () => {
    expect([0, 59, 60, 61, 120].map((i) => isKeyFrame(30, i))).toEqual([true, false, true, false, true]);
    expect(isKeyFrame(60, 120)).toBe(true);
    expect(isKeyFrame(24, 48)).toBe(true);
  });
  it("normalizes ranges", () => {
    expect(normalizeRange(12, -3, 99)).toEqual({ start: 0, end: 12 });
    expect(normalizeRange(12, 4, 6)).toEqual({ start: 4, end: 6 });
    expect(normalizeRange(12, 6, 4)).toBeNull();
    expect(normalizeRange(12, 5, 5)).toBeNull();
    expect(normalizeRange(12, NaN, 5)).toBeNull();
  });
});

describe("withoutHidden", () => {
  it("drops hidden ids, keeps id-less items", () => {
    const items = [{ id: "a" }, { id: "b" }, {}];
    expect(withoutHidden(items, ["b"])).toEqual([{ id: "a" }, {}]);
    expect(withoutHidden(items, [])).toBe(items);
  });
});

describe("bitrate and names", () => {
  it("scales with resolution and fps", () => {
    expect(bitrateFor(1920, 1080, 30)).toBeGreaterThan(bitrateFor(1280, 720, 30));
    expect(bitrateFor(1280, 720, 60)).toBeGreaterThan(bitrateFor(1280, 720, 30));
    expect(bitrateFor(16, 16, 24)).toBe(1_000_000);
  });
  it("makes safe file names", () => {
    expect(fileBase("Pythagoras' theorem")).toBe("pythagoras-theorem");
    expect(fileBase("The derivative of sin(x)")).toBe("the-derivative-of-sin-x");
    expect(fileBase("///")).toBe("lemma-scene");
  });
});

describe("codec candidates", () => {
  it("MP4 prefers H.264 High, then Baseline, then VP9; WebM VP9 then VP8", () => {
    expect(candidates("mp4", 1280, 720, 30).map((c) => c.string.slice(0, 8))).toEqual(["avc1.640", "avc1.420", "vp09.00."]);
    expect(candidates("webm", 1280, 720, 30).map((c) => c.codec)).toEqual(["vp9", "vp8"]);
  });
  it("picks a level that fits", () => {
    expect(avcLevel(1280, 720, 30)).toBe("1f");
    expect(avcLevel(1920, 1080, 30)).toBe("28");
    expect(avcLevel(1920, 1080, 60)).toBe("2a");
    expect(avcLevel(3840, 2160, 30)).toBe("33");
    expect(avcLevel(3840, 2160, 60)).toBe("34");
  });
});
