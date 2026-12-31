// The Aura Voice window: shows what the Rust side reports and sends it the user's commands.
"use strict";

const { invoke, Channel } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

let speakers = [];
let snapshot = {};
let settings = { battery_alert_threshold: 20, battery_alert_enabled: true, main_speaker: "" };
let open = null; // id of the speaker in the panel
let draft = []; // equalizer bands not applied yet
let busy = false;
let hearing = false; // the PC is playing something

const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
// "JBL Go 4" is "Go 4" where space is short; its words stay on one line.
const short = (s) => s.name.replace(/^JBL\s+/i, "").replaceAll(" ", "\u00a0");
const keyOf = (s) => s.id;

// ---------- messages and commands ----------
let toastTimer;
function say(text, bad = false, stay = false) {
  const el = $("toast");
  el.textContent = text;
  el.classList.toggle("bad", bad);
  el.hidden = false;
  clearTimeout(toastTimer);
  if (!stay) toastTimer = setTimeout(() => { el.hidden = true; }, bad ? 7000 : 3800);
}

// One Bluetooth command at a time; the message always tells how it really ended.
async function run(progress, action, failed = "") {
  if (busy) return say("Still working on the previous command. Try again in a moment.");
  busy = true;
  document.body.classList.add("busy");
  say(progress, false, true);
  try {
    say(await action());
  } catch (e) {
    const text = String(e);
    if (text.startsWith("WAITING:")) say(text.slice(8), false, true);
    else say(failed ? `${failed}: ${text}` : text, true);
  } finally {
    busy = false;
    document.body.classList.remove("busy");
    await load();
  }
}

// A redraw between press and release would swallow the click, so redraws wait for the release.
let pressed = false;
let redraw = false;
addEventListener("pointerdown", () => { pressed = true; }, true);
for (const type of ["pointerup", "pointercancel"]) {
  addEventListener(type, () => setTimeout(() => {
    pressed = false;
    if (redraw) { redraw = false; draw(); }
  }, 60), true);
}

// ---------- reading the state ----------
let loading = null;
let again = false;
function load() {
  if (loading) { again = true; return loading; }
  loading = (async () => {
    do {
      again = false;
      try {
        snapshot = await invoke("snapshot");
        // A fixed order: speakers must not swap places under the pointer.
        speakers = snapshot.speakers.sort((a, b) => a.name.localeCompare(b.name) || a.id - b.id);
        draw();
      } catch (e) {
        console.error(e);
      }
    } while (again);
    loading = null;
  })();
  return loading;
}

let updateTimer = null;
listen("speakers-updated", () => {
  updateTimer ??= setTimeout(() => { updateTimer = null; load(); }, 400);
});
listen("app-notice", (ev) => { if (ev.payload && !busy) say(ev.payload.text, ev.payload.error); });

const isOn = (s) => s.auracast || s.role === "Sender" || s.role === "Receiver";
const playsPc = (s) => s.audio && (snapshot.output || "").toLowerCase().endsWith(`(${s.name.toLowerCase()})`);
const canControl = (s) => s.open || s.reachable;

function group() {
  const list = speakers.filter((s) => s.online && s.can_auracast);
  const from = list.find((s) => s.role === "Sender") || null;
  const to = list.filter((s) => s.role === "Receiver");
  return { list, from, to, linked: Boolean(from && to.length) };
}

function kindOf(s) {
  if (!s.online) return "off";
  if (s.role === "Receiver") return "echoes";
  if (s.role === "Sender" || playsPc(s)) return "speaks";
  return "on";
}

// The speaker that would transmit: the chosen main one, then the one playing the PC's sound.
function transmitter() {
  const list = group().list.filter((s) => s.audio);
  return list.find((s) => s.name === settings.main_speaker) || list.find(playsPc) || list[0] || null;
}

function battery(s) {
  if (!s.battery) return { pct: 0, text: "Battery not reported" };
  const { percent: pct, rough, charging } = s.battery;
  return { pct, charging, text: rough ? `Battery about ${pct}%` : `Battery ${pct}%` };
}

// ---------- the stage ----------
function draw() {
  if (pressed) { redraw = true; return; }
  drawHeadline();
  drawVoices();
  drawFoot();
  drawPanel();
  if ($("log").open) drawLog();
}

function drawHeadline() {
  const g = group();
  const on = speakers.filter((s) => s.online);
  const names = (list) => list.map(short).join(", ");
  const list = on.map(short).join(", ");
  const twins = on.some((s, i) => on.findIndex((o) => o.name === s.name) < i);
  let head, hint;
  if (snapshot.bluetooth === false && !on.length) [head, hint] = ["Bluetooth is off", "Turn it on in Windows, or plug in a Bluetooth adapter."];
  else if (!speakers.length) [head, hint] = ["Listening for speakers", "Turn on a speaker near this PC."];
  else if (!on.length) [head, hint] = ["Every speaker is off", "Turn one on and it appears here."];
  else if (g.linked) {
    const deaf = hearing && g.to.find((s) => s.hears === false);
    if (deaf) [head, hint] = [`${short(deaf)} cannot hear ${short(g.from)} yet`, "Aura Voice brings it back by itself in a few seconds."];
    else if (hearing) [head, hint] = [`${short(g.from)} speaks, ${names(g.to)} ${g.to.length > 1 ? "echo" : "echoes"}`, "Drag another speaker onto its neighbour to let it speak instead."];
    else [head, hint] = [`${short(g.from)} is linked with ${names(g.to)}`, "Play something on this PC and both sound together."];
  } else if (g.list.length > 1) {
    const [a, b] = g.list;
    head = g.list.length > 2 ? `${g.list.length} speakers are apart` : `${short(a)} and ${short(b)} are apart`;
    hint = transmitter() ? "Drag one onto the other. The one you drag speaks, the other echoes." : "Connect the audio of at least one speaker to this PC first.";
  } else if (on.length > 1) {
    head = `${list} are on`;
    hint = on.filter((s) => s.can_partyboost).length > 1 ? "Open each speaker and turn on PartyBoost to play together."
      : "These speakers cannot be linked with each other.";
  } else {
    head = `${short(on[0])} is alone`;
    hint = on[0].can_auracast ? "Turn on a second Auracast speaker to link them." : on[0].can_partyboost ? "Turn on a second PartyBoost speaker to play together."
      : "This model cannot be linked with another speaker.";
  }
  if (twins) hint = "Two speakers have the same name. Rename one in Windows, so that each gets its own volume.";
  if ($("headline").dataset.t !== head) $("headline").textContent = $("headline").dataset.t = head;
  if ($("hint").dataset.t !== hint) $("hint").textContent = $("hint").dataset.t = hint;
}

function stateText(s) {
  if (!s.online) return "Off";
  if (s.silent || (s.role === "Receiver" && s.hears === false)) return "Waiting for sound";
  if (s.role === "Sender") return "Transmitting";
  if (s.role === "Receiver") return "Receiving";
  if (s.auracast) return "Auracast on";
  if (playsPc(s)) return "Playing the PC's sound";
  return s.audio ? "Connected to this PC" : "On, but not connected to this PC";
}

const volumes = {}; // by speaker name

function aboutHtml(s) {
  const b = battery(s);
  let more = "";
  if (s.role === "Receiver" && s.online) {
    more = s.audio
      ? `<small>Volume follows the transmitting speaker and this speaker's own buttons.</small>`
      : `<small>Press the Auracast button on this speaker to bring it back to this PC.</small>`;
  } else if (s.audio) {
    more = `<div class="vol"><button data-mute title="Mute" aria-label="Mute"><svg viewBox="0 0 24 24"><path d="M4 9v6h4l5 4V5L8 9z" /><path class="waves" d="M16.5 9a4 4 0 0 1 0 6M19 6.5a8 8 0 0 1 0 11" /></svg></button>
      <input type="range" min="0" max="100" aria-label="Volume" /><output></output></div>`;
  } else if (s.online && s.paired) more = `<div class="buttons"><button data-connect>Connect audio</button></div>`;
  return `<div class="state">${stateText(s)}</div><div class="bat">${b.text}${b.charging ? " • Charging" : ""}</div>${more}`;
}

const voices = new Map();

function drawVoices() {
  const seen = new Set();
  const linked = group().linked;
  const panel = $("panel").hidden ? 0 : $("panel").offsetWidth;
  const free = innerWidth - panel;
  document.documentElement.style.setProperty("--free", `${free}px`);
  const n = speakers.length;
  // Linked speakers move together, so their rings cross.
  const gap = Math.max(236, Math.min(free / Math.max(n, 1), linked ? 330 : 460));
  const left = Math.max(125, free / 2 - (gap * (n - 1)) / 2);
  $("voices").style.width = `${left + gap * (n - 1) + 125}px`;
  const y = Math.max(292, innerHeight * 0.5);

  speakers.forEach((s, i) => {
    const key = keyOf(s);
    seen.add(key);
    let v = voices.get(key);
    if (!v) {
      const el = document.createElement("article");
      el.innerHTML = `<button class="disc"><svg viewBox="0 0 194 194"><circle cx="97" cy="97" r="93" /><circle cx="97" cy="97" r="93" stroke-dasharray="584.3" /></svg><span></span></button><div class="about"></div>`;
      $("voices").append(el);
      v = { el, html: "" };
      voices.set(key, v);
      wireDisc(el.firstChild, key);
    }
    v.speaker = s;
    const kind = kindOf(s);
    v.el.className = `voice ${kind}`;
    const [disc, about] = v.el.children;
    disc.title = "Open its equalizer and controls";
    const name = s.name.replace(/^JBL\s+/i, "");
    if (disc.lastChild.textContent !== name) {
      disc.lastChild.textContent = name;
      disc.classList.toggle("long", name.length > 7);
    }
    disc.querySelectorAll("circle")[1].style.strokeDashoffset = 584.3 * (1 - battery(s).pct / 100);
    const html = aboutHtml(s);
    if (html !== v.html) {
      v.html = html;
      about.innerHTML = html;
      wireAbout(about, key);
    }
    Field.place(key, v.el, kind, left + i * gap, y);
  });
  for (const [key, v] of voices) {
    if (seen.has(key)) continue;
    v.el.remove();
    voices.delete(key);
    Field.drop(key);
  }
}

// Drag a speaker onto another one: it transmits and the other joins. A plain click opens its panel.
function wireDisc(disc, key) {
  let start = null;
  let target = null;
  let moved = false;
  disc.addEventListener("pointerdown", (ev) => {
    const n = Field.get(key);
    moved = false;
    start = { x: ev.clientX, y: ev.clientY, nx: n.x, ny: n.y };
    disc.setPointerCapture(ev.pointerId);
  });
  disc.addEventListener("pointermove", (ev) => {
    if (!start) return;
    const dx = ev.clientX - start.x, dy = ev.clientY - start.y;
    if (!moved && Math.hypot(dx, dy) < 8) return;
    moved = true;
    const n = Field.get(key);
    Object.assign(n, { held: true, tx: start.nx + dx, ty: start.ny + dy });
    Field.wake();
    target = null;
    for (const [k, v] of voices) {
      const o = Field.get(k);
      const near = k !== key && v.speaker.online && v.speaker.can_auracast && Math.hypot(o.x - n.tx, o.y - n.ty) < 185;
      v.el.classList.toggle("near", near);
      if (near) target = v.speaker;
    }
  });
  const end = () => {
    if (!start) return;
    const n = Field.get(key);
    if (n) Object.assign(n, { held: false, tx: start.nx, ty: start.ny });
    start = null;
    Field.wake();
    voices.forEach((v) => v.el.classList.remove("near"));
    if (target) link(voices.get(key).speaker);
    target = null;
  };
  disc.addEventListener("pointerup", end);
  disc.addEventListener("pointercancel", () => { target = null; end(); });
  disc.addEventListener("click", () => { if (!moved) openPanel(voices.get(key).speaker); moved = false; });
}

function wireAbout(root, key) {
  const { name } = voices.get(key).speaker;
  root.querySelector("[data-connect]")?.addEventListener("click", () => setAudio(voices.get(key).speaker, true));
  const slider = root.querySelector("input");
  if (!slider) return;
  let timer;
  slider.addEventListener("input", () => {
    volumes[name] = { ...volumes[name], level: slider.value / 100, muted: false };
    showVolume(name);
    clearTimeout(timer);
    timer = setTimeout(() => volumeCommand("set_volume", { name, level: slider.value / 100 }), 120);
  });
  root.querySelector("[data-mute]").addEventListener("click", () =>
    volumeCommand("set_mute", { name, muted: !volumes[name]?.muted }));
  showVolume(name);
}

function showVolume(name) {
  for (const v of voices.values()) {
    const slider = v.el.querySelector(".vol input");
    if (v.speaker.name !== name || !slider) continue;
    const vol = volumes[name];
    slider.disabled = !vol;
    const pct = vol ? Math.round(vol.level * 100) : 0;
    slider.value = pct;
    slider.style.setProperty("--v", `${vol?.muted ? 0 : pct}%`);
    v.el.querySelector(".vol output").textContent = vol ? (vol.muted ? "Muted" : `${pct}%`) : "--";
    v.el.querySelector(".vol .waves").style.opacity = vol?.muted ? 0.15 : 1;
    const label = vol?.muted ? "Unmute" : "Mute";
    const mute = v.el.querySelector("[data-mute]");
    if (mute.dataset.t !== label) { mute.dataset.t = mute.title = label; mute.setAttribute("aria-label", label); }
  }
}

// Counts the changes made here: a reading that began before one is out of date.
let volumeChanges = 0;

async function volumeCommand(command, args) {
  volumeChanges++;
  try {
    const vol = await invoke(command, args);
    volumeChanges++;
    volumes[args.name] = vol;
    if (!pressed) showVolume(args.name);
  } catch (e) {
    say(`Error setting volume: ${e}`, true);
  }
}

// Follows the volume keys, Windows' own slider and the buttons on the speaker.
async function readVolumes() {
  if (document.hidden || pressed) return;
  for (const s of speakers.filter((x) => x.audio && x.role !== "Receiver")) {
    const before = volumeChanges;
    const vol = await invoke("get_volume", { name: s.name }).catch(() => null);
    if (pressed || before !== volumeChanges) return;
    volumes[s.name] = vol;
    showVolume(s.name);
  }
}
setInterval(readVolumes, 3000);

async function setAudio({ id, name }, connect) {
  try {
    await invoke("connect_audio", { id, connect });
    say(connect ? `Asked Windows to connect ${name}...` : `${name} disconnected from this PC`);
    setTimeout(load, 3000);
  } catch (e) {
    say(String(e), true);
  }
}

function link(s) {
  return run(`Linking speakers, ${s.name} transmits...`, () => invoke("link", { id: s.id }));
}

function unlink() {
  return run("Turning Auracast off on all speakers...", () => invoke("unlink"));
}

function setMode(s, mode) {
  const what = mode === "off" ? "group mode off" : mode === "auracast" ? "Auracast on" : "PartyBoost on";
  return run(`Turning ${what} on ${s.name}...`, async () => {
    const res = await invoke("set_mode", { id: s.id, mode });
    if (!res.confirmed) throw `${s.name} did not confirm. Check the speaker and try again.`;
    if (mode !== "off" && res.role === "Receiver") return `${s.name} is looking for a transmitting speaker`;
    return `${s.name}: ${what}`;
  });
}

// ---------- bottom row ----------
function drawFoot() {
  const g = group();
  const btn = $("linkBtn");
  btn.hidden = !g.linked && (g.list.length < 2 || !transmitter());
  const label = g.linked ? "Unlink speakers" : "Link speakers";
  if (btn.dataset.t !== label) btn.textContent = btn.dataset.t = label;
  $("media").hidden = !speakers.some((s) => s.audio);
  $("restoreBtn").hidden = !snapshot.hidden;
  const html = snapshot.others.map((p) =>
    `<li class="${p.percent <= settings.battery_alert_threshold ? "low" : ""}"><b>${esc(p.name)}</b> <span>${p.percent}%</span></li>`).join("");
  if ($("others").dataset.t !== html) $("others").innerHTML = $("others").dataset.t = html;
}

$("linkBtn").addEventListener("click", () => {
  if (group().linked) unlink();
  else if (transmitter()) link(transmitter());
});
document.querySelectorAll("[data-media]").forEach((b) => b.addEventListener("click", () =>
  invoke("media_key", { action: b.dataset.media }).catch((e) => say(String(e), true))));
$("refreshBtn").addEventListener("click", async () => { await load(); say("Speaker list refreshed"); });
$("restoreBtn").addEventListener("click", async () => {
  await invoke("show_hidden");
  await load();
});

// ---------- scenes ----------
function showScenes(scenes) {
  $("scenes").replaceChildren(...scenes.map((s) => {
    const b = button(s.name, () => playScene(s));
    b.className = "own";
    return b;
  }));
  $("sceneList").replaceChildren(...scenes.map((s) => {
    const li = document.createElement("li");
    li.innerHTML = `<div><b class="own">${esc(s.name)}</b><small>${describe(s)}</small></div>`;
    li.append(button("Delete", () => invoke("delete_scene", { name: s.name }).then(showScenes, (e) => { $("sceneBox").close(); say(String(e), true); })));
    li.lastChild.type = "button";
    return li;
  }));
}

const describe = (scene) => scene.voices.map((v) => {
  const parts = [`<span>${esc(v.name)}</span>`];
  if (scene.sender === v.id) parts.push("<span>transmits</span>");
  if (v.volume !== null) parts.push(v.muted ? "<span>muted</span>" : `<span>${Math.round(v.volume * 100)}%</span>`);
  if (v.eq) parts.push(`<span>${v.eq.name === "Custom" ? "own equalizer" : esc(v.eq.name)}</span>`);
  return `<span class="voiceline">${parts.join(", ")}</span>`;
}).join("");

function playScene(s) {
  return run("Setting the mode...", async () => {
    const left = await invoke("play_scene", { name: s.name });
    readVolumes();
    if (!left.length) return "The mode is set";
    // Only a preset waiting for a button press is no error.
    if (left.every((t) => t.startsWith("WAITING:"))) throw left.map((t, i) => (i ? t.slice(8) : t)).join(" • ");
    throw left.map((t) => t.replace(/^WAITING:/, "")).join(" • ");
  });
}

$("sceneAdd").addEventListener("click", () => { $("sceneName").value = ""; $("sceneBox").showModal(); });
$("sceneClose").addEventListener("click", () => $("sceneBox").close());
$("sceneForm").addEventListener("submit", async (ev) => {
  ev.preventDefault();
  $("sceneBox").close();
  try {
    showScenes(await invoke("save_scene", { name: $("sceneName").value }));
    say("Mode saved");
  } catch (e) {
    say(String(e), true);
  }
});

// ---------- the panel of one speaker ----------
const EQ = {
  Presets5: { max: 6, step: 1, labels: ["125 Hz", "250 Hz", "1 kHz", "2 kHz", "4 kHz"] },
  Steps7: { max: 6, step: 0.5, labels: ["125", "250", "500", "1k", "2k", "4k", "8k"] },
};
const PRESETS = ["JBL SIGNATURE", "CHILL", "ENERGETIC", "VOCAL"];

const opened = () => speakers.find((s) => s.id === open);

function bandsOf(s) {
  const labels = EQ[s.eq_kind]?.labels || [];
  return s.eq?.bands.length === labels.length ? [...s.eq.bands] : labels.map(() => 0);
}

function openPanel(s) {
  open = s.id;
  $("panel").hidden = false;
  $("panel").scrollTop = 0;
  shown = "";
  draw();
  return readSpeaker("Connecting to the speaker...", (free) =>
    free ? `Connected to ${s.name}` : `${s.name} is not accepting control right now: showing what it last reported`, "Error opening speaker");
}

function readSpeaker(progress, done, failed) {
  return run(progress, async () => done(await invoke("open_speaker", { id: open })), failed);
}

function closePanel() {
  open = null;
  $("panel").hidden = true;
  draw();
}

function text(id, value) {
  if ($(id).dataset.t !== value) $(id).textContent = $(id).dataset.t = value;
}

let shown = ""; // what the panel shows, as text
let bandsShown = "";
function drawPanel() {
  const s = opened();
  if (open === null) return;
  if (!s) return closePanel();
  const now = JSON.stringify([s, group().linked]);
  if (now === shown) return;
  shown = now;
  // Bands the user is still shaping stay, unless the speaker got another equalizer.
  const bands = JSON.stringify([s.id, bandsOf(s)]);
  if (bands !== bandsShown) draft = bandsOf(s);
  bandsShown = bands;

  $("panel").className = `panel ${kindOf(s)}`;
  text("pName", s.name);
  text("pSub", [s.model, s.color].filter(Boolean).join(" • "));
  text("pBattery", s.battery && !s.battery.rough ? `${s.battery.percent}%${s.battery.charging ? " • Charging" : ""}` : "--");
  text("pRole", stateText(s));
  text("pFirmware", s.firmware || "--");
  $("toneRow").hidden = s.newer;
  $("tone").checked = Boolean(s.tone);
  $("tone").disabled = !s.open;
  $("renameRow").hidden = !s.newer;
  if (document.activeElement !== $("renameInput")) $("renameInput").value = s.name;
  text("pRead", s.open ? "Read again" : "Connect");
  $("pLocate").hidden = !s.audio;
  $("pDisconnect").hidden = !s.open;

  text("linkNote", isOn(s) && !canControl(s)
    ? "This speaker is in a group and not accepting control. Press its Auracast button once to take it back."
    : "Play the same music on several speakers");
  const g = group();
  const actions = [];
  if (s.can_partyboost) {
    const on = isOn(s) && !s.auracast;
    actions.push([on ? "Turn off PartyBoost" : "Turn on PartyBoost", () => setMode(s, on ? "off" : "partyboost")]);
  }
  if (s.can_auracast) {
    const on = s.auracast || (isOn(s) && !s.can_partyboost);
    if (g.list.length > 1 && s.audio && !(g.linked && s.role === "Sender")) actions.push(["Transmit from here", () => link(s)]);
    actions.push([on ? "Turn off Auracast" : "Turn on Auracast", () => setMode(s, on ? "off" : "auracast")]);
  }
  if (s.audio) actions.push(["Disconnect audio", () => setAudio(s, false)]);
  $("linkButtons").replaceChildren(...actions.map(([label, action]) => button(label, action)));
  drawEq(s);
}

function button(label, action) {
  const b = document.createElement("button");
  b.textContent = label;
  b.addEventListener("click", action);
  return b;
}

// The equalizer is a string stretched over the bands: pull it where you want more or less.
function drawEq(s = opened()) {
  const eq = EQ[s?.eq_kind];
  $("eq").hidden = !eq;
  if (!eq) return;
  const locked = !canControl(s);
  // A linked Go 4 takes a preset later: the choice is kept until its Auracast button is pressed.
  const later = s.eq_kind === "Presets5" && isOn(s);
  const plain = (name) => name.toUpperCase().replace(/^JBL /, "");
  $("eqPresets").replaceChildren(...PRESETS.map((p) => {
    const b = button(p, () => run(`Applying ${p}...`, async () => {
      await invoke("set_preset", { id: s.id, preset: p });
      return `Preset ${p} applied to the speaker!`;
    }, "Error applying preset"));
    b.classList.toggle("on", Boolean(s.eq) && plain(s.eq.name) === plain(p));
    b.disabled = locked && !later;
    return b;
  }));
  const own = s.eq?.name === "Custom";
  text("eqNote", later ? "Linked: pick a preset, then press the speaker's Auracast button once"
    : locked ? "Locked: press the speaker's Auracast button once"
      : !s.eq ? "Not read from the speaker yet"
        : own ? "Pull the string, then apply it."
          : s.eq.bands.length ? `The speaker plays ${s.eq.name}.` : `The speaker plays ${s.eq.name}. It does not report the shape of a preset.`);
  $("eqApply").disabled = locked || later;
  $("eqFlat").disabled = locked || later;
  $("eqString").classList.toggle("locked", locked || later);
  drawString(eq, locked || later);
}

const signed = (v) => (v > 0 ? `+${v}` : String(v));

function drawString(eq, locked) {
  const mid = 92, high = 62;
  const x = (i) => 26 + (328 * i) / (eq.labels.length - 1);
  const y = (v) => mid - (v / eq.max) * high;
  const curve = (vals) => {
    const p = [[0, mid], ...vals.map((v, i) => [x(i), y(v)]), [380, mid]];
    let path = `M0 ${mid}`;
    for (let i = 1; i < p.length; i++) {
      const c = (p[i][0] - p[i - 1][0]) / 2;
      path += `C${p[i - 1][0] + c} ${p[i - 1][1]} ${p[i][0] - c} ${p[i][1]} ${p[i][0]} ${p[i][1]}`;
    }
    return path;
  };
  const svg = $("eqString");
  svg.innerHTML = `<path class="rest" d="M0 ${mid}H380" />` +
    eq.labels.map((_, i) => `<path class="post" d="M${x(i)} ${mid - high}V${mid + high}" />`).join("") +
    `<path class="ghost" d="${curve(bandsOf(opened()))}" /><path class="string" d="${curve(draft)}" />` +
    eq.labels.map((l, i) => `<text x="${x(i)}" y="14">${signed(draft[i])}</text><text class="hz" x="${x(i)}" y="182">${l}</text>
      <circle class="grip" cx="${x(i)}" cy="${y(draft[i])}" r="10" data-i="${i}" tabindex="${locked ? -1 : 0}" role="slider"
        aria-label="${l}" aria-valuemin="${-eq.max}" aria-valuemax="${eq.max}" aria-valuenow="${draft[i]}" />`).join("");
  // A locked string must not answer to the speaker that was open before.
  if (locked) return void (svg.onpointerdown = svg.onpointermove = svg.onkeydown = null);

  const set = (i, v, focus) => {
    draft[i] = Math.max(-eq.max, Math.min(eq.max, Math.round(v / eq.step) * eq.step)) || 0;
    drawString(eq, locked);
    if (focus) svg.querySelector(`[data-i="${i}"]`).focus();
  };
  svg.onpointerdown = (ev) => {
    const box = svg.getBoundingClientRect();
    const px = ((ev.clientX - box.left) / box.width) * 380;
    const i = eq.labels.reduce((best, _, k) => (Math.abs(x(k) - px) < Math.abs(x(best) - px) ? k : best), 0);
    const pull = (e) => set(i, ((mid - ((e.clientY - box.top) / box.height) * 190) / high) * eq.max);
    svg.setPointerCapture(ev.pointerId);
    svg.onpointermove = pull;
    svg.onpointerup = svg.onpointercancel = () => { svg.onpointermove = null; };
    pull(ev);
  };
  svg.onkeydown = (ev) => {
    const i = Number(ev.target.dataset?.i);
    const d = { ArrowUp: eq.step, ArrowDown: -eq.step }[ev.key];
    if (d === undefined || Number.isNaN(i)) return;
    ev.preventDefault();
    set(i, draft[i] + d, true);
  };
}

$("eqFlat").addEventListener("click", () => { draft = draft.map(() => 0); drawEq(); });
$("eqApply").addEventListener("click", () => run("Applying equalizer...", async () => {
  await invoke("set_bands", { id: open, bands: draft });
  return "Equalizer applied to the speaker!";
}, "Error applying EQ"));

$("tone").addEventListener("change", () => run("Changing the feedback sounds...", async () => {
  const on = $("tone").checked;
  shown = ""; // the switch shows the speaker's own answer again afterwards
  await invoke("set_tone", { id: open, on });
  return `Feedback sounds ${on ? "on" : "off"}`;
}));
$("renameBtn").addEventListener("click", () => run("Renaming the speaker...", async () => {
  const name = $("renameInput").value.trim();
  await invoke("rename", { id: open, name });
  return `Renamed to ${name}. Windows may keep the old name until you pair it again.`;
}, "Rename failed"));
$("pLocate").addEventListener("click", () => run("Playing a sound...", async () => {
  const s = opened();
  const by = await invoke("locate", { id: s.id });
  return by === s.name && s.role !== "Sender" ? `${s.name} played the sound` : `The sound went to ${by}. Linked speakers play it together.`;
}));
$("pRead").addEventListener("click", () => readSpeaker("Reading from the speaker...", (free) =>
  free ? "Up to date with the speaker" : "The speaker is not accepting control right now", "Error syncing"));
$("pDisconnect").addEventListener("click", () => run("Disconnecting control...", async () => {
  await invoke("release_speaker", { id: open });
  closePanel();
  return "Control disconnected (the music keeps playing)";
}));
$("pRemove").addEventListener("click", () => run("Removing the speaker...", async () => {
  const s = opened();
  await invoke("hide_speaker", { id: s.id });
  closePanel();
  return `${s.name} removed from the list`;
}, "Error removing"));
$("pClose").addEventListener("click", closePanel);
addEventListener("keydown", (ev) => { if (ev.key === "Escape" && open && !document.querySelector("dialog[open]")) closePanel(); });
addEventListener("resize", draw);

// ---------- log and settings ----------
function drawLog() {
  $("logBody").textContent = snapshot.log.slice().reverse()
    .map((l) => `${new Date(l.at).toLocaleTimeString("en-GB")}  ${l.kind.padEnd(4)}  ${l.who}  ${l.text}`).join("\n");
}
$("supportBtn").addEventListener("click", () => $("support").showModal());
$("logBtn").addEventListener("click", () => { drawLog(); $("log").showModal(); });

const SWITCHES = {
  cfgMinimizeTray: "minimize_to_tray", cfgStartWindows: "start_with_windows", cfgBatteryAlert: "battery_alert_enabled",
  cfgMonitorOthers: "monitor_other_bt_peripherals", cfgAutoAuracast: "auto_auracast", cfgAutoReconnect: "auto_reconnect",
};
$("settingsBtn").addEventListener("click", async () => {
  settings = await invoke("settings").catch(() => settings);
  for (const [id, key] of Object.entries(SWITCHES)) $(id).checked = settings[key];
  const names = [...new Set([...speakers.map((s) => s.name), settings.main_speaker].filter(Boolean))];
  $("cfgMainSpeaker").innerHTML = `<option value="">Automatic (Windows default output)</option>` +
    names.map((n) => `<option value="${esc(n)}">${esc(n)}</option>`).join("");
  $("cfgMainSpeaker").value = settings.main_speaker;
  $("cfgRings").checked = Field.travels;
  $("cfgLanguage").value = settings.language;
  $("cfgThreshold").value = String(settings.battery_alert_threshold);
  $("settings").showModal();
});
$("cfgSave").addEventListener("click", async () => {
  const next = {
    main_speaker: $("cfgMainSpeaker").value, language: $("cfgLanguage").value,
    battery_alert_threshold: Number($("cfgThreshold").value) || settings.battery_alert_threshold,
  };
  for (const [id, key] of Object.entries(SWITCHES)) next[key] = $(id).checked;
  try {
    settings = await invoke("change_settings", { settings: next });
    if (Field.travels !== $("cfgRings").checked) Field.travels = $("cfgRings").checked;
    $("settings").close();
    if (setLanguage(settings.language)) return;
    say("Settings saved!");
    load();
  } catch (e) {
    $("settings").close();
    say(`Error saving settings: ${e}`, true);
  }
});
$("cfgTest").addEventListener("click", () => invoke("test_alert").catch((e) => {
  $("settings").close();
  say(`Error sending notification: ${e}`, true);
}));
$("cfgTray").addEventListener("click", () => { $("settings").close(); invoke("to_tray"); });

// ---------- the PC's sound, for the rings ----------
async function listenToPc() {
  for (;;) {
    const s = document.hidden ? null : speakers.find((x) => kindOf(x) === "speaks" && x.audio);
    if (!s) {
      await new Promise((r) => setTimeout(r, 1000));
      continue;
    }
    const levels = new Channel();
    let heard = 0;
    levels.onmessage = (v) => {
      if (v > 0.01) heard = performance.now();
      const now = performance.now() - heard < 2500 && heard > 0;
      if (now !== hearing) { hearing = now; if (!pressed) drawHeadline(); }
      Field.hear(v);
    };
    if (hearing) heard = performance.now();
    await invoke("watch_sound", { name: s.name, levels }).catch(() => new Promise((r) => setTimeout(r, 3000)));
  }
}

invoke("version").then((v) => { $("version").textContent = `Version ${v}`; });
invoke("settings").then((cfg) => { settings = cfg; draw(); }).catch(() => {});
invoke("scenes").then(showScenes).catch(() => {});
load().then(() => { readVolumes(); listenToPc(); });

// Opens by itself once, the first time the app is used. After that only its button opens it.
setTimeout(() => {
  if (localStorage.getItem("supportShown") || document.querySelector("dialog[open]")) return;
  localStorage.setItem("supportShown", "1");
  $("support").showModal();
}, 1500);
