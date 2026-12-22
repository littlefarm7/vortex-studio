import { useEffect, useState } from "react";
import { api, pickFolder, type Settings } from "../api";
import { ErrorNote, Page, useAction } from "../ui";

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
