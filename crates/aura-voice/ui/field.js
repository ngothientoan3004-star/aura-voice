// The wave field. Each speaker is a source. A ring is as thick as the PC's sound was when it left the
// speaker, so what moves here is the music itself; in silence nothing moves.
// An echoing speaker starts a ring when the transmitter's ring reaches it.
"use strict";

const Field = (() => {
  const canvas = document.getElementById("field");
  const ctx = canvas.getContext("2d");
  const COLOR = { speaks: "#d8102a", echoes: "#1f34d6" };
  const SPEED = 170; // px per second
  const START = 92; // just outside the disc
  // Rings travel outwards, or stay in place and only swell when Windows' animations are off.
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let travel = (localStorage.getItem("rings") ?? (calm ? "swell" : "travel")) === "travel";
  const nodes = new Map();
  let beats = []; // { t, level }
  let peak = 0;
  let peakSince = 0;
  let loudest = 0.05;
  let running = false;
  let last = 0;
  let moved = false; // something was dragged or slid in the previous picture

  function resize() {
    const d = Math.min(devicePixelRatio || 1, 1.5);
    canvas.width = innerWidth * d;
    canvas.height = innerHeight * d;
    ctx.setTransform(d, 0, 0, d, 0, 0);
    wake();
  }

  function wake() {
    if (running || document.hidden) return;
    running = true;
    requestAnimationFrame(frame);
  }

  // Thickness is relative to the loudest moment of the last while, so a quiet song still draws bold rings.
  function hear(level) {
    const now = performance.now();
    peak = Math.max(peak, level);
    if (now - peakSince < 230) return;
    loudest = Math.max(loudest * 0.985, peak, 0.05);
    if (peak > 0.01) beats.push({ t: now, level: (peak / loudest) ** 1.8 });
    peak = 0;
    peakSince = now;
    wake();
  }

  function rings(n, delay, now, reach) {
    ctx.strokeStyle = COLOR[n.kind];
    if (!travel) {
      for (let i = 0; START + 18 + i * 34 < reach; i++) {
        const r = START + 18 + i * 34;
        const at = now - (delay + (r - START) / SPEED) * 1000;
        const b = beats.findLast((x) => x.t <= at);
        if (!b || at - b.t > 700) continue;
        ctx.globalAlpha = (1 - r / reach) ** 0.7;
        ctx.lineWidth = 1.5 + b.level * 20;
        ctx.beginPath();
        ctx.arc(n.x, n.y, r, 0, 7);
        ctx.stroke();
      }
      return;
    }
    for (const b of beats) {
      const r = START + ((now - b.t) / 1000 - delay) * SPEED;
      if (r < START || r > reach) continue;
      ctx.globalAlpha = (1 - r / reach) ** 0.7;
      ctx.lineWidth = 1.5 + b.level * 20;
      ctx.beginPath();
      ctx.arc(n.x, n.y, r, 0, 7);
      ctx.stroke();
    }
  }

  function frame(now) {
    if (document.hidden) { running = false; return; }
    // 30 pictures a second are enough for slow rings and halve the work.
    if (now - last < (travel || moved ? 30 : 110)) { requestAnimationFrame(frame); return; }
    last = now;
    let moving = false;
    moved = false;
    for (const n of nodes.values()) {
      const dx = n.tx - n.x, dy = n.ty - n.y;
      if (Math.abs(dx) + Math.abs(dy) > 0.5) {
        const k = calm || n.held ? 1 : 0.2;
        n.x += dx * k;
        n.y += dy * k;
        moving = moved = true;
      } else { n.x = n.tx; n.y = n.ty; }
      n.el.style.transform = `translate(${n.x.toFixed(1)}px, ${n.y.toFixed(1)}px)`;
    }

    const reach = Math.hypot(innerWidth, innerHeight) * 0.62;
    beats = beats.filter((b) => now - b.t < (reach / SPEED) * 2000);
    ctx.clearRect(0, 0, innerWidth, innerHeight);
    ctx.globalCompositeOperation = "multiply";
    const all = [...nodes.values()];
    if (!all.length) {
      // Nobody here yet: the room listens.
      ctx.strokeStyle = "#2b0712";
      ctx.lineWidth = 1.5;
      for (let r = 30; r < reach; r += 46) {
        ctx.globalAlpha = 0.4 * (1 - r / reach);
        ctx.beginPath();
        ctx.arc(innerWidth / 2, innerHeight * 0.6, r, 0, 7);
        ctx.stroke();
      }
    }
    const voice = all.find((n) => n.kind === "speaks");
    for (const n of all) {
      if (n.kind === "off") continue;
      // At rest: thin rings, so a speaker that is on never looks like one that is off.
      ctx.strokeStyle = COLOR[n.kind] || "#2b0712";
      ctx.lineWidth = 1.2;
      for (let i = 0; i < 5; i++) {
        ctx.globalAlpha = 0.34 - i * 0.06;
        ctx.beginPath();
        ctx.arc(n.x, n.y, START + 18 + i * 34, 0, 7);
        ctx.stroke();
      }
      if (n.kind === "speaks") rings(n, 0, now, reach);
      if (n.kind === "echoes" && voice) {
        rings(n, Math.max(0, Math.hypot(n.x - voice.x, n.y - voice.y) - START) / SPEED, now, reach * 0.8);
      }
    }
    ctx.globalAlpha = 1;
    if (moving || beats.length) requestAnimationFrame(frame);
    else running = false;
  }

  // Puts a speaker at (x, y); a new one appears there directly.
  function place(key, el, kind, x, y) {
    let n = nodes.get(key);
    if (!n) nodes.set(key, (n = { x, y, held: false }));
    Object.assign(n, { el, kind });
    if (!n.held) { n.tx = x; n.ty = y; }
    wake();
  }

  addEventListener("resize", resize);
  document.addEventListener("visibilitychange", wake);
  resize();

  return {
    hear, place, wake,
    get travels() { return travel; },
    set travels(on) { travel = on; localStorage.setItem("rings", on ? "travel" : "swell"); wake(); },
    get: (key) => nodes.get(key),
    drop: (key) => { nodes.delete(key); wake(); },
  };
})();
