//! Les commandes envoyées, vérifiées avec le faux hôte d'omicore, les refus dans chaque langue,
//! la réponse au dialogue.

use super::*;
use omicore::edit;
use omicore::fake::Plugin;
use serde_json::{json, Value};
use std::collections::HashMap;

pub(crate) struct Flacons;

impl Plugin for Flacons {
    const COMMANDS: &'static [&'static str] = &OWN;
}

type Fake = omicore::fake::Fake<Flacons>;

#[derive(Default)]
struct Memory(HashMap<String, Value>);

impl Prefs for Memory {
    fn get(&mut self, key: &str) -> Option<Value> {
        self.0.get(key).cloned()
    }
    fn set(&mut self, key: &str, value: Value) {
        self.0.insert(key.to_owned(), value);
    }
}

fn built(entry: &str, params: Value) -> (Fake, Value) {
    let mut h = Fake::default();
    let out = execute(&mut h, &mut Memory::default(), entry, &params).unwrap_or_else(|e| panic!("{params}: {e:?}"));
    (h, out)
}

/// Le réglage qu'un refus nomme et sa raison, après avoir vérifié que rien n'a touché au dessin.
fn refused(entry: &str, params: Value) -> (&'static str, String) {
    let mut h = Fake::default();
    match execute(&mut h, &mut Memory::default(), entry, &params) {
        Err(Failure::Input(field, why)) => {
            let changed: Vec<&str> = h.names().into_iter().filter(|c| !edit::READS.contains(c) && !c.starts_with("storage.get")).collect();
            assert!(changed.is_empty(), "{params} : refus après {changed:?}");
            (field, why)
        }
        other => panic!("{params}: {other:?}"),
    }
}

fn named(h: &Fake, command: &str) -> Vec<String> {
    h.calls.iter().filter(|(c, _)| c == command).map(|(_, a)| a["name"].as_str().unwrap_or("").to_owned()).collect()
}

#[test]
fn manifeste() {
    let mut sorted = OWN.to_vec();
    sorted.sort_unstable();
    assert_eq!(sorted, OWN.to_vec());
    let json: Value = serde_json::from_str(&plugin_json()).unwrap();
    assert_eq!(json["updates"], serde_json::json!({"github": "PatrickBerger89/solidcraft-flacons"}));
    assert!(json["runtime"].get("ribbon_groups").is_none(), "un bouton simple, sans menu");
    assert!(json["runtime"]["entries"][0]["input_schema"]["x-solidcraft-icon"].as_str().unwrap().starts_with("icons/"));
    assert!(json["capabilities"].as_array().unwrap().contains(&json!("user-storage@0.1")));
    let names: Vec<&str> = json["runtime"]["entries"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["flacon"]);
    assert!(!plugin_json().contains("icons/edit.svg"), "pas de bouton Modifier");
}

#[test]
fn flacon_rond_par_defaut() {
    let (h, out) = built("flacon", json!({}));
    assert_eq!(h.bodies().len(), 2, "{:?}", h.bodies());
    assert_eq!(out["bottle"], "Flacon 50 x 100");
    assert_eq!(out["cap"], "Bouchon 50 x 100");
    let ml = out["capacity_ml"].as_f64().unwrap();
    assert!((ml - 142.94).abs() < 0.05, "{ml}");
    assert_eq!(out["capacity_note"], "Contenance : 143 ml");
    assert_eq!(out["cap_outside_diameter_mm"], 34.9);
    assert_eq!(out["screwed_lift_mm"], 88.0);
    assert_eq!(out["thread"]["depth_mm"], 1.05);
    // Le corps, le creux, la coiffe et la lèvre tournés ; deux filets ; les stries.
    assert_eq!(named(&h, "solid.revolve").len(), 4);
    assert_eq!(named(&h, "solid.coil").len(), 2);
    let ex = named(&h, "solid.extrude");
    assert!(ex.len() == 1 && ex[0].ends_with("stries"), "{ex:?}");
    let coil = &h.calls.iter().find(|(c, _)| c == "solid.coil").unwrap().1;
    assert_eq!(coil["pitch"], 3.0);
    assert_eq!(coil["revolutions"], 1.5);
    assert_eq!(coil["operation"], "join");
    // Sans lèvre, sans stries, fond égal à la paroi.
    let (h, _) = built("flacon", json!({"seal": false, "grip": false, "floor": 1.6}));
    assert_eq!(named(&h, "solid.revolve").len(), 3);
    assert!(named(&h, "solid.extrude").is_empty());
}

#[test]
fn flacon_carre() {
    let (h, out) = built("flacon", json!({"lang": "en", "shape_en": "square"}));
    // Le faux hôte garde le creux, que SolidCraft retire du flacon.
    assert_eq!(h.bodies().len(), 3);
    assert_eq!(out["bottle"], "Bottle 50 x 100");
    let ex: Vec<Value> = h.calls.iter().filter(|(c, _)| c == "solid.extrude").map(|(_, a)| a.clone()).collect();
    assert_eq!(ex[0]["operation"], "intersect");
    assert_eq!(ex[0]["name"], "Bottle 50 x 100 square");
    assert_eq!(ex[1]["operation"], "intersect");
    assert_eq!(ex[1]["targets"], json!(["Bottle 50 x 100 hollow"]));
    let combine = &h.calls.iter().find(|(c, _)| c == "solid.combine").unwrap().1;
    assert_eq!(combine["tools"], json!(["Bottle 50 x 100 hollow"]));
    assert_eq!(combine["operation"], "cut");
    // Plus grand qu'un flacon rond du même diamètre.
    let ml = out["capacity_ml"].as_f64().unwrap();
    assert!(ml > 150.0 && ml < 50.0 * 50.0 * 100.0 / 1000.0, "{ml}");
    // Des coins vifs.
    let (_, out) = built("flacon", json!({"shape": "square", "corner": 0}));
    assert!(out["capacity_ml"].as_f64().unwrap() > ml);
}

#[test]
fn refus() {
    let (k, why) = refused("flacon", json!({"shape": "square", "corner": 25}));
    assert_eq!(k, "corner");
    assert!(why.contains("24 mm au plus"), "{why}");
    let (k, _) = refused("flacon", json!({"floor": 1}));
    assert_eq!(k, "floor");
    let (k, why) = refused("flacon", json!({"neck_d": 50}));
    assert_eq!(k, "neck_d");
    assert_eq!(why, "44,8 mm au plus pour ce flacon");
    let (k, why) = refused("flacon", json!({"neck_d": 8}));
    assert_eq!(k, "neck_d");
    assert_eq!(why, "au moins 8,2 mm pour un passage de 5 mm");
    let (k, why) = refused("flacon", json!({"neck_h": 10}));
    assert_eq!(k, "neck_h");
    assert_eq!(why, "au moins 10,4 mm pour 1,5 tour de filet au pas de 3 mm");
    // La borne affichée est acceptée.
    built("flacon", json!({"width": 80, "height": 70, "neck_d": 70, "neck_h": 10.4, "cap_h": 11.9}));
    let (k, why) = refused("flacon", json!({"height": 29}));
    assert_eq!(k, "height");
    assert!(why.contains("au moins 30 mm"), "{why}");
    let (k, why) = refused("flacon", json!({"cap_h": 11}));
    assert_eq!(k, "cap_h");
    assert_eq!(why, "au moins 11,9 mm pour couvrir le filet");
    let (k, why) = refused("flacon", json!({"lang": "en", "cap_h_en": 16}));
    assert_eq!(k, "cap_h_en");
    assert_eq!(why, "15.5 mm at most for a 14 mm neck");
    let (k, why) = refused("flacon", json!({"wall": 0.2}));
    assert_eq!(k, "wall");
    assert!(why.contains("au moins"), "{why}");
}

#[test]
fn dialogue() {
    let mut h = Fake::default();
    let mut m = Memory::default();
    // La contenance s'affiche sous la hauteur, dans chaque langue.
    let out = update_fields(&mut h, &mut m, "flacon", &json!({"lang": "fr", "height": 100})).unwrap();
    assert_eq!(out["height_en"]["value"], 100);
    assert_eq!(out["height"]["hint"], "Contenance : 143 ml", "{out}");
    assert_eq!(out["height_en"]["hint"], "Capacity: 143 ml", "{out}");
    // Un refus s'affiche sous son champ.
    let out = update_fields(&mut h, &mut m, "flacon", &json!({"lang": "fr", "neck_h": 10})).unwrap();
    assert!(out["neck_h"]["hint"].as_str().unwrap().contains("tour de filet"), "{out}");
    // Un flacon plus étroit que son col : le col prend le plus grand diamètre possible, au
    // demi-millimètre, dans les deux langues, et le flacon se construit.
    let out = update_fields(&mut h, &mut m, "flacon", &json!({"lang": "fr", "width": 30, "height": 60, "neck_d": 28})).unwrap();
    assert_eq!(out["neck_d"]["value"], 24.5, "{out}");
    assert_eq!(out["neck_d_en"]["value"], 24.5, "{out}");
    assert!(out["neck_d"].get("hint").is_none(), "{out}");
    assert!(out["height"]["hint"].as_str().unwrap().starts_with("Contenance"), "{out}");
    // Un bouchon trop haut pour le col prend la plus grande hauteur permise, et le flacon se
    // construit ; trop bas, la plus petite.
    let out = update_fields(&mut h, &mut m, "flacon", &json!({"lang": "fr", "width": 80, "height": 70, "neck_d": 70, "neck_h": 10.4, "cap_h": 14})).unwrap();
    assert_eq!(out["cap_h"]["value"], 11.9, "{out}");
    assert_eq!(out["cap_h_en"]["value"], 11.9, "{out}");
    assert!(out["cap_h"].get("hint").is_none(), "{out}");
    assert!(out["height"]["hint"].as_str().unwrap().starts_with("Contenance"), "{out}");
    let out = update_fields(&mut h, &mut m, "flacon", &json!({"lang": "fr", "cap_h": 8})).unwrap();
    assert_eq!(out["cap_h"]["value"], 11.9, "{out}");
    let out = update_fields(&mut h, &mut m, "flacon", &json!({"lang": "fr", "cap_h": 13})).unwrap();
    assert!(out.get("cap_h").and_then(|c| c.get("value")).is_none(), "{out}");
    // Un col qui rentre reste.
    let out = update_fields(&mut h, &mut m, "flacon", &json!({"lang": "fr", "width": 30, "neck_d": 20})).unwrap();
    assert_eq!(out["neck_d_en"]["value"], 20, "{out}");
    // La dernière langue employée est retenue.
    execute(&mut h, &mut m, "flacon", &json!({"lang": "en"})).unwrap();
    let out = update_fields(&mut h, &mut m, "flacon", &json!({})).unwrap();
    assert_eq!(out["lang"]["default"], "en");
}

/// La contenance que donne le plugin, contre celle du contrôle à part (outils/verifier.py, par
/// tranches), en ml.
#[test]
fn contenance() {
    for (params, ml) in [
        (json!({}), 142.939),
        (json!({"shape": "square"}), 173.285),
        (json!({"lang": "en", "shape_en": "square", "corner_en": 0, "width_en": 40, "height_en": 80, "neck_d_en": 24}), 84.595),
        (json!({"width": 70, "height": 150, "neck_d": 40, "neck_h": 24, "pitch": 5, "turns": 2, "cap_h": 22, "wall": 2}), 426.875),
    ] {
        let (_, out) = built("flacon", params.clone());
        let got = out["capacity_ml"].as_f64().unwrap();
        assert!((got - ml).abs() < 0.02, "{params} : {got} au lieu de {ml}");
    }
}
