// The HUD: a large preview, the designs to pick from by picture, size, colours, which tiles show, pictures.
export const whole = true;

const MODES = { normal: "#56d6ff", weapon: "#ffb547", aiming: "#ff6b6b", comms: "#6fe39a", tractor: "#b79cff", car: "#ffb238", alert: "#ff5246", med: "#46e682", grenade: "#ff8028" };
const CASES = [["weapon", "On foot, weapon out"], ["hands", "On foot, empty hands"], ["extras", "L1 held"], ["ship", "Flying"], ["car", "Driving"]];
/** Ships to look at the HUD in: the maker changes its colour and corners. */
const SHIPS = [["DRAK_Cutter", "Drake"], ["ANVL_Hornet", "Anvil"], ["ORIG_300i", "Origin"], ["AEGS_Gladius", "Aegis"], ["RSI_Aurora", "RSI"]];
const HINTS = {
  compact: "Laid out like the controller", keys: "Two dials with the buttons on them", orbit: "Round keys on a thin ring", core: "One instrument, every button about it", cluster: "An instrument for each hand",
  ring: "Two dials with pictures", line: "One bar at the bottom", rails: "Two columns at the sides", strip: "The rows you had before",
  "finish-solid": "Dark behind every word", "finish-glass": "More of the game shows", "finish-hologram": "Drawn in light", "finish-bare": "Only words and signs",
  "finish-worn": "A screen with years of service", "finish-comic": "Cut out, with thick edges", "finish-ink": "Brush and ink on paper",
  "detail-quiet": "Signs only, words when they matter", "detail-compact": "Signs with short words", "detail-full": "Hold and double press as well",
};
let shown = "weapon", ship = SHIPS[0][0], real = false;

/** A picture without its empty edges, on a canvas: `size` is how large one of its points is drawn. */
async function cropped(src, canvas) {
  const img = new Image();
  img.src = src;
  await img.decode();
  const all = new OffscreenCanvas(img.width, img.height).getContext("2d", { willReadFrequently: true });
  all.drawImage(img, 0, 0);
  const { data } = all.getImageData(0, 0, img.width, img.height);
  let [l, t, r, b] = [img.width, img.height, 0, 0];
  for (let y = 0, i = 3; y < img.height; y++) for (let x = 0; x < img.width; x++, i += 4) if (data[i] > 8) { l = Math.min(l, x); r = Math.max(r, x + 1); t = Math.min(t, y); b = Math.max(b, y + 1); }
  if (r <= l) [l, t, r, b] = [0, 0, 1, 1];
  [canvas.width, canvas.height] = [r - l, b - t];
  canvas.getContext("2d").drawImage(img, l, t, r - l, b - t, 0, 0, r - l, b - t);
}

export default async function (root, app, page) {
  const { el } = app;
  let h = await app.call("hud");
  const { binds } = await app.call("binds");
  const redraw = [];
  const save = async (key, name, value) => { await app.call("hud", { key, name, value }); h = await app.call("hud"); await app.keepFocus(() => redraw.forEach((fn) => fn())); };
  const address = (more = "") => app.img(`preview?case=${shown}&ship=${ship}${more}&n=${Date.now()}`);
  const reset = (label, click) => el("button", { className: "reset", "aria-label": `Reset ${label}`, title: "Back to the default", onclick: click }, "Reset");

  // ---- the parts both looks have ----
  function size() {
    const own = () => h.file.scale;
    const f = app.field({ type: "slider", label: "Size", min: 40, max: 200, step: 5, unit: "%" }, Math.round((own() ?? h.scale) * 100), (v) => save("scale", null, v / 100), h.scale * 100);
    const back = reset("the size", () => save("scale", null, null).then(() => f.show(Math.round(h.scale * 100))));
    const box = el("div", { className: "row" }, el("div", { className: "name" }, el("b", {}, "Size")), f.box, el("div", { className: "acts" }, back));
    const show = () => { box.classList.toggle("changed", own() !== undefined); back.hidden = own() === undefined; };
    show();
    redraw.push(show);
    return box;
  }

  function tiles() {
    const box = el("div", { className: "chips" }), foot = el("div", { className: "acts" });
    const find = el("input", { type: "text", placeholder: "Search", "aria-label": "Search the tiles", oninput: () => sift() });
    const sift = () => { for (const l of box.children) l.hidden = !l.textContent.toLowerCase().includes(find.value.toLowerCase()); };
    const show = () => {
      const hidden = new Set(h.file.hide ?? h.hidden);
      const labels = [...new Set([...h.hidden, ...binds.map((b) => b.row.t).filter(Boolean)])].sort((a, b) => a.localeCompare(b));
      box.replaceChildren(...labels.map((l) => {
        const tick = el("input", { type: "checkbox", checked: !hidden.has(l), "data-f": `tile-${l}`, onchange: () => { tick.checked ? hidden.delete(l) : hidden.add(l); save("hide", null, [...hidden]); } });
        return el("label", {}, tick, " ", app.classic ? l : app.cap(l));
      }));
      sift();
      foot.replaceChildren(...(h.file.hide !== undefined ? [el("button", { className: "reset", onclick: () => save("hide", null, null) }, "Reset tiles")] : []));
    };
    show();
    redraw.push(show);
    return el("section", { className: "wide" }, app.classic ? el("h3", {}, "Tiles on the strip") : el("div", { className: "head" }, el("h3", {}, "Tiles"), find), el("p", { className: "help" }, "Unticked tiles are not shown. Their buttons still work."), box, foot);
  }

  function colours() {
    const box = el("div", { className: "chips colours" });
    const show = () => box.replaceChildren(...Object.entries(MODES).map(([name, built]) => {
      const own = h.file.colours?.[name];
      const input = el("input", { type: "color", value: own ?? built, "data-f": `colour-${name}`, onchange: () => save("colours", name, input.value) });
      return el("div", { className: own ? "changed" : "" }, el("label", {}, input, " ", app.classic ? name : app.cap(name)), own ? reset(name, () => save("colours", name, null)) : null);
    }));
    show();
    redraw.push(show);
    return el("section", {}, el("h3", {}, "Colours"), el("p", { className: "help" }, "One for each mode."), box);
  }

  function pictures() {
    const all = el("div", { className: "pics" }), rules = el("div"), use = el("select", { "aria-label": "Picture" });
    const show = () => {
      const names = [...new Set([...h.own, ...h.built_in])].sort();
      all.replaceChildren(...names.map((n) => el("figure", {}, el("img", { src: app.img(`icon?name=${n}&n=${Date.now()}`), alt: "" }), el("figcaption", {}, n, h.own.includes(n) ? " (yours)" : ""))));
      use.replaceChildren(...names.map((n) => el("option", { value: n }, n)));
      rules.replaceChildren(...Object.entries(h.file.icons ?? {}).map(([w, p]) => el("div", { className: "bar" }, el("span", {}, `${w} shows ${p}`), el("button", { onclick: () => save("icons", w, null) }, "Remove"))));
    };
    show();
    redraw.push(show);
    const file = el("input", { type: "file", accept: "image/png", "aria-label": "Picture file" });
    const name = el("input", { type: "text", placeholder: "name, e.g. med to replace it", "aria-label": "Name of the picture" });
    const bring = el("button", { onclick: async () => {
      const f = file.files[0];
      if (!f) return app.toast("Pick a PNG first.");
      const n = (name.value || f.name.replace(/\.png$/i, "")).replace(/[^A-Za-z0-9_-]/g, "-").toLowerCase();
      await app.call(`icon?name=${n}`, f, true);
      h = await app.call("hud");
      redraw.forEach((fn) => fn());
    } }, "Import");
    const word = el("input", { type: "text", placeholder: "word in a label, e.g. pistol", "aria-label": "Word in a label" });
    return el("section", { className: "wide" }, el("h3", {}, "Pictures"), all,
      el("p", { className: "help" }, "Import a PNG with transparency, up to 512 x 512. White takes the mode's colour."),
      el("div", { className: "bar" }, file, name, bring),
      el("p", { className: "help" }, "Use a picture for every button whose label has this word:"),
      el("div", { className: "bar" }, word, use, el("button", { onclick: () => word.value.trim() && save("icons", word.value.trim().toLowerCase(), use.value) }, "Use")), rules);
  }

  /** Whole looks: kept here, given away as a file, and taken from one. */
  async function wardrobe() {
    const list = el("div"), name = el("input", { type: "text", placeholder: "Name, e.g. Night flight", "aria-label": "Name of the look", maxLength: 40 });
    const did = async (what, words) => { const all = await app.call("look", what); show(all); h = await app.call("hud"); redraw.forEach((fn) => fn()); app.toast(words); };
    const give = async () => {
      const file = new Blob([JSON.stringify(await app.call("look"), null, 1)], { type: "application/json" });
      const a = el("a", { href: URL.createObjectURL(file), download: `${name.value.trim() || "SC Edge look"}.json` });
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 5000);
    };
    const file = el("input", { type: "file", accept: "application/json,.json", hidden: true, onchange: async () => {
      const f = file.files[0];
      file.value = "";
      if (!f) return;
      let look;
      try { look = JSON.parse(await f.text()); } catch { app.toast("That file is not a look."); return; }
      await did({ do: "take", look }, "The look is on. What you had is kept as \"before\".");
    } });
    const show = (all) => list.replaceChildren(...(all.length ? all.map((n) => el("div", { className: "row check" }, el("i", { className: "lamp", "aria-hidden": "true" }), el("div", { className: "name" }, el("b", {}, n === "before" ? "What you had before" : n)),
      el("div", { className: "extra" }, el("button", { onclick: () => did({ do: "wear", name: n }, "The look is on.") }, "Put on"), el("button", { onclick: () => did({ do: "forget", name: n }, "Deleted.") }, "Delete")))) : [el("p", { className: "help" }, "None kept yet.")]));
    show(await app.call("looks"));
    return el("section", { className: "wide" }, el("h3", {}, "Your looks"), el("p", { className: "help" }, "How the HUD looks, in one: designs, finish, size, colours, pictures. What it warns you of, and where its parts stand, stays as you have it."),
      el("div", { className: "bar" }, name, el("button", { onclick: () => (name.value.trim() ? did({ do: "keep", name: name.value.trim() }, "Kept.") : name.focus()) }, "Keep what I have now"), el("button", { onclick: give }, "Save as a file"), el("button", { onclick: () => file.click() }, "Take from a file"), file), list);
  }

  if (app.classic) {
    const picture = el("img", { className: "preview", alt: "Preview of the HUD", src: address() });
    const again = () => (picture.src = address());
    redraw.push(again);
    const chosen = () => JSON.stringify(["design", "detail", "finish", "curve"].map((k) => app.value(`hud.${k}`)));
    let was = chosen();
    app.on("state", () => { const now = chosen(); if (now !== was) { was = now; again(); } });
    const pick = el("select", { "aria-label": "Situation", onchange: () => { shown = pick.value; again(); } }, CASES.map(([v, n]) => el("option", { value: v, selected: v === shown }, n)));
    root.append(el("section", {}, el("h3", {}, "Preview"), el("div", { className: "bar" }, pick), picture, size()), tiles(), colours(), pictures());
    return;
  }

  // ---- the preview: large, or at the size it has on the screen ----
  const DRAWN = 1.5;
  const canvas = el("canvas", { role: "img", "aria-label": "Preview of the HUD" });
  const zoom = app.choices("Size of the preview", ["large", "real-size"], real ? "real-size" : "large", (v) => { real = v === "real-size"; fit(); });
  const note = el("span", { className: "hint" });
  const stage = el("div", { className: "preview" }, canvas, el("div", { className: "real" }, note, zoom.box));
  const fit = () => {
    const room = stage.clientWidth - 48, high = stage.clientHeight - 84;
    if (room <= 0 || canvas.width < 2) return;
    const wanted = (canvas.width / DRAWN) * (h.file.scale ?? h.scale);
    const most = Math.min(room, (high / canvas.height) * canvas.width, canvas.width);
    const w = real ? Math.min(wanted, room) : most;
    canvas.style.width = `${w}px`;
    note.textContent = real && w < wanted - 1 ? `Too wide for this window: shown at ${Math.round((w / wanted) * 100)}%` : "";
  };
  new ResizeObserver(fit).observe(stage);
  let turn = 0;
  const paint = async () => {
    const mine = ++turn;
    const next = document.createElement("canvas");
    await cropped(address(`&scale=${DRAWN}&design=${app.value("hud.design")}&detail=${app.value("hud.detail")}`), next).catch(() => {});
    if (mine !== turn) return;
    if (!app.still() && canvas.width > 1) canvas.animate([{ opacity: .2, transform: "translateY(6px)" }, { opacity: 1, transform: "none" }], { duration: 220, easing: "ease-out" });
    [canvas.width, canvas.height] = [next.width, next.height];
    canvas.getContext("2d").drawImage(next, 0, 0);
    stage.className = `preview on-${shown}`;
    fit();
  };

  /** Picture choices for one setting: each option as the HUD itself would look. */
  function pictured(c) {
    const id = `${page.id}.${c.key}`;
    const thumbs = {};
    const more = (o) => (c.key === "design" ? `&design=${o}&detail=${app.value("hud.detail")}` : c.key === "finish" ? `&design=${app.value("hud.design")}&finish=${o}` : `&design=compact&detail=${o}`);
    const card = (o) => { thumbs[o] = el("canvas", { width: 1, height: 1 }); return [el("span", { className: "thumb" }, thumbs[o]), el("b", {}, app.said(o)), el("small", {}, HINTS[c.key === "design" ? o : `${c.key}-${o}`] ?? "")]; };
    const pick = async (o) => { app.state().values[id].value = o; paint(); await app.set(id, o); };
    const group = app.choices(c.label, c.options, app.value(id), pick, card);
    const back = reset(c.label, () => app.reset(id));
    const box = el("div", { className: "row pictured" }, el("div", { className: "name" }, el("b", {}, c.label), c.help && el("small", {}, c.help), back), group.box);
    const draw = () => c.options.forEach((o) => cropped(address(more(o)), thumbs[o]).catch(() => {}));
    const show = () => { group.show(app.value(id)); const on = app.state().values[id]?.changed; box.classList.toggle("changed", on === true); back.hidden = !on; };
    show();
    draw();
    app.on("state", show);
    redraw.push(draw);
    return box;
  }

  const cases = el("div", { className: "situations" });
  const again = () => app.keepFocus(() => redraw.forEach((fn) => fn()));
  const bar = () => cases.replaceChildren(...CASES.map(([v, n]) => el("button", { className: "chip", "aria-pressed": String(v === shown), "data-f": `case-${v}`, onclick: () => { shown = v; again(); } }, n)),
    ...(shown === "ship" ? [el("span", { className: "hint" }, "Ship from"), ...SHIPS.map(([v, n]) => el("button", { className: "chip", "aria-pressed": String(v === ship), "data-f": `ship-${v}`, onclick: () => { ship = v; again(); } }, n))] : []));
  bar();
  // A new size is looked at as it will be.
  let sized = h.file.scale;
  redraw.push(bar, () => { if (h.file.scale !== sized) { sized = h.file.scale; real = true; zoom.show("real-size"); fit(); } else paint(); });
  const look = () => JSON.stringify(["design", "detail", "status", "finish", "curve"].map((k) => app.value(`hud.${k}`)));
  let was = look();
  app.on("state", () => { const now = look(); if (now !== was) { was = now; paint(); } });

  // The designs by picture; whatever else the page's file has, as rows.
  const byPicture = ["design", "finish", "detail"];
  const all = page.section.flatMap((s) => s.control);
  const rest = page.section.map((s) => ({ ...s, control: s.control.filter((c) => !byPicture.includes(c.key)) })).filter((s) => s.control.length);
  root.append(el("section", { className: "wide look" }, cases, stage, size(), byPicture.map((k) => all.find((c) => c.key === k)).filter(Boolean).map(pictured)),
    el("div", { className: "sections" }, rest.map((s) => app.section(page, s)), colours()), await wardrobe(), tiles(), pictures(), ...page.table.map((t) => app.grid(page, t)));
  await paint();
}
