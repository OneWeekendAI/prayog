import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { captionCues, toVtt, vttTime } from "./vtt";

const load = (n: string) => JSON.parse(readFileSync(join(process.cwd(), "src", "scenes", `${n}.json`), "utf8"));

describe("captionCues", () => {
  it("derivative demo: one cue from reveal to scene end", () => {
    const cues = captionCues(load("derivative-of-sin"));
    expect(cues).toEqual([{ start: 10.6, end: 12, text: "The slope of sin(x) traces out cos(x)." }]);
  });
  it("pythagoras: eight cues, each until its fade out", () => {
    const cues = captionCues(load("pythagoras"));
    expect(cues).toHaveLength(8);
    expect(cues[0]).toMatchObject({ start: 0.6, end: 2.9 });
    expect(cues[0].text).toMatch(/^Take any right triangle/);
    expect(cues[1]).toMatchObject({ start: 3, end: 4.9 });
    expect(cues[7]).toMatchObject({ start: 21, end: 24 });
    expect(cues.every((c, i) => i === 0 || c.start >= cues[i - 1].start)).toBe(true);
  });
  it("ignores text without the caption role and objects never revealed", () => {
    const scene = {
      duration: 5,
      objects: [
        { id: "a", type: "text", text: "plain" },
        { id: "b", type: "text", text: "never shown", role: "caption" },
        { id: "c", type: "text", text: " hello ", role: "caption" },
      ],
      timeline: [{ action: "fade_in", target: "c", start: 1, duration: 1 }, { action: "fade_in", target: "a", start: 0, duration: 1 }],
    };
    expect(captionCues(scene)).toEqual([{ start: 1, end: 5, text: "hello" }]);
  });
  it("no captions in a scene without roles", () => {
    expect(captionCues({ duration: 3, objects: [{ id: "t", type: "text", text: "x" }], timeline: [] })).toEqual([]);
  });
});

describe("hidden objects", () => {
  it("hidden captions produce no cue", () => {
    const sc = load("pythagoras");
    expect(captionCues(sc, ["cap1", "cap2"])).toHaveLength(6);
  });
});

describe("vtt output", () => {
  it("formats times", () => {
    expect(vttTime(0)).toBe("00:00:00.000");
    expect(vttTime(10.6)).toBe("00:00:10.600");
    expect(vttTime(3725.0415)).toBe("01:02:05.042");
  });
  it("writes a WEBVTT file with numbered cues", () => {
    const vtt = toVtt(captionCues(load("derivative-of-sin")));
    expect(vtt).toBe("WEBVTT\n\n1\n00:00:10.600 --> 00:00:12.000\nThe slope of sin(x) traces out cos(x).\n");
  });
  it("clips to a range and shifts to zero", () => {
    const cues = [{ start: 1, end: 4, text: "a" }, { start: 6, end: 8, text: "b" }];
    const vtt = toVtt(cues, { start: 2, end: 7 });
    expect(vtt).toContain("00:00:00.000 --> 00:00:02.000\na");
    expect(vtt).toContain("00:00:04.000 --> 00:00:05.000\nb");
  });
  it("escapes markup", () => {
    expect(toVtt([{ start: 0, end: 1, text: "a < b & c" }])).toContain("a &lt; b &amp; c");
  });
});
