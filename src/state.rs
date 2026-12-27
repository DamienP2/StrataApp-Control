//! Ce que montre chaque régie, recalculé quatre fois par seconde tant qu'une page la regarde : l'état de ses
//! boutons, son conducteur, ses vidéos. Les heures sont des échéances : rien ne change tant que rien ne bouge.
use serde_json::{json, Map, Value};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, RwLock},
    time::{Duration, Instant},
};

use crate::{
    core::Hand,
    model::{Panel, Step},
    now_ms,
    plugs::{self, Tell},
    rundown, App,
};

/// Une page qui n'a plus rien demandé depuis : la régie n'est plus regardée (ms).
const GONE: i64 = 26_000;

/// L'état lu d'un plugin, et quand.
#[derive(Clone)]
pub struct Seen {
    pub at: Instant,
    pub ms: i64,
    pub state: Arc<Value>,
}

#[derive(Default)]
pub struct Plugs(RwLock<HashMap<String, Seen>>);

impl Plugs {
    pub fn get(&self, app: &str) -> Option<Seen> {
        self.0.read().unwrap().get(app).cloned()
    }

    fn put(&self, app: &str, v: Option<Value>) {
        let mut l = self.0.write().unwrap();
        match v {
            Some(v) => l.insert(app.into(), Seen { at: Instant::now(), ms: now_ms(), state: Arc::new(v) }),
            None => l.remove(app),
        };
    }

    /// L'état d'un plugin, de moins d'une demi-seconde.
    pub fn fresh(&self, s: &App, app: &str) -> Result<Arc<Value>, crate::core::No> {
        if let Some(x) = self.get(app).filter(|x| x.at.elapsed() < Duration::from_millis(500)) {
            return Ok(x.state);
        }
        let v = plugs::read(&s.core, app)?;
        self.put(app, Some(v));
        Ok(self.get(app).map(|x| x.state).unwrap_or_default())
    }
}

#[derive(Default)]
pub struct Views {
    /// Quand une page a regardé une régie.
    seen: Mutex<HashMap<String, i64>>,
    made: RwLock<HashMap<String, (u64, Arc<Value>)>>,
}

impl Views {
    pub fn here(&self, panel: &str) {
        self.seen.lock().unwrap().insert(panel.into(), now_ms());
    }

    pub fn watched(&self, panel: &str) -> bool {
        self.seen.lock().unwrap().get(panel).is_some_and(|t| now_ms() - t < GONE)
    }

    pub fn get(&self, panel: &str) -> Option<(u64, Arc<Value>)> {
        self.made.read().unwrap().get(panel).cloned()
    }
}

/// Ces actions préparent ou finissent : le bouton dit plutôt ce que fait une autre.
const MINOR: [&str; 13] = [
    "air.pause",
    "air.stop",
    "air.next",
    "air.recStop",
    "sound.stop",
    "sound.fade",
    "sound.level",
    "graphics.out",
    "graphics.next",
    "call.mute",
    "call.unmute",
    "call.hang",
    "restream.stop",
];

/// Ce que dit un bouton : l'action choisie, sinon la première qui lance quelque chose, sinon la première qui a un
/// état.
fn told(b: &crate::model::Button) -> Option<&Step> {
    if let Some(x) = &b.tell {
        return Some(x).filter(|x| plugs::tells(&x.cmd));
    }
    let l = || b.steps.iter().filter(|x| plugs::tells(&x.cmd) && !x.cmd.starts_with("newsroom."));
    l().find(|x| !MINOR.contains(&x.cmd.as_str())).or_else(|| l().next())
}

/// Les plugins dont cette régie montre quelque chose.
fn needs(p: &Panel) -> HashSet<&str> {
    let of = |x: &Step| plugs::APPS.iter().map(|a| a.0).find(|a| plugs::app_of(&x.cmd) == Some(a));
    let mut l: HashSet<&str> = p.pages.iter().flat_map(|g| &g.buttons).filter_map(told).filter_map(of).collect();
    if !p.players.is_empty() {
        l.insert("air");
    }
    l
}

/// Le fil d'un plugin : son état, quatre fois par seconde tant qu'une régie regardée en montre quelque chose.
pub fn poll(app: &App, id: &'static str) {
    loop {
        let c = app.config();
        let wanted = c.panels.iter().any(|p| app.views.watched(&p.id) && needs(p).contains(id));
        let mut pause = 250;
        if wanted {
            let v = plugs::read(&app.core, id);
            if v.is_err() {
                pause = 1500;
            }
            app.plugs.put(id, v.ok());
        }
        app.nudge.wait(Duration::from_millis(pause));
    }
}

/// La même échéance à un tiers de seconde près : celle d'avant.
fn steady(new: Option<i64>, old: Option<i64>) -> Option<i64> {
    match (new, old) {
        (Some(a), Some(b)) if (a - b).abs() < 350 => Some(b),
        _ => new,
    }
}

fn status(app: &App, p: &Panel, b: &crate::model::Button, story: Option<&Value>) -> Option<Tell> {
    let _ = p;
    let x = told(b)?;
    let id = plugs::app_of(&x.cmd)?;
    if id == "newsroom" {
        let t = story.and_then(|r| {
            let on = r["air"]["story"].as_str()?;
            r["items"].as_array()?.iter().find(|i| i["id"] == on)?["title"].as_str()
        });
        return Some(Tell {
            text: t.unwrap_or("Pas à l’antenne").into(),
            tone: if t.is_some() { "air" } else { "" },
            ..Tell::default()
        });
    }
    let Some(seen) = app.plugs.get(id) else {
        return Some(Tell { text: "Ne répond pas".into(), tone: "warn", ..Tell::default() });
    };
    plugs::tell(&x.cmd, &x.args, &seen.state, seen.ms)
}

fn view(app: &App, p: &Panel, old: Option<&Value>) -> Value {
    let c = app.config();
    let zone = app.zone.read().unwrap().clone();
    let d = app.day.read().unwrap();
    let chosen = app.chosen.lock().unwrap().get(&p.id).cloned();
    let show = rundown::pick(&d.shows, &p.room, chosen.as_deref(), rundown::seconds(&app.now()));
    let story = show.and_then(|x| d.docs.get(&x.id)).and_then(|doc| rundown::view(doc, &d, &zone));
    let was = |kind: &str, id: &str| old.and_then(|o| o[kind][id]["until"].as_i64());
    let mut tells = Map::new();
    for b in p.pages.iter().flat_map(|g| &g.buttons) {
        if let Some(mut t) = status(app, p, b, story.as_ref()) {
            t.until = steady(t.until, was("tells", &b.id));
            tells.insert(b.id.clone(), json!(t));
        }
    }
    let mut players = Map::new();
    if let Some(air) = app.plugs.get("air").filter(|_| !p.players.is_empty()) {
        for id in &p.players {
            let Some(ch) = air.state["channels"].as_array().and_then(|l| l.iter().find(|c| c["id"] == **id)) else {
                continue;
            };
            let mut x = plugs::player(ch, air.ms);
            x.until = steady(x.until, was("players", id));
            players.insert(id.clone(), json!(x));
        }
    }
    let used: Vec<&crate::model::Input> = c.inputs.iter().collect();
    let running: Vec<String> = app.running.lock().unwrap().iter().cloned().collect();
    json!({
        "panels": c.panels.iter().map(|x| json!({ "id": x.id, "name": x.name })).collect::<Vec<_>>(),
        "panel": p,
        "tells": tells,
        "running": p.pages.iter().flat_map(|g| &g.buttons).filter(|b| running.contains(&b.id)).map(|b| &b.id).collect::<Vec<_>>(),
        "players": players,
        "airDown": !p.players.is_empty() && app.plugs.get("air").is_none(),
        "inputs": used.iter().map(|i| {
            let f = app.feeds.get(&i.id);
            let (v, a) = f.map_or((false, false), |f| (f.source.video.is_some(), !f.source.audio.is_empty()));
            json!({ "id": i.id, "source": i.source, "name": i.name, "video": v, "audio": a })
        }).collect::<Vec<_>>(),
        "newsroom": d.here,
        "chosen": chosen.is_some(),
        "shows": d.shows.iter().map(|x| json!({ "id": x.id, "name": x.name, "room": x.room, "start": x.start, "air": x.air })).collect::<Vec<_>>(),
        "rundown": story,
        "zone": zone.iana_name(),
    })
}

/// Refait ce que montrent les régies regardées ; quelque chose a-t-il changé ?
pub fn tick(app: &App) -> bool {
    let c = app.config();
    let mut changed = false;
    // Sans régie : la page qui propose d'en créer une.
    let none = Panel::default();
    let l: Vec<&Panel> = if c.panels.is_empty() { vec![&none] } else { c.panels.iter().collect() };
    for p in &l {
        if !app.views.watched(&p.id) {
            continue;
        }
        let old = app.views.get(&p.id);
        let v = view(app, p, old.as_ref().map(|o| &*o.1));
        if old.is_none_or(|o| *o.1 != v) {
            let n = app.count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            app.views.made.write().unwrap().insert(p.id.clone(), (n, Arc::new(v)));
            changed = true;
        }
    }
    let mut m = app.views.made.write().unwrap();
    let before = m.len();
    m.retain(|id, _| l.iter().any(|p| p.id == *id));
    changed || m.len() != before
}

/// Qui appuie.
pub fn hand(me: &crate::user::User) -> Hand {
    Hand { user: me.id.clone(), station: me.station.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Button;

    #[test]
    fn what_a_button_tells() {
        let step = |c: &str| Step { cmd: c.into(), ..Step::default() };
        let mut b = Button {
            steps: vec![step("wait"), step("graphics.clear"), step("sound.fade"), step("air.play")],
            ..Button::default()
        };
        assert_eq!(told(&b).unwrap().cmd, "air.play");
        b.steps.pop();
        assert_eq!(told(&b).unwrap().cmd, "sound.fade");
        b.tell = Some(Step::default());
        assert!(told(&b).is_none());
        b.tell = Some(step("newsroom.next"));
        assert_eq!(told(&b).unwrap().cmd, "newsroom.next");
    }

    #[test]
    fn a_deadline_does_not_shake() {
        assert_eq!(
            (steady(Some(1200), Some(1000)), steady(Some(1500), Some(1000)), steady(None, Some(1))),
            (Some(1000), Some(1500), None)
        );
    }
}
