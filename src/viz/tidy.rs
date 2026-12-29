//! Acomoda árboles: cada padre queda centrado sobre sus hijos, sin que se encimen.

/// Devuelve (x del centro, nivel) de cada nodo y el ancho total.
/// `children[n]` puede tener huecos (`None`) para respetar izquierda y derecha.
pub fn layout(roots: &[usize], children: &[Vec<Option<usize>>], width: &[f32], gap: f32) -> (Vec<(f32, usize)>, f32) {
    let mut at = vec![(0.0, 0); children.len()];
    let mut x = 0.0;
    for r in roots {
        x = place(*r, 0, x, children, width, gap, &mut at) + gap;
    }
    (at, (x - gap).max(0.0))
}

fn place(n: usize, level: usize, left: f32, ch: &[Vec<Option<usize>>], w: &[f32], gap: f32, at: &mut [(f32, usize)]) -> f32 {
    let kids = &ch[n];
    if kids.iter().all(Option::is_none) {
        at[n] = (left + w[n] / 2.0, level);
        return left + w[n];
    }
    let mut x = left;
    let mut centers = vec![];
    for k in kids {
        match k {
            Some(k) => {
                x = place(*k, level + 1, x, ch, w, gap, at);
                centers.push(at[*k].0);
            }
            None => {
                centers.push(x + w[n] / 2.0);
                x += w[n];
            }
        }
        x += gap;
    }
    let right = x - gap;
    let center = (centers[0] + centers[centers.len() - 1]) / 2.0;
    let missing = (left + w[n] / 2.0 - center).max(0.0);
    if missing > 0.0 {
        shift(n, missing, ch, at);
    }
    at[n] = (center + missing, level);
    (right + missing).max(at[n].0 + w[n] / 2.0)
}

fn shift(n: usize, dx: f32, ch: &[Vec<Option<usize>>], at: &mut [(f32, usize)]) {
    for k in ch[n].iter().flatten() {
        at[*k].0 += dx;
        shift(*k, dx, ch, at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_se_enciman() {
        // 0 → (1 → (3, 4), 2 → (hueco, 5)), con 1 muy ancho
        let ch = vec![vec![Some(1), Some(2)], vec![Some(3), Some(4)], vec![None, Some(5)], vec![], vec![], vec![]];
        let w = [20.0, 200.0, 20.0, 20.0, 20.0, 20.0];
        let (at, total) = layout(&[0], &ch, &w, 10.0);
        for a in 0..6 {
            assert!(at[a].0 - w[a] / 2.0 >= -0.01 && at[a].0 + w[a] / 2.0 <= total + 0.01);
            for b in 0..a {
                if at[a].1 == at[b].1 {
                    assert!((at[a].0 - at[b].0).abs() >= (w[a] + w[b]) / 2.0, "{a} y {b}");
                }
            }
        }
        assert!(at[5].0 > at[2].0, "el hijo derecho va a la derecha");
    }
}
