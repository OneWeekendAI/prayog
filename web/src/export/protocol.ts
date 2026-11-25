export type WorkerRequest =
  | { type: "video"; sceneJson: string; width: number; height: number; fps: number; start: number; end: number; hidden: string[]; testHook?: string }
  | { type: "png"; sceneJson: string; width: number; height: number; t: number; hidden: string[] };

export type WorkerResponse =
  | { type: "progress"; done: number; total: number; info?: string }
  | { type: "done"; buffer: ArrayBuffer; mime: string; ext: string; codec: string; label: string }
  /** `unsupported`: no usable encoder, the caller may fall back to MediaRecorder. */
  | { type: "error"; message: string; unsupported?: boolean };

export const hasWebCodecs = (): boolean =>
  typeof VideoEncoder !== "undefined" && typeof VideoFrame !== "undefined" && typeof OffscreenCanvas !== "undefined" && typeof Worker !== "undefined";
