//! Actualizaciones desde GitHub Releases.
//!
//! Se consulta en segundo plano. Nunca se instala nada sin que el usuario lo pida,
//! y el archivo solo se usa si su SHA-256 coincide con el que publica GitHub.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES: &str = "https://github.com/Nhigtus/Tutor_Algorithm/releases";
const LATEST: &str = "https://api.github.com/repos/Nhigtus/Tutor_Algorithm/releases/latest";
const MAX_SIZE: u64 = 200_000_000;

/// Nombre del archivo publicado para este sistema. Debe coincidir con `compilar.yml`.
const ASSET: Option<&str> = if cfg!(all(windows, target_arch = "x86_64")) {
    Some("tutor_algorithm-windows-x86_64.exe")
} else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    Some("tutor_algorithm-linux-x86_64")
} else {
    None
};

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    url: String,
    sha256: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    /// Porcentaje descargado.
    Downloading(u8),
    /// Instalada: falta volver a abrir la app.
    Ready(String),
    Failed(String),
}

#[derive(Clone)]
pub struct Updater {
    state: Arc<Mutex<State>>,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

fn numbers(v: &str) -> Option<[u32; 3]> {
    let v: Vec<u32> = v.trim_start_matches('v').split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    v.try_into().ok()
}

/// La publicación, si es más nueva que `current` y sirve para este sistema.
fn newer(r: ApiRelease, current: &str, asset: &str) -> Result<Option<Release>, String> {
    let version = numbers(&r.tag_name).ok_or("La versión publicada tiene un nombre extraño.")?;
    if Some(version) <= numbers(current) {
        return Ok(None);
    }
    let a = r.assets.into_iter().find(|a| a.name == asset).ok_or("La versión nueva no tiene archivo para este sistema.")?;
    let sha256 = a
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or("La versión nueva no trae código de verificación.")?
        .to_lowercase();
    Ok(Some(Release {
        version: r.tag_name.trim_start_matches('v').into(),
        notes: r.body.unwrap_or_default(),
        url: a.browser_download_url,
        sha256,
    }))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .user_agent(&format!("Tutor_Algorithm/{VERSION}"))
        .try_proxy_from_env(true)
        .build()
}

fn check() -> Result<Option<Release>, String> {
    let asset = ASSET.ok_or("No se publican versiones para este sistema.")?;
    match agent().get(LATEST).set("Accept", "application/vnd.github+json").call() {
        Ok(r) => {
            let r = r.into_json().map_err(|_| "GitHub respondió algo inesperado.")?;
            newer(r, VERSION, asset)
        }
        Err(ureq::Error::Status(404, _)) => Ok(None), // todavía no hay publicaciones
        Err(ureq::Error::Status(403 | 429, _)) => Err("GitHub limitó las consultas. Prueba más tarde.".into()),
        Err(e) => Err(format!("No pude consultar GitHub: {e}")),
    }
}

fn install(r: &Release, progress: impl Fn(u8)) -> Result<(), String> {
    let resp = agent().get(&r.url).call().map_err(|e| format!("Falló la descarga: {e}"))?;
    let size: u64 = resp.header("Content-Length").and_then(|n| n.parse().ok()).unwrap_or(0);
    let mut reader = resp.into_reader().take(MAX_SIZE);
    let mut data = Vec::with_capacity(size.min(MAX_SIZE) as usize);
    let mut chunk = [0; 65536];
    loop {
        let n = reader.read(&mut chunk).map_err(|e| format!("Se cortó la descarga: {e}"))?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&chunk[..n]);
        if size > 0 {
            progress((data.len() as u64 * 100 / size).min(100) as u8);
        }
    }
    if hex(&Sha256::digest(&data)) != r.sha256 {
        return Err("El archivo descargado no coincide con el publicado, así que no lo instalé.".into());
    }
    let temp = std::env::temp_dir().join(format!("tutor_algorithm-{}-{}", r.version, std::process::id()));
    let result = std::fs::write(&temp, &data).and_then(|()| self_replace::self_replace(&temp));
    let _ = std::fs::remove_file(&temp);
    result.map_err(|e| format!("No pude reemplazar el programa ({e}). Descárgalo desde {RELEASES}"))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl Updater {
    pub fn new() -> Self {
        Updater { state: Arc::new(Mutex::new(State::Idle)) }
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    fn set(&self, s: State) {
        *self.state.lock().unwrap() = s;
    }

    pub fn dismiss(&self) {
        self.set(State::Idle);
    }

    /// `quiet`: al abrir la app, sin conexión no se molesta al usuario.
    pub fn check(&self, quiet: bool, wake: impl Fn() + Send + 'static) {
        if matches!(self.state(), State::Checking | State::Downloading(_) | State::Ready(_)) {
            return;
        }
        self.set(State::Checking);
        let me = self.clone();
        std::thread::spawn(move || {
            me.set(match check() {
                Ok(Some(r)) => State::Available(r),
                Ok(None) if quiet => State::Idle,
                Ok(None) => State::UpToDate,
                Err(_) if quiet => State::Idle,
                Err(e) => State::Failed(e),
            });
            wake();
        });
    }

    pub fn install(&self, wake: impl Fn() + Send + 'static) {
        let State::Available(r) = self.state() else { return };
        self.set(State::Downloading(0));
        let me = self.clone();
        std::thread::spawn(move || {
            let result = install(&r, |p| {
                me.set(State::Downloading(p));
                wake();
            });
            me.set(match result {
                Ok(()) => State::Ready(r.version.clone()),
                Err(e) => State::Failed(e),
            });
            wake();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api(tag: &str, digest: &str) -> ApiRelease {
        serde_json::from_value(serde_json::json!({
            "tag_name": tag, "body": null,
            "assets": [{"name": "app", "browser_download_url": "https://x", "digest": digest}]
        }))
        .unwrap()
    }

    #[test]
    fn compara_versiones() {
        let ok = "sha256:AB";
        assert!(newer(api("v0.10.0", ok), "0.9.5", "app").unwrap().is_some_and(|r| r.sha256 == "ab"));
        assert_eq!(newer(api("v0.9.5", ok), "0.9.5", "app"), Ok(None));
        assert_eq!(newer(api("v0.9.4", ok), "0.9.5", "app"), Ok(None));
        assert!(newer(api("v1.0.0", ok), "0.9.5", "otro").is_err());
        assert!(newer(api("v1.0.0", "md5:x"), "0.9.5", "app").is_err());
        assert!(newer(api("prueba", ok), "0.9.5", "app").is_err());
        assert!(numbers(VERSION).is_some());
    }
}
