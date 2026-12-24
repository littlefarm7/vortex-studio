//! Vortex no celular.
//!
//! O aplicativo Android mostra esta mesma interface. Cada ação dele chega por uma
//! conexão criptografada e é atendida pelos mesmos comandos que a janela usa: não
//! há uma segunda implementação de nada.
//!
//! Um celular pareado tem o mesmo poder de quem está sentado ao computador. Por isso:
//! - o servidor vem desligado e só aceita quem leu o QR code mostrado na tela;
//! - o código vale uma vez, por poucos minutos;
//! - o celular confere a impressão digital do certificado, lida no mesmo QR code;
//! - um aparelho removido perde o acesso na hora.

mod access;
mod bridge;
mod server;

pub use bridge::{intercept, Bridge};

use crate::{
    commands::{internal, with_store, CmdResult},
    AppState,
};
use access::{Access, Device};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State};

const ENABLED: &str = "celular.enabled";
const DEVICES: &str = "celular.devices";
/// Porta fixa: o celular reencontra o computador depois de reiniciar.
const PORT: u16 = 47810;

#[derive(Default)]
pub struct Celular {
    running: Mutex<Option<Running>>,
}

struct Running {
    handle: axum_server::Handle<std::net::SocketAddr>,
    port: u16,
    access: Arc<Access>,
    /// Anuncia o computador na rede. Encerrado junto com o servidor.
    announcer: Option<mdns_sd::ServiceDaemon>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.handle.shutdown();
        if let Some(announcer) = &self.announcer {
            let _ = announcer.shutdown();
        }
    }
}

#[derive(Serialize)]
pub struct CelularStatus {
    enabled: bool,
    /// Endereços deste computador na rede.
    addresses: Vec<String>,
    devices: Vec<Device>,
}

#[derive(Serialize)]
pub struct Pairing {
    /// Desenho do QR code, em SVG.
    qr: String,
    /// O mesmo conteúdo, para colar no aplicativo se a câmera não funcionar.
    link: String,
    seconds: u64,
}

fn addresses(port: u16) -> Vec<String> {
    let mut found: Vec<_> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.is_loopback())
        .filter_map(|i| match i.ip() {
            std::net::IpAddr::V4(ip) if !ip.is_link_local() => Some(ip),
            _ => None,
        })
        // Redes de contêineres e máquinas virtuais não chegam ao celular.
        .collect();
    // As redes de casa primeiro.
    found.sort_by_key(|ip| (ip.octets()[0] != 192, *ip));
    found.dedup();
    found.iter().map(|ip| format!("{ip}:{port}")).collect()
}

fn computer_name() -> String {
    let name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::fs::read_to_string("/etc/hostname"))
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default();
    let name: String = name
        .trim()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | ' '))
        .take(40)
        .collect();
    if name.is_empty() {
        "Computador".into()
    } else {
        name
    }
}

fn devices(state: &AppState) -> CmdResult<Vec<Device>> {
    with_store(state, "celular", |s| {
        let saved = s.setting(DEVICES)?;
        Ok(saved
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default())
    })
}

fn save_devices(app: &AppHandle, devices: &[Device]) {
    let state = app.state::<AppState>();
    let json = serde_json::to_string(devices).unwrap_or_default();
    let saved = with_store(&state, "celular", |s| {
        Ok(s.set_setting(DEVICES, Some(&json))?)
    });
    if let Err(e) = saved {
        tracing::error!("aparelhos não gravados: {}", e.message);
    }
}

/// Liga o servidor, se o usuário o deixou ligado.
pub fn restore(app: &AppHandle) {
    let state = app.state::<AppState>();
    let on = with_store(&state, "celular", |s| Ok(s.setting(ENABLED)?));
    if matches!(on, Ok(Some(v)) if v == "true") {
        if let Err(e) = start(app) {
            tracing::error!("celular: {}", e.message);
        }
    }
}

fn start(app: &AppHandle) -> CmdResult<()> {
    let celular = app.state::<Celular>();
    let mut running = celular.running.lock().unwrap_or_else(|e| e.into_inner());
    if running.is_some() {
        return Ok(());
    }
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| internal(format!("Pasta de dados indisponível: {e}")))?
        .join("celular");
    let state = app.state::<AppState>();
    let access = Arc::new(Access::open(&dir, devices(&state)?).map_err(|e| {
        internal(format!(
            "Não foi possível preparar a conexão com o celular: {e}"
        ))
    })?);
    let (handle, port) = server::start(app, access.clone(), &dir)
        .map_err(|e| internal(format!("O servidor do celular não abriu: {e}")))?;
    let announcer = announce(port, &access.fingerprint)
        .inspect_err(|e| tracing::warn!("computador não anunciado na rede: {e}"))
        .ok();
    *running = Some(Running {
        handle,
        port,
        access,
        announcer,
    });
    tracing::info!(port, "celular ligado");
    Ok(())
}

/// O celular procura este nome quando o endereço do computador muda.
fn announce(port: u16, fingerprint: &str) -> Result<mdns_sd::ServiceDaemon, mdns_sd::Error> {
    let daemon = mdns_sd::ServiceDaemon::new()?;
    let id = &fingerprint[..16];
    let info = mdns_sd::ServiceInfo::new(
        "_vortexstudio._tcp.local.",
        &format!("vortex-{id}"),
        &format!("vortex-{id}.local."),
        "",
        port,
        &[("d", id)][..],
    )?
    .enable_addr_auto();
    daemon.register(info)?;
    Ok(daemon)
}

fn status(app: &AppHandle) -> CmdResult<CelularStatus> {
    let state = app.state::<AppState>();
    let celular = app.state::<Celular>();
    let running = celular.running.lock().unwrap_or_else(|e| e.into_inner());
    Ok(CelularStatus {
        enabled: running.is_some(),
        addresses: running
            .as_ref()
            .map(|r| addresses(r.port))
            .unwrap_or_default(),
        devices: match &*running {
            Some(r) => r.access.devices(),
            None => devices(&state)?,
        },
    })
}

#[tauri::command(async)]
pub fn celular_status(app: AppHandle) -> CmdResult<CelularStatus> {
    status(&app)
}

#[tauri::command(async)]
pub fn celular_enable(
    app: AppHandle,
    state: State<AppState>,
    on: bool,
) -> CmdResult<CelularStatus> {
    if on {
        start(&app)?;
    } else {
        let celular = app.state::<Celular>();
        let stopped = celular
            .running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        drop(stopped);
        app.state::<Bridge>().clear();
    }
    with_store(&state, "celular", |s| {
        Ok(s.set_setting(ENABLED, on.then_some("true"))?)
    })?;
    status(&app)
}

/// Mostra um QR code novo. O anterior deixa de valer.
#[tauri::command(async)]
pub fn celular_pair(app: AppHandle) -> CmdResult<Pairing> {
    let celular = app.state::<Celular>();
    let running = celular.running.lock().unwrap_or_else(|e| e.into_inner());
    let Some(running) = &*running else {
        return Err(internal("Ligue o acesso pelo celular antes de parear."));
    };
    let addresses = addresses(running.port);
    if addresses.is_empty() {
        return Err(internal(
            "Este computador não está em nenhuma rede. Conecte-o ao mesmo Wi-Fi do celular.",
        ));
    }
    let code = running.access.new_code();
    let name = computer_name().replace(' ', "%20");
    let link = format!(
        "vortex://parear?e={}&d={}&c={code}&n={name}",
        addresses.join(","),
        running.access.fingerprint
    );
    let qr = qrcode::QrCode::new(&link)
        .map_err(|e| internal(e.to_string()))?
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(240, 240)
        .build();
    Ok(Pairing {
        qr,
        link,
        seconds: access::CODE_LIFE.as_secs(),
    })
}

#[tauri::command(async)]
pub fn celular_remove(app: AppHandle, id: String) -> CmdResult<CelularStatus> {
    {
        let state = app.state::<AppState>();
        let celular = app.state::<Celular>();
        let running = celular.running.lock().unwrap_or_else(|e| e.into_inner());
        let left = match &*running {
            Some(r) => r.access.remove(&id),
            None => devices(&state)?
                .into_iter()
                .filter(|d| d.id != id)
                .collect(),
        };
        save_devices(&app, &left);
    }
    app.state::<Bridge>().forget_device(&id);
    status(&app)
}
