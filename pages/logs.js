// What the app writes down as it runs, live; the test mode; and a report to send when something is wrong.
export const whole = true;

export default async function (root, app) {
  const { el } = app;
  const show = (what) => app.call("show", { what });
  const log = el("div", { className: "log", role: "log", "aria-label": "Log", tabIndex: 0 });
  const find = el("input", { type: "text", placeholder: "Search", "aria-label": "Search in the log", oninput: () => { for (const l of log.children) fits(l); } });
  const file = el("p", { className: "help" });
  const fits = (l) => { l.hidden = !l.textContent.toLowerCase().includes(find.value.toLowerCase()); };
  let from = 0, busy = false;
  const more = async () => {
    if (busy) return;
    busy = true;
    try {
      const got = await app.call(`log?from=${from}`);
      from = got.next;
      file.textContent = `This run: ${got.file ?? ""}`;
      // Only a reader at the end is taken along to new lines.
      const end = log.scrollHeight - log.scrollTop - log.clientHeight < 30;
      for (const words of got.lines) {
        const l = el("div", { className: /WARNING|\bfault\b/i.test(words) ? "bad" : "" }, words);
        fits(l);
        log.append(l);
      }
      if (end && got.lines.length) log.scrollTop = log.scrollHeight;
    } finally { busy = false; }
  };
  app.on("state", more);

  const test = el("button", { onclick: () => app.command("app", "test") }), told = el("p", { className: "help" });
  const look = () => {
    const on = app.status("start")?.test;
    test.textContent = on ? "End the test" : "Start a test";
    test.classList.toggle("on", Boolean(on));
    told.textContent = on ? `Running. Everything goes into the folder test\\${on}.`
      : "Writes down your presses, what the game got and what the game reported, for finding out what went wrong. Mute + Cross held takes a screenshot and a voice note.";
  };
  look();
  app.on("state", look);
  const pack = el("button", { onclick: async () => { const r = await app.call("report", {}); app.toast(`Packed: ${r.file}`); } }, "Pack a report");
  root.append(
    el("div", { className: "sections" },
      el("section", {}, el("h3", {}, "Test mode"), told, el("div", { className: "bar" }, test, el("button", { onclick: () => show("tests") }, "Open the tests"))),
      el("section", {}, el("h3", {}, "Something is wrong?"), el("p", { className: "help" }, "Packs the last five logs and your settings into one zip and shows it. Your passphrase, keys and Windows name are left out."),
        el("div", { className: "bar" }, pack, el("button", { onclick: () => show("logs") }, "Open the logs")))),
    el("section", { className: "wide" }, el("div", { className: "head" }, el("h3", {}, "What the app is doing"), find), file, log));
  await more();
  log.scrollTop = log.scrollHeight;
  requestAnimationFrame(() => (log.scrollTop = log.scrollHeight));
}
