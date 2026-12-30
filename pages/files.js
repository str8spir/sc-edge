// The voice files: what is there, and a button to fetch what is not. On the Start and the Voice page.
const SETS = [["commands", "Voice commands", "Vosk, 56 MB. Say a command with Mute + R1."], ["dictation", "Typing by voice", "Parakeet by NVIDIA, 680 MB. Speak into the pad's keyboard, or to the AI helper."], ["aloud", "Answers read aloud", "Supertonic 3 by Supertone, 163 MB. Reads the AI helper's answers and chat replies to you."]];

export function files(app) {
  const { el } = app;
  const box = el("section", {}, el("h3", {}, "Voice files"), el("p", { className: "help" }, "Free speech recognisers and a voice. They run on this PC; what you say never leaves it."));
  for (const [id, name, words] of SETS) {
    const lamp = el("i", { className: "lamp", "aria-hidden": "true" }), said = el("small", {}, words);
    const bar = el("progress", { max: 1, value: 0, "aria-label": `${name}: download` });
    const get = el("button", { onclick: () => app.command("app", id).then(() => { get.disabled = true; app.toast(`${name}: the download starts.`); }) }, "Download");
    const row = el("div", { className: "row check" }, lamp, el("div", { className: "name" }, el("b", {}, name), said), el("div", { className: "extra" }, bar, get));
    const show = () => {
      const s = app.status("start")?.voice?.[id] ?? {};
      const [done, all] = s.way ?? [0, 0];
      row.dataset.state = s.there ? "good" : s.way ? "wait" : s.failed ? "bad" : "off";
      said.textContent = s.there ? "Ready." : s.way ? `${Math.round(done / 1e6)} of ${Math.round(all / 1e6)} MB` : s.failed ?? words;
      bar.hidden = !s.way;
      if (all) bar.value = done / all;
      get.hidden = s.there === true || Boolean(s.way);
      get.disabled = false;
    };
    show();
    app.on("state", show);
    box.append(row);
  }
  return box;
}

export default (root, app) => root.append(files(app));
