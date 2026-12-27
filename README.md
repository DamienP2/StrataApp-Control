# Strata Control

La régie au doigt : une page de grandes touches qui commande les autres plugins. Un plugin du Core.

- **Boutons** : un appui lance une ou plusieurs actions à la suite (Air, Sound, Graphics, Call, Multiview, Display,
  LiveCut, Restream, Newsroom, message OSC, attente). La touche montre l'état : prêt, en lecture, antenne, avec le
  temps restant. Appui simple, appui long ou avec confirmation. Une action refusée n'arrête pas les autres : elle est
  dite tout de suite.
- **Conducteur et équipe** : ceux de l'émission de Newsroom, avec Suivant et les comptes à rebours.
- **Vidéos** : l'image, le clip et le temps restant des players d'Air ; lecture, pause, arrêt, suivant.
- **Écoute** : une source à la fois, avec son niveau.
- **Régies** : chacune a ses pages, ses boutons, ses players et son adresse, à ouvrir sur son écran tactile.

Les images et les sons se relient dans le Routage du Core. Chaque commande part au nom de la personne qui appuie, avec
ses droits dans le plugin commandé et ce que son poste peut mettre à l'antenne (*Réglages › Postes*). Si un autre
poste commande déjà, la main se prend comme dans la page du plugin.

## Développement

```
cd web && npm ci && npm run build && cd ..
cargo run            # http://127.0.0.1:8115, avec STRATA_CONTROL_DEV=1 sans Core
```
