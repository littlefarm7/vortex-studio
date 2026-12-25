//! Execução de programas com limite de tempo e de saída.
//!
//! O programa roda com as permissões do usuário. Isto controla o processo, não
//! o isola: por isso o agente sempre pede autorização antes.

use std::{
    collections::HashSet,
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, Command},
    sync::mpsc,
};

const OUTPUT_LIMIT: usize = 64 * 1024;

pub struct CommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// Variáveis acrescentadas ao ambiente do programa.
    pub env: Vec<(&'static str, String)>,
    pub timeout: Duration,
}

#[derive(Debug, Clone)]
pub struct CommandOutput {
    /// `None` se o processo foi encerrado por um sinal ou pelo limite de tempo.
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub duration: Duration,
}

/// Grupos de processos ativos, para encerrar tudo ao fechar o aplicativo.
static ACTIVE: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

/// Encerra o processo e seus filhos quando sai de escopo. Como a execução é
/// cancelada descartando o futuro, isto cobre conclusão, limite e cancelamento.
struct Tree(u32);

impl Tree {
    fn new(pid: u32) -> Self {
        if let Ok(mut active) = ACTIVE.lock() {
            active.get_or_insert_default().insert(pid);
        }
        Self(pid)
    }
}

impl Tree {
    fn forget(self) {
        if let Ok(mut active) = ACTIVE.lock() {
            active.get_or_insert_default().remove(&self.0);
        }
        std::mem::forget(self);
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        kill_tree(self.0);
        if let Ok(mut active) = ACTIVE.lock() {
            active.get_or_insert_default().remove(&self.0);
        }
    }
}

/// Encerra todos os programas iniciados por `run` que ainda estejam ativos.
pub fn kill_all() {
    if let Ok(active) = ACTIVE.lock() {
        for pid in active.iter().flatten() {
            kill_tree(*pid);
        }
    }
}

#[cfg(unix)]
fn kill_tree(pid: u32) {
    // SAFETY: `killpg` só envia um sinal; um grupo inexistente devolve erro.
    unsafe {
        libc::killpg(pid as libc::pid_t, libc::SIGKILL);
    }
}

#[cfg(windows)]
fn kill_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("taskkill")
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub type LineSink = Arc<dyn Fn(&str) + Send + Sync>;

/// Como [`run`], mas entrega cada linha da saída padrão assim que ela chega.
pub async fn run_with(spec: CommandSpec, on_line: LineSink) -> std::io::Result<CommandOutput> {
    execute(spec, Some(on_line)).await
}

/// Executa o programa diretamente, sem shell: `;`, `|` e `$()` são texto comum.
pub async fn run(spec: CommandSpec) -> std::io::Result<CommandOutput> {
    execute(spec, None).await
}

fn command(spec: &CommandSpec) -> Command {
    let mut command = Command::new(&spec.program);
    command
        .args(&spec.args)
        .current_dir(&spec.cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        // Se o aplicativo foi aberto de dentro do Claude Code, o que ele abrir não
        // pode se passar por parte daquela sessão.
        if is_secret(&text) || text.starts_with("CLAUDE_CODE_") || text == "CLAUDECODE" {
            command.env_remove(name);
        }
    }
    for (name, value) in crate::environment::outside_appimage() {
        // Uma chave retirada acima não volta.
        match value {
            Some(value) if !is_secret(&name.to_string_lossy()) => command.env(name, value),
            _ => command.env_remove(name),
        };
    }
    command.envs(spec.env.iter().map(|(name, value)| (name, value)));
    #[cfg(unix)]
    command.process_group(0);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

async fn execute(spec: CommandSpec, on_line: Option<LineSink>) -> std::io::Result<CommandOutput> {
    let started = Instant::now();
    let mut child = command(&spec).spawn()?;
    let tree = child.id().map(Tree::new);
    let stdout = capture(child.stdout.take(), on_line);
    let stderr = capture(child.stderr.take(), None);

    let status = tokio::time::timeout(spec.timeout, child.wait()).await;
    let timed_out = status.is_err();
    let duration = started.elapsed();
    drop(tree);
    let exit_code = match status {
        Ok(status) => status?.code(),
        Err(_) => None,
    };
    Ok(CommandOutput {
        exit_code,
        stdout: stdout.finish().await,
        stderr: stderr.finish().await,
        timed_out,
        duration,
    })
}

/// Programa que continua aberto enquanto a saída é lida. Descartar encerra tudo.
pub struct Session {
    /// Linhas inteiras da saída padrão, de qualquer tamanho. Acaba com o programa.
    pub lines: mpsc::UnboundedReceiver<String>,
    stderr: Capture,
    child: Child,
    _tree: Option<Tree>,
}

impl Session {
    /// Espera terminar e mantém abertos os programas que ele abriu, como o navegador.
    pub async fn leave(mut self) -> Option<i32> {
        let status = self.child.wait().await;
        if let Some(tree) = self._tree.take() {
            tree.forget();
        }
        status.ok()?.code()
    }

    /// Código de saída e saída de erro, depois que as linhas acabaram.
    pub async fn finish(mut self) -> (Option<i32>, String) {
        let status = tokio::time::timeout(Duration::from_secs(5), self.child.wait()).await;
        let code = status.ok().and_then(|s| s.ok()?.code());
        (code, self.stderr.finish().await)
    }
}

/// Abre o programa, entrega `input` e fecha a entrada. `spec.timeout` não se aplica.
pub fn open_session(spec: CommandSpec, input: String) -> std::io::Result<Session> {
    let mut child = command(&spec).stdin(Stdio::piped()).spawn()?;
    let tree = child.id().map(Tree::new);
    let stderr = capture(child.stderr.take(), None);
    if let Some(mut stdin) = child.stdin.take() {
        tokio::spawn(async move {
            // Se o programa fechou antes, o motivo aparece na saída de erro.
            let _ = stdin.write_all(input.as_bytes()).await;
        });
    }
    let (sender, lines) = mpsc::unbounded_channel();
    if let Some(stdout) = child.stdout.take() {
        tokio::spawn(async move {
            let mut stdout = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = stdout.next_line().await {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
    }
    Ok(Session {
        lines,
        stderr,
        child,
        _tree: tree,
    })
}

/// Chaves e senhas do ambiente do usuário não são repassadas ao programa.
fn is_secret(name: &str) -> bool {
    let name = name.to_uppercase();
    ["KEY", "TOKEN", "SECRET", "PASSWORD", "PASSWD", "CREDENTIAL"]
        .iter()
        .any(|word| name.contains(word))
}

struct Capture {
    buffer: Arc<Mutex<Buffer>>,
    task: tokio::task::JoinHandle<()>,
}

#[derive(Default)]
struct Buffer {
    head: Vec<u8>,
    tail: Vec<u8>,
    skipped: usize,
}

impl Buffer {
    /// Guarda o começo e o fim: erros costumam aparecer no fim.
    fn push(&mut self, mut bytes: &[u8]) {
        let room = (OUTPUT_LIMIT / 2).saturating_sub(self.head.len());
        let take = room.min(bytes.len());
        self.head.extend_from_slice(&bytes[..take]);
        bytes = &bytes[take..];
        self.tail.extend_from_slice(bytes);
        if self.tail.len() > OUTPUT_LIMIT {
            let excess = self.tail.len() - OUTPUT_LIMIT / 2;
            self.tail.drain(..excess);
            self.skipped += excess;
        }
    }

    fn text(&self) -> String {
        if self.skipped == 0 {
            let all = [self.head.as_slice(), self.tail.as_slice()].concat();
            return String::from_utf8_lossy(&all).into_owned();
        }
        format!(
            "{}\n[… {} bytes omitidos …]\n{}",
            String::from_utf8_lossy(&self.head),
            self.skipped,
            String::from_utf8_lossy(&self.tail)
        )
    }
}

fn capture(
    stream: Option<impl AsyncRead + Unpin + Send + 'static>,
    on_line: Option<LineSink>,
) -> Capture {
    let buffer = Arc::new(Mutex::new(Buffer::default()));
    let shared = buffer.clone();
    let task = tokio::spawn(async move {
        let Some(mut stream) = stream else { return };
        let mut chunk = [0u8; 8192];
        let mut line = Vec::new();
        while let Ok(n @ 1..) = stream.read(&mut chunk).await {
            if let Ok(mut buffer) = shared.lock() {
                buffer.push(&chunk[..n]);
            }
            let Some(on_line) = &on_line else { continue };
            for &byte in &chunk[..n] {
                match byte {
                    b'\n' => {
                        on_line(String::from_utf8_lossy(&line).trim_end());
                        line.clear();
                    }
                    // Uma linha sem fim não pode ocupar a memória toda.
                    _ if line.len() < OUTPUT_LIMIT => line.push(byte),
                    _ => {}
                }
            }
        }
    });
    Capture { buffer, task }
}

impl Capture {
    /// Não espera para sempre: um neto que escapou pode manter a saída aberta.
    async fn finish(mut self) -> String {
        if tokio::time::timeout(Duration::from_secs(1), &mut self.task)
            .await
            .is_err()
        {
            self.task.abort();
        }
        self.buffer.lock().map(|b| b.text()).unwrap_or_default()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn sh(script: &str, ms: u64) -> CommandSpec {
        CommandSpec {
            program: "sh".into(),
            args: vec!["-c".into(), script.into()],
            cwd: std::env::temp_dir(),
            env: vec![],
            timeout: Duration::from_millis(ms),
        }
    }

    #[tokio::test]
    async fn programs_opened_by_a_finished_session_stay_open() {
        let mut session =
            open_session(sh("sleep 30 >/dev/null 2>&1 & echo $!", 1), String::new()).unwrap();
        let pid = session.lines.recv().await.unwrap();
        assert_eq!(session.leave().await, Some(0));
        assert!(alive(&pid));
        std::process::Command::new("kill")
            .arg(&pid)
            .status()
            .unwrap();
    }

    #[tokio::test]
    async fn session_receives_input_and_streams_long_lines() {
        let script = "read x; echo \"$x\"; head -c 200000 /dev/zero | tr '\\0' a; echo; echo erro >&2; exit 3";
        let mut session = open_session(sh(script, 1), "olá\n".into()).unwrap();
        assert_eq!(session.lines.recv().await.unwrap(), "olá");
        assert_eq!(session.lines.recv().await.unwrap().len(), 200_000);
        assert!(session.lines.recv().await.is_none());
        assert_eq!(session.finish().await, (Some(3), "erro\n".into()));
    }

    fn alive(pid: &str) -> bool {
        // O macOS não tem /proc. "Z" é um programa que já terminou.
        let out = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", pid])
            .output();
        out.is_ok_and(|o| {
            let state = String::from_utf8_lossy(&o.stdout).trim().to_string();
            !state.is_empty() && !state.starts_with('Z')
        })
    }

    #[tokio::test]
    async fn reports_output_and_exit_code() {
        let out = run(sh("echo oi; echo erro >&2; exit 3", 5000))
            .await
            .unwrap();
        assert_eq!(out.exit_code, Some(3));
        assert_eq!((out.stdout.trim(), out.stderr.trim()), ("oi", "erro"));
        assert!(!out.timed_out);
    }

    #[tokio::test]
    async fn arguments_are_not_interpreted() {
        let out = run(CommandSpec {
            program: "echo".into(),
            args: vec!["a; touch /tmp/x $(id)".into()],
            ..sh("", 5000)
        })
        .await
        .unwrap();
        assert_eq!(out.stdout.trim(), "a; touch /tmp/x $(id)");
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn timeout_and_cancel_kill_grandchildren() {
        let out = run(sh("sleep 60 & echo $!; wait", 300)).await.unwrap();
        assert!(out.timed_out);
        assert!(out.duration < Duration::from_secs(3));
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(!alive(out.stdout.trim()));

        let file = std::env::temp_dir().join(format!("vortex-pid-{}", std::process::id()));
        let script = format!("sleep 60 & echo $! > {}; wait", file.display());
        let cancelled =
            tokio::time::timeout(Duration::from_millis(300), run(sh(&script, 60_000))).await;
        assert!(cancelled.is_err());
        tokio::time::sleep(Duration::from_millis(100)).await;
        let pid = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(!alive(pid.trim()));
    }

    #[tokio::test]
    async fn long_output_keeps_start_and_end() {
        let out = run(sh("echo inicio; yes | head -c 500000; echo fim", 5000))
            .await
            .unwrap();
        assert!(out.stdout.starts_with("inicio"));
        assert!(out.stdout.trim_end().ends_with("fim"));
        assert!(out.stdout.len() < 2 * OUTPUT_LIMIT);
    }

    #[tokio::test]
    async fn lines_arrive_while_running() {
        let seen = Arc::new(Mutex::new(vec![]));
        let sink = seen.clone();
        let started = Instant::now();
        let on_line = Arc::new(move |l: &str| {
            sink.lock()
                .unwrap()
                .push((l.to_string(), started.elapsed()));
        });
        let spec = sh("echo um; sleep 0.4; printf 'ação\\nfim'", 5000);
        let out = run_with(spec, on_line).await.unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!((seen[0].0.as_str(), seen[1].0.as_str()), ("um", "ação"));
        assert!(seen[0].1 < Duration::from_millis(300));
        assert!(out.stdout.ends_with("fim"));
    }

    #[test]
    fn secrets_are_recognized() {
        assert!(is_secret("ANTHROPIC_API_KEY") && is_secret("gh_token"));
        assert!(!is_secret("PATH") && !is_secret("HOME"));
    }
}
