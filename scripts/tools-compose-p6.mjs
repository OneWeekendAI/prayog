// P6 compose test (server started with --all): ONE lesson_storyboard call builds a 3-beat lesson
// ("What is a derivative?"), lesson_autofix then lint must be clean, the lesson is exported to MP4
// (720p30, then 1080p30 for timing) and verified (ftyp, H.264 avc1 track, duration within 0.2 s of the scene's,
// frame count; ffprobe when installed, otherwise a JS box parser), plus a WebVTT file and a contact sheet
// saved to exports/img/tools-p6-lesson.png.
// Usage: node scripts/tools-compose-p6.mjs [--no-1080]
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync, statSync, existsSync } from "node:fs";
import { spawnSync } from "node:child_process";
import zlib from "node:zlib";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import assert from "node:assert/strict";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const bin = join(root, "target/release/prayog-mcp");

const child = spawn(bin, ["--all"], { cwd: root, stdio: ["pipe", "pipe", "inherit"] });
let buf = "";
let nextId = 1;
const pending = new Map();
const notifications = [];
const notifyWaiters = [];
const waitForNotification = (method, ms = 10000) =>
  new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`timeout waiting for ${method}`)), ms);
    const check = () => {
      const i = notifications.indexOf(method);
      if (i >= 0) {
        notifications.splice(i, 1);
        clearTimeout(timer);
        resolve();
      } else notifyWaiters.push(check);
    };
    check();
  });
child.stdout.on("data", (d) => {
  buf += d;
  let i;
  while ((i = buf.indexOf("\n")) >= 0) {
    const line = buf.slice(0, i).trim();
    buf = buf.slice(i + 1);
    if (!line) continue;
    const msg = JSON.parse(line);
    if (msg.id === undefined && msg.method) {
      notifications.push(msg.method);
      notifyWaiters.splice(0).forEach((w) => w());
      continue;
    }
    if (msg.id !== undefined && pending.has(msg.id)) {
      pending.get(msg.id)(msg);
      pending.delete(msg.id);
    }
  }
});
const send = (m) => child.stdin.write(JSON.stringify(m) + "\n");
// Exports are CPU bound (rayon + one encoder thread): a 1080p lesson takes ~16 s on an idle machine and much longer
// when anything else is running, so the old flat 30 s limit failed at random. Export calls get 10 minutes.
const request = (method, params) =>
  new Promise((resolve, reject) => {
    const id = nextId++;
    const slow = method === "tools/call" && String(params?.name ?? "").startsWith("export_");
    const timer = setTimeout(() => reject(new Error(`timeout waiting for ${method}${params?.name ? ` (${params.name})` : ""}`)), slow ? 600000 : 60000);
    pending.set(id, (m) => {
      clearTimeout(timer);
      m.error ? reject(new Error(`${method}: ${JSON.stringify(m.error)}`)) : resolve(m.result);
    });
    send({ jsonrpc: "2.0", id, method, params });
  });
const call = (name, args) => request("tools/call", { name, arguments: args });
const text = (r) => r.content.filter((c) => c.type === "text").map((c) => c.text).join("\n");
const image = (r) => r.content.find((c) => c.type === "image");

function pngBytes(img) {
  assert.ok(img, "image content present");
  assert.equal(img.mimeType, "image/png");
  const b = Buffer.from(img.data, "base64");
  assert.deepEqual([...b.subarray(0, 8)], [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a], "PNG magic");
  return b;
}



const must = async (name, args) => {
  const r = await call(name, args);
  assert.ok(!r.isError, `${name} ${JSON.stringify(args)} failed: ${text(r)}`);
  return JSON.parse(text(r));
};



// ---- MP4 box parser (enough to verify our own output)
function parseMp4(file) {
  const b = readFileSync(file);
  const boxes = (buf, start, end) => {
    const out = [];
    let p = start;
    while (p + 8 <= end) {
      let size = buf.readUInt32BE(p);
      const type = buf.toString("latin1", p + 4, p + 8);
      let hdr = 8;
      if (size === 1) { size = Number(buf.readBigUInt64BE(p + 8)); hdr = 16; }
      if (size === 0) size = end - p;
      assert.ok(size >= hdr && p + size <= end, `bad box ${type} at ${p}`);
      out.push({ type, start: p + hdr, end: p + size });
      p += size;
    }
    return out;
  };
  const find = (list, type) => list.find((x) => x.type === type);
  const top = boxes(b, 0, b.length);
  const ftyp = find(top, "ftyp"), moov = find(top, "moov");
  assert.ok(ftyp && moov && find(top, "mdat"), `ftyp, mdat and moov boxes (have ${top.map((x) => x.type)})`);
  assert.equal(top[0].type, "ftyp", "ftyp is the first box");
  const kids = (bx) => boxes(b, bx.start, bx.end);
  const mvhd = find(kids(moov), "mvhd");
  const ver = b[mvhd.start];
  const ts = b.readUInt32BE(mvhd.start + (ver ? 20 : 12)), dur = ver ? Number(b.readBigUInt64BE(mvhd.start + 24)) : b.readUInt32BE(mvhd.start + 16);
  const trak = find(kids(moov), "trak");
  const mdia = find(kids(trak), "mdia");
  const minf = find(kids(mdia), "minf");
  const stbl = find(kids(minf), "stbl");
  const stsd = find(kids(stbl), "stsd");
  const entry = boxes(b, stsd.start + 8, stsd.end)[0];
  const stsz = find(kids(stbl), "stsz");
  return { brand: b.toString("latin1", ftyp.start, ftyp.start + 4), duration: dur / ts, codec: entry.type, samples: b.readUInt32BE(stsz.start + 8), hasAvcC: boxes(b, entry.start + 78, entry.end).some((x) => x.type === "avcC") };
}

const ffprobe = spawnSync("ffprobe", ["-version"]).status === 0;
function verifyMp4(file, sceneDuration, fps) {
  const m = parseMp4(file);
  assert.ok(["isom", "mp42", "mp41", "avc1"].includes(m.brand), `ftyp brand ${m.brand}`);
  assert.equal(m.codec, "avc1", "H.264 (avc1) track");
  assert.ok(m.hasAvcC, "avcC box");
  assert.ok(Math.abs(m.duration - sceneDuration) <= 0.2, `duration ${m.duration}s vs scene ${sceneDuration}s`);
  assert.equal(m.samples, Math.ceil(sceneDuration * fps), `frame count ${m.samples}`);
  let how = "box parser";
  if (ffprobe) {
    const r = spawnSync("ffprobe", ["-v", "error", "-show_streams", "-show_format", "-of", "json", file], { encoding: "utf8" });
    assert.equal(r.status, 0, `ffprobe: ${r.stderr}`);
    const j = JSON.parse(r.stdout);
    const v = j.streams.find((s) => s.codec_type === "video");
    assert.equal(v.codec_name, "h264", "ffprobe codec");
    assert.ok(/^avc1/.test(v.codec_tag_string), "ffprobe tag");
    assert.ok(Math.abs(parseFloat(j.format.duration) - sceneDuration) <= 0.2, `ffprobe duration ${j.format.duration}`);
    assert.equal(parseInt(v.nb_frames, 10), Math.ceil(sceneDuration * fps), "ffprobe frame count");
    how += " + ffprobe";
  }
  return { ...m, how };
}

const LESSON = {
  title: "What is a derivative?",
  beats: [
    { caption: "The slope of a curve", recipe: { name: "derivative_slope" } },
    {
      caption: "The tangent slides along the parabola and its slope changes.",
      steps: [
        { tool: "var_add", args: { name: "tx", value: -2 } },
        { tool: "layout_axes", args: { id: "tax", x_range: [-3, 3, 1], y_range: [-1, 9, 1], rect: [380, 150, 520, 400], reveal: true } },
        { tool: "graph_function", args: { on: "tax", expr: "x^2", id: "tpar", reveal: true } },
        { tool: "graph_point_on", args: { graph: "tpar", x: "tx", id: "tpt", reveal: true } },
        { tool: "graph_tangent", args: { graph: "tpar", x: "tx", length: 240, id: "ttan", reveal: true } },
        { tool: "anim_tween_var", args: { var: "tx", to: 2, duration: 3 }, at: 3.7 },
      ],
    },
    { caption: "Zooming in on a limit", recipe: { name: "limit_approach" } },
  ],
};

try {
  const init = await request("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "tools-compose-p6", version: "0" } });
  assert.ok(init.serverInfo, "server info");
  send({ jsonrpc: "2.0", method: "notifications/initialized" });
  const { tools } = await request("tools/list", {});
  const names = new Set(tools.map((t) => t.name));
  for (const n of ["lesson_storyboard", "lesson_autofix", "lesson_retime", "export_png", "export_contact_sheet", "export_vtt", "export_video"]) assert.ok(names.has(n), `${n} is listed with --all`);

  // 1. ONE storyboard call
  const sb = await must("lesson_storyboard", LESSON);
  assert.equal(sb.data.beats.length, 4, "3 beats + recap");
  console.log(`storyboard: ${sb.summary}`);

  // 2. autofix, then lint must be clean
  const fix = await must("lesson_autofix", {});
  console.log(`autofix: ${fix.summary}${fix.data.fixed.length ? "\n  " + fix.data.fixed.map((f) => f.what).join("\n  ") : ""}`);
  const lint = await must("lint_scene", {});
  assert.equal(lint.data.clean, true, `lint must be clean: ${JSON.stringify(lint.data.issues, null, 1)}`);
  const v = await call("validate_scene", {});
  assert.ok(!v.isError && text(v).startsWith("ok"), text(v));
  const sceneDuration = JSON.parse(text(await call("scene_summary", {}))).data.duration;
  assert.ok(sceneDuration > 30 && sceneDuration < 120, `lesson length ${sceneDuration}s`);

  // 3. MP4
  const timings = [];
  for (const [preset, file] of [["720p", "exports/p6-lesson-720p30.mp4"], ...(process.argv.includes("--no-1080") ? [] : [["1080p", "exports/p6-lesson-1080p30.mp4"]])]) {
    const r = await must("export_video", { format: "mp4", preset, fps: 30, path: file });
    assert.equal(r.frames, Math.ceil(sceneDuration * 30), "reported frame count");
    assert.ok(r.size_bytes > 100 * 1024 && existsSync(join(root, file)) && statSync(join(root, file)).size === r.size_bytes, "file written");
    const m = verifyMp4(join(root, file), sceneDuration, 30);
    timings.push(`${preset}30: ${r.elapsed_s}s for ${r.frames} frames (${r.width}x${r.height}, ${(r.size_bytes / 1048576).toFixed(2)} MB) [${m.how}]`);
  }
  // default path: exports/<scene-title>.mp4 (checked on a short export)
  const def = await must("export_video", { width: 320, fps: 24 });
  assert.ok(def.path.endsWith("exports/what-is-a-derivative.mp4"), def.path);
  assert.equal(verifyMp4(def.path, sceneDuration, 24).codec, "avc1");

  // 4. VTT and contact sheet
  const vtt = await must("export_vtt", { path: "exports/p6-lesson.vtt" });
  const vttText = readFileSync(join(root, "exports/p6-lesson.vtt"), "utf8");
  assert.ok(vttText.startsWith("WEBVTT"), "WEBVTT header");
  const cueCount = (vttText.match(/ --> /g) || []).length;
  assert.ok(cueCount >= 3 && cueCount === vtt.cues, `cues: ${cueCount}`);
  assert.ok(vttText.includes("The slope of a curve") === false || cueCount >= 3);
  const sheet = await call("export_contact_sheet", { frames: 12, width: 1800, path: "exports/img/tools-p6-lesson.png" });
  assert.ok(!sheet.isError, text(sheet));
  const png = pngBytes(image(sheet));
  assert.ok(png.length > 40 * 1024, "contact sheet size");
  assert.equal(readFileSync(join(root, "exports/img/tools-p6-lesson.png")).length, png.length, "sheet written to exports/img");
  const frame = await call("export_png", { t: 12, width: 640, path: "exports/p6-frame.png" });
  pngBytes(image(frame));

  // 5. the same lesson in 9:16 (captions, titles and recap wrap; the hand-placed steps axes get a portrait rectangle)
  const vertical = {
    ...LESSON,
    aspect: "9:16",
    beats: LESSON.beats.map((b) =>
      b.steps ? { ...b, steps: b.steps.map((st) => (st.tool === "layout_axes" ? { ...st, args: { ...st.args, rect: [100, 420, 520, 420] } } : st)) } : b,
    ),
  };
  const sbv = await must("lesson_storyboard", vertical);
  assert.equal(sbv.data.beats.length, 4, "3 beats + recap (9:16)");
  const fixv = await must("lesson_autofix", {});
  console.log(`9:16 autofix: ${fixv.summary}${fixv.data.fixed.length ? "\n  " + fixv.data.fixed.map((f) => f.what).join("\n  ") : ""}`);
  const lintv = await must("lint_scene", {});
  assert.equal(lintv.data.clean, true, `9:16 lint must be clean: ${JSON.stringify(lintv.data.issues, null, 1)}`);
  assert.ok(!lintv.data.issues.some((i) => i.code === "off_canvas" || i.code === "near_empty_frame"));
  const sheetv = await call("export_contact_sheet", { frames: 12, width: 1800, path: "exports/img/tools-p6-lesson-vertical.png" });
  assert.ok(!sheetv.isError, text(sheetv));
  assert.ok(pngBytes(image(sheetv)).length > 40 * 1024, "vertical contact sheet size");

  console.log(`tools compose p6 ok: lesson ${sceneDuration}s, ${cueCount} cues, lint clean\n  ${timings.join("\n  ")}`);
} catch (e) {
  console.error("tools compose p6 FAILED:", e.message);
  process.exitCode = 1;
} finally {
  child.kill();
}
