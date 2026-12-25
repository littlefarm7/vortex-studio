//! O computador do usuário e o que cabe nele.

use crate::catalog::Model;
use serde::Serialize;
use std::{path::Path, time::Duration};
use vortex_native_tools::{run, CommandSpec};

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Machine {
    /// Em bytes.
    pub memory: u64,
    pub disk_free: u64,
    pub gpu: Option<Gpu>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Gpu {
    pub name: String,
    pub memory: u64,
    /// Usa a memória do computador, como nos Macs com chip Apple.
    pub shared: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    /// Não cabe na memória.
    No,
    /// Cabe, mas cada resposta demora.
    Slow,
    /// Cabe e responde em um tempo razoável, no processador.
    Good,
    /// Cabe inteiro na placa de vídeo.
    Fast,
}

const GB: f64 = 1e9;
/// Placas menores não ajudam: são a parte de vídeo do próprio processador.
const SMALLEST_GPU: u64 = 3_000_000_000;
/// O sistema, o próprio Vortex e o navegador que desenha as cenas.
const SYSTEM: f64 = 3.0 * GB;
/// A conversa e a visão.
const WORK: f64 = 1.3 * GB;
/// Lido por segundo da memória comum. Medido em um processador de 4 núcleos: 8 palavras
/// por segundo com 3 GB. Computadores novos passam disto.
const READ: f64 = 24.0 * GB;
/// Abaixo disto, em pedaços de palavra por segundo, a espera incomoda.
const COMFORT: f64 = 6.0;

impl Model {
    pub(crate) fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// Memória do computador, ao todo, para usar sem placa de vídeo.
    pub(crate) fn memory(&self) -> u64 {
        (self.size() as f64 + WORK + SYSTEM) as u64
    }

    /// Sobra memória para uma segunda cópia do modelo, arrumada para o processador:
    /// responde cerca de 40% mais rápido.
    pub(crate) fn doubled(&self, machine: &Machine) -> bool {
        self.memory() + self.size() + 2_000_000_000 <= machine.memory
    }

    pub(crate) fn fit(&self, machine: &Machine) -> Fit {
        let on_gpu = self.size() as f64 * 1.05 + GB;
        if let Some(gpu) = &machine.gpu {
            let share = if gpu.shared { 0.7 } else { 1.0 };
            if on_gpu <= gpu.memory as f64 * share {
                return Fit::Fast;
            }
        }
        if self.memory() > machine.memory {
            Fit::No
        } else if READ / self.active as f64 >= COMFORT {
            Fit::Good
        } else {
            Fit::Slow
        }
    }
}

/// O mais capaz entre os que respondem mais depressa.
pub(crate) fn recommended(models: &'static [Model], machine: &Machine) -> Option<&'static Model> {
    [Fit::Fast, Fit::Good, Fit::Slow]
        .into_iter()
        .find_map(|fit| {
            let mut found = models.iter().filter(|m| m.fit(machine) == fit);
            // Entre os lentos, o menor.
            if fit == Fit::Slow {
                found.next()
            } else {
                found.next_back()
            }
        })
}

impl Machine {
    /// `dir` diz em qual disco os modelos ficam.
    pub async fn detect(dir: &Path) -> Self {
        let mut system = sysinfo::System::new();
        system.refresh_memory();
        let memory = system.total_memory();
        Self {
            memory,
            disk_free: disk_free(dir),
            gpu: gpu(memory).await,
        }
    }
}

fn disk_free(dir: &Path) -> u64 {
    // A pasta pode ainda não existir: vale a mais próxima acima dela.
    let real = dir
        .ancestors()
        .find_map(|d| d.canonicalize().ok())
        .unwrap_or_default();
    let real = real.to_string_lossy();
    // O Windows acrescenta este começo aos caminhos completos.
    let real = Path::new(real.trim_start_matches(r"\\?\"));
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks
        .iter()
        .filter(|d| real.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map_or(0, |d| d.available_space())
}

async fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = run(CommandSpec {
        program: program.into(),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: std::env::temp_dir(),
        env: vec![],
        timeout: Duration::from_secs(10),
    })
    .await
    .ok()?;
    (out.exit_code == Some(0)).then_some(out.stdout)
}

async fn gpu(memory: u64) -> Option<Gpu> {
    if cfg!(target_os = "macos") {
        return cfg!(target_arch = "aarch64").then(|| Gpu {
            name: "Chip da Apple".into(),
            memory,
            shared: true,
        });
    }
    let query = [
        "--query-gpu=name,memory.total",
        "--format=csv,noheader,nounits",
    ];
    let mut found = output("nvidia-smi", &query)
        .await
        .map(|text| nvidia(&text))
        .unwrap_or_default();
    if found.is_empty() && cfg!(windows) {
        let script = "Get-ItemProperty 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\\
            {4d36e968-e325-11ce-bfc1-08002be10318}\\0*' -ErrorAction SilentlyContinue | \
            Where-Object { $_.'HardwareInformation.qwMemorySize' } | \
            ForEach-Object { \"$($_.DriverDesc)|$($_.'HardwareInformation.qwMemorySize')\" }";
        let args = ["-NoProfile", "-NonInteractive", "-Command", script];
        found = output("powershell", &args)
            .await
            .map(|text| registry(&text))
            .unwrap_or_default();
    }
    if found.is_empty() && cfg!(target_os = "linux") {
        found = amd(Path::new("/sys/class/drm"));
    }
    found
        .into_iter()
        .filter(|g| g.memory >= SMALLEST_GPU)
        .max_by_key(|g| g.memory)
}

fn nvidia(text: &str) -> Vec<Gpu> {
    text.lines()
        .filter_map(|line| {
            let (name, mib) = line.rsplit_once(',')?;
            Some(Gpu {
                name: name.trim().into(),
                memory: mib.trim().parse::<u64>().ok()? * 1024 * 1024,
                shared: false,
            })
        })
        .collect()
}

fn registry(text: &str) -> Vec<Gpu> {
    text.lines()
        .filter_map(|line| {
            let (name, bytes) = line.rsplit_once('|')?;
            Some(Gpu {
                name: name.trim().into(),
                memory: bytes.trim().parse().ok()?,
                shared: false,
            })
        })
        .collect()
}

/// Só o driver da AMD informa a memória desta forma.
fn amd(root: &Path) -> Vec<Gpu> {
    let cards = std::fs::read_dir(root).into_iter().flatten().flatten();
    cards
        .filter_map(|card| {
            let file = card.path().join("device/mem_info_vram_total");
            Some(Gpu {
                name: "Placa AMD Radeon".into(),
                memory: std::fs::read_to_string(file).ok()?.trim().parse().ok()?,
                shared: false,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::MODELS;

    const GIB: u64 = 1024 * 1024 * 1024;

    fn machine(memory: u64, gpu: Option<(u64, bool)>) -> Machine {
        Machine {
            // O sistema informa um pouco menos que o vendido.
            memory: memory * GIB * 96 / 100,
            disk_free: 1000 * GIB,
            gpu: gpu.map(|(size, shared)| Gpu {
                name: "Placa".into(),
                memory: size * GIB,
                shared,
            }),
        }
    }

    #[test]
    fn each_computer_gets_a_model_that_fits() {
        for (machine, expected) in [
            (machine(4, None), None),
            (machine(8, None), Some("equilibrado")),
            (machine(16, None), Some("equilibrado")),
            (machine(32, None), Some("avancado")),
            (machine(64, None), Some("maximo")),
            (machine(8, Some((6, false))), Some("equilibrado")),
            (machine(16, Some((8, false))), Some("forte")),
            (machine(32, Some((16, false))), Some("forte")),
            (machine(64, Some((24, false))), Some("profissional")),
            (machine(16, Some((16, true))), Some("forte")),
        ] {
            let found = recommended(MODELS, &machine).map(|m| m.id);
            assert_eq!(found, expected, "{machine:?}");
        }
    }

    #[test]
    fn gpus_are_read_from_each_system() {
        let found = nvidia("NVIDIA GeForce RTX 4060, 8188\nNVIDIA T400, 2048\n");
        assert_eq!((found.len(), found[0].memory), (2, 8188 * 1024 * 1024));
        assert_eq!(found[0].name, "NVIDIA GeForce RTX 4060");
        let found = registry("AMD Radeon RX 7600|8573157376\r\nlixo\r\n");
        assert_eq!(found[0].memory, 8573157376);
        let tmp = tempfile::TempDir::new().unwrap();
        std::fs::create_dir_all(tmp.path().join("card1/device")).unwrap();
        std::fs::write(
            tmp.path().join("card1/device/mem_info_vram_total"),
            "17163091968\n",
        )
        .unwrap();
        assert_eq!(amd(tmp.path())[0].memory, 17163091968);
        assert!(nvidia("NVIDIA-SMI has failed").is_empty());
    }

    #[tokio::test]
    async fn this_computer_is_described() {
        let tmp = tempfile::TempDir::new().unwrap();
        let found = Machine::detect(&tmp.path().join("ainda/nao/existe")).await;
        assert!(found.memory > GIB && found.disk_free > 0, "{found:?}");
    }
}
