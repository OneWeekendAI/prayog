const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
const pad = (n, w = 2) => String(Math.floor(n)).padStart(w, "0");
const tc = (s) => `${pad(s / 60)}:${pad(s % 60)}.${pad((s % 1) * 10, 1)}`;

/* theme: follows the system; the button overrides; ?theme=dark|light for review */
(() => {
  const q = new URLSearchParams(location.search).get("theme");
  let saved = null; try { saved = localStorage.getItem("prayog-theme"); } catch {}
  const t = q || saved; if (t) document.documentElement.dataset.theme = t;
  $(".theme").addEventListener("click", () => {
    const d = document.documentElement.dataset.theme;
    const dark = d ? d === "dark" : matchMedia("(prefers-color-scheme: dark)").matches;
    const n = dark ? "light" : "dark"; document.documentElement.dataset.theme = n;
    try { localStorage.setItem("prayog-theme", n); } catch {}
  });
})();

/* reveals */
const io = new IntersectionObserver((es) => es.forEach((e) => { if (e.isIntersecting) { e.target.classList.add("in"); io.unobserve(e.target); } }), { rootMargin: "0px 0px -6% 0px" });
$$(".rv").forEach((el, i) => { if (el.closest(".hero")) el.style.transitionDelay = 110 * i + "ms"; io.observe(el); });

/* videos: lazy-load, play only while visible */
const vio = new IntersectionObserver((es) => es.forEach((e) => {
  const v = e.target;
  if (e.isIntersecting) { if (!v.getAttribute("src") && v.dataset.src) v.src = v.dataset.src; if (!reduce) v.play().catch(() => {}); }
  else v.pause();
}), { rootMargin: "240px" });
$$("video").forEach((v) => { if (!v.closest(".hero")) vio.observe(v); });
const heroV = $(".hero video"); if (heroV) { heroV.muted = true; heroV.play().catch(() => {}); }

/* hero HUD follows the footage's own clock */
const hv = $(".hero video"), hf = $(".hud i"), ht = $(".hud b");
if (hv) { const tick = () => { if (hv.duration) { hf.style.width = (hv.currentTime / hv.duration * 100) + "%"; ht.textContent = tc(hv.currentTime); } requestAnimationFrame(tick); }; tick(); }

/* fixed scrub bar: scroll is time */
const secs = $$("[data-scene]"), tl = $(".scrub .tl"), head = $(".scrub .head"), fill = $(".scrub .fill"), tcEl = $(".scrub .tc"), nm = $(".scrub .nm");
const TOTAL = 90;
const marks = secs.map((s) => { const a = document.createElement("a"); a.className = "mk"; a.href = "#" + s.id; a.innerHTML = `<span>${s.dataset.scene}</span>`; a.setAttribute("aria-label", s.dataset.scene); tl.appendChild(a); return a; });
function onScroll() {
  const max = Math.max(1, document.documentElement.scrollHeight - innerHeight), p = Math.min(1, Math.max(0, scrollY / max));
  head.style.left = p * 100 + "%"; fill.style.width = p * 100 + "%"; tcEl.textContent = "t " + tc(p * TOTAL);
  document.body.style.setProperty("--gy", (-scrollY * .25) + "px");
  let cur = 0; secs.forEach((s, i) => { if (s.getBoundingClientRect().top < innerHeight * .45) cur = i; });
  marks.forEach((m, i) => m.classList.toggle("on", i === cur)); nm.textContent = secs[cur].dataset.scene;
}
function place() { const max = Math.max(1, document.documentElement.scrollHeight - innerHeight); secs.forEach((s, i) => { marks[i].style.left = Math.min(100, Math.max(0, s.offsetTop / max * 100)) + "%"; }); onScroll(); }
addEventListener("scroll", onScroll, { passive: true }); addEventListener("resize", place); addEventListener("load", place); place();

/* projectile lab: every number is a pure function of t */
(() => {
  const svg = $("#plot"); if (!svg) return;
  const g = 9.81, v0 = 24, th = 55 * Math.PI / 180, vx = v0 * Math.cos(th), vy0 = v0 * Math.sin(th), T = 2 * vy0 / g, R = vx * T, H = vy0 * vy0 / (2 * g);
  const X0 = 60, Y0 = 330, sx = 560 / R, sy = Math.min(250 / H, sx);
  const P = (t) => [X0 + vx * t * sx, Y0 - (vy0 * t - .5 * g * t * t) * sy];
  const pts = []; for (let i = 0; i <= 60; i++) pts.push(P(T * i / 60).map((n) => n.toFixed(1)).join(","));
  $("#ghost").setAttribute("d", "M" + pts.join("L"));
  const sl = $("#t"), out = $("#tv"), ball = $("#ball"), rocket = $("#rocket"), trail = $("#trail"), a = { x: $("#vx"), y: $("#vy"), v: $("#vv") };
  const ro = { t: $("#r-t"), x: $("#r-x"), y: $("#r-y"), vy: $("#r-vy") };
  let auto = !reduce, ph = 0, mv;
  const arrow = (el, x, y, dx, dy) => { el.setAttribute("x1", x); el.setAttribute("y1", y); el.setAttribute("x2", x + dx); el.setAttribute("y2", y + dy); };
  function draw(u) {
    const t = u * T, [x, y] = P(t), vyt = vy0 - g * t, k = 4;
    ball.setAttribute("cx", x); ball.setAttribute("cy", y);
    rocket.setAttribute("transform", `translate(${x.toFixed(1)} ${y.toFixed(1)}) rotate(${(Math.atan2(-vyt * sy, vx * sx) * 180 / Math.PI).toFixed(2)}) scale(1.55)`);
    rocket.classList.add("moving"); clearTimeout(mv); mv = setTimeout(() => rocket.classList.remove("moving"), 220);
    const n = Math.max(1, Math.round(u * 60)); trail.setAttribute("d", "M" + pts.slice(0, n + 1).join("L"));
    arrow(a.x, x, y, vx * k, 0); arrow(a.y, x, y, 0, -vyt * k); arrow(a.v, x, y, vx * k, -vyt * k);
    out.textContent = t.toFixed(2) + " s"; sl.value = u * 1000;
    ro.t.textContent = t.toFixed(2) + " s"; ro.x.textContent = (vx * t).toFixed(1) + " m"; ro.y.textContent = (vy0 * t - .5 * g * t * t).toFixed(1) + " m"; ro.vy.textContent = vyt.toFixed(1) + " m/s";
  }
  sl.addEventListener("input", () => { auto = false; draw(sl.value / 1000); });
  let last = performance.now(), vis = false;
  new IntersectionObserver((e) => vis = e[0].isIntersecting).observe(svg);
  (function loop(now) { const dt = Math.min(.05, (now - last) / 1000); last = now; if (auto && vis) { ph += dt / 6; if (ph > 1.2) ph = 0; draw(Math.min(1, ph)); } requestAnimationFrame(loop); })(last);
  draw(.4);
})();

/* agent terminal: real tool names, typed once when visible */
(() => {
  const term = $("#term"); if (!term) return;
  const lines = $$(".ln", term);
  if (reduce) { lines.forEach((l) => l.classList.add("on")); return; }
  let started = false;
  new IntersectionObserver((e) => { if (e[0].isIntersecting && !started) { started = true; run(); } }, { threshold: .35 }).observe(term);
  async function run() { for (const l of lines) { l.classList.add("on"); await new Promise((r) => setTimeout(r, +l.dataset.d || 600)); } }
})();

/* copy */
$$(".copy").forEach((b) => b.addEventListener("click", async () => {
  try { await navigator.clipboard.writeText($(b.dataset.target).textContent.trim()); b.textContent = "Copied"; } catch { b.textContent = "Select and copy"; }
  setTimeout(() => (b.textContent = "Copy"), 1600);
}));

/* logo: the dot rides the arc like a thrown ball */
(() => {
  const dot = $(".brand .m-dot"), arc = $(".brand .m-arc"); if (!dot || reduce) return;
  const L = arc.getTotalLength();
  (function f(now) {
    const u = (now / 5200) % 1, s = u < .5 ? 2 * u * u : 1 - 2 * (1 - u) * (1 - u); // ease-in-out sweep, left to right
    const p = arc.getPointAtLength(L * (.12 + .76 * s)); dot.setAttribute("cx", p.x); dot.setAttribute("cy", p.y);
    requestAnimationFrame(f);
  })(performance.now());
})();
