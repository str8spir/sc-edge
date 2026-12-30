// The DualSense Edge as a drawing of our own, and each button's sign. Shared by the pages that show buttons.
import { svg, el } from "/ui/app.js";

const FACE = {
  triangle: "M0-9 L9 7 H-9Z",
  circle: "M-8.5 0a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0-17 0",
  cross: "M-7-7L7 7M7-7L-7 7",
  square: "M-7.5-7.5H7.5V7.5H-7.5Z",
};
/** A microphone, around its middle. */
const MIC = "M0-5.5a1.7 1.7 0 0 1 1.7 1.7v2.8a1.7 1.7 0 0 1-3.4 0v-2.8A1.7 1.7 0 0 1 0-5.5ZM-4-1a4 4 0 0 0 8 0M0 3v2.3";
const ARROW = { up: 0, right: 90, down: 180, left: 270 };
/** What is written on a button that has a word rather than a sign. */
const WORD = { l1: "L1", l2: "L2", r1: "R1", r2: "R2", l3: "L3", r3: "R3", ps: "PS", "fn-left": "Fn", "fn-right": "Fn", "back-left": "BL", "back-right": "BR" };

/** A button's sign, as big as the text beside it. */
export function sign(name) {
  const icon = (...kids) => svg("svg", { class: `sign sign-${name}`, viewBox: "0 0 24 24", "aria-hidden": "true" }, ...kids);
  if (FACE[name]) return icon(svg("circle", { class: "plate", cx: 12, cy: 12, r: 11 }), svg("path", { class: "mark", d: FACE[name], transform: "translate(12 12) scale(.68)" }));
  if (name in ARROW) {
    return icon(svg("path", { class: "plate", d: "M8.5 1.5h7v7h7v7h-7v7h-7v-7h-7v-7h7z" }), svg("path", { class: "lit", d: "M8.5 1.5h7v6.5l-3.5 4-3.5-4z", transform: `rotate(${ARROW[name]} 12 12)` }));
  }
  if (/^[lr]s-/.test(name)) {
    return icon(svg("circle", { class: "plate", cx: 12, cy: 12, r: 11 }), svg("circle", { class: "mark", cx: 12, cy: 12, r: 5 }), svg("path", { class: "lit", d: "M12 1.5l3.5 4.5h-7z", transform: `rotate(${ARROW[name.slice(3)]} 12 12)` }));
  }
  if (name === "touchpad") return icon(svg("path", { class: "plate", d: "M2 5h20l-2 14H4z" }), svg("path", { class: "mark", d: "M8 12h8" }));
  if (name === "mute") return icon(svg("rect", { class: "plate", x: 1, y: 5, width: 22, height: 14, rx: 7 }), svg("path", { class: "mark", d: MIC, transform: "translate(12 12)" }));
  if (name === "options") return icon(svg("rect", { class: "plate", x: 5, y: 1, width: 14, height: 22, rx: 7 }), svg("path", { class: "mark", d: "M9 8.5h6M9 12h6M9 15.5h6" }));
  if (name === "create") return icon(svg("rect", { class: "plate", x: 5, y: 1, width: 14, height: 22, rx: 7 }), svg("path", { class: "mark", d: "M12 15.5V10M9 14l-1-4.5M15 14l1-4.5" }));
  return icon(svg("rect", { class: "plate", x: 1, y: 4, width: 22, height: 16, rx: name.startsWith("fn") ? 8 : name.startsWith("back") ? 2 : 5 }), svg("text", { class: "word", x: 12, y: 16, "text-anchor": "middle" }, WORD[name] ?? "?"));
}

/** Signs for a combination, with a plus between two buttons. */
export const signs = (buttons) => el("span", { className: "signs" }, buttons.split("+").flatMap((b, i) => [i > 0 && el("i", {}, "+"), sign(b)]));

/** The other half of a shape: the drawing is made from its left side. */
const W = 800;
const mirror = (d) => d.replace(/(-?[\d.]+) (-?[\d.]+)/g, (_, x, y) => `${W - x} ${y}`);

const LEFT = "M400 84L286 84C262 84 254 73 228 72C182 70 142 76 122 100C96 132 74 212 57 300C43 372 30 446 44 512C54 556 88 572 120 556C152 540 170 494 190 452C205 420 222 404 252 402L400 402";
/** From the bottom's middle back up the right side. */
const RIGHT = "L548 402C578 404 595 420 610 452C630 494 648 540 680 556C712 572 746 556 756 512C770 446 757 372 743 300C726 212 704 132 678 100C658 76 618 70 572 72C546 73 538 84 514 84Z";
const DARK = "M400 236L306 236C284 236 262 246 246 264C222 292 214 332 205 372C199 400 192 428 185 463L190 452C205 420 222 404 252 402L548 402C578 404 595 420 610 452L615 463C608 428 601 400 595 372C586 332 578 292 554 264C538 246 516 236 494 236Z";

/** Where each button's line ends: at its edge, so that no sign is covered. */
export const SPOT = {
  l2: [136, 48], l1: [121, 92], create: [249, 129], up: [163, 172], left: [130, 206], right: [206, 219], down: [163, 240],
  l3: [250, 362], "fn-left": [258, 408], "back-left": [145, 468], touchpad: [400, 90], mute: [388, 371], ps: [413, 328],
};
for (const [l, r] of [["l2", "r2"], ["l1", "r1"], ["create", "options"], ["l3", "r3"], ["fn-left", "fn-right"], ["back-left", "back-right"]]) SPOT[r] = [W - SPOT[l][0], SPOT[l][1]];
Object.assign(SPOT, { triangle: [643, 153], circle: [689, 206], square: [595, 221], cross: [639, 265] });

/** The pad. `keys` holds each button's group, to light it up. */
export function pad(pick) {
  const keys = {};
  const key = (name, ...kids) => {
    keys[name] = svg("g", { class: "key", "data-b": name, onclick: () => pick(name), onpointerenter: () => keys[name].dispatchEvent(new CustomEvent("near", { bubbles: true, detail: name })) }, ...kids);
    return keys[name];
  };
  const both = (l, r, d, cls = "cap") => [key(l, svg("path", { class: cls, d })), key(r, svg("path", { class: cls, d: mirror(d) }))];
  const word = (x, y, t, cls = "word") => svg("text", { class: cls, x, y, "text-anchor": "middle" }, t);

  const shoulders = both("l2", "r2", "M120 78C124 34 158 14 214 20C236 23 244 34 246 60C204 48 154 54 120 78Z").concat(both("l1", "r1", "M112 104C122 68 164 54 226 58C246 59 252 64 258 80L252 100L120 116Z"));
  [["l2", 176, 42], ["r2", 624, 42]].forEach(([k, x, y]) => keys[k].append(word(x, y, k.toUpperCase())));

  const arm = "M163 193V162Q163 156 169 156H183Q189 156 189 162V193L176 206Z";
  const cross = Object.entries(ARROW).map(([name, turn]) => key(name, svg("path", { class: "cap", d: arm, transform: `rotate(${turn} 176 206)` }), svg("path", { class: "mark fill", d: "M176 164l5 8h-10z", transform: `rotate(${turn} 176 206)` })));

  const faces = [["triangle", 624, 162], ["circle", 668, 206], ["square", 580, 206], ["cross", 624, 250]].map(([name, x, y]) =>
    key(name, svg("circle", { class: "cap", cx: x, cy: y, r: 21 }), svg("path", { class: `mark face-${name}`, d: FACE[name], transform: `translate(${x} ${y}) scale(1.05)` })));

  const sticks = [["l3", 288], ["r3", 512]].map(([name, x]) => key(name,
    svg("circle", { class: "well", cx: x, cy: 324, r: 53 }), svg("circle", { class: "cap", cx: x, cy: 324, r: 41 }), svg("circle", { class: "knurl", cx: x, cy: 324, r: 38 }),
    svg("circle", { class: "dish", cx: x, cy: 324, r: 28 }), word(x, 330, name.toUpperCase(), "word soft")));

  const fn = [["fn-left", 288], ["fn-right", 512]].map(([name, x]) => key(name,
    svg("path", { class: "cap", d: `M${x - 34} 392H${x + 34}L${x + 27} 416Q${x + 25} 421 ${x + 19} 421H${x - 19}Q${x - 25} 421 ${x - 27} 416Z` }), word(x, 412, "Fn")));

  const paddle = "M250 372C206 388 168 420 142 470C136 482 146 492 156 482C184 450 214 424 256 404Z";
  const back = both("back-left", "back-right", paddle, "cap ghost");

  const dots = [];
  for (let y = 0; y < 3; y++) for (let x = -5 + y; x <= 5 - y; x++) dots.push(svg("circle", { cx: 400 + x * 10, cy: 254 + y * 9, r: 1.7 }));

  const tone = (id, x2, y2, ...stops) => svg("linearGradient", { id, x1: 0, y1: 0, x2, y2 }, stops.map(([at, cls]) => svg("stop", { offset: at, class: cls })));
  const node = svg("svg", { class: "pad", viewBox: "20 6 760 566", role: "img", "aria-label": "Drawing of the controller" },
    svg("defs", {}, tone("shell", 0, 1, [0, "shell-a"], [1, "shell-b"]), tone("deck", 0, 1, [0, "deck-a"], [1, "deck-b"])),
    shoulders,
    svg("path", { class: "shell", d: LEFT + RIGHT }), svg("path", { class: "deck", d: DARK }),
    svg("path", { class: "seam", d: "M238 90C224 150 226 200 246 264M562 90C576 150 574 200 554 264" }),
    key("touchpad", svg("path", { class: "cap", d: "M298 90H502Q517 90 515 104L502 208Q500 222 486 222H314Q300 222 298 208L285 104Q283 90 298 90Z" }), svg("path", { class: "grain", d: "M306 112H494M308 134H492M311 156H489M314 178H486M316 200H484" })),
    svg("path", { class: "strip", d: "M276 92L291 212Q293 226 304 231M524 92L509 212Q507 226 496 231" }),
    key("create", svg("rect", { class: "cap", x: 249, y: 108, width: 17, height: 38, rx: 8.5, transform: "rotate(-7 258 128)" }), svg("path", { class: "mark", d: "M257 132v-9M252 130l-1.5-6M262 130l1.5-6", transform: "rotate(-7 258 128)" })),
    key("options", svg("rect", { class: "cap", x: 534, y: 108, width: 17, height: 38, rx: 8.5, transform: "rotate(7 542 128)" }), svg("path", { class: "mark", d: "M538 121h9M538 127h9M538 133h9", transform: "rotate(7 542 128)" })),
    svg("circle", { class: "well", cx: 176, cy: 206, r: 62 }), cross, svg("circle", { class: "well", cx: 624, cy: 206, r: 76 }), faces,
    svg("g", { class: "holes" }, dots), sticks,
    key("ps", svg("circle", { class: "cap", cx: 400, cy: 316, r: 17 }), word(400, 321, "PS")),
    key("mute", svg("rect", { class: "cap", x: 377, y: 354, width: 46, height: 18, rx: 9 }), svg("path", { class: "mark thin", d: MIC, transform: "translate(400 363) scale(1.15)" })),
    fn, back);
  return { node, keys };
}
