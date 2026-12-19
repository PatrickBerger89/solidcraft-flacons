//! L'entrée « Flacon / Bottle » : un flacon rond ou carré, son col fileté et son bouchon vissé,
//! posés côte à côte pour l'impression : le flacon debout, le bouchon retourné à sa droite.
//!
//! Le flacon est un profil tourné autour de son axe (le corps, un épaulement à 45° et le col),
//! coupé par un prisme aux coins arrondis pour un flacon carré ; le creux est le même volume
//! rentré de la paroi, ouvert en haut du col. Le filet est une hélice d'un profil trapézoïdal aux flancs à 45°, sur le col et
//! dans la jupe du bouchon. Les deux filets ont le même pas et la même largeur au pied : vissé à
//! fond, le bouchon garde le jeu tout autour du filet du col, en hauteur comme en rayon.

use crate::formulaire::{round, round4, Spec};
use crate::forme::{circle, extrude, rounded_rect, square_disc_area, Op};
use crate::langue::Lang;
use crate::{Failure, Host};
use omicore::model::{Place, Run};
use omicore::outline::{polygon, Outline};
use omicore::schema::{choice, flag, num, opt, Field, Opt, Params, When};
use omicore::sketch::{Plane, Sketch};
use serde_json::{json, Value};
use std::f64::consts::{PI, SQRT_2};

/// La profondeur du filet, en part du pas.
pub const THREAD_DEPTH: f64 = 0.35;
/// Ce que le pied du filet entre dans la paroi qui le porte, en mm, pour s'y souder.
pub const EMBED: f64 = 0.2;
/// La hauteur laissée sans filet sous le bord du col, en mm.
pub const TOP_MARGIN: f64 = 1.0;
/// La lèvre d'étanchéité : son serrage dans le col (au rayon), son épaisseur, sa longueur et le
/// chanfrein de son bout, en mm.
pub const SEAL_SQUEEZE: f64 = 0.15;
pub const SEAL_THICK: f64 = 1.2;
pub const SEAL_LENGTH: f64 = 3.0;
pub const SEAL_CHAMFER: f64 = 0.6;
/// Les stries du bouchon : le rayon de chacune et leur écart, en mm.
pub const GRIP_R: f64 = 0.6;
pub const GRIP_STEP: f64 = 2.5;
/// L'écart entre le flacon et le bouchon sur le plateau, en mm.
pub const PRINT_GAP: f64 = 10.0;
/// Le plus petit passage dans le col, en mm de diamètre.
pub const MIN_BORE: f64 = 5.0;

const SHAPES_FR: [Opt; 2] = [
    opt("round", "Rond").image("pictures/forme-ronde.png").tip("Un flacon cylindrique."),
    opt("square", "Carré").image("pictures/forme-carree.png").tip("Un flacon à section carrée, aux coins arrondis."),
];

const SHAPES_EN: [Opt; 2] = [
    opt("round", "Round").image("pictures/forme-ronde.png").tip("A cylindrical bottle."),
    opt("square", "Square").image("pictures/forme-carree.png").tip("A square bottle with rounded corners."),
];

pub fn fields(l: Lang) -> Vec<Field> {
    let k = |key: &'static str| l.k(key);
    let t = |fr: &'static str, en: &'static str| l.t(fr, en);
    vec![
        choice(k("shape"), t("Forme", "Shape"), "round", if l == Lang::Fr { &SHAPES_FR } else { &SHAPES_EN }).section(t("Flacon", "Bottle")),
        num(k("width"), t("Diamètre ou côté (mm)", "Diameter or side (mm)"), 50.0, 15.0, 400.0)
            .help(t("Le diamètre d'un flacon rond, le côté d'un flacon carré, en mm.", "A round bottle's diameter, a square bottle's side, in mm.")),
        num(k("corner"), t("Rayon des coins (mm)", "Corner radius (mm)"), 8.0, 0.0, 200.0).when(When::Is(k("shape"), "square")),
        num(k("height"), t("Hauteur (mm)", "Height (mm)"), 100.0, 20.0, 600.0)
            .help(t("Du dessous du flacon au bord du col, sans le bouchon, en mm.", "From the bottle's underside to the rim of the neck, without the cap, in mm.")),
        num(k("wall"), t("Paroi (mm)", "Wall (mm)"), 1.6, 0.8, 10.0),
        num(k("floor"), t("Fond (mm)", "Floor (mm)"), 2.0, 0.8, 20.0),
        num(k("neck_d"), t("Diamètre du col (mm)", "Neck diameter (mm)"), 28.0, 8.0, 200.0)
            .help(t("Le diamètre extérieur du col, sans le filet, en mm.", "The neck's outside diameter, without the thread, in mm."))
            .section(t("Col et filetage", "Neck and thread")),
        num(k("neck_h"), t("Hauteur du col (mm)", "Neck height (mm)"), 14.0, 5.0, 200.0),
        num(k("pitch"), t("Pas du filetage (mm)", "Thread pitch (mm)"), 3.0, 1.5, 8.0)
            .help(t("La hauteur dont le bouchon descend à chaque tour, en mm.", "How far the cap goes down at each turn, in mm.")),
        num(k("turns"), t("Tours de filet", "Thread turns"), 1.5, 0.75, 6.0),
        num(k("clearance"), t("Jeu (mm)", "Clearance (mm)"), 0.4, 0.1, 1.5)
            .help(t("L'écart entre le filet du col et celui du bouchon, en mm.", "The gap between the neck's thread and the cap's, in mm.")),
        num(k("cap_h"), t("Hauteur du bouchon (mm)", "Cap height (mm)"), 14.0, 5.0, 200.0).section(t("Bouchon", "Cap")),
        num(k("cap_t"), t("Épaisseur du bouchon (mm)", "Cap thickness (mm)"), 2.0, 1.2, 10.0)
            .help(t("L'épaisseur du dessus et du tour du bouchon, en mm.", "The thickness of the cap's top and side, in mm.")),
        flag(k("seal"), t("Lèvre d'étanchéité", "Sealing lip"), true).help(t(
            "Un anneau sous le dessus du bouchon, qui entre serré dans le col quand le bouchon est vissé.",
            "A ring under the cap's top, which goes tightly into the neck when the cap is screwed on.",
        )),
        flag(k("grip"), t("Stries", "Grip ridges"), true).help(t("Des cannelures sur le tour du bouchon, pour le tenir.", "Grooves round the cap, to grip it.")),
    ]
}

pub const SPEC: Spec<Plan> = Spec {
    name: "flacon",
    title: "Flacon / Bottle",
    ribbon: "Flacon / Bottle",
    icon: "icons/flacon.svg",
    fields,
    plan,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub lang: Lang,
    pub square: bool,
    /// Le demi-côté (ou le rayon) du corps et le rayon de ses coins (le rayon du corps pour un
    /// flacon rond).
    pub half: f64,
    pub corner: f64,
    pub height: f64,
    pub wall: f64,
    pub floor: f64,
    /// Le rayon et la hauteur du col.
    pub rn: f64,
    pub neck_h: f64,
    pub pitch: f64,
    pub turns: f64,
    pub clearance: f64,
    pub cap_h: f64,
    pub cap_t: f64,
    pub seal: bool,
    pub grip: bool,
}

impl Plan {
    /// Le rayon du profil tourné : celui du corps rond, ou celui qui passe par les coins du carré.
    pub fn r0(&self) -> f64 {
        if self.square {
            SQRT_2 * (self.half - self.corner) + self.corner
        } else {
            self.half
        }
    }
    /// La hauteur du pied du col.
    pub fn zn(&self) -> f64 {
        self.height - self.neck_h
    }
    /// La hauteur où l'épaulement commence, au plus large du profil tourné.
    pub fn zs(&self) -> f64 {
        self.zn() - (self.r0() - self.rn)
    }
    pub fn depth(&self) -> f64 {
        THREAD_DEPTH * self.pitch
    }
    /// La largeur du filet à son pied et à son sommet.
    pub fn w_root(&self) -> f64 {
        self.pitch / 2.0 + self.depth()
    }
    pub fn w_tip(&self) -> f64 {
        self.pitch / 2.0 - self.depth()
    }
    /// La hauteur du milieu du filet du col à son départ, avant ses tours.
    pub fn neck_start(&self) -> f64 {
        self.height - TOP_MARGIN - self.w_root() / 2.0 - self.turns * self.pitch
    }
    /// Le rayon intérieur de la jupe du bouchon, et son rayon extérieur.
    pub fn rc(&self) -> f64 {
        self.rn + self.depth() + self.clearance
    }
    pub fn ro(&self) -> f64 {
        self.rc() + self.cap_t
    }
    /// La profondeur de la jupe du bouchon, sous son dessus.
    pub fn skirt(&self) -> f64 {
        self.cap_h - self.cap_t
    }
    /// De combien le bouchon vissé est levé : la hauteur de sa jupe au-dessus du dessous du flacon.
    pub fn lift(&self) -> f64 {
        self.height - self.skirt()
    }
    /// La hauteur du milieu du filet du bouchon à son départ, dans le bouchon (le bas de la jupe à
    /// z = 0) : un demi-pas sous celui du col, vissé à fond.
    pub fn cap_start(&self) -> f64 {
        self.neck_start() - self.pitch / 2.0 - self.lift()
    }
    /// La plus petite jupe qui porte tout le filet du bouchon.
    pub fn least_skirt(&self) -> f64 {
        TOP_MARGIN + self.w_root() + self.turns * self.pitch + self.pitch / 2.0 + 0.3
    }
    /// Le rayon du passage dans le col.
    pub fn bore(&self) -> f64 {
        self.rn - self.wall
    }
    /// Le nombre de stries.
    pub fn grips(&self) -> usize {
        (2.0 * PI * self.ro() / GRIP_STEP).floor() as usize
    }

    /// Le contour du corps, à une distance `inset` vers l'intérieur.
    fn body_outline(&self, inset: f64) -> Outline {
        if self.square {
            rounded_rect(self.half - inset, self.half - inset, (self.corner - inset).max(0.0))
        } else {
            vec![circle([0.0, 0.0], self.half - inset)]
        }
    }

    /// L'aire du creux à la hauteur `z` (au-dessus du fond).
    fn cavity_area(&self, z: f64) -> f64 {
        let w = self.wall;
        let rho = (self.rn + self.zn() - z - w * SQRT_2).clamp(self.rn - w, self.r0() - w);
        if self.square {
            square_disc_area(self.half - w, (self.corner - w).max(0.0), rho)
        } else {
            PI * rho.min(self.half - w).powi(2)
        }
    }

    /// La contenance jusqu'au bord du col, en mm³.
    pub fn capacity(&self) -> f64 {
        let w = self.wall;
        // Les hauteurs où le creux passe du corps à l'épaulement, puis de l'épaulement au col.
        let za = (self.zn() + self.rn - self.r0() + w - w * SQRT_2).max(self.floor);
        let zb = self.zn() + w - w * SQRT_2;
        let mut v = self.cavity_area(self.floor) * (za - self.floor);
        let n = 200;
        let step = (zb - za) / n as f64;
        let mut sum = self.cavity_area(za) + self.cavity_area(zb);
        for i in 1..n {
            sum += self.cavity_area(za + i as f64 * step) * if i % 2 == 1 { 4.0 } else { 2.0 };
        }
        v += sum * step / 3.0;
        v + PI * (self.rn - w).powi(2) * (self.height - zb)
    }
}

pub fn plan(p: &Params, l: Lang) -> Result<Plan, Failure> {
    let square = p.choice("shape") == "square";
    let half = p.num("width") / 2.0;
    let plan = Plan {
        lang: l,
        square,
        half,
        corner: if square { p.num("corner") } else { half },
        height: p.num("height"),
        wall: p.num("wall"),
        floor: p.num("floor"),
        rn: p.num("neck_d") / 2.0,
        neck_h: p.num("neck_h"),
        pitch: p.num("pitch"),
        turns: p.num("turns"),
        clearance: p.num("clearance"),
        cap_h: p.num("cap_h"),
        cap_t: p.num("cap_t"),
        seal: p.flag("seal"),
        grip: p.flag("grip"),
    };
    let n = |x: f64| l.n(x);
    // Les bornes affichées sont arrondies au dixième du côté permis (`up`, `down`) : la valeur lue
    // est acceptée.
    let tours = if plan.turns >= 2.0 { "tours" } else { "tour" };
    let no = |key: &'static str, fr: String, en: String| Err(Failure::Input(key, if l == Lang::Fr { fr } else { en }));
    if square && plan.corner > half - 1.0 {
        let most = half - 1.0;
        return no("corner", format!("{} mm au plus, la moitié du côté moins 1 mm", n(down(most))), format!("{} mm at most, half the side less 1 mm", n(down(most))));
    }
    if plan.floor < plan.wall {
        return no("floor", format!("au moins la paroi, {} mm", n(plan.wall)), format!("at least the wall, {} mm", n(plan.wall)));
    }
    let least = MIN_BORE + 2.0 * plan.wall;
    if 2.0 * plan.rn < least {
        return no(
            "neck_d",
            format!("au moins {} mm pour un passage de {} mm", n(up(least)), n(MIN_BORE)),
            format!("at least {} mm for a {} mm opening", n(up(least)), n(MIN_BORE)),
        );
    }
    let most = widest_neck(half, plan.wall);
    if 2.0 * plan.rn > most + 1e-9 {
        return no("neck_d", format!("{} mm au plus pour ce flacon", n(down(most))), format!("{} mm at most for this bottle", n(down(most))));
    }
    let least = plan.least_skirt() + 0.5;
    if plan.neck_h < least {
        return no(
            "neck_h",
            format!("au moins {} mm pour {} {tours} de filet au pas de {} mm", n(up(least)), n(plan.turns), n(plan.pitch)),
            format!("at least {} mm for {} thread turns at a {} mm pitch", n(up(least)), n(plan.turns), n(plan.pitch)),
        );
    }
    let least = plan.neck_h + plan.r0() - plan.rn + plan.floor + 3.0;
    if plan.height < least {
        return no(
            "height",
            format!("au moins {} mm avec l'épaulement et le col", n(up(least))),
            format!("at least {} mm with the shoulder and the neck", n(up(least))),
        );
    }
    let (least, most) = (plan.least_skirt() + plan.cap_t, plan.neck_h - 0.5 + plan.cap_t);
    if plan.cap_h < least {
        return no(
            "cap_h",
            format!("au moins {} mm pour couvrir le filet", n(up(least))),
            format!("at least {} mm to cover the thread", n(up(least))),
        );
    }
    if plan.cap_h > most {
        return no(
            "cap_h",
            format!("{} mm au plus pour un col de {} mm", n(down(most)), n(plan.neck_h)),
            format!("{} mm at most for a {} mm neck", n(down(most)), n(plan.neck_h)),
        );
    }
    Ok(plan)
}

/// Une borne basse ou haute arrondie au dixième vers le côté permis.
pub fn up(x: f64) -> f64 {
    (x * 10.0 - 1e-6).ceil() / 10.0
}
pub fn down(x: f64) -> f64 {
    (x * 10.0 + 1e-6).floor() / 10.0
}

/// La hauteur de bouchon permise pour un col : de quoi couvrir le filet, sans descendre plus bas
/// que le col.
pub fn cap_range(neck_h: f64, pitch: f64, turns: f64, cap_t: f64) -> (f64, f64) {
    let w_root = pitch / 2.0 + THREAD_DEPTH * pitch;
    let skirt = TOP_MARGIN + w_root + turns * pitch + pitch / 2.0 + 0.3;
    (skirt + cap_t, neck_h - 0.5 + cap_t)
}

/// Le plus grand col d'un flacon de demi-largeur `half` et de paroi `wall`, en diamètre.
pub fn widest_neck(half: f64, wall: f64) -> f64 {
    2.0 * (half - wall - 1.0)
}

/// Dans la fenêtre : un col qui ne rentre plus dans le flacon prend le plus grand diamètre
/// possible, arrondi au demi-millimètre en dessous ; un bouchon trop haut ou trop bas pour le col
/// prend la hauteur permise la plus proche, au dixième.
pub fn adjust(shown: &mut serde_json::Map<String, Value>) -> Vec<&'static str> {
    let num = |shown: &serde_json::Map<String, Value>, key: &str, default: f64| shown.get(key).and_then(Value::as_f64).unwrap_or(default);
    let (width, wall, neck) = (num(shown, "width", 50.0), num(shown, "wall", 1.6), num(shown, "neck_d", 28.0));
    let mut changed = Vec::new();
    let most = (widest_neck(width / 2.0, wall) * 2.0).floor() / 2.0;
    if neck > widest_neck(width / 2.0, wall) + 1e-9 && most >= MIN_BORE + 2.0 * wall {
        shown.insert("neck_d".into(), json!(most));
        changed.push("neck_d");
    }
    let (cap_h, neck_h) = (num(shown, "cap_h", 14.0), num(shown, "neck_h", 14.0));
    let (least, most) = cap_range(neck_h, num(shown, "pitch", 3.0), num(shown, "turns", 1.5), num(shown, "cap_t", 2.0));
    if least <= most + 1e-9 && (cap_h < least - 1e-9 || cap_h > most + 1e-9) {
        let (lo, hi) = (up(least), down(most));
        let fit = if lo <= hi { if cap_h < least { lo } else { hi } } else { round(most) };
        shown.insert("cap_h".into(), json!(fit));
        changed.push("cap_h");
    }
    changed
}

/// La contenance, en ml, comme la fenêtre l'affiche.
pub fn capacity_text(plan: &Plan, l: Lang) -> String {
    let ml = (plan.capacity() / 1000.0).round();
    match l {
        Lang::Fr => format!("Contenance : {} ml", ml),
        Lang::En => format!("Capacity: {} ml", ml),
    }
}

/// Sous la hauteur, dans la fenêtre : la contenance.
pub fn note(plan: &Plan, l: Lang) -> Vec<(&'static str, Value)> {
    vec![("height", json!({"hint": capacity_text(plan, l)}))]
}

pub fn names(plan: &Plan) -> (String, String) {
    let n = |x: f64| Lang::En.n(x);
    let size = format!("{} x {}", n(2.0 * plan.half), n(plan.height));
    match plan.lang {
        Lang::Fr => (format!("Flacon {size}"), format!("Bouchon {size}")),
        Lang::En => (format!("Bottle {size}"), format!("Cap {size}")),
    }
}

/// Un profil dans le plan de l'axe (x : la distance à l'axe, y : la hauteur), tourné autour de
/// l'axe Z.
fn revolve(run: &mut Run, part: &str, what: &str, pts: &[[f64; 2]], operation: &str) -> Result<(), Failure> {
    let pts: Vec<[f64; 2]> = pts.iter().map(|p| [round4(p[0]), round4(p[1])]).collect();
    let sketch = run.sketch(&Sketch::of(format!("{part} {what} 0"), Plane::Axial, &[polygon(&pts)]))?;
    let origin = run.world([0.0, 0.0, 0.0]);
    let mut args = json!({"sketch": sketch, "axis": {"origin": origin, "dir": [0.0, 0.0, 1.0]}, "operation": operation, "name": format!("{part} {what}")});
    if operation == "new" {
        args["body_name"] = json!(part);
    } else {
        args["targets"] = json!([run.body()]);
    }
    run.feature("solid.revolve", args)?;
    Ok(())
}

/// Un filet : le profil `pts` (dans le plan de l'axe) mené en hélice sur `turns` tours au pas
/// `pitch`, soudé au corps de la pièce.
fn thread(run: &mut Run, part: &str, what: &str, pts: &[[f64; 2]], pitch: f64, turns: f64) -> Result<(), Failure> {
    let pts: Vec<[f64; 2]> = pts.iter().map(|p| [round4(p[0]), round4(p[1])]).collect();
    let sketch = run.sketch(&Sketch::of(format!("{part} {what} 0"), Plane::Axial, &[polygon(&pts)]))?;
    let origin = run.world([0.0, 0.0, 0.0]);
    let body = run.body();
    run.feature(
        "solid.coil",
        json!({"sketch": sketch, "base": origin, "axis": [0.0, 0.0, 1.0], "pitch": round4(pitch), "revolutions": round4(turns),
               "operation": "join", "targets": [body], "name": format!("{part} {what}")}),
    )?;
    Ok(())
}

pub fn build(host: &mut dyn Host, values: &Value) -> Result<Value, Failure> {
    let plan = SPEC.check(values)?;
    let l = plan.lang;
    let (bottle, cap) = names(&plan);
    let mut run = Run::start_in_design(host, &[bottle.clone(), cap.clone()], "XY")?;

    // Le flacon : le profil tourné, coupé en carré, évidé, son fond et le filet du col.
    let (_, part) = run.part(&bottle)?;
    let (h, w, r0, rn, zn, zs) = (plan.height, plan.wall, plan.r0(), plan.rn, plan.zn(), plan.zs());
    revolve(&mut run, &part, l.t("corps", "body"), &[[0.0, 0.0], [r0, 0.0], [r0, zs], [rn, zn], [rn, h], [0.0, h]], "new")?;
    if plan.square {
        extrude(&mut run, &part, l.t("carré", "square"), 0.0, &plan.body_outline(0.0), h, Op::Intersect)?;
    }
    // Le creux : le même profil tourné, rentré de la paroi (de la paroi fois √2 au rayon le long
    // de l'épaulement à 45°), du fond jusqu'au-dessus du bord ; coupé en carré pour un flacon
    // carré, puis retiré du flacon.
    let (fl, s2) = (plan.floor, w * SQRT_2);
    let inner = [[0.0, fl], [r0 - w, fl], [r0 - w, zn + rn - r0 + w - s2], [rn - w, zn + w - s2], [rn - w, h + 1.0], [0.0, h + 1.0]];
    if plan.square {
        let hollow = l.t("creux", "hollow");
        let pts: Vec<[f64; 2]> = inner.iter().map(|p| [round4(p[0]), round4(p[1])]).collect();
        let sketch = run.sketch(&Sketch::of(format!("{part} {hollow} 0"), Plane::Axial, &[polygon(&pts)]))?;
        let origin = run.world([0.0, 0.0, 0.0]);
        let tool = run.beside(
            "solid.revolve",
            json!({"sketch": sketch, "axis": {"origin": origin, "dir": [0.0, 0.0, 1.0]}, "operation": "new", "body_name": format!("{part} {hollow}"), "name": format!("{part} {hollow}")}),
        )?;
        let cut = l.t("creux carré", "square hollow");
        let sketch = run.sketch(&Sketch::of(format!("{part} {cut} 0"), Plane::Across(round4(fl)), &plan.body_outline(w)))?;
        run.feature("solid.extrude", json!({"sketch": sketch, "distance": round4(h + 1.0 - fl), "operation": "intersect", "targets": [tool], "name": format!("{part} {cut}")}))?;
        let body = run.body();
        run.feature("solid.combine", json!({"target": body, "tools": [tool], "operation": "cut", "name": format!("{part} {}", l.t("évidement", "hollowing"))}))?;
    } else {
        revolve(&mut run, &part, l.t("creux", "hollow"), &inner, "cut")?;
    }
    let (d, wr, wt, z0) = (plan.depth(), plan.w_root(), plan.w_tip(), plan.neck_start());
    let profile = [[rn - EMBED, z0 - wr / 2.0], [rn, z0 - wr / 2.0], [rn + d, z0 - wt / 2.0], [rn + d, z0 + wt / 2.0], [rn, z0 + wr / 2.0], [rn - EMBED, z0 + wr / 2.0]];
    thread(&mut run, &part, l.t("filet", "thread"), &profile, plan.pitch, plan.turns)?;

    // Le bouchon, debout (le bas de sa jupe à z = 0), puis retourné à côté du flacon.
    let (ci, part) = run.part(&cap)?;
    let (rc, ro, sk, ch) = (plan.rc(), plan.ro(), plan.skirt(), plan.cap_h);
    revolve(&mut run, &part, l.t("coiffe", "shell"), &[[0.0, sk], [rc, sk], [rc, 0.0], [ro, 0.0], [ro, ch], [0.0, ch]], "new")?;
    if plan.seal {
        let (o, i) = (plan.bore() + SEAL_SQUEEZE, plan.bore() + SEAL_SQUEEZE - SEAL_THICK);
        let b = sk - SEAL_LENGTH;
        revolve(&mut run, &part, l.t("lèvre", "lip"), &[[i, b], [o - SEAL_CHAMFER, b], [o, b + SEAL_CHAMFER], [o, sk + 0.2], [i, sk + 0.2]], "join")?;
    }
    let z0 = plan.cap_start();
    let profile = [[rc + EMBED, z0 - wr / 2.0], [rc, z0 - wr / 2.0], [rc - d, z0 - wt / 2.0], [rc - d, z0 + wt / 2.0], [rc, z0 + wr / 2.0], [rc + EMBED, z0 + wr / 2.0]];
    thread(&mut run, &part, l.t("filet", "thread"), &profile, plan.pitch, plan.turns)?;
    if plan.grip {
        let n = plan.grips();
        let ridges: Outline = (0..n).map(|i| {
            let a = 2.0 * PI * i as f64 / n as f64;
            circle([ro * a.cos(), ro * a.sin()], GRIP_R)
        }).collect();
        extrude(&mut run, &part, l.t("stries", "ridges"), 0.0, &ridges, ch, Op::Cut)?;
    }
    run.place(ci, Place::about_x(PI).then(&Place::shift([plan.half + PRINT_GAP + ro, 0.0, ch])));

    let mut out = json!({
        "bottle": bottle,
        "cap": cap,
        "capacity_ml": round(plan.capacity() / 1000.0),
        "capacity_note": capacity_text(&plan, l),
        "thread": {"pitch_mm": round(plan.pitch), "turns": round(plan.turns), "depth_mm": round(d)},
        "cap_outside_diameter_mm": round(2.0 * ro),
        "screwed_lift_mm": round(plan.lift()),
    });
    run.finish(&mut out)?;
    Ok(out)
}
