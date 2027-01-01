import { mockIPC } from "@tauri-apps/api/mocks";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test, vi } from "vitest";
import { App } from "./App";
import type { AgentEvent, Channel, EngineStatus, ProductionView, Project, Scene, ScriptView, Skill, Topic, VideoRef, RunState } from "./api";
import { AREAS } from "./areas";
import { resetChats, toItems } from "./assistant";
import { resetJobs } from "./jobs";

beforeEach(() => {
  resetChats();
  resetJobs();
});

// O backend real é coberto pelos testes em Rust e pelo teste ponta a ponta.
// Aqui, um substituto mínimo verifica só o comportamento da interface.
const channel = (over: Partial<Channel> = {}): Channel => ({
  id: "c1", name: "Geopolítica Oculta", description: "", niche: "Geopolítica", audience: "", platforms: ["YouTube"],
  guidelines: "", visual_style: "", language: "", dir_path: "/x/Geopolitica-Oculta", folder_status: "available",
  created_at: 0, updated_at: 0, archived_at: null, ...over,
});

function backend(channels: Channel[], handlers: Record<string, (args: any) => unknown> = {}, projects: Project[] = []) {
  mockIPC((cmd, args) => {
    if (handlers[cmd]) return handlers[cmd](args);
    if (cmd === "list_channels") return [...channels];
    if (cmd === "list_projects") return [...projects];
    if (cmd === "get_settings") return { storage_root: "/docs/VortexStudio", database: "", logs: null, version: "0.1.0" };
    if (cmd === "engine_status") return "ready";
    if (cmd === "setup_status") return { ffmpeg: true, node: true, yt_dlp: true, engine: true, voice: true, voicebox: true, piper: true, listener: true, model: true };
    if (cmd === "narrator_status") return { voicebox: false, kokoro: false, qwen: false, piper: false, listener: true, designer: false, voices: [] };
    if (cmd === "local_ai_status") return { machine: { memory: 16 * 2 ** 30, disk_free: 90e9, gpu: null }, supported: true, recommended: null, models: [] };
    if (cmd === "get_autonomy") return false;
    if (cmd === "run_state") return { active: null, queued: 0 };
    if (cmd === "get_generator") return { source: "off", limit: 5, has_key: false, installed: false };
    if (cmd === "list_blueprints") return [];
    if (cmd === "detect_tools") return [];
    if (cmd === "media_base") return "http://127.0.0.1:1/t";
    if (cmd === "get_model") return { provider: "ollama", model: "modelo-local" };
    if (cmd === "list_scripts") return [];
    if (cmd === "list_conversations" || cmd === "list_memories" || cmd === "list_skills" || cmd === "list_sources" || cmd === "list_blueprints" || cmd === "list_references" || cmd === "list_events" || cmd === "list_assets") return [];
    throw new Error(`comando inesperado: ${cmd}`);
  });
}

const areaNav = (name: RegExp) => within(screen.getByRole("navigation", { name: /Áreas de/ })).getByRole("button", { name });

test("cria um canal e abre o espaço dele", async () => {
  const channels: Channel[] = [];
  let sent: any;
  backend(channels, {
    create_channel: (args) => {
      sent = args;
      channels.push(channel({ name: args.identity.name }));
      return channels[0];
    },
  });
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole("heading", { name: "Crie seu primeiro canal" });
  await user.click(within(screen.getByRole("main")).getByRole("button", { name: "Novo canal" }));
  expect(screen.getByRole("button", { name: "Criar canal" })).toBeDisabled();
  await user.type(screen.getByLabelText("Nome"), "Geopolítica Oculta");
  await user.click(screen.getByLabelText("TikTok"));
  await user.click(screen.getByRole("button", { name: "Criar canal" }));
  await screen.findByRole("heading", { name: "Que vídeo você quer criar?" });
  expect(sent.identity.platforms).toEqual(["TikTok"]);
  expect(sent.parent).toBeNull();
});

test("mostra o erro do backend e mantém o que foi digitado", async () => {
  backend([], { create_channel: () => { throw { code: "duplicate_name", message: "Já existe um canal com esse nome." }; } });
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole("heading", { name: "Crie seu primeiro canal" });
  await user.click(within(screen.getByRole("main")).getByRole("button", { name: "Novo canal" }));
  await user.type(screen.getByLabelText("Nome"), "Repetido");
  await user.click(screen.getByRole("button", { name: "Criar canal" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Já existe um canal com esse nome.");
  expect(screen.getByLabelText("Nome")).toHaveValue("Repetido");
});

test("as 13 áreas do canal abrem uma tela própria", async () => {
  backend([channel()]);
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  expect(AREAS).toHaveLength(13);
  for (const area of AREAS.slice(2)) {
    await user.click(areaNav(new RegExp(`^${area.label}`)));
    expect(await screen.findByRole("heading", { level: 1, name: area.label })).toBeInTheDocument();
  }
});

test("pasta ausente bloqueia a criação de vídeo e oferece localizar", async () => {
  backend([channel({ folder_status: "missing" })]);
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  expect(screen.getByRole("alert")).toHaveTextContent("Pasta não encontrada");
  expect(screen.getByRole("button", { name: "Localizar pasta" })).toBeEnabled();
  await user.click(areaNav(/^Produção/));
  await user.click(screen.getByText("Criar um vídeo sem roteiro"));
  await user.type(screen.getByLabelText("Título do vídeo"), "Teste");
  expect(screen.getByRole("button", { name: "Criar vídeo" })).toBeDisabled();
});

test("rascunho da identidade sobrevive à troca de área", async () => {
  backend([channel()]);
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(areaNav(/^Identidade/));
  await user.type(screen.getByLabelText("Público-alvo"), "Jovens");
  await user.click(areaNav(/^Roteiros/));
  await user.click(areaNav(/^Identidade/));
  expect(screen.getByLabelText("Público-alvo")).toHaveValue("Jovens");
  expect(screen.getByRole("status")).toHaveTextContent("Alterações não salvas");
});

test("falha do banco aparece na tela", async () => {
  backend([], { list_channels: () => { throw { code: "database_too_new", message: "Atualize o aplicativo." }; } });
  render(<App />);
  expect(await screen.findByRole("alert")).toHaveTextContent("Atualize o aplicativo.");
});

test("assistente mostra texto, pede autorização e envia a resposta", async () => {
  let finish!: (v: boolean) => void;
  let emit!: (e: AgentEvent) => void;
  const answers: unknown[] = [];
  backend([channel()], {
    send_message: (args) => {
      emit = args.onEvent.onmessage;
      return new Promise((resolve) => (finish = resolve));
    },
    answer_permission: (args) => void answers.push([args.id, args.allow]),
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(areaNav(/^Visão geral/));
  await screen.findByText("modelo-local");
  await user.type(screen.getByLabelText("Mensagem"), "Veja a versão{Enter}");
  act(() => {
    emit({ type: "started", conversation_id: "v1" });
    emit({ type: "text", delta: "Vou " });
    emit({ type: "text", delta: "verificar." });
    emit({ type: "tool_started", id: "t", name: "run_command", summary: "Executar node" });
    emit({ type: "permission_needed", id: "p1", title: "Executar node", detail: "node --version" });
  });
  expect(screen.getByText("Vou verificar.")).toBeInTheDocument();
  expect(screen.getByRole("alertdialog")).toHaveTextContent("node --version");
  await user.click(screen.getByRole("button", { name: "Negar" }));
  expect(answers).toEqual([["p1", false]]);
  // A conversa continua mesmo com outra tela aberta.
  await user.click(screen.getByRole("button", { name: "Seus canais" }));
  await act(async () => {
    emit({ type: "tool_finished", id: "t", ok: false, output: "Negado" });
    emit({ type: "text", delta: "Entendido." });
    finish(true);
  });
  await user.click(screen.getByRole("button", { name: "Geopolítica Oculta" }));
  expect(screen.getByText("Entendido.")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Enviar" })).toBeInTheDocument();
});

test("sem modelo, o assistente leva à escolha de modelo", async () => {
  backend([channel()], { get_model: () => null, list_providers: () => [] });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(await screen.findByRole("button", { name: "Escolher modelo" }));
  expect(screen.getByRole("heading", { name: "Modelos de IA" })).toBeInTheDocument();
});

test("conversa gravada mostra ferramenta interrompida como não concluída", () => {
  const items = toItems([
    { role: "user", text: "Oi" },
    { role: "assistant", text: "", tool_calls: [{ id: "a", name: "read_file", input: { path: "x.md" } }] },
    { role: "tool_results", results: [{ call_id: "a", content: "conteúdo", is_error: false }] },
    { role: "assistant", text: "", tool_calls: [{ id: "b", name: "run_command", input: { program: "node" } }] },
  ]);
  expect(items.map((i) => (i.kind === "tool" ? [i.summary, i.state] : i.kind))).toEqual([
    "user",
    ["Ler x.md", "ok"],
    ["Executar node", "failed"],
  ]);
});

test("Skill com teste pendente só entra em uso depois que o usuário o executa", async () => {
  const skill: Skill = {
    id: "s1", channel_id: null, slug: "mapas", name: "Mapas", description: "Cria mapas.",
    active_version: null, enabled: true, created_at: 0,
  };
  const validations: unknown[] = [];
  backend([], {
    list_skills: (args) => (args.channelId === null ? [skill] : []),
    get_skill: () => ({
      skill,
      versions: [{
        number: 1, author: "user", notes: "", status: skill.active_version ? "valid" : "pending", created_at: 0,
        report: skill.active_version ? [] : [{ level: "pending", message: "Falta executar o teste da Skill (tests/test.py)." }],
      }],
      events: [],
    }),
    view_skill_version: () => ({
      manifest: { id: "mapas", name: "Mapas", description: "Cria mapas.", version: 1, test: "tests/test.py", quality: [], dependencies: { programs: [], python: [], npm: [] } },
      instructions: "Passo a passo", files: [{ path: "tests/test.py", size: 10 }], intact: true,
    }),
    validate_skill: (args) => {
      validations.push([args.version, args.runTest]);
      skill.active_version = 1;
      return { skill_id: "s1", version: 1, status: "valid", report: [] };
    },
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Biblioteca de Skills" }));
  await user.click(await screen.findByRole("button", { name: "Abrir Mapas" }));
  expect(await screen.findByText(/Falta executar o teste/)).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Usar esta versão" })).not.toBeInTheDocument();
  expect(validations).toEqual([]);
  await user.click(screen.getByRole("button", { name: "Executar teste" }));
  expect(validations).toEqual([[1, true]]);
  expect(await screen.findByText("Versão 1 em uso")).toBeInTheDocument();
});

test("reprovação da Skill criada aparece na tela dela", async () => {
  const skill: Skill = {
    id: "s1", channel_id: "c1", slug: "x", name: "X", description: "d", active_version: null, enabled: true, created_at: 0,
  };
  let sent: any;
  backend([channel()], {
    create_skill: (args) => ((sent = args), { skill_id: "s1", version: 1, status: "invalid", report: [] }),
    get_skill: () => ({
      skill, events: [],
      versions: [{ number: 1, author: "user", notes: "", status: "invalid", created_at: 0, report: [{ level: "error", message: "Erro de sintaxe" }] }],
    }),
    view_skill_version: () => ({
      manifest: { id: "x", name: "X", description: "d", version: 1, quality: [], dependencies: { programs: [], python: [], npm: [] } },
      instructions: "", files: [], intact: true,
    }),
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(areaNav(/^Biblioteca de Skills/));
  await user.click(await screen.findByRole("button", { name: "Nova Skill" }));
  await user.type(screen.getByLabelText("Nome"), "X");
  await user.type(screen.getByLabelText("Quando usar"), "d");
  await user.type(screen.getByLabelText("Instruções"), "Passos");
  await user.type(screen.getByLabelText("Programas"), "ffmpeg, node");
  await user.click(screen.getByRole("button", { name: "Criar Skill" }));
  expect(await screen.findByText("Erro de sintaxe")).toBeInTheDocument();
  expect(sent.channelId).toBe("c1");
  expect(sent.draft.dependencies.programs).toEqual(["ffmpeg", "node"]);
});

const scene = (over: Partial<Scene> = {}): Scene => ({
  number: 1, section: "hook", narration: "O gelo recuou.", on_screen_text: "", visual: "Mapa", direction: "",
  duration_seconds: 5, sound_effects: [], music: "", assets: [], claims: [], ...over,
});

test("edita uma cena e salva uma nova versão do roteiro", async () => {
  const script = { id: 7, topic_id: 3, project_id: null, title: "Ártico", dir_name: "007-Artico", version: 1, created_at: 0, updated_at: 0 };
  const view: ScriptView = {
    script, version: 1, issues: [{ severity: "warning", scene: 2, message: "Falta a descrição visual." }],
    doc: { title: "Ártico", format: "9:16", target_seconds: 60, summary: "", scenes: [scene(), scene({ number: 2, section: "ending", narration: "Fim." })] },
    versions: [{ number: 1, author: "agent", notes: "", created_at: 0 }],
  };
  let sent: any;
  backend([channel()], {
    list_scripts: () => [script],
    get_script: () => view,
    save_script: (args) => {
      if (args.input.doc.scenes.some((s: Scene) => s.claims.some((c) => c.sources.includes(9)))) throw { message: "Cena 1: A fonte 9 não existe neste canal." };
      sent = args.input;
      return { script: { ...script, version: 2 }, issues: [] };
    },
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(areaNav(/^Roteiros/));
  await user.click(await screen.findByRole("button", { name: "Abrir Ártico" }));
  expect(await screen.findByText(/Falta a descrição visual/)).toBeInTheDocument();
  expect(screen.getByText(/2 cenas, 0:10 de 1:00/)).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Editar cena 1" }));
  await user.type(screen.getByLabelText("Efeitos sonoros"), "vento, gelo");
  await user.click(screen.getByRole("button", { name: "Adicionar fato" }));
  await user.type(screen.getByLabelText("Afirmação"), "Recuou");
  await user.type(screen.getByLabelText("Nº das fontes"), "1, 9");
  await user.click(screen.getByRole("button", { name: "Salvar nova versão" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("A fonte 9 não existe");
  expect(screen.getByLabelText("Afirmação")).toHaveValue("Recuou");
  await user.type(screen.getByLabelText("Nº das fontes"), "{Backspace}2");
  await user.click(screen.getByRole("button", { name: "Descer cena 1" }));
  await user.click(screen.getByRole("button", { name: "Salvar nova versão" }));
  expect(await screen.findByText("Nova versão salva")).toBeInTheDocument();
  expect(sent).toMatchObject({ id: 7, topic_id: 3 });
  expect(sent.doc.scenes[1]).toMatchObject({ sound_effects: ["vento", "gelo"], claims: [{ sources: [1, 2] }] });
});

test("o storyboard desenha um quadro por cena e a história vira pedido de roteiro", async () => {
  const script = { id: 9, topic_id: null, project_id: null, title: "A ponte", dir_name: "009-A-ponte", version: 2, created_at: 0, updated_at: 0 };
  const view: ScriptView = {
    script, version: 2, issues: [],
    doc: { title: "A ponte", format: "16:9", target_seconds: 12, summary: "Atravessar o rio.", scenes: [scene({ narration: "A ponte estava vazia.", visual: "Mapa do rio", direction: "Plano geral, zoom in" })] },
    versions: [{ number: 2, author: "user", notes: "", created_at: 0 }],
  };
  let asked = "";
  backend([channel()], {
    list_scripts: () => [script],
    get_script: () => view,
    get_storyboard: () => ({
      script, version: 2, doc: view.doc, html: "<html></html>",
      board: { title: "A ponte", total_seconds: 5, storyboard: { panel_count: 1, panels: [{
        number: 1, scene_number: 1, script_id: 9, script_version: 2, section: "hook", section_label: "Gancho",
        start_seconds: 0, end_seconds: 5, duration_seconds: 5, shot: "Plano geral", camera: "Zoom in", transition: "Fade",
        art: "Mapa", visual: "Mapa do rio", direction: "Plano geral, zoom in", narration: "A ponte estava vazia.",
        on_screen_text: "", sound_effects: [], music: "", assets: [], sketch_svg: '<svg viewBox="0 0 1600 900"><rect width="1600" height="900"/></svg>',
        image_prompt: "Quadro de storyboard cinematográfico",
      }] } },
    }),
    send_message: (args) => { asked = args.text; return true; },
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(areaNav(/^Roteiros/));
  await user.click(await screen.findByRole("button", { name: "Abrir A ponte" }));
  await user.click(await screen.findByRole("button", { name: "Ver storyboard" }));
  expect(await screen.findByRole("article", { name: "Quadro 1" })).toBeInTheDocument();
  expect(screen.getByText(/Zoom in/)).toBeInTheDocument();
  expect(document.querySelector(".storyboard-sketch svg")).not.toBeNull();
  await user.click(screen.getByRole("button", { name: "Voltar ao roteiro" }));
  await user.click(screen.getByRole("button", { name: "Voltar aos roteiros" }));
  await user.click(await screen.findByRole("button", { name: "Novo roteiro" }));
  await user.type(screen.getByLabelText("Tema ou título"), "A ponte");
  await user.type(screen.getByLabelText(/História pronta/), "Era uma vez uma ponte sobre o rio.");
  await user.click(screen.getByRole("button", { name: "Fazer storyboard da história" }));
  expect(asked).toContain("Era uma vez uma ponte sobre o rio.");
  expect(asked).toContain("storyboard");
});

test("pauta aprovada pode virar pedido de roteiro ao assistente", async () => {
  const topic: Topic = { id: 3, title: "Gelo", angle: "Rotas", summary: "", status: "idea", priority: 1, sources: [], created_at: 0, updated_at: 0 };
  let asked = "";
  backend([channel()], {
    list_topics: () => [topic],
    save_topic: (args) => Object.assign(topic, args.input),
    send_message: (args) => { asked = args.text; return true; },
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(areaNav(/^Banco de pautas/));
  expect(await screen.findByText("Prioridade alta")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Pedir roteiro ao assistente" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Aprovar" }));
  await user.click(await screen.findByRole("button", { name: "Pedir roteiro ao assistente" }));
  expect(asked).toContain('pauta 3, "Gelo"');
});

const reference = (over: Partial<VideoRef> = {}): VideoRef => ({
  id: 4, title: "Referência", author: "", url: "https://exemplo.org/v", dir_name: "004", file: null,
  measurements: null, transcript: null, frames_viewed: false, created_at: 0, ...over,
});

test("baixar pelo link exige confirmar a permissão", async () => {
  const ref = reference();
  let downloaded: unknown = null;
  let listener = false;
  backend([channel()], {
    list_references: () => [{ ...ref }],
    detect_tools: () => [{ id: "yt-dlp", version: "1" }, { id: "whisper", version: null }],
    narrator_status: () => ({ voicebox: false, kokoro: false, qwen: false, piper: false, listener, designer: false, voices: [] }),
    download_reference: (args) => {
      downloaded = args.rights;
      ref.file = "video.mp4";
      return ref;
    },
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(areaNav(/^Referências/));
  const button = await screen.findByRole("button", { name: "Baixar pelo link" });
  expect(button).toBeDisabled();
  await user.click(screen.getByLabelText(/Tenho permissão/));
  await user.click(button);
  expect(downloaded).toBe(true);
  expect(await screen.findByText("Pronta para analisar")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Transcrever" })).not.toBeInTheDocument();
  expect(screen.getByText(/instale “Ouvir as referências”/)).toBeInTheDocument();
  // Com o ouvinte do aplicativo, dá para transcrever sem instalar nada à parte.
  listener = true;
  await user.click(areaNav(/^Roteiros/));
  await user.click(areaNav(/^Referências/));
  expect(await screen.findByRole("button", { name: "Transcrever" })).toBeEnabled();
  expect(screen.queryByText(/instale “Ouvir as referências”/)).not.toBeInTheDocument();
});

test("análise mostra medidas, um item por plano e pede o Blueprint", async () => {
  const measurements = {
    duration: 7, width: 1920, height: 1080, fps: 25, palette: [{ hex: "#ff0000", share: 0.6 }],
    shots: [{ start: 0, end: 2, frame: 1 }, { start: 2, end: 7, frame: null }],
    brightness: 40, contrast: 20, saturation: 70, motion: 1, loudness: -14, loudness_range: 5,
    loudness_curve: [-14, -15, -70], silence_share: 0.1,
  };
  let asked = "";
  backend([channel()], {
    list_references: () => [reference({ file: "video.mp4", measurements })],
    reference_frame: () => "data:image/jpeg;base64,AA==",
    send_message: (args) => { asked = args.text; return true; },
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(areaNav(/^Engenharia reversa/));
  expect(await screen.findByText("-14 LUFS")).toBeInTheDocument();
  expect(screen.getByText("3,5 s")).toBeInTheDocument();
  expect(screen.getByRole("img", { name: /Duração de 2 planos/ }).querySelectorAll(".bar")).toHaveLength(2);
  expect(await screen.findByAltText("Quadro 1, do plano 1")).toBeInTheDocument();
  const ask = screen.getByRole("button", { name: "Pedir Blueprint ao assistente" });
  expect(ask).toBeDisabled();
  await user.click(screen.getByLabelText("4. Referência"));
  await user.click(ask);
  expect(asked).toContain("a referência 4 com a Skill video-blueprint");
  await user.click(screen.getByRole("button", { name: "Criar o molde com esta referência" }));
  expect(asked).toMatch(/^Una todas as referências do canal/);
});

const project: Project = { id: "p1", channel_id: "c1", number: 1, title: "Ártico", format: "16:9", dir_name: "Video-001", created_at: 0 };

const production = (over: Partial<ProductionView> = {}): ProductionView => ({
  version: 1, current: 1, findings: [], renders: [], script_version: 1,
  versions: [{ number: 1, author: "app", notes: "", created_at: 0 }],
  plan: {
    schema: "vortex.production/1", title: "Ártico", format: "16:9", script_version: 1, captions: true, music: null,
    style: { background: "#000000", text: "#ffffff", accent: "#ff0000" },
    scenes: [{ number: 1, duration_seconds: 5, narration: "O gelo recuou.", narration_file: null, narration_take: 0, transition: "cut", layers: [{ type: "fill" }], sound_effects: [] }],
  },
  ...over,
});

const pack = { version: null, doc: { schema: "", title: "Ártico", alternatives: [], description: "", tags: [], chapters: [], thumbnail: { layers: [] } } };

async function openVideo(user: ReturnType<typeof userEvent.setup>) {
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(areaNav(/^Produção/));
  await user.click(await screen.findByRole("button", { name: "Produzir Ártico" }));
}

test("instalar o motor exige confirmar a licença e libera a renderização", async () => {
  let status: EngineStatus = "not_installed";
  let license: unknown = null;
  backend([channel()], {
    engine_status: () => status,
    get_production: () => production(),
    get_package: () => pack,
    install_engine: (args) => {
      license = args.license;
      status = "ready";
    },
  }, [project]);
  const user = userEvent.setup();
  await openVideo(user);
  expect(await screen.findByRole("button", { name: "Renderizar vídeo" })).toBeDisabled();
  const install = await screen.findByRole("button", { name: "Instalar motor" });
  expect(install).toBeDisabled();
  await user.click(screen.getByLabelText(/Sou pessoa física/));
  await user.click(install);
  expect(license).toBe(true);
  await vi.waitFor(() => expect(screen.getByRole("button", { name: "Renderizar vídeo" })).toBeEnabled());
  expect(screen.queryByRole("button", { name: "Instalar motor" })).not.toBeInTheDocument();
});

test("vídeo reprovado mostra os problemas, e JSON inválido não é salvo", async () => {
  let saved: any = null;
  backend([channel()], {
    get_production: () =>
      production({
        renders: [{
          id: 9, plan_version: 1, format: "16:9", height: 1080, file: "renders/render-001-16x9-1080p.mp4", seconds: 5, created_at: 0,
          report: { approved: false, findings: [{ level: "error", scene: 1, message: "O texto não cabe na área e sai cortado." }] },
        }],
      }),
    get_package: () => pack,
    save_production: (args) => ((saved = args.plan), 2),
  }, [project]);
  const user = userEvent.setup();
  await openVideo(user);
  expect(await screen.findByText("Reprovado na inspeção")).toBeInTheDocument();
  expect(screen.getByText("Cena 1: O texto não cabe na área e sai cortado.")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Editar cena 1" }));
  await user.click(screen.getByRole("button", { name: "Adicionar texto" }));
  const layers = screen.getByLabelText("Camadas, de trás para a frente");
  await user.type(layers, "x");
  expect(screen.getByRole("alert")).toHaveTextContent("JSON incompleto ou inválido");
  await user.click(screen.getByRole("button", { name: "Salvar plano" }));
  expect(saved.scenes[0].layers.map((l: { type: string }) => l.type)).toEqual(["fill", "text"]);
});

test("instalar um narrador, escolher a voz do canal e refazer a fala de uma cena", async () => {
  const status = { kokoro: false, qwen: false, designer: false, voices: [
    { id: "documentario", name: "Documentário, masculina", engine: "qwen", custom: false },
    { id: "pm_alex", name: "Alex, masculina", engine: "kokoro", custom: false },
  ] };
  const saved: Record<string, unknown>[] = [];
  let spoken: any = null;
  backend([channel()], {
    narrator_status: () => ({ ...status }),
    get_settings: () => ({ storage_root: "/d", database: "/d/db", logs: null, version: "0.1.0" }),
    get_voice: (args) => saved.findLast((s) => s.channelId === args.channelId)?.voice ?? (args.channelId ? null : { engine: "system", model: "" }),
    set_voice: (args) => void saved.push({ channelId: args.channelId, voice: args.voice }),
    install_narrator: (args) => {
      expect(args.component).toBe("qwen");
      status.qwen = true;
    },
    get_production: () => production(),
    get_package: () => pack,
    speak_scene: (args) => ((spoken = args), "data:audio/wav;base64,"),
  }, [project]);
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Configurações" }));
  expect(await screen.findByRole("button", { name: "Instalar Criador de vozes" })).toBeDisabled();
  await user.selectOptions(await screen.findByLabelText("Narrador"), "qwen");
  expect(saved.at(-1)).toEqual({ channelId: null, voice: { engine: "qwen", model: "documentario" } });
  expect(screen.getByRole("button", { name: "Ouvir amostra" })).toBeDisabled();
  await user.click(screen.getByRole("button", { name: "Instalar Qwen3-TTS" }));
  await vi.waitFor(() => expect(screen.getByRole("button", { name: "Ouvir amostra" })).toBeEnabled());

  await user.click(screen.getByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(areaNav(/^Identidade/));
  await user.selectOptions(await screen.findByLabelText("Narrador"), "kokoro");
  expect(saved.at(-1)).toEqual({ channelId: "c1", voice: { engine: "kokoro", model: "pm_alex" } });

  await user.click(areaNav(/^Produção/));
  await user.click(await screen.findByRole("button", { name: "Produzir Ártico" }));
  // O Kokoro fala sempre igual: não há o que refazer.
  await user.click(await screen.findByRole("button", { name: "Ouvir narração da cena 1" }));
  expect(spoken.plan).toBeNull();
  expect(screen.queryByRole("button", { name: /^Refazer/ })).not.toBeInTheDocument();
  await user.click(areaNav(/^Identidade/));
  await user.selectOptions(await screen.findByLabelText("Narrador"), "");
  expect(saved.at(-1)).toEqual({ channelId: "c1", voice: null });
  await user.click(areaNav(/^Produção/));
  await user.click(await screen.findByRole("button", { name: "Produzir Ártico" }));
  await user.click(await screen.findByRole("button", { name: "Refazer narração da cena 1" }));
  expect(spoken.plan.scenes[0].narration_take).toBe(1);
  expect(screen.getByRole("button", { name: "Salvar plano" })).toBeEnabled();
});

test("excluir canal mostra o resumo e oferece as modalidades", async () => {
  const c = channel({ name: "Canal para excluir" });
  let removed: unknown = null;
  vi.spyOn(window, "confirm").mockReturnValue(true);
  backend([c], {
    manage_channel_summary: () => ({
      videos: 2, projects: 2, molds: 1, channel_skills: 1, references: 3, dna: true,
      memories: 4, exclusive_assets: 5, scripts: 1, thumbnails: 2, renders: 3,
      history: 6, checkpoints: 1, bytes: 123456,
    }),
    manage_delete_channel: (args) => { removed = args; return 1; },
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Seus canais" }));
  await user.click(await screen.findByLabelText("Ações de Canal para excluir"));
  await user.click(screen.getByRole("menuitem", { name: "Excluir…" }));
  const dialog = await screen.findByRole("dialog", { name: "Excluir Canal para excluir" });
  expect(within(dialog).getByText("DNA audiovisual")).toBeInTheDocument();
  expect(within(dialog).getByText("Moldes")).toBeInTheDocument();
  await user.click(within(dialog).getByRole("button", { name: "Excluir somente o canal" }));
  await waitFor(() => expect(removed).toEqual({ channelId: c.id, mode: "keep_only" }));
});

test("a lixeira permite restaurar e excluir permanentemente", async () => {
  let restored = 0;
  let purged = 0;
  backend([channel()], {
    manage_list_resources: () => [],
    manage_list_trash: () => [{
      id: 7, kind: "mold", entity_id: "1", channel_id: "c1", label: "Molde antigo",
      origin: "", size: 1200, deleted_at: 1, expires_at: null, restorable: true,
    }],
    manage_get_retention: () => ({ days: 30 }),
    manage_restore_trash: (args) => {
      restored = args.id;
      return { item: {}, message: "Restaurado." };
    },
    manage_purge_trash: (args) => { purged = args.id; },
  });
  vi.spyOn(window, "confirm").mockReturnValue(true);
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Gerenciamento" }));
  await user.click(await screen.findByRole("tab", { name: "Lixeira" }));
  await user.click(await screen.findByRole("button", { name: "Restaurar" }));
  await waitFor(() => expect(restored).toBe(7));
  await user.click(await screen.findByRole("button", { name: "Excluir permanentemente" }));
  await waitFor(() => expect(purged).toBe(7));
});

test("a assinatura do Claude conecta sem pedir chave", async () => {
  let ready = false;
  let finish = () => {};
  let chosen: unknown = null;
  const provider = (kind: string, name: string, needs_key: boolean, uses_program: boolean) => ({
    kind, name, needs_key, uses_program, base_url: "", has_key: false, signed_in: false, vault_error: null,
  });
  backend([channel()], {
    get_model: () => null,
    set_model: (args) => void (chosen = args.choice),
    list_providers: () => [
      provider("claude-code", "Claude pela assinatura", false, true),
      provider("opencode-go", "OpenCode Go", true, false),
    ],
    claude_sign_in: () => new Promise<void>((resolve) => (finish = () => {
      ready = true;
      resolve();
    })),
    list_models: () => {
      if (!ready) throw { code: "authentication", message: "O Claude Code está sem login." };
      return ["opus", "sonnet"];
    },
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Modelos de IA" }));
  const claude = within(await screen.findByRole("region", { name: "Claude pela assinatura" }));
  expect(claude.queryByRole("textbox")).not.toBeInTheDocument();
  expect(claude.queryByLabelText("Chave de API")).not.toBeInTheDocument();
  expect(screen.getByLabelText("Código da assinatura")).toBeInTheDocument();
  await user.click(claude.getByRole("button", { name: "Já entrei, verificar" }));
  expect(await claude.findByText("O Claude Code está sem login.")).toBeInTheDocument();
  await user.click(claude.getByRole("button", { name: "Entrar com a conta Claude" }));
  expect(await claude.findByText(/página de login da Anthropic/)).toBeInTheDocument();
  await act(async () => finish());
  await user.selectOptions(await claude.findByLabelText("Modelo do agente"), "opus");
  expect(chosen).toEqual({ provider: "claude-code", model: "opus" });
});

test("o plano ChatGPT usa o catálogo da conta, sem chave de API", async () => {
  let active: number | null = null;
  let chosen: unknown;
  const labels: string[] = [];
  backend([channel()], {
    get_model: () => null,
    set_model: (args) => void (chosen = args.choice),
    list_providers: () => [{
      kind: "chatgpt", name: "OpenAI · ChatGPT", needs_key: false, uses_program: false,
      base_url: "", has_key: false, signed_in: active !== null, vault_error: null,
      chatgpt: { labels: [...labels], active },
    }],
    chatgpt_sign_in: ({ index }) => {
      if (index === null) labels.push("conta@example.org · 1");
      active = index ?? 0;
    },
    chatgpt_models: () => [["modelo-teste", "Modelo da conta"]],
    chatgpt_sign_out: () => { active = null; return true; },
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Modelos de IA" }));
  const panel = within(await screen.findByRole("region", { name: "OpenAI · ChatGPT" }));
  expect(panel.queryByLabelText("Chave de API")).not.toBeInTheDocument();
  expect(panel.queryByLabelText("Endereço")).not.toBeInTheDocument();
  await user.click(panel.getByRole("button", { name: "Continuar com ChatGPT" }));
  await user.click(await panel.findByRole("button", { name: "Entendi" }));
  await user.selectOptions(await panel.findByLabelText("Modelo do agente"), "modelo-teste");
  expect(chosen).toEqual({ provider: "chatgpt", model: "modelo-teste" });
  expect(panel.getByLabelText("Modelo para imagens")).toHaveTextContent("Modelo da conta");
  await user.click(panel.getByRole("button", { name: "Sair da conta" }));
  await waitFor(() => expect(panel.queryByLabelText("Modelo do agente")).not.toBeInTheDocument());
  expect(panel.getByLabelText("Conta do ChatGPT")).toHaveTextContent("conta@example.org");
});

test("a conta do OpenCode entra pelo navegador e lista os modelos", async () => {
  let signed_in = false;
  let approve = (_: boolean) => {};
  backend([channel()], {
    get_model: () => null,
    list_providers: () => [{
      kind: "opencode-go", name: "OpenCode Go", needs_key: true, uses_program: false, base_url: "", has_key: false, signed_in, vault_error: null,
    }],
    opencode_sign_in: (args) => {
      args.onRequest.onmessage({ url: "https://opencode.ai/console/device?user_code=ABCD", code: "ABCD-EFGH" });
      return new Promise((resolve) => (approve = (kept) => {
        signed_in = true;
        resolve(kept);
      }));
    },
    opencode_sign_out: () => void (signed_in = false),
    list_models: () => ["glm-5.4"],
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Modelos de IA" }));
  await user.click(await screen.findByRole("button", { name: "Entrar com a conta do OpenCode" }));
  expect(await screen.findByText("ABCD-EFGH")).toBeInTheDocument();
  expect(screen.getByText(/console\/device/)).toBeInTheDocument();
  await act(async () => approve(false));
  expect(await screen.findByText("Conta conectada")).toBeInTheDocument();
  expect(screen.getByText(/vale até você fechar/)).toBeInTheDocument();
  expect(await screen.findByLabelText("Modelo do agente")).toBeInTheDocument();
  expect(screen.queryByLabelText("Código da assinatura")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Sair da conta" }));
  expect(await screen.findByRole("button", { name: "Entrar com a conta do OpenCode" })).toBeEnabled();
});

test("vozes do VoiceStudio: instalar, escolher e ver o aviso de licença", async () => {
  let state = "absent";
  let voice = { engine: "system", model: "" };
  const all = [
    { id: "omnivoice|ab12", name: "Minha voz", engine_name: "OmniVoice", non_commercial: true },
    { id: "supertonic3|M1", name: "M1", engine_name: "Supertonic-3", non_commercial: false },
  ];
  backend([], {
    narrator_status: () => ({ voicebox: false, piper: false, listener: false, kokoro: false, qwen: false, designer: false, voices: [] }),
    get_settings: () => ({ storage_root: "/d", database: "/d/db", logs: null, version: "0.2.0" }),
    get_voice: () => voice,
    set_voice: (args) => void (voice = args.voice as typeof voice),
    voicestudio_status: () => ({ state, version: state === "running" ? "0.6.3" : null, voices: state === "running" ? all : [] }),
    open_voicestudio: () => void (state = "running"),
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Configurações" }));
  await user.selectOptions(await screen.findByLabelText("Narrador"), "voicestudio");
  expect(await screen.findByText(/voicestudio\.sh/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Ouvir amostra" })).toBeDisabled();
  state = "stopped";
  await user.click(screen.getByRole("button", { name: "Verificar de novo" }));
  await user.click(await screen.findByRole("button", { name: "Abrir VoiceStudio" }));
  await user.selectOptions(await screen.findByLabelText("Voz do VoiceStudio"), "omnivoice|ab12");
  expect(voice).toEqual({ engine: "voicestudio", model: "omnivoice|ab12" });
  expect(await screen.findByText(/só permite uso não comercial/)).toBeInTheDocument();
  await user.selectOptions(screen.getByLabelText("Voz do VoiceStudio"), "supertonic3|M1");
  await vi.waitFor(() => expect(screen.queryByText(/só permite uso não comercial/)).not.toBeInTheDocument());
  expect(screen.getByRole("button", { name: "Ouvir amostra" })).toBeEnabled();
});

test("o manual abre com capítulos, passos e nomes em destaque", async () => {
  backend([]);
  render(<App />);
  await userEvent.setup().click(await screen.findByRole("button", { name: "Manual" }));
  expect(await screen.findByRole("heading", { name: "6. Fazer um vídeo do jeito rápido" })).toBeInTheDocument();
  expect(screen.getAllByText("Fazer tudo sem perguntar")[0].tagName).toBe("STRONG");
  expect(document.querySelector(".manual")?.textContent).not.toMatch(/\*\*|`/);
});

test("tela Criar: cada tema vira um vídeo, com as escolhas do usuário", async () => {
  localStorage.clear();
  let autonomous = false;
  // O computador guarda a fila e atende um pedido de cada vez.
  const sent: { text: string; generated: boolean }[] = [];
  let queue: typeof sent = [];
  let active: RunState["active"] = null;
  const start = () => {
    const next = queue.shift();
    active = next ? { id: next.text, permission: null, conversation_id: null, text: next.text, before: 0 } : null;
    if (next) sent.push(next);
  };
  const finish: ((v: boolean) => void)[] = [];
  backend([channel()], {
    get_autonomy: () => autonomous,
    set_autonomy: (args) => void (autonomous = args.on as boolean),
    get_generator: () => ({ source: "muse-code", limit: 5, has_key: false, installed: true }),
    list_blueprints: () => [{ id: 4, title: "Mapas sóbrios", is_mold: true }],
    narrator_status: () => ({ voicebox: false, piper: false, listener: false, kokoro: true, qwen: false, designer: false, voices: [] }),
    get_voice: () => null,
    queue_messages: (args) => {
      queue = args.requests;
      start();
    },
    run_state: () => ({ active, queued: queue.length }),
    watch_run: () => new Promise((resolve) => finish.push(resolve)),
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  expect(await screen.findByRole("heading", { name: "Que vídeo você quer criar?" })).toBeInTheDocument();
  await user.click(await screen.findByLabelText("Fazer tudo sem perguntar"));
  expect(autonomous).toBe(true);
  expect(await screen.findByText(/executa comandos no seu computador/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Enviar" })).toBeDisabled();

  const open = (name: string) => user.click(document.querySelector(`summary[aria-label="${name}"]`)!);
  await open("Estilo");
  await user.click(await screen.findByRole("radio", { name: /Mapas sóbrios/ }));
  await user.click(screen.getByRole("button", { name: /^Proporção 9:16/ }));
  await open("Duração");
  await user.click(await screen.findByRole("radio", { name: "1 min" }));
  await open("Visual");
  await user.click(await screen.findByRole("radio", { name: /^Os dois/ }));
  await open("Voz e legenda");
  await user.click(await screen.findByLabelText("Mostrar legendas"));
  await user.type(screen.getByLabelText("Temas"), "A corrida pelo Ártico{Shift>}{Enter}{/Shift}O canal do Panamá");
  expect(screen.getByText(/2 temas viram 2 vídeos/)).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Enviar" }));

  await vi.waitFor(() => expect(sent).toHaveLength(1));
  expect(sent[0].generated).toBe(true);
  expect(sent[0].text).toMatch(/^A corrida pelo Ártico\n/);
  expect(sent[0].text).toContain("Formato 16:9, cerca de 60 segundos. Sem legendas");
  expect(sent[0].text).toContain('Blueprint "Mapas sóbrios"');
  // A conversa mostra o tema e as escolhas, sem as instruções.
  expect(await screen.findByText("A corrida pelo Ártico")).toBeInTheDocument();
  expect(screen.getByText("60 s")).toBeInTheDocument();
  expect(screen.queryByText(/Vá até o fim/)).not.toBeInTheDocument();
  expect(screen.getByText(/1 tema na fila/)).toBeInTheDocument();
  start();
  await act(async () => finish[0](true));
  expect(sent[1].text).toMatch(/^O canal do Panamá/);
  // A tela entra sozinha no próximo pedido.
  await vi.waitFor(() => expect(finish).toHaveLength(2), 5000);
  expect(screen.getByText("O canal do Panamá")).toBeInTheDocument();
  active = null;
  await act(async () => finish[1](true));
});

test("sem gerador ligado, o vídeo é só em código, e o roteiro pronto vai sem mudança", async () => {
  localStorage.clear();
  const sent: { text: string; generated: boolean }[] = [];
  backend([channel()], { queue_messages: (args) => void sent.push(...(args.requests as typeof sent)) });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(await screen.findByRole("tab", { name: "Roteiro e voz" }));
  await user.click(document.querySelector('summary[aria-label="Visual"]')!);
  expect(await screen.findByRole("radio", { name: /^IA generativa/ })).toBeDisabled();
  await user.type(screen.getByLabelText("Roteiro pronto"), "O gelo recuou.{Enter}");
  await vi.waitFor(() => expect(sent).toHaveLength(1));
  expect(sent[0].generated).toBe(false);
  expect(sent[0].text).toContain("sem mudar as palavras da narração");
});

test("Muse pela API: chave salva, conexão testada e limite de gasto", async () => {
  const status = { source: "off", limit: 5, has_key: false, installed: false };
  let tested = 0;
  backend([], {
    list_providers: () => [],
    get_model: () => null,
    get_generator: () => ({ ...status }),
    set_generator: (args) => void Object.assign(status, args.choice),
    save_generator_key: (args) => void (status.has_key = args.key !== null),
    test_generator: () => void tested++,
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Modelos de IA" }));
  await user.selectOptions(await screen.findByLabelText("Gerador"), "muse-code");
  expect(await screen.findByText(/dev\.meta\.ai\/install/)).toBeInTheDocument();
  await user.selectOptions(screen.getByLabelText("Gerador"), "muse-api");
  await user.type(await screen.findByLabelText("Chave da Meta Model API"), "LLM_teste");
  await user.click(screen.getByRole("button", { name: "Salvar chave do Muse" }));
  expect(await screen.findByText("Conectado")).toBeInTheDocument();
  expect([tested, status.has_key]).toEqual([1, true]);
  await user.clear(screen.getByLabelText(/^Gasto máximo/));
  await user.type(screen.getByLabelText(/^Gasto máximo/), "2,5");
  await user.click(screen.getByRole("button", { name: "Salvar limite" }));
  await vi.waitFor(() => expect(status.limit).toBe(2.5));
});

test("resposta pedida no celular aparece no computador, desde o começo", async () => {
  let emit!: (e: AgentEvent) => void;
  let finish!: (v: boolean) => void;
  let active: object | null = { id: "r1", permission: null, conversation_id: "v1", text: "Mude o título", before: 1 };
  backend([channel()], {
    run_state: () => ({ active, queued: 0 }),
    list_messages: () => [
      { id: 1, content: { role: "user", text: "Pedido antigo" }, created_at: 0 },
      { id: 2, content: { role: "user", text: "Mude o título" }, created_at: 0 },
    ],
    watch_run: (args) => {
      emit = args.onEvent.onmessage;
      return new Promise((resolve) => (finish = resolve));
    },
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  expect(await screen.findByText("Pedido antigo")).toBeInTheDocument();
  expect(screen.getAllByText("Mude o título")).toHaveLength(1);
  await vi.waitFor(() => expect(emit).toBeDefined());
  act(() => emit({ type: "text", delta: "Título trocado." }));
  expect(screen.getByText("Título trocado.")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Parar" })).toBeInTheDocument();
  active = null;
  await act(async () => finish(true));
  expect(screen.queryByRole("button", { name: "Parar" })).not.toBeInTheDocument();
});

test("celular: ligar, parear e remover", async () => {
  const status = { enabled: false, addresses: ["192.168.0.5:47810"], devices: [] as object[] };
  backend([], {
    narrator_status: () => ({ voicebox: false, piper: false, listener: false, kokoro: false, qwen: false, designer: false, voices: [] }),
    get_voice: () => ({ engine: "system", model: "" }),
    get_search_key: () => false,
    celular_status: () => ({ ...status }),
    celular_enable: (args) => ((status.enabled = args.on as boolean), { ...status }),
    celular_pair: () => ({ qr: "<svg/>", link: "vortex://parear?c=1", seconds: 300 }),
    celular_remove: () => ((status.devices = []), { ...status }),
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Configurações" }));
  await user.click(await screen.findByLabelText("Permitir o acesso pelo celular"));
  await user.click(await screen.findByRole("button", { name: "Parear um celular" }));
  expect(await screen.findByAltText("QR code de pareamento")).toBeInTheDocument();
  status.devices = [{ id: "a", name: "Moto G", created_at: 0 }];
  await user.click(await screen.findByRole("button", { name: "Remover Moto G" }, { timeout: 4000 }));
  await vi.waitFor(() => expect(screen.queryByText("Moto G")).not.toBeInTheDocument());
});

test("um link com defeito não impede as outras referências de entrarem no molde", async () => {
  const sent: string[] = [];
  let count = 0;
  backend([channel()], {
    add_reference_link: () => reference({ id: ++count }),
    download_reference: () => (count === 1 ? Promise.reject({ code: "x", message: "Vídeo privado." }) : reference({ id: count })),
    queue_messages: (args) => void sent.push(...(args.requests as { text: string }[]).map((r) => r.text)),
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  await user.click(await screen.findByRole("tab", { name: "Referências" }));
  await user.type(screen.getByLabelText(/links/i), "https://a.com/1\nhttps://a.com/2");
  await user.click(screen.getByRole("checkbox", { name: /permissão|direito/i }));
  await user.click(screen.getByRole("button", { name: "Enviar" }));
  await vi.waitFor(() => expect(sent).toHaveLength(1));
  expect(sent[0]).toMatch(/^Una todas as referências/);
  expect(await screen.findByText(/Uma referência não foi baixada.*Vídeo privado/)).toBeInTheDocument();
});

test("prepara o computador com um clique, e um erro não para os outros", async () => {
  const status = { ffmpeg: false, node: false, yt_dlp: true, engine: false, voice: false, voicebox: false, piper: true, listener: true, model: false };
  const installed: string[] = [];
  backend([channel()], {
    setup_status: () => ({ ...status }),
    install_program: ({ program }) => {
      installed.push(program);
      if (program === "ffmpeg") return Promise.reject({ code: "network", message: "Sem conexão." });
      status.node = true;
    },
    install_engine: ({ license }) => {
      expect(license).toBe(true);
      installed.push("motor");
      status.engine = true;
    },
    install_narrator: ({ component }) => void installed.push(component),
    list_providers: () => [],
  });
  const user = userEvent.setup();
  render(<App />);
  const panel = within(await screen.findByRole("region", { name: "Preparar o computador" }));
  const all = panel.getByRole("button", { name: "Instalar tudo o que falta" });
  // A licença do motor é uma decisão do usuário.
  expect(all).toBeDisabled();
  await user.click(panel.getByLabelText(/Sou pessoa física/));
  await user.click(panel.getByLabelText(/Voicebox/));
  await user.click(all);
  expect(await panel.findByText(/FFmpeg: Sem conexão/)).toBeInTheDocument();
  expect(installed).toEqual(["ffmpeg", "node", "motor"]);
  expect(panel.getByRole("button", { name: "Instalar FFmpeg" })).toBeEnabled();
  await user.click(panel.getByRole("button", { name: "Conectar IA" }));
  expect(await screen.findByRole("heading", { name: "Modelos de IA" })).toBeInTheDocument();
});

test("IA local: o modelo indicado é baixado e passa a ser usado com um clique", async () => {
  const model = (over: object) => ({
    id: "leve", name: "Leve", full_name: "Qwen3.5 2B", about: "Simples.", size: 1.9e9, memory: 8 * 2 ** 30,
    fit: "good", installed: false, missing_disk: 0, speed: null, ...over,
  });
  const models = [
    model({}),
    model({ id: "equilibrado", name: "Equilibrado", size: 3.4e9 }),
    model({ id: "maximo", name: "Máximo", fit: "no", memory: 48 * 2 ** 30 }),
    model({ id: "avancado", name: "Avançado", fit: "slow", missing_disk: 5e9 }),
  ];
  let choice: { provider: string; model: string } | null = null;
  let finish = () => {};
  backend([channel()], {
    get_model: ({ role }) => (role === "agent" ? choice : null),
    list_providers: () => [],
    local_ai_status: () => ({
      machine: { memory: 16.4e9, disk_free: 90e9, gpu: null }, supported: true, recommended: "equilibrado",
      models: models.map((m) => ({ ...m })),
    }),
    install_local_ai: ({ id }) => new Promise<void>((resolve) => (finish = () => {
      Object.assign(models.find((m) => m.id === id)!, { installed: true, speed: 8.1 });
      choice = { provider: "local", model: id };
      resolve();
    })),
    remove_local_ai: ({ id }) => {
      models.find((m) => m.id === id)!.installed = false;
      choice = null;
    },
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Modelos de IA" }));
  const local = within(await screen.findByRole("region", { name: "IA neste computador" }));
  expect(await local.findByText(/15 GB de memória, sem placa de vídeo dedicada e 90 GB livres/)).toBeInTheDocument();
  expect(local.getByText("Indicado para você: Equilibrado")).toBeInTheDocument();
  // O que não cabe aparece, com o motivo, mas não pode ser baixado.
  expect(local.getByRole("button", { name: "Baixar e usar Máximo", hidden: true })).toBeDisabled();
  expect(local.getByText(/Precisa de 48 GB de memória/)).toBeInTheDocument();
  expect(local.getByRole("button", { name: "Baixar e usar Avançado", hidden: true })).toBeDisabled();
  expect(local.getByText(/Libere mais 5 GB no disco/)).toBeInTheDocument();
  await user.click(local.getByRole("button", { name: "Baixar e usar Equilibrado" }));
  expect(local.getByRole("button", { name: "Parar" })).toBeEnabled();
  await act(async () => finish());
  expect(await local.findByText("Em uso")).toBeInTheDocument();
  expect(local.getByText(/cerca de 5 palavras por segundo/)).toBeInTheDocument();
  expect(screen.getByText("O assistente usa a IA deste computador.")).toBeInTheDocument();
  await user.click(local.getByRole("button", { name: "Apagar Equilibrado" }));
  expect(await local.findByRole("button", { name: "Baixar e usar Equilibrado" })).toBeEnabled();
});
