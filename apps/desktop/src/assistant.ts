// Estado das conversas por canal. Fica fora dos componentes para que uma
// resposta continue chegando quando o usuário abre outra tela.
import { useSyncExternalStore } from "react";
import { api, errorMessage, type AgentEvent, type ChatMessage } from "./api";

export type Item =
  | { kind: "user" | "assistant" | "notice" | "error"; text: string }
  | { kind: "tool"; id: string; summary: string; state: "running" | "ok" | "failed"; output: string };

export interface Permission {
  id: string;
  title: string;
  detail: string;
}

export interface Chat {
  conversationId: string | null;
  items: Item[];
  running: boolean;
  permission: Permission | null;
  /** Pedidos à espera. Cada um começa em uma conversa nova. */
  queue: Request[];
}

export interface Request {
  text: string;
  /** Falso impede o uso de IA generativa neste pedido. */
  generated: boolean | null;
}

const EMPTY: Chat = { conversationId: null, items: [], running: false, permission: null, queue: [] };
const chats = new Map<string, Chat>();
const listeners = new Set<() => void>();

const get = (channelId: string) => chats.get(channelId) ?? EMPTY;

function update(channelId: string, change: (chat: Chat) => Partial<Chat>) {
  const chat = get(channelId);
  chats.set(channelId, { ...chat, ...change(chat) });
  listeners.forEach((l) => l());
}

export function useChat(channelId: string): Chat {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => get(channelId),
  );
}

export function resetChats() {
  chats.clear();
}

const FILE_TOOLS: Record<string, string> = { list_files: "Listar", read_file: "Ler", write_file: "Gravar" };

function savedSummary(name: string, input: Record<string, unknown>): string {
  const value = (key: string) => (typeof input[key] === "string" ? (input[key] as string) : "");
  if (name in FILE_TOOLS) return `${FILE_TOOLS[name]} ${value("path") || "a pasta do canal"}`;
  if (name === "run_command") return `Executar ${value("program")}`;
  if (name === "create_video") return `Criar vídeo: ${value("title")}`;
  if (name === "save_memory") return "Guardar na memória do canal";
  if (name === "delete_memory") return "Excluir da memória do canal";
  if (name === "load_skill") return `Carregar Skill ${value("skill")}`;
  if (name === "read_skill_file") return `Ler ${value("path")} da Skill ${value("skill")}`;
  if (name === "run_skill_script") return `Executar ${value("script")} da Skill ${value("skill")}`;
  if (name === "save_skill") return `Salvar Skill ${value("skill")}`;
  if (name === "web_search") return `Buscar: ${value("query")}`;
  if (name === "fetch_page") return `Ler ${value("url")}`;
  if (name === "list_topics") return "Consultar o banco de pautas";
  if (name === "save_topic") return "id" in input ? "Atualizar pauta" : `Criar pauta: ${value("title")}`;
  if (name === "get_script") return "Consultar roteiros";
  if (name === "save_script") return "id" in input ? "Gravar nova versão do roteiro" : `Gravar roteiro: ${value("title")}`;
  if (name === "create_video_from_script") return "Criar o vídeo do roteiro";
  const id = typeof input.id === "number" ? input.id : null;
  if (name === "get_reference") return id === null ? "Listar as referências" : `Consultar a referência ${id}`;
  if (name === "analyze_reference") return `Analisar a referência ${id}`;
  if (name === "view_frames") return `Ver quadros da referência ${id}`;
  if (name === "get_blueprint") return "Consultar Blueprints";
  if (name === "save_blueprint") return id === null ? "Gravar Blueprint" : "Gravar nova versão do Blueprint";
  if (name === "create_production_skill") return "Gerar Skill de produção";
  const video = String(input.video ?? "").padStart(3, "0");
  if (name === "get_production") return `Consultar a produção do vídeo ${video}`;
  if (name === "save_production") return `Gravar o plano do vídeo ${video}`;
  if (name === "preview_scenes") return `Conferir cenas do vídeo ${video}`;
  if (name === "render_video") return `Renderizar o vídeo ${video}`;
  if (name === "inspect_render") return `Inspecionar o vídeo ${video}`;
  if (name === "generate_image") return `Gerar imagem: ${value("name")}`;
  if (name === "generate_video") return `Gerar vídeo: ${value("name")}`;
  if (name === "compare_style") return `Comparar o vídeo ${video} com o molde`;
  if (name === "get_package") return `Consultar o pacote do vídeo ${video}`;
  if (name === "save_package") return `Gravar o pacote do vídeo ${video}`;
  return name;
}

/** Reconstrói a conversa gravada no mesmo formato da conversa ao vivo. */
export function toItems(messages: ChatMessage[]): Item[] {
  const items: Item[] = [];
  for (const m of messages) {
    if (m.role === "user") items.push({ kind: "user", text: m.text });
    else if (m.role === "assistant") {
      if (m.text.trim()) items.push({ kind: "assistant", text: m.text });
      for (const c of m.tool_calls ?? []) {
        items.push({
          kind: "tool",
          id: c.id,
          summary: savedSummary(c.name, c.input ?? {}),
          state: "failed",
          output: "Interrompida antes de terminar.",
        });
      }
    } else {
      for (const r of m.results) {
        // O id pode se repetir entre rodadas em alguns modelos: vale o mais recente.
        const tool = items.findLast((i) => i.kind === "tool" && i.id === r.call_id);
        if (tool?.kind === "tool") {
          tool.state = r.is_error ? "failed" : "ok";
          tool.output = r.content;
        }
      }
    }
  }
  return items;
}

export async function openConversation(channelId: string, conversationId: string | null) {
  const messages = conversationId ? await api.listMessages(channelId, conversationId) : [];
  if (get(channelId).running) return;
  update(channelId, () => ({ conversationId, items: toItems(messages.map((m) => m.content)), permission: null }));
}

function apply(channelId: string, event: AgentEvent) {
  update(channelId, (chat) => {
    const items = [...chat.items];
    switch (event.type) {
      case "started":
        return { conversationId: event.conversation_id };
      case "text": {
        const last = items.at(-1);
        if (last?.kind === "assistant") items[items.length - 1] = { ...last, text: last.text + event.delta };
        else if (event.delta.trim()) items.push({ kind: "assistant", text: event.delta.trimStart() });
        return { items };
      }
      case "tool_started":
        items.push({ kind: "tool", id: event.id, summary: event.summary, state: "running", output: "" });
        return { items };
      case "permission_needed":
        return { permission: { id: event.id, title: event.title, detail: event.detail } };
      case "tool_finished": {
        const i = items.findLastIndex((x) => x.kind === "tool" && x.id === event.id);
        const tool = items[i];
        if (tool?.kind === "tool") items[i] = { ...tool, state: event.ok ? "ok" : "failed", output: event.output };
        return { items, permission: null };
      }
      case "notice":
        items.push({ kind: "notice", text: event.text });
        return { items };
    }
  });
}

/** `onAction` é chamado depois de cada ferramenta, para atualizar as telas. */
export async function send(channelId: string, text: string, onAction: () => void, generated: boolean | null = null): Promise<void> {
  const { conversationId, running } = get(channelId);
  if (running) return;
  update(channelId, (c) => ({ running: true, items: [...c.items, { kind: "user", text }] }));
  const finish = (extra: Item[]) =>
    update(channelId, (c) => ({
      running: false,
      permission: null,
      items: [
        ...c.items.map((i) =>
          i.kind === "tool" && i.state === "running" ? { ...i, state: "failed" as const, output: "Interrompida." } : i,
        ),
        ...extra,
      ],
    }));
  try {
    const completed = await api.sendMessage(channelId, conversationId, text, generated, (event) => {
      apply(channelId, event);
      if (event.type === "tool_finished") onAction();
    });
    // Parar vale para tudo o que foi pedido.
    if (!completed) update(channelId, () => ({ queue: [] }));
    finish(completed ? [] : [{ kind: "notice", text: "Resposta interrompida." }]);
  } catch (e) {
    finish([{ kind: "error", text: errorMessage(e) }]);
  }
  onAction();
  const [next, ...rest] = get(channelId).queue;
  if (!next) return;
  update(channelId, () => ({ queue: rest, conversationId: null, items: [] }));
  await send(channelId, next.text, onAction, next.generated);
}

/** Começa cada pedido em uma conversa própria, um depois do outro. */
export function sendAll(channelId: string, requests: Request[], onAction: () => void) {
  const [first, ...rest] = requests;
  if (!first) return;
  if (get(channelId).running) {
    update(channelId, (c) => ({ queue: [...c.queue, ...requests] }));
    return;
  }
  update(channelId, () => ({ queue: rest, conversationId: null, items: [] }));
  void send(channelId, first.text, onAction, first.generated);
}

export function clearQueue(channelId: string) {
  update(channelId, () => ({ queue: [] }));
}

export async function answer(channelId: string, allow: boolean) {
  const { permission } = get(channelId);
  if (!permission) return;
  update(channelId, () => ({ permission: null }));
  await api.answerPermission(permission.id, allow);
}
