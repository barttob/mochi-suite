// The mochi on their plate, the videos, and the tiling to try. Without this the page still says everything.

const $ = (id) => document.getElementById(id);
const calm = matchMedia("(prefers-reduced-motion: reduce)");
const clamp = (value, low, high) => Math.min(high, Math.max(low, value));

/* ---- Three soft bodies: they fall in, squash, and can be thrown ---- */

const GRAVITY = 2900;
const hero = document.querySelector(".hero");
const plate = $("plate");
const bodies = [...plate.children].map((el, i) => ({
  el, i, w: 0, h: 0, x: 0, y: 0, vx: 0, vy: 0,
  tilt: 0, spin: 0,
  // How flat it is, and how fast that changes: a spring that each knock pushes.
  flat: 0, flatter: 0,
  held: null,
}));
let size = { w: 0, h: 0 };
let running = false;
let seen = true;
let still = 0;
let last = 0;

function measure() {
  const before = size;
  size = { w: plate.clientWidth, h: plate.clientHeight };
  const text = document.querySelector(".intro").getBoundingClientRect().bottom - plate.getBoundingClientRect().top;
  // They stand below the words, name tags included.
  const room = Math.max(90, size.h - text - 62);
  const w = Math.min(size.w * (size.w < 620 ? 0.29 : 0.25), room * 1.12, 560);
  hero.style.setProperty("--w", `${w}px`);
  for (const b of bodies) {
    const box = b.el.querySelector("svg").viewBox.baseVal;
    b.w = w;
    b.h = (w * box.height) / box.width;
    if (before.w) b.x *= size.w / before.w;
    b.y = Math.min(b.y, size.h - b.h / 2);
  }
  wake();
}

function knock(b, speed) {
  b.flatter += clamp(speed / 170, 0, 7);
}

function step(dt) {
  for (const b of bodies) {
    if (b.held) {
      // Follows the hand, a little late.
      b.vx = (b.held.x - b.x) * 16;
      b.vy = (b.held.y - b.y) * 16;
    } else {
      b.vy += GRAVITY * dt;
      b.vx *= Math.exp(-0.5 * dt);
    }
    b.x += b.vx * dt;
    b.y += b.vy * dt;
    const floor = size.h - b.h / 2;
    if (b.y > floor) {
      if (b.vy > 90) knock(b, b.vy);
      b.y = floor;
      b.vy = b.vy > 260 ? -b.vy * 0.34 : 0;
      b.vx *= Math.exp(-7 * dt);
    }
    const wall = clamp(b.x, b.w / 2, size.w - b.w / 2);
    if (wall !== b.x) {
      b.x = wall;
      b.vx *= -0.55;
    }
    const lean = clamp(b.vx / 60, -22, 22) * (b.held || b.y < floor - 2 ? 1 : 0.35);
    b.spin += ((lean - b.tilt) * 130 - b.spin * 13) * dt;
    b.tilt += b.spin * dt;
    b.flatter += (-b.flat * 420 - b.flatter * 11) * dt;
    b.flat = clamp(b.flat + b.flatter * dt, -0.22, 0.34);
  }
  for (let i = 0; i < bodies.length; i++) {
    for (let j = i + 1; j < bodies.length; j++) collide(bodies[i], bodies[j]);
  }
}

function collide(a, b) {
  let dx = b.x - a.x;
  const dy = b.y - a.y;
  const far = Math.hypot(dx, dy) || 1;
  const near = (a.w + b.w) * 0.51;
  if (far >= near) return;
  // One straight on top of another has to roll off.
  if (Math.abs(dx) < 2) dx = a.i < b.i ? 2 : -2;
  const nx = dx / far;
  const ny = dy / far;
  const share = a.held ? 0 : b.held ? 1 : 0.5;
  const over = near - far;
  a.x -= nx * over * share;
  a.y -= ny * over * share;
  b.x += nx * over * (1 - share);
  b.y += ny * over * (1 - share);
  const speed = (a.vx - b.vx) * nx + (a.vy - b.vy) * ny;
  if (speed <= 0) return;
  const push = speed * 1.35;
  if (!a.held) (a.vx -= nx * push * share, a.vy -= ny * push * share);
  if (!b.held) (b.vx += nx * push * (1 - share), b.vy += ny * push * (1 - share));
  if (speed > 120) (knock(a, speed * 0.6), knock(b, speed * 0.6));
}

function draw() {
  for (const b of bodies) {
    const x = b.x - b.w / 2;
    const y = b.y - b.h / 2;
    b.el.style.transform = `translate(${x}px, ${y}px) rotate(${b.tilt}deg) scale(${1 + b.flat * 0.7}, ${1 - b.flat})`;
  }
}

function frame(now) {
  if (!running) return;
  let left = Math.min(0.05, (now - last) / 1000);
  last = now;
  for (; left > 0; left -= 1 / 240) step(Math.min(left, 1 / 240));
  draw();
  const moves = (b) => b.held || Math.hypot(b.vx, b.vy) > 14 || Math.abs(b.flatter) > 0.03 || Math.abs(b.flat) > 0.004 || Math.abs(b.spin) > 1;
  still = bodies.some(moves) ? 0 : still + 1;
  // Asleep it costs nothing.
  if (still > 20 || !seen) running = false;
  else requestAnimationFrame(frame);
}

function wake() {
  still = 0;
  if (running || !seen) return;
  running = true;
  last = performance.now();
  requestAnimationFrame(frame);
}

function setOut() {
  hero.classList.add("thrown");
  measure();
  bodies.forEach((b, i) => {
    b.x = size.w * [0.17, 0.5, 0.83][i];
    b.y = calm.matches ? size.h - b.h / 2 : -b.h * (0.7 + i * 0.75);
    b.vx = calm.matches ? 0 : [90, -60, -110][i];
  });
  draw();
  if (calm.matches) return;
  for (const b of bodies) letHold(b);
  new IntersectionObserver(([entry]) => {
    seen = entry.isIntersecting;
    if (seen) wake();
  }).observe(hero);
  wake();
}

function letHold(b) {
  let from = null;
  let dragged = false;
  const at = (event) => {
    const box = plate.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  };
  b.el.addEventListener("pointerenter", (event) => {
    if (event.pointerType !== "mouse" || b.held) return;
    b.flatter += 2.6;
    wake();
  });
  b.el.addEventListener("pointerdown", (event) => {
    if (event.button) return;
    const p = at(event);
    from = { ...p, dx: b.x - p.x, dy: b.y - p.y };
    dragged = false;
    b.flatter += 2.2;
    wake();
  });
  b.el.addEventListener("pointermove", (event) => {
    if (!from) return;
    const p = at(event);
    if (!dragged && Math.hypot(p.x - from.x, p.y - from.y) < 6) return;
    if (!dragged) {
      dragged = true;
      b.el.setPointerCapture(event.pointerId);
      b.el.classList.add("held");
    }
    b.held = { x: p.x + from.dx, y: Math.min(p.y + from.dy, size.h - b.h / 2) };
    wake();
  });
  const letGo = () => {
    from = null;
    b.held = null;
    b.el.classList.remove("held");
    b.vx = clamp(b.vx, -2600, 2600);
    b.vy = clamp(b.vy, -2200, 2600);
    wake();
  };
  b.el.addEventListener("pointerup", letGo);
  b.el.addEventListener("pointercancel", letGo);
  b.el.addEventListener("click", (event) => {
    // Let go after a throw is no click on the link.
    if (dragged) event.preventDefault();
    dragged = false;
  });
}

/* They look at the pointer. */
if (!calm.matches) {
  const faces = [...plate.querySelectorAll(".face")];
  hero.addEventListener("pointermove", (event) => {
    if (event.pointerType !== "mouse") return;
    for (const face of faces) {
      const box = face.closest("svg").getBoundingClientRect();
      const dx = event.clientX - (box.left + box.width / 2);
      const dy = event.clientY - (box.top + box.height / 2);
      const far = Math.hypot(dx, dy) || 1;
      const reach = Math.min(1, far / 300) * 13;
      face.style.translate = `${(dx / far) * reach}px ${(dy / far) * reach * 0.8}px`;
    }
  });
}

/* Sizes depend on the headline's font. */
document.fonts.ready.then(() => {
  setOut();
  new ResizeObserver(() => {
    if (plate.clientWidth === size.w && plate.clientHeight === size.h) return;
    measure();
    if (calm.matches) {
      for (const b of bodies) b.y = size.h - b.h / 2;
      draw();
    }
  }).observe(plate);
});

/* ---- Videos: they play while they are in sight, unless paused ---- */

// Phones, upright or on their side, get videos of half the size.
const phone = matchMedia("(max-width: 700px), (max-height: 500px)").matches;
const file = (name) => `videos/${name}${phone ? "-small" : ""}.mp4`;
$("part-video").src = file("bar");
$("files-video").src = file("files-look");

for (const video of document.querySelectorAll("video")) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "pause";
  // The browser's own controls are for when this script does not run.
  video.controls = false;
  video.after(button);
  let wanted = !calm.matches;
  let near = false;
  const update = () => {
    if (wanted && near) video.play().catch(() => {});
    else video.pause();
    button.setAttribute("aria-label", wanted ? "Pause the video" : "Play the video");
    button.classList.toggle("paused", !wanted);
  };
  button.addEventListener("click", () => {
    wanted = !wanted;
    update();
  });
  // Another one was chosen.
  video.addEventListener("emptied", update);
  new IntersectionObserver(([entry]) => {
    near = entry.isIntersecting;
    update();
  }, { threshold: 0.2 }).observe(video);
  update();
}

function chooser(holder, video, choices, label, chosen) {
  const buttons = choices.map((choice) => {
    const button = document.createElement("button");
    button.type = "button";
    button.append(...label(choice));
    button.addEventListener("click", () => {
      if (button.getAttribute("aria-pressed") === "true") return;
      buttons.forEach((other) => other.setAttribute("aria-pressed", other === button));
      video.poster = `videos/${choice.file}.webp`;
      video.src = file(choice.file);
      video.setAttribute("aria-label", choice.shows);
      chosen?.(choice);
    });
    return button;
  });
  buttons.forEach((button, i) => button.setAttribute("aria-pressed", i === 0));
  holder.append(...buttons);
}

const PARTS = [
  { name: "Bar", file: "bar", shows: "Weather, a to-do list, the Blob and quick settings open from the Bar",
    about: "The Bar sits where the taskbar was, with your apps, tray icons and small widgets called Bits. Use Tiles as well, and its workspaces are there too." },
  { name: "Blob", file: "blob", shows: "The Blob shows a message, a song and a login code, then opens its media and Home tabs",
    about: "The Blob is an island for music, calendar, timers, clipboard and files. It rests as a small pill and peeks when something happens." },
  { name: "Pop", file: "pop", shows: "Pop opens, finds files and apps for a word, then works out a sum",
    about: "Pop opens with Alt+Space. It finds apps, files, bookmarks and settings, and works out sums, units and time zones." },
  { name: "Box", file: "box", shows: "Box opens with pinned apps, then a folder of them, then all apps",
    about: "Box is the Start menu: pinned apps in groups and folders, recent files and power. Start typing in it and Pop takes over." },
  { name: "Flip", file: "flip", shows: "Flip lists the open windows, filters them, then shows them as icons",
    about: "Flip is Alt+Tab, across screens and virtual desktops. Keep Alt held and type to filter." },
  { name: "Snap", file: "snap", shows: "A window is dragged over zones and fills the one it is dropped in",
    about: "Hold Shift while you drag a window, and Snap offers zones to drop it in. Each screen can have its own, and an upright one is divided from top to bottom." },
  { name: "Puff", file: "puff", shows: "Pop-ups for volume, brightness, charging, headphones, Caps Lock and the microphone, one after the other",
    about: "Puff shows volume, brightness, battery and devices, quietly, and never takes a click from you." },
  { name: "Tune", file: "tune", shows: "The settings window goes through its look, effects, flavours and shortcuts",
    about: "Tune has every setting, with search and undo, and five flavours to begin with. Files and Tiles take their colours from here too." },
];
chooser($("parts"), $("part-video"), PARTS, (part) => [part.name], (part) => { $("part-about").textContent = part.about; });

const FILES = [
  { keys: ["Space"], text: "Look without opening", file: "files-look", shows: "A photo shown over the list, then the folder as a grid with a preview beside it" },
  { keys: ["Ctrl", "Shift", "S"], text: "Two folders side by side", file: "files-two", shows: "Two folders side by side, then folders in columns" },
  { keys: ["F2"], text: "Rename many at once", file: "files-many", shows: "Several pictures are chosen, and every new name is shown before they are renamed" },
  { keys: ["Ctrl", "F"], text: "Find what you have twice", file: "files-twice", shows: "Files that are there more than once are found, and all but one of each is chosen" },
  { keys: ["Ctrl", "K"], text: "Everything it can do", file: "files-actions", shows: "The list of actions opens and is searched" },
];
chooser($("keys"), $("files-video"), FILES, ({ keys, text }) => {
  const caps = document.createElement("span");
  caps.append(...keys.flatMap((key, i) => {
    const cap = document.createElement("kbd");
    cap.textContent = key;
    return i ? [" ", cap] : [cap];
  }));
  return [caps, text];
});

/* ---- Tiling, with the rules of Mochi Tiles' own layouts ---- */

const desk = $("desk");
const MOST = 9;
const GAP = () => (desk.clientWidth < 620 ? 8 : 14);
const windows = new Map();
// Dwindle keeps a tree: a window's number, or two halves.
let tree = null;
let order = [];
let active = 0;
let count = 0;
let layout = "dwindle";

const half = (room, wide, first) => {
  const gap = GAP();
  const w = wide ? (room.w - gap) / 2 : room.w;
  const h = wide ? room.h : (room.h - gap) / 2;
  return { x: room.x + (first || !wide ? 0 : w + gap), y: room.y + (first || wide ? 0 : h + gap), w, h };
};

const LAYOUTS = {
  dwindle(room, places, node = tree) {
    if (node === null) return;
    if (typeof node === "number") return void places.set(node, room);
    const wide = room.w >= room.h;
    LAYOUTS.dwindle(half(room, wide, true), places, node[0]);
    LAYOUTS.dwindle(half(room, wide, false), places, node[1]);
  },
  master(room, places) {
    if (order.length < 2) return void order.forEach((id) => places.set(id, room));
    places.set(order[0], half(room, true, true));
    const side = half(room, true, false);
    const h = (side.h - GAP() * (order.length - 2)) / (order.length - 1);
    order.slice(1).forEach((id, i) => places.set(id, { ...side, y: side.y + i * (h + GAP()), h }));
  },
  scrolling(room, places) {
    const w = order.length < 2 ? room.w : (room.w - GAP()) / 2;
    const first = clamp(order.indexOf(active) - 1, 0, Math.max(0, order.length - 2));
    order.forEach((id, i) => places.set(id, { ...room, w, x: (i - first) * (w + GAP()), away: i < first || i > first + 1 }));
  },
  monocle(room, places) {
    order.forEach((id) => places.set(id, { ...room, away: id !== active }));
  },
};

const add = (node, beside, id) =>
  node === null ? id : node === beside ? [node, id] : typeof node === "number" ? node : node.map((part) => add(part, beside, id));

function without(node, id) {
  if (node === id) return null;
  if (typeof node === "number" || node === null) return node;
  const [a, b] = node.map((part) => without(part, id));
  return a === null ? b : b === null ? a : [a, b];
}

function arrange() {
  const places = new Map();
  LAYOUTS[layout]({ x: 0, y: 0, w: desk.clientWidth, h: desk.clientHeight }, places);
  for (const [id, el] of windows) {
    const { x, y, w, h, away } = places.get(id);
    el.style.transform = `translate(${x}px, ${y}px)`;
    el.style.width = `${w}px`;
    el.style.height = `${h}px`;
    el.style.opacity = away ? 0 : "";
    el.inert = Boolean(away);
    el.setAttribute("aria-pressed", id === active);
  }
  $("open").disabled = windows.size >= MOST;
  $("close").disabled = windows.size === 0;
  desk.querySelector(".none")?.remove();
  if (windows.size === 0) {
    const none = document.createElement("p");
    none.className = "none";
    none.textContent = "An empty workspace. Peaceful.";
    desk.append(none);
  }
}

const say = (text) => { $("desk-news").textContent = text; };
const many = () => `${windows.size} ${windows.size === 1 ? "window" : "windows"}`;

function openWindow() {
  if (windows.size >= MOST) return;
  const id = ++count;
  const beside = windows.get(active);
  const el = document.createElement("button");
  el.type = "button";
  el.className = "tile new";
  el.setAttribute("aria-label", `Window ${id}`);
  const face = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  face.setAttribute("viewBox", "88 135 178 60");
  face.setAttribute("aria-hidden", "true");
  face.append(plate.querySelector(".calm").cloneNode(true));
  el.append(face);
  el.addEventListener("click", () => {
    active = id;
    arrange();
  });
  // It grows out of the window it shares with.
  if (beside) {
    for (const what of ["transform", "width", "height"]) el.style[what] = beside.style[what];
  } else {
    Object.assign(el.style, { width: `${desk.clientWidth}px`, height: `${desk.clientHeight}px` });
  }
  desk.append(el);
  windows.set(id, el);
  tree = add(tree, active, id);
  order.splice(order.indexOf(active) + 1, 0, id);
  active = id;
  el.getBoundingClientRect();
  el.classList.remove("new");
  arrange();
}

function closeWindow() {
  const el = windows.get(active);
  if (!el) return;
  const at = order.indexOf(active);
  windows.delete(active);
  tree = without(tree, active);
  order.splice(at, 1);
  active = order[Math.max(0, at - 1)] ?? 0;
  el.inert = true;
  el.style.opacity = 0;
  setTimeout(() => el.remove(), 220);
  arrange();
}

$("open").addEventListener("click", () => { openWindow(); say(`Opened. ${many()}.`); });
$("close").addEventListener("click", () => { closeWindow(); say(`Closed. ${many()}.`); });
for (const name of Object.keys(LAYOUTS)) {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = name[0].toUpperCase() + name.slice(1);
  button.setAttribute("aria-pressed", name === layout);
  button.addEventListener("click", () => {
    layout = name;
    for (const other of $("layouts").children) other.setAttribute("aria-pressed", other === button);
    arrange();
  });
  $("layouts").append(button);
}
for (let i = 0; i < 4; i++) openWindow();
new ResizeObserver(arrange).observe(desk);
