<p align="center">
  <img src="assets/logo/rotulus-512.png" alt="Logo de Rotulus" width="112">
</p>

<h1 align="center">Rotulus</h1>

<p align="center">
  <strong>Le prompteur qui suit la voix.</strong><br>
  Windows, en français, sans connexion
</p>

Le texte défile tout seul au rythme de la lecture, revient en arrière quand une phrase est reprise et saute les passages qui ne se lisent pas. La reconnaissance vocale tourne entièrement sur l'ordinateur, sur la carte graphique : aucun son ne sort de la machine.

*Rotulus* : en latin, le rouleau de parchemin déroulé de haut en bas pour la lecture, ancêtre du mot « rôle ».

![Rotulus pendant une lecture : la ligne en cours est éclairée, les lignes lues sont grisées, la réplique d'une autre voix est mise à part](docs/captures/lecture.png)

<!-- Lien permanent vers la dernière version : chaque publication doit joindre ce fichier, avec ce nom exact (Rotulus-Setup.exe). -->

## Télécharger

**Windows 10 et 11** (64 bits) :

- **[Télécharger l'installateur pour Windows](https://github.com/venaciteam/rotulus/releases/latest/download/Rotulus-Setup.exe)** : il s'installe sans droits administrateur.

**Pour suivre la voix**, il faut une carte graphique **NVIDIA RTX 30 ou plus récente** (voir [Ce qu'il faut](#ce-quil-faut)). Sans elle, le prompteur marche à la main : flèches, clic, molette.

Rotulus n'est pas signé : le message de Windows au premier lancement et les étapes sont dans [Installation](#installation). Toutes les versions : [publications](../../releases).

| Plein écran | Autres voix | Premier lancement |
| --- | --- | --- |
| ![Rotulus en plein écran, texte agrandi, sans barre d'outils](docs/captures/plein-ecran.png) | ![Fenêtre « Autres voix » : un nom déjà ajouté, et une étiquette trouvée dans le script, à ajouter d'un clic](docs/captures/voix.png) | ![Fenêtre de préparation : bibliothèques NVIDIA et modèle de reconnaissance à télécharger une seule fois](docs/captures/premier-lancement.png) |

## Ce que fait Rotulus

- **Suivi de la voix** : la ligne en cours s'éclaire sur la ligne de lecture, et passe à la suivante un peu avant la fin pour compenser le court retard de la reconnaissance (environ 0,7 s).
- **Reprises et sauts** : une phrase recommencée fait revenir le texte en arrière ; un passage sauté le fait avancer. Un mot mal reconnu ne fait pas perdre la place.
- **Nombres** : ceux écrits en chiffres sont reconnus quand ils sont dits en toutes lettres (« 2022 », « 89,99 $ », « 40 % »).
- **Scripts Markdown** : titres, gras et italique s'affichent sans leurs symboles. Commentaires, légendes et sources sont masqués ([détail](#scripts-reconnus)).
- **Enregistrement à plusieurs** : les répliques des autres voix sont mises à part et jamais attendues. Leurs noms se choisissent avec le bouton « Noms des voix… ».
- **Fichier suivi** : un script modifié dans un autre logiciel est rechargé tout seul. Le dernier script ouvert et la position dans chaque script sont retenus.
- **Affichage réglable** : taille du texte, largeur de la colonne, hauteur de la ligne de lecture, plein écran.
- **Rien ne part** : ni compte, ni serveur, ni abonnement.

## Ce qu'il faut

- Une carte graphique **NVIDIA RTX 30 ou plus récente** (RTX 40, RTX 50…), avec un pilote récent (576 ou plus). Les cartes plus anciennes (RTX 20, GTX 16 et avant) ne savent pas faire le calcul du modèle ; Rotulus le signale.
- Un micro.
- Environ 3 Go à télécharger, une seule fois. Rotulus le propose au premier lancement :

| Élément | Taille | Source |
| --- | --- | --- |
| Bibliothèques de calcul NVIDIA (cuBLAS, cuRAND, CUDA 12.9.1) | 618 Mo | site de NVIDIA, empreintes vérifiées |
| Modèle de reconnaissance vocale Kyutai STT 1B (français et anglais) | 2,4 Go | Hugging Face |

Ensuite, plus besoin de connexion.

## Prise en main

1. Ouvrir un script `.md` : bouton « Ouvrir un script… », `Ctrl+O`, ou glisser le fichier sur la fenêtre. Pour essayer : [docs/exemple.md](docs/exemple.md).
2. Choisir le micro dans la liste en haut à gauche.
3. `Espace` (ou « Suivre ma voix ») et lire.

| Action | Raccourci |
| --- | --- |
| Suivre la voix / mettre en pause | `Espace` |
| Mot suivant / précédent | `→` / `←` (`Ctrl` : 5 mots) |
| Paragraphe suivant / précédent | `↓` / `↑` |
| Partie suivante / précédente (titres) | `Page suiv.` / `Page préc.` |
| Début / fin | `Début` / `Fin` |
| Se placer sur un mot | clic |
| Regarder plus loin sans perdre sa place | molette |
| Taille du texte | `Ctrl` + `+` / `-` / `0`, ou `Ctrl` + molette |
| Recharger le script | `F5` |
| Plein écran | `F11` (`Échap` pour sortir) |

## Scripts reconnus

Rotulus lit les fichiers Markdown, y compris ceux d'Obsidian. Ce qui ne se dit pas est retiré ou affiché à part, et jamais attendu par le suivi.

| Dans le script | À l'écran |
| --- | --- |
| propriétés (front matter), commentaires `%%…%%`, légendes `> [!…]`, tout ce qui suit la première ligne `---` ou un titre « Sources » | masqué |
| `==surlignage==`, balises HTML | le texte seul, sans la marque |
| `**[À L'ÉCRAN]** …` | encadré « À l'écran » |
| `**[VOIX 2]** …`, `**[VOIX 3]** …`, ou un nom ajouté avec « Noms des voix… » (`**[CAMILLE]** …`) | réplique d'une autre voix ; la case « Suivre aussi les autres voix » la fait suivre quand même |
| une autre étiquette, `**[MUSIQUE]** …` | note grisée |
| `_(didascalie)_` | en petit |

La fenêtre « Noms des voix… » propose d'elle-même les étiquettes trouvées dans le script ouvert. Les majuscules ne comptent pas.

## Installation

1. Télécharger [`Rotulus-Setup.exe`](https://github.com/venaciteam/rotulus/releases/latest/download/Rotulus-Setup.exe) et le lancer : il s'installe pour l'utilisateur courant, sans droits administrateur.
2. Au premier lancement, Rotulus propose de télécharger ce qui lui manque pour suivre la voix. « Plus tard » permet de s'en servir à la main en attendant.

> [!NOTE]
> Rotulus n'est pas signé numériquement. Windows peut afficher « Windows a protégé votre ordinateur » : cliquer sur « Informations complémentaires », puis « Exécuter quand même ».

## Mises à jour

Au démarrage, Rotulus regarde s'il existe une nouvelle version et le signale par une ligne en bas de la fenêtre. Rien n'est téléchargé sans un clic sur « Télécharger ». La nouvelle version s'installe ensuite à la fermeture de Rotulus, ou tout de suite avec « Redémarrer maintenant ». Les réglages et les positions de lecture sont conservés.

## Désinstallation

Paramètres › Applications › Rotulus › Désinstaller. Les éléments téléchargés au premier lancement restent en place ; ils se suppriment à la main :

- bibliothèques NVIDIA : `%LOCALAPPDATA%\Rotulus` ;
- modèle de reconnaissance : dossier `models--kyutai--stt-1b-en_fr-candle` du cache Hugging Face (`%USERPROFILE%\.cache\huggingface\hub`, ou `hub` dans le dossier désigné par `HF_HOME`) ;
- réglages : `%APPDATA%\Rotulus`.

Les scripts ne sont jamais touchés : Rotulus ne fait que les lire.

## Confidentialité

Rotulus ne collecte rien et n'envoie rien. Le son du micro est traité sur l'ordinateur et n'est pas enregistré. Rotulus ne se connecte à Internet que pour les téléchargements du premier lancement (NVIDIA, Hugging Face) et pour chercher les nouvelles versions sur GitHub. Un journal technique, sans les mots entendus, reste dans `%LOCALAPPDATA%\Rotulus\rotulus.log`.

## Signaler un problème

Les bugs et les idées sont les bienvenus dans les [issues](../../issues) du dépôt (un compte GitHub est nécessaire, et une issue est publique). Indiquer la version de Rotulus, la carte graphique et son pilote, et, si possible, joindre un petit script qui reproduit le problème.

Sans compte GitHub, ou pour un message privé : contact@vena.city.

## Pour développer

Prérequis : [Rust](https://rustup.rs), Visual Studio Build Tools (C++), CUDA Toolkit 12.9 (sans son pilote si le pilote installé est plus récent), CMake.

```powershell
.\build-cuda.cmd          # target\release\rotulus.exe
.\build-cuda.cmd tests    # tests, sans CUDA
```

`cudart64_12.dll` est copiée à côté du programme : elle est chargée dès le démarrage et doit être livrée avec lui. Les autres bibliothèques CUDA sont chargées à la demande et téléchargées au premier lancement. Les noyaux de calcul visent la génération 8.0 (`CUDA_COMPUTE_CAP=80`), donc toutes les cartes depuis les RTX 30. Après un changement de cette valeur, `cargo clean -p candle-kernels --release` pour les recompiler.

| Fichier | Contenu |
| --- | --- |
| `src/app.rs` | la fenêtre : affichage du script, réglages, raccourcis |
| `src/script.rs` | tri du script : ce qui se dit, ce qui s'affiche, ce qui disparaît |
| `src/tracker.rs`, `src/numbers.rs` | alignement des mots entendus sur le script, nombres dits en toutes lettres |
| `src/asr.rs` | micro et reconnaissance vocale |
| `src/deps.rs` | téléchargements du premier lancement, détection de la carte |
| `src/ecrans.rs` | passage d'un écran à l'autre quand leurs zooms diffèrent (contournement d'un bug de winit) |
| `src/maj.rs` | mises à jour |
| `assets/logo/` | l'icône et le script qui la dessine |
| `scripts/publier.ps1` | fabrique et publie une version |

Sans fenêtre, pour les essais :

| Commande | Rôle |
| --- | --- |
| `rotulus.exe --analyse script.md` | montre comment le script est découpé (ce qui est dit, retiré, mis à part) |
| `rotulus.exe --suivi script.md audio.wav [secondes]` | rejoue un enregistrement et montre le suivi, les retours en arrière et le délai |
| `rotulus.exe --preparer` | télécharge ce qui manque |

Publier une version : changer la version dans `Cargo.toml`, écrire `notes\vX.Y.Z.md`, commit et push sur `main`, puis `.\scripts\publier.ps1 -Essai` (fabrique sans rien envoyer) et `.\scripts\publier.ps1`. L'installateur est fait avec [Velopack](https://velopack.io).

## Licence

Rotulus est un logiciel libre et gratuit, sous licence [GPL v3 ou ultérieure](LICENSE), avec une [exception](EXCEPTION.md) pour les bibliothèques de calcul de NVIDIA, qui ne sont pas libres. © 2026 Venacity

Il s'appuie sur :

- [Kyutai STT](https://huggingface.co/kyutai/stt-1b-en_fr-candle) pour la reconnaissance vocale (modèle sous licence CC-BY 4.0), avec les bibliothèques `moshi` et [candle](https://github.com/huggingface/candle) ;
- CUDA de NVIDIA pour le calcul sur la carte graphique ;
- [egui](https://github.com/emilk/egui) pour l'interface.
