// Your evenings in the game: what you flew, where to, how you came down, and what it brought.
export const whole = true;

const time = (s) => { const m = Math.round(s / 60); return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")}`; };
const far = (m) => (m >= 1e9 ? `${(m / 1e9).toFixed(1)} Gm` : m >= 1e6 ? `${(m / 1e6).toFixed(1)} Mm` : `${Math.round(m / 1000).toLocaleString()} km`);
const money = (n) => `${n > 0 ? "+" : ""}${Math.round(n).toLocaleString()} aUEC`;
const down = (v) => (v == null ? "" : `${v.toFixed(1)} m/s`);
const day = (at) => new Date(at * 1000).toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "long", year: "numeric" });
const clock = (at) => new Date(at * 1000).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
const many = (n, one, more = `${one}s`) => `${n} ${n === 1 ? one : more}`;

export default async function (root, app, page) {
  const { el } = app;
  const box = el("div");
  const cell = (v, number = true) => el("td", { className: number ? "number" : "" }, v);
  const table = (heads, rows, words = 1) => el("div", { className: "scroll" }, el("table", { className: "book" }, el("thead", {}, el("tr", {}, heads.map((h, n) => el("th", { className: n >= words ? "number" : "", scope: "col" }, h)))), el("tbody", {}, rows)));

  const draw = async () => {
    const all = await app.call("logbook"), on = app.value("ideas.logbook");
    const turn = el("button", { className: on ? "" : "on", onclick: () => app.set("ideas.logbook", !on) }, on ? "Stop keeping it" : "Keep a logbook");
    const head = el("section", { className: "wide" }, el("h3", {}, "Your logbook"), el("div", { className: "row check", "data-state": on ? "good" : "off" }, el("i", { className: "lamp", "aria-hidden": "true" }),
      el("div", { className: "name" }, el("b", {}, on ? "It is kept while you play" : "Switched off"), el("small", {}, "It stays on this PC, in the folder logbook of sc-user. Nobody is named in it.")), el("div", { className: "extra" }, turn)));
    if (!all.length) { box.replaceChildren(head, el("section", { className: "wide" }, el("p", { className: "help" }, on ? "Nothing yet: the first entry comes with your first flight." : "Nothing in it yet."))); return; }

    const ships = new Map();
    for (const e of all) for (const s of e.ships) {
      const t = ships.get(s.class) ?? { name: s.name, secs: 0, metres: 0, fastest: 0, landings: 0, softest: null, hardest: null, lost: 0, jumps: 0 };
      for (const k of ["secs", "metres", "landings", "lost"]) t[k] += s[k];
      t.fastest = Math.max(t.fastest, s.fastest);
      if (s.softest != null) t.softest = Math.min(t.softest ?? Infinity, s.softest);
      if (s.hardest != null) t.hardest = Math.max(t.hardest ?? 0, s.hardest);
      t.name = s.name;
      ships.set(s.class, t);
    }
    const sum = (f) => all.reduce((n, e) => n + f(e), 0), earned = (e) => (e.money ? e.money[1] - e.money[0] : 0);
    const flown = [...ships.values()].reduce((n, s) => n + s.secs, 0);
    const facts = [["Played", time(sum((e) => e.secs))], ["Flown", time(flown)], ["Quantum jumps", sum((e) => e.trips.length)], ["Landings", sum((e) => e.ships.reduce((n, s) => n + s.landings, 0))], ["Contracts", sum((e) => e.contracts)], ["Earned", money(sum(earned))]];
    const total = el("section", { className: "wide" }, el("h3", {}, `In all, ${many(all.length, "evening")}`), el("dl", { className: "facts" }, facts.map(([n, v]) => el("div", {}, el("dt", {}, n), el("dd", {}, String(v))))));
    const rows = [...ships.values()].sort((a, b) => b.secs - a.secs).map((s) => el("tr", {}, cell(s.name, false), cell(time(s.secs)), cell(far(s.metres)), cell(`${Math.round(s.fastest)} m/s`), cell(s.landings), cell(down(s.softest)), cell(down(s.hardest)), cell(s.lost || "")));
    const craft = el("section", { className: "wide" }, el("h3", {}, "Your ships"), table(["Ship", "Flown", "Distance", "Fastest", "Landings", "Softest", "Hardest", "Lost"], rows));

    const evenings = all.map((e) => {
      const what = [time(e.secs), e.ships.map((s) => s.name).join(", "), e.trips.length && many(e.trips.length, "jump"), e.contracts && many(e.contracts, "contract"), e.money && earned(e) !== 0 && money(earned(e))].filter(Boolean).join(", ");
      const trips = e.trips.map((t) => el("tr", {}, cell(clock(t.at), false), cell(t.from || "Open space", false), cell(t.cut ? `Stopped on the way${t.to ? ` to ${t.to}` : ""}` : t.to || "Unknown", false), cell(t.ship, false), cell(far(t.metres)), cell(`${Math.floor(t.secs / 60)}:${String(Math.round(t.secs % 60)).padStart(2, "0")}`), cell(`${(t.fuel * 100).toFixed(1)}%`)));
      const more = [e.deaths && many(e.deaths, "death"), e.failed && `${many(e.failed, "contract")} failed`].filter(Boolean).join(", ");
      let sure = false;
      const gone = el("button", { onclick: async () => { if (!sure) { sure = true; gone.textContent = "Really delete it"; return; } await app.call("logbook", { forget: e.id }); await draw(); } }, "Delete this evening");
      return el("details", {}, el("summary", {}, el("b", {}, day(e.at)), el("small", {}, ` ${what}`)), more && el("p", { className: "help" }, `${more}.`),
        trips.length ? table(["At", "From", "To", "Ship", "Distance", "Took", "Quantum fuel"], trips, 4) : el("p", { className: "help" }, "No quantum jumps."), el("div", { className: "bar" }, gone));
    });
    box.replaceChildren(head, total, craft, el("section", { className: "wide" }, el("h3", {}, "Evenings"), el("div", { className: "folds" }, evenings)));
  };
  await draw();
  let was = app.value("ideas.logbook");
  app.on("state", () => { const now = app.value("ideas.logbook"); if (now !== was) { was = now; draw().catch(() => {}); } });
  root.append(box);
}
