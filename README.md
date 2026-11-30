# Close Shade — a VectorCraft plug-in

[🇬🇧 English](#english) · [🇫🇷 Français](#français)

A free, open-source plug-in for [VectorCraft](https://getartcraft.com/apps/vectorcraft) that draws
the **close shade** of lettering and custom shapes the way sign painters and lettering artists have
always done it by hand: the sides of the letter, shown by an offset copy and clean faces connecting
the two — no 3D distortion, no warped letterforms. Made by [Club Lettreurs](https://www.clublettreurs.com).

<p align="center"><img src="images/04-v0.3.0.png" alt="ABC lettering with a close shade and a drop shadow, built entirely from separate, selectable faces" width="640"></p>

---

## English

### What is VectorCraft?

[VectorCraft](https://getartcraft.com/apps/vectorcraft) ([source](https://github.com/storytold/vectorcraft))
is a free, open-source, clean-room vector illustration app written in Rust, built as an alternative
to Adobe Illustrator: Pen and Direct Selection tools, Pathfinder, gradients, Live Blends, a
Perspective Grid, SVG/PDF/EPS import and export, and more — running natively on macOS, Windows,
Linux and the web. It also supports sandboxed **WebAssembly plug-ins**, which is what this project
builds.

### What does this plug-in do?

Close Shade draws the classic sign painter's close shade: the shade attached to the letter that
makes its sides visible. Pick an angle and a depth, and it offsets a copy of your selected
letterforms and builds the sides connecting the two as separate, selectable objects — each one its
own path, so you can select, recolour or delete any single face afterwards. Unlike a true 3D
effect, the face of the letter is never rotated or distorted: it stays exactly where you drew it.
At a diagonal angle, the sides are split in two tones, which reads as consistently lit instead of
one flat slab of colour.

<p align="center">
  <img src="images/plugin-v0.3.0.png" alt="The plug-in's parameter dialog" width="200">
  <img src="images/01.png" alt="The original selected letterforms" width="200">
  <img src="images/02.png" alt="The letterforms with their close shade" width="200">
  <img src="images/03.png" alt="The letterforms with their close shade and a drop shadow" width="200">
</p>

- **Angle** — the direction of the close shade, as a compass bearing: 0°/360° North (up), 90° East
  (right), 180° South (down), 270° West (left), clockwise. Default **225°**.
- **Depth** — how deep the close shade goes, in points. Default **40**.

- **Shade** — how far the sides are darkened from the letter's colour towards black, 0–100%.
  Default **55%**, well apart in value from the letter itself.
- **Shade Contrast** — at any angle that isn't a straight cardinal direction, only the two sides
  the shade actually reveals are drawn (e.g. South and West at 225°), and this sets them apart into
  two tones: one darker, one lighter, 0–100%. The darker one sits on the side nearest the drop
  shadow (the light comes from the opposite direction) — or, with no drop shadow, on the bottom,
  unless the shade points upward, in which case the side darkens instead. Default **30%**.
  - With a drop shadow, the two tones follow the light: on a curved letter ("O", "C", "S"...) the
    tone changes exactly where the shadow's outline touches the side, and wherever part of the
    letter stands between the light and a lit side (a "T"'s bar over its stem, a diagonal over the
    inside of an "A", a bowl over a counter...) it casts its shade across that side, drawn with
    straight lines on straight sides and curves on curved ones.
- **Optical Correction** / **Optical Amount** — a straight close shade looks thin on a diagonal that
  runs close to its angle and thick on one that runs across it (at 225°, the left leg of an "A" vs
  its right leg). This brings diagonals' apparent depth towards the stems', 0–100% (100%: the
  same). Stems, bars, serifs and curves keep their depth. Off by default.
- **Drop Shadow** — an optional drop shadow behind everything: the back of the close shade, offset
  again by its own angle and distance and merged into one shape. Overlapping letters merge
  seamlessly, and each letter's counter (the hole of an "O", "A", "B", "P"...) stays transparent.
  Off by default.
  - **Drop Shadow Angle** — compass bearing of the drop shadow. Default **115°**.
  - **Drop Shadow Distance** — how far it reaches, in points. Default **50**.

Curved letterforms are followed exactly, and several letters can be shaded together in one run:
later letters never cover an earlier letter's face, however the angle is set.

**Known limitations:**
- A handful of fonts draw their curves with unusual or poorly placed handles, which can still show
  a small artefact on a side in those spots.
- Complex shapes still have a few rough edges: at a sharp inside corner (where a leg meets a stem
  in an "R" or "K", or in some condensed or script letterforms) the sides can occasionally overlap
  in the wrong order.
- With the drop shadow on, a selection of about 60 curvy letters is the most the plug-in sandbox
  allows in one run (a word or two is what it's made for).

### Download

Grab the latest compiled plug-in here — no build tools needed:

**[⬇️ Download letter-extrude.wasm](https://github.com/clublettreurs/letter-extrude/releases/latest/download/letter-extrude.wasm)**
(always the latest release; see [all releases](https://github.com/clublettreurs/letter-extrude/releases) for older versions and notes)

### Install

1. Download `letter-extrude.wasm` (above).
2. In VectorCraft: **File › Open** the `.wasm` file, or set **Preferences › Performance & Storage ›
   Additional Plug-ins Folder** to a folder containing it (every `.wasm` there loads automatically).
3. Select one or more letterforms (paths or compound paths — convert type to outlines first), then
   run **Object › Plug-ins › Close Shade…**. A dialog with a live preview lets you adjust the
   parameters above before confirming.

> **VectorCraft v0.25 compatibility note:** v0.3.3 is the version to use with VectorCraft v0.25,
> whose new UI framework draws a slider beside every number field: the dialog no longer looks like
> the screenshot above. v0.3.3 makes every setting a whole number, so the sliders no longer show
> three decimals. In VectorCraft v0.25 the **Live Preview** may not show on the canvas while you
> adjust the sliders, even with **Preview** checked: the plug-in runs the preview correctly in
> VectorCraft v0.25's engine, so this comes from VectorCraft's interface. Adjust your settings, then
> click **OK** to generate the close shade.

### Build from source

```sh
rustup target add wasm32-unknown-unknown
git clone https://github.com/clublettreurs/letter-extrude.git
cd letter-extrude
sh build.sh   # → dist/letter-extrude.wasm
```

`cargo test` runs the plug-in's own unit tests natively (no `.wasm` build needed for that).

`build.sh` builds without WebAssembly SIMD, which VectorCraft's plug-in host refuses (`unexpected
SIMD opcode: 0xfd`). It also writes `dist/letter-extrude-live.wasm`, an experimental live-effect
build (**Effect › Plug-ins › Close Shade Live**) that is not part of the releases yet.

### Support

If this plug-in is useful to you, consider buying the club a coffee:

[![Buy Me a Coffee](assets/buymeacoffee-qr.png)](https://buymeacoffee.com/clublettreurs)

**[buymeacoffee.com/clublettreurs](https://buymeacoffee.com/clublettreurs)**

### License

MIT — see [LICENSE](LICENSE).

---

## Français

### Qu'est-ce que VectorCraft ?

[VectorCraft](https://getartcraft.com/apps/vectorcraft) ([code source](https://github.com/storytold/vectorcraft))
est un logiciel de dessin vectoriel gratuit et open-source, écrit en Rust, pensé comme une
alternative à Adobe Illustrator : plume et sélection directe, Pathfinder, dégradés, fondus
(« Live Blends »), grille de perspective, import/export SVG/PDF/EPS, etc. — disponible nativement
sur macOS, Windows, Linux et sur le web. Il prend aussi en charge des **plugins WebAssembly**
exécutés dans un bac à sable, ce qui est exactement ce que ce projet construit.

### Que fait ce plugin ?

Close Shade dessine l'ombre propre (le « close shade » des peintres en lettres) : l'ombre attachée à
la lettre, qui en montre les flancs. On choisit un angle et une profondeur, et le plugin décale une
copie des lettres sélectionnées et construit les flancs qui relient les deux comme des objets
séparés et sélectionnables — chacun est son propre chemin, qu'on peut sélectionner, recolorer ou
supprimer ensuite. Contrairement à un effet 3D, la face de la lettre n'est jamais tournée ni
déformée : elle reste exactement là où elle a été dessinée. À un angle diagonal, les flancs se
séparent en deux tons, éclairés de façon cohérente plutôt qu'en un seul aplat.

<p align="center">
  <img src="images/plugin-v0.3.0.png" alt="Le dialogue de paramètres du plugin" width="200">
  <img src="images/01.png" alt="Les lettres sélectionnées" width="200">
  <img src="images/02.png" alt="Les lettres avec leur ombre propre" width="200">
  <img src="images/03.png" alt="Les lettres avec leur ombre propre et une ombre portée" width="200">
</p>

- **Angle** — la direction de l'ombre propre, en cap de boussole : 0°/360° Nord (haut), 90° Est
  (droite), 180° Sud (bas), 270° Ouest (gauche), sens horaire. Par défaut **225°**.
- **Depth** (profondeur) — la profondeur de l'ombre propre, en points. Par défaut **40**.

- **Shade** (ombre) — à quel point les flancs sont assombris depuis la couleur de la lettre vers
  le noir, 0–100 %. Par défaut **55 %**, bien distinct en valeur de la lettre elle-même.
- **Shade Contrast** (contraste) — à tout angle qui n'est pas un cap cardinal, seuls les deux flancs
  que l'ombre révèle sont dessinés (par exemple Sud et Ouest à 225°), et ce réglage les sépare en
  deux tons : un plus sombre, un plus clair, 0–100 %. Le plus sombre est du côté le plus proche de
  l'ombre portée (la lumière vient du côté opposé) — ou, sans ombre portée, en bas, sauf si l'ombre
  pointe vers le haut, auquel cas c'est le flanc latéral qui s'assombrit. Par défaut **30 %**.
  - Avec une ombre portée, les deux tons suivent la lumière : sur une lettre courbe (« O », « C »,
    « S »...) le ton change exactement là où le contour de l'ombre touche le flanc, et partout où
    une partie de la lettre se trouve entre la lumière et un flanc clair (la barre d'un « T » au-dessus
    de son fût, une diagonale au-dessus de l'intérieur d'un « A », une panse au-dessus d'une
    contre-forme...), elle y projette son ombre, en lignes droites sur les flancs droits et en
    courbes sur les flancs courbes.
- **Optical Correction** / **Optical Amount** (correction optique) — une ombre propre droite paraît
  fine sur une diagonale proche de son angle et épaisse sur une diagonale qui le croise (à 225°, la
  jambe gauche d'un « A » face à sa jambe droite). Ce réglage ramène la profondeur apparente des
  diagonales vers celle des fûts, 0–100 % (100 % : la même). Fûts, barres, empattements et courbes
  gardent leur profondeur. Désactivée par défaut.
- **Drop Shadow** (ombre portée) — une ombre portée facultative derrière le tout : l'arrière de
  l'ombre propre, décalé à nouveau selon son propre angle et sa propre distance, fusionné en une
  seule forme. Les lettres qui se chevauchent fusionnent sans couture, et la contre-forme de chaque
  lettre (l'œil d'un « O », « A », « B », « P »...) reste transparente. Désactivée par défaut.
  - **Drop Shadow Angle** — cap de boussole de l'ombre portée. Par défaut **115°**.
  - **Drop Shadow Distance** — sa portée, en points. Par défaut **50**.

Les lettres courbes sont suivies exactement, et plusieurs lettres peuvent être ombrées en une seule
fois : une lettre suivante ne recouvre jamais la face d'une lettre précédente, quel que soit
l'angle.

**Limites connues :**
- Certaines fontes dessinent leurs courbes avec des poignées mal placées, ce qui peut encore laisser
  un petit défaut sur un flanc à cet endroit.
- Les formes complexes gardent quelques imperfections : sur un angle rentrant très marqué (là où une
  jambe rejoint le fût d'un « R » ou d'un « K », ou dans certaines lettres condensées ou scriptes),
  les flancs peuvent parfois se superposer dans le mauvais ordre.
- Avec l'ombre portée, une sélection d'environ 60 lettres courbes est le maximum que le bac à sable
  des plugins accepte en une fois (le plugin est fait pour un mot ou deux).

### Télécharger

Le plugin compilé, prêt à l'emploi — aucun outil de compilation nécessaire :

**[⬇️ Télécharger letter-extrude.wasm](https://github.com/clublettreurs/letter-extrude/releases/latest/download/letter-extrude.wasm)**
(toujours la dernière version ; voir [toutes les releases](https://github.com/clublettreurs/letter-extrude/releases) pour les versions précédentes et leurs notes)

### Installer

1. Téléchargez `letter-extrude.wasm` (ci-dessus).
2. Dans VectorCraft : **File › Open** le fichier `.wasm`, ou réglez **Preferences › Performance &
   Storage › Additional Plug-ins Folder** sur un dossier qui le contient (tout `.wasm` qui s'y
   trouve se charge automatiquement).
3. Sélectionnez une ou plusieurs lettres (chemins ou chemins composés — convertissez d'abord le
   texte en tracés), puis lancez **Object › Plug-ins › Close Shade…**. Un dialogue avec
   aperçu en direct permet d'ajuster les paramètres ci-dessus avant de valider.

> **Note de compatibilité VectorCraft v0.25 :** la v0.3.3 est la version à utiliser avec
> VectorCraft v0.25, dont le nouveau framework d'interface affiche un curseur à côté de chaque
> champ numérique : la fenêtre de paramètres ne ressemble plus à la capture ci-dessus. La v0.3.3
> passe tous les réglages en nombres entiers : les curseurs n'affichent plus trois décimales. Dans
> VectorCraft v0.25, l'**aperçu en direct** peut ne pas s'afficher sur le canevas pendant les
> réglages, même avec la case **Preview** cochée : le plugin exécute correctement l'aperçu dans le
> moteur de VectorCraft v0.25, le problème vient donc de l'interface de VectorCraft. Réglez vos
> paramètres, puis cliquez sur **OK** pour générer le rendu.

### Compiler depuis les sources

```sh
rustup target add wasm32-unknown-unknown
git clone https://github.com/clublettreurs/letter-extrude.git
cd letter-extrude
sh build.sh   # → dist/letter-extrude.wasm
```

`cargo test` lance les tests unitaires du plugin nativement (pas besoin de compiler le `.wasm` pour
ça).

`build.sh` compile sans SIMD WebAssembly, que l'hôte de plugins de VectorCraft refuse (`unexpected
SIMD opcode: 0xfd`). Il écrit aussi `dist/letter-extrude-live.wasm`, une version expérimentale en
effet dynamique (**Effect › Plug-ins › Close Shade Live**) qui ne fait pas encore partie des
releases.

### Soutenir le projet

Si ce plugin vous est utile, vous pouvez offrir un café au club :

[![Buy Me a Coffee](assets/buymeacoffee-qr.png)](https://buymeacoffee.com/clublettreurs)

**[buymeacoffee.com/clublettreurs](https://buymeacoffee.com/clublettreurs)**

### Licence

MIT — voir [LICENSE](LICENSE).
