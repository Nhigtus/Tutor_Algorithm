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
    fondo          = 0x0f1b24, 0xdde6ea;
    panel          = 0x162631, 0xf9fbfc;
    elevado        = 0x203441, 0xe8eff2;
    borde          = 0x294050, 0xcbd8de;
    texto          = 0xe7eef1, 0x12232e;
    texto_suave    = 0x8ea6b3, 0x557080;
    // Lo que está pasando ahora mismo.
    acento         = 0xffb757, 0xb96200;
    error          = 0xff8077, 0xbd2f28;
    // Bloques: tiñen el fondo y colorean las palabras.
    funcion        = 0xb9a3f8, 0x6345c0;
    decision       = 0xf5a86b, 0xa84f0c;
    ciclo          = 0x6cd3a5, 0x13744b;
    datos          = 0x7dbbf4, 0x1c62a5;
    entrada_salida = 0x66d3dc, 0x0c6d79;
    flujo          = 0xf596ae, 0xae3157;
    estructura     = 0xa9bbc6, 0x4b6170;
    codigo         = 0x8ea6b3, 0x557080;
    texto_bloque   = 0xe7eef1, 0x12232e;
    // Dibujos.
    casilla        = 0x203441, 0xe4ecef;
    cambia         = 0xffb757, 0xf0a63a;
    lee            = 0x5ec5f6, 0x1c7fb5;
    barra          = 0x42697f, 0x9cbccb;
    visitado       = 0x3aa67a, 0x63bd93;
    // Curvas: tres tonos que también se distinguen con daltonismo.
    curva_1        = 0xd6872a, 0xb96200;
    curva_2        = 0x2f9bd6, 0x1c7fb5;
    curva_3        = 0xcf5a96, 0xb03a75;
    // Código.
    cod_clave      = 0xc3a6f7, 0x7038b3;
    cod_texto      = 0xa3d190, 0x34731f;
    cod_numero     = 0xf4ae84, 0xa24a0f;
    cod_comentario = 0x748d9b, 0x6d8593;
    cod_funcion    = 0x86c5f4, 0x1c62a5;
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
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.texto);
        v.panel_fill = self.panel.into();
        v.window_fill = self.panel.into();
        v.window_stroke = line;
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(10);
        let shadow = egui::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(if self.oscuro { 110 } else { 40 }) };
        v.window_shadow = shadow;
        v.popup_shadow = shadow;
        v.striped = false;
        v.slider_trailing_fill = true;
        v.handle_shape = egui::style::HandleShape::Circle;
        v.extreme_bg_color = self.fondo.into();
        v.faint_bg_color = self.casilla.into();
        v.selection.bg_fill = Color32::from(self.lee).gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0_f32, self.lee);
        v.hyperlink_color = self.lee.into();
        let w = &mut v.widgets;
        for s in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            s.corner_radius = CornerRadius::same(7);
            s.expansion = 0.0;
            s.bg_stroke = Stroke::NONE;
            s.bg_fill = self.elevado.into();
            s.weak_bg_fill = self.elevado.into();
            s.fg_stroke = Stroke::new(1.2_f32, self.texto);
        }
        w.noninteractive.bg_stroke = line;
        w.hovered.weak_bg_fill = self.borde.into();
        w.hovered.bg_fill = self.borde.into();
        w.open.weak_bg_fill = self.borde.into();
        w.inactive.fg_stroke = Stroke::new(1.0_f32, self.texto_suave);
        w.active.bg_stroke = Stroke::new(1.0_f32, self.acento);
        ctx.set_theme(if self.oscuro { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            use egui::{FontFamily, FontId, TextStyle};
            s.text_styles = [
                (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
                (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
                (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
                (TextStyle::Heading, FontId::new(20.0, strong())),
                (TextStyle::Monospace, FontId::new(13.5, FontFamily::Monospace)),
            ]
            .into();
            s.spacing.item_spacing = egui::vec2(8.0, 6.0);
            s.spacing.button_padding = egui::vec2(9.0, 5.0);
            s.spacing.menu_margin = egui::Margin::same(8);
            s.spacing.interact_size.y = 26.0;
            s.spacing.scroll = egui::style::ScrollStyle {
                foreground_color: false,
                floating_width: 4.0,
                dormant_handle_opacity: 0.45,
                ..egui::style::ScrollStyle::floating()
            };
            s.interaction.selectable_labels = false;
        });
    }
}

/// Letra gruesa, para títulos.
pub fn strong() -> egui::FontFamily {
    egui::FontFamily::Name("fuerte".into())
}

/// Tipografías propias. Las que trae egui quedan de respaldo para símbolos raros.
pub fn fonts() -> egui::FontDefinitions {
    let mut f = egui::FontDefinitions::default();
    let mut add = |name: &str, data: &'static [u8]| {
        f.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_static(data)));
    };
    add("sans", include_bytes!("../recursos/InstrumentSans_500Medium.ttf"));
    add("sans-fuerte", include_bytes!("../recursos/InstrumentSans_600SemiBold.ttf"));
    add("mono", include_bytes!("../recursos/JetBrainsMono_500Medium.ttf"));
    egui_phosphor::add_to_fonts(&mut f, egui_phosphor::Variant::Regular);
    f.font_data.insert("iconos-llenos".into(), std::sync::Arc::new(egui_phosphor::Variant::Fill.font_data()));
    let mut rest = vec!["Hack".to_string()];
    rest.extend(f.families[&egui::FontFamily::Proportional].clone());
    let stack = |first: &[&str]| first.iter().map(|s| s.to_string()).chain(rest.iter().cloned()).collect::<Vec<_>>();
    f.families.insert(egui::FontFamily::Proportional, stack(&["sans", "phosphor", "mono"]));
    f.families.insert(strong(), stack(&["sans-fuerte", "phosphor", "mono"]));
    f.families.insert(egui::FontFamily::Monospace, stack(&["mono", "phosphor", "sans"]));
    f.families.insert(egui::FontFamily::Name("llenos".into()), stack(&["iconos-llenos"]));
    f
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
