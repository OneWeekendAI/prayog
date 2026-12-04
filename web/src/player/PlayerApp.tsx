import { createEffect, createMemo, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { Button, IconButton, Slider } from "../ui";
import { draw, type Item, type Meta } from "../render";
import { Engine } from "../wasm";
import {
  beatIndexAt, beatsOf, syncAudio, captionAt, crossedPause, crossedQuiz, gradeAnswer, quizzesOf, fmtTime, interactivesOf, nextBeatTime, overridesJson, pauseTimes, prevBeatTime,
  setOverride, shownValue, snapValue, type Overrides, type PlayableScene, type Quiz,
} from "./player";
import "./player.css";

export interface PlayerAppProps {
  /** Scene JSON. */
  json: string;
  /** Start playing right away (default false: paused on the first frame). */
  autoplay?: boolean;
  /** Initial time in seconds. */
  start?: number;
  /** URL of the narration WAV (made by `narrate`); played in sync with the scene. Absent or unloadable: silent. */
  audioUrl?: string;
}

/** Interactive player: play/pause, scrubber with beat markers, beat navigation (buttons, arrow keys) and real
 *  sliders for the scene's interactive variables. Deliberately no editor chrome, so it can be embedded. */
export default function PlayerApp(props: PlayerAppProps) {
  let canvas!: HTMLCanvasElement;
  let stage!: HTMLDivElement;
  const engine = new Engine(props.json);
  const meta: Meta = JSON.parse(engine.meta_json());
  const scene = JSON.parse(props.json) as PlayableScene;
  const duration = engine.duration();
  const beats = beatsOf(scene);
  const interactive = interactivesOf(scene);
  const pauses = pauseTimes(beats, interactive);
  const quizzes = quizzesOf(scene);

  const [time, setTime] = createSignal(Math.min(Math.max(props.start ?? 0, 0), duration));
  const [playing, setPlaying] = createSignal(!!props.autoplay);
  const [overrides, setOverrides] = createSignal<Overrides>({});
  const [offered, setOffered] = createSignal(false); // paused at a slider's beat: nudge the viewer to drag it
  const [asked, setAsked] = createSignal<Quiz | undefined>(); // the open question, playback paused at its beat
  const [picked, setPicked] = createSignal<number | undefined>();
  let last = 0;
  let raf = 0;
  // voice-over: one <audio> element that follows the scene clock (play/pause, seeks, beat jumps)
  let audio: HTMLAudioElement | undefined;
  let audioOk = false;
  const followAudio = () => {
    if (!audio || !audioOk) return;
    const c = syncAudio(time(), audio.currentTime, playing(), audio.duration);
    if (c.seek !== undefined) audio.currentTime = c.seek;
    if (c.play && audio.paused) void audio.play().catch(() => undefined);
    else if (!c.play && !audio.paused) audio.pause();
  };

  const beatIdx = createMemo(() => beatIndexAt(beats, time()));
  const caption = createMemo(() => captionAt(beats, time()));
  const timelineValues = createMemo(() => JSON.parse(engine.tracker_values_json(time())) as Record<string, number>);
  const hasOverride = () => Object.keys(overrides()).length > 0;

  const paint = () => {
    if (!stage) return;
    const items: Item[] = JSON.parse(engine.frame_json_with(time(), overridesJson(overrides())));
    const r = stage.getBoundingClientRect();
    const fit = Math.min(r.width / meta.viewport.w, r.height / meta.viewport.h);
    const cw = Math.max(1, Math.floor(meta.viewport.w * fit));
    const ch = Math.max(1, Math.floor(meta.viewport.h * fit));
    canvas.style.width = `${cw}px`;
    canvas.style.height = `${ch}px`;
    draw(canvas, items, meta, cw, ch, window.devicePixelRatio || 1);
  };
  createEffect(() => {
    time();
    overrides();
    paint();
  });
  createEffect(() => {
    time();
    playing();
    followAudio();
  });

  const seek = (t: number) => {
    setTime(Math.min(Math.max(t, 0), duration));
    setOffered(false);
    setAsked(undefined);
  };
  const play = () => {
    if (time() >= duration - 1e-3) setTime(0);
    setOverrides({}); // releasing the sliders: the timeline drives the variables again
    setOffered(false);
    setAsked(undefined);
    setPlaying(true);
  };
  const answer = (i: number) => {
    if (picked() === undefined) setPicked(i);
  };
  const resume = () => {
    setAsked(undefined);
    setPicked(undefined);
    setPlaying(true);
  };
  const pause = () => setPlaying(false);
  const toggle = () => (playing() ? pause() : play());
  const next = () => {
    const t = nextBeatTime(beats, time());
    if (t !== null) seek(t);
  };
  const prev = () => seek(prevBeatTime(beats, time()));
  const jump = (t: number) => seek(t);

  const onSlide = (iv: (typeof interactive)[number], v: number) => {
    pause();
    setOffered(false);
    setOverrides((o) => setOverride(o, iv.var, snapValue(v, iv)));
  };

  const tick = (now: number) => {
    if (playing()) {
      const from = time();
      const to = from + (now - last) / 1000;
      const p = crossedPause(from, to, pauses);
      const q = crossedQuiz(from, to, quizzes);
      if (q && (p === undefined || q.beat <= p)) {
        setTime(q.beat);
        setPlaying(false);
        setPicked(undefined);
        setAsked(q);
      } else if (p !== undefined) {
        setTime(p);
        setPlaying(false);
        setOffered(true);
      } else if (to >= duration) {
        setTime(duration);
        setPlaying(false);
      } else setTime(to);
    }
    last = now;
    raf = requestAnimationFrame(tick);
  };

  const onKey = (e: KeyboardEvent) => {
    const tag = (e.target as HTMLElement | null)?.tagName;
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    if (tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA") return;
    if (e.key === "ArrowRight") { e.preventDefault(); next(); }
    else if (e.key === "ArrowLeft") { e.preventDefault(); prev(); }
    else if (e.key === " " && tag !== "BUTTON") { e.preventDefault(); toggle(); }
  };

  onMount(() => {
    if (props.audioUrl) {
      audio = new Audio(props.audioUrl);
      audio.preload = "auto";
      audio.addEventListener("loadedmetadata", () => {
        audioOk = Number.isFinite(audio!.duration);
        followAudio();
      });
      audio.addEventListener("error", () => {
        audioOk = false; // no WAV next to the scene: play silently
      });
    }
    last = performance.now();
    raf = requestAnimationFrame(tick);
    const ro = new ResizeObserver(paint);
    ro.observe(stage);
    window.addEventListener("keydown", onKey);
    onCleanup(() => {
      cancelAnimationFrame(raf);
      audio?.pause();
      ro.disconnect();
      window.removeEventListener("keydown", onKey);
      engine.free();
    });
  });

  return (
    <div class="player ui-text" data-testid="player">
      <div class="player-stage" ref={stage}>
        <canvas ref={canvas} data-testid="canvas" aria-label={meta.title || "Lesson"} />
      </div>
      <div class="player-caption" data-testid="player-caption" aria-live="polite">{caption()}</div>
      <div class="player-controls">
        <IconButton icon="skipPrev" label="Previous beat" variant="ghost" onClick={prev} />
        <IconButton icon={playing() ? "pause" : "play"} label={playing() ? "Pause" : "Play"} variant="secondary" onClick={toggle} />
        <IconButton icon="skipNext" label="Next beat" variant="ghost" onClick={next} disabled={nextBeatTime(beats, time()) === null} />
        <div class="player-track">
          <input class="scrub" type="range" aria-label="Seek" min="0" max={duration} step="0.01" value={time()} onInput={(e) => seek(parseFloat(e.currentTarget.value))} />
          <For each={beats}>
            {(b, i) => (
              <button
                type="button"
                class="beat-marker"
                classList={{ active: beatIdx() === i() }}
                style={{ left: `${(b.start / duration) * 100}%` }}
                title={b.text}
                aria-label={`Beat ${i() + 1} at ${fmtTime(b.start)}`}
                onClick={() => jump(b.start)}
              />
            )}
          </For>
        </div>
        <span class="player-time">{fmtTime(time())} / {fmtTime(duration)}</span>
      </div>
      <Show when={beats.length > 0}>
        <div class="player-beats" role="list" aria-label="Beats">
          <For each={beats}>
            {(b, i) => (
              <button type="button" role="listitem" class="beat-chip" classList={{ active: beatIdx() === i() }} title={b.text} aria-label={`Beat ${i() + 1}: ${b.text}`} onClick={() => jump(b.start)}>
                {i() + 1}
              </button>
            )}
          </For>
        </div>
      </Show>
      <Show when={asked()}>
        {(q) => (
          <div class="player-quiz" data-testid="player-quiz" role="group" aria-label="Question">
            <span class="player-hint">{q().question}</span>
            <div class="quiz-choices">
              <For each={q().choices}>
                {(c, i) => (
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={picked() !== undefined}
                    class={picked() !== undefined && i() === q().answer ? "quiz-right" : picked() === i() ? "quiz-wrong" : ""}
                    data-testid="quiz-choice"
                    onClick={() => answer(i())}
                  >
                    {c}
                  </Button>
                )}
              </For>
            </div>
            <Show when={picked() !== undefined}>
              <span class="quiz-result" data-testid="quiz-result" aria-live="polite">
                {gradeAnswer(q(), picked()!).correct ? "Correct." : `Not quite: the answer is ${q().choices[q().answer]}.`} {q().explain ?? ""}
              </span>
              <Button size="sm" variant="primary" data-testid="quiz-continue" onClick={resume}>Continue</Button>
            </Show>
          </div>
        )}
      </Show>
      <Show when={interactive.length > 0}>
        <div class="player-sliders" classList={{ offered: offered() }} data-testid="player-sliders" role="group" aria-label="Interactive variables">
          <span class="player-hint">{offered() ? "Your turn: drag to explore" : "Explore"}</span>
          <For each={interactive}>
            {(iv) => (
              <Slider
                label={iv.label ?? iv.var}
                name={iv.var}
                min={iv.min}
                max={iv.max}
                step={iv.step ?? (iv.max - iv.min) / 100}
                value={shownValue(iv.var, overrides(), timelineValues())}
                onChange={(v) => onSlide(iv, v)}
              />
            )}
          </For>
          <Show when={hasOverride()}>
            <Button size="sm" variant="ghost" icon="reset" onClick={() => setOverrides({})}>Back to the lesson</Button>
          </Show>
        </div>
      </Show>
    </div>
  );
}
