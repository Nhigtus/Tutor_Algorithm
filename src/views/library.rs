//! La biblioteca: por dónde empezar.

use super::kit::{self, soft};
use crate::examples::{Example, ALL};
use crate::lang::Lang;
use crate::theme::{strong, Theme};
use crate::viz::mix;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, RichText, Sense, Ui};
use egui_phosphor::regular as i;
use std::path::PathBuf;

pub enum Pick {
    Example(&'static Example),
    New(Lang),
    Open,
    Recent(PathBuf),
}

fn glyph(e: &Example) -> &'static str {
    match (e.group, e.name) {
        (_, "Inserción") => i::SORT_ASCENDING,
        ("Ordenar y buscar", _) => i::MAGNIFYING_GLASS,
        ("Grafos", _) => i::GRAPH,
        ("Programación dinámica", _) => i::GRID_NINE,
        ("Backtracking", _) => i::CROWN_SIMPLE,
        ("Voraces", _) => i::CALENDAR_CHECK,
        (_, "Torres de Hanoi") => i::STACK,
        ("Divide y vencerás", _) => i::CHART_BAR,
        (_, "Invertir lista enlazada") => i::LINK_SIMPLE,
        (_, "Tabla hash") => i::HASH,
        _ => i::TREE_STRUCTURE,
    }
}

fn row(ui: &mut Ui, t: &Theme, icon: &str, name: &str, note: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), 0.12);
    ui.painter().rect_filled(r, 9.0, mix(Color32::TRANSPARENT, t.elevado, h));
    let y = r.center().y;
    ui.painter().text(pos2(r.min.x + 20.0, y), Align2::CENTER_CENTER, icon, FontId::proportional(18.0), mix(t.texto_suave, t.acento, h));
    let note = ui.painter().layout_no_wrap(note.into(), FontId::monospace(12.5), t.texto_suave.into());
    let left = r.max.x - 12.0 - note.size().x;
    ui.painter().galley(pos2(left, y - note.size().y / 2.0), note, t.texto_suave.into());
    let clip = egui::Rect::from_min_max(r.min, pos2(left - 6.0, r.max.y));
    ui.painter_at(clip).text(pos2(r.min.x + 38.0, y), Align2::LEFT_CENTER, name, FontId::proportional(14.5), t.texto.into());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

pub fn show(ui: &mut Ui, t: &Theme, lang: &mut Lang, search: &mut String, recent: &[PathBuf]) -> Option<Pick> {
    let mut pick = None;
    let wide = ui.available_width() > 760.0;
    let side = |ui: &mut Ui, pick: &mut Option<Pick>| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(RichText::new("Empieza en blanco").family(strong()).size(15.0));
        for l in Lang::ALL {
            if row(ui, t, i::FILE_PLUS, &format!("Archivo nuevo en {}", l.name()), "") {
                *pick = Some(Pick::New(l));
            }
        }
        if row(ui, t, i::FOLDER_OPEN, "Abrir un archivo", "") {
            *pick = Some(Pick::Open);
        }
        let recent: Vec<_> = recent.iter().filter(|p| p.exists()).take(6).collect();
        if !recent.is_empty() {
            ui.add_space(18.0);
            ui.label(RichText::new("Recientes").family(strong()).size(15.0));
            for p in recent {
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if row(ui, t, i::CLOCK_COUNTER_CLOCKWISE, &name, "") {
                    *pick = Some(Pick::Recent(p.clone()));
                }
            }
        }
    };
    if wide {
        egui::SidePanel::left("inicio").exact_width(270.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().inner_margin(egui::Margin { left: 6, right: 24, top: 14, bottom: 0 })).show_inside(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.set_width(ui.available_width());
                side(ui, &mut pick);
            });
        });
    }
    // El relieve ocupa el pie de la página, detrás de la lista.
    let r = ui.max_rect();
    let h = (r.height() * 0.26).min(190.0);
    let foot = egui::Rect::from_min_max(pos2(r.min.x, r.max.y - h), r.max);
    super::player::ghost(&mut ui.new_child(egui::UiBuilder::new().max_rect(foot)), t, foot.size());
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Algoritmos").family(strong()).size(26.0));
            ui.add_space(12.0);
            let at = Lang::ALL.iter().position(|l| l == lang).unwrap_or(0);
            if let Some(n) = kit::segmented(ui, t, "lenguaje-biblioteca", at, &Lang::ALL.map(Lang::name)) {
                *lang = Lang::ALL[n];
            }
            let field = egui::TextEdit::singleline(search).hint_text(soft(t, format!("{}  Buscar", i::MAGNIFYING_GLASS))).desired_width(170.0).margin(egui::Margin::symmetric(10, 6));
            ui.add(field);
        });
        ui.label(soft(t, "Elige uno para verlo funcionar paso a paso. Puedes cambiar lo que quieras."));
        ui.add_space(14.0);
        let q = search.to_lowercase();
        let found: Vec<&Example> = ALL
            .iter()
            .filter(|e| e.lang == *lang)
            .filter(|e| q.is_empty() || e.name.to_lowercase().contains(&q) || e.group.to_lowercase().contains(&q))
            .collect();
        if found.is_empty() {
            ui.label(soft(t, format!("No hay ningún algoritmo con «{search}» en {}.", lang.name())));
        }
        let mut groups: Vec<Vec<&Example>> = vec![];
        for e in found {
            match groups.last_mut().filter(|g| g[0].group == e.group) {
                Some(g) => g.push(e),
                None => groups.push(vec![e]),
            }
        }
        // Los grupos se reparten en columnas parejas.
        let n = ((ui.available_width() / 300.0) as usize).clamp(1, 3);
        let mut cols: Vec<Vec<Vec<&Example>>> = vec![vec![]; n];
        for g in groups {
            let c = (0..n).min_by_key(|c| cols[*c].iter().map(|g| g.len() + 2).sum::<usize>()).unwrap();
            cols[c].push(g);
        }
        ui.spacing_mut().item_spacing.x = 20.0;
        ui.columns(n, |ui| {
            for (c, groups) in cols.iter().enumerate() {
                let ui = &mut ui[c];
                ui.spacing_mut().item_spacing.y = 2.0;
                for g in groups {
                    ui.label(RichText::new(g[0].group).family(strong()).size(15.0));
                    ui.add_space(4.0);
                    for e in g {
                        let e: &'static Example = ALL.iter().find(|x| std::ptr::eq(*x, *e)).unwrap();
                        if row(ui, t, glyph(e), e.name, e.cost) {
                            pick = Some(Pick::Example(e));
                        }
                    }
                    ui.add_space(18.0);
                }
            }
        });
        if !wide {
            side(ui, &mut pick);
        }
        ui.add_space(20.0);
    });
    pick
}
