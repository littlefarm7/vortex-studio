import { mockIPC } from "@tauri-apps/api/mocks";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, test } from "vitest";
import { App } from "./App";
import type { AgentEvent, Channel, Project, Scene, ScriptView, Skill, Topic, VideoRef } from "./api";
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
    if (cmd === "get_model") return { provider: "ollama", model: "modelo-local" };
    if (cmd === "list_conversations" || cmd === "list_memories" || cmd === "list_skills" || cmd === "list_sources" || cmd === "list_blueprints" || cmd === "list_references") return [];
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
  await screen.findByRole("heading", { name: "Geopolítica Oculta" });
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

test("áreas não implementadas informam o estado e não têm ações", async () => {
  backend([channel()]);
  const user = userEvent.setup();
  const { container } = render(<App />);
  await user.click(await screen.findByRole("button", { name: "Geopolítica Oculta" }));
  const planned = AREAS.filter((a) => a.planned);
  expect(AREAS).toHaveLength(12);
  for (const area of planned) {
    await user.click(areaNav(new RegExp(`^${area.label}`)));
    expect(screen.getByRole("heading", { name: area.label })).toBeInTheDocument();
    expect(screen.getByText(/Ainda não disponível/)).toBeInTheDocument();
    expect(container.querySelectorAll(".workspace-main button")).toHaveLength(0);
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
  backend([channel()], {
    list_references: () => [{ ...ref }],
    detect_tools: () => [{ id: "yt-dlp", version: "1" }, { id: "whisper", version: null }],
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
});
