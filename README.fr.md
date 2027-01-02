<p align="center">
  <img src="assets/icon.png" width="112" alt="Icône puwdesk">
</p>

<h1 align="center">puwdesk</h1>

<p align="center"><b>Fonds d'écran animés pour Windows avec un jardin flottant, le Pont d'Or de Ba Na Hills et une île de pêche.</b></p>

<p align="center">
  Utilisez les thèmes Jardin flottant, Ba Na Hills ou Île de pêche, ou choisissez vos propres vidéos et images.<br>
  Écrit en Rust. Se met en pause tout seul pendant un jeu ou une fenêtre plein écran.
</p>

<p align="center"><a href="README.vi.md">Tiếng Việt</a> · <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.th.md">ไทย</a> · <a href="README.es.md">Español</a> · <a href="README.pt.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.ru.md">Русский</a> · <b>Français</b> · <a href="https://github.com/erikpuw/puwdesk/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwdesk?label=derni%C3%A8re" alt="Dernière version" valign="middle"></a></p>

> **Téléchargez uniquement depuis l'auteur.** puwdesk n'est publié que sur [github.com/erikpuw/puwdesk](https://github.com/erikpuw/puwdesk). Les copies venues d'ailleurs peuvent être modifiées.

<table>
  <tr>
    <td width="33%"><img src="docs/images/floating-garden.jpg" alt="Un arbre et un petit bassin sur une île flottant au-dessus des nuages"></td>
    <td width="33%"><img src="docs/images/ba-na-hills.jpg" alt="Deux mains de pierre soutenant le Pont d'Or au-dessus d'une vallée illuminée"></td>
    <td width="33%"><img src="docs/images/fishing-island.jpg" alt="Un vieil homme pêchant depuis un ponton devant sa maison, son potager et son bassin"></td>
  </tr>
  <tr>
    <td align="center">Jardin flottant à midi</td>
    <td align="center">Ba Na Hills au crépuscule</td>
    <td align="center">Île de pêche, au moment où ça mord</td>
  </tr>
</table>

## Fonctionnalités

| Fonctionnalité | Ce qu'elle fait |
|---|---|
| **Jardin flottant** | Un jardin dans les nuages qui suit votre horloge et change de météo. Cliquez sur un oiseau, une abeille ou secouez l'arbre. |
| **Ba Na Hills – Pont d'Or** | Le pont porté par deux mains de pierre au-dessus d'une vallée à Da Nang. La lumière et la météo changent toute la journée, les lampes s'allument le soir. |
| **Île de pêche** | Un vieil homme pêche, jardine et s'occupe d'un bassin au bord de la mer. Cliquez sur un élément et il s'y rend. La gauche reste dégagée pour les icônes du bureau. |
| **Vidéo** | Joue des fichiers MP4 ou MKV en boucle. Le son est coupé par défaut et s'active dans Vidéo. |
| **Images** | Utilise des fichiers JPG ou PNG en quatre modes : Remplir, Ajuster, Étirer et Centrer. Une peinture de Saïgon est incluse au premier lancement. |
| **Listes** | Ajoutez des fichiers ou un dossier entier avec aperçus. Les doublons de contenu sont ignorés. |
| **Pause automatique** | Les fonds animés se mettent en pause devant une fenêtre agrandie, en plein écran ou un jeu. Ils libèrent aussi la mémoire sur l'écran verrouillé ou éteint. |
| **Onze langues** | Vietnamien, anglais, chinois simplifié, coréen, japonais, thaï, espagnol, portugais, allemand, russe et français. |

## Installer

Téléchargez l'installateur depuis [Releases](https://github.com/erikpuw/puwdesk/releases/latest) et ouvrez-le. Il faut Windows 10 ou 11 en 64 bits.

L'installateur n'est pas signé numériquement, Windows SmartScreen peut donc avertir. Pour désinstaller, allez dans Paramètres → Applications ; vos préférences sont gardées.

## Utilisation

Faites un clic droit sur l'icône puwdesk dans la zone de notification pour ouvrir les paramètres ou quitter.

Dans Vidéo ou Images, ajoutez un fichier ou un dossier puis cliquez sur un aperçu. Les trois thèmes sont dans Thème. La langue et le lancement avec Windows sont dans Général.

<p align="center"><img src="docs/images/settings-fr.png" width="560" alt="Fenêtre des paramètres puwdesk sur l'onglet Images avec la peinture de Saïgon"></p>

À savoir :

- puwdesk retient seulement l'emplacement du fichier. Si vous le déplacez, ajoutez-le à nouveau.
- « Ajouter un dossier... » ne parcourt pas les sous-dossiers.
- « Retirer de la liste » ne supprime pas le fichier original.
- Si une vidéo ne se lit pas, essayez une version H.264. Windows N a aussi besoin du Media Feature Pack.
- La mémoire utilisée par une vidéo dépend de sa qualité.

## Jardin flottant

Oiseaux, papillons et abeilles passent le jour, lucioles et étoiles filantes la nuit. Le temps passe de dégagé à venteux, pluvieux et orageux. Tout fonctionne hors ligne sur votre PC.

Secouer l'arbre peut faire tomber l'un des 100 objets à déplacer ou lancer, dont quelques blagues pour adultes. Si cela bouge trop, activez « Réduire les animations » à côté de Jardin flottant dans Thème.

Les listes Heure et Météo à côté de Jardin flottant permettent de fixer un moment ou une météo.

Musique et Sons sont coupés par défaut. Ils suivent la météo et vos clics : vent, pluie, tonnerre, oiseaux le jour et grillons la nuit. Ils s'arrêtent quand une application plein écran ou un jeu couvre le bureau.

## Ba Na Hills – Pont d'Or

Deux mains de pierre soutiennent le pont au-dessus de la forêt. Les nuages dérivent dans la vallée et les arbres bougent dans le vent. La scène suit votre horloge : lever du soleil, midi, coucher du soleil et nuit étoilée avec les lumières de la vallée et du pont.

La météo alterne entre dégagé, brouillard, pluie et orage. Le brouillard cache les montagnes lointaines tout en laissant le pont visible. Les orages apportent des éclairs.

En bougeant la souris, l'horizon se décale légèrement. Désactivez « La vue suit la souris » à côté du thème pour arrêter cet effet.

Il possède ses propres listes Heure et Météo, Musique, Sons et Réduire les animations. Musique et Sons sont coupés au départ.

## Île de pêche

Le jour, quand « Le vieil homme travaille seul » est activé dans Thème, il s'occupe de l'île tout seul : potager, arbres fruitiers mûrs, arrosage, animaux et bassin. Entre deux tâches il pêche brièvement, se promène ou se repose chez lui. Un clic sur le ponton, un carré, un arbre ou le bassin le dirige d'abord là-bas. Si vous désactivez l'option, il reste à l'intérieur et vous agissez directement. Les deux stands sur la plage ouvrent le tableau des poissons et celui des récoltes, et puwdesk retient tout ce qu'il a attrapé et récolté.

Cinq arbres fruitiers poussent ici : manguier, oranger, pommier-rose, pomelo et pommier de lait. Derrière la maison se trouvent le bambou, les poules sur la pelouse et les canards dans le bassin. Le poulailler est près de la maison et l'abri des canards près du bassin. Ils rentrent à la nuit tombée ou sous la pluie et ressortent le matin ou quand il fait sec. Des œufs apparaissent chaque matin dans les deux abris.

Un chien et un chat vivent dans la cour. Cliquez sur les poules, le chien, le chat ou leurs gamelles pour les nourrir deux fois par jour. S'ils viennent de manger, ils refusent. Ils s'abritent sous la véranda la nuit ou sous la pluie. Des crabes sortent de la mer sur le sable puis y retournent. Les poules, le chien et le chat s'écartent quand le vieil homme passe.

L'île suit votre horloge. Les ombres tournent et s'allongent avec le soleil, et la lune les projette la nuit. Le soir de la fumée sort de la cheminée pendant qu'il cuisine. La nuit il dort et par orage il reste dedans. Pendant son repos vous pouvez tout faire vous-même, lancer la ligne et cliquer à nouveau quand ça mord. Il travaille même sous une pluie légère.

Heure et Météo à côté d'Île de pêche fixent l'ambiance. Les plantes continuent de pousser en temps réel.

Le thème a sa propre musique et ses sons, coupés par défaut : vagues, météo, pas, porte, lancer, poisson et récolte.

Il tourne à 30 images par seconde pour rester léger. Son option Réduire les animations est juste à côté dans Thème.

## Comment les thèmes sont dessinés

Île de pêche est dessiné avec puw3D-engine, un moteur 3D maison. Les prochains thèmes l'utiliseront aussi.

Le moteur ne fait pas partie de puwdesk ni de ce dépôt. puwdesk affiche uniquement les images finales, rien de plus n'est à installer.

## Compiler

Il faut Rust (MSVC) et Microsoft C++ Build Tools.

```powershell
cargo test --locked
cargo build --release --locked
```

Les ressources graphiques des thèmes ne sont pas dans ce dépôt ; votre compilation n'affiche donc que les vidéos et images. Voir aussi [ce qui va sur GitHub](docs/github-content.en.md).

## Remerciements

[hamim7xa-eng](https://github.com/hamim7xa-eng) a traduit [ce qui va sur GitHub](docs/github-content.en.md) en anglais.

## Contributeurs

Merci à toutes les personnes qui améliorent puwdesk.

<a href="https://github.com/erikpuw/puwdesk/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=erikpuw/puwdesk" alt="Contributeurs" />
</a>

## Licence

Le code source est sous licence [MIT](LICENSE). Les licences des bibliothèques incluses sont dans [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
