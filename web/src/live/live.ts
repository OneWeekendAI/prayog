/** Client for the prayog-mcp live preview: scene JSON from /api/scene, change notifications from /api/events (SSE).
 *  Pure logic with injectable fetch/EventSource so it is unit-testable. Read-only: it never writes to storage. */

export type LiveState = "connecting" | "connected" | "reconnecting";

export interface LiveSource {
  addEventListener(type: string, fn: (e: { data?: string }) => void): void;
  onopen: ((e: unknown) => void) | null;
  onerror: ((e: unknown) => void) | null;
  close(): void;
}

export interface LiveOptions {
  /** Origin of the preview server ("" = same origin). */
  base?: string;
  fetch?: (url: string) => Promise<{ ok: boolean; status: number; text(): Promise<string> }>;
  eventSource?: (url: string) => LiveSource;
  onScene: (json: string, revision: number | undefined) => void;
  /** Called for EVERY change notification (also edits that leave the picture unchanged), with the server revision. */
  onEvent?: (revision: number) => void;
  onState: (s: LiveState) => void;
  onError?: (message: string) => void;
}

/** Start listening. Returns a stop function. */
export function startLive(o: LiveOptions): () => void {
  const base = o.base ?? "";
  const doFetch = o.fetch ?? ((u: string) => fetch(u, { cache: "no-store" }));
  const mkSource = o.eventSource ?? ((u: string) => new EventSource(u) as unknown as LiveSource);
  let stopped = false;
  let seq = 0; // newer requests win over slower, older ones

  const load = async (revision?: number) => {
    const mine = ++seq;
    try {
      const r = await doFetch(`${base}/api/scene`);
      if (!r.ok) throw new Error(`the preview server answered ${r.status}`);
      const text = await r.text();
      if (stopped || mine !== seq) return;
      o.onScene(text, revision);
    } catch (e) {
      if (!stopped && mine === seq) o.onError?.(`Could not load the scene: ${(e as Error).message}`);
    }
  };

  o.onState("connecting");
  void load();
  const src = mkSource(`${base}/api/events`);
  src.onopen = () => !stopped && o.onState("connected");
  src.onerror = () => !stopped && o.onState("reconnecting"); // EventSource retries by itself
  src.addEventListener("scene", (e) => {
    let rev: number | undefined;
    try { rev = JSON.parse(e.data ?? "{}").revision; } catch { /* the payload is only a hint */ }
    if (rev !== undefined) o.onEvent?.(rev);
    void load(rev);
  });
  return () => {
    stopped = true;
    src.close();
  };
}

const STATE_LABEL: Record<LiveState, string> = { connecting: "Connecting", connected: "Live", reconnecting: "Reconnecting" };

/** Text of the status badge: the connection state plus the server revision once one has arrived. */
export const badgeLabel = (state: LiveState, revision: number | undefined) =>
  revision === undefined ? STATE_LABEL[state] : `${STATE_LABEL[state]} · rev ${revision}`;

/** A short "updated" flash: `set(true)` on every fire, `set(false)` after `ms` of quiet. */
export function createPulse(set: (on: boolean) => void, ms = 900) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  return {
    fire() {
      if (timer !== undefined) clearTimeout(timer);
      set(true);
      timer = setTimeout(() => {
        timer = undefined;
        set(false);
      }, ms);
    },
    dispose() {
      if (timer !== undefined) clearTimeout(timer);
      timer = undefined;
    },
  };
}

export const isLive = (search: string) => new URLSearchParams(search).has("live");

/** Keep the play position across a scene swap, clamped to the new duration. */
export const clampTime = (t: number, duration: number) => Math.max(0, Math.min(t, duration));
