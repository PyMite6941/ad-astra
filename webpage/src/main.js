// Starts the Rust app (compiled to WebAssembly by scripts/build-web.sh) and runs
// the small "Files" panel. All simulation and drawing happen in Rust; this file
// only downloads it, shows progress, and moves files in and out of the browser.

const STORAGE_ROOT = "/ad-astra"; // must match data_dir() in src/app/mod.rs
const EXPORTS = `${STORAGE_ROOT}/exports/`;
const DESIGNS = `${STORAGE_ROOT}/designs/`;
const MAX_UPLOAD = 4 * 1024 * 1024; // localStorage holds about 5 MB in total

const $ = (id) => document.getElementById(id);

function showProblem(text) {
  $("loading").hidden = true;
  $("problem-text").textContent = text;
  $("problem").hidden = false;
}

function hasWebGL2() {
  try {
    return !!document.createElement("canvas").getContext("webgl2");
  } catch {
    return false;
  }
}

// Download the .wasm ourselves so the progress bar can show real progress.
async function fetchWithProgress(url) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
  const total = Number(res.headers.get("content-length")) || 0;
  if (!res.body || !total) return res.arrayBuffer();
  const reader = res.body.getReader();
  const chunks = [];
  let got = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    got += value.length;
    $("loading-bar").value = got / total;
    $("loading-text").textContent = `Downloading… ${(got / 1e6).toFixed(1)} / ${(total / 1e6).toFixed(1)} MB`;
  }
  const out = new Uint8Array(got);
  let at = 0;
  for (const c of chunks) {
    out.set(c, at);
    at += c.length;
  }
  return out.buffer;
}

async function start() {
  if (!hasWebGL2()) {
    showProblem("This browser or device has WebGL 2 turned off or unsupported. Try a current Chrome, Edge, Firefox or Safari.");
    return;
  }
  try {
    // public/pkg is made by wasm-bindgen; @vite-ignore leaves the path alone.
    const wasm = await import(/* @vite-ignore */ "/pkg/ad-astra.js");
    const bytes = await fetchWithProgress("/pkg/ad-astra_bg.wasm");
    $("loading-text").textContent = "Starting…";
    $("loading-bar").removeAttribute("value"); // indeterminate while shaders compile
    // Hide the loading screen once Bevy has drawn into the canvas.
    const ready = new ResizeObserver(() => {
      $("loading").hidden = true;
      $("bevy").focus();
      ready.disconnect();
      if (!localStorage.getItem(TUTORIAL_SEEN)) openTutorial();
    });
    setTimeout(() => ready.observe($("bevy")), 0);
    await wasm.default({ module_or_path: bytes });
  } catch (e) {
    // winit leaves its event loop by throwing this on purpose; it is not an error.
    if (String(e).includes("Using exceptions for control flow")) return;
    console.error(e);
    showProblem(`It stopped while loading: ${e?.message ?? e}`);
  }
}

// ---------------------------------------------------------------- Files panel

function keys(prefix) {
  const out = [];
  for (let i = 0; i < localStorage.length; i++) {
    const k = localStorage.key(i);
    if (k?.startsWith(prefix) && !k.slice(prefix.length).includes("/")) out.push(k);
  }
  return out.sort();
}

function download(name, text) {
  const url = URL.createObjectURL(new Blob([text], { type: "application/json" }));
  const a = Object.assign(document.createElement("a"), { href: url, download: name });
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function refreshFiles() {
  const list = $("export-list");
  list.replaceChildren();
  const files = keys(EXPORTS);
  if (!files.length) {
    const li = document.createElement("li");
    li.textContent = "None yet. Export from the app first (F6).";
    list.append(li);
  }
  for (const k of files) {
    const name = k.slice(EXPORTS.length);
    const li = document.createElement("li");
    li.textContent = `${name} (${Math.ceil((localStorage.getItem(k)?.length ?? 0) / 1024)} KB)`;
    const dl = Object.assign(document.createElement("button"), { type: "button", textContent: "Download" });
    dl.onclick = () => download(name, localStorage.getItem(k) ?? "");
    const rm = Object.assign(document.createElement("button"), { type: "button", textContent: "Delete" });
    rm.onclick = () => {
      localStorage.removeItem(k);
      refreshFiles();
    };
    li.append(dl, rm);
    list.append(li);
  }
}

// Only letters, digits, "-", "_" and "." in names, so a file can't pick its own key.
function safeName(name) {
  return name.replace(/[^A-Za-z0-9._-]/g, "_").replace(/^\.+/, "_").slice(0, 120);
}

async function upload(file) {
  const msg = $("files-msg");
  if (file.size > MAX_UPLOAD) {
    msg.textContent = "That file is over 4 MB, more than a browser can store. Use the desktop app for it.";
    return;
  }
  const text = await file.text();
  let data;
  try {
    data = JSON.parse(text);
  } catch {
    msg.textContent = "That isn't a JSON file.";
    return;
  }
  // The app checks the contents properly when it imports; this only picks the folder.
  const isBundle = data?.format === "ad-astra-bundle" || text.includes('"ad-astra-bundle"');
  let name = safeName(file.name);
  if (isBundle && !name.endsWith(".astra.json")) name = name.replace(/\.json$/, "") + ".astra.json";
  const key = (isBundle ? EXPORTS : DESIGNS) + name;
  try {
    localStorage.setItem(key, text);
  } catch {
    msg.textContent = "Browser storage is full. Delete some exports first.";
    return;
  }
  msg.textContent = isBundle
    ? `Added ${name}. In the app open Export / import (F6) and click it under Import.`
    : `Added ${name} to your designs. In the Builder, open it from Load.`;
  refreshFiles();
}

$("files-button").onclick = () => {
  $("files-msg").textContent = "";
  refreshFiles();
  $("files").showModal();
};
$("files").addEventListener("close", () => $("bevy").focus());

// ---------------------------------------------------------------- Tutorial
// Opens by itself on the first visit, once the app has started; after that,
// only from the button. The key sits outside the app's "/ad-astra" storage.
const TUTORIAL_SEEN = "ad-astra:tutorial-seen";
function openTutorial() {
  if (!$("tutorial").open) $("tutorial").showModal();
}
$("tutorial-button").onclick = openTutorial;
$("tutorial").addEventListener("close", () => {
  localStorage.setItem(TUTORIAL_SEEN, "1");
  $("bevy").focus();
});
$("upload").onchange = (e) => {
  const f = e.target.files?.[0];
  if (f) upload(f).finally(() => (e.target.value = ""));
};

start();
