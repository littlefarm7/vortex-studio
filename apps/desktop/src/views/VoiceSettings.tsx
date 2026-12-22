import { useEffect, useState } from "react";
import {
  api, pickFile,
  type Channel, type NarratorComponent, type NarratorStatus, type Voice,
} from "../api";
import { startJob, useJobs } from "../jobs";
import { ErrorNote, useAction } from "../ui";

const ENGINES: Record<Voice["engine"], string> = {
  qwen: "Qwen, mais expressiva",
  kokoro: "Kokoro, rápida",
  system: "Voz do sistema, robótica",
  piper: "Piper, com arquivo próprio",
  none: "Nenhuma, vou gravar",
};

const COMPONENTS: { id: NarratorComponent; name: string; about: string; size: string }[] = [
  {
    id: "kokoro",
    name: "Kokoro",
    about: "Voz natural e rápida, mesmo sem placa de vídeo.",
    size: "Baixa cerca de 500 MB.",
  },
  {
    id: "qwen",
    name: "Qwen3-TTS",
    about: "Voz mais expressiva. Sem placa de vídeo NVIDIA, um minuto de fala leva alguns minutos.",
    size: "Baixa cerca de 3 GB; com placa NVIDIA, até 6 GB. Use um computador com 8 GB de memória ou mais.",
  },
  {
    id: "designer",
    name: "Criador de vozes",
    about: "Cria vozes novas para o Qwen a partir de uma descrição.",
    size: "Baixa mais 4,5 GB. Use um computador com 16 GB de memória.",
  },
];

const natural = (engine: Voice["engine"]) => engine === "qwen" || engine === "kokoro";

/** Estado dos narradores; recarrega quando uma instalação termina. */
function useNarrator() {
  const running = useJobs().narrator?.running === true;
  const [status, setStatus] = useState<NarratorStatus | null>(null);
  const { error, run } = useAction();
  const load = () => run(async () => setStatus(await api.narratorStatus()));
  useEffect(() => void load(), [running]);
  return { status, error, load };
}

export function VoiceSettings() {
  const { status, error, load } = useNarrator();
  return (
    <section aria-label="Narração">
      <h2>Narração</h2>
      <p className="muted">
        A voz é gerada neste computador, sem custo por uso. Cada canal pode ter a sua, em Identidade do canal. Se
        publicar, confira se a plataforma pede para avisar que a voz é sintética.
      </p>
      <ErrorNote message={error} />
      {status && (
        <>
          <VoicePicker status={status} channelId={null} />
          <Components status={status} onChanged={load} />
        </>
      )}
    </section>
  );
}

export function ChannelVoice({ channel }: { channel: Channel }) {
  const { status, error } = useNarrator();
  return (
    <section aria-label="Voz do canal">
      <h2>Voz do canal</h2>
      <ErrorNote message={error} />
      {status && <VoicePicker key={channel.id} status={status} channelId={channel.id} />}
    </section>
  );
}

function VoicePicker({ status, channelId }: { status: NarratorStatus; channelId: string | null }) {
  // Nulo só em um canal: usa a voz de Configurações.
  const [voice, setVoice] = useState<Voice | null | undefined>(undefined);
  const [sample, setSample] = useState("");
  const [step, setStep] = useState("");
  const { busy, error, run } = useAction();
  useEffect(() => void run(async () => setVoice(await api.getVoice(channelId))), [channelId]);
  if (voice === undefined) return <ErrorNote message={error} />;

  const change = (next: Voice | null) =>
    run(async () => {
      setSample("");
      await api.setVoice(channelId, next);
      setVoice(next);
    });
  const voices = status.voices.filter((v) => v.engine === voice?.engine);
  const missing = voice !== null && natural(voice.engine) && !status[voice.engine as "qwen" | "kokoro"];
  const known = voices.some((v) => v.id === voice?.model);
  return (
    <>
      <div className="provider">
        <label className="field">
          Narrador
          <select
            value={voice?.engine ?? ""}
            disabled={busy}
            onChange={(e) => {
              const engine = e.target.value as Voice["engine"] | "";
              void change(engine ? { engine, model: status.voices.find((v) => v.engine === engine)?.id ?? "" } : null);
            }}
          >
            {channelId && <option value="">Usar o de Configurações</option>}
            {Object.entries(ENGINES).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
          </select>
        </label>
        {voice && natural(voice.engine) && (
          <label className="field">
            Voz
            <select value={known ? voice.model : ""} disabled={busy} onChange={(e) => change({ ...voice, model: e.target.value })}>
              {!known && <option value="" disabled>Escolha uma voz</option>}
              {voices.map((v) => <option key={v.id} value={v.id}>{v.name}</option>)}
            </select>
          </label>
        )}
        {voice?.engine === "piper" && (
          <button
            className="button"
            disabled={busy}
            onClick={() =>
              run(async () => {
                const model = await pickFile("Voz do Piper", "Modelo de voz", ["onnx"]);
                if (model) await change({ ...voice, model });
              })
            }
          >
            Escolher arquivo da voz
          </button>
        )}
        {voice && voice.engine !== "none" && (
          <button
            className="button"
            disabled={busy || missing}
            onClick={() =>
              run(async () => {
                setSample("");
                setStep("Preparando a voz");
                setSample(await api.speakSample(voice, (s) => setStep(s.step)));
              })
            }
          >
            Ouvir amostra
          </button>
        )}
      </div>
      {missing && <p className="muted">Este narrador não está instalado. {channelId ? "Instale-o em Configurações." : "Instale-o abaixo."}</p>}
      {voice?.engine === "piper" && voice.model && <p className="path">{voice.model}</p>}
      {busy && step && <p className="muted" role="status">{step}…</p>}
      {sample && <audio controls autoPlay src={sample} />}
      <ErrorNote message={error} />
    </>
  );
}

function Components({ status, onChanged }: { status: NarratorStatus; onChanged: () => void }) {
  const job = useJobs().narrator;
  const running = job?.running === true;
  const { busy, error, run } = useAction();
  return (
    <>
      <h3>Narradores naturais</h3>
      <ul className="rows">
        {COMPONENTS.map((c) => (
          <li key={c.id}>
            <div className="row-main">
              <strong>{c.name}</strong>
              <span>{c.about}</span>
              {!status[c.id] && <span className="muted">{c.size}</span>}
            </div>
            {status[c.id] ? (
              <button
                className="button"
                disabled={busy || running}
                aria-label={`Remover ${c.name}`}
                onClick={() =>
                  run(async () => {
                    await api.uninstallNarrator(c.id);
                    onChanged();
                  })
                }
              >
                Remover
              </button>
            ) : (
              <button
                className="button"
                disabled={busy || running || (c.id === "designer" && !status.qwen)}
                aria-label={`Instalar ${c.name}`}
                onClick={() => startJob("narrator", "Preparando", (step) => api.installNarrator(c.id, (s) => step(s.step, s.percent)))}
              >
                Instalar
              </button>
            )}
          </li>
        ))}
      </ul>
      {running && (
        <div className="player">
          <p className="muted" role="status">{job.step}{job.percent === null ? "…" : `, ${job.percent}%`}</p>
          {job.percent !== null && <progress max={100} value={job.percent} aria-label="Instalação da voz" />}
          <div className="actions">
            <button className="button" onClick={() => run(() => api.cancelProduction("narrator"))}>Parar</button>
          </div>
        </div>
      )}
      <ErrorNote message={error ?? job?.error ?? null} />
      {status.designer && <NewVoice disabled={running} />}
      {status.voices.some((v) => v.custom) && (
        <>
          <h3>Suas vozes</h3>
          <ul className="rows">
            {status.voices.filter((v) => v.custom).map((v) => (
              <li key={v.id}>
                <div className="row-main"><strong>{v.name}</strong></div>
                <button
                  className="button"
                  disabled={busy || running}
                  aria-label={`Excluir voz ${v.name}`}
                  onClick={() =>
                    run(async () => {
                      await api.deleteVoice(v.id);
                      onChanged();
                    })
                  }
                >
                  Excluir
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
    </>
  );
}

function NewVoice({ disabled }: { disabled: boolean }) {
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  return (
    <form
      className="form"
      onSubmit={(e) => {
        e.preventDefault();
        void startJob("narrator", "Criando a voz", async (step) => {
          await api.createVoice(name, description, (s) => step(s.step, s.percent));
          setName("");
          setDescription("");
        });
      }}
    >
      <h3>Criar uma voz</h3>
      <label className="field">
        Nome da voz
        <input value={name} maxLength={40} onChange={(e) => setName(e.target.value)} />
      </label>
      <label className="field">
        Como ela é
        <textarea
          rows={3}
          maxLength={600}
          value={description}
          placeholder="Voz masculina de 50 anos, grave e misteriosa, ritmo lento, para histórias de suspense"
          onChange={(e) => setDescription(e.target.value)}
        />
      </label>
      <p className="muted">Descreva idade, timbre, ritmo e emoção. Não use o nome de uma pessoa real.</p>
      <div className="actions">
        <button className="button primary" disabled={disabled || !name.trim() || description.trim().length < 10}>Criar voz</button>
      </div>
    </form>
  );
}
