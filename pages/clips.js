// Record, save and find your clips.
export const whole = true;

export default async function (root, app, page) {
  const { el } = app;
  const status = () => app.status(page.id) ?? {};
  const command = (name, row) => app.command(page.id, name, row);
  const lamp = el("i", { className: "lamp", "aria-hidden": "true" }), now = el("b"), said = el("small", {}, "");
  const record = el("button", { onclick: () => command("record") }), save = el("button", { onclick: () => command("save") }, "Save the last 30 seconds");
  const bar = el("div", { className: "row check" }, lamp, el("div", { className: "name" }, now, said), el("div", { className: "extra" }, record, save, el("button", { onclick: () => command("open") }, "Open the folder")));
  const list = el("div");
  let drawn = "";
  const show = () => {
    const s = status();
    bar.dataset.state = s.now === "recording" ? "bad" : s.now === "keeping" ? "good" : "off";
    now.textContent = s.now === "recording" ? s.mark ?? "Recording" : s.now === "keeping" ? "The last 30 seconds are ready" : "Not filming";
    said.textContent = s.said ?? s.folder ?? "";
    record.textContent = s.now === "recording" ? "End the recording" : "Record";
    record.classList.toggle("on", s.now === "recording");
    save.disabled = s.now !== "keeping";
    const files = s.files ?? [], next = JSON.stringify(files);
    if (next === drawn) return;
    drawn = next;
    list.replaceChildren(...(files.length ? files.map((f) => el("div", { className: "row check" }, el("i", { className: "lamp" }), el("div", { className: "name" }, el("b", {}, f.name.replace(/\.mp4$/, "")), el("small", {}, `${f.mb} MB${f.presses ? ", with your presses" : ""}`)),
      el("div", { className: "extra" }, el("button", { onclick: () => command("play", f.name) }, "Play"), el("button", { onclick: () => command("show", f.name) }, "Show in folder"))))
      : [el("p", { className: "help" }, "No clips yet.")]));
  };
  show();
  app.on("state", show);
  root.append(el("section", { className: "wide" }, el("h3", {}, "Clips"), bar));
  if (!app.classic) root.append(el("div", { className: "sections" }, page.section.map((s) => app.section(page, s))));
  root.append(el("section", { className: "wide" }, el("h3", {}, "Your newest clips"), list));
}
