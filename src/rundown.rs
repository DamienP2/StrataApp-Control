//! Le conducteur de Newsroom que suit une régie : ses sujets, leurs durées, celui à l'antenne, et l'équipe.
use serde_json::{json, Value};
use std::collections::HashMap;

use crate::App;

/// Une émission du jour.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Show {
    pub id: String,
    pub name: String,
    pub room: String,
    /// En secondes depuis minuit.
    pub start: i64,
    pub end: i64,
    pub air: bool,
}

/// Ce que Newsroom a dit.
#[derive(Default)]
pub struct Day {
    pub here: bool,
    pub shows: Vec<Show>,
    pub people: Vec<Value>,
    pub docs: HashMap<String, Value>,
    pub rate: f64,
    pub held: Vec<String>,
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn l<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map_or(&[], Vec::as_slice)
}

pub fn shows(v: &Value) -> Vec<Show> {
    let one = |x: &Value| Show {
        id: s(x, "id").into(),
        name: s(x, "name").into(),
        room: s(x, "room").into(),
        start: n(x, "start") as i64,
        end: n(x, "end") as i64,
        air: x["air"] == true,
    };
    l(v, "shows").iter().map(one).collect()
}

/// L'émission que suit une régie : celle choisie à la main, sinon celle à l'antenne, celle de cette heure, la
/// prochaine.
pub fn pick<'a>(all: &'a [Show], room: &str, chosen: Option<&str>, now: i64) -> Option<&'a Show> {
    if let Some(x) = chosen.and_then(|id| all.iter().find(|x| x.id == id)) {
        return Some(x);
    }
    let mine = || all.iter().filter(|x| room.is_empty() || x.room == room);
    mine()
        .find(|x| x.air)
        .or_else(|| mine().filter(|x| x.start <= now && now < x.end).max_by_key(|x| x.start))
        .or_else(|| mine().filter(|x| x.start > now).min_by_key(|x| x.start))
}

/// Le type d'un élément, comme le dit Newsroom.
fn kind(m: &Value) -> &str {
    let (id, k) = (s(m, "objId"), s(m, "kind"));
    let from = |p: &str| id.starts_with(p);
    match k {
        _ if from("call:") => "CALL",
        "VIDEO" | "CG" | "LIVE" | "AUDIO" => k,
        _ if from("graphics:") => "CG",
        _ if from("livecut:") || from("air:") => "VIDEO",
        _ => "",
    }
}

fn clip(m: &Value) -> i64 {
    let tb = n(m, "tb");
    let d = if n(m, "edDur") > 0.0 { n(m, "edDur") } else { n(m, "dur") };
    if tb > 0.0 {
        (d / tb).round() as i64
    } else {
        0
    }
}

/// La durée comptée d'un sujet (s), comme dans Newsroom : le prévu s'il est tenu, sinon son texte lu et ses
/// vidéos, sinon le prévu.
fn length(x: &Value, d: &Day) -> i64 {
    let plan = n(x, "plan") as i64;
    let blocks = l(x, "blocks");
    let jingle = x["jingle"] == true;
    let held = x["hold"].as_bool().unwrap_or_else(|| d.held.iter().any(|k| k == s(x, "kind")));
    if plan > 0 && !jingle && held {
        return plan;
    }
    let real: i64 = blocks
        .iter()
        .map(|b| match &b["mos"] {
            m if m.is_object() => {
                if jingle || !matches!(kind(m), "CG" | "AUDIO") {
                    clip(m)
                } else {
                    0
                }
            }
            _ if s(b, "kind") == "text" && !jingle => {
                (s(b, "text").split_whitespace().count() as f64 * 60.0 / d.rate.max(1.0)).round() as i64
            }
            _ => 0,
        })
        .sum();
    if real > 0 {
        real
    } else {
        plan
    }
}

/// Le conducteur, tel que la page le montre.
pub fn view(doc: &Value, d: &Day, tz: &jiff::tz::TimeZone) -> Option<Value> {
    let r = &doc["rundown"];
    let day: jiff::civil::Date = s(r, "day").parse().ok()?;
    let ms = |secs: f64| {
        let z = day.to_zoned(tz.clone()).ok()?;
        z.checked_add(jiff::Span::new().seconds(secs as i64)).ok().map(|t| t.timestamp().as_millisecond())
    };
    let stories = l(doc, "stories");
    let mut order: Vec<&Value> =
        l(r, "order").iter().filter_map(|id| stories.iter().find(|x| x["id"] == *id)).collect();
    order.extend(stories.iter().filter(|x| !l(r, "order").contains(&x["id"])));
    order.retain(|x| !["brk", "seq", "float", "prep"].iter().any(|k| x[*k] == true));
    let mut count = 0;
    let items: Vec<Value> = order
        .iter()
        .map(|x| {
            let jingle = x["jingle"] == true;
            count += i32::from(!jingle);
            let title =
                [s(x, "slug"), s(x, "kind"), s(x, "presenter")].into_iter().find(|t| !t.is_empty()).unwrap_or("Sujet");
            let video = !jingle && l(x, "blocks").iter().any(|b| kind(&b["mos"]) == "VIDEO");
            json!({ "id": x["id"], "n": if jingle { String::new() } else { count.to_string() }, "title": title,
                    "secs": length(x, d), "video": video })
        })
        .collect();
    let mut team: Vec<(String, String)> = vec![];
    let mut add = |name: &str, role: &str| {
        if !name.is_empty() && !team.iter().any(|t| t.0 == name) {
            team.push((name.into(), role.into()));
        }
    };
    let role = |name: &str, or: &str| {
        d.people.iter().find(|p| s(p, "name") == name).map_or(or.to_string(), |p| s(p, "role").to_string())
    };
    for p in l(r, "presenters").iter().filter_map(Value::as_str) {
        add(p, &role(p, "presenter"));
    }
    for side in ["onAir", "crew"] {
        for p in order.iter().flat_map(|x| l(x, side)) {
            add(s(p, "name"), s(p, "role"));
        }
    }
    // Ceux que Newsroom ne donne qu'avec la journée.
    for p in d.people.iter().filter(|p| l(p, "shows").iter().any(|x| x == &r["name"])) {
        add(s(p, "name"), s(p, "role"));
    }
    let air = r["air"].as_object().map(|a| json!({ "story": a.get("story"), "since": a.get("since") }));
    Some(json!({
        "id": r["id"], "name": r["name"], "room": r["room"], "start": ms(n(r, "start")), "end": ms(n(r, "end")),
        "air": air, "items": items,
        "team": team.iter().map(|(n, r)| json!({ "name": n, "role": r })).collect::<Vec<_>>(),
    }))
}

/// Relit Newsroom : le jour, et les conducteurs des régies montrées.
pub fn read(app: &App, slow: bool) {
    let now = app.now();
    let day = now.date().to_string();
    let Ok(v) = app.core.read("newsroom", &format!("/strata/day?day={day}")) else {
        *app.day.write().unwrap() = Day::default();
        return;
    };
    let all = shows(&v);
    let config = app.config();
    let chosen = app.chosen.lock().unwrap().clone();
    let secs = seconds(&now);
    let mut docs = HashMap::new();
    for p in config.panels.iter().filter(|p| app.views.watched(&p.id)) {
        let Some(x) = pick(&all, &p.room, chosen.get(&p.id).map(String::as_str), secs) else { continue };
        if docs.contains_key(&x.id) {
            continue;
        }
        if let Ok(d) = app.core.read("newsroom", &format!("/api/rundowns/{}", crate::core::enc(&x.id))) {
            docs.insert(x.id.clone(), d);
        }
    }
    let settings = {
        let d = app.day.read().unwrap();
        (d.here && !slow).then(|| (d.rate, d.held.clone()))
    };
    let (rate, held) = settings.unwrap_or_else(|| {
        let v = app.core.read("newsroom", "/api/settings").unwrap_or_default();
        let held = l(&v, "heldKinds").iter().filter_map(Value::as_str).map(str::to_string).collect();
        (v["readRate"].as_f64().unwrap_or(168.0), held)
    });
    let people = l(&v, "people").to_vec();
    *app.day.write().unwrap() = Day { here: true, shows: all, people, docs, rate, held };
}

pub fn seconds(t: &jiff::Zoned) -> i64 {
    t.hour() as i64 * 3600 + t.minute() as i64 * 60 + t.second() as i64
}

/// Le conducteur que suit une régie maintenant.
pub fn of(app: &App, panel: &str) -> Option<String> {
    let c = app.config();
    let p = c.panels.iter().find(|p| p.id == panel)?;
    let chosen = app.chosen.lock().unwrap().get(panel).cloned();
    let d = app.day.read().unwrap();
    pick(&d.shows, &p.room, chosen.as_deref(), seconds(&app.now())).map(|x| x.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(id: &str, room: &str, start: i64, end: i64, air: bool) -> Show {
        Show { id: id.into(), room: room.into(), start, end, air, ..Show::default() }
    }

    #[test]
    fn the_show_of_a_room() {
        let l = [show("a", "A", 0, 100, false), show("b", "B", 0, 100, true), show("c", "A", 200, 300, false)];
        let at = |room: &str, chosen: Option<&str>, now| pick(&l, room, chosen, now).map(|x| x.id.as_str());
        assert_eq!((at("A", None, 50), at("A", None, 150), at("A", None, 400)), (Some("a"), Some("c"), None));
        assert_eq!(
            (at("", None, 50), at("A", Some("b"), 50), at("A", Some("gone"), 50)),
            (Some("b"), Some("b"), Some("a"))
        );
    }

    #[test]
    fn a_rundown_as_the_page_shows_it() {
        let doc = json!({
            "rundown": { "id": "r", "name": "Débat", "day": "2026-12-27", "start": 3600, "end": 7200, "presenters": ["Ann"],
                "order": ["s1", "s2", "s3", "s4"], "air": { "story": "s2", "since": 5 } },
            "stories": [
                { "id": "s1", "seq": true, "slug": "Séquence" },
                { "id": "s2", "slug": "Ouverture", "plan": 45, "blocks": [{ "kind": "text", "text": "un deux trois" }] },
                { "id": "s3", "kind": "DUPLEX", "plan": 240, "blocks": [{ "kind": "text", "text": "un" }], "onAir": [{ "name": "Bob", "role": "guest" }] },
                { "id": "s4", "slug": "Lyon", "plan": 9, "blocks": [
                    { "kind": "mos", "mos": { "objId": "air:1", "dur": 2550, "tb": 25 } },
                    { "kind": "mos", "mos": { "objId": "graphics:1", "dur": 500, "tb": 25 } }] },
            ],
        });
        let d = Day { rate: 180.0, held: vec!["DUPLEX".into()], ..Day::default() };
        let v = view(&doc, &d, &jiff::tz::TimeZone::UTC).unwrap();
        let of = |i: usize| {
            (
                v["items"][i]["title"].as_str().unwrap(),
                v["items"][i]["secs"].as_i64().unwrap(),
                v["items"][i]["video"] == true,
            )
        };
        assert_eq!((of(0), of(1), of(2)), (("Ouverture", 1, false), ("DUPLEX", 240, false), ("Lyon", 102, true)));
        assert_eq!(v["end"].as_i64().unwrap() - v["start"].as_i64().unwrap(), 3_600_000);
        assert_eq!(v["team"], json!([{ "name": "Ann", "role": "presenter" }, { "name": "Bob", "role": "guest" }]));
        assert_eq!(v["air"]["story"], "s2");
    }
}
