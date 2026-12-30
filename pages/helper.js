// The talk with the AI, and the boxes for your API keys. Keys go to the app once and are never shown back.
export const whole = true;

export default async function (root, app, page) {
  const { el } = app;
  const status = () => app.status(page.id) ?? {};
  const command = (name, row) => app.command(page.id, name, row);

  const log = el("div", { role: "log", "aria-label": "Talk", style: "max-height:420px;overflow:auto;display:flex;flex-direction:column;gap:8px" });
  const box = el("textarea", { rows: 3, maxLength: 2000, placeholder: "Ask something. Enter sends, Shift+Enter makes a new line.", "aria-label": "Your question", style: "width:100%" });
  const withPicture = el("input", { type: "checkbox", checked: true });
  const pictureWords = el("span");
  const send = () => {
    const words = box.value.trim();
    if (!words || status().busy) return;
    command(withPicture.checked && status().picture ? "send-picture" : "send", words);
    box.value = "";
  };
  box.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(); }
  });
  const sendButton = el("button", { onclick: send }, "Send");
  const talk = el("section", { className: "wide" }, el("h3", {}, "Chat"), log, box,
    el("div", { className: "acts" }, el("label", {}, withPicture, " ", pictureWords), sendButton, el("button", { onclick: () => command("clear") }, "Clear")));

  const keys = el("section", {}, el("h3", {}, "Your API keys"),
    el("p", { className: "help" }, "Saved encrypted for your Windows account, in sc-user. A saved key is never shown again."),
    ...[["claude", "Claude"], ["chat-gpt", "ChatGPT"], ["gemini", "Gemini"], ["other", "Other AI (if it wants one)"]].map(([id, name]) => {
      const input = el("input", { type: "password", autocomplete: "off", "aria-label": `${name} key` });
      const mark = el("small");
      const save = el("button", { onclick: () => { const k = input.value.trim(); if (k) command("key", `${id} ${k}`); input.value = ""; } }, "Save");
      const forget = el("button", { onclick: () => command("key", id) }, "Forget");
      const show = () => { const has = status().keys?.[id] === true; mark.textContent = has ? "A key is saved" : "No key"; forget.hidden = !has; };
      show();
      app.on("state", show);
      return el("div", { className: "row" }, el("div", { className: "name" }, el("b", {}, name), mark), el("div", { className: "field" }, input), el("div", { className: "acts" }, save, forget));
    }));

  let drawn = "";
  const show = () => {
    const s = status();
    const turns = s.turns ?? [];
    pictureWords.textContent = s.picture ? `with the picture taken at ${new Date(s.picture * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}` : "no picture taken yet";
    withPicture.disabled = !s.picture;
    sendButton.disabled = s.busy === true;
    const now = JSON.stringify([turns, s.busy]);
    if (now === drawn) return;
    drawn = now;
    // As text only: what an AI says is never read as markup.
    log.replaceChildren(...turns.map((t) => el("div", { style: `white-space:pre-wrap;overflow-wrap:anywhere;${t.mine ? "opacity:.75" : ""}` }, el("b", {}, t.mine ? "You: " : "AI: "), t.text)),
      ...(s.busy ? [el("div", {}, "Thinking...")] : []));
    log.scrollTop = log.scrollHeight;
  };
  app.on("state", show);
  // The classic look draws the page's settings itself.
  if (app.classic) root.append(talk, keys);
  else {
    const [which, asking, models] = page.section.map((s) => app.section(page, s));
    root.append(talk, el("div", { className: "sections" }, which, asking, keys, models));
  }
  show();
}
