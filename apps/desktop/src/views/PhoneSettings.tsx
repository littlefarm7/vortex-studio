import { useEffect, useState } from "react";
import { api, type Pairing, type PhoneStatus } from "../api";
import { ErrorNote, formatDate, useAction } from "../ui";

/** Liga o acesso pelo aplicativo Android e pareia os celulares. Só no computador. */
export function PhoneSettings() {
  const [status, setStatus] = useState<PhoneStatus | null>(null);
  const [pairing, setPairing] = useState<Pairing | null>(null);
  const [left, setLeft] = useState(0);
  const [copied, setCopied] = useState(false);
  const { busy, error, run } = useAction();
  useEffect(() => void run(async () => setStatus(await api.phoneStatus())), []);
  // Com o código aberto, espera o celular aparecer na lista.
  useEffect(() => {
    if (!pairing) return;
    const known = status?.devices.length ?? 0;
    const until = Date.now() + pairing.seconds * 1000;
    const timer = setInterval(() => {
      setLeft(Math.max(0, Math.round((until - Date.now()) / 1000)));
      if (Date.now() > until) setPairing(null);
      void api.phoneStatus().then((s) => {
        setStatus(s);
        if (s.devices.length > known) setPairing(null);
      }, () => {});
    }, 1500);
    return () => clearInterval(timer);
  }, [pairing]);
  const pair = () =>
    run(async () => {
      const made = await api.phonePair();
      setCopied(false);
      setLeft(made.seconds);
      setPairing(made);
    });
  if (!status) return <ErrorNote message={error} />;
  return (
    <section aria-label="Vortex no celular">
      <h2>Vortex no celular</h2>
      <p className="muted">
        O aplicativo Android abre este mesmo Vortex, com todas as funções. O computador faz o trabalho: deixe o Vortex aberto
        nele e os dois na mesma rede. A conexão é criptografada e só aceita os celulares desta lista.
      </p>
      <label className="check">
        <input
          type="checkbox"
          checked={status.enabled}
          disabled={busy}
          onChange={(e) => {
            const on = e.target.checked;
            setPairing(null);
            void run(async () => setStatus(await api.phoneEnable(on)));
          }}
        />
        Permitir o acesso pelo celular
      </label>
      {status.enabled && !pairing && (
        <button className="button primary" disabled={busy} onClick={pair}>Parear um celular</button>
      )}
      {pairing && (
        <div className="pairing">
          <img alt="QR code de pareamento" src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(pairing.qr)}`} />
          <ol className="steps">
            <li>Instale o Vortex Studio no Android e abra-o.</li>
            <li>Toque em <strong>Ler QR code</strong> e aponte para esta imagem.</li>
            <li>Pronto: o Vortex abre no celular.</li>
          </ol>
          <p className="muted" role="status">O código vale uma vez, por mais {Math.floor(left / 60)}:{String(left % 60).padStart(2, "0")}. Quem o ler controla este Vortex: não o mostre a outras pessoas.</p>
          <div className="actions">
            <button
              className="button"
              onClick={() => void navigator.clipboard.writeText(pairing.link).then(() => setCopied(true), () => {})}
            >
              {copied ? "Copiado" : "Copiar código em texto"}
            </button>
            <button className="button" onClick={() => setPairing(null)}>Fechar</button>
          </div>
        </div>
      )}
      <ErrorNote message={error} />
      {status.enabled && status.addresses.length > 0 && <p className="path">Endereço deste computador: {status.addresses.join(", ")}</p>}
      {status.devices.length > 0 && (
        <ul className="rows">
          {status.devices.map((d) => (
            <li key={d.id}>
              <div className="row-main"><strong>{d.name}</strong><span className="muted">Pareado em {formatDate(d.created_at)}</span></div>
              <button className="button" disabled={busy} aria-label={`Remover ${d.name}`} onClick={() => run(async () => setStatus(await api.phoneRemove(d.id)))}>Remover</button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
