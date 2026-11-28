import { afterEach, describe, expect, it, vi } from "vitest";
import { badgeLabel, clampTime, createPulse, isLive, startLive, type LiveSource, type LiveState } from "./live";

class FakeSource implements LiveSource {
  onopen: ((e: unknown) => void) | null = null;
  onerror: ((e: unknown) => void) | null = null;
  closed = false;
  handlers: Record<string, (e: { data?: string }) => void> = {};
  addEventListener(t: string, fn: (e: { data?: string }) => void) { this.handlers[t] = fn; }
  close() { this.closed = true; }
  emit(revision: number) { this.handlers.scene({ data: JSON.stringify({ revision }) }); }
}

const flush = () => new Promise((r) => setTimeout(r, 0));

function setup(scenes: string[]) {
  const src = new FakeSource();
  const urls: string[] = [];
  let i = 0;
  const got: Array<[string, number | undefined]> = [];
  const states: LiveState[] = [];
  const errors: string[] = [];
  const stop = startLive({
    fetch: async (u) => { urls.push(u); const body = scenes[Math.min(i++, scenes.length - 1)]; return { ok: true, status: 200, text: async () => body }; },
    eventSource: () => src,
    onScene: (j, r) => got.push([j, r]),
    onState: (s) => states.push(s),
    onError: (m) => errors.push(m),
  });
  return { src, urls, got, states, errors, stop };
}

afterEach(() => localStorage.clear());

describe("live client", () => {
  it("loads the scene initially and reports connection state", async () => {
    const t = setup(['{"a":1}']);
    expect(t.states).toEqual(["connecting"]);
    await flush();
    expect(t.got).toEqual([['{"a":1}', undefined]]);
    expect(t.urls[0]).toBe("/api/scene");
    t.src.onopen!({});
    expect(t.states.at(-1)).toBe("connected");
  });

  it("refetches on every scene event and passes the revision", async () => {
    const t = setup(['{"v":1}', '{"v":2}']);
    await flush();
    t.src.emit(5);
    await flush();
    expect(t.got.map((g) => g[0])).toEqual(['{"v":1}', '{"v":2}']);
    expect(t.got[1][1]).toBe(5);
  });

  it("shows reconnecting on error and connected again on reopen", () => {
    const t = setup(["{}"]);
    t.src.onopen!({});
    t.src.onerror!({});
    expect(t.states.at(-1)).toBe("reconnecting");
    t.src.onopen!({});
    expect(t.states.at(-1)).toBe("connected");
  });

  it("drops stale responses and reports fetch failures", async () => {
    const src = new FakeSource();
    const got: string[] = [];
    const errors: string[] = [];
    const resolvers: Array<(s: string) => void> = [];
    startLive({
      fetch: () => new Promise((res) => resolvers.push((s) => res({ ok: true, status: 200, text: async () => s }))),
      eventSource: () => src,
      onScene: (j) => got.push(j),
      onState: () => {},
      onError: (m) => errors.push(m),
    });
    src.emit(1); // second request starts while the first is still pending
    resolvers[1]("new");
    await flush();
    resolvers[0]("old");
    await flush();
    expect(got).toEqual(["new"]);

    const bad = setup(["x"]);
    bad.stop();
    const failing = startLive({ fetch: async () => ({ ok: false, status: 404, text: async () => "" }), eventSource: () => new FakeSource(), onScene: () => {}, onState: () => {}, onError: (m) => errors.push(m) });
    await flush();
    expect(errors[0]).toContain("404");
    failing();
  });

  it("stops: closes the stream and ignores late data", async () => {
    const t = setup(['{"a":1}']);
    t.stop();
    expect(t.src.closed).toBe(true);
    await flush();
    expect(t.got).toEqual([]);
  });

  it("never touches storage", async () => {
    const spy = vi.spyOn(Storage.prototype, "setItem");
    localStorage.setItem("prayog.scene.v1", "mine");
    spy.mockClear();
    const t = setup(['{"a":1}', '{"a":2}']);
    await flush();
    t.src.onopen!({});
    t.src.emit(2);
    await flush();
    t.stop();
    expect(spy).not.toHaveBeenCalled();
    expect(localStorage.getItem("prayog.scene.v1")).toBe("mine");
    spy.mockRestore();
  });

  it("helpers", () => {
    expect(isLive("?live=1")).toBe(true);
    expect(isLive("?gallery")).toBe(false);
    expect(clampTime(9, 4)).toBe(4);
    expect(clampTime(-1, 4)).toBe(0);
    expect(clampTime(2, 4)).toBe(2);
  });

  it("reports every event, even when the scene did not change", async () => {
    const events: number[] = [];
    const src = new FakeSource();
    const stop = startLive({
      fetch: async () => ({ ok: true, status: 200, text: async () => '{"same":1}' }),
      eventSource: () => src,
      onScene: () => {},
      onState: () => {},
      onEvent: (r) => events.push(r),
    });
    await flush();
    src.emit(3);
    src.emit(4); // the scene JSON is identical: still an event
    await flush();
    stop();
    expect(events).toEqual([3, 4]);
  });

  it("badge shows the connection state and the revision", () => {
    expect(badgeLabel("connected", undefined)).toBe("Live");
    expect(badgeLabel("connected", 12)).toBe("Live · rev 12");
    expect(badgeLabel("reconnecting", 12)).toBe("Reconnecting · rev 12");
    expect(badgeLabel("connecting", undefined)).toBe("Connecting");
  });

  it("pulse turns on at each event and off after its time, restarting when events overlap", () => {
    vi.useFakeTimers();
    const seen: boolean[] = [];
    const p = createPulse((on) => seen.push(on), 500);
    p.fire();
    vi.advanceTimersByTime(300);
    p.fire(); // restarts the timer
    vi.advanceTimersByTime(300);
    expect(seen).toEqual([true, true]); // still on: 300 ms since the second event
    vi.advanceTimersByTime(300);
    expect(seen).toEqual([true, true, false]);
    p.fire();
    p.dispose();
    vi.advanceTimersByTime(1000);
    expect(seen[seen.length - 1]).toBe(true); // disposed: no timer fires afterwards
    vi.useRealTimers();
  });
});
