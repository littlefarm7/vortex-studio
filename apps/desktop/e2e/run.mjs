// Teste ponta a ponta: controla o aplicativo real (janela, IPC, SQLite e disco).
// Requer Linux ou Windows, `cargo install tauri-driver` e o driver do WebView
// (no Linux, WebKitWebDriver). Usa uma pasta pessoal temporária.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "../../..");
const exe = process.platform === "win32" ? ".exe" : "";
const application = join(process.env.CARGO_TARGET_DIR ?? join(root, "target"), "debug", `vortex-studio${exe}`);
const shots = process.env.E2E_SCREENSHOTS;
if (shots) mkdirSync(shots, { recursive: true });

const home = mkdtempSync(join(tmpdir(), "vortex-e2e-"));
const env = { ...process.env, HOME: home, USERPROFILE: home, APPDATA: join(home, "AppData") };
for (const k of Object.keys(env)) if (k.startsWith("XDG_") && k !== "XDG_RUNTIME_DIR") delete env[k];
const driver = spawn("tauri-driver", [], { env, stdio: "ignore" });
driver.on("error", (e) => { console.error(`tauri-driver não iniciou: ${e.message}`); process.exit(1); });

const base = "http://127.0.0.1:4444";
let session;

async function wd(method, path, body) {
  const res = await fetch(base + path, { method, body: body && JSON.stringify(body) });
  const { value } = await res.json();
  if (!res.ok) throw new Error(`${path}: ${value?.message}`);
  return value;
}
async function until(what, fn, ms = 10_000) {
  const end = Date.now() + ms;
  for (;;) {
    let last;
    try { const v = await fn(); if (v) return v; } catch (e) { last = e; }
    if (Date.now() > end) throw new Error(`tempo esgotado: ${what}${last ? ` (${last.message})` : ""}`);
    await new Promise((r) => setTimeout(r, 100));
  }
}
const js = (script, ...args) => wd("POST", `/session/${session}/execute/sync`, { script, args });
const find = async (xpath) =>
  Object.values(await wd("POST", `/session/${session}/element`, { using: "xpath", value: xpath }))[0];
const click = (xpath) => until(xpath, async () => {
  await wd("POST", `/session/${session}/element/${await find(xpath)}/click`, {});
  return true;
});
const type = async (xpath, text) =>
  wd("POST", `/session/${session}/element/${await until(xpath, () => find(xpath))}/value`, { text });
const button = (text, scope = "") => `${scope}//button[normalize-space()="${text}"]`;
const area = (text) => `//nav[contains(@class,"areas")]//button[starts-with(normalize-space(),"${text}")]`;
const field = (text) => `//label[starts-with(normalize-space(),"${text}")]//*[self::input or self::textarea]`;
const sees = (text) => until(`ver "${text}"`, () => js("return document.querySelector('main').innerText.includes(arguments[0])", text));
const invoke = (cmd, args) => wd("POST", `/session/${session}/execute/async`, {
  script: "const [c, a, done] = arguments; window.__TAURI_INTERNALS__.invoke(c, a).then((ok) => done({ ok }), (err) => done({ err }));",
  args: [cmd, args],
});
async function shot(name) {
  if (!shots) return;
  // O texto entra na página antes de a janela ser desenhada.
  await new Promise((r) => setTimeout(r, 400));
  writeFileSync(join(shots, `${name}.png`), Buffer.from(await wd("GET", `/session/${session}/screenshot`), "base64"));
}
async function start() {
  const value = await until("abrir o aplicativo", () => wd("POST", "/session", {
    capabilities: { alwaysMatch: { browserName: "wry", "tauri:options": { application } } },
  }), 20_000);
  session = value.sessionId;
}
const stop = () => wd("DELETE", `/session/${session}`);

try {
  await start();
  await sees("Crie seu primeiro canal");
  await shot("01-inicio");

  await click(button("Novo canal", "//main"));
  await type(field("Nome"), "Geopolítica Oculta");
  await type(field("Nicho"), "Geopolítica e documentários");
  await type(field("Público-alvo"), "Jovens e adultos");
  await click(field("YouTube"));
  await click(field("TikTok"));
  await type(field("Estilo audiovisual"), "Documentário cinematográfico com mapas animados");
  await shot("02-novo-canal");
  await click(button("Criar canal"));
  await sees("Pasta disponível");
  await shot("03-canal");

  const [ch] = (await invoke("list_channels")).ok;
  const dir = ch.dir_path;
  assert.ok(dir.startsWith(home) && dir.endsWith("Geopolitica-Oculta"), dir);
  assert.equal(JSON.parse(readFileSync(join(dir, "Identity/identity.json"), "utf8")).niche, "Geopolítica e documentários");
  assert.deepEqual(ch.platforms, ["YouTube", "TikTok"]);
  console.log("ok: canal criado no banco e no disco");

  await click(area("Produção"));
  await type(field("Título"), "A nova rota do Ártico");
  await click(button("Criar vídeo"));
  await sees("Projects/Video-001");
  await type(field("Título"), "O estreito em 60 segundos");
  await click(field("9:16"));
  await click(button("Criar vídeo"));
  await sees("Projects/Video-002");
  assert.ok(existsSync(join(dir, "Projects/Video-002/final")));
  await shot("04-producao");
  console.log("ok: vídeos com pastas próprias nas duas proporções");

  const second = await invoke("create_channel", { identity: { name: "Arquivo Sombrio", niche: "Mistérios" }, parent: join(home, "HD Externo") });
  assert.ok(second.ok.dir_path.startsWith(join(home, "HD Externo")));
  const denied = await invoke("create_project", { channelId: "../../x", title: "x", format: "16:9" });
  assert.equal(denied.err.code, "not_found");
  console.log("ok: canal em outro disco e id inválido recusado");

  await stop();
  await start();
  await sees("Geopolítica Oculta");
  await sees("002");
  await shot("05-visao-geral");
  console.log("ok: dados mantidos após reabrir");

  const moved = join(home, "movido");
  renameSync(dir, moved);
  await click(button("Geopolítica Oculta", '//nav[@aria-label="Canais"]'));
  await js("window.dispatchEvent(new Event('focus'))");
  await sees("Pasta não encontrada");
  await shot("06-pasta-ausente");
  assert.equal((await invoke("relocate_channel", { id: ch.id, dir: second.ok.dir_path })).err.code, "folder_mismatch");
  assert.equal((await invoke("relocate_channel", { id: ch.id, dir: moved })).ok.folder_status, "available");
  await click(button("Verificar de novo"));
  await sees("Pasta disponível");
  console.log("ok: pasta movida é detectada e relocalizada");

  await click(area("Histórico"));
  await sees("Pasta localizada em");
  await sees("Vídeo 002 criado");
  await shot("07-historico");
  await click(area("Engenharia reversa"));
  await sees("Ainda não disponível");
  await shot("08-area-prevista");
  await click(button("Ferramentas"));
  await sees("Encontrado");
  await shot("09-ferramentas");
  await click(button("Configurações"));
  await sees("vortex.db");
  await shot("10-configuracoes");
  console.log("ok: histórico, ferramentas e configurações");
  await stop();
  console.log("Teste ponta a ponta concluído.");
} catch (e) {
  console.error(e);
  await shot("falha").catch(() => {});
  await stop().catch(() => {});
  process.exitCode = 1;
} finally {
  driver.kill();
  rmSync(home, { recursive: true, force: true });
}
