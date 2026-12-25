import { useEffect, useState } from "react";
import { api, type AgentModel, type LocalAiStatus, type LocalModel } from "../api";
import { startJob, useJobs } from "../jobs";
import { ErrorNote, useAction } from "../ui";

const gb = (bytes: number, digits = 0) =>
  `${(bytes / 1e9).toLocaleString("pt-BR", { maximumFractionDigits: digits })} GB`;
// A memória é vendida em potências de 2: 16 GB, e não 17.
const memory = (bytes: number) => `${Math.round(bytes / 2 ** 30)} GB`;

const FIT: Record<LocalModel["fit"], string> = {
  fast: "Rápido no seu computador",
  good: "Roda bem no seu computador",
  slow: "Roda, mas cada resposta demora",
  no: "Não cabe no seu computador",
};

/** IA aberta que roda aqui. O Vortex mostra a indicada e cuida do resto. */
export function LocalAi({ chosen, onChanged }: { chosen: AgentModel | null; onChanged: () => Promise<void> }) {
  const job = useJobs()["local-ai"];
  const running = job?.running === true;
  const [status, setStatus] = useState<LocalAiStatus | null>(null);
  const { busy, error, run } = useAction();
  const load = async () => setStatus(await api.localAiStatus());
  useEffect(() => void run(load), [running]);

  const used = chosen?.provider === "local" ? chosen.model : null;
  const install = (m: LocalModel) =>
    startJob("local-ai", "Preparando", async (step) => {
      await api.installLocalAi(m.id, (s) => step(s.step, s.percent));
      await onChanged();
    });
  const act = (work: () => Promise<unknown>) =>
    run(async () => {
      await work();
      await Promise.all([load(), onChanged()]);
    });

  const main = status?.models.find((m) => m.id === used) ?? status?.models.find((m) => m.id === status.recommended);
  const others = status?.models.filter((m) => m !== main) ?? [];
  const machine = status?.machine;
  const button = (m: LocalModel, primary: boolean) =>
    m.id === used ? (
      <span className="state ok">Em uso</span>
    ) : m.installed ? (
      <button className={primary ? "button primary" : "button"} disabled={busy || running} aria-label={`Usar ${m.name}`} onClick={() => act(() => api.useLocalAi(m.id))}>Usar</button>
    ) : (
      <button
        className={primary ? "button primary" : "button"}
        disabled={busy || running || m.fit === "no" || m.missing_disk > 0}
        aria-label={`Baixar e usar ${m.name}`}
        onClick={() => void install(m)}
      >
        Baixar e usar
      </button>
    );
  const facts = (m: LocalModel) => (
    <span className="muted">
      {m.full_name}. {m.installed ? `Ocupa ${gb(m.size, 1)}` : `Baixa ${gb(m.size, 1)}`}.{" "}
      {m.speed ? `Medido aqui: cerca de ${Math.max(1, Math.round(m.speed * 0.6))} palavras por segundo.` : `${FIT[m.fit]}.`}
      {m.fit === "no" && ` Precisa de ${memory(m.memory)} de memória.`}
      {m.fit !== "no" && m.missing_disk > 0 && ` Libere mais ${gb(m.missing_disk, 1)} no disco.`}
    </span>
  );
  const remove = (m: LocalModel) =>
    m.installed && (
      <button className="button" disabled={busy || running} aria-label={`Apagar ${m.name}`} onClick={() => act(() => api.removeLocalAi(m.id))}>Apagar</button>
    );

  return (
    <section aria-label="IA neste computador">
      <h2>IA grátis neste computador</h2>
      <p className="muted">
        Sem conta, sem custo e sem enviar nada para fora. Depois de baixar, funciona sem internet. Um modelo local é mais
        simples que os das assinaturas: para vídeos longos ou complexos, prefira uma delas.
      </p>
      {!status && !error && <p className="muted" role="status">Verificando o seu computador…</p>}
      {machine && (
        <p>
          Seu computador: {memory(machine.memory)} de memória
          {machine.gpu ? (machine.gpu.shared ? `, ${machine.gpu.name}` : `, placa ${machine.gpu.name} de ${memory(machine.gpu.memory)}`) : ", sem placa de vídeo dedicada"}
          {" "}e {gb(machine.disk_free)} livres no disco.
        </p>
      )}
      {status && !status.supported && <p>Este sistema ainda não tem suporte. Use uma das opções abaixo.</p>}
      {status?.supported && !main && (
        <p>Este computador tem pouca memória para uma IA local. Use uma assinatura, logo abaixo.</p>
      )}
      {status?.supported && main && (
        <div className="local-pick">
          <div className="row-main">
            <strong>{main.id === used ? main.name : `Indicado para você: ${main.name}`}</strong>
            <span>{main.about}</span>
            {facts(main)}
          </div>
          <div className="actions">{button(main, true)}{remove(main)}</div>
        </div>
      )}
      {running && (
        <div className="player">
          <p className="muted" role="status">{job.step}{job.percent === null ? "…" : `, ${job.percent}%`}</p>
          <progress max={100} value={job.percent ?? undefined} aria-label="Download do modelo" />
          <div className="actions">
            <button className="button" onClick={() => run(() => api.cancelProduction("local-ai"))}>Parar</button>
          </div>
          <p className="muted">Se parar, o que já foi baixado é aproveitado.</p>
        </div>
      )}
      <ErrorNote message={error ?? job?.error ?? null} />
      {status?.supported && others.length > 0 && (
        <details>
          <summary>Ver outros modelos</summary>
          <ul className="rows">
            {others.map((m) => (
              <li key={m.id}>
                <div className="row-main">
                  <strong>{m.name}</strong>
                  <span>{m.about}</span>
                  {facts(m)}
                </div>
                {button(m, false)}
                {remove(m)}
              </li>
            ))}
          </ul>
        </details>
      )}
    </section>
  );
}
