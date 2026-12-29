//! Curvas de crecimiento: pasos según la cantidad de datos.

use crate::lab::fit::{Growth, Model};
use crate::theme::{strong, Theme};
use crate::viz::text_width;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};

pub struct Line<'a> {
    pub name: String,
    pub color: Color32,
    pub points: &'a [(f64, f64)],
    pub model: Option<&'a Model>,
}

/// 1234567 → «1,2 M»; 45300 → «45 mil».
pub fn short(x: f64) -> String {
    let comma = |x: f64, unit: &str| {
        let s = if x < 10.0 { format!("{x:.1}").trim_end_matches(".0").replace('.', ",") } else { format!("{x:.0}") };
        format!("{s} {unit}")
    };
    if x >= 1e6 {
        comma(x / 1e6, "M")
    } else if x >= 1e4 {
        comma(x / 1e3, "mil")
    } else {
        whole(x)
    }
}

/// 45300 → «45.300».
pub fn whole(x: f64) -> String {
    let d = format!("{x:.0}");
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Marcas redondas (1, 2, 5, 10…) hasta `max`.
fn ticks(max: f64, about: f64) -> Vec<f64> {
    let raw = (max / about).max(1e-9);
    let p = 10f64.powf(raw.log10().floor());
    let step = ([1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * p).find(|s| *s >= raw).unwrap_or(raw)).max(1.0);
    (0..).map(|i| i as f64 * step).take_while(|x| *x <= max * 1.0001).collect()
}

/// Curvas conocidas para comparar a ojo.
fn references(g: Option<Growth>) -> Vec<Growth> {
    use Growth::*;
    let all = match g {
        Some(Constant | Log) => vec![Log, Linear],
        Some(Exponential(_)) => vec![Linear, Quadratic, Cubic],
        Some(Cubic) => vec![LinearLog, Quadratic, Cubic],
        _ => vec![Linear, LinearLog, Quadratic],
    };
    all.into_iter().filter(|r| Some(*r) != g).collect()
}

pub fn show(ui: &mut Ui, t: &Theme, lines: &[Line], compare: bool, size: Vec2) {
    let (r, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(r);
    let font = FontId::proportional(12.0);
    let soft = Color32::from(t.texto_suave);
    // Si una explota con pocos datos, se mira de cerca esa parte: con todo el rango
    // quedaría aplastada contra el eje.
    let ends: Vec<f64> = lines.iter().filter_map(|l| l.points.last()).map(|q| q.0).collect();
    let (near, far) = ends.iter().fold((f64::MAX, 1.0f64), |(a, b), x| (a.min(*x), b.max(*x)));
    let max_x = if near >= 10.0 && far > near * 6.0 { near * 1.25 } else { far };
    let visible = |l: &Line| -> Vec<(f64, f64)> { l.points.iter().copied().filter(|q| q.0 <= max_x).collect() };
    let shown: Vec<Vec<(f64, f64)>> = lines.iter().map(visible).collect();
    let points = || shown.iter().flatten();
    let max_y = points().map(|q| q.1).fold(1.0, f64::max) * 1.12;
    let label = |l: &Line| match l.model {
        Some(m) if lines.len() > 1 => format!("{}  {}", l.name, m.growth.name()),
        Some(m) => m.growth.name(),
        None => l.name.clone(),
    };
    let bold = FontId::new(13.0, strong());
    let refs = if compare && lines.len() == 1 && lines[0].model.is_some() { references(lines[0].model.map(|m| m.growth)) } else { vec![] };
    let extra = if lines.len() > 1 { 11.0 } else { 0.0 };
    let widest = extra + lines.iter().map(|l| text_width(ui, &label(l), &bold)).chain(refs.iter().map(|g| text_width(ui, &g.name(), &font))).fold(40.0, f32::max);
    let rows = ticks(max_y, (size.y as f64 - 46.0) / 48.0);
    let left = rows.iter().map(|y| text_width(ui, &short(*y), &font)).fold(30.0, f32::max) + 12.0;
    let area = Rect::from_min_max(r.min + vec2(left, 22.0), r.max - vec2(widest + 16.0, 24.0));
    let at = |x: f64, y: f64| pos2(area.min.x + (x / max_x) as f32 * area.width(), area.max.y - (y / max_y) as f32 * area.height());

    // Cuadrícula discreta y ejes.
    p.text(r.left_top(), Align2::LEFT_TOP, "Pasos", font.clone(), soft);
    p.text(pos2(area.max.x, r.max.y), Align2::RIGHT_BOTTOM, "n, cantidad de datos", font.clone(), soft);
    for y in rows {
        let q = at(0.0, y);
        p.line_segment([q, pos2(area.max.x, q.y)], (1.0, Color32::from(t.borde).gamma_multiply(if y == 0.0 { 1.0 } else { 0.5 })));
        p.text(q - vec2(8.0, 0.0), Align2::RIGHT_CENTER, short(y), font.clone(), soft);
    }
    let name_left = area.max.x - text_width(ui, "n, cantidad de datos", &font) - 10.0;
    for x in ticks(max_x, (area.width() / 90.0) as f64) {
        let q = at(x, 0.0);
        if q.x + 14.0 < name_left || x == 0.0 {
            p.text(q + vec2(0.0, 6.0), Align2::CENTER_TOP, whole(x), font.clone(), soft);
        }
    }

    // Cada curva termina en su nombre; si quedarían encimados, se separan.
    let mut names: Vec<(f32, f32, String, FontId, Color32, Option<Color32>)> = vec![];
    let inside = p.with_clip_rect(area.expand2(vec2(4.0, 0.0)));
    let sample = |f: &dyn Fn(f64) -> f64| -> Vec<Pos2> {
        let k = (area.width() / 4.0) as usize;
        (0..=k).map(|i| max_x * i as f64 / k as f64).map(|x| at(x, f(x))).collect()
    };
    let leaves = |pts: &[Pos2]| -> Pos2 {
        // Donde la curva se sale por arriba, o su final.
        pts.windows(2).find(|w| w[1].y < area.min.y).map_or(pts[pts.len() - 1], |w| pos2(w[0].x, area.min.y))
    };
    if let Some(m) = refs.first().and(lines[0].model) {
        let knee = max_x / 5.0;
        for g in &refs {
            let k = m.at(knee) / g.at(knee);
            let pts = sample(&|x| k * g.at(x));
            let end = leaves(&pts);
            inside.extend(Shape::dashed_line(&pts, Stroke::new(1.2_f32, soft.gamma_multiply(0.8)), 5.0, 5.0));
            if end.x < area.max.x - 4.0 {
                p.text(end + vec2(-7.0, 2.0), Align2::RIGHT_TOP, g.name(), font.clone(), soft);
            } else {
                names.push((end.y, end.x, g.name(), font.clone(), soft, None));
            }
        }
    }
    for (l, points) in lines.iter().zip(&shown) {
        let Some(mut last) = points.last().copied() else { continue };
        // Si sigue más allá de lo que se ve, la curva llega hasta el borde.
        if let Some(m) = l.model.filter(|_| points.len() < l.points.len()) {
            last = (max_x, m.at(max_x));
        }
        let pts = match l.model {
            Some(m) => sample(&|x| m.at(x)).into_iter().filter(|q| q.x <= at(last.0, 0.0).x + 1.0).collect(),
            None => points.iter().map(|q| at(q.0, q.1)).collect::<Vec<_>>(),
        };
        inside.add(Shape::line(pts, Stroke::new(2.0_f32, l.color)));
        for q in points {
            let c = at(q.0, q.1);
            p.circle_filled(c, 5.5, Color32::from(t.panel));
            p.circle_filled(c, 4.0, l.color);
        }
        let end = at(last.0, last.1);
        names.push((end.y, end.x, label(l), bold.clone(), t.texto.into(), Some(l.color)));
    }
    names.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut free = area.min.y - 6.0;
    let total = names.len();
    for (i, (y, x, text, font, ink, dot)) in names.into_iter().enumerate() {
        let floor = area.max.y - (total - 1 - i) as f32 * 17.0;
        let wanted = y;
        let y = y.clamp(free, floor.max(free));
        free = y + 17.0;
        let x = if dot.is_some() { x.max(area.min.x) } else { area.max.x };
        // Una curva que se detuvo antes lleva su nombre junto al último punto.
        let x = if x + widest + 16.0 > r.max.x { area.max.x } else { x };
        // Si se corrió de su punto, un color lo vuelve a unir con su curva.
        let moved = dot.filter(|_| (y - wanted).abs() > 3.0);
        let g = p.layout_no_wrap(text, font, ink);
        let place = pos2(x + if moved.is_some() { 20.0 } else { 9.0 }, y - g.size().y / 2.0);
        p.rect_filled(Rect::from_min_size(place, g.size()).expand2(vec2(3.0, 0.0)), 3.0, Color32::from(t.panel).gamma_multiply(0.85));
        if let Some(c) = moved {
            p.circle_filled(pos2(x + 13.0, y), 3.5, c);
        }
        p.galley(place, g, ink);
    }

    // Al pasar el cursor: los valores exactos del tamaño más cercano.
    let Some(m) = resp.hover_pos().filter(|m| area.expand(8.0).contains(*m)) else { return };
    let Some(x) = points().map(|q| q.0).min_by(|a, b| (at(*a, 0.0).x - m.x).abs().total_cmp(&(at(*b, 0.0).x - m.x).abs())) else { return };
    let top = at(x, 0.0);
    p.line_segment([pos2(top.x, area.min.y), top], (1.0, soft));
    resp.on_hover_ui_at_pointer(|ui| {
        ui.label(egui::RichText::new(format!("n = {}", whole(x))).family(strong()));
        for l in lines {
            if let Some(q) = l.points.iter().find(|q| q.0 == x) {
                let who = if lines.len() > 1 { format!("{}: ", l.name) } else { String::new() };
                ui.label(format!("{who}{} pasos", whole(q.1)));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeros_legibles() {
        assert_eq!([short(950.0), short(9500.0), short(45300.0), short(1_200_000.0)], ["950", "9.500", "45 mil", "1,2 M"]);
        assert_eq!(whole(1234567.0), "1.234.567");
        assert_eq!(ticks(100.0, 4.0), [0.0, 50.0, 100.0]);
        assert_eq!(ticks(2.0, 9.0), [0.0, 1.0, 2.0]);
    }
}
