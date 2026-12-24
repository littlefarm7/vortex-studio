import source from "../../../../docs/MANUAL.md?raw";
import { blocks } from "../markdown";
import { Page } from "../ui";

const [intro, ...parts] = source.split(/^## /m);
const paragraph = intro.split("\n").slice(1).join(" ").trim();
const chapters = parts.map((part) => {
  const [title, ...lines] = part.split("\n");
  return { title, id: `manual-${title.split(".")[0]}`, lines };
});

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
