import type { Planned } from "../areas";
import { Page } from "../ui";

export function PlannedView({ title, planned }: { title: string; planned: Planned }) {
  return (
    <Page title={title}>
      <div className="planned">
        <p className="planned-state">Ainda não disponível. Prevista para a fase {planned.phase}.</p>
        <p>{planned.summary}</p>
        {planned.folder && (
          <p className="muted">
            Os arquivos desta área vão ficar na pasta <code>{planned.folder}</code> do canal, que já foi criada.
          </p>
        )}
      </div>
    </Page>
  );
}
