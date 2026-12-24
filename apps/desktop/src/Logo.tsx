/** Símbolo do Vortex. O original fica em docs/marca/simbolo.svg. */
export function Logo() {
  return (
    <svg viewBox="0 0 1024 825" aria-hidden="true">
      <defs>
        <linearGradient id="logo-a" x1="0" y1="0" x2=".62" y2="1">
          <stop offset="0" stopColor="#ff0a2a" /><stop offset=".55" stopColor="#ee0021" /><stop offset="1" stopColor="#dc001d" />
        </linearGradient>
        <linearGradient id="logo-b" x1="1" y1="0" x2=".2" y2="1">
          <stop offset="0" stopColor="#ef0021" /><stop offset=".6" stopColor="#d8001c" /><stop offset="1" stopColor="#e6001f" />
        </linearGradient>
      </defs>
      <path fill="url(#logo-b)" d="M544 0h480L510 825 385 623l112-123 217-347H454z" />
      <path fill="url(#logo-a)" d="M0 0h262l230 375-50 42 55 83 13 325z" />
    </svg>
  );
}
