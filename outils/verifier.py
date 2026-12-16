"""Vérifie les flacons des essais (solidcraft-cli plugin test --out DIR) contre un calcul à part :
le volume du flacon et du bouchon, la contenance que donne le plugin, l'encombrement, le bouchon
vissé à fond (rien ne se chevauche que la lèvre serrée dans le col), le même bouchon tourné d'un
demi-tour (les filets se heurtent : ils sont bien en prise) et le sens du filet (à droite).

    python outils/verifier.py <cli> <dossier des essais>
"""
import json
import math
import subprocess
import sys
from pathlib import Path

CLI, DIR = sys.argv[1], Path(sys.argv[2])
TESTS = Path(__file__).resolve().parent.parent / "plugins" / "flacons" / "tests"
DEFAULTS = {"shape": "round", "width": 50.0, "corner": 8.0, "height": 100.0, "wall": 1.6, "floor": 2.0, "neck_d": 28.0, "neck_h": 14.0,
            "pitch": 3.0, "turns": 1.5, "clearance": 0.4, "cap_h": 14.0, "cap_t": 2.0, "seal": True, "grip": True}
# Les règles du plugin, redites ici.
DEPTH, EMBED, TOP, SQUEEZE, LIP_T, LIP_L, LIP_C, GRIP_R, GRIP_STEP, GAP = 0.35, 0.2, 1.0, 0.15, 1.2, 3.0, 0.6, 0.6, 2.5, 10.0


def case(name):
    c = json.loads((TESTS / f"{name}.json").read_text(encoding="utf-8"))
    p = {k[:-3] if k.endswith("_en") else k: v for k, v in c["params"].items() if k != "lang"}
    return c["params"].get("lang", "fr"), {**DEFAULTS, **p}


def section_area(h, r, rho, n=4000):
    """L'aire commune au carré arrondi (demi-côté h, coins r) et au disque rho, par une somme
    sur une grille fine en x (le plugin, lui, la calcule exactement)."""
    a, total = min(h, rho), 0.0
    for i in range(n):
        x = -a + (i + 0.5) * 2 * a / n
        ax = abs(x)
        hh = h if ax <= h - r else h - r + math.sqrt(max(r * r - (ax - h + r) ** 2, 0.0))
        total += 2 * min(hh, math.sqrt(max(rho * rho - x * x, 0.0)))
    return total * 2 * a / n


def solid_volume(p, inset, z0, z1, n=600):
    """Le volume du profil tourné (rentré de `inset`), coupé en carré pour un flacon carré, entre
    z0 et z1 : une somme sur des tranches fines."""
    half, rn, zn = p["width"] / 2, p["neck_d"] / 2, p["height"] - p["neck_h"]
    square = p["shape"] == "square"
    corner = p["corner"] if square else half
    r0 = math.sqrt(2) * (half - corner) + corner if square else half
    total = 0.0
    for i in range(n):
        z = z0 + (i + 0.5) * (z1 - z0) / n
        rho = min(max(rn + zn - z - inset * math.sqrt(2), rn - inset), r0 - inset)
        if square:
            total += section_area(half - inset, max(corner - inset, 0.0), rho, 800)
        else:
            total += math.pi * min(rho, half - inset) ** 2
    return total * (z1 - z0) / n


def trapezoid(x_root, d, wr, wt, outward):
    """L'aire du profil du filet hors de sa paroi, et la distance de son centre à l'axe."""
    area = d * (wr + wt) / 2
    off = d * (wr + 2 * wt) / (3 * (wr + wt))
    return area, x_root + off if outward else x_root - off


def lens(R, r, d):
    """L'aire commune à deux disques de rayons R et r dont les centres sont à d."""
    a = r * r * math.acos((d * d + r * r - R * R) / (2 * d * r))
    b = R * R * math.acos((d * d + R * R - r * r) / (2 * d * R))
    c = 0.5 * math.sqrt((-d + r + R) * (d + r - R) * (d - r + R) * (d + r + R))
    return a + b - c


def expected(p):
    P, n, c = p["pitch"], p["turns"], p["clearance"]
    d = DEPTH * P
    wr, wt = P / 2 + d, P / 2 - d
    rn, H, w = p["neck_d"] / 2, p["height"], p["wall"]
    capacity = solid_volume(p, w, p["floor"], H)
    a, x = trapezoid(rn, d, wr, wt, True)
    bottle = solid_volume(p, 0.0, 0.0, H) - capacity + a * 2 * math.pi * x * n
    rc = rn + d + c
    ro, ch, t = rc + p["cap_t"], p["cap_h"], p["cap_t"]
    sk = ch - t
    cap = math.pi * ro * ro * ch - math.pi * rc * rc * sk
    a, x = trapezoid(rc, d, wr, wt, False)
    cap += a * 2 * math.pi * x * n
    lip = 0.0
    rb = rn - w
    if p["seal"]:
        o, i = rb + SQUEEZE, rb + SQUEEZE - LIP_T
        # La lèvre sous le dessus : un anneau, moins le chanfrein de son bout.
        ring = math.pi * (o * o - i * i) * LIP_L
        cham = (LIP_C ** 2 / 2) * 2 * math.pi * (o - LIP_C / 3)
        cap += ring - cham
        # Vissé à fond, ce qui entre dans la paroi du col : au-dessus du chanfrein, et le haut du
        # chanfrein, là où il dépasse encore le passage.
        lip = math.pi * (o * o - rb * rb) * (LIP_L - LIP_C) + math.pi * (rb * SQUEEZE ** 2 + SQUEEZE ** 3 / 3)
    if p["grip"]:
        N = math.floor(2 * math.pi * ro / GRIP_STEP)
        cap -= N * lens(ro, GRIP_R, ro) * ch
    lift = H - sk
    return {"bottle": bottle, "cap": cap, "capacity": capacity, "lip": lip, "lift": lift, "ro": ro, "rn": rn, "d": d,
            "neck_start": H - TOP - wr / 2 - n * P, "P": P}


fails = 0


def check(label, got, want, tol):
    global fails
    ok = abs(got - want) <= tol
    fails += not ok
    print(f"  {'ok ' if ok else 'ÉCHEC'} {label} : {got:.3f} (attendu {want:.3f} ± {tol:.3f})")


def run_script(design, commands, tag):
    path = DIR / f"_{tag}.json"
    path.write_text(json.dumps({"commands": commands + [{"command": "inspect.interference", "params": {}}]}), encoding="utf-8")
    out = DIR / f"_{tag}.out.json"
    r = subprocess.run([CLI, "run", str(path), "--in", str(design), "--results", "--quiet", "--json-out", str(out)], capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        raise SystemExit(f"{design}: {r.stderr}")
    res = json.loads(out.read_text(encoding="utf-8"))
    steps = res if isinstance(res, list) else res["results"]
    last = steps[-1]
    if "result" in last:
        last = last["result"]
    return sum(i["volume_mm3"] for i in last["interferences"])


def move_cap(occ, z, turned):
    s = -1 if turned else 1
    return {"command": "occurrence.move", "params": {"occurrence": occ, "space": "local", "to_matrix": [s, 0, 0, 0, 0, s, 0, 0, 0, 0, 1, round(z, 6)]}}


for design in sorted(DIR.glob("*.sc")):
    lang, p = case(design.stem)
    print(design.stem)
    e = expected(p)
    out = json.loads((DIR / f"{design.stem}.json").read_text(encoding="utf-8")) if (DIR / f"{design.stem}.json").exists() else None
    ev = DIR / f"{design.stem}.eval.json"
    r = subprocess.run([CLI, "eval", str(design), "--json-out", str(ev), "--quiet"], capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        raise SystemExit(f"{design.stem}: {r.stderr}")
    bodies = json.loads(ev.read_text(encoding="utf-8"))["bodies"]
    check("nombre de corps", len(bodies), 2, 0)
    bottle = next(b for b in bodies if b["name"].startswith(("Flacon", "Bottle")))
    cap = next(b for b in bodies if b["name"].startswith(("Bouchon", "Cap")))
    check("volume du flacon (mm³)", bottle["volume_mm3"], e["bottle"], e["bottle"] * 5e-4)
    check("volume du bouchon (mm³)", cap["volume_mm3"], e["cap"], e["cap"] * 5e-4)
    half, H = p["width"] / 2, p["height"]
    bb = bottle["bbox"]
    check("flacon : largeur", bb["max"][0] - bb["min"][0], 2 * half, 0.01)
    check("flacon : hauteur", bb["max"][2] - bb["min"][2], H, 0.01)
    check("flacon : dessous à z = 0", bb["min"][2], 0.0, 0.001)
    cb = cap["bbox"]
    check("bouchon : diamètre", cb["max"][1] - cb["min"][1], 2 * e["ro"], 0.05)
    check("bouchon : hauteur", cb["max"][2] - cb["min"][2], p["cap_h"], 0.01)
    check("bouchon : dessous à z = 0", cb["min"][2], 0.0, 0.001)
    check("bouchon : écart au flacon", cb["min"][0] - half, GAP, 0.05)
    occ = f"{cap['name']}:1"
    check("vissé à fond : chevauchement (la lèvre seule)", run_script(design, [move_cap(occ, e["lift"], False)], "ferme"), e["lip"], max(0.05, e["lip"] * 0.01))
    turned = run_script(design, [move_cap(occ, e["lift"], True)], "tourne")
    check("tourné d'un demi-tour : les filets se heurtent (> lèvre + 5 mm³)", float(turned > e["lip"] + 5), 1.0, 0)
    # Le sens du filet : un quart de tour plus loin (à +Y), le filet du col est un quart de pas
    # plus haut ; un filet à gauche y serait à trois quarts de pas.
    probe = lambda dz, tag: run_script(design, [move_cap(occ, 500, False), {"command": "solid.cylinder", "params": {
        "diameter": 0.3, "height": 0.3, "axis": "Y", "base": [0, round(e["rn"] + e["d"] / 2, 4), round(e["neck_start"] + dz, 4)],
        "operation": "new", "body_name": "Sonde"}}], tag)
    check("filet à droite : la sonde un quart de pas plus haut touche le filet", float(probe(e["P"] / 4, "sonde") > 0), 1.0, 0)
    check("filet à droite : trois quarts de pas plus haut, non", float(probe(3 * e["P"] / 4, "sonde2") > 0), 0.0, 0)

print("Tout est bon." if not fails else f"{fails} échec(s).")
sys.exit(1 if fails else 0)
