"""Génère les images de marque de Rotulus à partir d'une seule description
du logo : icône Windows (.ico), icône Mac (.icns), image PNG, icône de la fenêtre.

Utilisation (Python 3 et Pillow) :
    python assets/logo/generer.py            fichiers du logo choisi
    python assets/logo/generer.py --apercu   planche des variantes (apercu.png)

Le logo (ambre, lignes seules) : des lignes de
texte ; celle qu'on lit est pleine et marquée du repère de lecture, comme
dans l'application. Les lignes déjà lues sont pâles.
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw

ICI = Path(__file__).resolve().parent
SURECHANTILLONNAGE = 8

# Couleurs reprises de l'interface (src/app.rs) : violet des titres, bleu du repère.
VARIANTES = {
    "violet": ((176, 140, 255), (72, 104, 240)),
    "nuit": ((38, 44, 70), (16, 18, 28)),
    "ambre": ((255, 196, 110), (232, 128, 60)),
}
CHOIX = "ambre"


def icone(taille, variante=CHOIX, rouleaux=False):
    haut, bas = VARIANTES[variante]
    s = SURECHANTILLONNAGE
    g = taille * s
    fond = Image.new("RGBA", (g, g))
    trace = ImageDraw.Draw(fond)
    for y in range(g):
        t = y / g
        couleur = tuple(round(a + (b - a) * t) for a, b in zip(haut, bas))
        trace.line([(0, y), (g, y)], fill=couleur + (255,))
    masque = Image.new("L", (g, g), 0)
    ImageDraw.Draw(masque).rounded_rectangle([0, 0, g - 1, g - 1], radius=round(g * 0.22), fill=255)
    image = Image.new("RGBA", (g, g), (0, 0, 0, 0))
    image.paste(fond, (0, 0), masque)

    calque = Image.new("RGBA", (g, g), (0, 0, 0, 0))
    d = ImageDraw.Draw(calque)
    u = g / 1024  # coordonnées sur une grille de 1024

    def pilule(x0, y0, x1, y1, alpha, couleur=(255, 255, 255)):
        r = (y1 - y0) / 2
        d.rounded_rectangle([x0 * u, y0 * u, x1 * u, y1 * u], radius=r * u, fill=couleur + (alpha,))

    petit = taille <= 32
    if rouleaux:
        # Feuille entre les deux bâtons, puis les bâtons du rouleau.
        d.rectangle([300 * u, 240 * u, 724 * u, 784 * u], fill=(255, 255, 255, 46))
        pilule(236, 186, 788, 266, 255)
        pilule(236, 758, 788, 838, 255)
        lignes = [(340, 650, 90), (420, 600, 90), (500, 690, 255), (580, 640, 190), (660, 560, 190)]
        epaisseur = 44 if petit else 34
        gauche = 360
    else:
        lignes = [(300, 700, 90), (420, 640, 90), (540, 760, 255), (660, 700, 190), (780, 600, 190)]
        epaisseur = 60 if petit else 48
        gauche = 300
    for y, x1, alpha in lignes:
        if petit and alpha != 255 and lignes.index((y, x1, alpha)) % 2:
            continue  # en très petit, moins de lignes pour rester lisible
        e = epaisseur * (1.35 if alpha == 255 else 1)
        pilule(gauche, y - e / 2, x1, y + e / 2, alpha)
    # Repère de lecture : triangle devant la ligne en cours.
    y = [l for l in lignes if l[2] == 255][0][0]
    h = 60 if not petit else 80
    x = gauche - 120 if rouleaux else gauche - 150
    d.polygon([(x * u, (y - h) * u), ((x + h * 1.3) * u, y * u), (x * u, (y + h) * u)], fill=(255, 255, 255, 255))

    image = Image.alpha_composite(image, calque)
    return image.resize((taille, taille), Image.LANCZOS)


def apercu():
    tailles = [256, 64, 32, 16]
    cas = [(v, r) for v in VARIANTES for r in (True, False)]
    largeur = sum(tailles) + 40 * len(tailles) + 40
    planche = Image.new("RGBA", (largeur, len(cas) * 296 + 40), (245, 245, 248, 255))
    for i, (v, r) in enumerate(cas):
        x = 40
        for t in tailles:
            planche.alpha_composite(icone(t, v, r), (x, 40 + i * 296 + (256 - t) // 2))
            x += t + 40
    planche.save(ICI / "apercu.png")


def avec_marge(taille):
    """Grille du Dock de macOS : marge de 100/1024 autour du carré."""
    marge = round(taille * 100 / 1024)
    image = Image.new("RGBA", (taille, taille), (0, 0, 0, 0))
    image.alpha_composite(icone(taille - 2 * marge), (marge, marge))
    return image


def icone_mac():
    avec_marge(1024).save(ICI / "rotulus.icns", append_images=[avec_marge(t) for t in (32, 64, 128, 256, 512)])


def fichiers():
    icone_mac()
    icone(512).save(ICI / "rotulus-512.png")
    icone(256).save(ICI / "rotulus-256.png")
    tailles = [16, 20, 24, 32, 40, 48, 64, 128, 256]
    images = [icone(t) for t in tailles]
    images[-1].save(ICI / "rotulus.ico", sizes=[(t, t) for t in tailles], append_images=images[:-1])


if __name__ == "__main__":
    apercu() if "--apercu" in sys.argv else fichiers()
