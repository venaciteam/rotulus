<p align="center">
  <img src="assets/logo/rotulus-512.png" alt="Logo de Rotulus" width="112">
</p>

<h1 align="center">Rotulus</h1>

<p align="center">
  <strong>Le prompteur qui suit la voix.</strong><br>
  Windows et Mac, en français, sans connexion
</p>

<p align="center">
  <a href="https://rotulus.vena.city"><strong>rotulus.vena.city</strong></a>
</p>

Le texte défile tout seul au rythme de la lecture, revient en arrière quand une phrase est reprise et saute les passages qui ne se lisent pas. La reconnaissance vocale tourne entièrement sur l'ordinateur : aucun son ne sort de la machine.

*Rotulus* : en latin, le rouleau de parchemin déroulé de haut en bas pour la lecture, ancêtre du mot « rôle ».

![Rotulus pendant une lecture : la ligne en cours est éclairée, les lignes lues sont grisées, la réplique d'une autre voix est mise à part](docs/captures/lecture.png)

<!-- Liens permanents vers la dernière version : chaque publication doit joindre ces fichiers, avec ces noms exacts (Rotulus-Setup.exe, Rotulus-macOS.dmg). -->

## Télécharger

**Windows 10** (mise à jour de mai 2020 ou plus récente) **et 11**, 64 bits :

- **[Télécharger l'installateur pour Windows](https://github.com/venaciteam/rotulus/releases/latest/download/Rotulus-Setup.exe)** : il s'installe sans droits administrateur. **Pour suivre la voix**, il faut une carte graphique **NVIDIA RTX 30 ou plus récente** (voir [Ce qu'il faut](#ce-quil-faut)). Sans elle, le prompteur marche à la main : flèches, clic, molette.

**Mac avec puce Apple** (M1 et plus récent, macOS 14 ou plus récent) :

- **[Télécharger Rotulus pour Mac](https://github.com/venaciteam/rotulus/releases/latest/download/Rotulus-macOS.dmg)** : ouvrir le `.dmg` et glisser Rotulus dans **Applications**.

Rotulus n'est pas signé : le message du système au premier lancement et les étapes sont dans [Installation](#installation). Toutes les versions : [publications](../../releases).

| Plein écran | Autres voix | Premier lancement |
| --- | --- | --- |
| ![Rotulus en plein écran, texte agrandi, sans barre d'outils](docs/captures/plein-ecran.png) | ![Fenêtre « Autres voix » : un nom déjà ajouté, et une étiquette trouvée dans le script, à ajouter d'un clic](docs/captures/voix.png) | ![Fenêtre de préparation : bibliothèques NVIDIA et modèle de reconnaissance à télécharger une seule fois](docs/captures/premier-lancement.png) |

Captures faites sous Windows. Sur Mac, la fenêtre est la même, avec la police du système.

## Ce que fait Rotulus

- **Suivi de la voix** : la ligne en cours s'éclaire sur la ligne de lecture, et passe à la suivante un peu avant la fin pour compenser le court retard de la reconnaissance (environ 0,7 s).
- **Reprises et sauts** : une phrase recommencée fait revenir le texte en arrière ; un passage sauté le fait avancer. Un mot mal reconnu ne fait pas perdre la place.
- **Nombres** : ceux écrits en chiffres sont reconnus quand ils sont dits en toutes lettres (« 2022 », « 89,99 $ », « 40 % »).
- **De simples fichiers texte** : un `.txt` écrit avec le Bloc-notes ou TextEdit, ou un `.md` d'Obsidian et des autres éditeurs Markdown. Titres, gras et italique s'affichent sans leurs symboles ; commentaires, encadrés et sources sont masqués ([premier script](#écrire-son-premier-script), [détail](#scripts-reconnus)).
- **Enregistrement à plusieurs** : les répliques des autres voix sont mises à part et jamais attendues. Leurs noms se choisissent avec le bouton « Noms des voix… ».
- **Fichier suivi** : un script modifié dans un autre logiciel est rechargé tout seul. Le dernier script ouvert et la position dans chaque script sont retenus.
- **Affichage réglable** : taille du texte, largeur de la colonne, hauteur de la ligne de lecture, plein écran.
- **Rien ne part** : ni compte, ni serveur, ni abonnement.

## Ce qu'il faut

- **Sous Windows**, une carte graphique **NVIDIA RTX 30 ou plus récente** (RTX 40, RTX 50…), avec un pilote récent (576 ou plus). Les cartes plus anciennes (RTX 20, GTX 16 et avant) ne savent pas faire le calcul du modèle ; Rotulus le signale.
- **Sur Mac**, une puce Apple : un MacBook Air M1 avec 8 Go de mémoire suffit. Les Mac à processeur Intel ne sont pas pris en charge.
- Un micro.
- De quoi suivre la voix, à télécharger une seule fois. Rotulus le propose au premier lancement :

| Élément | Taille | Source | Système |
| --- | --- | --- | --- |
| Bibliothèques de calcul NVIDIA (cuBLAS, cuRAND, CUDA 12.9.1) | 618 Mo | site de NVIDIA, empreintes vérifiées | Windows |
| Modèle de reconnaissance vocale Kyutai STT 1B (français et anglais) | 2,4 Go | Hugging Face | Windows et Mac |

Sur Mac, Rotulus prépare ensuite une version allégée du modèle, plus rapide, et supprime celle d'origine : 1,6 Go restent sur le disque. Il faut un peu plus de 4 Go libres pendant cette préparation.

Ensuite, plus besoin de connexion.

## Prise en main

1. Ouvrir un script, `.md` ou `.txt` : bouton « Ouvrir un script… », `Ctrl+O` (`⌘O` sur Mac), ou glisser le fichier sur la fenêtre. Pas encore de script ? Voir [Écrire son premier script](#écrire-son-premier-script).
2. Choisir le micro dans la liste en haut à gauche.
3. `Espace` (ou « Suivre ma voix ») et lire. Sur Mac, macOS demande la première fois d'autoriser le micro.

| Action | Windows | Mac |
| --- | --- | --- |
| Suivre la voix / mettre en pause | `Espace` | `Espace` |
| Mot suivant / précédent | `→` / `←` (`Ctrl` : 5 mots) | `→` / `←` (`⌘` : 5 mots) |
| Paragraphe suivant / précédent | `↓` / `↑` | `↓` / `↑` |
| Partie suivante / précédente (titres) | `Page suiv.` / `Page préc.` | `fn` + `↓` / `↑` |
| Début / fin | `Début` / `Fin` | `fn` + `←` / `→` |
| Se placer sur un mot | clic | clic |
| Regarder plus loin sans perdre sa place | molette | défilement |
| Taille du texte | `Ctrl` + `+` / `-` / `0`, ou `Ctrl` + molette | `⌘` + `+` / `-` / `0` |
| Recharger le script | `F5` | `fn` + `F5` |
| Plein écran | `F11` (`Échap` pour sortir) | `⌃⌘F` (`Échap` pour sortir) |

L'écran reste allumé tant que Rotulus suit la voix.

## Écrire son premier script

Un script est un simple fichier texte. Le Bloc-notes de Windows suffit, comme TextEdit sur Mac, et un texte sans aucun signe particulier se lit déjà très bien.

Quelques signes permettent d'aller plus loin : un titre, une note qui reste cachée, la réplique d'une autre personne. Cette façon d'écrire s'appelle le Markdown : c'est pourquoi le nom de certains fichiers finit par `.md`. Rotulus ouvre les deux, `.txt` et `.md`.

1. Au premier lancement, cliquer sur « Créer un script d'exemple… » et choisir où l'enregistrer. Si la fenêtre « Préparer le suivi à la voix » est devant, la fermer d'abord : un téléchargement commencé continue. Si un script est déjà ouvert : copier l'exemple ci-dessous dans le Bloc-notes ou TextEdit, l'enregistrer, puis l'ouvrir avec « Ouvrir un script… ».
2. Double-cliquer sur ce même fichier, dans son dossier : il s'ouvre dans le Bloc-notes, ou dans TextEdit sur Mac. Placer les deux fenêtres côte à côte.
3. Changer une phrase, puis enregistrer avec `Ctrl+S` (`⌘S` sur Mac) : Rotulus se met à jour tout seul.

Les signes se tapent au clavier, sans les boutons « Gras » ou « Titres » du Bloc-notes : ils font une mise en forme à lui, qui se perd dans un `.txt`.

**Avec TextEdit**, un nouveau document n'est pas un simple texte : choisir d'abord **Format** › **Convertir au format Texte**, sinon le fichier s'enregistre en `.rtf`, que Rotulus n'ouvre pas.

```text
# Mon premier script

Bonjour et bienvenue. Cette phrase se lit à voix haute.

Un retour à la ligne change de paragraphe. Un mot entre doubles étoiles s'affiche en **gras**.

%% Une note pour soi : elle n'apparaît jamais à l'écran. %%

**[À L'ÉCRAN]** Titre de la vidéo

# À deux voix

**[CAMILLE]** _(avec le sourire)_ Cette réplique est lue par Camille.

**[CAMILLE]** Son nom revient au début de chaque paragraphe.

Et la lecture reprend ici, sans rien devant : ce texte est le vôtre.

---

Tout ce qui suit cette ligne de trois tirets reste masqué : sources, idées, brouillon.
```

![Le script d'exemple dans Rotulus : les signes ont disparu, le titre de la vidéo est encadré, la note est masquée](docs/captures/premier-script.png)

| Pour… | Écrire |
| --- | --- |
| commencer un nouveau paragraphe | un retour à la ligne ; une ligne vide en plus ne change rien, mais le fichier se relit mieux |
| donner un titre à une partie | `# Titre`, avec une espace après le `#` |
| mettre un mot en gras | `**mot**`, deux étoiles de chaque côté |
| noter une intention de jeu, affichée en petit | `_(avec le sourire)_` |
| garder une note pour soi, masquée | `%% note %%` |
| rappeler ce qui s'affiche dans la vidéo | `**[À L'ÉCRAN]** Titre de la vidéo` |
| donner la parole à une autre personne | `**[CAMILLE]** Bonjour !` |

### À plusieurs : « Noms des voix… »

Quand une autre personne lit une partie du script, Rotulus met ses répliques à part et ne les attend pas.

1. **Dans le script**, écrire son nom devant sa réplique, entre crochets et doubles étoiles : `**[CAMILLE]** Bonjour !` Le remettre après chaque retour à la ligne.
2. **Ouvrir le script dans Rotulus.** Ce nom ne lui dit encore rien : la réplique s'affiche en petit et en gris.
3. **Cliquer sur « Noms des voix… »**, puis sur « Ajouter « CAMILLE » ». Ses répliques passent en rose, en plus grand. Le nom est retenu pour tous les scripts suivants.

| Avant : le nom est proposé | Après : les répliques ont leur place |
| --- | --- |
| ![Fenêtre « Autres voix » : le bouton « Ajouter « CAMILLE » » ; derrière, les répliques de Camille en petit et en gris](docs/captures/nom-propose.png) | ![Les répliques de Camille en rose, en plus grand, sous son nom](docs/captures/nom-ajoute.png) |

`**[VOIX 2]**`, `**[VOIX 3]**`… sont reconnues sans rien ajouter. La case « Suivre aussi les autres voix » sert quand tout le monde parle dans le même micro : le texte attend alors aussi les répliques des autres.

### En cas de surprise

| Ce qui se passe | Pourquoi | Que faire |
| --- | --- | --- |
| La fin du script n'apparaît pas | Une ligne `---` masque tout ce qui la suit : c'est la place des sources et des brouillons | Séparer les parties par un titre, `# Titre` |
| Le texte attend une réplique de l'autre personne | Un nom ne vaut que jusqu'au prochain retour à la ligne | Remettre `**[CAMILLE]**` au début de la ligne suivante |
| Il attend toutes les répliques des autres | La case « Suivre aussi les autres voix » est cochée | La décocher |
| Son propre texte s'affiche en gris ou en rose, et le suivi ne l'attend pas | Il commence par un nom, comme `**[CAMILLE]**` ou `**[VOIX 1]**` | Retirer ce nom : le texte de la personne au prompteur s'écrit sans rien devant |
| `[CAMILLE]` s'affiche comme du texte à lire | Il manque les étoiles | Écrire `**[CAMILLE]**` |
| Les étoiles et les `#` s'affichent à l'écran | Après un clic sur ses boutons de mise en forme, le Bloc-notes a enregistré en Markdown, et ajouté un `\` devant chaque signe | Retirer ces `\`. La fois suivante, choisir l'enregistrement en fichier texte |
| Sur Mac, ce qui suit la ligne `---` s'affiche au lieu d'être masqué | TextEdit a pu remplacer les trois tirets par un trait plus long | Décocher **Édition** › **Substitutions** › **Tirets intelligents**, puis retaper les trois tirets |

## Scripts reconnus

Le détail, pour les fichiers `.md` et `.txt`, y compris ceux d'Obsidian. Ce qui ne se dit pas est retiré ou affiché à part, et jamais attendu par le suivi.

| Dans le script | À l'écran |
| --- | --- |
| commentaires `%%…%%`, encadrés d'Obsidian `> [!…]`, tout ce qui suit la première ligne `---` ou un titre `# Sources` | masqué |
| propriétés d'Obsidian : le bloc entre deux lignes `---`, tout en haut du fichier | masqué, sans masquer la suite |
| `==surlignage==`, balises HTML (`<mark>`), listes (`- ` ou `1. ` en début de ligne) | le texte seul, sans la marque |
| `**[À L'ÉCRAN]** …`, avec ou sans accents et majuscules | encadré « À l'écran » |
| `**[VOIX 2]** …`, `**[VOIX 3]** …`, ou un nom ajouté avec « Noms des voix… » (`**[CAMILLE]** …`) | réplique d'une autre voix ; la case « Suivre aussi les autres voix » la fait suivre quand même |
| une autre étiquette, `**[MUSIQUE]** …` | note grisée |
| `_(didascalie)_` | en petit |

La fenêtre « Noms des voix… » propose d'elle-même les étiquettes trouvées dans le script ouvert. Les majuscules ne comptent pas.

## Installation

### Windows

1. Télécharger [`Rotulus-Setup.exe`](https://github.com/venaciteam/rotulus/releases/latest/download/Rotulus-Setup.exe) et le lancer : il s'installe pour l'utilisateur courant, sans droits administrateur.
2. Au premier lancement, Rotulus propose de télécharger ce qui lui manque pour suivre la voix. « Plus tard » permet de s'en servir à la main en attendant.

> [!NOTE]
> Rotulus n'est pas signé numériquement. Windows peut afficher « Windows a protégé votre ordinateur » : cliquer sur « Informations complémentaires », puis « Exécuter quand même ».

### Mac

1. Télécharger [`Rotulus-macOS.dmg`](https://github.com/venaciteam/rotulus/releases/latest/download/Rotulus-macOS.dmg), l'ouvrir et glisser Rotulus dans **Applications**.
2. Au premier lancement, macOS bloque Rotulus, qui n'a pas d'identité de développeur Apple :
   - **macOS 15 (Sequoia) et suivants** : ouvrir Rotulus une fois (macOS refuse, cliquer sur **Terminé**), puis **Réglages Système** › **Confidentialité et sécurité** › tout en bas, **Ouvrir quand même**, et confirmer.
   - **macOS 14 (Sonoma)** : clic droit sur Rotulus › **Ouvrir**, puis **Ouvrir** dans l'avertissement.
   - Dans tous les cas, le Terminal fait la même chose : `xattr -dr com.apple.quarantine /Applications/Rotulus.app`

   Ensuite Rotulus s'ouvre normalement.
3. Rotulus propose de télécharger ce qui lui manque pour suivre la voix. « Plus tard » permet de s'en servir à la main en attendant.
4. Au premier suivi, autoriser le micro quand macOS le demande. En cas de refus : **Réglages Système** › **Confidentialité et sécurité** › **Microphone**.

## Mises à jour

Au démarrage, Rotulus regarde s'il existe une nouvelle version et le signale par une ligne en bas de la fenêtre. Rien n'est téléchargé sans un clic sur « Télécharger ». La nouvelle version s'installe ensuite à la fermeture de Rotulus, ou tout de suite avec « Redémarrer maintenant ». Les réglages et les positions de lecture sont conservés.

Le bouton « Rechercher une mise à jour » vérifie tout de suite. La version installée est écrite à côté.

Sur Mac, Rotulus doit être rangé dans **Applications** pour se mettre à jour, et macOS peut redemander l'accès au micro après une nouvelle version.

## Désinstallation

### Windows

Paramètres › Applications › Rotulus › Désinstaller. Les éléments téléchargés au premier lancement restent en place ; ils se suppriment à la main :

- bibliothèques NVIDIA : `%LOCALAPPDATA%\Rotulus` ;
- modèle de reconnaissance : dossier `models--kyutai--stt-1b-en_fr-candle` du cache Hugging Face (`%USERPROFILE%\.cache\huggingface\hub`, ou `hub` dans le dossier désigné par `HF_HOME`) ;
- réglages : `%APPDATA%\Rotulus`.

### Mac

Quitter Rotulus, puis le glisser d'**Applications** à la corbeille. Deux dossiers restent en place ; ils se suppriment à la main (Finder › **Aller** › **Aller au dossier…**) :

- modèle de reconnaissance et réglages : `~/Library/Application Support/Rotulus` ;
- journal : `~/Library/Logs/Rotulus`.

Un modèle déjà présent dans le cache Hugging Face (`~/.cache/huggingface`) est utilisé tel quel : Rotulus ne le supprime jamais.

Sur les deux systèmes, les scripts ne sont jamais touchés : Rotulus ne fait que les lire.

## Confidentialité

Rotulus ne collecte rien et n'envoie rien. Le son du micro est traité sur l'ordinateur et n'est pas enregistré. Le micro n'est ouvert que pendant le suivi : la pause le ferme. Rotulus ne se connecte à Internet que pour les téléchargements du premier lancement (Hugging Face, et NVIDIA sous Windows) et pour chercher les nouvelles versions sur GitHub. Un journal technique, sans les mots entendus, reste sur l'ordinateur : `%LOCALAPPDATA%\Rotulus\rotulus.log` sous Windows, `~/Library/Logs/Rotulus/rotulus.log` sur Mac.

## Signaler un problème

Les bugs et les idées sont les bienvenus sur la [page des signalements](../../issues) (« Issues ») : un compte GitHub est nécessaire, et un signalement est public. Indiquer la version de Rotulus (écrite en haut de la fenêtre, à côté de « Rechercher une mise à jour »), la carte graphique et son pilote ou le modèle du Mac, et, si possible, joindre un petit script qui reproduit le problème.

Sans compte GitHub, ou pour un message privé : contact@vena.city.

## Pour développer

### Windows

Prérequis : [Rust](https://rustup.rs), Visual Studio Build Tools (C++), CUDA Toolkit 12.9 (sans son pilote si le pilote installé est plus récent), CMake.

```powershell
.\build-cuda.cmd          # target\release\rotulus.exe
.\build-cuda.cmd tests    # tests, sans CUDA
```

`cudart64_12.dll` est copiée à côté du programme : elle est chargée dès le démarrage et doit être livrée avec lui. Les autres bibliothèques CUDA sont chargées à la demande et téléchargées au premier lancement. Les noyaux de calcul visent la génération 8.0 (`CUDA_COMPUTE_CAP=80`), donc toutes les cartes depuis les RTX 30. Après un changement de cette valeur, `cargo clean -p candle-kernels --release` pour les recompiler.

### Mac

Prérequis : un Mac à puce Apple, [Rust](https://rustup.rs), CMake et les outils de développement d'Apple.

```bash
scripts/app-mac.sh                 # tests, puis Rotulus.app
cargo test --no-default-features   # tests seuls
```

`Rotulus.app` arrive dans `~/Library/Caches/venacity-build/rotulus/dist` (ou dans le dossier désigné par `ROTULUS_BUILD_DIR`). La signature est ad hoc. Le calcul passe par Metal ; `--no-default-features` retire CUDA, activé par défaut.

### Le code

| Fichier | Contenu |
| --- | --- |
| `src/app.rs` | la fenêtre : affichage du script, réglages, raccourcis |
| `src/script.rs` | tri du script : ce qui se dit, ce qui s'affiche, ce qui disparaît |
| `src/tracker.rs`, `src/numbers.rs` | alignement des mots entendus sur le script, nombres dits en toutes lettres |
| `src/asr.rs` | micro et reconnaissance vocale |
| `src/deps.rs` | téléchargements du premier lancement, détection de la carte |
| `src/leger.rs` | Mac : version allégée du modèle, préparée au premier lancement |
| `src/mac.rs` | Mac : autorisation du micro, écran allumé, dossiers, menu |
| `src/glide.rs` | mouvement du texte à chaque changement de ligne |
| `src/ecrans.rs` | Windows : passage d'un écran à l'autre quand leurs zooms diffèrent (contournement d'un bug de winit) |
| `src/clavier.rs` | Windows : touches tapées quand la fenêtre a perdu le clavier (évite un son d'erreur de Windows) |
| `src/veille.rs` | Windows : écran gardé allumé pendant le suivi |
| `src/maj.rs`, `src/maj_mac.rs` | mises à jour, sous Windows et sur Mac |
| `assets/logo/` | l'icône et le script qui la dessine |
| `assets/mac/Info.plist` | identité de l'application Mac |
| `scripts/` | fabrication sur Mac, publication depuis le PC et le Mac |

Sans fenêtre, pour les essais (sur Mac, le programme est `Rotulus.app/Contents/MacOS/Rotulus`) :

| Commande | Rôle |
| --- | --- |
| `rotulus.exe --analyse script.md` | montre comment le script est découpé (ce qui est dit, retiré, mis à part) |
| `rotulus.exe --suivi script.md audio.wav [secondes]` | rejoue un enregistrement et montre le suivi, les retours en arrière et le délai |
| `rotulus.exe --preparer` | télécharge ce qui manque |

Publier une version : changer la version dans `Cargo.toml`, écrire `notes\vX.Y.Z.md`, commit et push sur `main`. Le PC passe d'abord : `.\scripts\publier.ps1` crée la version en brouillon. Le Mac ensuite, sur le même commit : `scripts/publier.sh` ajoute ses fichiers et publie. `-Essai` et `--essai` fabriquent sans rien envoyer. L'installateur de Windows est fait avec [Velopack](https://velopack.io).

## Licence

Rotulus est un logiciel libre et gratuit, sous licence [GPL v3 ou ultérieure](LICENSE), avec une [exception](EXCEPTION.md) pour les bibliothèques de calcul de NVIDIA, qui ne sont pas libres. © 2026 Venacity

Il s'appuie sur :

- [Kyutai STT](https://huggingface.co/kyutai/stt-1b-en_fr-candle) pour la reconnaissance vocale (modèle sous licence CC-BY 4.0), avec les bibliothèques `moshi` et [candle](https://github.com/huggingface/candle) ;
- CUDA de NVIDIA (Windows) et Metal d'Apple (Mac) pour le calcul sur la carte graphique ;
- [egui](https://github.com/emilk/egui) pour l'interface.
