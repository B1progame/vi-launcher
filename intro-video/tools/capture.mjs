// Renders index.html frame by frame in headless Chrome and packs the frames into assets/intro_cinematic.zip.
// Run from anywhere: node intro-video/tools/capture.mjs            (all frames)
//                    node intro-video/tools/capture.mjs 1.2 4.4    (only these seconds, as PNGs for a look)
// Needs Node 22+ and Google Chrome (or set CHROME to another Chromium).
import { spawn } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const FPS = 30, SECONDS = 4.4, SCALE = 1280 / 1920;
const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const chrome = process.env.CHROME || "C:/Program Files/Google/Chrome/Application/chrome.exe";
const profile = mkdtempSync(join(tmpdir(), "intro-capture-"));
const stills = process.argv.slice(2).map(Number);

const proc = spawn(chrome, ["--headless=new", "--remote-debugging-port=0", `--user-data-dir=${profile}`, "--hide-scrollbars", "--window-size=1920,1080", "about:blank"]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
try {
  const portFile = join(profile, "DevToolsActivePort");
  for (let i = 0; i < 100 && !existsSync(portFile); i++) await sleep(100);
  await sleep(200);
  const port = readFileSync(portFile, "utf8").split("\n")[0];
  const page = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((x) => x.type === "page");
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => ws.addEventListener("open", r, { once: true }));
  let id = 0;
  const waiting = new Map();
  ws.addEventListener("message", (e) => {
    const m = JSON.parse(e.data);
    if (m.id) { waiting.get(m.id)(m); waiting.delete(m.id); }
  });
  const send = (method, params = {}) => new Promise((res, rej) => {
    waiting.set(++id, (m) => (m.error ? rej(new Error(m.error.message)) : res(m.result)));
    ws.send(JSON.stringify({ id, method, params }));
  });
  const run = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
  };
  await send("Emulation.setDeviceMetricsOverride", { width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false });
  await send("Page.navigate", { url: pathToFileURL(join(root, "index.html")).href });
  await sleep(1500);
  await run("window.ready");

  const shot = async (t, format) => {
    await run(`window.seek(${t})`);
    const r = await send("Page.captureScreenshot", { format, ...(format === "webp" ? { quality: 84 } : {}), clip: { x: 0, y: 0, width: 1920, height: 1080, scale: SCALE } });
    return Buffer.from(r.data, "base64");
  };

  if (stills.length) {
    mkdirSync(join(root, "renders"), { recursive: true });
    for (const t of stills) writeFileSync(join(root, "renders", `t${t.toFixed(2)}.png`), await shot(t, "png"));
  } else {
    const frames = [];
    for (let i = 0; i < Math.round(FPS * SECONDS); i++) frames.push([`${String(i).padStart(3, "0")}.webp`, await shot(i / FPS, "webp")]);
    writeFileSync(join(root, "..", "assets", "intro_cinematic.zip"), zip(frames));
    console.log(frames.length, "frames written");
  }
  ws.close();
} finally {
  proc.kill();
  await sleep(800);
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
}

// a minimal "stored" zip: WebP does not compress further
function zip(files) {
  const table = Array.from({ length: 256 }, (_, n) => { for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1; return n >>> 0; });
  const crc = (b) => { let c = 0xffffffff; for (const x of b) c = table[(c ^ x) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
  const parts = [], dir = [];
  let offset = 0;
  for (const [name, data] of files) {
    const n = Buffer.from(name), sum = crc(data);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0); local.writeUInt16LE(20, 4); local.writeUInt16LE(33, 12);
    local.writeUInt32LE(sum, 14); local.writeUInt32LE(data.length, 18); local.writeUInt32LE(data.length, 22); local.writeUInt16LE(n.length, 26);
    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50, 0); central.writeUInt16LE(20, 4); central.writeUInt16LE(20, 6); central.writeUInt16LE(33, 14);
    central.writeUInt32LE(sum, 16); central.writeUInt32LE(data.length, 20); central.writeUInt32LE(data.length, 24); central.writeUInt16LE(n.length, 28);
    central.writeUInt32LE(offset, 42);
    parts.push(local, n, data);
    dir.push(central, n);
    offset += 30 + n.length + data.length;
  }
  const size = dir.reduce((a, b) => a + b.length, 0);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0); end.writeUInt16LE(files.length, 8); end.writeUInt16LE(files.length, 10); end.writeUInt32LE(size, 12); end.writeUInt32LE(offset, 16);
  return Buffer.concat([...parts, ...dir, end]);
}
