// The first page: what works, what is missing and how to mend it.
import { files } from "./files.js";
export const whole = true;

const DRIVERS = [["ViGEmBus", "https://github.com/nefarius/ViGEmBus/releases"], ["HidHide", "https://github.com/nefarius/HidHide/releases"]];

export default async function (root, app) {
  const { el } = app;
  const now = () => app.status("start") ?? {};
  // A new copy opens a window of its own; this one is then a leftover.
  const again = async (name) => {
    await app.command("app", name);
    setTimeout(() => { window.close(); app.toast("SC Edge starts again in a new window. This one can be closed."); }, 400);
  };

  const line = (name, look) => {
    const words = el("small"), box = el("div", { className: "row check" }, el("i", { className: "lamp", "aria-hidden": "true" }), el("div", { className: "name" }, el("b", {}, name), words));
    const extra = el("div", { className: "extra" });
    box.append(extra);
    let was;
    const show = () => {
      const [state, text, make] = look(now());
      box.dataset.state = state;
      words.textContent = text;
      // Made once for each kind, so that nothing you type is lost.
      const kind = make?.name ?? "";
      if (kind !== was) { was = kind; extra.replaceChildren(...(make ? [make()].flat() : [])); }
    };
    show();
    app.on("state", show);
    return box;
  };

  const link = ([name, url]) => el("a", { className: "button", href: url, target: "_blank", rel: "noreferrer" }, `Get ${name}`);
  const drivers = () => [...DRIVERS.map(link), el("button", { onclick: () => again("restart") }, "Try again")];
  const phrase = () => {
    const input = el("input", { type: "password", autocomplete: "off", "aria-label": "Game Telemetry Passphrase", placeholder: "Paste the passphrase here" });
    const save = async () => { if (input.value.trim()) { await app.call("passphrase", { words: input.value }); input.value = ""; again("restart"); } };
    input.addEventListener("keydown", (e) => { if (e.key === "Enter") save(); });
    return el("div", { className: "phrase" }, el("p", { className: "help" }, "In the game: Options, Comms, FOIP, VR & Head Tracking. Set Game Telemetry to Yes, then click Game Telemetry Passphrase to copy it. It stays on this PC."),
      el("div", { className: "field" }, input, el("button", { onclick: save }, "Save")));
  };

  const ready = el("section", { className: "wide" }, el("h3", {}, "What works"),
    el("p", { className: "help" }, "Start SC Edge first and the game after it: the game takes hold of the controller as it starts."),
    line("Controller", (s) => s.pad ? ["good", s.pad] : ["wait", "Not found. Connect the DualSense Edge by cable or Bluetooth."]),
    line("Buttons", ({ demo, buttons: b = {} }) => {
      if (demo) return ["off", "Off during the feel test."];
      if (b.on) return ["good", "The game gets a virtual controller, and your real Edge is hidden from it."];
      if (b.why) return ["bad", `Off: ${b.why}.`, drivers];
      return b.wanted === false ? ["off", "Switched off on the General page: haptics and HUD only."] : ["wait", "Waits for the controller."];
    }),
    line("Game data", ({ demo, game: g = {} }) => {
      if (demo) return ["off", "Off during the feel test."];
      if (!g.key) return ["bad", "Missing: the HUD cannot follow what you do.", phrase];
      if (/refused/.test(g.says)) return ["bad", "The game refused the passphrase.", phrase];
      return [g.fits ? "good" : "wait", g.says ?? ""];
    }),
    line("What you hold", (s) => s.demo ? ["off", "Off during the feel test."] : s.log ? ["good", "Read from the game's own log."] : ["wait", "The game's log was not found yet. It is there once the game runs."]),
    line("Real shots and hits", ({ demo, dbox: d = {} }) => {
      if (demo) return ["off", "Off during the feel test."];
      if (d.wanted === false) return ["off", "The D-BOX feed is switched off on the General page. Shots are guessed."];
      if (!d.listens) return ["off", "No D-BOX certificate, so shots and hits are guessed. README.md says how to add one."];
      return d.fed ? ["good", "The game's D-BOX feed arrives."] : ["wait", "Listening. The feed comes once the game has started after this app."];
    }));

  const feel = el("button", { onclick: () => again("feels") }), told = el("p", { className: "help" });
  const test = el("button", { onclick: () => app.command("app", "test") }), testing = el("p", { className: "help" });
  const show = () => {
    const on = now().demo === true, tested = now().test;
    test.textContent = tested ? "End the test" : "Start a test";
    test.classList.toggle("on", Boolean(tested));
    test.disabled = on;
    testing.textContent = tested ? "Running. Mute + Cross held in the game: a screenshot and your voice."
      : "Writes down your presses and what the game got, to find out what went wrong. Mute + Cross held in the game starts it too, with a screenshot and your voice.";
    feel.textContent = on ? "End the feel test" : "Start the feel test";
    told.textContent = on ? "D-pad right and left: the next or the last feel. D-pad up and down: another group. Pull and hold R2 or L2 to feel a gun or a tool."
      : "Every feel one after the other, on the controller, without the game. The buttons do nothing in the game meanwhile.";
  };
  show();
  app.on("state", show);
  // The same switch as on the General page.
  const general = app.state().pages.find((p) => p.id === "general");
  const startup = general?.section.flatMap((s) => s.control).find((c) => c.key === "startup");
  const version = el("p", { className: "help" }, `SC Edge ${now().version ?? ""}. Made by players: not endorsed or supported by Cloud Imperium Games.`);
  root.append(ready, el("div", { className: "sections" }, files(app),
    el("section", {}, el("h3", {}, "Feel test"), told, el("div", { className: "bar" }, feel)),
    el("section", {}, el("h3", {}, "Test mode"), testing, el("div", { className: "bar" }, test)),
    el("section", {}, el("h3", {}, "This app"), version, startup && app.row(general, startup), el("div", { className: "bar" },
      el("button", { onclick: () => again("restart") }, "Start again"), el("button", { onclick: () => app.call("show", { what: "yours" }) }, "Open my folder")))));
}
