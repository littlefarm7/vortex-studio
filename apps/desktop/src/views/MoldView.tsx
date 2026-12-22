import { useEffect, useState } from "react";
import { api, type Blueprint, type Channel } from "../api";
import { ErrorNote, Page, useAction } from "../ui";
import { BlueprintPage } from "./BlueprintPage";

/** O molde é o Blueprint que o canal usa como estilo de produção. */
export function MoldView({ channel, onAsk, onArea }: {
  channel: Channel;
  onAsk: (text: string) => void;
  onArea: (id: string) => void;
}) {
  const [blueprints, setBlueprints] = useState<Blueprint[] | null>(null);
  const { busy, error, run } = useAction();
  const load = async () => setBlueprints(await api.listBlueprints(channel.id));
  useEffect(() => void run(load), [channel]);

  const mold = blueprints?.find((b) => b.is_mold);
  if (mold) return <BlueprintPage channel={channel} id={mold.id} onAsk={onAsk} />;
  return (
    <Page title="Molde do canal">
      <ErrorNote message={error} />
      <p>O molde é o Blueprint que define o estilo de produção deste canal. Nenhum foi escolhido.</p>
      {blueprints?.length === 0 && (
        <button className="button primary" onClick={() => onArea("analysis")}>Ir para Engenharia reversa</button>
      )}
      <ul className="rows">
        {blueprints?.map((b) => (
          <li key={b.id}>
            <div className="row-main"><strong>{b.title}</strong><span className="muted">Versão {b.version}</span></div>
            <button
              className="button"
              disabled={busy}
              aria-label={`Usar ${b.title} como molde`}
              onClick={() =>
                run(async () => {
                  await api.setChannelMold(channel.id, b.id);
                  await load();
                })
              }
            >
              Usar como molde
            </button>
          </li>
        ))}
      </ul>
    </Page>
  );
}
