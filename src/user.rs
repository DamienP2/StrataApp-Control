//! Qui fait la requête : le Core l'a vérifié et le dit par ses en-têtes (`X-Strata-*`) ; Control
//! n'a ni page de connexion ni comptes. Sans ces en-têtes (lancé à part, en développement avec
//! `STRATA_CONTROL_DEV=1`), un administrateur local.
use axum::{
    extract::FromRequestParts,
    http::{request::Parts, HeaderMap, StatusCode},
};
use serde::Serialize;

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    /// Le nom d'utilisateur.
    pub name: String,
    /// Le nom affiché.
    pub display: String,
    /// Administrateur des serveurs.
    pub admin: bool,
    pub theme: String,
    #[serde(skip)]
    pub rights: Vec<String>,
    /// Le poste (ses commandes partent de là).
    #[serde(skip)]
    pub station: String,
}

/// Un en-tête encodé en pourcentage.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%' && i + 2 < b.len())
            .then(|| std::str::from_utf8(&b[i + 1..i + 3]).ok())
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Les droits de Control (`[[rights]]` de la fiche), donnés groupe par groupe dans le Core.
pub const PRESS: &str = "control.press";
pub const RUNDOWN: &str = "control.rundown";
pub const PLAYERS: &str = "control.players";
pub const LISTEN: &str = "control.listen";
pub const BUTTONS: &str = "control.buttons";
pub const PAGES: &str = "control.pages";
pub const PANELS: &str = "control.panels";
pub const REMOVE: &str = "control.remove";
pub const RIGHTS: [&str; 8] = [PRESS, RUNDOWN, PLAYERS, LISTEN, BUTTONS, PAGES, PANELS, REMOVE];

impl User {
    pub fn from_headers(h: &HeaderMap) -> Option<User> {
        let get = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).unwrap_or_default();
        let id = get("x-strata-user-id");
        let list = |k: &str| get(k).split(',').map(|r| r.trim().to_string()).filter(|r| !r.is_empty()).collect();
        (!id.is_empty()).then(|| User {
            id: id.to_string(),
            name: decode(get("x-strata-user")),
            display: decode(get("x-strata-user-name")),
            admin: get("x-strata-admin") == "1",
            theme: get("x-strata-theme").to_string(),
            rights: list("x-strata-rights"),
            station: get("x-strata-station").to_string(),
        })
    }

    /// Ce droit, sinon un refus qui le nomme.
    pub fn need(&self, right: &str) -> crate::ApiResult<()> {
        self.can(right).then_some(()).ok_or_else(|| (StatusCode::FORBIDDEN, format!("missing right: {right}")))
    }

    /// A-t-il ce droit ? Un administrateur les a tous.
    pub fn can(&self, right: &str) -> bool {
        self.admin || self.rights.iter().any(|r| r == right)
    }
}

/// Control lancé à part, pour l'essayer.
pub fn dev() -> bool {
    std::env::var("STRATA_CONTROL_DEV").is_ok_and(|v| v == "1")
}

impl<S: Send + Sync> FromRequestParts<S> for User {
    type Rejection = (StatusCode, String);

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        if let Some(u) = User::from_headers(&parts.headers) {
            return Ok(u);
        }
        if dev() {
            return Ok(User {
                id: "dev".into(),
                name: "dev".into(),
                display: "Développement".into(),
                admin: true,
                ..User::default()
            });
        }
        Err((StatusCode::UNAUTHORIZED, "open Control from Strata Core".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers() {
        let mut h = HeaderMap::new();
        assert!(User::from_headers(&h).is_none());
        h.insert("x-strata-user-id", "u1".parse().unwrap());
        h.insert("x-strata-user-name", "Ann%20L%C3%A9vy".parse().unwrap());
        let u = User::from_headers(&h).unwrap();
        assert_eq!((u.display.as_str(), u.can(PRESS), u.can(PAGES)), ("Ann Lévy", false, false));
        h.insert("x-strata-rights", "control.access,control.press".parse().unwrap());
        let u = User::from_headers(&h).unwrap();
        assert!(u.can(PRESS) && !u.can(PAGES) && u.need(PAGES).is_err());
        assert_eq!(decode("100%é%"), "100%é%");
    }
    /// Les droits vérifiés ici sont ceux de la fiche, ni plus ni moins.
    #[test]
    fn the_rights_of_the_manifest() {
        let ids: Vec<&str> = include_str!("../strata-app.toml")
            .split("[[rights]]")
            .skip(1)
            .filter_map(|b| b.split("id = \"").nth(1)?.split('"').next())
            .filter(|id| *id != "control.access")
            .collect();
        assert_eq!(ids, RIGHTS);
    }
}
