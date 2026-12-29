//! Reconoce a qué función se parece el crecimiento de los pasos.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Growth {
    Constant,
    Log,
    Linear,
    LinearLog,
    Quadratic,
    Cubic,
    /// Con cada dato más, los pasos se multiplican por esta cantidad.
    Exponential(f64),
}

impl Growth {
    pub const COMMON: [Growth; 6] =
        [Growth::Constant, Growth::Log, Growth::Linear, Growth::LinearLog, Growth::Quadratic, Growth::Cubic];

    pub fn name(self) -> String {
        match self {
            Growth::Constant => "O(1)".into(),
            Growth::Log => "O(log n)".into(),
            Growth::Linear => "O(n)".into(),
            Growth::LinearLog => "O(n log n)".into(),
            Growth::Quadratic => "O(n²)".into(),
            Growth::Cubic => "O(n³)".into(),
            Growth::Exponential(b) if (b - 2.0).abs() < 0.12 => "O(2^n)".into(),
            Growth::Exponential(b) => format!("O({b:.1}^n)"),
        }
    }

    pub fn at(self, n: f64) -> f64 {
        let l = n.max(1.0).log2();
        match self {
            Growth::Constant => 1.0,
            Growth::Log => l,
            Growth::Linear => n,
            Growth::LinearLog => n * l,
            Growth::Quadratic => n * n,
            Growth::Cubic => n * n * n,
            Growth::Exponential(b) => b.powf(n),
        }
    }

    /// Qué significa, en palabras.
    pub fn meaning(self) -> String {
        match self {
            Growth::Constant => "Hace el mismo trabajo sin importar cuántos datos haya.".into(),
            Growth::Log => "Al duplicar los datos, solo agrega unos pocos pasos.".into(),
            Growth::Linear => "Al duplicar los datos, el trabajo se duplica.".into(),
            Growth::LinearLog => "Al duplicar los datos, el trabajo crece un poco más del doble.".into(),
            Growth::Quadratic => "Al duplicar los datos, el trabajo se multiplica por cuatro.".into(),
            Growth::Cubic => "Al duplicar los datos, el trabajo se multiplica por ocho.".into(),
            Growth::Exponential(b) => format!("Con cada dato más, el trabajo se multiplica por {b:.1}. Solo sirve para casos pequeños."),
        }
    }

    /// Términos del modelo: el que manda y los que pesan menos.
    fn terms(self) -> &'static [Growth] {
        match self {
            Growth::Constant => &[Growth::Constant],
            Growth::Log => &[Growth::Log, Growth::Constant],
            Growth::Linear => &[Growth::Linear, Growth::Constant],
            Growth::LinearLog => &[Growth::LinearLog, Growth::Linear, Growth::Constant],
            Growth::Quadratic => &[Growth::Quadratic, Growth::Linear, Growth::Constant],
            _ => &[Growth::Cubic, Growth::Quadratic, Growth::Linear],
        }
    }
}

/// La curva que pasa por los puntos: el término que manda y los que pesan menos.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub growth: Growth,
    parts: Vec<(Growth, f64)>,
}

impl Model {
    pub fn at(&self, n: f64) -> f64 {
        self.parts.iter().map(|(g, c)| c * g.at(n)).sum::<f64>().max(0.0)
    }
}

/// Mínimos cuadrados con error relativo: importa igual acertar en n = 10 que en n = 1000.
/// Devuelve la curva y su error típico.
fn solve(g: Growth, p: &[(f64, f64)]) -> Option<(Model, f64)> {
    let mut terms: Vec<Growth> = g.terms().to_vec();
    loop {
        let k = terms.len();
        if p.len() < k + 1 {
            return None;
        }
        let row = |n: f64, y: f64| terms.iter().map(|t| t.at(n) / y).collect::<Vec<_>>();
        let mut m = vec![vec![0.0; k + 1]; k];
        for (n, y) in p {
            let r = row(*n, *y);
            for i in 0..k {
                for j in 0..k {
                    m[i][j] += r[i] * r[j];
                }
                m[i][k] += r[i];
            }
        }
        for i in 0..k {
            let best = (i..k).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs()))?;
            m.swap(i, best);
            if m[i][i].abs() < 1e-12 {
                return None;
            }
            for j in 0..k {
                if i != j {
                    let f = m[j][i] / m[i][i];
                    for c in i..=k {
                        m[j][c] -= f * m[i][c];
                    }
                }
            }
        }
        let coef: Vec<f64> = (0..k).map(|i| m[i][k] / m[i][i]).collect();
        // Un término que manda con signo negativo no describe un crecimiento.
        if coef[0] <= 0.0 {
            return None;
        }
        // El penúltimo negativo se quita: solo estaría disimulando el error.
        if let Some(i) = (1..k).find(|i| coef[*i] < 0.0 && terms[*i] != Growth::Constant) {
            terms.remove(i);
            continue;
        }
        let miss: f64 = p
            .iter()
            .map(|(n, y)| {
                let v: f64 = terms.iter().zip(&coef).map(|(t, c)| c * t.at(*n)).sum();
                ((v - y) / y).powi(2)
            })
            .sum();
        // Lo que aporta el término que manda en el caso más grande.
        let (n, _) = p[p.len() - 1];
        let total: f64 = terms.iter().zip(&coef).map(|(t, c)| (c * t.at(n)).abs()).sum();
        if coef[0] * terms[0].at(n) < 0.2 * total {
            return None;
        }
        let parts = terms.into_iter().zip(coef).collect();
        return Some((Model { growth: g, parts }, (miss / (p.len() - k).max(1) as f64).sqrt()));
    }
}

/// La mejor explicación para estos puntos (n, pasos), ordenados por n.
pub fn fit(p: &[(f64, f64)]) -> Option<Model> {
    let p: Vec<(f64, f64)> = p.iter().copied().filter(|q| q.1 > 0.0).collect();
    if p.len() < 4 {
        return None;
    }
    let (lo, hi) = p.iter().fold((f64::MAX, 0.0f64), |(a, b), q| (a.min(q.1), b.max(q.1)));
    if hi <= lo * 1.03 {
        let c = p.iter().map(|q| q.1).sum::<f64>() / p.len() as f64;
        return Some(Model { growth: Growth::Constant, parts: vec![(Growth::Constant, c)] });
    }
    // Exponencial: el logaritmo de los pasos sube en línea recta.
    let tail = &p[p.len() / 3..];
    let steps: Vec<f64> = tail.windows(2).map(|w| (w[1].1 / w[0].1).ln() / (w[1].0 - w[0].0)).collect();
    let rate = steps.iter().sum::<f64>() / steps.len().max(1) as f64;
    let (first, last) = (p[0], p[p.len() - 1]);
    if last.0 <= 40.0 && steps.len() >= 3 {
        let spread = steps.iter().map(|s| (s - rate).powi(2)).sum::<f64>().sqrt() / steps.len() as f64;
        // Una potencia frena al avanzar; una exponencial mantiene el ritmo.
        let power = (last.1 / first.1).ln() / (last.0 / first.0).ln();
        if rate > 0.25 && spread < 0.25 * rate && (power > 3.6 || rate > 0.4) {
            let growth = Growth::Exponential(rate.exp());
            return Some(Model { growth, parts: vec![(growth, last.1 / growth.at(last.0))] });
        }
    }
    let tries: Vec<(Model, f64)> = Growth::COMMON.into_iter().filter_map(|g| solve(g, &p)).collect();
    let best = tries.iter().map(|t| t.1).fold(f64::MAX, f64::min);
    // Ninguna se parece: los pasos dependen de algo más que n.
    if best > 0.22 {
        return None;
    }
    // Entre explicaciones parecidas gana la más sencilla.
    tries.into_iter().find(|(_, e)| *e <= (best * 1.6).max(0.02)).map(|t| t.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pts(ns: &[f64], f: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
        ns.iter().map(|n| (*n, f(*n))).collect()
    }

    #[test]
    fn reconoce_las_curvas() {
        let ns = [10., 15., 20., 30., 40., 60., 80., 120., 160., 240., 320., 480., 640., 960., 1280.];
        // Un poco de ruido, como en datos al azar.
        let noise = |n: f64| 1.0 + 0.04 * (n * 12.9898).sin();
        for (f, want) in [
            ((|_| 7.0) as fn(f64) -> f64, Growth::Constant),
            (|n| 4.0 * n.log2().floor() + 5.0, Growth::Log),
            (|n| 6.0 * n + 9.0, Growth::Linear),
            (|n| 7.0 * n * n.log2() + 12.0 * n + 3.0, Growth::LinearLog),
            (|n| 0.75 * n * n + 6.0 * n, Growth::Quadratic),
            (|n| 0.25 * n * n + 30.0 * n + 5.0, Growth::Quadratic),
            (|n| 0.5 * n * n * n + n * n, Growth::Cubic),
        ] {
            let m = fit(&pts(&ns, f)).unwrap();
            assert_eq!(m.growth, want);
            assert!((m.at(200.0) / f(200.0) - 1.0).abs() < 0.12, "la curva pasa por los puntos");
            if want != Growth::Constant && want != Growth::Log {
                assert_eq!(fit(&pts(&ns, |n| f(n) * noise(n))).unwrap().growth, want, "con ruido");
            }
        }
        let few: Vec<f64> = (1..=16).map(f64::from).collect();
        assert_eq!(fit(&pts(&few, |n| 5.0 * 2f64.powf(n) - 3.0)).unwrap().growth.name(), "O(2^n)");
        assert_eq!(fit(&pts(&few, |n| 3.0 * 1.618f64.powf(n))).unwrap().growth.name(), "O(1.6^n)");
    }
}
