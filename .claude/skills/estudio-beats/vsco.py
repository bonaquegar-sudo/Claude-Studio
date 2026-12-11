"""Descarga instrumentos de orquesta reales de VSCO 2 Community Edition (CC0, Versilian Studios)
y les crea un .sfz listo para el sampler de Estudio.

Uso (desde la carpeta de la canción):
    python .claude/skills/estudio-beats/vsco.py samples "Strings/Violin Section/Spic" "Woodwinds/Flute/susvib"

Crea samples/vsco/<instrumento>/ con los .wav y un .sfz (capas de velocidad y round robin).
Escribe la ruta de cada .sfz al terminar: cárgala con add_channel {"type":"sampler","path":...}.
"""
import json, re, sys, urllib.parse, urllib.request
from pathlib import Path

REPO = "sgossner/VSCO-2-CE"
RAW = f"https://raw.githubusercontent.com/{REPO}/master/"
# Medido con detección de altura: estas carpetas suenan una octava por encima del nombre del archivo.
OCTAVE_UP = ("Strings/Violin Section", "Strings/Viola Section", "Strings/Cello Section",
             "Strings/Solo Contrabass", "Woodwinds/Flute")
NOTE = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}
DYN = ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"]


def parse(name):
    """(midi, layer, rr) from names like VlnEns_Spic_A2_v1_rr2.wav or KSHarp_A4_mf.wav."""
    m = re.search(r"_([A-G])(#?)(-?\d)(?=[_.])", name)
    if not m:
        return None
    key = 12 * (int(m.group(3)) + 1) + NOTE[m.group(1)] + (1 if m.group(2) else 0)
    rest = name[m.end():].lower()
    v = re.search(r"_v(\d+)", rest)
    d = re.search(r"_(ppp|pp|p|mp|mf|fff|ff|f)(?=[_.])", rest)
    layer = int(v.group(1)) if v else (DYN.index(d.group(1)) if d else 0)
    rr = re.search(r"_rr(\d+)", rest)
    return key, layer, int(rr.group(1)) if rr else 1


def regions(files, shift):
    parsed = [(f, *p) for f in files if (p := parse(f))]
    keys = sorted({k for _, k, _, _ in parsed})
    layers = sorted({l for _, _, l, _ in parsed})
    out = []
    for i, k in enumerate(keys):
        lo = (keys[i - 1] + k) // 2 + 1 if i else k - 4
        hi = (k + keys[i + 1]) // 2 if i + 1 < len(keys) else k + 4
        here = [p for p in parsed if p[1] == k]
        ls = sorted({l for _, _, l, _ in here})
        for j, l in enumerate(ls):
            lovel = 0 if j == 0 else 128 * layers.index(l) // len(layers)
            hivel = 127 if j == len(ls) - 1 else 128 * layers.index(ls[j + 1]) // len(layers) - 1
            rrs = sorted(p for p in here if p[2] == l)
            for n, (f, _, _, _) in enumerate(rrs):
                out.append(f"<region> sample={f} lokey={lo + shift} hikey={hi + shift} pitch_keycenter={k + shift} "
                           f"lovel={lovel} hivel={hivel} lorand={n / len(rrs):.3f} hirand={(n + 1) / len(rrs):.3f}")
    return out


def main():
    dest, folders = Path(sys.argv[1]), sys.argv[2:]
    if not folders:
        sys.exit(__doc__)
    tree = json.load(urllib.request.urlopen(f"https://api.github.com/repos/{REPO}/git/trees/master?recursive=1"))
    blobs = [t["path"] for t in tree["tree"] if t["type"] == "blob" and t["path"].lower().endswith(".wav")]
    for folder in folders:
        folder = folder.strip("/")
        files = sorted(p for p in blobs if p.rsplit("/", 1)[0] == folder)
        if not files:
            print(f"No existe {folder!r}. Carpetas: Strings/<sección>/<articulación>, Woodwinds/..., Percussion/...")
            continue
        out = dest / "vsco" / re.sub(r"[^A-Za-z0-9]+", "_", folder).strip("_")
        out.mkdir(parents=True, exist_ok=True)
        names = []
        for p in files:
            name = p.rsplit("/", 1)[1]
            if not (out / name).exists():
                (out / name).write_bytes(urllib.request.urlopen(RAW + urllib.parse.quote(p)).read())
            names.append(name)
        shift = 12 if folder.startswith(OCTAVE_UP) else 0
        short = any(w in folder.lower() for w in ("pizz", "spic", "stac", "glock", "harp"))
        sfz = out / f"{out.name}.sfz"
        sfz.write_text(f"// VSCO 2 CE (CC0) — {folder}\n<global> ampeg_release={0.25 if short else 0.6}\n"
                       + "\n".join(regions(names, shift)) + "\n", encoding="utf-8")
        print(sfz.resolve().as_posix())


if __name__ == "__main__":
    main()
