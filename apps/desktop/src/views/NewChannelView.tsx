import { useEffect, useState } from "react";
import { api, pickFolder, type Channel } from "../api";
import { ErrorNote, Page, useAction } from "../ui";
import { EMPTY_IDENTITY, IdentityFields } from "./IdentityFields";

export function NewChannelView({ onCreated }: { onCreated: (channel: Channel) => Promise<void> }) {
  const [identity, setIdentity] = useState(EMPTY_IDENTITY);
  const [parent, setParent] = useState<string | null>(null);
  const [root, setRoot] = useState("");
  const { busy, error, run } = useAction();

  useEffect(() => {
    api.getSettings().then((s) => setRoot(s.storage_root), () => setRoot(""));
  }, []);

  return (
    <Page title="Novo canal">
      <form
        className="form"
        onSubmit={(e) => {
          e.preventDefault();
          void run(async () => onCreated(await api.createChannel(identity, parent)));
        }}
      >
        <IdentityFields value={identity} onChange={setIdentity} />
        <div className="field">
          Local da pasta
          <p className="path">{parent ?? (root ? `${root} (em Channels)` : "Diretório principal")}</p>
          <div className="actions">
            <button
              type="button"
              className="button"
              onClick={() =>
                run(async () => {
                  const dir = await pickFolder("Onde criar a pasta do canal", root || undefined);
                  if (dir) setParent(dir);
                })
              }
            >
              Escolher outro local
            </button>
            {parent && (
              <button type="button" className="button" onClick={() => setParent(null)}>
                Usar diretório principal
              </button>
            )}
          </div>
        </div>
        <ErrorNote message={error} />
        <button className="button primary" disabled={busy || !identity.name.trim()}>Criar canal</button>
      </form>
    </Page>
  );
}
