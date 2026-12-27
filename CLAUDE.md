# Strata Control

La page tactile de la régie. Plugin du Core (contrat : `StrataCore/docs/APPLIS.md`).
Rust (axum) + React (`web/`, @strata/ui). Textes et commits en français.

- `src/model.rs` : `control.json` (régies, pages, boutons, actions).
- `src/plugs.rs` : tout ce que Control sait des autres plugins. Leur état (`read`, identifiants toujours en texte),
  les listes de l'éditeur (`choices`), la demande d'une commande (`ask`), ce que dit la touche (`tell`), la main
  (`held`, `hand`). Une commande de plus : ici, avec un essai.
- `src/core.rs` : `POST /api/apps/{id}/ask` du Core, au nom de la personne et de son poste. Jamais directement à un
  plugin : le Core donne les droits.
- `src/run.rs` : les actions d'un bouton, l'une après l'autre ; ce qui n'est pas passé est rendu dans `missed`.
- `src/state.rs` : ce que voit chaque régie ; les plugins ne sont lus que si une page est ouverte.
- `src/rundown.rs` : le conducteur suivi dans Newsroom ; `src/feeds.rs`, `src/live.rs` : images et sons des entrées.
- `src/user.rs` : un droit par geste, les mêmes que dans `strata-app.toml` (un essai compare).
- `web/src` : `Touch` la page, `Edit` l'éditeur de boutons, `Setup` les réglages d'une régie.

## Essais

- `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release`.
- Web : `cd web && npm run build`.
- Release : Actions › Release (`workflow_dispatch`, `inputs[version]`).
