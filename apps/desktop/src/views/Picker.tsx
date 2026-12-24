import { useEffect, useRef, useState } from "react";
import { bridge, useAsk, type Ask, type FolderItem } from "../phone";
import { ErrorNote, useAction } from "../ui";

/** Escolha de arquivos no celular: dos arquivos dele ou das pastas do computador. */
export function Picker() {
  const ask = useAsk();
  return ask && bridge ? <Dialog key={ask.title} ask={ask} /> : null;
}

const fits = (item: FolderItem, extensions: string[]) =>
  extensions.some((e) => item.nome.toLowerCase().endsWith(`.${e}`));

function Dialog({ ask }: { ask: Ask }) {
  const folder = ask.extensions.length === 0;
  const box = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const [computer, setComputer] = useState(folder);
  const [place, setPlace] = useState<Awaited<ReturnType<NonNullable<typeof bridge>["pastas"]>> | null>(null);
  const [marked, setMarked] = useState<string[]>([]);
  const [sending, setSending] = useState("");
  const { busy, error, run } = useAction();
  const open = (path: string) => run(async () => setPlace(await bridge!.pastas(path)));
  useEffect(() => {
    if (!box.current?.open) box.current?.showModal();
  }, []);
  useEffect(() => {
    if (computer && !place) void open(ask.start);
  }, [computer]);
  const send = (files: File[]) =>
    run(async () => {
      const paths: string[] = [];
      for (const [i, file] of files.entries()) {
        setSending(files.length > 1 ? `Enviando ${i + 1} de ${files.length}` : "Enviando ao computador");
        paths.push(await bridge!.enviar(file));
      }
      ask.done(paths);
    }).finally(() => setSending(""));
  const items = place?.itens.filter((i) => i.pasta || fits(i, ask.extensions)) ?? [];
  return (
    <dialog className="picker" ref={box} aria-label={ask.title} onCancel={() => ask.done([])}>
      <h2>{ask.title}</h2>
      {!computer ? (
        <div className="picker-from">
          <input
            ref={input} type="file" hidden multiple={ask.multiple} aria-label="Arquivos do celular"
            accept={ask.extensions.map((e) => `.${e}`).join(",")}
            onChange={(e) => {
              const files = [...(e.target.files ?? [])];
              if (files.length) void send(files);
            }}
          />
          <button className="button primary" disabled={busy} onClick={() => input.current?.click()}>Escolher neste celular</button>
          <button className="button" disabled={busy} onClick={() => setComputer(true)}>Procurar no computador</button>
        </div>
      ) : (
        <>
          <p className="path">{place?.caminho}</p>
          <ul className="picker-list">
            {place?.acima && <li><button onClick={() => open(place.acima!)}>Pasta acima</button></li>}
            {items.map((i) => (
              <li key={i.caminho}>
                <button
                  className={i.pasta ? "folder" : undefined}
                  aria-pressed={i.pasta ? undefined : marked.includes(i.caminho)}
                  onClick={() => {
                    if (i.pasta) void open(i.caminho);
                    else if (!ask.multiple) ask.done([i.caminho]);
                    else setMarked((m) => (m.includes(i.caminho) ? m.filter((x) => x !== i.caminho) : [...m, i.caminho]));
                  }}
                >
                  {i.nome}
                </button>
              </li>
            ))}
            {place && items.length === 0 && <li className="muted">{folder ? "Nenhuma pasta aqui dentro." : "Nenhum arquivo deste tipo aqui."}</li>}
          </ul>
        </>
      )}
      {sending && <p role="status">{sending}…</p>}
      <ErrorNote message={error} />
      <div className="actions">
        {folder && place && <button className="button primary" disabled={busy} onClick={() => ask.done([place.caminho])}>Usar esta pasta</button>}
        {marked.length > 0 && <button className="button primary" onClick={() => ask.done(marked)}>Usar {marked.length}</button>}
        <button className="button" onClick={() => ask.done([])}>Cancelar</button>
      </div>
    </dialog>
  );
}
