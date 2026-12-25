import { isPhone, openPage } from "../phone";
import { useEffect, useState } from "react";
import { api, type AgentModel, type GeneratorStatus, type Provider } from "../api";
import { startJob, useJobs } from "../jobs";
import { ErrorNote, Page, useAction } from "../ui";
import { LocalAi } from "./LocalAi";

const ABOUT: Record<Provider["kind"], string> = {
  local: "",
  ollama: "Para quem já usa o Ollama. Roda neste computador, sem custo por uso. O agente precisa de um modelo com suporte a ferramentas e de contexto de 16.384 tokens ou mais (variável OLLAMA_CONTEXT_LENGTH).",
  "llama.cpp": "Para quem já usa o llama-server. Abra o servidor com --jinja para permitir ferramentas.",
  anthropic: "Roda na nuvem, com cobrança por uso. Exige uma chave de API do Claude Console. Se você tem assinatura, use a opção Claude pela assinatura.",
  "opencode-go": "Roda na nuvem, com a sua assinatura OpenCode Go, sem cobrança por uso. Entre com a sua conta pelo navegador; o Vortex não vê a sua senha.",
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
        {chosen?.provider === "local"
          ? "O assistente usa a IA deste computador."
          : chosen
          ? <>O agente usa <strong>{chosen.model}</strong>, de {providers.find((p) => p.kind === chosen.provider)?.name ?? chosen.provider}.</>
          : "Nenhuma IA escolhida. Baixe uma grátis para este computador ou conecte a sua assinatura."}
      </p>
      {chosen && (chosen.provider !== "local" || vision) && (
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
      <LocalAi chosen={chosen} onChanged={load} />
      {providers.map((p) => (
        <ProviderSection key={p.kind} provider={p} chosen={chosen} vision={vision} onChanged={load} />
      ))}
      <MediaGenerator />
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
  const canConnect = !provider.needs_key || provider.has_key || provider.signed_in || key.trim() !== "";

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

  const access = (
    <>
      <form
        className="provider"
        onSubmit={(e) => {
          e.preventDefault();
          void connect();
        }}
      >
        {provider.uses_program || provider.signed_in ? null : provider.needs_key ? (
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
        <button className="button" disabled={busy || !canConnect}>{busy ? "Conectando…" : provider.uses_program ? "Já entrei, verificar" : provider.signed_in ? "Ver modelos" : "Conectar"}</button>
        {provider.has_key && !provider.signed_in && (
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
      {provider.needs_key && !provider.signed_in && (
        <p className="muted">
          {provider.vault_error ?? "A chave fica no cofre de senhas do sistema operacional."}
        </p>
      )}
    </>
  );

  return (
    <section aria-label={name}>
      <h2>{name}</h2>
      <p className="muted">{ABOUT[kind]}</p>
      {provider.uses_program && <ClaudeAccount onSignedIn={connect} />}
      {kind === "opencode-go" && (
        <OpencodeAccount
          signedIn={provider.signed_in}
          onChanged={async () => {
            setModels(null);
            await onChanged();
          }}
          onSignedIn={connect}
        />
      )}
      {kind === "opencode-go" && !provider.signed_in
        ? <details open={provider.has_key}><summary>Usar um código em vez do login</summary>{access}</details>
        : access}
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

/** Muse, da Meta. Desligado até o usuário escolher. */
function MediaGenerator() {
  const [status, setStatus] = useState<GeneratorStatus | null>(null);
  const [key, setKey] = useState("");
  const [limit, setLimit] = useState("");
  const [works, setWorks] = useState(false);
  const { busy, error, run } = useAction();
  const windows = navigator.userAgent.includes("Windows");
  const load = async () => {
    const found = await api.getGenerator();
    setStatus(found);
    setLimit(String(found.limit));
  };
  useEffect(() => void run(load), []);
  const act = (work: () => Promise<unknown>) => {
    setWorks(false);
    return run(async () => {
      await work();
      await load();
    });
  };
  const test = async () => {
    await api.testGenerator();
    setWorks(true);
  };
  if (!status) return <ErrorNote message={error} />;
  const amount = Number(limit.replace(",", "."));
  return (
    <section aria-label="Imagem e vídeo por IA">
      <h2>Imagem e vídeo por IA</h2>
      <p className="muted">
        Opcional. Com o Muse Image e o Muse Video, da Meta, o assistente também cria cenas filmadas. A escolha é feita em cada
        vídeo, no menu Visual da tela Criar. Os textos e imagens do pedido são enviados à Meta.
      </p>
      <div className="provider">
        <label className="field">
          Gerador
          <select
            value={status.source}
            disabled={busy}
            onChange={(e) => act(() => api.setGenerator(e.target.value as GeneratorStatus["source"], status.limit))}
          >
            <option value="off">Desligado</option>
            <option value="muse-code">Muse pela assinatura, com o Muse Code</option>
            <option value="muse-api">Muse pela API, pago por uso</option>
          </select>
        </label>
        {status.source !== "off" && (
          <button className="button" disabled={busy || (status.source === "muse-api" && !status.has_key)} onClick={() => run(test)}>
            {busy ? "Verificando…" : "Testar conexão"}
          </button>
        )}
        {works && <span className="state ok">Conectado</span>}
      </div>
      {status.source === "muse-code" && (
        <ol className="steps">
          <li>
            {status.installed ? "O Muse Code está instalado." : <>Instale o Muse Code. {windows ? "No PowerShell" : "No terminal"}, execute:</>}
            {!status.installed && <pre className="command" tabIndex={0}>{windows ? "irm https://dev.meta.ai/install.ps1 | iex" : "curl -fsSL https://dev.meta.ai/install.sh | bash"}</pre>}
          </li>
          <li>Execute <code>muse</code> no terminal e entre pelo navegador com a conta da assinatura.</li>
          <li>Volte aqui e clique em Testar conexão.</li>
        </ol>
      )}
      {status.source === "muse-api" && (
        <>
          <form
            className="provider"
            onSubmit={(e) => {
              e.preventDefault();
              void act(async () => {
                await api.saveGeneratorKey(key);
                setKey("");
                await test();
              });
            }}
          >
            <label className="field">
              Chave da Meta Model API
              <input type="password" autoComplete="off" value={key} placeholder={status.has_key ? "Chave salva. Digite para substituir." : ""} onChange={(e) => setKey(e.target.value)} />
            </label>
            <button className="button" disabled={busy || !key.trim()}>Salvar chave do Muse</button>
            {status.has_key && <button type="button" className="button" disabled={busy} onClick={() => act(() => api.saveGeneratorKey(null))}>Excluir chave do Muse</button>}
          </form>
          <p className="muted">
            Crie a chave em dev.meta.ai. Ela fica no cofre de senhas do sistema. Preço da Meta em dezembro de 2026: US$ 0,08 por
            segundo de vídeo e US$ 0,01 por imagem. Um vídeo de 40 segundos todo gerado custa perto de US$ 3,20.
          </p>
          <form
            className="provider"
            onSubmit={(e) => {
              e.preventDefault();
              void act(() => api.setGenerator(status.source, amount));
            }}
          >
            <label className="field">
              Gasto máximo por pedido, em dólares
              <input inputMode="decimal" value={limit} onChange={(e) => setLimit(e.target.value)} />
            </label>
            <button className="button" disabled={busy || !(amount > 0) || amount === status.limit}>Salvar limite</button>
          </form>
        </>
      )}
      <ErrorNote message={error} />
    </section>
  );
}

function ClaudeAccount({ onSignedIn }: { onSignedIn: () => Promise<unknown> }) {
  const job = useJobs()["claude-login"];
  const { error, run } = useAction();
  const waiting = job?.running === true;
  const windows = navigator.userAgent.includes("Windows");
  return (
    <>
      <div className="actions">
        <button
          className="button primary"
          disabled={waiting}
          onClick={() =>
            startJob("claude-login", "Esperando o login", async () => {
              await api.claudeSignIn();
              await onSignedIn();
            })
          }
        >
          Entrar com a conta Claude
        </button>
        {waiting && <button className="button" onClick={() => run(() => api.cancelProduction("claude-login"))}>Cancelar</button>}
      </div>
      {waiting && (
        <p role="status">
          O Claude Code abriu a página de login da Anthropic no navegador{isPhone && " do computador"}. Entre com a conta da sua assinatura e volte aqui.
        </p>
      )}
      <ErrorNote message={error ?? job?.error ?? null} />
      <details open={job?.error?.includes("não está instalado")}>
        <summary>Instalar o Claude Code</summary>
        <p className="muted">
          É necessário uma vez. {windows ? "No PowerShell" : "No terminal"}, execute o comando abaixo e volte aqui.
        </p>
        <pre className="command" tabIndex={0}>{windows ? "irm https://claude.ai/install.ps1 | iex" : "curl -fsSL https://claude.ai/install.sh | bash"}</pre>
        <p className="muted">Se o navegador não abrir pelo botão, entre pelo terminal:</p>
        <pre className="command" tabIndex={0}>claude auth login</pre>
      </details>
    </>
  );
}

function OpencodeAccount({ signedIn, onChanged, onSignedIn }: {
  signedIn: boolean;
  onChanged: () => Promise<void>;
  onSignedIn: () => Promise<unknown>;
}) {
  const job = useJobs()["opencode-login"];
  const [request, setRequest] = useState<{ url: string; code: string } | null>(null);
  const [temporary, setTemporary] = useState(false);
  const { busy, error, run } = useAction();
  const waiting = job?.running === true;
  const signIn = () =>
    startJob("opencode-login", "Abrindo o navegador", async () => {
      setRequest(null);
      try {
        setTemporary(!(await api.opencodeSignIn(setRequest)));
      } finally {
        setRequest(null);
      }
      await onChanged();
      await onSignedIn();
    });
  if (signedIn) {
    return (
      <>
        <div className="actions">
          <span className="state ok">Conta conectada</span>
          <button
            className="button"
            disabled={busy}
            onClick={() =>
              run(async () => {
                await api.opencodeSignOut();
                await onChanged();
              })
            }
          >
            Sair da conta
          </button>
        </div>
        {temporary && (
          <p className="muted">
            O cofre de senhas do sistema não está disponível. O login vale até você fechar o aplicativo. Para guardar, instale
            e desbloqueie o GNOME Keyring ou o KWallet.
          </p>
        )}
        <ErrorNote message={error} />
      </>
    );
  }
  return (
    <>
      <div className="actions">
        <button className="button primary" disabled={waiting} onClick={signIn}>Entrar com a conta do OpenCode</button>
        {waiting && <button className="button" onClick={() => run(() => api.cancelProduction("opencode-login"))}>Cancelar</button>}
      </div>
      {waiting && (
        <div role="status">
          {request ? (
            <>
              <p>
                No navegador, confira se o código é <strong>{request.code}</strong>, escolha a área de trabalho que tem a
                assinatura Go e aprove.
              </p>
              {isPhone && <button className="button" onClick={() => openPage(request.url)}>Abrir a página neste celular</button>}
              <p className="muted">Se a página não abriu, copie este endereço:</p>
              <p className="path">{request.url}</p>
            </>
          ) : (
            <p className="muted">Abrindo o navegador…</p>
          )}
        </div>
      )}
      <ErrorNote message={error ?? job?.error ?? null} />
    </>
  );
}
