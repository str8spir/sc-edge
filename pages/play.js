// Under the commands: what the game last said to each one tried or used.
export default async function (root, app, page) {
  const { el } = app;
  const box = el("section", { className: "wide" });
  const show = () => {
    const said = Object.entries(app.status(page.id)?.answers ?? {}).sort((a, b) => a[0].localeCompare(b[0]));
    box.hidden = said.length === 0;
    box.replaceChildren(el("h3", {}, "What the game last said"), ...said.map(([name, word]) => el("div", { className: "row" }, el("div", { className: "name" }, el("b", {}, name)), el("div", { className: "field" }, word))));
  };
  show();
  app.on("state", show);
  root.append(box);
}
