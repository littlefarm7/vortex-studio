import { useEffect, useState } from "react";
import {
  api, pickFile,
  type Channel, type NarratorComponent, type NarratorStatus, type Voice, type VoiceStudioStatus,
} from "../api";
import { startJob, useJobs } from "../jobs";
import { ErrorNote, useAction } from "../ui";

const ENGINES: Record<Voice["engine"], string> = {
  voicebox: "Voicebox, natural (recomendado)",
  qwen: "Qwen, expressiva",
  kokoro: "Kokoro, rápida",
  voicestudio: "VoiceStudio, com as suas vozes",
  system: "Voz do sistema, robótica",
  piper: "Piper, a mais leve",
  none: "Nenhuma, vou gravar",
};

const COMPONENTS: { id: NarratorComponent; name: string; about: string; size: string }[] = [
  {
    id: "voicebox",
    name: "Voicebox",
    about: "Narrador principal. Vozes naturais que ficam iguais em todas as cenas e falam 23 línguas, conforme o idioma do canal. Sem placa de vídeo, cada segundo de fala leva de 3 a 6 segundos.",
    size: "Baixa cerca de 5 GB; com placa NVIDIA, até 9 GB. Use um computador com 8 GB de memória ou mais.",
  },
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
    id: "piper",
    name: "Piper",
    about: "A voz mais leve: quase instantânea, mesmo em computador simples. Vem com três vozes brasileiras e aceita um arquivo de voz seu.",
    size: "Baixa cerca de 270 MB.",
  },
  {
    id: "listener",
    name: "Ouvir as referências",
    about: "Transcreve a fala dos vídeos de referência com o Hex (Parakeet v3) e mede o ritmo dela. Se a narração copiada for acelerada, a do seu vídeo também será.",
    size: "Baixa cerca de 900 MB. No macOS, exige chip Apple.",
  },
  {
    id: "designer",
    name: "Criador de vozes",
    about: "Cria vozes novas a partir de uma descrição, para o Voicebox e o Qwen.",
    size: "Baixa mais 4,5 GB. Use um computador com 16 GB de memória.",
  },
];

const natural = (engine: Voice["engine"]) => engine === "voicebox" || engine === "qwen" || engine === "kokoro" || engine === "piper";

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
          {/* Instalar o Voicebox troca a voz geral: a chave relê a escolha. */}
          <VoicePicker key={String(status.voicebox)} status={status} channelId={null} />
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

export function VoicePicker({ status, channelId }: { status: NarratorStatus; channelId: string | null }) {
  // Nulo só em um canal: usa a voz de Configurações.
  const [voice, setVoice] = useState<Voice | null | undefined>(undefined);
  const [sample, setSample] = useState("");
  const [step, setStep] = useState("");
  const { busy, error, run } = useAction();
  const uses = voice?.engine === "voicestudio";
  const studio = useVoiceStudio(uses);
  useEffect(() => void run(async () => setVoice(await api.getVoice(channelId))), [channelId]);
  if (voice === undefined) return <ErrorNote message={error} />;

  const change = (next: Voice | null) =>
    run(async () => {
      setSample("");
      await api.setVoice(channelId, next);
      setVoice(next);
    });
  const voices = status.voices.filter((v) => v.engine === voice?.engine);
  // Um arquivo do usuário também funciona com um Piper instalado por ele.
  const own = voice?.engine === "piper" && voice.model.endsWith(".onnx");
  const missing = voice !== null && !own && natural(voice.engine) && !status[voice.engine as "voicebox" | "qwen" | "kokoro" | "piper"];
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
              {!known && <option value="" disabled>{own ? "Arquivo próprio" : "Escolha uma voz"}</option>}
              {voices.map((v) => <option key={v.id} value={v.id}>{v.name}</option>)}
            </select>
          </label>
        )}
        {uses && studio.status && studio.status.voices.length > 0 && (
          <label className="field">
            Voz do VoiceStudio
            <select
              value={studio.status.voices.some((v) => v.id === voice.model) ? voice.model : ""}
              disabled={busy}
              onChange={(e) => change({ ...voice, model: e.target.value })}
            >
              <option value="" disabled>Escolha uma voz</option>
              {[...new Set(studio.status.voices.map((v) => v.engine_name))].map((name) => (
                <optgroup key={name} label={name}>
                  {studio.status?.voices.filter((v) => v.engine_name === name).map((v) => <option key={v.id} value={v.id}>{v.name}</option>)}
                </optgroup>
              ))}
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
            Usar um arquivo meu
          </button>
        )}
        {voice && voice.engine !== "none" && (
          <button
            className="button"
            disabled={busy || missing || (uses && !voice.model)}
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
      {uses && <VoiceStudioHelp {...studio} model={voice.model} />}
      {own && <p className="path">{voice.model}</p>}
      {busy && step && <p className="muted" role="status">{step}…</p>}
      {sample && <audio controls autoPlay src={sample} />}
      <ErrorNote message={error} />
    </>
  );
}

/** Consulta o VoiceStudio só quando ele é o narrador escolhido. */
function useVoiceStudio(active: boolean) {
  const [status, setStatus] = useState<VoiceStudioStatus | null>(null);
  const { busy, error, run } = useAction();
  const [step, setStep] = useState("");
  const check = () => run(async () => setStatus(await api.voicestudioStatus()));
  const open = () =>
    run(async () => {
      setStep("Abrindo o VoiceStudio");
      try {
        await api.openVoicestudio((s) => setStep(s.step));
        setStatus(await api.voicestudioStatus());
      } finally {
        setStep("");
      }
    });
  useEffect(() => {
    if (active) void check();
  }, [active]);
  return { status, busy, error, step, check, open };
}

function VoiceStudioHelp({ status, busy, error, step, check, open, model }: ReturnType<typeof useVoiceStudio> & { model: string }) {
  const chosen = status?.voices.find((v) => v.id === model);
  return (
    <>
      {status?.state === "running" && (
        <p className="ok">Conectado ao VoiceStudio {status.version}</p>
      )}
      {status?.state === "running" && status.voices.length === 0 && (
        <p>Nenhuma voz em português. No VoiceStudio, instale um motor que fale português e salve uma voz. Depois, clique em Verificar de novo.</p>
      )}
      {status?.state === "starting" && <p className="muted">O VoiceStudio está carregando. Espere e clique em Verificar de novo.</p>}
      {status?.state === "stopped" && <p>O VoiceStudio está fechado. Ele também abre sozinho quando um vídeo precisa da narração.</p>}
      {status?.state === "absent" && (
        <ol className="steps">
          <li>Instale o VoiceStudio, gratuito, em voicestudio.sh.</li>
          <li>Abra-o e conclua a configuração inicial.</li>
          <li>Salve uma voz nele, ou escolha um motor com vozes prontas.</li>
          <li>Volte aqui e clique em Verificar de novo.</li>
        </ol>
      )}
      {chosen?.non_commercial && (
        <p className="warn">
          O modelo desta voz, {chosen.engine_name}, só permite uso não comercial. Em canal monetizado, use a voz de outro motor.
        </p>
      )}
      {status && !chosen?.non_commercial && status.voices.length > 0 && (
        <p className="muted">Cada motor do VoiceStudio tem a própria licença. Confira a do seu antes de publicar.</p>
      )}
      {status && model && status.state === "running" && !chosen && status.voices.length > 0 && (
        <p className="warn">A voz escolhida não está mais no VoiceStudio. Escolha outra.</p>
      )}
      <div className="actions">
        {status?.state === "stopped" && <button className="button" disabled={busy} onClick={() => void open()}>Abrir VoiceStudio</button>}
        <button className="button" disabled={busy} onClick={() => void check()}>Verificar de novo</button>
      </div>
      {busy && step && <p className="muted" role="status">{step}…</p>}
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
      <h3>Vozes e audição</h3>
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
                disabled={busy || running || (c.id === "designer" && !status.qwen && !status.voicebox)}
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
            {status.voices.filter((v) => v.custom && v.engine === "voicebox").map((v) => (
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
