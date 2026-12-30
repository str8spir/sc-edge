// What each button does, per situation: the controller with its labels, the full table, and the fine tuning.
// Your rows win over the app's and are kept in my-controls.toml.
import { SPOT, pad, sign, signs } from "/pages/pad.js";

export const whole = true;

/** Situations as the app tells them apart: the word a new row gets, its name, and every word that is true there. */
const PLACES = [
  ["foot", "On foot", ["foot", "hands"]], ["weapon", "Weapon", ["foot", "weapon"]], ["ship", "Ship", ["ship", "flying"]], ["turret", "Turret", ["turret"]],
  ["car", "Ground vehicle", ["car"]], ["eva", "Zero G", ["eva", "hands"]], ["mobiglas", "mobiGlas", ["mobiglas"]],
  ["aiming", "Aiming", ["foot", "weapon", "aiming"]], ["tractor", "Tractor beam", ["foot", "tractor"]], ["medical", "Medical gun", ["foot", "medical"]], ["tool", "Tool", ["foot", "tool"]],
  ["melee", "Knife", ["foot", "melee"]], ["grenade", "Grenade", ["foot", "grenade"]], ["pen", "Med pen", ["foot", "pen"]], ["item", "Held item", ["foot", "item"]],
  ["missiles", "Missiles", ["ship", "missiles", "flying"]], ["mining", "Mining", ["ship", "mining", "flying"]], ["salvage", "Salvage", ["ship", "salvage", "flying"]], ["scanning", "Scanning", ["ship", "scanning", "flying"]],
  ["seated", "Passenger seat", ["seated"]], ["inventory", "Inventory", ["inventory"]], ["starmap", "Star map", ["mobiglas", "starmap"]], ["contacts", "Contacts", ["mobiglas", "contacts"]], ["menu", "Game menu", ["menu"]], ["safe", "No game data", ["safe"]],
];
const MAIN = 7;
const PLACE = Object.fromEntries(PLACES.map(([id, name]) => [id, name]));
Object.assign(PLACE, { hands: "Empty hands", quantum: "Quantum", landed: "Landed", flying: "Flying", vr: "Only in VR" });
const placeName = (id) => PLACE[id] ?? id;

/** What can be held first. A `sheet` is a layer of its own in the table; the others are combinations. */
const LAYERS = [
  { id: "", name: "Nothing", sheet: "main" }, { id: "l1", name: "Extras", sheet: "main" }, { id: "r1", name: "Power", sheet: "main" },
  { id: "mute", name: "Comms", sheet: "comms" }, { id: "create", name: "Camera", sheet: "camera" },
  { id: "advcam", name: "Advanced camera", sheet: "advcam", extra: () => true }, { id: "rotate", name: "Turning a load", sheet: "rotate", extra: (w) => w === "tractor" || w === "eva" },
];
const LEFT = ["l2", "l1", "create", "up", "left", "right", "down", "l3", "fn-left", "back-left"];
const RIGHT = ["r2", "r1", "options", "triangle", "circle", "square", "cross", "r3", "fn-right", "back-right"];
const HOWS = [["press", ["", "tap"], "Press"], ["hold", ["hold"], "Hold"], ["double", ["x2", "x2+"], "Double press"]];
const HOW = { "": "press", tap: "tap", hold: "hold", x2: "twice", "x2+": "twice too" };
/** The gamepad button the game gets when the table says nothing. */
const SAME = { l2: "L2", r2: "R2", cross: "A", circle: "B", square: "X", triangle: "Y", l1: "LB", r1: "RB", l3: "LS", r3: "RS", up: "D-pad up", down: "D-pad down", left: "D-pad left", right: "D-pad right" };

const KEYS = { lalt: "Alt", ralt: "Right Alt", lctrl: "Ctrl", lshift: "Shift", esc: "Esc", tab: "Tab", space: "Space", enter: "Enter", slash: "/", backspace: "Backspace", lbracket: "[", rbracket: "]", pgup: "Page up", pgdn: "Page down",
  leftarrow: "Left arrow", rightarrow: "Right arrow", uparrow: "Up arrow", downarrow: "Down arrow", numplus: "Num +", numminus: "Num -", nummul: "Num *", printscreen: "Print screen", home: "Home", end: "End", rctrl: "Right Ctrl", rshift: "Right Shift", minus: "-", equals: "=", comma: ",", period: "." };
const keyName = (k) => KEYS[k] ?? (k.startsWith("num") ? `Num ${k.slice(3)}` : k.toUpperCase());
/** From the browser's name of a key to the table's. */
const CODE = { AltLeft: "lalt", AltRight: "ralt", ControlLeft: "lctrl", ShiftLeft: "lshift", Escape: "esc", Tab: "tab", Space: "space", Enter: "enter", Slash: "slash", Backspace: "backspace", BracketLeft: "lbracket", BracketRight: "rbracket",
  PageUp: "pgup", PageDown: "pgdn", ArrowLeft: "leftarrow", ArrowRight: "rightarrow", ArrowUp: "uparrow", ArrowDown: "downarrow", NumpadAdd: "numplus", NumpadSubtract: "numminus", NumpadMultiply: "nummul", PrintScreen: "printscreen", Home: "home", End: "end", ControlRight: "rctrl", ShiftRight: "rshift", Minus: "minus", Equal: "equals", Comma: "comma", Period: "period" };
const USED = new Set("esc 1 2 3 4 5 6 7 8 9 0 minus equals comma period a d rctrl rshift backspace slash tab q w e r y u i o p lbracket rbracket lctrl s t c f g h j k l lshift z x v b n m nummul lalt space f1 f2 f3 f4 f5 f6 f7 f8 f9 f10 f11 f12 num0 num1 num2 num3 num4 num5 num6 num7 num8 num9 leftarrow rightarrow pgup pgdn home end numminus ralt enter numplus uparrow downarrow printscreen".split(" "));
const keyOf = (code) => { const k = CODE[code] ?? code.replace(/^(Key|Digit)/, "").replace(/^Numpad/, "num").toLowerCase(); return USED.has(k) ? k : null; };

const FIXED = { none: "Nothing is sent", voice: "The app listens for a command", "screen:f1": "mobiGlas", "screen:f2": "Star map", "screen:f11": "Contacts", "screen:i": "Inventory", interact: "Use, held down", holster: "Puts it away", shiftclick: "Shift and click", escmenu: "Opens the Esc menu", "chat:enter": "Enter, and the pad keyboard", "screen:back": "Closes what is open", "screen:flip": "Touchpad as mouse, on or off", "screen:reset": "Resets the HUD",
  "firemode:key": "Next fire mode", "firemode:next": "Next fire mode", "firemode:app": "Corrects the shown fire mode", "mark:torch": "Corrects the shown flashlight", "mark:laser": "Corrects the shown laser", "layer:comms": "Opens Comms", "layer:camera": "Opens Camera", "layer:advcam": "Opens the advanced camera", "layer:rotate": "Turns the load" };
/** What a row sends, in plain words. */
function plain(act) {
  if (FIXED[act]) return FIXED[act];
  const [kind, what = ""] = act.split(/:(.*)/s);
  const keys = what.split("+").map(keyName).join(" + ");
  if (kind === "key") return `${what.includes("+") ? "Keys" : "Key"} ${keys}`;
  if (kind === "tapkey") return `Keys ${keys}, one tap`;
  if (kind === "longkey") return `Key ${keys}, held a while`;
  if (kind === "screen") return `Key ${keys}, opens a screen`;
  if (kind === "mouse") return `${{ left: "Left", right: "Right", middle: "Middle" }[what] ?? what} mouse button`;
  if (kind === "wheel") return `Mouse wheel ${what}`;
  if (kind === "step") return `Mouse wheel ${what}, one step`;
  if (kind === "pad") return `Gamepad ${{ l2: "L2", r2: "R2", back: "Back", start: "Start", guide: "Guide", up: "D-pad up", down: "D-pad down", left: "D-pad left", right: "D-pad right" }[what] ?? what.toUpperCase()}`;
  return act;
}

let view = "pad", where = "foot", layer = "", picked = "triangle", follow = false, find = "", alone = false;

export default async function (root, app) {
  const { el, svg, cap } = app;
  let data = await app.call("binds");
  const name = Object.fromEntries(data.buttons);
  const buttonsName = (b) => b.split("+").map((x) => name[x] ?? x).join(" + ");
  let refresh = () => {};
  const send = async (row, reset) => {
    await app.call("bind", { row, reset });
    data = await app.call("binds");
    await app.keepFocus(() => refresh());
  };
  /** A changed row. One that sends something else no longer follows the game's own binding. */
  const save = (row, change) => {
    const next = { ...row, ...change };
    if (next.do !== row.do) { delete next.game; delete next.cmd; }
    return send(next);
  };

  // ---- what works where, as the app itself finds it: the first row that fits ----
  const held = () => LAYERS.find((l) => l.id === layer);
  const tags = () => PLACES.find((p) => p[0] === where)?.[2] ?? [where];
  const fits = (row, sheet) => {
    // "vr" asks for the headset on top of the rest, so here the row is where the others say.
    const t = tags(), places = (row.in ?? []).filter((p) => p !== "vr");
    if ((row.layer || "main") !== sheet) return false;
    // With the tractor beam L1 is a beam, so it has no combinations.
    if (t.includes("tractor") && /(^|\+)l1(\+|$)/.test(row.b) && row.b.includes("+")) return false;
    if (sheet === "comms" && !places.length) return true;
    if (t.includes("contacts")) return places.includes("contacts");
    return (!places.length && !t.includes("inventory") && !t.includes("mobiglas")) || places.some((p) => t.includes(p));
  };
  const set = (b) => b.split("+").sort().join("+");
  /** Whether the layer is a button held in the main sheet, so that its rows are combinations. */
  const beside = () => layer !== "" && held().sheet === "main";
  const combo = (button) => (beside() ? `${layer}+${button}` : button);
  function slots(button, alone = !beside()) {
    const wanted = set(alone ? button : combo(button));
    const rows = data.binds.filter((b) => fits(b.row, held().sheet) && set(b.row.b) === wanted && (alone || b.row.b.split("+").at(-1) === button));
    return Object.fromEntries(HOWS.map(([id, hows]) => [id, rows.find((b) => hows.includes(b.row.how ?? ""))]));
  }
  /** The gamepad button the game gets, when no row says otherwise. */
  function passes(button) {
    const s = slots(button, true);
    if (held().sheet !== "main" || s.press || s.hold || ["inventory", "mobiglas", "starmap", "contacts"].includes(where) || (where === "car" && ["up", "down", "left", "right"].includes(button))) return null;
    return SAME[button] ? `Gamepad ${SAME[button]}` : null;
  }
  /** Where a held L1 or R1 has no combination with a button, that button does what it does by itself. */
  function without(button) {
    const s = slots(button, true), row = (s.press ?? s.hold)?.row;
    return passes(button) ?? (row ? cap(row.t ? Object.values(parts(row.t))[0] : row.do === "none" ? "" : plain(row.do)) : "");
  }
  /** "rifle / hold: wheel" names what the game does with the same button held or pressed twice. */
  function parts(label) {
    const out = {};
    let last = "press";
    for (const bit of label.split(" / ")) {
      const m = bit.match(/^(hold|2x): (.*)$/);
      if (m) out[last = m[1] === "2x" ? "double" : "hold"] = m[2];
      else out[last] = out[last] ? `${out[last]} / ${bit}` : bit;
    }
    return out;
  }
  /** What the drawing says beside a button. */
  function says(button) {
    if (button === layer) return { press: "Held", layer: true };
    const s = slots(button), out = {};
    for (const [id] of HOWS) {
      const row = s[id]?.row;
      if (row?.t && id === "press") Object.assign(out, parts(row.t));
      else if (row?.t) out[id] = row.t;
      else if (row && row.do !== "none") out[id] ??= plain(row.do);
    }
    const opens = !layer && LAYERS.find((l) => l.id === button);
    if (opens && data.binds.some((b) => opensRow(b.row, opens))) { if (!out.hold || out.hold.startsWith("Opens ")) out.hold = opens.name; out.layer = true; if (["Opens Comms", "Gamepad LB", "Gamepad RB"].includes(out.press)) delete out.press; }
    const stick = { l3: "ls", r3: "rs" }[button];
    if (stick) {
      const moves = data.binds.filter((b) => fits(b.row, held().sheet) && !layer.match(/^[lr]1$/) && b.row.b.startsWith(`${stick}-`) && b.row.t);
      if (moves.length) out.stick = moves.map((b) => b.row.t).join(", ");
    }
    return out;
  }
  const opensRow = (row, l) => fits(row, l.sheet) && (l.sheet !== "main" || row.b.startsWith(`${l.id}+`));

  // ---- the editor for one way of pressing one button ----
  const known = el("datalist", { id: "acts" });
  const does = (row, change, f, words) => {
    const input = el("input", { type: "text", value: row.do, "aria-label": "What it does", spellcheck: false, list: "acts", "data-f": `${f}-do` });
    input.addEventListener("input", () => (words.textContent = plain(input.value.trim())));
    input.addEventListener("change", () => input.value.trim() && change(input.value.trim()));
    const listen = el("button", { title: "Then press the key or keys you want", onclick: () => record(listen, (keys) => { input.value = `key:${keys}`; change(input.value); }) }, "Press a key");
    return el("div", { className: "field" }, input, listen);
  };
  /** Takes the next key, with what is held beside it. */
  function record(button, done) {
    const down = [];
    const end = (keys) => { removeEventListener("keydown", on, true); removeEventListener("keyup", off, true); button.removeEventListener("blur", stop); button.textContent = "Press a key"; button.classList.remove("on"); if (keys) done(keys); };
    const stop = () => end();
    const on = (e) => {
      e.preventDefault();
      e.stopPropagation();
      const k = keyOf(e.code);
      if (!k) { app.toast("The app cannot send that key.", "bad"); return end(); }
      if (!down.includes(k)) down.push(k);
      button.textContent = down.map(keyName).join(" + ");
    };
    const off = (e) => { e.preventDefault(); e.stopPropagation(); if (down.length) end(down.join("+")); };
    button.textContent = "Listening";
    button.classList.add("on");
    button.focus();
    addEventListener("keydown", on, true);
    addEventListener("keyup", off, true);
    button.addEventListener("blur", stop);
  }

  function editor(id, title, found, blank, note) {
    const row = found?.row;
    if (!row) {
      const add = el("button", { "data-f": `${id}-add`, onclick: () => { box.replaceWith(editor(id, title, { row: blank, fresh: true })); document.querySelector(`[data-f="${id}-do"]`)?.focus(); } }, "Add");
      // The game always gets the triggers themselves, so there is nothing to turn off there.
      const off = id === "press" && !beside() && passes(picked) && !["l2", "r2"].includes(picked) ? el("button", { onclick: () => send({ ...blank, do: "none" }) }, "Off") : null;
      const box = el("div", { className: "slot empty" }, el("h4", {}, title), el("p", {}, note), el("div", { className: "acts" }, off, add));
      return box;
    }
    const places = row.in ?? [];
    // A row for several situations is changed for all of them, unless you ask for this one only.
    const vr = places.filter((p) => p === "vr");
    const only = () => (alone && !found.mine && places.length - vr.length !== 1 ? { in: [...vr, where] } : {});
    const edit = (change) => save(row, { ...only(), ...change });
    const label = el("input", { type: "text", value: row.t ?? "", placeholder: "No label", "aria-label": "Label on the HUD", "data-f": `${id}-t`, onchange: () => (found.fresh ? (row.t = label.value.trim()) : edit({ t: label.value.trim() })) });
    const words = el("b", {}, plain(row.do));
    return el("div", { className: `slot${found.mine ? " changed" : ""}` },
      el("h4", {}, title, found.mine && el("span", { className: "mark" }, "Changed")),
      el("label", {}, el("span", {}, "Label"), label), el("div", { className: "lab" }, el("span", {}, "Does"), does(row, (x) => edit({ do: x }), id, words)),
      el("div", { className: "acts" }, el("small", {}, words, el("br"), found.fresh ? `New, for ${placeName(where)}` : places.length ? places.map(placeName).join(", ") : "Everywhere"),
        !found.fresh && row.do !== "none" && el("button", { "data-f": `${id}-off`, onclick: () => edit({ do: "none", t: "" }) }, "Off"),
        found.mine && el("button", { className: "reset", "data-f": `${id}-back`, title: found.was ? `Back to: ${plain(found.was.do)}` : "Takes your row out", onclick: () => send(row, true) }, found.was ? "Reset" : "Remove")));
  }

  // ---- the drawing with its labels ----
  function controller() {
    const { node, keys } = pad((b) => choose(b, true));
    const lines = svg("svg", { class: "lines", "aria-hidden": "true" });
    const tag = {}, line = {};
    const make = (b) => {
      const text = el("span", { className: "text" });
      tag[b] = el("button", { className: "tag", "data-b": b, "data-f": `tag-${b}`, onclick: (e) => {
        const again = picked === b;
        choose(b, true);
        // Enter once more on the picked one goes on to its fields.
        if (e.detail === 0 && again) side.querySelector("[data-f]")?.focus();
      }, onpointerenter: () => near(b), onpointerleave: () => near(null), onfocus: () => near(b), onblur: () => near(null) }, sign(b), text);
      line[b] = svg("g", {}, svg("path"), svg("circle", { r: 3 }));
      lines.append(line[b]);
      return tag[b];
    };
    const column = (list, side) => el("div", { className: `tags ${side}` }, list.map(make));
    const middle = el("div", { className: "middle" }, el("div", { className: "tags top" }, make("touchpad")), node, el("div", { className: "tags bottom" }, make("mute"), make("ps")));
    const stage = el("div", { className: "stage" }, lines, column(LEFT, "left"), middle, column(RIGHT, "right"));
    const side = el("aside", { className: "side", "aria-label": "The picked button" });
    const near = (b) => { for (const k in tag) { const on = k === b; keys[k].classList.toggle("near", on); line[k].classList.toggle("near", on); tag[k].classList.toggle("near", on); } };
    node.addEventListener("near", (e) => near(e.detail));
    node.addEventListener("pointerleave", () => near(null));

    /** Lines from each label to its button: level first, then at 45 degrees. */
    const route = () => {
      const s = stage.getBoundingClientRect(), p = node.getBoundingClientRect();
      if (!s.width || !p.width) return;
      lines.setAttribute("viewBox", `0 0 ${s.width} ${s.height}`);
      const k = p.width / 760;
      for (const b in tag) {
        const r = tag[b].getBoundingClientRect();
        const x = p.left - s.left + (SPOT[b][0] - 20) * k, y = p.top - s.top + (SPOT[b][1] - 6) * k;
        const from = LEFT.includes(b) ? 1 : RIGHT.includes(b) ? -1 : 0;
        let d;
        if (from) {
          const x0 = (from > 0 ? r.right : r.left) - s.left, y0 = r.top + r.height / 2 - s.top;
          const bend = from > 0 ? Math.max(x0 + 8, x - Math.abs(y - y0)) : Math.min(x0 - 8, x + Math.abs(y - y0));
          d = `M${x0} ${y0}H${bend}L${x} ${y}`;
        } else {
          const above = r.top < p.top, y0 = (above ? r.bottom : r.top) - s.top, x0 = Math.min(Math.max(x, r.left - s.left + 14), r.right - s.left - 14);
          d = above ? `M${x0} ${y0}V${y - Math.abs(x - x0)}L${x} ${y}` : `M${x0} ${y0}V${y + Math.abs(x - x0)}L${x} ${y}`;
        }
        line[b].firstChild.setAttribute("d", d);
        line[b].lastChild.setAttribute("cx", x);
        line[b].lastChild.setAttribute("cy", y);
      }
    };
    new ResizeObserver(route).observe(stage);

    const write = () => {
      for (const b in tag) {
        const s = says(b), text = tag[b].lastChild;
        const lines_ = [s.press && el("b", {}, cap(s.press)), s.hold && el("small", { className: "hold" }, cap(s.hold)), s.double && el("small", { className: "twice" }, cap(s.double)), s.stick && el("small", { className: "moves" }, cap(s.stick))].filter(Boolean);
        const own = lines_.length ? "" : beside() ? without(b) : passes(b);
        const words = lines_.map((l) => `${l.className} ${l.textContent}`).join("\n") || own || "";
        if (text.dataset.words !== words) {
          text.dataset.words = words;
          text.replaceChildren(...(lines_.length ? lines_ : [el("small", {}, own || "Nothing")]));
          if (!app.still()) text.animate([{ opacity: 0, transform: "translateY(5px)" }, { opacity: 1, transform: "none" }], { duration: 200, easing: "ease-out" });
        }
        const mine = Object.values(slots(b)).some((x) => x?.mine);
        tag[b].classList.toggle("none", !lines_.length);
        tag[b].classList.toggle("changed", mine);
        tag[b].classList.toggle("holding", b === layer);
        tag[b].setAttribute("aria-label", `${name[b]}: ${text.textContent || "nothing"}`);
        line[b].classList.toggle("none", !lines_.length);
        keys[b].classList.toggle("none", !lines_.length);
        keys[b].classList.toggle("holding", b === layer);
      }
      requestAnimationFrame(route);
    };

    const show = () => {
      for (const b in tag) {
        const on = b === picked;
        tag[b].classList.toggle("on", on);
        tag[b].setAttribute("aria-pressed", String(on));
        keys[b].classList.toggle("on", on);
        line[b].classList.toggle("on", on);
        if (on) lines.append(line[b]);
      }
      const b = picked, s = slots(b), l = held();
      const blank = (how) => ({ b: combo(b), how, do: "none", t: "", in: l.sheet === "main" ? [where] : [], ...(l.sheet === "main" ? {} : { layer: l.sheet }) });
      const named = parts(s.press?.row.t ?? "");
      const note = (id) => {
        const free = !Object.values(s).some(Boolean);
        if (id === "press" && beside() && free) return `As without ${name[layer]}: ${without(b) || "nothing"}.`;
        if (id === "press" && passes(b) && !beside()) return `Goes to the game: ${passes(b)}.`;
        return named[id] ? `${cap(named[id])}: the game does this itself.` : "Nothing.";
      };
      // Every other row this button takes part in here, such as three buttons at once or a stick's directions.
      const main = Object.values(s).filter(Boolean).map((x) => x.row);
      const stick = { l3: "ls-", r3: "rs-" }[b];
      const more = data.binds.filter(({ row }) => !main.includes(row) && row.do + (row.t ?? "") !== "none" && fits(row, l.sheet) && (l.sheet !== "main" || !layer || row.b.split("+").includes(layer)) && row.b.split("+").some((x) => x === b || (stick && x.startsWith(stick))) && (row.b.includes("+") || (stick && row.b.startsWith(stick))) && set(row.b) !== set(combo(b)));
      const opens = !layer && LAYERS.find((x) => x.id === b);
      const several = Object.values(s).some((x) => x && !x.mine && (x.row.in ?? []).length !== 1);
      side.replaceChildren(...[
        el("header", {}, sign(b), el("div", {}, el("h3", {}, name[b]), el("p", {}, placeName(where), layer && ` · ${l.name}`)), el("button", { className: "close", "aria-label": "Close", onclick: () => { stage.parentElement.classList.remove("open"); tag[picked].focus(); } }, "×")),
        opens && el("button", { className: "opens", onclick: () => pickLayer(opens.id) }, `Show what it does held: ${opens.name}`),
        ...(b === layer ? [el("p", { className: "help" }, "This one is held down for this layer. Pick Nothing above to see what it does by itself.")] : HOWS.map(([id, , title]) => editor(id, title, s[id], blank(id === "press" ? "" : id === "hold" ? "hold" : "x2"), note(id)))),
        several && el("label", { className: "onoff" }, el("input", { type: "checkbox", className: "switch", checked: alone, "data-f": "alone", onchange: (e) => (alone = e.target.checked) }), `Change it for ${placeName(where)} only`),
        more.length > 0 && el("div", { className: "more" }, el("h4", {}, "With more buttons"), more.map(({ row, mine }) => el("button", { className: mine ? "changed" : "", onclick: () => { find = `${buttonsName(row.b)} ${row.do}`; pickView("table"); } }, signs(row.b), el("span", {}, cap(row.t || plain(row.do)), row.how && el("small", {}, ` ${HOW[row.how]}`))))),
      ].filter(Boolean));
    };
    const choose = (b, open) => {
      const same = picked === b;
      picked = b;
      show();
      if (open) stage.parentElement.classList.add("open");
      if (!same && !app.still()) side.animate([{ opacity: 0, transform: "translateX(14px)" }, { opacity: 1, transform: "none" }], { duration: 220, easing: "cubic-bezier(.2,.8,.2,1)" });
    };

    const chip = (text, on, click, cls = "") => el("button", { className: `chip ${cls}`, "aria-pressed": String(on), "data-f": `chip-${typeof text === "string" ? text : cls}`, onclick: click }, text);
    const bar = el("div", { className: "situations" }), under = el("div", { className: "layers" });
    const pickLayer = (id) => { layer = id; if (id === picked) picked = "cross"; again(); };
    const pickPlace = (id) => { where = id; follow = false; if (held().extra && !held().extra(id)) layer = ""; again(); };
    const bars = () => {
      const other = PLACES.slice(MAIN);
      const more = el("select", { "aria-label": "Other situations", "data-f": "more", className: other.some((p) => p[0] === where) ? "on" : "", onchange: () => more.value && pickPlace(more.value) }, el("option", { value: "" }, "More"), other.map(([id, n]) => el("option", { value: id, selected: id === where }, n)));
      bar.replaceChildren(...PLACES.slice(0, MAIN).map(([id, n]) => chip(n, id === where, () => pickPlace(id))), more, live.on ? chip("Follow the game", follow, () => { follow = !follow; heard(true); again(); }, "follow") : "");
      under.replaceChildren(el("span", { className: "hint" }, "While you hold"), ...LAYERS.filter((l) => !l.extra || (l.extra(where) && data.binds.some((b) => fits(b.row, l.sheet)) && (layer === l.id || l.id === "rotate" || layer === "create"))).map((l) => {
        const any = !l.id || data.binds.some((b) => opensRow(b.row, l));
        return chip(l.id && !l.extra ? [sign(l.id), l.name] : l.name, l.id === layer, () => pickLayer(l.id), `layer-${l.id || "none"}${any ? "" : " none"}`);
      }));
    };
    const again = () => app.keepFocus(() => { bars(); write(); show(); });
    refresh = again;

    // ---- the pad itself, while the app tells what is pressed ----
    const live = { on: false, turn: null, down: [], place: [] };
    const editing = () => side.contains(document.activeElement) && document.activeElement.matches("input");
    const heard = (now) => {
      for (const b in tag) for (const e of [keys[b], tag[b], line[b]]) e.classList.toggle("down", live.down.includes(b));
      if (editing()) return;
      if (follow || now) {
        const best = PLACES.filter((p) => p[2].every((t) => live.place.includes(t) || t === "flying")).sort((a, b) => b[2].length - a[2].length)[0]?.[0];
        const hold = ["l1", "r1", "mute", "create"].find((b) => live.down.includes(b)) ?? "";
        if (follow && ((best && best !== where) || hold !== layer)) { where = best ?? where; layer = hold; again(); }
      }
      const last = live.down.filter((b) => tag[b] && b !== layer).at(-1);
      if (last && last !== picked && live.pressed !== last) choose(last, false);
      live.pressed = last;
    };
    (async () => {
      for (let i = 0; i < 100 && !stage.isConnected; i++) await new Promise((r) => setTimeout(r, 50));
      while (stage.isConnected) {
        // Looked for only now and then while nothing is told, and not at all behind another window.
        if (document.hidden) { await new Promise((r) => setTimeout(r, 500)); continue; }
        const got = await fetch(app.img(`live${live.on ? `?seen=${live.turn}` : ""}`)).then((r) => (r.ok ? r.json() : null)).catch(() => null);
        const was = live.on;
        Object.assign(live, got ?? { on: false, down: [] });
        if (live.on !== was) { if (!live.on) follow = false; bars(); }
        heard();
        await new Promise((r) => setTimeout(r, live.on ? 15 : 3000));
      }
    })();

    bars();
    write();
    show();
    const all = el("div", { className: "controls" }, el("div", { className: "bars" }, bar, under), stage, side);
    all.addEventListener("keydown", (e) => { if (e.key === "Escape" && all.classList.contains("open")) { all.classList.remove("open"); tag[picked].focus(); } });
    return all;
  }

  // ---- everything in one table ----
  function table() {
    const places = ["all", ...new Set(data.binds.flatMap((b) => b.row.in ?? []))].sort();
    if (!places.includes(where)) where = "all";
    const body = el("tbody");
    const rows = () => {
      const q = find.toLowerCase();
      const found = data.binds.filter((b) => !q || `${buttonsName(b.row.b)} ${b.row.do} ${b.row.t ?? ""}`.toLowerCase().includes(q));
      const here = found.filter((b) => where === "all" || !b.row.in || b.row.in.includes(where));
      // A search that finds nothing here shows where else it is.
      body.replaceChildren(...(here.length || !found.length ? [] : [el("tr", {}, el("td", { colSpan: 6 }, "Not in this situation, but here:"))]), ...(here.length ? here : found)
        .map(({ row, mine, was }) => {
          const id = `${row.b}-${row.how ?? ""}-${row.layer ?? ""}-${row.in ?? ""}`;
          const act = el("input", { type: "text", value: row.do, "aria-label": `What ${buttonsName(row.b)} does`, title: plain(row.do), list: "acts", "data-f": `${id}-do`, onchange: () => save(row, { do: act.value.trim() }) });
          const label = el("input", { type: "text", value: row.t ?? "", "aria-label": `Label of ${buttonsName(row.b)}`, "data-f": `${id}-t`, onchange: () => save(row, { t: label.value.trim() }) });
          return el("tr", { className: mine ? "mine" : "" },
            el("td", {}, app.classic ? buttonsName(row.b) : [signs(row.b), el("small", {}, buttonsName(row.b))]), el("td", {}, app.classic ? HOW[row.how ?? ""] : cap(HOW[row.how ?? ""])),
            el("td", {}, app.classic ? (row.in ?? ["everywhere"]).join(", ") : (row.in?.map(placeName) ?? ["Everywhere"]).join(", "), row.layer ? ` (${row.layer} layer)` : ""),
            el("td", {}, act), el("td", {}, label),
            el("td", {}, mine ? el("button", { className: "reset", title: was ? `Back to: ${was.do}` : "Remove your row", onclick: () => send(row, true) }, was ? "Reset" : "Remove")
              : el("button", { onclick: () => save(row, { do: "none", t: "" }) }, "Off")));
        }));
      if (!body.childElementCount) body.append(el("tr", {}, el("td", { colSpan: 6 }, "Nothing found.")));
    };
    refresh = rows;
    const pick = el("select", { "aria-label": "Situation", onchange: () => { where = pick.value; rows(); } }, places.map((p) => el("option", { value: p, selected: p === where }, app.classic ? p : p === "all" ? "All situations" : placeName(p))));
    const search = el("input", { type: "text", placeholder: "Search", "aria-label": "Search every button", value: find, oninput: () => { find = search.value; rows(); } });
    rows();

    const nb = el("input", { type: "text", placeholder: "button, e.g. l1+down", "aria-label": "Button" });
    const how = el("select", { "aria-label": "How" }, [["", "press"], ["tap", "tap"], ["hold", "hold"], ["x2", "twice"]].map(([v, n]) => el("option", { value: v }, n)));
    const nd = el("input", { type: "text", placeholder: "does, e.g. key:t", "aria-label": "What it does", list: "acts" });
    const nt = el("input", { type: "text", placeholder: "label on the HUD", "aria-label": "Label on the HUD" });
    const tools = el("div", { className: "bar" }, pick, search);
    return [
      !app.classic && tools,
      el("section", { className: "wide" }, el("h3", {}, "Buttons"),
        el("p", { className: "help" }, `Does: key:f, key:lalt+n, pad:a, mouse:left, wheel:up, layer:comms, or none. Your rows have ${app.classic ? "an orange" : "a coloured"} edge. A change applies within a second.`),
        app.classic && tools,
        el("table", {}, el("thead", {}, el("tr", {}, ["Button", "How", "Where", "Does", "Label", ""].map((h) => el("th", {}, h)))), body)),
      el("section", { className: "wide" }, el("h3", {}, "Add a row"), el("div", { className: "bar" }, nb, how, nd, nt,
        el("button", { onclick: () => send({ b: nb.value.trim(), how: how.value, do: nd.value.trim(), t: nt.value.trim(), in: where === "all" ? [] : [where] }) }, "Add for the situation shown above")))].filter(Boolean);
  }

  // ---- waits and speeds ----
  function tuning() {
    const line = (section, key, label, fallback, min, max, step, unit = "") => {
      const own = () => data["my_" + section]?.[key] ?? undefined;
      const normal = data[section]?.[key] ?? fallback;
      const tell = async (value) => { await app.call("tune", { section, key, value }); data = await app.call("binds"); show(); };
      const f = app.field({ type: "slider", label, min, max, step, unit }, own() ?? normal, tell, normal);
      const back = el("button", { className: "reset", "aria-label": `Reset ${label}`, onclick: () => tell(null).then(() => f.show(normal)) }, "Reset");
      const box = el("div", { className: "row" }, el("div", { className: "name" }, el("b", {}, label)), f.box, el("div", { className: "acts" }, back));
      const show = () => { box.classList.toggle("changed", own() !== undefined); back.hidden = own() === undefined; };
      show();
      return box;
    };
    const waits = [line("timing", "hold", "Hold time", 0.5, 0.15, 1.5, 0.05, "s"), line("timing", "double", "Time between two presses", 0.35, 0.1, 1, 0.05, "s"), line("timing", "latch", "Hold to lock Use", 2, 0.5, 5, 0.1, "s")];
    const speeds = [line("tuning", "look_speed", "Look speed in vehicles", 2200, 200, 6000, 100), line("tuning", "look_curve", "Look curve", 1.2, 0.5, 4, 0.1),
      line("tuning", "stick_speed", "Turning a load: stick", 2200, 200, 6000, 100), line("tuning", "pad_speed", "Turning a load: touchpad", 1.4, 0.05, 4, 0.05), line("tuning", "trigger_curve", "Trigger curve", 1, 0.3, 4, 0.1)];
    if (app.classic) return el("section", {}, el("h3", {}, "Fine tuning"), waits, speeds);
    refresh = () => {};
    return el("div", { className: "sections" }, el("section", {}, el("h3", {}, "Waits"), el("p", { className: "help" }, "How long a press has to last, and how quick the second one."), waits), el("section", {}, el("h3", {}, "Speed and curves"), el("p", { className: "help" }, "A higher curve is finer near the middle."), speeds));
  }

  known.append(...[...new Set(data.binds.map((b) => b.row.do))].sort().map((d) => el("option", { value: d }, plain(d))));
  if (app.classic) { root.append(known, tuning(), ...table()); return; }

  const VIEWS = [["pad", "Controller"], ["table", "All buttons"], ["tuning", "Fine tuning"]];
  const body = el("div");
  const views = el("div", { className: "views", role: "group", "aria-label": "Views" });
  const pickView = (v) => { view = v; paint(); if (!app.still()) body.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 180 }); };
  const paint = () => {
    if (view === "pad" && where === "all") where = "foot";
    views.replaceChildren(...VIEWS.map(([v, n]) => el("button", { "aria-pressed": String(v === view), "data-f": `view-${v}`, onclick: () => app.keepFocus(() => pickView(v)) }, n)));
    body.replaceChildren(...[view === "pad" ? controller() : view === "table" ? table() : tuning()].flat());
  };
  root.append(known, views, body);
  root.firstElementChild.className = "sr";
  paint();
}
