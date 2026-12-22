import { useEffect, useState } from "react";
import { api, type AgentModel, type Provider } from "../api";
import { ErrorNote, Page, useAction } from "../ui";

const ABOUT: Record<Provider["kind"], string> = {
  ollama: "Roda neste computador, sem custo por uso. O agente precisa de um modelo com suporte a ferramentas e de contexto de 16.384 tokens ou mais (variável OLLAMA_CONTEXT_LENGTH).",
  "llama.cpp": "Roda neste computador, pelo llama-server. Abra o servidor com --jinja para permitir ferramentas.",
  anthropic: "Roda na nuvem, com cobrança por uso. Use uma chave de API do Claude Console; a assinatura do Claude não vale aqui.",
  "opencode-go": "Roda na nuvem, pela assinatura OpenCode Go. Use a chave de API da sua conta OpenCode. Integração ainda não testada com uma conta real.",
};

export function ModelsView() {
  const [providers, setProviders] = useState<Provider[]>([]);
  const [chosen, setChosen] = useState<AgentModel | null>(null);
  const { error, run } = useAction();
  const load = async () => {
    const [list, model] = await Promise.all([api.listProviders(), api.getAgentModel()]);
    setProviders(list);
    setChosen(model);
  };
  useEffect(() => void run(load), []);

  return (
    <Page title="Modelos de IA">
      <p>
        {chosen
          ? <>O agente usa <strong>{chosen.model}</strong>, de {providers.find((p) => p.kind === chosen.provider)?.name ?? chosen.provider}.</>
          : "Nenhum modelo escolhido. Conecte um provedor e escolha um modelo."}
      </p>
      <ErrorNote message={error} />
      {providers.map((p) => (
        <ProviderSection key={p.kind} provider={p} chosen={chosen} onChanged={load} />
      ))}
    </Page>
  );
}

function ProviderSection({ provider, chosen, onChanged }: {
  provider: Provider;
  chosen: AgentModel | null;
  onChanged: () => Promise<void>;
}) {
  const { kind, name } = provider;
  const [url, setUrl] = useState(provider.base_url);
  const [key, setKey] = useState("");
  const [models, setModels] = useState<string[] | null>(null);
  const { busy, error, run } = useAction();
  const current = chosen?.provider === kind ? chosen.model : "";
  const canConnect = !provider.needs_key || provider.has_key || key.trim() !== "";

  const connect = () =>
    run(async () => {
      setModels(null);
      if (!provider.needs_key) await api.saveProviderUrl(kind, url);
      else if (key.trim()) {
        await api.saveProviderKey(kind, key);
        setKey("");
        await onChanged();
      }
      setModels(await api.listModels(kind));
    });

  return (
    <section aria-label={name}>
      <h2>{name}</h2>
      <p className="muted">{ABOUT[kind]}</p>
      <form
        className="provider"
        onSubmit={(e) => {
          e.preventDefault();
          void connect();
        }}
      >
        {provider.needs_key ? (
          <label className="field">
            Chave de API
            <input
              type="password"
              autoComplete="off"
              value={key}
              placeholder={provider.has_key ? "Chave salva. Digite para substituir." : ""}
              onChange={(e) => setKey(e.target.value)}
            />
          </label>
        ) : (
          <label className="field">
            Endereço
            <input value={url} onChange={(e) => setUrl(e.target.value)} />
          </label>
        )}
        <button className="button" disabled={busy || !canConnect}>{busy ? "Conectando…" : "Conectar"}</button>
        {provider.has_key && (
          <button
            type="button"
            className="button"
            disabled={busy}
            onClick={() =>
              run(async () => {
                await api.removeProviderKey(kind);
                setModels(null);
                await onChanged();
              })
            }
          >
            Excluir chave
          </button>
        )}
      </form>
      {provider.needs_key && (
        <p className="muted">
          {provider.vault_error ?? "A chave fica no cofre de senhas do sistema operacional."}
        </p>
      )}
      <ErrorNote message={error} />
      {models?.length === 0 && <p>Conectado, mas nenhum modelo está instalado.</p>}
      {models && models.length > 0 && (
        <div className="provider">
          <label className="field">
            Modelo do agente
            <select
              value={models.includes(current) ? current : ""}
              disabled={busy}
              onChange={(e) =>
                run(async () => {
                  await api.setAgentModel({ provider: kind, model: e.target.value });
                  await onChanged();
                })
              }
            >
              <option value="" disabled>Escolha um modelo</option>
              {models.map((m) => <option key={m} value={m}>{m}</option>)}
            </select>
          </label>
          <span className="state ok">Conectado</span>
        </div>
      )}
    </section>
  );
}
