import { useEffect, useRef, useState } from "react";
import { api, type AgentModel, type Conversation } from "../api";
import { answer, openConversation, send, useChat, type Item } from "../assistant";
import { ErrorNote, useAction } from "../ui";

export function AssistantPanel({ channelId, onChanged, onModels, onClose }: {
  channelId: string;
  onChanged: () => Promise<void>;
  onModels: () => void;
  onClose: () => void;
}) {
  const chat = useChat(channelId);
  const [text, setText] = useState("");
  const [model, setModel] = useState<AgentModel | null | undefined>(undefined);
  const [conversations, setConversations] = useState<Conversation[]>([]);
  const [autonomous, setAutonomous] = useState(false);
  const { error, run } = useAction();
  const log = useRef<HTMLDivElement>(null);
  const follow = useRef(true);

  useEffect(() => void run(async () => setModel(await api.getModel("agent"))), []);
  useEffect(() => void run(async () => setAutonomous(await api.getAutonomy())), []);
  useEffect(
    () => void run(async () => setConversations(await api.listConversations(channelId))),
    [channelId, chat.conversationId, chat.running],
  );
  // Acompanha o texto novo, a menos que o usuário tenha subido para reler.
  useEffect(() => {
    if (follow.current && log.current) log.current.scrollTop = log.current.scrollHeight;
  }, [chat]);

  const submit = () => {
    const message = text.trim();
    if (!message || chat.running || !model) return;
    setText("");
    follow.current = true;
    void send(channelId, message, () => void onChanged());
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
            onChange={(e) => run(() => openConversation(channelId, e.target.value || null))}
          >
            <option value="">Nova conversa</option>
            {conversations.map((c) => <option key={c.id} value={c.id}>{c.title}</option>)}
          </select>
        </div>
      )}
      <div
        className="log"
        ref={log}
        role="log"
        tabIndex={0}
        aria-label="Mensagens"
        onScroll={(e) => {
          const el = e.currentTarget;
          follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
        }}
      >
        {chat.items.length === 0 && model && (
          <p className="muted">
            Peça uma tarefa para este canal, como “Escreva três ideias de abertura e salve em Scripts”.
          </p>
        )}
        {chat.items.map((item, i) => <LogItem key={i} item={item} />)}
        {chat.running && !chat.permission && <p className="muted" role="status">Trabalhando…</p>}
      </div>
      {chat.permission && (
        <div className="permission" role="alertdialog" aria-label={chat.permission.title}>
          <strong>{chat.permission.title}?</strong>
          <pre tabIndex={0}>{chat.permission.detail}</pre>
          <div className="actions">
            <button className="button primary" onClick={() => run(() => answer(channelId, true))}>Autorizar</button>
            <button className="button" onClick={() => run(() => answer(channelId, false))}>Negar</button>
          </div>
        </div>
      )}
      <ErrorNote message={error} />
      {model === null ? (
        <div className="assistant-setup">
          <p>Escolha um modelo de IA para usar o assistente.</p>
          <button className="button primary" onClick={onModels}>Escolher modelo</button>
        </div>
      ) : (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <textarea
            aria-label="Mensagem"
            rows={3}
            value={text}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                e.preventDefault();
                submit();
              }
            }}
          />
          <label className="check autonomy">
            <input
              type="checkbox"
              checked={autonomous}
              disabled={chat.running}
              onChange={(e) => {
                const on = e.target.checked;
                void run(async () => {
                  await api.setAutonomy(on);
                  setAutonomous(on);
                });
              }}
            />
            Fazer tudo sem perguntar
          </label>
          {autonomous && (
            <p className="muted autonomy-note">
              O assistente executa comandos no seu computador e substitui arquivos do canal sem pedir. Tudo fica no Histórico.
            </p>
          )}
          <div className="assistant-send">
            <button type="button" className="model-link" onClick={onModels} title="Trocar modelo">{model?.model}</button>
            {chat.running ? (
              <button type="button" className="button" onClick={() => run(() => api.cancelMessage(channelId))}>Parar</button>
            ) : (
              <button className="button primary" disabled={!text.trim() || !model}>Enviar</button>
            )}
          </div>
        </form>
      )}
    </aside>
  );
}

const TOOL_STATE = { running: "em andamento", ok: "concluído", failed: "não concluído" };

function LogItem({ item }: { item: Item }) {
  if (item.kind !== "tool") return <p className={`msg msg-${item.kind}`}>{item.text}</p>;
  const label = (
    <>
      {item.summary} <span className={item.state === "ok" ? "ok" : item.state === "failed" ? "bad" : "off"}>{TOOL_STATE[item.state]}</span>
    </>
  );
  if (!item.output) return <p className="msg msg-tool">{label}</p>;
  return (
    <details className="msg msg-tool">
      <summary>{label}</summary>
      <pre>{item.output}</pre>
    </details>
  );
}
