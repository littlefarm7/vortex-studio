import { useEffect, useState } from "react";
import { api, type AgentModel, type Provider } from "../api";
import { ErrorNote, Page, useAction } from "../ui";

const ABOUT: Record<Provider["kind"], string> = {
  ollama: "Roda neste computador, sem custo por uso. O agente precisa de um modelo com suporte a ferramentas e de contexto de 16.384 tokens ou mais (variável OLLAMA_CONTEXT_LENGTH).",
  "llama.cpp": "Roda neste computador, pelo llama-server. Abra o servidor com --jinja para permitir ferramentas.",
  anthropic: "Roda na nuvem, com cobrança por uso. Exige uma chave de API do Claude Console. Se você tem assinatura, use a opção Claude pela assinatura.",
  "opencode-go": "Roda na nuvem, com a sua assinatura OpenCode Go, sem cobrança por uso. No Console do OpenCode, abra API keys, crie um código e cole aqui uma vez. Ainda não testado com uma conta real.",
  "claude-code": "Usa a sua assinatura do Claude pelo Claude Code instalado neste computador, sem chave de API. O uso conta nos limites do seu plano. O Vortex não vê a sua senha.",
};

export function ModelsView() {
  const [providers, setProviders] = useState<Provider[]>([]);
  const [chosen, setChosen] = useState<AgentModel | null>(null);
  const [vision, setVision] = useState<AgentModel | null>(null);
  const { error, run } = useAction();
  const load = async () => {
    const [list, model, eyes] = await Promise.all([
      api.listProviders(), api.getModel("agent"), api.getModel("vision"),
    ]);
    setVision(eyes);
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
      {chosen && (
        <p>
          {vision
            ? <>Os quadros de vídeo são vistos por <strong>{vision.model}</strong>.</>
            : "Os quadros de vídeo são vistos pelo mesmo modelo. Se ele não analisa imagens, escolha outro abaixo."}
          {vision && (
            <>
              {" "}
              <button
                className="button"
                onClick={() => run(async () => { await api.setModel("vision", null); await load(); })}
              >
                Usar o modelo do agente
              </button>
            </>
          )}
        </p>
      )}
      <ErrorNote message={error} />
      {providers.map((p) => (
        <ProviderSection key={p.kind} provider={p} chosen={chosen} vision={vision} onChanged={load} />
      ))}
    </Page>
  );
}

function ProviderSection({ provider, chosen, vision, onChanged }: {
  provider: Provider;
  chosen: AgentModel | null;
  vision: AgentModel | null;
  onChanged: () => Promise<void>;
}) {
  const { kind, name } = provider;
  const [url, setUrl] = useState(provider.base_url);
  const [key, setKey] = useState("");
  const [models, setModels] = useState<string[] | null>(null);
  const { busy, error, run } = useAction();
  const canConnect = !provider.needs_key || provider.has_key || key.trim() !== "";

  const connect = () =>
    run(async () => {
      setModels(null);
      if (provider.uses_program) return setModels(await api.listModels(kind));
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
      {provider.uses_program && <ClaudeSteps />}
      <form
        className="provider"
        onSubmit={(e) => {
          e.preventDefault();
          void connect();
        }}
      >
        {provider.uses_program ? null : provider.needs_key ? (
          <label className="field">
            {kind === "opencode-go" ? "Código da assinatura" : "Chave de API"}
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
        <button className="button" disabled={busy || !canConnect}>{busy ? "Conectando…" : provider.uses_program ? "Verificar e conectar" : "Conectar"}</button>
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
          {([["agent", "Modelo do agente", chosen], ["vision", "Modelo para imagens", vision]] as const).map(
            ([role, label, choice]) => {
              const current = choice?.provider === kind ? choice.model : "";
              return (
                <label key={role} className="field">
                  {label}
                  <select
                    value={models.includes(current) ? current : ""}
                    disabled={busy}
                    onChange={(e) =>
                      run(async () => {
                        await api.setModel(role, { provider: kind, model: e.target.value });
                        await onChanged();
                      })
                    }
                  >
                    <option value="" disabled>Escolha um modelo</option>
                    {models.map((m) => <option key={m} value={m}>{m}</option>)}
                  </select>
                </label>
              );
            },
          )}
          <span className="state ok">Conectado</span>
        </div>
      )}
    </section>
  );
}

function ClaudeSteps() {
  const windows = navigator.userAgent.includes("Windows");
  return (
    <ol className="steps">
      <li>
        Instale o Claude Code. {windows ? "No PowerShell" : "No terminal"}, execute:
        <pre tabIndex={0}>{windows ? "irm https://claude.ai/install.ps1 | iex" : "curl -fsSL https://claude.ai/install.sh | bash"}</pre>
      </li>
      <li>
        Entre com a conta da sua assinatura:
        <pre tabIndex={0}>claude auth login</pre>
      </li>
      <li>Volte aqui e clique em Verificar e conectar.</li>
    </ol>
  );
}
