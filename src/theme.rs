//! Temas. Los colores no se escriben en ningún otro archivo.
//! El usuario puede poner los suyos como .json en su carpeta de temas.

use crate::doc::Category;
use eframe::egui::{self, Color32, CornerRadius, Stroke};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Color escrito como "#rrggbb".
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Hex(pub u32);

impl TryFrom<String> for Hex {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        let h = s.trim_start_matches('#');
        match u32::from_str_radix(h, 16) {
            Ok(n) if h.len() == 6 => Ok(Hex(n)),
            _ => Err(format!("«{s}» no es un color como #1a2b3c")),
        }
    }
}

impl From<Hex> for String {
    fn from(h: Hex) -> String {
        format!("#{:06x}", h.0)
    }
}

impl From<Hex> for Color32 {
    fn from(h: Hex) -> Color32 {
        Color32::from_rgb((h.0 >> 16) as u8, (h.0 >> 8) as u8, h.0 as u8)
    }
}

macro_rules! theme {
    ($($field:ident = $dark:literal, $light:literal;)*) => {
        #[derive(Clone, Debug, Serialize, Deserialize)]
        #[serde(default)]
        pub struct Theme {
            pub nombre: String,
            pub oscuro: bool,
            $(pub $field: Hex,)*
        }
        impl Theme {
            pub fn night() -> Self {
                Theme { nombre: "Noche".into(), oscuro: true, $($field: Hex($dark),)* }
            }
            pub fn day() -> Self {
                Theme { nombre: "Día".into(), oscuro: false, $($field: Hex($light),)* }
            }
        }
    };
}

// Los nombres van en español porque son los que el usuario ve en su archivo.
theme! {
    fondo          = 0x14181f, 0xf4f5f2;
    panel          = 0x1b212b, 0xffffff;
    borde          = 0x303a49, 0xd3d7d9;
    texto          = 0xdfe5ec, 0x1d2630;
    texto_suave    = 0x8e9bab, 0x5d6975;
    acento         = 0xf2b84b, 0xb86e00;
    error          = 0xff7a70, 0xb92f27;
    // Bloques: el texto encima siempre es claro.
    funcion        = 0x7a5bc0, 0x6f4fb8;
    decision       = 0xb8672a, 0xb05c1e;
    ciclo          = 0x2f8558, 0x247a4c;
    datos          = 0x33699f, 0x2c6399;
    entrada_salida = 0x1f7f8a, 0x17747f;
    flujo          = 0xa8455e, 0xa33b55;
    estructura     = 0x566375, 0x566375;
    codigo         = 0x454f5e, 0x6b7684;
    texto_bloque   = 0xffffff, 0xffffff;
    // Dibujos.
    casilla        = 0x27303d, 0xe9ecee;
    cambia         = 0xf2b84b, 0xe9a227;
    lee            = 0x55b4e8, 0x2f8fc9;
    barra          = 0x4b6c92, 0x9db7d1;
    visitado       = 0x2f8558, 0x7fc49e;
    // Código.
    cod_clave      = 0xc49bf0, 0x7a35b5;
    cod_texto      = 0x9ccb86, 0x3c7a24;
    cod_numero     = 0xf0a878, 0xa94f10;
    cod_comentario = 0x7d8a9a, 0x6f7b86;
    cod_funcion    = 0x7cc0f0, 0x1f66a8;
}

impl Default for Theme {
    fn default() -> Self {
        Theme::night()
    }
}

impl Theme {
    pub fn category(&self, c: Category) -> Color32 {
        match c {
            Category::Function => self.funcion,
            Category::Decision => self.decision,
            Category::Loop => self.ciclo,
            Category::Data => self.datos,
            Category::Io => self.entrada_salida,
            Category::Flow => self.flujo,
            Category::Structure => self.estructura,
            Category::Comment | Category::Code => self.codigo,
        }
        .into()
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut v = if self.oscuro { egui::Visuals::dark() } else { egui::Visuals::light() };
        let line = Stroke::new(1.0_f32, self.borde);
        v.override_text_color = Some(self.texto.into());
        v.panel_fill = self.panel.into();
        v.window_fill = self.panel.into();
        v.window_stroke = line;
        v.extreme_bg_color = self.fondo.into();
        v.faint_bg_color = self.casilla.into();
        v.selection.bg_fill = Color32::from(self.lee).gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0_f32, self.lee);
        v.hyperlink_color = self.lee.into();
        let w = &mut v.widgets;
        for s in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            s.corner_radius = CornerRadius::same(5);
            s.bg_stroke = Stroke::NONE;
            s.bg_fill = self.casilla.into();
            s.weak_bg_fill = self.casilla.into();
            s.fg_stroke = Stroke::new(1.2_f32, self.texto);
        }
        w.noninteractive.bg_stroke = line;
        w.hovered.bg_stroke = Stroke::new(1.0_f32, self.texto_suave);
        w.active.bg_stroke = Stroke::new(1.0_f32, self.acento);
        ctx.set_theme(if self.oscuro { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.set_visuals(v);
    }
}

/// Carpeta de configuración: ~/.config/tutor_algorithm o %APPDATA%\tutor_algorithm.
pub fn config_dir() -> Option<PathBuf> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    base.map(|b| b.join("tutor_algorithm"))
}

/// Temas incluidos más los del usuario. También devuelve los que no se pudieron leer.
pub fn load_all() -> (Vec<Theme>, Vec<String>) {
    let (mut themes, mut problems) = (vec![Theme::night(), Theme::day()], vec![]);
    let Some(dir) = config_dir().map(|d| d.join("temas")) else { return (themes, problems) };
    let Ok(files) = std::fs::read_dir(dir) else { return (themes, problems) };
    let mut files: Vec<_> = files.flatten().map(|f| f.path()).collect();
    files.sort();
    for f in files.iter().filter(|f| f.extension().is_some_and(|e| e == "json")) {
        let read = std::fs::read_to_string(f).map_err(|e| e.to_string());
        match read.and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string())) {
            Ok(t) => themes.push(t),
            Err(e) => problems.push(format!("{}: {e}", f.display())),
        }
    }
    (themes, problems)
}

/// Escribe una copia editable del tema actual y devuelve su ruta.
pub fn create_user_theme(base: &Theme) -> std::io::Result<PathBuf> {
    let dir = config_dir().ok_or(std::io::ErrorKind::NotFound)?.join("temas");
    std::fs::create_dir_all(&dir)?;
    let n = (1..).find(|n| !dir.join(format!("mi-tema-{n}.json")).exists()).unwrap();
    let path = dir.join(format!("mi-tema-{n}.json"));
    let theme = Theme { nombre: format!("Mi tema {n}"), ..base.clone() };
    std::fs::write(&path, serde_json::to_string_pretty(&theme)?)?;
    Ok(path)
}
