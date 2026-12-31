// Everything of yours: each change in plain words with a way back, then your files as they are on disk.
import { signs } from "/pages/pad.js";

export const whole = true;

export default async function (root, app) {
  const { el } = app;
  const files = el("div");
  const disk = async () => {
    const all = await app.call("changes");
    const fold = (f) => (app.classic ? el("section", {}, el("h3", {}, f.name), el("pre", {}, f.text)) : el("details", {}, el("summary", {}, el("b", {}, f.name)), el("pre", {}, f.text)));
    files.replaceChildren(...(all.length ? all.map(fold) : app.classic ? [el("section", {}, "You have not changed anything yet.")] : []));
    return all.length;
  };
  await disk();
  if (app.classic) { root.append(el("p", { className: "help" }, "Everything you have changed, as the app reads it. The files are in the sc-user folder; you can edit them by hand too."), files); return; }

  const said = (v) => (v === true ? "On" : v === false ? "Off" : v === "" ? "Empty" : Array.isArray(v) ? v.join(", ") || "None" : String(v));
  const list = el("div", { className: "sections" });
  const draw = async () => {
    const { pages, values, saved, status } = app.state();
    const [{ binds, my_timing, my_tuning }, hud] = await Promise.all([app.call("binds"), app.call("hud")]);
    const group = (title, rows) => rows.length > 0 && el("section", {}, el("h3", {}, title), rows);
    const line = (name, now, was, undo) => el("div", { className: "row changed" }, el("div", { className: "name" }, el("b", {}, name), was !== undefined && was !== null && el("small", {}, `Was: ${was}`)), el("div", { className: "field" }, now),
      el("div", { className: "acts" }, el("button", { className: "reset", onclick: () => undo().then(draw).then(disk) }, "Reset")));
    const settings = pages.map((p) => {
      const unit = (c, v) => (c.type === "choice" ? app.said(v) : `${said(v)}${c.unit ? ("%°".includes(c.unit) ? c.unit : ` ${c.unit}`) : ""}`);
      const own = p.section.flatMap((s) => s.control).filter((c) => values[`${p.id}.${c.key}`]?.changed).map((c) => { const v = values[`${p.id}.${c.key}`]; return line(c.label, unit(c, v.value), unit(c, v.default ?? ""), () => app.reset(`${p.id}.${c.key}`)); });
      const rows = p.table.flatMap((t) => Object.entries(saved[p.id]?.[t.key] ?? {}).flatMap(([r, cells]) => Object.entries(cells).map(([k, v]) => {
        const c = t.control.find((x) => x.key === k);
        return c && line(`${status[p.id]?.[t.rows]?.find((x) => x.id === r)?.name ?? r}: ${c.label.toLowerCase()}`, unit(c, v), unit(c, c.default ?? ""), () => app.setRow(p.id, t.key, r, k, null));
      }))).filter(Boolean);
      return group(p.title, [...own, ...rows]);
    });
    const how = { "": "", tap: "", hold: "Hold", x2: "Twice", "x2+": "Twice" };
    const buttons = binds.filter((b) => b.mine).map(({ row, was }) => line(el("span", { className: "combo" }, signs(row.b), how[row.how ?? ""], ` ${(row.in ?? ["everywhere"]).join(", ")}`), row.t || row.do, was ? was.t || was.do : null, () => app.call("bind", { row, reset: true })));
    const waits = [["timing", my_timing], ["tuning", my_tuning]].flatMap(([section, own]) => Object.entries(own ?? {}).map(([key, v]) => line(app.cap(key.replaceAll("_", " ")), said(v), null, () => app.call("tune", { section, key, value: null }))));
    const look = [
      hud.file.scale !== undefined && line("Size", `${Math.round(hud.file.scale * 100)}%`, `${Math.round(hud.scale * 100)}%`, () => app.call("hud", { key: "scale", value: null })),
      hud.file.hide !== undefined && line("Tiles not shown", said(hud.file.hide), said(hud.hidden), () => app.call("hud", { key: "hide", value: null })),
      ...["colours", "icons"].flatMap((key) => Object.entries(hud.file[key] ?? {}).map(([name, v]) => line(key === "icons" ? `Picture for "${name}"` : `Colour: ${name}`, v, null, () => app.call("hud", { key, name, value: null })))),
    ].filter(Boolean);
    const all = [group("Buttons", buttons), group("Fine tuning", waits), group("HUD look", look), ...settings].filter(Boolean);
    list.replaceChildren(...(all.length ? all : [el("section", {}, el("h3", {}, "Nothing changed yet"), el("p", { className: "help" }, "What you change on the other pages is listed here, each with a way back."))]));
  };
  await draw();
  let seen = app.state().revision;
  app.on("state", () => { if (app.state().revision !== seen) { seen = app.state().revision; draw().then(disk).catch(() => {}); } });
  root.append(list, el("section", { className: "wide" }, el("h3", {}, "Your files"), el("p", { className: "help" }, "Everything you have changed, as the app reads it. The files are in the sc-user folder; you can edit them by hand too."), files));
}
