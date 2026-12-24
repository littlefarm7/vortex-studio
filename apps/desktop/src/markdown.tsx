import type { ReactNode } from "react";

/** Só o que o manual e o assistente usam: títulos, negrito, código e listas. */
export function inline(text: string): ReactNode[] {
  return text.split(/(\*\*[^*]+\*\*|`[^`]+`)/).map((piece, i) => {
    if (piece.startsWith("**") && piece.length > 4) return <strong key={i}>{piece.slice(2, -2)}</strong>;
    if (piece.startsWith("`") && piece.length > 2) return <code key={i}>{piece.slice(1, -1)}</code>;
    return piece;
  });
}

export function blocks(lines: string[]): ReactNode[] {
  const out: ReactNode[] = [];
  let list = null as { ordered: boolean; start: number; items: { text: string; inner: string[] }[] } | null;
  let code = null as string[] | null;
  const close = () => {
    if (!list) return;
    const items = list.items.map((item, i) => (
      <li key={i}>
        {inline(item.text)}
        {item.inner.length > 0 && <ul className="bullets">{item.inner.map((t, k) => <li key={k}>{inline(t)}</li>)}</ul>}
      </li>
    ));
    out.push(list.ordered
      ? <ol key={out.length} className="steps" start={list.start}>{items}</ol>
      : <ul key={out.length} className="bullets">{items}</ul>);
    list = null;
  };
  for (const line of lines) {
    if (line.startsWith("```")) {
      close();
      if (code) out.push(<pre key={out.length}>{code.join("\n")}</pre>);
      code = code ? null : [];
      continue;
    }
    if (code) {
      code.push(line);
      continue;
    }
    const heading = line.match(/^#{1,4} (.*)/);
    const inner = line.match(/^\s+[-*] (.*)/);
    const item = line.match(/^([-*]|\d+\.) (.*)/);
    if (heading) {
      close();
      out.push(<p key={out.length}><strong>{heading[1]}</strong></p>);
    } else if (inner && list) list.items.at(-1)?.inner.push(inner[1]);
    else if (item) {
      const ordered = /\d/.test(item[1]);
      if (list?.ordered !== ordered) close();
      list ??= { ordered, start: ordered ? parseInt(item[1]) : 1, items: [] };
      list.items.push({ text: item[2], inner: [] });
    } else if (line.trim()) {
      close();
      out.push(<p key={out.length}>{inline(line)}</p>);
    }
  }
  close();
  if (code) out.push(<pre key={out.length}>{code.join("\n")}</pre>);
  return out;
}
