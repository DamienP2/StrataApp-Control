//! Ce que Control garde (`control.json`) : les régies, leurs pages, leurs boutons, ses entrées.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::Path;

/// Une grille : cinq boutons par ligne, six lignes au plus.
pub const PLACES: u8 = 30;
/// Une attente ne dure pas plus.
pub const WAIT: f64 = 60.0;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Config {
    pub inputs: Vec<Input>,
    pub panels: Vec<Panel>,
}

/// Une source reliée dans le Routage.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Input {
    pub id: String,
    pub source: String,
    pub name: String,
}

/// Une régie : ce que montre un écran tactile.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Panel {
    pub id: String,
    pub name: String,
    /// La régie de Newsroom dont elle suit le conducteur (vide : toutes).
    pub room: String,
    pub pages: Vec<Page>,
    /// Les voies d'Air de la colonne Vidéos.
    pub players: Vec<String>,
    /// Les entrées qu'on y écoute (vide : toutes).
    pub listen: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Page {
    pub id: String,
    pub name: String,
    pub buttons: Vec<Button>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Trigger {
    #[default]
    Press,
    Hold,
    Confirm,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Button {
    pub id: String,
    /// Sa place dans la grille.
    pub at: u8,
    pub icon: String,
    pub name: String,
    pub steps: Vec<Step>,
    /// Ce qu'il affiche ; aucun : d'après ses actions ; sans commande : rien.
    pub tell: Option<Step>,
    pub trigger: Trigger,
}

/// Une action : une commande de `plugs`, ses choix, et comment la dire si le choix disparaît.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Step {
    pub cmd: String,
    pub args: Map<String, Value>,
    pub label: String,
}

impl Config {
    pub fn panel(&mut self, id: &str) -> Result<&mut Panel, String> {
        self.panels.iter_mut().find(|p| p.id == id).ok_or("this is no longer here".into())
    }
}

impl Panel {
    pub fn page(&mut self, id: &str) -> Result<&mut Page, String> {
        self.pages.iter_mut().find(|p| p.id == id).ok_or("this is no longer here".into())
    }
}

/// Un nom, court et sans blancs autour.
pub fn name(s: &str) -> Result<String, String> {
    let n: String = s.trim().chars().take(60).collect();
    if n.is_empty() {
        Err("a name is needed".into())
    } else {
        Ok(n)
    }
}

/// Un bouton tel qu'on le garde.
pub fn button(mut b: Button) -> Result<Button, String> {
    b.name = name(&b.name)?;
    if b.at >= PLACES || b.steps.len() > 40 || b.icon.len() > 40 {
        return Err("this button cannot be kept".into());
    }
    for s in b.steps.iter_mut().chain(b.tell.iter_mut()) {
        s.label = s.label.chars().take(160).collect();
        let size = serde_json::to_string(&s.args).map_or(usize::MAX, |t| t.len());
        if size > 4000 {
            return Err("this button cannot be kept".into());
        }
    }
    if b.steps.iter().any(|s| crate::plugs::command(&s.cmd).is_none()) {
        return Err("this action does not exist".into());
    }
    if b.tell.as_ref().is_some_and(|s| !s.cmd.is_empty() && !crate::plugs::tells(&s.cmd)) {
        return Err("this action does not exist".into());
    }
    Ok(b)
}

pub fn load(dir: &Path) -> Config {
    let path = dir.join("control.json");
    let Ok(t) = std::fs::read(&path) else { return Config::default() };
    serde_json::from_slice(&t).unwrap_or_else(|e| {
        // Gardé à part : un fichier illisible n'est jamais écrasé.
        tracing::error!("ERROR {}: {e}", path.display());
        let _ = std::fs::rename(&path, dir.join(format!("control-{}.json", crate::now_ms())));
        Config::default()
    })
}

pub fn write(dir: &Path, c: &Config) -> std::io::Result<()> {
    use std::io::Write;
    let (path, tmp) = (dir.join("control.json"), dir.join("control.json.tmp"));
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(&serde_json::to_vec_pretty(c)?)?;
    f.sync_all()?;
    std::fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_is_checked() {
        let b = |cmd: &str| Button {
            name: " Reportage ".into(),
            steps: vec![Step { cmd: cmd.into(), ..Step::default() }],
            ..Button::default()
        };
        assert_eq!(button(b("air.play")).unwrap().name, "Reportage");
        assert!(button(b("air.explode")).is_err());
        assert!(button(Button { at: PLACES, ..b("air.play") }).is_err());
        assert!(button(Button { name: " ".into(), ..b("wait") }).is_err());
        let none = Some(Step::default());
        assert!(button(Button { tell: none, ..b("wait") }).is_ok());
        assert!(button(Button { tell: Some(Step { cmd: "wait".into(), ..Step::default() }), ..b("wait") }).is_err());
    }

    #[test]
    fn kept_and_read_again() {
        let d = std::env::temp_dir().join(format!("control-{}", crate::new_id()));
        std::fs::create_dir_all(&d).unwrap();
        let c = Config { panels: vec![Panel { id: "a".into(), ..Panel::default() }], ..Config::default() };
        write(&d, &c).unwrap();
        assert_eq!(load(&d), c);
        std::fs::write(d.join("control.json"), "{oops").unwrap();
        assert_eq!(load(&d), Config::default());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "the broken file is kept aside");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
