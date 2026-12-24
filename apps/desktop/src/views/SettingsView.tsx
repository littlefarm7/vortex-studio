import { useEffect, useState } from "react";
import { api, pickFolder, type Settings } from "../api";
import { isPhone } from "../phone";
import { ErrorNote, Page, useAction } from "../ui";
import { PhoneSettings } from "./PhoneSettings";
import { VoiceSettings } from "./VoiceSettings";

export function SettingsView() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const { busy, error, run } = useAction();
  useEffect(() => void run(async () => setSettings(await api.getSettings())), []);

  return (
    <Page title="Configurações">
      <ErrorNote message={error} />
      {settings && (
        <>
          <section>
            <h2>Diretório principal</h2>
            <p className="path">{settings.storage_root}</p>
            <p className="muted">
              Novos canais são criados aqui, em Channels. Mudar este local não move os canais que já existem.
            </p>
            <button
              className="button"
              disabled={busy}
              onClick={() =>
                run(async () => {
                  const dir = await pickFolder("Diretório principal do Vortex Studio", settings.storage_root);
                  if (dir) setSettings(await api.setStorageRoot(dir));
                })
              }
            >
              Alterar diretório
            </button>
          </section>
          {!isPhone && <PhoneSettings />}
          <VoiceSettings />
          <SearchKey />
          <section>
            <h2>Dados do aplicativo</h2>
            <dl>
              <dt>Banco de dados</dt>
              <dd className="path">{settings.database}</dd>
              <dt>Registros de execução</dt>
              <dd className="path">{settings.logs ?? "Indisponível"}</dd>
              <dt>Versão</dt>
              <dd>{settings.version}</dd>
            </dl>
          </section>
        </>
      )}
    </Page>
  );
}

function SearchKey() {
  const [saved, setSaved] = useState(false);
  const [key, setKey] = useState("");
  const { busy, error, run } = useAction();
  useEffect(() => void run(async () => setSaved(await api.getSearchKey())), []);
  return (
    <section aria-label="Busca na web">
      <h2>Busca na web</h2>
      <p className="muted">
        Opcional. Notícias e enciclopédia funcionam sem chave. A busca geral usa o Brave Search, que cobra por uso.
        Consulte o preço no site deles antes de criar a chave. Ela fica no cofre de senhas do sistema.
      </p>
      <form
        className="provider"
        onSubmit={(e) => {
          e.preventDefault();
          void run(async () => {
            await api.saveSearchKey(key);
            setKey("");
            setSaved(true);
          });
        }}
      >
        <label className="field">
          Chave do Brave Search
          <input
            type="password"
            autoComplete="off"
            value={key}
            placeholder={saved ? "Chave salva. Digite para substituir." : ""}
            onChange={(e) => setKey(e.target.value)}
          />
        </label>
        <button className="button" disabled={busy || !key.trim()}>Salvar chave</button>
        {saved && (
          <button
            type="button"
            className="button"
            disabled={busy}
            onClick={() =>
              run(async () => {
                await api.removeSearchKey();
                setSaved(false);
              })
            }
          >
            Excluir chave
          </button>
        )}
      </form>
      <ErrorNote message={error} />
    </section>
  );
}
