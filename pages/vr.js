// Under the settings: whether your eyes are tracked, and what the eye check found for the game's own eye cursor.
export default async function (root, app, page) {
  const { el } = app;
  const box = el("section", { className: "wide" });
  let drawn = "";
  const show = () => {
    const s = app.status(page.id) ?? {}, off = (s.game ?? []).some((l) => !l.endsWith(" 0"));
    const next = JSON.stringify([s.eyes, s.live, s.game]);
    if (next === drawn) return;
    drawn = next;
    box.hidden = !s.eyes && !off;
    const row = (state, name, small) => {
      const r = el("div", { className: "row check" }, el("i", { className: "lamp", "aria-hidden": "true" }), el("div", { className: "name" }, el("b", {}, name), el("small", {}, small)));
      r.dataset.state = state;
      return r;
    };
    const rows = [];
    if (s.eyes) rows.push(row(s.live ? "good" : "off", `Eye tracking: ${s.eyes}`, s.live ? "SteamVR tells where you look." : "Put the headset on. If it stays like this, switch eye tracking off and on again in your headset's software."));
    if (off) rows.push(row("off", "For the game's own eye cursor", "Open the game's console with the key left of 1 and type these one by one. If the cursor gets worse, turn the signs round."), ...s.game.map((l) => el("div", { className: "row" }, el("div", { className: "name" }, el("code", {}, l)))));
    box.replaceChildren(el("h3", {}, "Your eyes"), ...rows);
  };
  show();
  app.on("state", show);
  root.append(box);
}
