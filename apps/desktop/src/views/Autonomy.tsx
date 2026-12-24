import { useEffect, useState } from "react";
import { api } from "../api";
import { ErrorNote, useAction } from "../ui";

/** Autoriza de antemão tudo o que o assistente fizer. Vale para todos os canais. */
export function Autonomy({ disabled, onValue }: { disabled: boolean; onValue?: (on: boolean) => void }) {
  const [on, setOn] = useState(false);
  const { error, run } = useAction();
  const show = (value: boolean) => {
    setOn(value);
    onValue?.(value);
  };
  useEffect(() => void run(async () => show(await api.getAutonomy())), []);
  return (
    <>
      <label className="check" title="O assistente executa comandos e substitui arquivos do canal sem pedir. Tudo fica no Histórico.">
        <input
          type="checkbox"
          checked={on}
          disabled={disabled}
          onChange={(e) => {
            const value = e.target.checked;
            void run(async () => {
              await api.setAutonomy(value);
              show(value);
            });
          }}
        />
        Fazer tudo sem perguntar
      </label>
      <ErrorNote message={error} />
    </>
  );
}
