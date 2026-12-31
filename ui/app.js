// The settings window. Pages come from pages/<id>.toml; a page may add its own script from pages/.
//
// A page's script gives a default function (root, app, page). As it is, what it draws comes after the page's
// own settings. With `export const whole = true` it draws the whole page itself, from app.row, app.dial,
// app.section and app.grid; in the classic look it is still asked only for its own part.
const token = location.hash.slice(1) || sessionStorage.getItem("t") || "";
sessionStorage.setItem("t", token);

const SVG = "http://www.w3.org/2000/svg";
/** Ship makers for the window's colours; their looks are in app.css under the same names. */
const THEMES = ["Plain", "Drake", "Anvil", "Origin", "Aegis", "RSI"];
/** Pages from this order on stand apart, at the end of the row of tabs. */
const LAST = 90;

function fill(e, attrs, kids, plain) {
  for (const [k, v] of Object.entries(attrs)) {
    if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (!plain && k in e && k !== "list" && k !== "role") e[k] = v;
    else if (v !== undefined && v !== null && v !== false) e.setAttribute(k, v);
  }
  e.append(...kids.flat().filter((k) => k !== null && k !== undefined && k !== false));
  return e;
}
export const el = (tag, attrs = {}, ...kids) => fill(document.createElement(tag), attrs, kids);
export const svg = (tag, attrs = {}, ...kids) => fill(document.createElementNS(SVG, tag), attrs, kids, true);

export const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
/** With a capital, but for the one name that has it elsewhere. */
const cap = (words) => (words.startsWith("mobiGlas") ? words : words.charAt(0).toUpperCase() + words.slice(1));
/** An option's name as a person would write it: "bottom-left" is "Bottom left". */
const said = (option) => cap(option.replaceAll("-", " "));

let toastTimer;
function toast(words, kind = "note") {
  const t = document.getElementById("toast");
  t.textContent = words;
  t.className = kind;
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (t.hidden = true), 6000);
}

async function call(path, body, raw) {
  const r = await fetch("/api/" + path, {
    method: body === undefined ? "GET" : "POST",
    headers: { "X-Token": token },
    body: body === undefined ? undefined : raw ? body : JSON.stringify(body),
  }).catch(() => null);
  if (!r) { toast("SC Edge is not running.", "bad"); throw new Error("gone"); }
  if (!r.ok) { const words = await r.text(); toast(words, "bad"); throw new Error(words); }
  return r.headers.get("content-type") === "application/json" ? r.json() : null;
}

let state = { pages: [], values: {}, saved: {}, status: {} };
let current = location.search.slice(1) || "";
/** What brings the page on screen up to date without drawing it again; emptied with each page. */
let watching = [];

export const app = {
  el, svg, call, toast, cap, said, still,
  img: (path) => `/api/${path}${path.includes("?") ? "&" : "?"}t=${token}`,
  state: () => state,
  classic: false,
  value: (id) => state.values[id]?.value,
  /** Saves a setting; one put back to its default by hand is no change of yours. */
  async set(id, value) {
    const [page, key] = id.split(".");
    if (value === state.values[id]?.default) value = null;
    await call("set", { page, key, value }).finally(() => load());
  },
  reset(id) { return app.set(id, null); },
  async setRow(page, table, row, key, value) { await call("set", { page, table, row, key, value }).finally(() => load()); },
  command: (page, name, row) => call("command", { page, name, row }),
  status: (page) => state.status[page],
  on: (_, fn) => watching.push(fn),
  open(id) { current = id; return draw(true); },
  row, dial, section, grid, field, choices, keepFocus,
};

/** Runs what replaces part of the page, and puts the cursor back where it was. */
async function keepFocus(change) {
  const was = document.activeElement?.dataset?.f;
  await change();
  if (was && document.activeElement === document.body) document.querySelector(`[data-f="${CSS.escape(was)}"]`)?.focus({ preventScroll: true });
}

/** A slider with its fill and a notch at the default. Gives the box and `show(value)`. */
function slider(c, value, send, was) {
  const min = c.min ?? 0, max = c.max ?? 100, step = c.step ?? 1;
  const part = (v) => (v - min) / (max - min);
  const at = (v) => `${part(v) * 100}%`;
  const digits = (String(step).split(".")[1] ?? "").length;
  const words = (v) => `${Number(v).toFixed(digits)}${c.unit ? ("%°".includes(c.unit) ? c.unit : ` ${c.unit}`) : ""}`;
  const out = el("output");
  const input = el("input", { type: "range", min, max, step, "aria-label": c.label });
  const show = (v) => { input.value = v; look(); };
  // Filled from the left, or from zero where there is less than zero.
  const zero = part(Math.max(0, min));
  const look = () => {
    const from = Math.min(zero, part(input.value)), long = Math.abs(part(input.value) - zero);
    input.style.setProperty("--long", `${long * 100}%`);
    input.style.setProperty("--from", `${long < 1 ? (from / (1 - long)) * 100 : 0}%`);
    out.textContent = words(input.value);
    input.setAttribute("aria-valuetext", out.textContent);
  };
  if (was !== undefined && was !== null) input.style.setProperty("--was", at(was));
  // Sent once the hand rests, and nothing older is shown until that has arrived.
  let busy = false, timer;
  input.addEventListener("input", () => { busy = true; look(); });
  input.addEventListener("change", () => {
    busy = true;
    clearTimeout(timer);
    timer = setTimeout(async () => { const sent = input.value; try { await send(Number(sent)); } finally { if (input.value === sent) busy = false; } }, 150);
  });
  show(value);
  const nudge = (d) => { input.value = Number(input.value) + d; for (const e of ["input", "change"]) input.dispatchEvent(new Event(e)); };
  return { box: el("div", { className: "field" }, input, out), input, words, nudge, show: (v) => busy || show(v) };
}

/** One of a few: buttons side by side, moved between with the arrow keys. */
let groups = 0;
function choices(label, options, value, send, picture) {
  const name = `c${++groups}`;
  const inputs = options.map((o) => el("input", { type: "radio", name, value: o, checked: o === value, onchange: () => send(o) }));
  const box = el("div", { className: picture ? "picks" : "choices", role: "radiogroup", "aria-label": label },
    options.map((o, i) => el("label", { className: picture ? "pick" : "" }, inputs[i], picture ? picture(o) : el("span", {}, said(o)))));
  return { box, show: (v) => inputs.forEach((i) => (i.checked = i.value === v)) };
}

/** The part of a row that is changed, by the control's type: its box and `show(value)`. */
function field(c, value, send, was) {
  if (c.type === "slider") return slider(c, value, send, was);
  if (c.type === "toggle") {
    const word = el("span");
    const input = el("input", { type: "checkbox", className: "switch", "aria-label": c.label, onchange: () => { word.textContent = input.checked ? "On" : "Off"; send(input.checked); } });
    const show = (v) => { input.checked = v === true; word.textContent = v === true ? "On" : "Off"; };
    show(value);
    return { box: el("div", { className: "field" }, el("label", { className: "onoff" }, input, word)), show };
  }
  if (c.type === "choice" && !app.classic && c.options.length <= 6 && c.options.join("").length < 40) {
    const g = choices(c.label, c.options, value, send);
    return { box: el("div", { className: "field" }, g.box), show: g.show };
  }
  if (c.type === "choice") {
    const input = el("select", { "aria-label": c.label, onchange: () => send(input.value) }, c.options.map((o) => el("option", { value: o, selected: o === value }, said(o))));
    return { box: el("div", { className: "field" }, input), show: (v) => (input.value = v) };
  }
  if (c.type === "colour") {
    const input = el("input", { type: "color", "aria-label": c.label, value: value || "#56d6ff", onchange: () => send(input.value) });
    return { box: el("div", { className: "field" }, input), show: (v) => (input.value = v || "#56d6ff") };
  }
  if (c.type === "text" || c.type === "key") {
    const input = el("input", { type: "text", "aria-label": c.label, value: value ?? "", onchange: () => send(input.value) });
    return { box: el("div", { className: "field" }, input), show: (v) => document.activeElement === input || (input.value = v ?? "") };
  }
  return { box: el("div", { className: "field" }), show: () => {} };
}

const sent = (page, c) => {
  if (c.key === "eye-check") toast(state.status.vr?.steamvr?.startsWith("showing") ? "Put the headset on and look at each dot until it has gone." : "SteamVR does not show the HUD yet. Start it with the headset first.", state.status.vr?.steamvr?.startsWith("showing") ? undefined : "bad");
  else if (c.key !== "visor-edit") toast(`${c.label}: sent to the app.`);
  else if (state.status.vr?.seen) toast("Put the headset on: the sticks move the visor now, and Cross keeps it.");
  else toast("Nothing shows the HUD yet. Start SteamVR first, or open its tab in OpenKneeboard.", "bad");
};
const playing = (test, page) => () => toast(page && !page.startsWith("haptics") && page !== "play" ? "Shown for a few seconds: look at the HUD, and hold the controller." : `Playing on the controller: ${test}. Pull R2 to feel the trigger.`);

/** One setting as a row, which keeps itself up to date. */
function row(page, c) {
  const id = `${page.id}.${c.key}`;
  const v = () => state.values[id] ?? {};
  const hints = c.hints ?? {};
  const words = () => [c.help, hints[v().value], c.restart ? "Applies at the next start." : ""].filter(Boolean).join(" ");
  const help = (words() || c.hints) && el("small", {}, words());
  const f = c.type === "button" ? { box: el("div", { className: "field" }, el("button", { onclick: () => app.command(page.id, c.key).then(() => sent(page.id, c)) }, c.label)), show: () => {} }
    : c.type === "note" ? { box: el("div"), show: () => {} }
    : field(c, v().value, (x) => app.set(id, x), v().default);
  const back = el("button", { className: "reset", title: "Back to the default", "aria-label": `Reset ${c.label}`, onclick: () => app.reset(id) }, "Reset");
  const box = el("div", { className: "row" }, el("div", { className: "name" }, el("b", {}, c.type === "button" && !app.classic ? "" : c.label), help), f.box,
    el("div", { className: "acts" }, c.test && el("button", { onclick: () => app.command(page.id, c.test).then(playing(c.test, page.id)) }, "Test"), back));
  if (c.type === "button" && !app.classic) box.classList.add("press");
  const show = () => { f.show(v().value); if (c.hints) help.textContent = words(); box.classList.toggle("changed", v().changed === true); back.hidden = !v().changed; };
  show();
  app.on("state", show);
  return box;
}

const DIAL = 75;
/** A strength as a dial, with a test that shows as a wave while it plays. */
function dial(page, c) {
  const id = `${page.id}.${c.key}`;
  const v = () => state.values[id] ?? {};
  const max = c.max ?? 100, min = c.min ?? 0, step = c.step ?? 1;
  const part = (n) => (n - min) / (max - min);
  const number = svg("text", { x: 60, y: 67, "text-anchor": "middle" });
  const arc = svg("circle", { class: "arc", cx: 60, cy: 60, r: 48, pathLength: 100, transform: "rotate(135 60 60)" });
  const turn = 135 + 270 * part(v().default ?? min);
  const f = slider(c, v().value, (x) => app.set(id, x));
  const look = () => { number.textContent = f.words(f.input.value); arc.setAttribute("stroke-dasharray", `${DIAL * part(f.input.value)} 100`); };
  f.input.addEventListener("input", look);
  const back = el("button", { className: "reset", title: "Back to the default", "aria-label": `Reset ${c.label}`, onclick: () => app.reset(id) }, "Reset");
  const test = el("button", { className: "test", onclick: () => (box.classList.contains("playing") ? stop(true) : play()) }, "Test");
  let timer;
  const stop = (ask) => { clearTimeout(timer); if (box.classList.contains("playing") && ask) app.command(page.id, "stop"); box.classList.remove("playing"); test.textContent = "Test"; };
  const play = async () => {
    await app.command(page.id, c.test);
    document.querySelectorAll(".dial.playing .test").forEach((b) => b.dispatchEvent(new Event("end")));
    playing(c.test)();
    box.classList.add("playing");
    test.textContent = "Stop";
    timer = setTimeout(stop, 10000);
  };
  test.addEventListener("end", () => stop());
  const box = el("div", { className: "dial" },
    el("div", { className: "face" }, svg("svg", { viewBox: "0 0 120 120", "aria-hidden": "true" },
      svg("circle", { class: "rail", cx: 60, cy: 60, r: 48, pathLength: 100, "stroke-dasharray": `${DIAL} 100`, transform: "rotate(135 60 60)" }), arc,
      v().default !== undefined && svg("path", { class: "was", d: "M113 60h5", transform: `rotate(${turn} 60 60)` }), number),
      el("div", { className: "wave", "aria-hidden": "true" }, Array.from({ length: 11 }, () => el("i"))), f.input),
    el("div", { className: "name" }, el("b", {}, c.label), c.help && el("small", {}, c.help)),
    el("div", { className: "acts" }, el("button", { "aria-label": `${c.label}: less`, onclick: () => f.nudge(-step) }, "−"), c.test && test, el("button", { "aria-label": `${c.label}: more`, onclick: () => f.nudge(step) }, "+")), back);
  const show = () => { f.show(v().value); look(); box.classList.toggle("changed", v().changed === true); back.hidden = !v().changed; };
  show();
  app.on("state", show);
  return box;
}

/** Strengths only: these read best as dials. */
const dials = (s) => !app.classic && s.control.length > 1 && s.control.every((c) => c.type === "slider" && c.unit === "%");

function section(page, s) {
  const round = dials(s);
  return el("section", { className: round ? "wide" : "" }, el("h3", {}, s.title), s.help && el("p", { className: "help" }, s.help),
    round ? el("div", { className: "dials" }, s.control.map((c) => dial(page, c))) : s.control.map((c) => row(page, c)));
}

/** A table: one fold for each weapon, ship or command. */
function grid(page, t) {
  const rows = state.status[page.id]?.[t.rows] ?? [];
  const own = (r) => state.saved[page.id]?.[t.key]?.[r] ?? {};
  const folds = rows.map((r) => {
    const mark = el("span", { className: "mark" });
    const fold = el("details", {}, el("summary", {}, el("b", {}, r.name), mark));
    const show = () => { const n = Object.keys(own(r.id)).length; mark.textContent = n ? (app.classic ? " (changed)" : "Changed") : ""; };
    show();
    app.on("state", show);
    // Made only once opened: there can be dozens.
    fold.addEventListener("toggle", () => {
      if (fold.childElementCount > 1) return;
      fold.append(...t.control.map((c) => {
        const f = field(c, own(r.id)[c.key] ?? c.default, (x) => app.setRow(page.id, t.key, r.id, c.key, x === c.default ? null : x), c.default);
        const back = el("button", { className: "reset", "aria-label": `Reset ${c.label}`, onclick: () => app.setRow(page.id, t.key, r.id, c.key, null) }, "Reset");
        const line = el("div", { className: "row" }, el("div", { className: "name" }, el("b", {}, c.label), c.help && el("small", {}, c.help)), f.box, el("div", { className: "acts" }, back));
        const show = () => { const v = own(r.id)[c.key]; f.show(v ?? c.default); line.classList.toggle("changed", v !== undefined); back.hidden = v === undefined; };
        show();
        app.on("state", show);
        return line;
      }));
      if (t.test) fold.append(el("button", { onclick: () => app.command(page.id, t.test, r.id).then(playing(r.name)) }, "Test"));
    });
    return fold;
  });
  const find = el("input", { type: "text", placeholder: "Search", "aria-label": `Search in ${t.title}`, oninput: () => {
    const q = find.value.toLowerCase();
    folds.forEach((f, i) => (f.hidden = !rows[i].name.toLowerCase().includes(q)));
  } });
  return el("section", { className: "wide" }, el("div", { className: "head" }, el("h3", {}, t.title), rows.length > 8 && find), t.help && el("p", { className: "help" }, t.help),
    rows.length === 0 && el("p", { className: "help" }, "Nothing here yet: rows appear once the app has seen them in game."), el("div", { className: "folds" }, folds));
}

let drawing = 0;
async function draw(moved) {
  const mine = ++drawing;
  if (!state.pages.some((p) => p.id === current)) current = state.pages[0]?.id;
  tabs();
  const page = state.pages.find((p) => p.id === current);
  if (!page) return;
  watching = [];
  const root = el("div", { className: `page page-${page.id}` });
  const head = el("h2", {}, page.title);
  const parts = () => [el("div", { className: "sections" }, page.section.map((s) => section(page, s))), ...page.table.map((t) => grid(page, t))];
  try {
    const m = page.custom ? await import(`/pages/${page.custom}`) : null;
    if (mine !== drawing) return;
    if (m?.whole && !app.classic) {
      root.append(head);
      await m.default(root, app, page);
    } else {
      const extra = el("div");
      root.append(head, ...parts(), extra);
      if (m) await m.default(extra, app, page);
    }
  } catch (e) {
    if (root.childElementCount < 2) root.append(...parts());
    root.append(el("p", { className: "help" }, `This page's script failed: ${e.message}`));
  }
  if (mine !== drawing) return;
  const main = document.getElementById("page");
  const y = scrollY;
  main.replaceChildren(root);
  if (moved) { root.classList.add("enter"); scrollTo(0, 0); } else scrollTo(0, y);
}

function tabs() {
  const box = document.getElementById("tabs");
  const names = state.pages.map((p) => `${p.id} ${p.title}`).join("\n");
  if (box.dataset.names !== names) {
    box.dataset.names = names;
    const last = state.pages.findIndex((p) => p.order >= LAST);
    box.replaceChildren(...state.pages.map((p, i) => el("button", { className: i === last && i > 0 ? "apart" : "", "data-id": p.id, onclick: () => app.open(p.id) }, p.title)), el("i", { className: "slide" }));
  }
  for (const b of box.querySelectorAll("button")) {
    const on = b.dataset.id === current;
    b.classList.toggle("on", on);
    if (on && b.getAttribute("aria-current") !== "page") b.scrollIntoView({ block: "nearest", inline: "nearest" });
    if (on) b.setAttribute("aria-current", "page"); else b.removeAttribute("aria-current");
  }
  slide();
}

/** Moves the line under the tabs to the open one. */
function slide() {
  const on = document.querySelector("#tabs button.on"), line = document.querySelector("#tabs .slide");
  if (on && line) { line.style.left = `${on.offsetLeft}px`; line.style.width = `${on.offsetWidth}px`; }
}
addEventListener("resize", slide);

/** The look and the ship maker's colours, from the General page: this window's address changes at each start,
    so the browser itself cannot remember them. */
async function dress() {
  const classic = app.value("general.look") === "classic";
  const theme = app.value("general.theme") ?? THEMES[0];
  document.documentElement.dataset.theme = theme.toLowerCase();
  const box = document.getElementById("themes");
  if (!box.childElementCount && state.values["general.theme"]) {
    box.append(...THEMES.map((t) => el("button", { title: t, "aria-label": t, "data-theme": t.toLowerCase(), onclick: () => {
      document.documentElement.dataset.theme = t.toLowerCase();
      app.set("general.theme", t);
    } }, el("i"))));
  }
  for (const b of box.children) b.setAttribute("aria-pressed", String(b.dataset.theme === theme.toLowerCase()));
  const link = document.getElementById("look"), sheet = classic ? "/ui/classic.css" : "/ui/app.css";
  if (link.getAttribute("href") === sheet) return false;
  await new Promise((ready) => {
    const next = el("link", { rel: "stylesheet", href: sheet, id: "look", onload: () => { link.remove(); ready(); }, onerror: () => { next.remove(); ready(); } });
    link.after(next);
  });
  app.classic = classic;
  return true;
}

let shape;
async function load(force) {
  state = await call("state");
  document.getElementById("live").textContent = state.status.general?.line ?? "";
  // Only new pages or rows draw the page again; everything else brings itself up to date.
  const seen = JSON.stringify([state.pages, ...Object.entries(state.status).map(([id, s]) => state.pages.find((p) => p.id === id)?.table.map((t) => s[t.rows]))]);
  const other = await dress();
  const busy = document.activeElement?.matches?.("input[type=text], input[type=password], textarea, input[type=range], input[type=color], select");
  if (force || other || (seen !== shape && !busy)) { shape = seen; await draw(); }
  else for (const fn of watching) fn();
}

load(true).finally(() => { document.body.hidden = false; slide(); });
setInterval(() => document.hidden || load().catch(() => {}), 2000);
