// The address of the phone panel, as text and as a code to scan.
const NS = "http://www.w3.org/2000/svg";

/** Dark squares on white, with the empty edge that cameras need. */
function code(rows) {
  const n = rows.length + 8;
  const s = document.createElementNS(NS, "svg");
  s.setAttribute("viewBox", `0 0 ${n} ${n}`);
  s.setAttribute("role", "img");
  s.setAttribute("aria-label", "Code with the address of the phone panel");
  s.setAttribute("shape-rendering", "crispEdges");
  const part = (d, colour) => { const p = document.createElementNS(NS, "path"); p.setAttribute("d", d); p.setAttribute("fill", colour); s.append(p); };
  part(`M0 0h${n}v${n}h-${n}z`, "#fff");
  part(rows.flatMap((r, y) => [...r].map((v, x) => (v === "1" ? `M${x + 4} ${y + 4}h1v1h-1z` : ""))).join(""), "#000");
  return s;
}

export default function (root, app, page) {
  const { el } = app;
  const lamp = el("i", { className: "lamp", "aria-hidden": "true" }), now = el("b"), word = el("small");
  const square = el("div", { className: "scan" }), address = el("input", { type: "text", readOnly: true, "aria-label": "Address of the phone panel", onfocus: () => address.select() });
  const bar = el("div", { className: "row check" }, lamp, el("div", { className: "name" }, now, word));
  const way = el("div", { className: "scanning" }, square, el("div", {}, el("p", { className: "help" }, "The address holds a key. Give it only to devices of yours: whoever has it and is in your home network can press these buttons."), address));
  let drawn = "";
  const show = () => {
    const s = app.status(page.id) ?? {};
    bar.dataset.state = s.seen ? "good" : s.on ? "wait" : "off";
    now.textContent = s.seen ? "A phone is connected" : s.on ? "Waiting for a phone" : "Switched off";
    word.textContent = s.on || app.value("phone.on") ? s.word ?? "" : "Switch it on to get its address.";
    way.hidden = !s.address;
    if (drawn === (s.address ?? "")) return;
    drawn = s.address ?? "";
    address.value = drawn;
    square.replaceChildren(...(s.code ? [code(s.code)] : []));
  };
  show();
  app.on("state", show);
  root.append(el("section", { className: "wide" }, el("h3", {}, "On your phone"), bar, way));
}
