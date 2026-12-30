// Haptics: the strengths as dials, everything else as rows, and beside them every feel the app can play by itself.
export const whole = true;

export default async function (root, app, page) {
  const { el } = app;
  const feels = await app.call("feels");
  const groups = [...new Set(feels.map((f) => f.group))];
  const now = el("b", {});
  const buttons = feels.map((f) => [f.name, el("button", { onclick: () => play(f.name) }, f.name)]);
  const show = (name) => {
    for (const [n, b] of buttons) b.classList.toggle("on", n === name);
    now.textContent = name ? `Playing: ${name}` : "";
  };
  /** Only one thing plays at a time, so a dial's wave ends with it. */
  const quiet = () => document.querySelectorAll(".dial.playing .test").forEach((b) => b.dispatchEvent(new Event("end")));
  const play = (name) => app.command("haptics", name).then(() => { quiet(); show(name); });
  const stop = el("button", { onclick: () => app.command("haptics", "stop").then(() => { quiet(); show(null); }) }, "Stop");
  const list = (name) => el("section", { className: "try" }, el("h3", {}, "What can you feel"),
    el("p", { className: "help" }, "Press one, then hold the controller and pull R2 (L2 aims). It plays for 10 seconds; your buttons stay as they are."),
    el("div", { className: "bar" }, stop, now),
    groups.map((g) => el(name, app.classic ? {} : { open: g === groups[0] }, el(app.classic ? "p" : "summary", { className: "help" }, g),
      el("div", { className: "chips" }, buttons.filter((_, i) => feels[i].group === g).map((b) => b[1])))));
  const playing = () => show(app.status("haptics")?.trying ?? null);
  playing();
  app.on("state", playing);
  if (app.classic) { root.append(list("div")); return; }

  // What Learn last said, under its own buttons.
  const learned = el("p", { className: "help said", role: "status" });
  const learn = () => (learned.textContent = app.status("haptics")?.learned ?? "");
  learn();
  app.on("state", learn);
  const all = page.section.map((s) => {
    const box = app.section(page, s);
    if (s.control.some((c) => c.key === "learn_start")) box.append(learned);
    return box;
  });
  const wide = all.filter((s) => s.classList.contains("wide"));
  root.append(el("div", { className: "beside" }, el("div", {}, wide, el("div", { className: "sections" }, all.filter((s) => !wide.includes(s))), page.table.map((t) => app.grid(page, t))), el("div", {}, list("details"))));
}
