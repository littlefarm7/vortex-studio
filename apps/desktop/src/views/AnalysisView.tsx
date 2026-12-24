import { useEffect, useState } from "react";
import { api, type Blueprint, type Channel, type Measurements, type Shot, type VideoRef } from "../api";
import { useChat } from "../assistant";
import { startJob, useJobs } from "../jobs";
import { studyAll } from "../request";
import { ErrorNote, formatDate, number, Page, useAction } from "../ui";
import { BlueprintPage } from "./BlueprintPage";
import { clock } from "./ScriptsView";

export function AnalysisView({ channel, onAsk, onArea }: {
  channel: Channel;
  onAsk: (text: string) => void;
  onArea: (id: string) => void;
}) {
  const { running } = useChat(channel.id);
  const jobs = useJobs();
  const [refs, setRefs] = useState<VideoRef[] | null>(null);
  const [blueprints, setBlueprints] = useState<Blueprint[]>([]);
  const [selected, setSelected] = useState<number | null>(null);
  const [marked, setMarked] = useState<number[]>([]);
  const [open, setOpen] = useState<number | null>(null);
  const { error, run } = useAction();
  const working = Object.values(jobs).filter((j) => j.running).length;
  useEffect(
    () =>
      void run(async () => {
        const [list, all] = await Promise.all([api.listReferences(channel.id), api.listBlueprints(channel.id)]);
        setRefs(list);
        setBlueprints(all);
      }),
    [channel, working, open],
  );

  if (open !== null) {
    return <BlueprintPage channel={channel} id={open} backLabel="Voltar à análise" onBack={() => setOpen(null)} onAsk={onAsk} />;
  }
  const analyzed = refs?.filter((r) => r.measurements) ?? [];
  const usable = refs?.filter((r) => r.file) ?? [];
  const pending = refs?.filter((r) => r.file && !r.measurements) ?? [];
  const current = analyzed.find((r) => r.id === selected) ?? analyzed[0];

  return (
    <Page title="Engenharia reversa">
      <ErrorNote message={error} />
      {refs?.length === 0 && (
        <div className="empty">
          <p>Adicione um vídeo de referência para medir cortes, cores e som.</p>
          <button className="button primary" onClick={() => onArea("references")}>Ir para Referências</button>
        </div>
      )}
      {pending.length > 0 && (
        <ul className="rows">
          {pending.map((r) => (
            <li key={r.id}>
              <div className="row-main">
                <strong>{r.title}</strong>
                <span className="muted" role={jobs[r.id]?.running ? "status" : undefined}>
                  {jobs[r.id]?.running ? `${jobs[r.id].step}…` : "Ainda não analisada"}
                </span>
                <ErrorNote message={jobs[r.id]?.error ?? null} />
              </div>
              {jobs[r.id]?.running ? (
                <button className="button" onClick={() => run(() => api.cancelReferenceJob(r.id))}>Parar</button>
              ) : (
                <button
                  className="button primary"
                  onClick={() => startJob(r.id, "Preparando", (step) => api.analyzeReference(channel.id, r.id, (s) => step(s)))}
                >
                  Analisar
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
      {usable.length > 0 && (
        <section>
          <h2>Molde do canal</h2>
          <p className="muted">
            O assistente une todas as referências em um molde só, que vira uma Skill do canal: o que se repete entre elas e as
            melhores técnicas de cada uma. O que já foi estudado não é visto de novo. Os quadros são enviados ao modelo escolhido em
            Modelos de IA.
          </p>
          <button className="button primary" disabled={running} onClick={() => onAsk(studyAll())}>
            {usable.length === 1 ? "Criar o molde com esta referência" : `Criar o molde com as ${usable.length} referências`}
          </button>
          <details>
          <summary>Fazer um Blueprint só com algumas</summary>
          <fieldset className="field">
            <legend>Referências a estudar</legend>
            {analyzed.map((r) => (
              <label key={r.id} className="check">
                <input
                  type="checkbox"
                  checked={marked.includes(r.id)}
                  onChange={(e) => setMarked(e.target.checked ? [...marked, r.id] : marked.filter((x) => x !== r.id))}
                />
                {r.id}. {r.title}
              </label>
            ))}
          </fieldset>
          <button
            className="button"
            disabled={running || marked.length === 0}
            onClick={() =>
              onAsk(`Estude ${marked.length === 1 ? "a referência" : "as referências"} ${marked.join(", ")} com a Skill video-blueprint e grave um Blueprint.`)
            }
          >
            Pedir Blueprint ao assistente
          </button>
          </details>
          <ul className="rows">
            {blueprints.map((b) => (
              <li key={b.id}>
                <div className="row-main">
                  <strong>{b.title}</strong>
                  <span className="muted">Versão {b.version}, alterada em {formatDate(b.updated_at)}</span>
                  {b.is_mold && <span className="state ok">Molde do canal</span>}
                </div>
                <button className="button" aria-label={`Abrir ${b.title}`} onClick={() => setOpen(b.id)}>Abrir</button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {current?.measurements && (
        <section>
          <h2>Medidas</h2>
          {analyzed.length > 1 ? (
            <label className="field">
              Referência
              <select value={current.id} onChange={(e) => setSelected(Number(e.target.value))}>
                {analyzed.map((r) => <option key={r.id} value={r.id}>{r.title}</option>)}
              </select>
            </label>
          ) : (
            <p>{current.title}</p>
          )}
          <Measures key={current.id} channel={channel} reference={current} m={current.measurements} />
        </section>
      )}
    </Page>
  );
}

function Measures({ channel, reference, m }: { channel: Channel; reference: VideoRef; m: Measurements }) {
  const lengths = m.shots.map((s) => s.end - s.start).sort((a, b) => a - b);
  const middle = Math.floor(lengths.length / 2);
  const median = lengths.length % 2 ? lengths[middle] : (lengths[middle - 1] + lengths[middle]) / 2;
  const stats: [string, string][] = [
    ["Duração", clock(m.duration)],
    ["Imagem", `${m.width}x${m.height}`],
    ["Planos", String(m.shots.length)],
    ["Plano típico", `${number(median)} s`],
    ["Cortes por minuto", number((m.shots.length - 1) / (m.duration / 60))],
    ["Volume", m.loudness === null ? "Sem som" : `${number(m.loudness)} LUFS`],
    ["Silêncio", `${number(m.silence_share * 100, 0)}%`],
    ["Saturação", `${number(m.saturation, 0)} de 100`],
    ["Brilho", `${number(m.brightness, 0)} de 100`],
  ];
  return (
    <>
      <dl className="stats">
        {stats.map(([label, value]) => <div key={label}><dt>{label}</dt><dd>{value}</dd></div>)}
      </dl>
      <RhythmChart m={m} />
      {m.loudness_curve.length > 1 && m.loudness !== null && <LoudnessChart m={m} />}
      <ul className="swatches" aria-label="Paleta">
        {m.palette.map((s) => (
          <li key={s.hex}><i style={{ background: s.hex }} />{s.hex}, {number(s.share * 100, 0)}%</li>
        ))}
      </ul>
      <p className="muted">
        Só cortes secos são detectados. Fusões e transições graduais contam como o mesmo plano.
      </p>
      <Frames channel={channel} id={reference.id} shots={m.shots} />
      <details>
        <summary>Tabela de planos</summary>
        <ul>
          {m.shots.map((s, i) => (
            <li key={i} className="path">
              Plano {i + 1}: de {number(s.start, 2)} a {number(s.end, 2)} s, com {number(s.end - s.start, 2)} s
            </li>
          ))}
        </ul>
      </details>
      {reference.transcript && (
        <details>
          <summary>Transcrição</summary>
          <ul>
            {reference.transcript.segments.map((s, i) => <li key={i}><span className="muted">{clock(s.start)}</span> {s.text}</li>)}
          </ul>
        </details>
      )}
    </>
  );
}

/** Cada barra é um plano: a largura é o tempo no vídeo; a altura, a duração. */
function RhythmChart({ m }: { m: Measurements }) {
  const longest = Math.max(...m.shots.map((s) => s.end - s.start));
  // Espaço entre barras, limitado para não apagar planos muito curtos.
  const gap = Math.min(m.duration / 500, longest);
  return (
    <figure className="figure">
      <figcaption>Ritmo: duração de cada plano. O mais longo tem {number(longest)} s.</figcaption>
      <svg viewBox={`0 0 ${m.duration} 100`} preserveAspectRatio="none" role="img" aria-label={`Duração de ${m.shots.length} planos ao longo do vídeo`}>
        {m.shots.map((s, i) => {
          const length = s.end - s.start;
          const height = (length / longest) * 92;
          return (
            <g key={i}>
              <rect className="bar" x={s.start} width={Math.max(length - gap, length * 0.6)} y={100 - height} height={height} />
              <rect className="hit" x={s.start} width={length} y={0} height={100}>
                <title>{`Plano ${i + 1}, em ${clock(s.start)}: ${number(length, 2)} s`}</title>
              </rect>
            </g>
          );
        })}
      </svg>
      <div className="axis"><span>0:00</span><span>{clock(m.duration)}</span></div>
    </figure>
  );
}

const QUIET = -60;

function LoudnessChart({ m }: { m: Measurements }) {
  const points = m.loudness_curve;
  const y = (v: number) => 100 - ((Math.max(v, QUIET) - QUIET) / -QUIET) * 100;
  const line = points.map((v, i) => `${i},${y(v)}`).join(" ");
  const last = points.length - 1;
  return (
    <figure className="figure">
      <figcaption>Volume por segundo, de {QUIET} a 0 LUFS</figcaption>
      <svg viewBox={`0 0 ${last} 100`} preserveAspectRatio="none" role="img" aria-label="Volume ao longo do vídeo">
        <polygon className="area" points={`0,100 ${line} ${last},100`} />
        {points.map((v, i) => (
          <rect key={i} className="hit" x={i - 0.5} width={1} y={0} height={100}>
            <title>{`${clock(i)}: ${v <= QUIET ? "silêncio" : `${number(v)} LUFS`}`}</title>
          </rect>
        ))}
      </svg>
      <div className="axis"><span>0:00</span><span>{clock(m.duration)}</span></div>
    </figure>
  );
}

function Frames({ channel, id, shots }: { channel: Channel; id: number; shots: Shot[] }) {
  const [images, setImages] = useState<Record<number, string>>({});
  const { error, run } = useAction();
  const framed = shots.flatMap((s, i) => (s.frame === null ? [] : [{ ...s, frame: s.frame, shot: i + 1 }]));
  useEffect(() => {
    let active = true;
    void run(async () => {
      for (const s of framed) {
        const src = await api.referenceFrame(channel.id, id, s.frame);
        if (!active) return;
        setImages((all) => ({ ...all, [s.frame]: src }));
      }
    });
    return () => {
      active = false;
    };
  }, [id]);
  return (
    <>
      <ErrorNote message={error} />
      <ul className="frames" aria-label="Quadros">
        {framed.map((s) => (
          <li key={s.frame}>
            {images[s.frame] && <img src={images[s.frame]} alt={`Quadro ${s.frame}, do plano ${s.shot}`} />}
            Quadro {s.frame}, em {clock((s.start + s.end) / 2)}
          </li>
        ))}
      </ul>
    </>
  );
}
