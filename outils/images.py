"""Fait les images du plugin avec de vrais flacons construits par lui et rendus par SolidCraft :

- les images de la liste « Forme » (plugins/flacons/pictures/forme-ronde.png, forme-carree.png),
  posées sur une carte claire (512 × 384, carte #f4f6f9, bord #c3cdd9) : le flacon en bleu, son
  bouchon vissé en gris, à la même échelle ; aucun texte, elles servent dans les deux langues ;
  toutes sans les traits des arêtes ;
- l'image de présentation (images/couverture.png) : des flacons de formes, de tailles et de
  couleurs différentes, bouchés ou le bouchon à côté.

    python outils/images.py <solidcraft-cli> <paquet du plugin (dossier)> <dossier de travail>
"""
import json
import math
import shutil
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw

CLI, PACKAGE, WORK = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
ROOT = Path(__file__).resolve().parent.parent
W, H = 512, 384
CARD, EDGE = (0xF4, 0xF6, 0xF9), (0xC3, 0xCD, 0xD9)
GREY, BLUE = "#ccd5df", "#5aa8e6"
DEFAULT_H, CAP_H, CAP_T = 100.0, 14.0, 2.0

PICTURES = {"forme-ronde": {}, "forme-carree": {"shape": "square"}}

# Chaque flacon : ses réglages, sa place (x, y), son tour (degrés) et s'il est bouché. Trois
# rangées, les grands au fond.
SCENE = [
    ({"width": 60, "height": 150, "neck_d": 32, "neck_h": 16, "cap_h": 15}, -230, 130, 0, True),
    ({"shape": "square", "width": 62, "height": 165, "neck_d": 34, "neck_h": 18, "cap_h": 16, "corner": 8}, -125, 150, 25, True),
    ({"width": 72, "height": 140, "neck_d": 40, "neck_h": 20, "cap_h": 18, "pitch": 4}, -10, 140, 0, True),
    ({"shape": "square", "width": 70, "height": 180, "neck_d": 36, "neck_h": 18, "cap_h": 16, "corner": 5}, 110, 150, -15, True),
    ({"width": 56, "height": 160, "neck_d": 30, "neck_h": 16, "cap_h": 15}, 220, 130, 0, True),
    ({"shape": "square", "width": 50, "height": 110, "corner": 12}, -200, 30, -20, True),
    ({"width": 46, "height": 95, "neck_d": 26}, -100, 20, 0, True),
    ({"width": 52, "height": 105, "neck_d": 30}, 15, 30, 0, True),
    ({"shape": "square", "width": 44, "height": 90, "neck_d": 26, "corner": 6}, 120, 25, 35, True),
    ({"width": 48, "height": 120, "neck_d": 28}, 215, 20, 0, False),
    ({"width": 30, "height": 60, "neck_d": 20, "neck_h": 12, "cap_h": 12, "pitch": 2.5}, -180, -75, 0, True),
    ({"shape": "square", "width": 34, "height": 66, "neck_d": 20, "neck_h": 12, "cap_h": 12, "pitch": 2.5, "corner": 4}, -90, -80, 10, True),
    ({"width": 38, "height": 72, "neck_d": 24}, 0, -75, 0, True),
    ({"width": 28, "height": 55, "neck_d": 18, "neck_h": 12, "cap_h": 12, "pitch": 2.5}, 85, -85, 0, True),
    ({"shape": "square", "width": 40, "height": 76, "neck_d": 24, "corner": 8}, 175, -75, -25, True),
]

# Des couleurs de filaments PLA courants : flacon, bouchon.
COLOURS = [("#e9e4d4", "#2b2b2b"), ("#3a6fc4", "#e9e4d4"), ("#5aa469", "#2b2b2b"), ("#c8372d", "#e9e4d4"),
           ("#f2c14e", "#2b2b2b"), ("#8e9aa8", "#c8372d"), ("#f28c38", "#2b2b2b"), ("#7b5ea7", "#e9e4d4"),
           ("#2f9c95", "#2b2b2b"), ("#e07aa0", "#e9e4d4")]

def cli(*args):
    r = subprocess.run([CLI, *map(str, args)], capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        raise SystemExit(f"{args[:3]}: {r.stderr or r.stdout}")
    return r.stdout


def build(cases):
    """Construit les flacons avec le plugin (ses essais servent de recettes)."""
    plugin = WORK / "plugin"
    shutil.rmtree(plugin, ignore_errors=True)
    shutil.copytree(PACKAGE, plugin)
    tests = plugin / "tests"
    shutil.rmtree(tests, ignore_errors=True)
    tests.mkdir()
    for name, params in cases.items():
        (tests / f"{name}.json").write_text(json.dumps({"entry": "flacon", "description": name, "params": params, "expect": {}}), encoding="utf-8")
    out = WORK / "dessins"
    shutil.rmtree(out, ignore_errors=True)
    cli("plugin", "test", plugin, "--out", out)
    return out


def bodies(design):
    ev = design.with_suffix(".eval.json")
    cli("eval", design, "--json-out", ev, "--quiet")
    return [b["name"] for b in json.loads(ev.read_text(encoding="utf-8"))["bodies"]]


def closed(design, params):
    """Le même dessin, le bouchon vissé à fond sur le col."""
    cap = next(n for n in bodies(design) if n.startswith("Bouchon"))
    lift = params.get("height", DEFAULT_H) - (params.get("cap_h", CAP_H) - params.get("cap_t", CAP_T))
    script = WORK / f"{design.stem}-fermer.json"
    move = {"command": "occurrence.move", "params": {"occurrence": f"{cap}:1", "space": "local", "to_matrix": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, lift]}}
    script.write_text(json.dumps({"commands": [move]}), encoding="utf-8")
    out = design.with_name(f"{design.stem}-ferme.sc")
    cli("run", script, "--in", design, "--save", out, "--quiet")
    return out


def snapshot(design, raw, args, colours):
    """Rend le dessin sans les traits des arêtes : le moteur de capture les dessine toujours. Un
    second rendu, tout blanc, les montre seuls (un trait plus sombre que ce qui l'entoure) ; ces
    points prennent la couleur voisine dans le rendu en couleurs."""
    from PIL import ImageChops, ImageFilter
    cli("snapshot", design, "--out", raw, *args, *colours)
    white = raw.with_name(raw.stem + "-blanc.png")
    names = [c.split(":color=")[0] for c in colours[1::2]]
    cli("snapshot", design, "--out", white, *args, *sum((["--body", f"{n}:color=#ffffff"] for n in names), []))
    img = Image.open(raw).convert("RGBA")
    lum = Image.open(white).convert("RGBA")
    grey = lum.convert("L")
    around = grey.filter(ImageFilter.MaxFilter(5))
    edges = ImageChops.subtract(around, grey).point(lambda v: 255 if v > 28 else 0)
    edges = ImageChops.multiply(edges, img.getchannel("A").point(lambda v: 255 if v > 250 else 0))
    edges = edges.filter(ImageFilter.MaxFilter(3))
    # La couleur voisine : le rendu en couleurs dont les traits sont effacés, puis étalé.
    rgb = img.convert("RGB")
    fill = rgb.filter(ImageFilter.MedianFilter(7))
    rgb.paste(fill, (0, 0), edges)
    out = rgb.convert("RGBA")
    out.putalpha(img.getchannel("A"))
    out.save(raw)


def card(raw, out, scale):
    """Pose le rendu sur la carte, à l'échelle donnée."""
    img = Image.open(raw).convert("RGBA")
    img = img.crop(img.getbbox())
    img = img.resize((round(img.width * scale), round(img.height * scale)), Image.LANCZOS)
    s = 3  # carte dessinée en grand puis réduite, pour des bords nets
    big = Image.new("RGBA", (W * s, H * s), (0, 0, 0, 0))
    d = ImageDraw.Draw(big)
    d.rounded_rectangle((3 * s, 3 * s, (W - 3) * s, (H - 3) * s), radius=26 * s, fill=CARD + (255,), outline=EDGE + (255,), width=3 * s)
    base = big.resize((W, H), Image.LANCZOS)
    base.alpha_composite(img, ((W - img.width) // 2, (H - img.height) // 2))
    base.save(out)


def pictures():
    designs = build(PICTURES)
    raws = {}
    for name, params in PICTURES.items():
        design = closed(designs / f"{name}.sc", params)
        colours = []
        for b in bodies(design):
            colours += ["--body", f"{b}:color={BLUE if b.startswith('Flacon') else GREY}"]
        raw = WORK / f"{name}-brut.png"
        camera = {"target": [0, 0, 55], "yaw": -0.6, "pitch": 0.35, "distance": 260}
        snapshot(design, raw, ["--width", 1200, "--height", 1200, "--camera", json.dumps(camera), "--no-grid", "--no-axes", "--transparent", "--quality", "fine"], colours)
        raws[name] = raw
    boxes = [Image.open(r).getbbox() for r in raws.values()]
    scale = min(min((W - 90) / (b[2] - b[0]), (H - 50) / (b[3] - b[1])) for b in boxes)
    for name, raw in raws.items():
        out = ROOT / "plugins" / "flacons" / "pictures" / f"{name}.png"
        card(raw, out, scale)
        print(out)


def place(x, y, deg):
    t = math.radians(deg)
    c, s = math.cos(t), math.sin(t)
    return [c, -s, 0, x, s, c, 0, y, 0, 0, 1, 0]


def cover():
    cases = {f"flacon-{n + 1}": params for n, (params, *_) in enumerate(SCENE)}
    designs = build(cases)
    colours, inserts, feet, seen = [], [], [], set()
    for n, (params, x, y, deg, shut) in enumerate(SCENE):
        name = f"flacon-{n + 1}"
        design = designs / f"{name}.sc"
        if shut:
            design = closed(design, params)
        inserts.append({"command": "component.insert_design", "params": {"path": str(design), "name": name, "to_matrix": place(x, y, deg)}})
        body, cap = COLOURS[n % len(COLOURS)]
        for b in bodies(design):
            assert b not in seen, f"deux corps s'appellent {b} : changez une cote"
            seen.add(b)
            colours += ["--body", f"{b}:color={body if b.startswith('Flacon') else cap}"]
        # L'empreinte de chaque pièce sur la table, pour son ombre.
        w = params["width"] * (1.25 if params.get("shape") == "square" else 1.1)
        feet.append({"command": "solid.cylinder", "params": {"diameter": round(w, 2), "height": 0.05, "base": [x, y, 0], "operation": "new", "body_name": f"Ombre {n + 1}"}})
        if not shut:
            ro = params["neck_d"] / 2 + 0.35 * params.get("pitch", 3) + 0.4 + 2
            cx = x + params["width"] / 2 + 10 + ro
            feet.append({"command": "solid.cylinder", "params": {"diameter": round(2.2 * ro, 2), "height": 0.05, "base": [cx, y, 0], "operation": "new", "body_name": f"Ombre {n + 1} b"}})
    camera = {"target": [0, 40, 60], "yaw": -0.42, "pitch": 0.36, "distance": 700}
    size = ["--width", 3200, "--height", 2000, "--camera", json.dumps(camera), "--no-grid", "--no-axes", "--transparent"]
    scene = WORK / "scene.json"
    scene.write_text(json.dumps({"commands": inserts}), encoding="utf-8")
    saved = WORK / "scene.sc"
    cli("run", scene, "--save", saved, "--quiet")
    raw = WORK / "scene.png"
    snapshot(saved, raw, [*size, "--quality", "ultra"], colours)
    shadows = WORK / "ombres.json"
    shadows.write_text(json.dumps({"commands": feet}), encoding="utf-8")
    shade = WORK / "ombres.png"
    cli("snapshot", shadows, "--out", shade, *size, *sum((["--body", f"{f['params']['body_name']}:color=#000000"] for f in feet), []))
    # Les ombres : les empreintes, floues, sous les flacons.
    from PIL import ImageFilter
    img = Image.open(raw).convert("RGBA")
    mask = Image.open(shade).convert("RGBA").getchannel("A").filter(ImageFilter.GaussianBlur(28))
    shadow = Image.new("RGBA", img.size, (40, 50, 65, 0))
    shadow.putalpha(mask.point(lambda v: round(v * 0.42)))
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    layer.alpha_composite(shadow)
    layer.alpha_composite(img)
    # Serrée sur les flacons, avec une marge, sur un fond clair dégradé, en 1600 × 1000.
    layer = layer.crop(layer.getbbox())
    cw, chh = 1600, 1000
    k = min((cw * 0.9) / layer.width, (chh * 0.86) / layer.height)
    layer = layer.resize((round(layer.width * k), round(layer.height * k)), Image.LANCZOS)
    bg = Image.new("RGBA", (cw, chh))
    d = ImageDraw.Draw(bg)
    top, bottom = (0xF4, 0xF6, 0xF9), (0xD6, 0xDD, 0xE6)
    for y in range(chh):
        f = y / (chh - 1)
        d.line([(0, y), (cw, y)], fill=tuple(round(a + (b - a) * f) for a, b in zip(top, bottom)) + (255,))
    bg.alpha_composite(layer, ((cw - layer.width) // 2, (chh - layer.height) // 2))
    out = ROOT / "images" / "couverture.png"
    bg.convert("RGB").save(out)
    print(out)


if __name__ == "__main__":
    WORK.mkdir(parents=True, exist_ok=True)
    if "--couverture" not in sys.argv:
        pictures()
    cover()
