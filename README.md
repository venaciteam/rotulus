<p align="center">
  <img src="assets/logo/rotulus-512.png" alt="Logo de Rotulus" width="112">
</p>

<h1 align="center">Rotulus</h1>

<p align="center">
  <strong>Le prompteur qui suit la voix.</strong><br>
  Windows, en français, sans connexion
</p>

<p align="center">
  <a href="https://rotulus.vena.city"><strong>rotulus.vena.city</strong></a>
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
- **De simples fichiers texte** : un `.txt` écrit avec le Bloc-notes, ou un `.md` d'Obsidian et des autres éditeurs Markdown. Titres, gras et italique s'affichent sans leurs symboles ; commentaires, encadrés et sources sont masqués ([premier script](#écrire-son-premier-script), [détail](#scripts-reconnus)).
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

1. Ouvrir un script, `.md` ou `.txt` : bouton « Ouvrir un script… », `Ctrl+O`, ou glisser le fichier sur la fenêtre. Pas encore de script ? Voir [Écrire son premier script](#écrire-son-premier-script).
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

## Écrire son premier script

Un script est un simple fichier texte. Le Bloc-notes de Windows suffit, et un texte sans aucun signe particulier se lit déjà très bien.

Quelques signes permettent d'aller plus loin : un titre, une note qui reste cachée, la réplique d'une autre personne. Cette façon d'écrire s'appelle le Markdown : c'est pourquoi le nom de certains fichiers finit par `.md`. Rotulus ouvre les deux, `.txt` et `.md`.

1. Au premier lancement, cliquer sur « Créer un script d'exemple… » et choisir où l'enregistrer. Si la fenêtre « Préparer le suivi à la voix » est devant, la fermer d'abord : un téléchargement commencé continue. Si un script est déjà ouvert : copier l'exemple ci-dessous dans le Bloc-notes, l'enregistrer, puis l'ouvrir avec « Ouvrir un script… ».
2. Double-cliquer sur ce même fichier, dans son dossier : il s'ouvre dans le Bloc-notes. Placer les deux fenêtres côte à côte.
3. Changer une phrase, puis enregistrer avec `Ctrl+S` : Rotulus se met à jour tout seul.

Les signes se tapent au clavier, sans les boutons « Gras » ou « Titres » du Bloc-notes : ils font une mise en forme à lui, qui se perd dans un `.txt`.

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

Rotulus ne collecte rien et n'envoie rien. Le son du micro est traité sur l'ordinateur et n'est pas enregistré. Le micro n'est ouvert que pendant le suivi : la pause le ferme. Rotulus ne se connecte à Internet que pour les téléchargements du premier lancement (NVIDIA, Hugging Face) et pour chercher les nouvelles versions sur GitHub. Un journal technique, sans les mots entendus, reste dans `%LOCALAPPDATA%\Rotulus\rotulus.log`.

## Signaler un problème

Les bugs et les idées sont les bienvenus sur la [page des signalements](../../issues) (« Issues ») : un compte GitHub est nécessaire, et un signalement est public. Indiquer la version de Rotulus (dans Paramètres › Applications), la carte graphique et son pilote, et, si possible, joindre un petit script qui reproduit le problème.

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
| `src/glide.rs` | mouvement du texte à chaque changement de ligne |
| `src/ecrans.rs` | passage d'un écran à l'autre quand leurs zooms diffèrent (contournement d'un bug de winit) |
| `src/clavier.rs` | touches tapées quand la fenêtre a perdu le clavier (évite un son d'erreur de Windows) |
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
