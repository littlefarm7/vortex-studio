// Teste ponta a ponta: controla o aplicativo real (janela, IPC, SQLite e disco).
// No Linux, requer `cargo install tauri-driver` e o WebKitWebDriver, e usa uma pasta
// pessoal temporária. No Windows, requer o msedgedriver e só roda na integração contínua.
// E2E_VAULT=1 exige que o cofre do sistema funcione; E2E_SCREENSHOTS=pasta salva telas.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { createServer } from "node:http";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { phone } from "./phone.mjs";

const root = resolve(import.meta.dirname, "../../..");
const exe = process.platform === "win32" ? ".exe" : "";
const application = join(process.env.CARGO_TARGET_DIR ?? join(root, "target"), "debug", `vortex-studio${exe}`);
const shots = process.env.E2E_SCREENSHOTS;
if (shots) mkdirSync(shots, { recursive: true });

const home = mkdtempSync(join(tmpdir(), "vortex-e2e-"));
// O WebView do Windows não abre com o perfil trocado. Lá, o teste usa o perfil real e
// por isso só roda em uma máquina descartável.
const windows = process.platform === "win32";
if (windows && !process.env.CI) {
  console.error("No Windows, este teste usaria os seus canais. Ele só roda na integração contínua.");
  process.exit(1);
}
const env = windows ? { ...process.env } : { ...process.env, HOME: home, USERPROFILE: home, APPDATA: join(home, "AppData") };
for (const k of Object.keys(env)) if (k.startsWith("XDG_") && k !== "XDG_RUNTIME_DIR") delete env[k];
const startDriver = () => {
  // No Windows, o msedgedriver se conecta ao aplicativo já aberto, pela porta de
  // depuração definida em e2e/build-windows.mjs.
  const driver = windows
    ? spawn("msedgedriver", ["--port=4444"], { env, stdio: "ignore" })
    : spawn("tauri-driver", [], { env, stdio: "ignore" });
  driver.on("error", (e) => { console.error(`o controlador da janela não iniciou: ${e.message}`); process.exit(1); });
  return driver;
};

// Faz o papel do Ollama com respostas fixas: aqui se testa o aplicativo, não a IA.
const requests = [];
const muse = [];
const llm = createServer((req, res) => {
  let body = "";
  req.on("data", (c) => (body += c));
  req.on("end", async () => {
    const json = (v) => res.setHeader("content-type", "application/json").end(JSON.stringify(v));
    if (req.url === "/api/tags") return json({ models: [{ name: "modelo-teste" }] });
    if (req.url === "/api/ps") return json({ models: [{ name: "modelo-teste", context_length: 8192 }] });
    if (req.url.startsWith("/news")) {
      return json({ articles: [{ url: `http://127.0.0.1:${llmPort}/artigo`, title: "Gelo do Ártico recua", seendate: "20261220T000000Z", domain: "exemplo.org" }] });
    }
    if (req.url === "/artigo") {
      const p = "<p>O gelo do Ártico recuou, segundo este texto fictício escrito para o teste automático do aplicativo. Nenhum dado aqui é real.</p>";
      return res.setHeader("content-type", "text/html; charset=utf-8").end(`<html><head><title>Gelo do Ártico recua</title></head><body><article>${p.repeat(4)}</article></body></html>`);
    }
    if (req.url.startsWith("/muse/")) {
      assert.equal(req.headers.authorization, "Bearer teste");
      if (req.url === "/muse/models") return json({ data: [{ id: "muse-video-2.0" }] });
      if (req.url === "/muse/videos/v1/content") return res.setHeader("content-type", "video/mp4").end(readFileSync(join(home, "muse.mp4")));
      if (req.method === "POST") muse.push(JSON.parse(body));
      return json({ id: "v1", status: req.method === "POST" ? "queued" : "completed" });
    }
    const { messages } = JSON.parse(body);
    requests.push(messages);
    const last = messages.at(-1);
    const asked = messages.findLast((m) => m.role === "user").content;
    const prompt = typeof asked === "string" ? asked : asked.map((p) => p.text).join("");
    const chunk = (delta, finish_reason = null) =>
      res.write(`data: ${JSON.stringify({ id: "x", object: "chat.completion.chunk", model: "m", choices: [{ index: 0, delta, finish_reason }] })}\n\n`);
    res.setHeader("content-type", "text/event-stream");
    const tool = (name, args) => {
      chunk({ tool_calls: [{ index: 0, id: `c${requests.length}`, type: "function", function: { name, arguments: JSON.stringify(args) } }] });
      chunk({}, "tool_calls");
    };
    if (Array.isArray(last.content) && last.content.some((p) => p.type === "image_url")) {
      chunk({ content: "Quadro 1: fundo vermelho, sem texto." });
      chunk({}, "stop");
      return res.end("data: [DONE]\n\n");
    }
    const blueprint = prompt.includes("grave um Blueprint");
    if (prompt.includes("Faça um vídeo completo") && last.role !== "tool") {
      tool("generate_video", { name: "Quebra-gelo", prompt: "An icebreaker at dusk. No speech, no music.", format: "9:16", seconds: 4 });
    } else if (blueprint && last.role !== "tool") tool("study_references", {});
    else if (blueprint && JSON.stringify(last.content).includes("fundo vermelho")) {
      tool("save_blueprint", {
        title: "Cores chapadas", references: [1],
        interpretation: {
          summary: "Fundos de cor única.", signature: ["Vermelho em tela cheia"], feasibility: "Sim. O motor preenche o quadro.",
          elements: [{ name: "Fundo", place: "x 0, y 0, w 100, h 100", look: "#fe0000", motion: "" }], visual: { colors: "Uma cor por plano." },
          techniques: [{ name: "Fundo chapado", how: "Preencha o quadro com uma cor.", tools: ["Remotion"] }],
          do_not_copy: ["O padrão de teste"], unknowns: ["Trilha sonora"],
        },
      });
    } else if (last.role === "tool") {
      chunk({ content: "Tarefa encerrada." });
      chunk({}, "stop");
    } else if (prompt.includes("Produza o visual")) {
      const map = { type: "map", center: [60, 65], zoom: 2, to_zoom: 3, highlight: ["RUS", "NOR"], labels: true, routes: [[[30, 70], [100, 78], [180, 70]]] };
      const title = { type: "text", text: "QUEM CONTROLA A PASSAGEM?", x: 8, y: 30, w: 84, h: 30, size: 13, font: "display", align: "center", reveal: "words" };
      const cube = { type: "code", tech: "three", w: 40, h: 40, x: 30, y: 58, code: `const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(35, width / height, 0.1, 50);
camera.position.z = 6;
const sun = new THREE.DirectionalLight("#ffffff", 3);
sun.position.set(2, 3, 5);
scene.add(sun, new THREE.AmbientLight("#ffffff", 0.6));
const box = new THREE.Mesh(new THREE.RoundedBoxGeometry(2, 2, 2, 5, 0.2), new THREE.MeshStandardMaterial({ color: colors.accent }));
scene.add(box);
return (t) => { box.rotation.set(0.5, t, 0); renderer.render(scene, camera); };` };
      tool("save_production", { video: 3, scenes: [
        { number: 1, layers: [map] },
        { number: 2, transition: "wipe", layers: [{ type: "fill", color: "#0b0c0f", color2: "#3a0d10", angle: 160 }, cube, title] },
      ] });
    } else if (prompt.includes("Compare com o molde")) {
      tool("compare_style", { video: 3 });
    } else if (prompt.includes("cinco temas")) {
      tool("save_topic", { title: "A corrida pelo Ártico", angle: "Quem ganha com o degelo", summary: "Resumo", priority: 1, sources: [1] });
    } else if (prompt.includes("roteiro da pauta")) {
      const scene = (section, narration, duration_seconds) => ({ section, narration, visual: "Mapa do Ártico", duration_seconds });
      tool("save_script", {
        title: "A corrida pelo Ártico", format: "9:16", target_seconds: 20, topic_id: 1, summary: "Quem ganha com o degelo?",
        scenes: [
          { ...scene("hook", "O gelo recuou, e uma rota apareceu.", 6), music: "Tensa", claims: [{ text: "O gelo recuou", status: "confirmed", sources: [1] }] },
          scene("development", "Quem chegar primeiro controla a passagem.", 8),
          scene("ending", "A disputa já começou.", 6),
        ],
      });
    } else if (prompt.includes("Skill de contagem")) {
      tool("save_skill", {
        skill: "contagem", name: "Contagem", description: "Conta palavras.",
        instructions: "Execute scripts/conta.mjs com o texto.",
        files: [
          { path: "scripts/conta.mjs", content: "export const conta = (t) => t.split(' ').length;\n" },
          { path: "tests/test.mjs", content: "import { conta } from '../scripts/conta.mjs';\nif (conta('a b') !== 2) process.exit(1);\n" },
        ],
        test: "tests/test.mjs",
      });
    } else if (prompt.includes("roteiro")) tool("write_file", { path: "Scripts/abertura.md", content: "O gelo recuou." });
    else if (prompt.includes("versão")) tool("run_command", { program: "node", args: ["--version"] });
    else {
      for (let i = 0; i < 100 && !res.destroyed; i++) {
        chunk({ content: `parte ${i} ` });
        await new Promise((r) => setTimeout(r, 100));
      }
    }
    res.end("data: [DONE]\n\n");
  });
});
await new Promise((r) => llm.listen(0, "127.0.0.1", r));
const llmPort = llm.address().port;
env.VORTEX_TEST_MUSE = `http://127.0.0.1:${llmPort}/muse`;
env.VORTEX_TEST_WEB = `http://127.0.0.1:${llmPort}`;
const driver = startDriver();
const llmUrl = `http://127.0.0.1:${llm.address().port}`;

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
const action = (label) => `//button[@aria-label="${label}"]`;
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
let app;
async function start() {
  if (windows) {
    app = spawn(application, [], { env, stdio: "ignore" });
    await until("porta de depuração", async () => (await fetch("http://127.0.0.1:9333/json/version")).ok, 40_000);
  }
  const wanted = windows
    ? { browserName: "webview2", "ms:edgeOptions": { debuggerAddress: "127.0.0.1:9333" } }
    : { browserName: "wry", "tauri:options": { application } };
  const value = await until("abrir o aplicativo", () => wd("POST", "/session", {
    capabilities: { alwaysMatch: wanted },
  }), 20_000);
  session = value.sessionId;
}
async function stop() {
  await wd("DELETE", `/session/${session}`);
  if (!windows || app.exitCode !== null) return;
  const closed = new Promise((r) => app.once("exit", r));
  // Sem /F: pede para fechar, como o botão da janela.
  execFileSync("taskkill", ["/PID", String(app.pid)], { stdio: "ignore" });
  await Promise.race([closed, new Promise((_, no) => setTimeout(() => no(new Error("o aplicativo não fechou")), 15_000))]);
}

try {
  await start();
  await sees("Crie seu primeiro canal");
  await sees("Conecte uma IA.");
  const setup = (await invoke("setup_status")).ok;
  assert.equal(setup.model, false);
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
  await sees("Que vídeo você quer criar?");
  await shot("03-canal");
  await click(area("Visão geral"));
  await sees("Pasta disponível");

  const [ch] = (await invoke("list_channels")).ok;
  const dir = ch.dir_path;
  // O Windows informa a pasta Documentos do usuário real, não a da variável de ambiente.
  assert.ok((windows || dir.startsWith(home)) && dir.endsWith("Geopolitica-Oculta"), dir);
  assert.equal(JSON.parse(readFileSync(join(dir, "Identity/identity.json"), "utf8")).niche, "Geopolítica e documentários");
  assert.deepEqual(ch.platforms, ["YouTube", "TikTok"]);
  console.log("ok: canal criado no banco e no disco");

  await click(area("Produção"));
  await click('//summary[normalize-space()="Criar um vídeo sem roteiro"]');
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
  await click(area("Visão geral"));
  await js("window.dispatchEvent(new Event('focus'))");
  await sees("Pasta não encontrada");
  await shot("06-pasta-ausente");
  assert.equal((await invoke("relocate_channel", { id: ch.id, dir: second.ok.dir_path })).err.code, "folder_mismatch");
  assert.equal((await invoke("relocate_channel", { id: ch.id, dir: moved })).ok.folder_status, "available");
  await click(button("Verificar de novo"));
  await sees("Pasta disponível");
  console.log("ok: pasta movida é detectada e relocalizada");

  await click(button("Escolher modelo"));
  await sees("Nenhuma IA escolhida");
  await sees("Seu computador:");
  const ollama = '//section[@aria-label="Ollama"]';
  await wd("POST", `/session/${session}/element/${await until("endereço", () => find(`${ollama}//input`))}/clear`, {});
  await type(`${ollama}//input`, llmUrl);
  await click(button("Conectar", ollama));
  await click(`${ollama}//option[@value="modelo-teste"]`);
  await sees("O agente usa modelo-teste");
  await shot("11-modelos");
  const saved = await invoke("save_provider_key", { kind: "anthropic", key: "chave-de-teste" });
  const claude = (await invoke("list_providers")).ok.find((p) => p.kind === "anthropic");
  if (process.env.E2E_VAULT) assert.equal(claude.has_key, true, JSON.stringify(saved));
  else assert.ok(claude.has_key || saved.err?.code === "vault");
  assert.ok(!JSON.stringify(claude).includes("chave-de-teste"), "a chave não volta para a interface");
  await invoke("remove_provider_key", { kind: "anthropic" });
  console.log(`ok: modelo escolhido; cofre do sistema ${claude.has_key ? "funcionou" : "ausente, com aviso"}`);

  await click(button("Geopolítica Oculta", '//nav[@aria-label="Canais"]'));
  await click(area("Visão geral"));
  const ask = async (text) => {
    await type('//textarea[@aria-label="Mensagem"]', text);
    await click(action("Enviar"));
  };
  const idle = (ms) => until("fim da resposta", () => find(action("Enviar")), ms);
  await ask("Escreva o roteiro da abertura");
  await sees("Tarefa encerrada.");
  assert.equal(readFileSync(join(moved, "Scripts/abertura.md"), "utf8"), "O gelo recuou.");
  assert.ok(JSON.stringify(requests[0]).includes("Geopolítica e documentários"), "o modelo recebe a identidade");
  assert.ok(!JSON.stringify(requests).includes("Arquivo Sombrio"), "nada de outro canal vai ao modelo");
  await idle();
  await ask("Qual é a versão do node?");
  await sees("node --version");
  await shot("12-autorizacao");
  await click(button("Autorizar"));
  await idle();
  assert.ok(JSON.stringify(requests.at(-1)).includes("código 0"));
  await ask("Confira a versão de novo");
  await click(button("Negar"));
  await idle();
  assert.ok(JSON.stringify(requests.at(-1)).includes("não autorizou"));
  await shot("13-conversa");
  await ask("Conte uma história");
  await sees("parte 3");
  await click(action("Parar"));
  await sees("Resposta interrompida.");
  await idle();
  console.log("ok: agente grava arquivo, pede autorização, respeita a recusa e para");

  await ask("Crie uma Skill de contagem");
  await sees("tests/test.mjs será executado");
  await click(button("Autorizar"));
  await idle();
  await click(area("Biblioteca de Skills"));
  await sees("Versão 1 em uso");
  await click('//button[@aria-label="Abrir Contagem"]');
  await sees("Teste aprovado");
  assert.ok(existsSync(join(moved, "Skills/contagem/v1/scripts/conta.mjs")));
  await shot("14-skill");
  await click(button("Editar"));
  await type(field("O que mudou"), "Texto mais claro");
  await type(field("Critérios"), "O total confere");
  await click(button("Salvar nova versão"));
  await sees("Falta executar o teste");
  let skill = (await invoke("list_skills", { channelId: ch.id })).ok[0];
  assert.equal(skill.active_version, 1, "a versão boa continua em uso");
  await click(button("Executar teste"));
  await sees("Versão 2 em uso");
  await click('//button[@aria-label="Ver versão 1"]');
  await click(button("Usar esta versão"));
  await sees("Versão 1 restaurada");
  await click(button("Copiar Skill"));
  await sees("Copiada para as Skills globais");
  await shot("15-versoes");
  const other = await invoke("list_skills", { channelId: second.ok.id });
  assert.deepEqual(other.ok, []);
  await click(button("Biblioteca de Skills", '//nav[@aria-label="Principal"]'));
  await sees("Contagem");

  assert.deepEqual((await invoke("list_skills", { channelId: null })).ok.map((s) => s.slug), ["channel-research", "code-scenes", "contagem", "content-packaging", "generated-media", "scriptwriting", "video-blueprint", "video-production"]);
  const source = join(home, "importada");
  mkdirSync(source);
  writeFileSync(join(source, "SKILL.md"), "---\nname: Legendas\ndescription: Cria legendas curtas.\n---\nEscreva uma frase por legenda.");
  assert.equal((await invoke("import_skill", { channelId: null, id: null, dir: source })).ok.status, "valid");
  console.log("ok: Skill criada pelo agente, testada, versionada, restaurada, copiada e importada");

  await click(button("Geopolítica Oculta", '//nav[@aria-label="Canais"]'));
  await click(area("Visão geral"));
  await click(area("Pesquisa editorial"));
  await type(field("Buscar"), "ártico");
  await click(button("Buscar"));
  await sees("vista em 2026-12-20");
  await click('//button[@aria-label="Ler Gelo do Ártico recua"]');
  await sees("Ler de novo");
  await shot("16-pesquisa");
  await click(button("Pedir temas ao assistente"));
  await idle();
  await click(area("Banco de pautas"));
  await sees("Quem ganha com o degelo");
  await click(button("Aprovar"));
  await shot("17-pautas");
  await click(button("Pedir roteiro ao assistente"));
  await idle();
  await click(area("Roteiros"));
  await click('//button[@aria-label="Abrir A corrida pelo Ártico"]');
  await sees("3 cenas, 0:20 de 0:20");
  await sees("Fato confirmado");
  await shot("18-roteiro");
  await click('//button[@aria-label="Editar cena 3"]');
  await type('//article[@id="cena-2"]//label[starts-with(normalize-space(),"Texto na tela")]//input', "Quem chega primeiro?");
  await shot("19-editar-cena");
  await click(button("Salvar nova versão"));
  await sees("Nova versão salva");
  await click(button("Criar vídeo"));
  await sees("Vídeo criado em Projects/Video-003");
  const board = JSON.parse(readFileSync(join(moved, "Projects/Video-003/storyboard.json"), "utf8"));
  assert.equal(board.script_version, 2);
  assert.equal(board.scenes[2].on_screen_text, "Quem chega primeiro?");
  assert.equal(board.scenes[2].start_seconds, 14);
  assert.equal(board.sources[0].kind, "page");
  assert.ok(readFileSync(join(moved, "Projects/Video-003/script.md"), "utf8").includes("Confirmado: O gelo recuou [1]"));
  assert.deepEqual((await invoke("list_scripts", { channelId: second.ok.id })).ok, []);
  console.log("ok: busca, fonte lida, pauta, roteiro em cenas, edição e vídeo com storyboard");
  await click(area("Histórico"));
  await sees("Skill contagem: versão 1 restaurada");
  await sees("Agente criou Scripts/abertura.md");
  await sees("Comando negado: node --version");
  await sees("Pasta localizada em");
  await sees("Vídeo 002 criado");
  await shot("07-historico");
  const clip = join(home, "referência, 1.mp4");
  execFileSync("ffmpeg", ["-v", "error", "-f", "lavfi", "-i", "color=red:s=320x180:d=2:r=25", "-f", "lavfi", "-i", "testsrc2=s=320x180:d=3:r=25",
    "-f", "lavfi", "-i", "sine=f=300:d=4", "-filter_complex", "[0][1]concat=n=2:v=1[v];[2]apad=whole_dur=5[a]", "-map", "[v]", "-map", "[a]", "-pix_fmt", "yuv420p", clip]);
  await click(area("Referências"));
  await sees("Nenhuma referência.");
  assert.equal((await invoke("add_reference_file", { channelId: ch.id, path: join(moved, "script.md") })).err.code, "invalid_video");
  assert.equal((await invoke("add_reference_file", { channelId: ch.id, path: clip })).ok.file, "video.mp4");
  await click(area("Engenharia reversa"));
  await click(button("Analisar"));
  await sees("Cortes por minuto");
  await sees("Quadro 2, em");
  await until("quadros", () => js("return [...document.querySelectorAll('.frames img')].filter((i) => i.naturalWidth > 0).length === 2"));
  await shot("20-analise");
  await click(button("Criar o molde com esta referência"));
  // Com o ouvinte instalado, a primeira transcrição ainda carrega o modelo.
  await idle(60_000);
  await click('//button[@aria-label="Abrir Cores chapadas"]');
  await sees("Preencha o quadro com uma cor.");
  await sees("Vermelho em tela cheia");
  await sees("Fundo");
  await shot("27-blueprint");
  // O molde já nasceu como Skill do canal, e o estudo ficou guardado.
  await sees("Este molde é uma Skill do canal");
  await click(area("Molde do canal"));
  await sees("Reconhecível em um segundo");
  await shot("21-molde");
  assert.ok(readdirSync(join(moved, "References")).some((d) => existsSync(join(moved, "References", d, "estudo.json"))));
  assert.ok(existsSync(join(moved, "Skills/producao-cores-chapadas/v1/blueprint.json")));
  assert.ok(readFileSync(join(moved, "Blueprints/001-Cores-chapadas/blueprint.md"), "utf8").includes("Trilha sonora"));
  assert.deepEqual((await invoke("list_references", { channelId: second.ok.id })).ok, []);
  console.log("ok: referência analisada, quadros vistos, Blueprint, molde e Skill de produção");
  const picture = join(home, "foto.png");
  execFileSync("ffmpeg", ["-v", "error", "-f", "lavfi", "-i", "testsrc2=s=320x180:d=1", "-frames:v", "1", picture]);
  await invoke("import_assets", { channelId: ch.id, paths: [picture] });
  await click(area("Assets"));
  await sees("foto.png");
  await until("imagem do servidor local", () => js("return document.querySelector('.assets img')?.naturalWidth === 320"));
  await click(area("Produção"));
  await click('//button[@aria-label="Produzir A corrida pelo Ártico"]');
  if (!process.env.VORTEX_ENGINE_DIR) {
    await sees("Instale o motor de vídeo");
    console.log("ok: assets; renderização não testada: defina VORTEX_ENGINE_DIR com um motor instalado");
  } else {
    await sees("Só tem fundo");
    await click(button("Pedir visual ao assistente"));
    await idle();
    await sees("mapa: RUS, NOR");
    await click('//button[@aria-label="Desenhar cena 1"]');
    await until("cena desenhada", () => js("return document.querySelector('.shot-image img')?.naturalWidth > 0"), 60_000);
    await shot("22-producao");
    await click('//button[@aria-label="Desenhar cena 2"]');
    await until("cena em 3D desenhada", () => js("return [...document.querySelectorAll('.shot-image img')].filter((i) => i.naturalWidth > 0).length === 2"), 60_000);
    await js("[...document.querySelectorAll('.shot-image img')][1].scrollIntoView({ block: 'center' })");
    await shot("29-cena-3d");
    // Sem perguntar: o comando que pediria autorização é executado direto.
    await click('//label[contains(normalize-space(),"Fazer tudo sem perguntar")]/input');
    await until("autonomia gravada", async () => (await invoke("get_autonomy")).ok === true);
    await ask("Confira a versão sem perguntar");
    await idle();
    assert.ok(JSON.stringify(requests.at(-1).at(-1)).includes("código 0"), "o comando devia rodar sem autorização");
    await ask("Compare com o molde");
    await idle();
    const compared = JSON.stringify(requests.at(-1).at(-1));
    assert.ok(compared.includes("fundo vermelho") && compared.includes("duas rodadas"), compared.slice(0, 600));
    const critic = requests.at(-2).at(-1).content;
    assert.equal(critic.filter((c) => c.type === "image_url").length, 2, "uma folha da referência e uma do vídeo");
    assert.ok(JSON.stringify(critic).includes("Vermelho em tela cheia"));
    await shot("28-sem-perguntar");
    await click('//label[contains(normalize-space(),"Fazer tudo sem perguntar")]/input');
    await until("autonomia desligada", async () => (await invoke("get_autonomy")).ok === false);
    console.log("ok: autonomia, e comparação com o molde");
    // Tela Criar com o Muse ligado, contra um servidor que imita a API da Meta.
    execFileSync("ffmpeg", ["-v", "error", "-f", "lavfi", "-i", "testsrc2=s=720x1280:d=4:r=24", "-f", "lavfi", "-i", "sine=f=220:d=4", "-pix_fmt", "yuv420p", "-c:a", "aac", join(home, "muse.mp4")]);
    await invoke("set_generator", { choice: { source: "muse-api", limit: 1 } });
    assert.deepEqual(await invoke("test_generator"), { ok: null });
    await click(button("Modelos de IA"));
    await sees("Gasto máximo por pedido");
    await js("document.querySelector('[aria-label=\"Imagem e vídeo por IA\"]').scrollIntoView()");
    await shot("33-muse");
    await click(button("Geopolítica Oculta", '//nav[@aria-label="Canais"]'));
    await click(button("Novo vídeo"));
    await sees("Que vídeo você quer criar?");
    await click('//summary[@aria-label="Visual"]');
    await shot("34-criar");
    await click('//label[contains(.,"Os dois")]//input');
    await type('//textarea[@aria-label="Temas"]', "A corrida pelo Ártico");
    await click(action("Enviar"));
    await sees("Gerar um vídeo de 4 s por US$ 0,32");
    await shot("35-custo");
    await click(button("Autorizar"));
    await sees("Tarefa encerrada.");
    assert.deepEqual(muse, [{ duration: 4, model: "muse-video-2.0", prompt: "An icebreaker at dusk. No speech, no music.", ratio: "9:16" }]);
    assert.ok(existsSync(join(moved, "Assets/Graphics/Quebra-gelo.mp4")));
    assert.ok(readFileSync(join(moved, "Assets/gerados.json"), "utf8").includes("icebreaker"));
    const heard = JSON.stringify(requests.at(-1).at(-1));
    assert.ok(heard.includes("Custo: US$ 0.32") && heard.includes("fundo vermelho"), heard.slice(0, 500));
    await shot("36-conversa");
    await click(area("Produção"));
    await click('//button[@aria-label="Produzir A corrida pelo Ártico"]');
    console.log("ok: tela Criar, e vídeo gerado pelo Muse com custo autorizado");
    // Voz do canal: a natural, se houver um narrador instalado.
    if (process.env.VORTEX_NARRATOR_DIR) {
      const engine = process.env.E2E_VOICE ?? "voicebox";
      await click(area("Identidade do canal"));
      await click(`//section[@aria-label="Voz do canal"]//option[@value="${engine}"]`);
      await until("voz do canal gravada", async () => (await invoke("get_voice", { channelId: ch.id })).ok?.engine === engine);
      assert.equal((await invoke("get_voice", { channelId: second.ok.id })).ok, null, "a voz não vale para outro canal");
      await js("document.querySelector('[aria-label=\"Voz do canal\"]').scrollIntoView({ block: 'center' })");
      await shot("25-voz-do-canal");
      await click(area("Produção"));
      await click('//button[@aria-label="Produzir A corrida pelo Ártico"]');
      await click('//button[@aria-label="Ouvir narração da cena 1"]');
      const heard = () => js("return document.querySelector('.scene audio')?.duration || 0");
      await until("narração da cena", async () => (await heard()) > 1, 300_000);
      await shot("26-ouvir-narracao");
      console.log("ok: voz natural do canal, com amostra da cena");
    }
    await click('//option[@value="540"]');
    await click(button("Renderizar vídeo"));
    await until("vídeo aprovado", async () => {
      const text = await js("return document.querySelector('main').innerText");
      if (/não terminou|Reprovado/.test(text)) { console.error(text.slice(0, 2500)); throw new Error("renderização falhou"); }
      return text.includes("Aprovado na inspeção");
    }, 150_000);
    const final = join(moved, "Projects/Video-003/final/video.mp4");
    const info = execFileSync("ffprobe", ["-v", "error", "-show_entries", "stream=codec_name,width,height", "-of", "csv=p=0", final]).toString();
    assert.ok(info.includes("h264,540,960") && info.includes("aac"), info);
    const player = await until("player", () => js("const v = document.querySelector('.player video'); return v.error ? { error: v.error.code } : v.readyState >= 1 && { duration: v.duration, width: v.videoWidth }"), 20_000);
    assert.ok(!player.error && player.width === 540 && player.duration > 15, JSON.stringify(player));
    await sees("Duração e tamanho conferidos.");
    assert.ok(!(await js("return document.querySelector('main').innerText.includes('Tela preta')")), "aviso falso de tela preta");
    await js("document.querySelector('.player').scrollIntoView()");
    await shot("23-resultado");
    await js("document.querySelector('.player video').currentTime = 9");
    await until("busca no vídeo", () => js("const v = document.querySelector('.player video'); return !v.seeking && v.currentTime > 8"));
    // A renderização já fez a thumbnail, antes de qualquer pacote ser salvo.
    await until("thumbnail automática", () => js("return document.querySelector('.thumb')?.naturalWidth === 720"));
    await click(button("Salvar pacote"));
    await until("thumbnail", () => js("return document.querySelector('.thumb')?.naturalWidth === 720"), 60_000);
    await sees("Pacote salvo");
    await js("document.querySelector('.thumb').scrollIntoView({ block: 'center' })");
    await shot("24-publicacao");
    await until("pacote terminado", () => js("return [...document.querySelectorAll('button')].some((b) => b.textContent === 'Exportar' && !b.disabled)"), 60_000);
    await click(button("Exportar"));
    await sees("Exports/Videos/003-A-corrida-pelo-Artico.mp4");
    assert.ok(existsSync(join(moved, "Exports/Thumbnails/003-A-corrida-pelo-Artico.png")));
    assert.equal((await invoke("get_production", { channelId: second.ok.id, projectId: (await invoke("list_projects")).ok.at(-1).id, version: null })).err?.code, "not_found");
    if (process.env.E2E_KEEP) execFileSync("cp", [final, process.env.E2E_KEEP]);
    console.log("ok: assets, visual pelo agente, narração, renderização, inspeção, player, thumbnail e exportação");
  }
  await shot("08-area-prevista");
  await click(area("Criar"));
  if (await js("return [...document.querySelectorAll('button')].some((b) => b.textContent === 'Novo vídeo')")) await click(button("Novo vídeo"));
  await phone({
    invoke, sees, channel: "Geopolítica Oculta", picture: readFileSync(join(home, "foto.png")),
    shot: (name) => join(shots ?? home, `${name}.png`),
    startRun: () => invoke("queue_messages", { channelId: ch.id, requests: [{ text: "Conte uma história", generated: null }] }),
  });
  await invoke("clear_queue", { channelId: ch.id });
  await click(button("Manual"));
  await sees("Fazer um vídeo do jeito rápido");
  await shot("32-manual");
  await click(button("Ferramentas"));
  await sees("Encontrado");
  assert.ok(await js("return document.querySelector('[aria-label=\"Preparar o computador\"]') !== null"));
  await shot("09-ferramentas");
  await click(button("Configurações"));
  await sees("vortex.db");
  await shot("10-configuracoes");
  console.log("ok: histórico, ferramentas e configurações");
  await stop();
  await start();
  await click(button("Geopolítica Oculta", '//nav[@aria-label="Canais"]'));
  await click(area("Visão geral"));
  await click('//select[@aria-label="Conversa"]/option[2]');
  await sees("Tarefa encerrada.");
  await stop();
  console.log("ok: conversa mantida após reabrir");
  console.log("Teste ponta a ponta concluído.");
} catch (e) {
  console.error(e);
  await shot("falha").catch(() => {});
  await stop().catch(() => {});
  process.exitCode = 1;
} finally {
  driver.kill();
  llm.closeAllConnections();
  llm.close();
  try {
    rmSync(home, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  } catch (e) {
    // No Linux, o portal de documentos pode manter uma montagem em ~/.cache/doc.
    console.warn(`Pasta temporária não removida: ${home} (${e.code})`);
  }
}
