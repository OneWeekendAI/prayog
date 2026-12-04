import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { initSync, Engine } from "../wasm/prayog_wasm";
import { playerParams } from "./params";
import {
  beatIndexAt, beatsOf, hasNarration, narrationUrlFor, syncAudio, captionAt, crossedPause, crossedQuiz, gradeAnswer, quizzesOf, interactivesOf, nextBeatTime, overridesJson, pauseTimes, prevBeatTime, setOverride, shownValue, snapValue,
  type PlayableScene,
} from "./player";

const sample = readFileSync(join(process.cwd(), "public/samples/interactive-demo.json"), "utf8");
const scene = JSON.parse(sample) as PlayableScene;
const beats = beatsOf(scene);

describe("beats from a scene", () => {
  it("lists the caption intervals in order, with ids and text", () => {
    expect(beats.map((b) => b.id)).toEqual(["beat1", "beat2", "beat3"]);
    expect(beats[0]).toMatchObject({ start: 0.5, end: 5.5 });
    expect(beats[2].text).toContain("Drag the slider");
    expect(beats.every((b, i) => i === 0 || b.start >= beats[i - 1].start)).toBe(true);
  });
  it("strips inline-math dollars and ignores scenes without captions", () => {
    const s: PlayableScene = { duration: 5, objects: [{ id: "c", type: "text", role: "caption", text: "so $x^2$ grows" }], timeline: [{ action: "fade_in", target: "c", start: 1, duration: 0.3 }] };
    expect(beatsOf(s)[0].text).toBe("so x^2 grows");
    expect(beatsOf({ duration: 3, objects: [], timeline: [] })).toEqual([]);
  });
  it("reads the interactive variables and drops invalid ones", () => {
    expect(interactivesOf(scene)).toHaveLength(1);
    const bad = { ...scene, interactive: [{ var: "zz", min: 0, max: 1 }, { var: "a", min: 2, max: 1 }] };
    expect(interactivesOf(bad)).toEqual([]);
    expect(interactivesOf({ duration: 1, objects: [], timeline: [] })).toEqual([]); // old scene
  });
});

describe("beat navigation", () => {
  it("finds the current beat and caption", () => {
    expect(beatIndexAt(beats, 0)).toBe(-1);
    expect(beatIndexAt(beats, 6)).toBe(1);
    expect(captionAt(beats, 0.2)).toBe("");
    expect(captionAt(beats, 7)).toContain("Watch a grow");
    expect(captionAt(beats, 5.9)).toBe(""); // between beats
  });
  it("next goes to the next start, null after the last", () => {
    expect(nextBeatTime(beats, 0)).toBe(0.5);
    expect(nextBeatTime(beats, 0.5)).toBe(6);
    expect(nextBeatTime(beats, 12)).toBeNull();
  });
  it("prev restarts the current beat when well in, else goes back one", () => {
    expect(prevBeatTime(beats, 9)).toBe(6);
    expect(prevBeatTime(beats, 6.2)).toBe(0.5);
    expect(prevBeatTime(beats, 0.6)).toBe(0);
    expect(prevBeatTime(beats, 0.1)).toBe(0);
  });
  it("pauses at the end of a slider's beat, once", () => {
    const ps = pauseTimes(beats, interactivesOf(scene));
    expect(ps).toEqual([17.5]);
    expect(crossedPause(17, 17.6, ps)).toBe(17.5);
    expect(crossedPause(17.5, 17.6, ps)).toBeUndefined();
    expect(crossedPause(1, 2, ps)).toBeUndefined();
  });
});

describe("override application", () => {
  const iv = interactivesOf(scene)[0];
  it("snaps to the step grid and clamps", () => {
    expect(snapValue(1.234, iv)).toBe(1.25);
    expect(snapValue(99, iv)).toBe(3);
    expect(snapValue(-5, iv)).toBe(0.2);
  });
  it("sets overrides immutably and serialises them", () => {
    const a = {};
    const b = setOverride(a, "a", 2);
    expect(a).toEqual({});
    expect(overridesJson(b)).toBe('{"a":2}');
    expect(setOverride(b, "a", NaN)).toBe(b);
    expect(shownValue("a", b, { a: 1 })).toBe(2);
    expect(shownValue("a", {}, { a: 1 })).toBe(1);
  });
  it("the real engine draws a different frame with an override, the same without", () => {
    initSync({ module: readFileSync(join(process.cwd(), "src/wasm/prayog_wasm_bg.wasm")) });
    const e = new Engine(sample);
    expect(e.frame_json_with(3, "{}")).toBe(e.frame_json(3));
    const over = e.frame_json_with(3, overridesJson({ a: 2.5 }));
    expect(over).not.toBe(e.frame_json(3));
    expect(JSON.parse(e.tracker_values_json(8)).a).toBeGreaterThan(1);
    // the in-canvas knob follows the override: it moves right when a grows
    const knobX = (j: string) => JSON.parse(j).find((i: { id: string }) => i.id === "sl_knob")?.c[0] as number;
    const k0 = knobX(e.frame_json_with(14, "{}"));
    const k1 = knobX(e.frame_json_with(14, overridesJson({ a: 2.8 })));
    expect(k1).toBeGreaterThan(k0);
    expect(JSON.parse(e.interactive_json())[0].var).toBe("a");
    e.free();
  });
});

describe("player page params", () => {
  it("reads scene, t and autoplay", () => {
    expect(playerParams("?scene=/samples/x.json&t=4.5&autoplay=1")).toEqual({ scene: "/samples/x.json", start: 4.5, autoplay: true, narration: "" });
    expect(playerParams("")).toEqual({ scene: "", start: 0, autoplay: false, narration: "" });
  });
});

describe("voice-over sync", () => {
  it("finds narration and the WAV next to the scene", () => {
    expect(hasNarration(scene)).toBe(false);
    expect(hasNarration({ ...scene, narration: [{ caption: "beat1_caption" }] })).toBe(false);
    expect(hasNarration({ ...scene, narration: [{ caption: "beat1_caption", duration: 3.2 }] })).toBe(true);
    expect(narrationUrlFor("/lessons/m04/scene.json")).toBe("/lessons/m04/scene.wav");
    expect(narrationUrlFor("https://x.org/a.json?v=2")).toBe("https://x.org/a.wav");
    expect(playerParams("?scene=s.json&narration=/n.wav").narration).toBe("/n.wav");
  });
  it("plays while the scene plays and pauses with it", () => {
    expect(syncAudio(3, 3, true, 20)).toEqual({ play: true });
    expect(syncAudio(3, 3, false, 20)).toEqual({ play: false });
  });
  it("re-seeks after a jump or drift, and tolerates small drift while playing", () => {
    expect(syncAudio(10, 3, true, 20)).toEqual({ play: true, seek: 10 });
    expect(syncAudio(3.1, 3, true, 20)).toEqual({ play: true });
    expect(syncAudio(3.6, 3, true, 20)).toEqual({ play: true, seek: 3.6 });
    // paused seeks (scrubbing, beat buttons) land exactly
    expect(syncAudio(7, 3, false, 20)).toEqual({ play: false, seek: 7 });
    expect(syncAudio(7.005, 7, false, 20)).toEqual({ play: false });
  });
  it("stops at the end of the audio and never seeks past it", () => {
    expect(syncAudio(20, 19.9, true, 20).play).toBe(false);
    expect(syncAudio(25, 5, true, 20)).toEqual({ play: false, seek: 19.999 });
    expect(syncAudio(-2, 5, false, 20)).toEqual({ play: false, seek: 0 });
  });
});

describe("quiz", () => {
  const q = { id: "q", question: "Which?", choices: ["a", "b", "c"], answer: 1, beat: 4, explain: "b." };
  const s = { ...scene, quiz: [{ ...q, id: "late", beat: 9 }, q] };
  it("keeps valid questions in time order and drops bad ones; old scenes have none", () => {
    expect(quizzesOf(s).map((x) => x.id)).toEqual(["q", "late"]);
    const bad = { ...scene, quiz: [{ ...q, answer: 3 }, { ...q, choices: ["a"], answer: 0 }, { ...q, beat: scene.duration + 1 }, { ...q, beat: -1 }] };
    expect(quizzesOf(bad)).toEqual([]);
    expect(quizzesOf(scene)).toEqual([]);
  });
  it("pauses when its beat is passed, once", () => {
    const qs = quizzesOf(s);
    expect(crossedQuiz(3.9, 4.1, qs)?.id).toBe("q");
    expect(crossedQuiz(4, 4.1, qs)).toBeUndefined(); // already at the beat: resumed, not asked again
    expect(crossedQuiz(0, 1, qs)).toBeUndefined();
  });
  it("grades the pick and reports the right index", () => {
    expect(gradeAnswer(q, 1)).toEqual({ correct: true, answer: 1 });
    expect(gradeAnswer(q, 0)).toEqual({ correct: false, answer: 1 });
  });
});
