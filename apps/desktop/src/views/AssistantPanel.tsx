import { useEffect, useState } from "react";
import { api, type AgentModel, type Channel, type Conversation, type Project } from "../api";
import { openConversation, send, useChat } from "../assistant";
import { ErrorNote, useAction } from "../ui";
import { Autonomy } from "./Autonomy";
import { ChatLog } from "./ChatLog";
import { Composer } from "./Composer";

/** Conversa ao lado das outras telas. A mesma da tela Criar. */
export function AssistantPanel({ channel, projects, onChanged, onModels, onClose, onOpenVideo }: {
  channel: Channel;
  projects: Project[];
  onChanged: () => Promise<void>;
  onModels: () => void;
  onClose: () => void;
  onOpenVideo: (id: string) => void;
}) {
  const chat = useChat(channel.id);
  const [text, setText] = useState("");
  const [model, setModel] = useState<AgentModel | null | undefined>(undefined);
  const [conversations, setConversations] = useState<Conversation[]>([]);
  const { error, run } = useAction();
  useEffect(() => void run(async () => setModel(await api.getModel("agent"))), []);
  useEffect(
    () => void run(async () => setConversations(await api.listConversations(channel.id))),
    [channel.id, chat.conversationId, chat.running],
  );
  const submit = () => {
    const message = text.trim();
    if (!message || chat.running || !model) return;
    setText("");
    void send(channel.id, message, () => void onChanged());
  };
  return (
    <aside className="assistant" aria-label="Assistente">
      <header>
        <h2>Assistente</h2>
        <button className="button" onClick={onClose}>Fechar</button>
      </header>
      {conversations.length > 0 && (
        <div className="assistant-bar">
          <select
            aria-label="Conversa"
            value={chat.conversationId ?? ""}
            disabled={chat.running}
            onChange={(e) => run(() => openConversation(channel.id, e.target.value || null))}
          >
            <option value="">Nova conversa</option>
            {conversations.map((c) => <option key={c.id} value={c.id}>{c.title}</option>)}
          </select>
        </div>
      )}
      <ChatLog channel={channel} chat={chat} projects={projects} onOpenVideo={onOpenVideo} />
      <ErrorNote message={error} />
      {model === null ? (
        <div className="assistant-setup">
          <p>Escolha um modelo de IA para usar o assistente.</p>
          <button className="button primary" onClick={onModels}>Escolher modelo</button>
        </div>
      ) : (
        <div className="dock">
          <Composer
            label="Mensagem" placeholder="Peça uma tarefa para este canal" rows={2} value={text} onChange={setText} onSubmit={submit}
            onStop={() => void run(() => api.cancelMessage(channel.id))} running={chat.running} disabled={!text.trim() || !model || chat.running}
          >
            <button type="button" className="link" onClick={onModels} title="Trocar modelo">{model?.model}</button>
            <Autonomy disabled={chat.running} />
          </Composer>
        </div>
      )}
    </aside>
  );
}
