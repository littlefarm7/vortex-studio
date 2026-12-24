// No celular, faz o papel do Tauri: a interface é a mesma do computador e não percebe
// a diferença. Os pedidos vão por HTTPS, e as respostas chegam por um canal de eventos.
(() => {
  const pagina = Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) => b.toString(16).padStart(2, "0")).join("");
  const callbacks = new Map();
  const calls = new Map();
  let next = 1;
  const id = () => next++;
  const failed = (message) => ({ code: "offline", message });

  const show = (on) => document.documentElement.classList.toggle("sem-conexao", on);
  let received = 0;
  let source;
  let retry = 500;
  const listen = () => {
    source?.close();
    source = new EventSource(`/eventos?pagina=${pagina}`);
    source.onopen = () => {
      retry = 500;
      show(false);
    };
    source.onmessage = ({ data, lastEventId }) => {
      const n = Number(lastEventId);
      // Uma reconexão pode repetir a última mensagem.
      if (n <= received) return;
      received = n;
      const m = JSON.parse(data);
      if ("canal" in m) callbacks.get(m.canal)?.({ message: m.message, index: m.index });
      else {
        const call = calls.get(m.pedido);
        calls.delete(m.pedido);
        if ("erro" in m) call?.reject(m.erro);
        else call?.resolve(m.ok);
      }
    };
    source.onerror = () => {
      show(true);
      // O navegador desiste depois de um erro do servidor: tenta de novo por conta própria.
      if (source.readyState === EventSource.CLOSED) {
        setTimeout(listen, retry);
        retry = Math.min(retry * 2, 8000);
      }
    };
  };
  listen();
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden && source.readyState !== EventSource.OPEN) listen();
  });

  const invoke = async (command, args = {}) => {
    if (command === "media_base") return `${location.origin}/midia`;
    const pedido = id();
    const answer = new Promise((resolve, reject) => calls.set(pedido, { resolve, reject }));
    const send = () =>
      fetch(`/chamar/${encodeURIComponent(command)}?pagina=${pagina}&pedido=${pedido}`, {
        method: "POST",
        headers: { "content-type": "application/json", "x-vortex": "1" },
        body: JSON.stringify(args),
      });
    let response;
    try {
      response = await send();
    } catch {
      calls.delete(pedido);
      throw failed("O celular perdeu a conexão com o computador. Confira se o Vortex está aberto nele e se os dois estão na mesma rede.");
    }
    if (!response.ok) {
      calls.delete(pedido);
      const { message } = await response.json().catch(() => ({}));
      throw failed(message ?? "O computador recusou o pedido.");
    }
    return answer;
  };

  window.__TAURI_INTERNALS__ = {
    invoke,
    transformCallback: (callback, once = false) => {
      const key = id();
      callbacks.set(key, (data) => {
        if (once) callbacks.delete(key);
        callback?.(data);
      });
      return key;
    },
    unregisterCallback: (key) => callbacks.delete(key),
    runCallback: (key, data) => callbacks.get(key)?.(data),
    callbacks,
    convertFileSrc: (path) => path,
  };
  window.VORTEX_CELULAR = {
    enviar: async (file) => {
      const response = await fetch(`/enviar?nome=${encodeURIComponent(file.name)}`, { method: "PUT", headers: { "x-vortex": "1" }, body: file });
      const answer = await response.json();
      if (!response.ok) throw failed(answer.message);
      return answer.caminho;
    },
    pastas: async (caminho) => {
      const response = await fetch(`/pastas?caminho=${encodeURIComponent(caminho)}`);
      const answer = await response.json();
      if (!response.ok) throw failed(answer.message);
      return answer;
    },
  };
})();
