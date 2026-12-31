// The panel beside you: asks the app for news, and sends one word for each press.
const key = location.hash.slice(1);
const at = (id) => document.getElementById(id);
const el = (tag, set = {}, ...children) => { const e = Object.assign(document.createElement(tag), set); e.append(...children); return e; };
let turn = null, wait = 500;

const ask = (path, more = {}) => fetch(path, { ...more, headers: { "X-Key": key }, cache: "no-store" });

function away(words) {
  document.body.classList.add("away");
  document.querySelector("header").classList.remove("bad");
  at("place").textContent = words;
}

function gauges(all) {
  const box = at("gauges");
  while (box.children.length > all.length) box.lastChild.remove();
  all.forEach(([name, percent, more], n) => {
    const row = box.children[n] ?? box.appendChild(el("div", { className: "gauge" }, el("span"), el("div", { className: "bar" }, el("i")), el("b", {}, el("small"), el("span"))));
    row.className = `gauge${percent < 10 ? " worst" : percent < 25 ? " low" : ""}`;
    row.children[0].textContent = name;
    row.children[1].firstChild.style.transform = `scaleX(${Math.max(0, Math.min(100, percent)) / 100})`;
    row.children[2].firstChild.textContent = more ?? "";
    row.children[2].lastChild.textContent = `${percent}%`;
  });
}

function buttons(all) {
  const box = at("buttons"), there = new Map([...box.children].map((b) => [b.dataset.id, b]));
  const now = all.map(({ id, name, on }) => {
    const b = there.get(id) ?? el("button", { type: "button", onclick: () => press(b) }, el("span"), el("small"));
    b.dataset.id = id;
    b.firstChild.textContent = name;
    b.lastChild.textContent = on === null ? "" : on ? "On" : "Off";
    if (on === null) b.removeAttribute("aria-pressed"); else b.setAttribute("aria-pressed", String(on));
    return b;
  });
  // Left alone while nothing moved, so that a finger going down does not lose its button.
  if (now.length !== box.children.length || now.some((b, n) => box.children[n] !== b)) box.replaceChildren(...now);
}

async function press(b) {
  navigator.vibrate?.(18);
  b.classList.add("sent");
  setTimeout(() => b.classList.remove("sent"), 160);
  const got = await ask("/press", { method: "POST", body: b.dataset.id }).catch(() => null);
  if (!got?.ok) away("Not sent: no connection to the app");
}

function show(s) {
  document.body.classList.remove("away");
  if (s.accent) document.documentElement.style.setProperty("--own", s.accent);
  const [bad, rest] = [true, false].map((b) => (s.notes ?? []).filter((n) => n[0] === b).map((n) => n[1]));
  document.querySelector("header").classList.toggle("bad", bad.length > 0);
  at("ship").textContent = bad.join(". ") || (s.title ?? "SC Edge");
  at("place").textContent = s.place ?? "The game is not running";
  gauges(s.gauges ?? []);
  at("numbers").replaceChildren(...(s.numbers ?? []).map(([name, value]) => el("div", { className: "number" }, el("span", { textContent: name }), el("b", { textContent: value }))));
  at("notes").replaceChildren(...rest.map((words) => el("p", { className: "note", textContent: words })));
  buttons(s.buttons ?? []);
}

async function follow() {
  for (;;) {
    try {
      const got = await ask(turn === null ? "/state" : `/state?seen=${turn}`);
      if (got.status === 403) { away(await got.text()); turn = null; await new Promise((r) => setTimeout(r, 5000)); continue; }
      const news = await got.json();
      turn = news.turn;
      show(news.state);
      wait = 500;
    } catch {
      away("No connection to the app");
      turn = null;
      await new Promise((r) => setTimeout(r, wait));
      wait = Math.min(wait * 2, 8000);
    }
    // Nobody needs more than a few a second.
    await new Promise((r) => setTimeout(r, document.hidden ? 1500 : 150));
  }
}
follow();
