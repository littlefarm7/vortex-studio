import type { ReactNode } from "react";
import source from "../../../../docs/MANUAL.md?raw";
import { Page } from "../ui";

const [intro, ...parts] = source.split(/^## /m);
const paragraph = intro.split("\n").slice(1).join(" ").trim();
const chapters = parts.map((part) => {
  const [title, ...lines] = part.split("\n");
  return { title, id: `manual-${title.split(".")[0]}`, lines };
});

/** Só o que o manual usa: negrito, código e listas. */
function inline(text: string): ReactNode[] {
  return text.split(/(\*\*[^*]+\*\*|`[^`]+`)/).map((piece, i) => {
    if (piece.startsWith("**")) return <strong key={i}>{piece.slice(2, -2)}</strong>;
    if (piece.startsWith("`")) return <code key={i}>{piece.slice(1, -1)}</code>;
    return piece;
  });
}

function blocks(lines: string[]): ReactNode[] {
  const out: ReactNode[] = [];
  let list = null as { ordered: boolean; items: { text: string; inner: string[] }[] } | null;
  const close = () => {
    if (!list) return;
    const items = list.items.map((item, i) => (
      <li key={i}>
        {inline(item.text)}
        {item.inner.length > 0 && <ul className="bullets">{item.inner.map((t, k) => <li key={k}>{inline(t)}</li>)}</ul>}
      </li>
    ));
    out.push(list.ordered ? <ol key={out.length} className="steps">{items}</ol> : <ul key={out.length} className="bullets">{items}</ul>);
    list = null;
  };
  for (const line of lines) {
    const inner = line.match(/^\s+- (.*)/);
    const item = line.match(/^(-|\d+\.) (.*)/);
    if (inner && list) list.items.at(-1)?.inner.push(inner[1]);
    else if (item) {
      const ordered = item[1] !== "-";
      if (list?.ordered !== ordered) close();
      list ??= { ordered, items: [] };
      list.items.push({ text: item[2], inner: [] });
    } else if (line.trim()) {
      close();
      out.push(<p key={out.length}>{inline(line)}</p>);
    }
  }
  close();
  return out;
}

export function ManualView() {
  return (
    <Page title="Manual">
      <p className="muted">{paragraph}</p>
      <nav aria-label="Capítulos" className="chapters">
        {chapters.map((c) => (
          <button key={c.id} className="button" onClick={() => document.getElementById(c.id)?.scrollIntoView({ block: "start" })}>
            {c.title}
          </button>
        ))}
      </nav>
      {chapters.map((c) => (
        <section key={c.id} id={c.id} className="manual">
          <h2>{c.title}</h2>
          {blocks(c.lines)}
        </section>
      ))}
    </Page>
  );
}
