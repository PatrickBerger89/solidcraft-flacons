//! Les tracés et les extrusions : cercles, rectangles aux coins arrondis, et l'aire d'un
//! rectangle arrondi coupé par un disque, pour la contenance.

use crate::formulaire::round4;
use crate::Failure;
use omicore::model::Run;
use omicore::outline::{polygon, Outline, Piece};
use omicore::sketch::{Plane, Sketch};
use serde_json::json;

#[derive(Clone, Copy, PartialEq)]
pub enum Op {
    New,
    Cut,
    Join,
    Intersect,
}

/// Extrude `outline`, tracé à la hauteur `z`, sur `distance` vers le haut : le corps de la pièce,
/// ou une découpe, un ajout ou une intersection avec ce corps.
pub fn extrude(run: &mut Run, part: &str, what: &str, z: f64, outline: &Outline, distance: f64, op: Op) -> Result<(), Failure> {
    let sketch = run.sketch(&Sketch::of(format!("{part} {what} 0"), Plane::Across(round4(z)), outline))?;
    let mut args = json!({"sketch": sketch, "distance": round4(distance), "name": format!("{part} {what}")});
    match op {
        Op::New => {
            args["operation"] = json!("new");
            args["body_name"] = json!(part);
        }
        Op::Cut | Op::Join | Op::Intersect => {
            args["operation"] = json!(match op {
                Op::Cut => "cut",
                Op::Join => "join",
                _ => "intersect",
            });
            args["targets"] = json!([run.body()]);
        }
    }
    run.feature("solid.extrude", args)?;
    Ok(())
}

pub fn circle(c: [f64; 2], r: f64) -> Piece {
    Piece::Circle { c: [round4(c[0]), round4(c[1])], r: round4(r) }
}

/// Un rectangle centré sur l'origine, de demi-côtés `hx` et `hy`, aux coins arrondis de rayon
/// `r` (0 pour des coins vifs), parcouru dans le sens inverse des aiguilles d'une montre.
pub fn rounded_rect(hx: f64, hy: f64, r: f64) -> Outline {
    let p = |x: f64, y: f64| [round4(x), round4(y)];
    if r <= 1e-9 {
        return vec![polygon(&[p(-hx, -hy), p(hx, -hy), p(hx, hy), p(-hx, hy)])];
    }
    if (r - hx).abs() < 1e-9 && (r - hy).abs() < 1e-9 {
        return vec![circle([0.0, 0.0], r)];
    }
    let (ax, ay) = (hx - r, hy - r);
    let mut out = Vec::new();
    let line = |a: [f64; 2], b: [f64; 2], out: &mut Outline| {
        if (a[0] - b[0]).abs() > 1e-9 || (a[1] - b[1]).abs() > 1e-9 {
            out.push(Piece::Line(vec![a, b]));
        }
    };
    line(p(-ax, -hy), p(ax, -hy), &mut out);
    out.push(Piece::Arc { c: p(ax, -ay), a: p(ax, -hy), b: p(hx, -ay) });
    line(p(hx, -ay), p(hx, ay), &mut out);
    out.push(Piece::Arc { c: p(ax, ay), a: p(hx, ay), b: p(ax, hy) });
    line(p(ax, hy), p(-ax, hy), &mut out);
    out.push(Piece::Arc { c: p(-ax, ay), a: p(-ax, hy), b: p(-hx, ay) });
    line(p(-hx, ay), p(-hx, -ay), &mut out);
    out.push(Piece::Arc { c: p(-ax, -ay), a: p(-hx, -ay), b: p(-ax, -hy) });
    out
}

/// L'aire du rectangle arrondi.
pub fn rect_area(hx: f64, hy: f64, r: f64) -> f64 {
    4.0 * hx * hy - (4.0 - std::f64::consts::PI) * r * r
}

/// La demi-hauteur du carré arrondi (demi-côté `h`, coins de rayon `r`) à l'abscisse `x` ≥ 0.
fn half_height(x: f64, h: f64, r: f64) -> f64 {
    let a = h - r;
    if x <= a {
        h
    } else {
        a + (r * r - (x - a).powi(2)).max(0.0).sqrt()
    }
}

/// L'aire sous le quart de cercle de rayon `rho`, de 0 à `x`.
fn under_circle(x: f64, rho: f64) -> f64 {
    let x = x.clamp(-rho, rho);
    0.5 * (x * (rho * rho - x * x).max(0.0).sqrt() + rho * rho * (x / rho).asin())
}

/// L'aire sous le bord du carré arrondi, de 0 à `x`.
fn under_square(x: f64, h: f64, r: f64) -> f64 {
    let a = h - r;
    if x <= a {
        h * x
    } else {
        h * a + a * (x - a) + under_circle(x - a, r)
    }
}

/// L'aire commune à un carré arrondi centré (demi-côté `h`, coins de rayon `r`) et au disque
/// centré de rayon `rho`, calculée exactement : dans un quart, le bord du disque passe sous celui
/// du carré entre deux points symétriques par rapport à la diagonale.
pub fn square_disc_area(h: f64, r: f64, rho: f64) -> f64 {
    if rho <= h {
        return std::f64::consts::PI * rho * rho;
    }
    let a = h - r;
    let corner = std::f64::consts::SQRT_2 * a + r;
    if rho >= corner {
        return rect_area(h, h, r);
    }
    // Le premier croisement, entre 0 et la diagonale, par dichotomie.
    let (mut lo, mut hi) = (0.0, a + r / std::f64::consts::SQRT_2);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if mid * mid + half_height(mid, h, r).powi(2) < rho * rho {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let x1 = 0.5 * (lo + hi);
    let x2 = half_height(x1, h, r);
    let quarter = under_square(x1, h, r) + (under_circle(x2, rho) - under_circle(x1, rho)) + (under_square(h, h, r) - under_square(x2, h, r));
    4.0 * quarter
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn aire_coupee() {
        // Le disque contient le carré : l'aire du carré arrondi.
        let e = square_disc_area(20.0, 5.0, 40.0) - rect_area(20.0, 20.0, 5.0);
        assert!(e.abs() < 1e-6, "{e}");
        // Le disque est dans le carré : l'aire du disque.
        let e = square_disc_area(20.0, 5.0, 10.0) - PI * 100.0;
        assert!(e.abs() < 1e-6, "{e}");
        // Coins vifs, disque de rayon 25 sur un carré de demi-côté 20 : l'aire du disque moins
        // quatre segments de hauteur 5.
        let segment = 625.0 * (0.8f64).acos() - 20.0 * 15.0;
        let e = square_disc_area(20.0, 0.0, 25.0) - (PI * 625.0 - 4.0 * segment);
        assert!(e.abs() < 1e-6, "{e}");
    }

    #[test]
    fn rectangle_arrondi() {
        assert_eq!(rounded_rect(50.0, 30.0, 5.0).len(), 8);
        assert_eq!(rounded_rect(50.0, 30.0, 0.0).len(), 1);
        assert_eq!(rounded_rect(50.0, 30.0, 30.0).len(), 6);
    }
}
