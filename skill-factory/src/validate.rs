//! Verificações feitas antes de uma Skill ficar disponível.
//!
//! As verificações estáticas nunca executam o código da Skill. O teste próprio
//! executa, por isso só roda com autorização e em uma cópia temporária.

use crate::{
    package::{is_safe_path, Package},
    Result,
};
use serde::{Deserialize, Serialize};
use std::{path::Path, time::Duration};
use vortex_native_tools::{first_working, is_installed, run, CommandSpec};
use vortex_storage::VersionStatus;

const MAX_INSTRUCTIONS: usize = 60_000;
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
const TEST_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Ok,
    /// Não impede o uso.
    Warning,
    /// Falta uma etapa, como o teste próprio.
    Pending,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub level: Level,
    pub message: String,
}

fn check(level: Level, message: impl Into<String>) -> Check {
    Check {
        level,
        message: message.into(),
    }
}

pub(crate) fn status(report: &[Check]) -> VersionStatus {
    let has = |level| report.iter().any(|c| c.level == level);
    if has(Level::Error) {
        VersionStatus::Invalid
    } else if has(Level::Pending) {
        VersionStatus::Pending
    } else {
        VersionStatus::Valid
    }
}

/// Candidatos a interpretador de um script, pela extensão.
pub fn interpreter(path: &str) -> Option<&'static [&'static str]> {
    match path.rsplit_once('.')?.1 {
        "py" => Some(&["python3", "python"]),
        "js" | "mjs" => Some(&["node"]),
        _ => None,
    }
}

/// Erros de conteúdo, encontrados sem tocar no disco nem iniciar processos.
/// `require_test` vale para Skills do agente: código gerado precisa de teste.
pub(crate) fn content(package: &Package, require_test: bool) -> Vec<Check> {
    let m = &package.manifest;
    let mut out = Vec::new();
    let mut error = |message: String| out.push(check(Level::Error, message));
    if m.name.is_empty() || m.name.chars().count() > 80 {
        error("O nome deve ter de 1 a 80 caracteres.".into());
    }
    if m.description.is_empty() || m.description.chars().count() > 1024 {
        error("A descrição deve ter de 1 a 1.024 caracteres e dizer quando usar a Skill.".into());
    }
    let size = package.instructions.chars().count();
    if !(20..=MAX_INSTRUCTIONS).contains(&size) {
        error(format!(
            "As instruções devem ter de 20 a {MAX_INSTRUCTIONS} caracteres. Têm {size}."
        ));
    }
    for path in package.files.keys().filter(|p| !is_safe_path(p)) {
        error(format!("Caminho de arquivo inválido: \"{path}\"."));
    }
    if let Some(test) = &m.test {
        if !package.files.contains_key(test) {
            error(format!(
                "O teste \"{test}\" não está nos arquivos da Skill."
            ));
        } else if interpreter(test).is_none() {
            error("O teste deve ser um script .py, .js ou .mjs.".into());
        }
    } else if require_test && !package.scripts().is_empty() {
        error("Uma Skill com scripts precisa de um teste próprio, indicado em \"test\".".into());
    }
    for (path, bytes) in &package.files {
        if path.ends_with(".json") {
            if let Err(e) = serde_json::from_slice::<serde_json::Value>(bytes) {
                error(format!("{path} não é um JSON válido: {e}"));
            }
        }
    }
    out
}

/// Todas as verificações sobre uma versão já gravada em `dir`.
pub(crate) async fn full(
    package: &Package,
    dir: &Path,
    require_test: bool,
    run_test: bool,
) -> Result<Vec<Check>> {
    let mut report = content(package, require_test);
    report.extend(syntax(package, dir).await);
    report.extend(dependencies(package).await);
    let failed = report.iter().any(|c| c.level == Level::Error);
    if !failed {
        report.insert(0, check(Level::Ok, "Estrutura e arquivos conferidos."));
    }
    match &package.manifest.test {
        Some(test) if !failed && run_test => report.push(own_test(test, dir).await?),
        Some(test) if !failed => report.push(check(
            Level::Pending,
            format!("Falta executar o teste da Skill ({test})."),
        )),
        None if !package.scripts().is_empty() => report.push(check(
            Level::Warning,
            "A Skill tem scripts, mas não tem teste próprio. Só a sintaxe foi conferida.",
        )),
        _ => {}
    }
    Ok(report)
}

/// Analisa a sintaxe sem executar o arquivo.
async fn syntax(package: &Package, dir: &Path) -> Vec<Check> {
    const PARSE: &str =
        "import ast,sys\nfor p in sys.argv[1:]:\n    ast.parse(open(p,'rb').read(), p)";
    let mut out = Vec::new();
    for (language, extensions, commands) in [
        ("Python", &["py"][..], &["python3", "python"][..]),
        ("JavaScript", &["js", "mjs"][..], &["node"][..]),
    ] {
        let files: Vec<&String> = package
            .files
            .keys()
            .filter(|p| {
                is_safe_path(p)
                    && p.rsplit_once('.')
                        .is_some_and(|(_, e)| extensions.contains(&e))
            })
            .collect();
        if files.is_empty() {
            continue;
        }
        let Some(program) = first_working(commands) else {
            out.push(check(
                Level::Warning,
                format!("{language} não está instalado: a sintaxe não foi conferida e os scripts não vão rodar."),
            ));
            continue;
        };
        for file in files {
            let path = dir.join(file).display().to_string();
            let args = if language == "Python" {
                vec!["-I".into(), "-c".into(), PARSE.into(), path]
            } else {
                vec!["--check".into(), path]
            };
            match execute(program, args, dir, CHECK_TIMEOUT).await {
                Ok(o) if o.exit_code == Some(0) => {}
                Ok(o) => out.push(check(
                    Level::Error,
                    format!("Erro de sintaxe em {file}: {}", tail(&o.stderr)),
                )),
                Err(e) => out.push(check(
                    Level::Warning,
                    format!("Não foi possível conferir {file}: {e}"),
                )),
            }
        }
    }
    out
}

/// O que falta instalar é aviso, não erro: a Skill está certa, o computador não.
async fn dependencies(package: &Package) -> Vec<Check> {
    let deps = &package.manifest.dependencies;
    let mut out: Vec<Check> = deps
        .programs
        .iter()
        .filter(|p| !is_installed(p))
        .map(|p| check(Level::Warning, format!("Programa não encontrado: {p}.")))
        .collect();
    if !deps.python.is_empty() {
        const FIND: &str = "import importlib.metadata as m,sys\nfor p in sys.argv[1:]:\n    try: m.version(p)\n    except Exception: print(p)";
        let names: Vec<String> = deps
            .python
            .iter()
            .map(|d| {
                let end = d.find(|c: char| !c.is_alphanumeric() && !"-_.".contains(c));
                d[..end.unwrap_or(d.len())].to_string()
            })
            .collect();
        if let Some(python) = first_working(&["python3", "python"]) {
            let mut args = vec!["-c".to_string(), FIND.into()];
            args.extend(names);
            if let Ok(o) = execute(python, args, &std::env::temp_dir(), CHECK_TIMEOUT).await {
                out.extend(o.stdout.lines().map(|p| {
                    check(
                        Level::Warning,
                        format!("Pacote Python não instalado: {}.", p.trim()),
                    )
                }));
            }
        }
    }
    if !deps.npm.is_empty() {
        out.push(check(
            Level::Warning,
            format!("Pacotes npm não verificados: {}.", deps.npm.join(", ")),
        ));
    }
    out
}

async fn own_test(test: &str, dir: &Path) -> Result<Check> {
    let Some(program) = interpreter(test).and_then(first_working) else {
        return Ok(check(
            Level::Pending,
            format!("O interpretador de {test} não está instalado."),
        ));
    };
    // Em uma cópia: o teste pode gravar arquivos sem alterar a versão.
    let copy = tempfile::TempDir::new()?;
    Package::read(dir)?.write(copy.path())?;
    let args = vec![copy.path().join(test).display().to_string()];
    Ok(
        match execute(program, args, copy.path(), TEST_TIMEOUT).await {
            Ok(o) if o.exit_code == Some(0) => {
                check(Level::Ok, format!("Teste aprovado ({test})."))
            }
            Ok(o) if o.timed_out => check(
                Level::Error,
                format!("O teste passou de {} s.", TEST_TIMEOUT.as_secs()),
            ),
            Ok(o) => {
                let output = if o.stderr.trim().is_empty() {
                    &o.stdout
                } else {
                    &o.stderr
                };
                check(Level::Error, format!("Teste reprovado: {}", tail(output)))
            }
            Err(e) => check(Level::Error, format!("O teste não iniciou: {e}")),
        },
    )
}

async fn execute(
    program: &str,
    args: Vec<String>,
    cwd: &Path,
    timeout: Duration,
) -> std::io::Result<vortex_native_tools::CommandOutput> {
    run(CommandSpec {
        program: program.into(),
        args,
        cwd: cwd.into(),
        env: vec![("PYTHONDONTWRITEBYTECODE", "1".into())],
        timeout,
    })
    .await
}

fn tail(text: &str) -> String {
    let text = text.trim();
    let skip = text.chars().count().saturating_sub(800);
    text.chars().skip(skip).collect()
}
