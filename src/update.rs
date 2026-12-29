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
// En pruebas el programa lleva información de más y pesa mucho.
const MAX_SIZE: u64 = if cfg!(test) { 2_000_000_000 } else { 200_000_000 };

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
    /// En GitHub no hay ninguna versión publicada.
    Unpublished,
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
        .try_proxy_from_env(!cfg!(test)) // las pruebas usan un servidor de este mismo computador
        .build()
}

fn check(url: &str) -> Result<State, String> {
    let asset = ASSET.ok_or("No se publican versiones para este sistema.")?;
    match agent().get(url).set("Accept", "application/vnd.github+json").call() {
        Ok(r) => {
            let r = r.into_json().map_err(|_| "GitHub respondió algo inesperado.")?;
            Ok(newer(r, VERSION, asset)?.map_or(State::UpToDate, State::Available))
        }
        Err(ureq::Error::Status(404, _)) => Ok(State::Unpublished),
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
            me.set(match check(LATEST) {
                Ok(s @ State::Available(_)) => s,
                _ if quiet => State::Idle,
                Ok(s) => s,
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

    /// Un GitHub de mentira: responde la publicación y entrega el archivo.
    fn server(tag: &'static str, file: Vec<u8>, digest: String) -> String {
        use std::io::{BufRead, BufReader, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let link = format!("{base}/archivo");
        std::thread::spawn(move || {
            for c in l.incoming() {
                let mut c = c.unwrap();
                let mut first = String::new();
                let mut r = BufReader::new(c.try_clone().unwrap());
                r.read_line(&mut first).unwrap();
                let mut line = String::new();
                while r.read_line(&mut line).unwrap() > 2 {
                    line.clear();
                }
                let api = serde_json::json!({ "tag_name": tag, "assets": [{ "name": ASSET, "browser_download_url": link, "digest": digest }] });
                let (code, body) = if first.contains("/archivo") {
                    ("200 OK", file.clone())
                } else if first.contains("/nada") {
                    ("404 Not Found", b"{}".to_vec())
                } else {
                    ("200 OK", api.to_string().into_bytes())
                };
                let _ = write!(c, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = c.write_all(&body);
            }
        });
        base
    }

    /// Lo ejecuta la prueba de abajo en una copia del programa: esa copia se reemplaza a sí misma.
    #[test]
    #[ignore]
    fn actualizarse() {
        let Ok(url) = std::env::var("PRUEBA_ACTUALIZAR") else { return };
        let Ok(State::Available(r)) = check(&url) else { panic!("no encontró la versión nueva") };
        match install(&r, |_| {}) {
            Ok(()) => println!("instalada {}", r.version),
            Err(e) => println!("rechazada: {e}"),
        }
    }

    /// De principio a fin y en cada sistema: consulta, descarga, verifica, reemplaza y vuelve a abrir.
    #[test]
    fn se_actualiza_de_verdad() {
        let me = std::env::current_exe().unwrap();
        let dir = std::env::temp_dir().join(format!("tutor-prueba-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // La «versión nueva» es este mismo programa con unos bytes de más: así se puede abrir después.
        let mut new = std::fs::read(&me).unwrap();
        new.extend_from_slice(b"version nueva");
        let app = dir.join(if cfg!(windows) { "app con espacios.exe" } else { "app con espacios" });
        let run = |url: &str| {
            let out = std::process::Command::new(&app)
                .args(["--exact", "update::tests::actualizarse", "--ignored", "--nocapture"])
                .env("PRUEBA_ACTUALIZAR", url)
                .output()
                .unwrap();
            // La salida de errores también cuenta: ahí está el motivo si algo falla.
            format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
        };
        std::fs::copy(&me, &app).unwrap();
        let old = std::fs::read(&app).unwrap();

        let bad = server("v99.0.0", new.clone(), format!("sha256:{}", "0".repeat(64)));
        let said = run(&bad);
        assert!(said.contains("rechazada: El archivo descargado no coincide"), "{said}");
        assert!(std::fs::read(&app).unwrap() == old, "un archivo alterado no se instala");

        let good = server("v99.0.0", new.clone(), format!("sha256:{}", hex(&Sha256::digest(&new))));
        let said = run(&good);
        assert!(said.contains("instalada 99.0.0"), "{said}");
        assert!(std::fs::read(&app).unwrap() == new, "el programa quedó reemplazado");
        assert!(run(&good).contains("instalada"), "la versión nueva abre");

        assert_eq!(check(&format!("{good}/nada")), Ok(State::Unpublished));
        let same = server(concat!("v", env!("CARGO_PKG_VERSION")), vec![], "sha256:0".into());
        assert_eq!(check(&same), Ok(State::UpToDate));
        let _ = std::fs::remove_dir_all(&dir);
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
