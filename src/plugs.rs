//! Ce que Control sait commander : une commande par geste d'un plugin, ses choix tirés de l'état du plugin, la
//! demande qu'elle envoie et ce qu'un bouton en affiche. Tout passe par le Core, avec les droits de la personne.
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::core::{enc, Core, No};

/// Les plugins et ce qu'on lit de chacun : (id, nom, [(clé, adresse)]) ; clé vide : l'état entier.
type Read = (&'static str, &'static str);
pub const APPS: &[(&str, &str, &[Read])] = &[
    ("air", "Air", &[("", "/api/state")]),
    ("sound", "Sound", &[("", "/api/state")]),
    ("graphics", "Graphics", &[("", "/api/status")]),
    ("call", "Call", &[("", "/api/state")]),
    ("multiview", "Multiview", &[("", "/api/state")]),
    ("display", "Display", &[("", "/api/state")]),
    ("livecut", "LiveCut", &[("recorders", "/api/recorders")]),
    (
        "restream",
        "Restream",
        &[("destinations", "/api/destinations"), ("streams", "/api/streams"), ("recorders", "/api/recorders")],
    ),
];

/// L'état d'un plugin.
pub fn read(core: &Core, app: &str) -> Result<Value, No> {
    let mut v = raw(core, app)?;
    ids(&mut v);
    Ok(v)
}

fn raw(core: &Core, app: &str) -> Result<Value, No> {
    let Some((_, _, paths)) = APPS.iter().find(|a| a.0 == app) else { return Err(No(404, "no such app".into())) };
    if let [("", path)] = paths {
        return core.read(app, path);
    }
    let mut all = Map::new();
    for (k, path) in *paths {
        all.insert(k.to_string(), core.read(app, path)?);
    }
    Ok(Value::Object(all))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Un choix de cette liste (`choices`).
    Pick(&'static str),
    Text,
    /// Un nombre : le plus petit, le plus grand, l'unité, au départ.
    Number(f64, f64, &'static str, f64),
}

pub struct Param {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    /// On peut ne rien choisir : ce que ça veut dire.
    pub empty: Option<&'static str>,
}

pub struct Command {
    /// `air.play` : le plugin et le geste ; sans point : Control lui-même.
    pub id: &'static str,
    pub name: &'static str,
    pub params: &'static [Param],
}

const fn pick(id: &'static str, name: &'static str) -> Param {
    Param { id, name, kind: Kind::Pick(id), empty: None }
}
const fn list(id: &'static str, name: &'static str, of: &'static str) -> Param {
    Param { id, name, kind: Kind::Pick(of), empty: None }
}
const fn any(id: &'static str, name: &'static str, empty: &'static str) -> Param {
    Param { id, name, kind: Kind::Pick(id), empty: Some(empty) }
}
const fn cmd(id: &'static str, name: &'static str, params: &'static [Param]) -> Command {
    Command { id, name, params }
}

const PLAYER: Param = pick("player", "Player");
const ROOM: Param = pick("room", "Régie");
const GFX: Param = pick("channel", "Canal");

pub const COMMANDS: &[Command] = &[
    cmd("air.play", "Lire", &[PLAYER, any("item", "Vidéo", "Celle qui est chargée")]),
    cmd("air.load", "Préparer", &[PLAYER, pick("item", "Vidéo")]),
    cmd("air.pause", "Pause", &[PLAYER]),
    cmd("air.stop", "Arrêter", &[PLAYER]),
    cmd("air.next", "Vidéo suivante", &[PLAYER]),
    cmd("air.rec", "Enregistrer", &[pick("recorder", "Recorder")]),
    cmd("air.recStop", "Arrêter l’enregistrement", &[pick("recorder", "Recorder")]),
    cmd("sound.play", "Jouer", &[pick("cart", "Son")]),
    cmd("sound.toggle", "Jouer ou arrêter", &[pick("cart", "Son")]),
    cmd("sound.stop", "Arrêter", &[pick("cart", "Son")]),
    cmd("sound.fade", "Arrêter en fondu", &[pick("cart", "Son")]),
    cmd(
        "sound.level",
        "Baisser",
        &[
            pick("cart", "Son"),
            Param { id: "db", name: "Niveau", kind: Kind::Number(-60.0, 6.0, "dB", -20.0), empty: None },
        ],
    ),
    cmd("sound.stopAll", "Tout arrêter", &[ROOM]),
    cmd("sound.fadeAll", "Tout arrêter en fondu", &[ROOM]),
    cmd("graphics.take", "Afficher", &[GFX, list("item", "Habillage", "gfx")]),
    cmd("graphics.out", "Retirer", &[GFX, list("item", "Habillage", "gfx")]),
    cmd("graphics.next", "Habillage suivant", &[GFX]),
    cmd("graphics.clear", "Tout retirer", &[GFX]),
    cmd("call.place", "Faire entrer l’invité suivant", &[pick("line", "Canal")]),
    cmd("call.mute", "Couper le son", &[pick("line", "Canal")]),
    cmd("call.unmute", "Remettre le son", &[pick("line", "Canal")]),
    cmd("call.hang", "Raccrocher", &[pick("line", "Canal")]),
    cmd("multiview.recall", "Rappeler une disposition", &[pick("memory", "Disposition")]),
    cmd("multiview.sound", "Écouter sur un écran", &[pick("screen", "Écran"), pick("source", "Source")]),
    cmd("display.air", "Rouge antenne", &[pick("place", "Lieu"), pick("red", "Rouge")]),
    cmd(
        "display.message",
        "Afficher un message",
        &[
            pick("door", "Écran"),
            Param { id: "text", name: "Message", kind: Kind::Text, empty: Some("Enlever le message") },
            Param { id: "minutes", name: "Pendant", kind: Kind::Number(0.0, 240.0, "min", 0.0), empty: None },
        ],
    ),
    cmd("livecut.rec", "Enregistrement", &[pick("recorder", "Source"), pick("mode", "Mode")]),
    cmd("restream.start", "Lancer un direct", &[pick("destination", "Destination"), pick("program", "Source")]),
    cmd("restream.stop", "Arrêter un direct", &[pick("destination", "Destination")]),
    cmd("newsroom.next", "Sujet suivant", &[]),
    cmd("newsroom.start", "Démarrer le conducteur", &[]),
    cmd("newsroom.stop", "Fin d’antenne", &[]),
    cmd(
        "wait",
        "Attendre",
        &[Param { id: "secs", name: "Durée", kind: Kind::Number(0.1, crate::model::WAIT, "s", 0.5), empty: None }],
    ),
    cmd(
        "osc",
        "Message OSC",
        &[
            Param { id: "host", name: "Appareil", kind: Kind::Text, empty: None },
            Param { id: "port", name: "Port", kind: Kind::Number(1.0, 65535.0, "", 8000.0), empty: None },
            Param { id: "address", name: "Adresse OSC", kind: Kind::Text, empty: None },
            Param { id: "values", name: "Valeurs", kind: Kind::Text, empty: Some("Aucune") },
        ],
    ),
];

pub fn command(id: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// Le plugin d'une commande.
pub fn app_of(cmd: &str) -> Option<&str> {
    cmd.split_once('.').map(|c| c.0)
}

/// Les commandes dont un bouton peut afficher l'état.
pub fn tells(cmd: &str) -> bool {
    command(cmd).is_some_and(|c| {
        app_of(c.id).is_some() && !["sound.stopAll", "sound.fadeAll", "graphics.clear"].contains(&c.id)
    })
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn l<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v[k].as_array().map_or(&[], Vec::as_slice)
}
fn n(v: &Value, k: &str) -> i64 {
    v[k].as_i64().or(v[k].as_f64().map(|f| f as i64)).unwrap_or(0)
}

/// Un choix d'une liste ; `of` : seulement avec ce player, ce canal.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Choice {
    pub v: String,
    pub l: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
}

fn choice(v: impl Into<String>, l: impl Into<String>) -> Choice {
    Choice { v: v.into(), l: l.into(), of: None }
}

/// Le nom d'une voie d'Air : le sien, sinon « Player A ».
pub fn voice(c: &Value) -> String {
    let (id, name) = (s(c, "id"), s(c, "name"));
    match (name.is_empty(), s(c, "kind")) {
        (false, _) => name.into(),
        (_, "recorder") => format!("Recorder {id}"),
        _ => format!("Player {id}"),
    }
}

/// Les choix d'une liste, d'après l'état du plugin.
pub fn choices(app: &str, of: &str, v: &Value) -> Vec<Choice> {
    let named = |k: &str| l(v, k).iter().map(|x| choice(s(x, "id"), s(x, "name"))).collect::<Vec<_>>();
    match (app, of) {
        ("air", "player" | "recorder") => {
            l(v, "channels").iter().filter(|c| s(c, "kind") == of).map(|c| choice(s(c, "id"), voice(c))).collect()
        }
        ("air", "item") => l(v, "channels")
            .iter()
            .flat_map(|c| {
                l(c, "playlist")
                    .iter()
                    .map(|i| Choice { of: Some(s(c, "id").into()), ..choice(s(i, "id"), s(i, "name")) })
            })
            .collect(),
        ("sound", "room") => l(v, "rooms").iter().map(|r| choice(s(r, "name"), s(r, "name"))).collect(),
        ("sound", "cart") => {
            let rooms = l(v, "rooms");
            let mut out = vec![];
            for r in rooms {
                for p in l(v, "pages").iter().filter(|p| s(p, "room").is_empty() || s(p, "room") == s(r, "name")) {
                    for c in l(p, "carts") {
                        let name = format!("{} · {}", s(p, "name"), s(c, "name"));
                        let name = if rooms.len() > 1 { format!("{} · {name}", s(r, "name")) } else { name };
                        out.push(choice(format!("{}/{}", s(r, "name"), s(c, "id")), name));
                    }
                }
            }
            out
        }
        ("graphics", "channel") => named("channels"),
        ("graphics", "gfx") => l(v, "channels")
            .iter()
            .flat_map(|c| {
                l(c, "items").iter().map(|i| Choice { of: Some(s(c, "id").into()), ..choice(s(i, "id"), s(i, "name")) })
            })
            .collect(),
        ("call", "line") => {
            l(v, "channels").iter().map(|c| choice(n(c, "n").to_string(), format!("Call {}", n(c, "n")))).collect()
        }
        ("multiview", "memory") => l(v, "screens")
            .iter()
            .flat_map(|x| {
                l(x, "memories").iter().map(|m| {
                    choice(format!("{}/{}", s(x, "id"), s(m, "id")), format!("{} · {}", s(x, "name"), s(m, "name")))
                })
            })
            .collect(),
        ("multiview", "screen") => named("screens"),
        ("multiview", "source") => named("sources"),
        ("display", "place") => l(&v["state"], "places").iter().map(|x| choice(s(x, "id"), s(x, "name"))).collect(),
        ("display", "door") => {
            let place =
                |id: &str| l(&v["state"], "places").iter().find(|p| s(p, "id") == id).map_or("", |p| s(p, "name"));
            l(&v["state"], "screens")
                .iter()
                .map(|x| choice(s(x, "id"), [place(s(x, "place")), s(x, "name")].join(" · ").trim_start_matches(" · ")))
                .collect()
        }
        ("display", "red") => vec![choice("on", "Allumé"), choice("off", "Éteint"), choice("auto", "Automatique")],
        ("livecut", "recorder") | ("restream", "program") => named("recorders"),
        ("livecut", "mode") => {
            vec![choice("continuous", "En continu"), choice("slots", "Programmé"), choice("off", "Arrêté")]
        }
        ("restream", "destination") => named("destinations"),
        _ => vec![],
    }
}

/// Ce que l'éditeur propose : les plugins actifs, leurs commandes et leurs choix.
pub fn catalog(states: &[(&'static str, Value)], newsroom: bool) -> Value {
    let one = |c: &Command, state: &Value| {
        let app = app_of(c.id).unwrap_or_default();
        let params: Vec<Value> = c
            .params
            .iter()
            .map(|p| match p.kind {
                Kind::Pick(of) => {
                    json!({ "id": p.id, "name": p.name, "kind": "pick", "empty": p.empty, "options": choices(app, of, state) })
                }
                Kind::Text => json!({ "id": p.id, "name": p.name, "kind": "text", "empty": p.empty }),
                Kind::Number(min, max, unit, start) => {
                    json!({ "id": p.id, "name": p.name, "kind": "number", "min": min, "max": max, "unit": unit, "start": start })
                }
            })
            .collect();
        json!({ "id": c.id, "name": c.name, "params": params, "tells": tells(c.id) })
    };
    let of = |app: Option<&str>, state: &Value| {
        COMMANDS.iter().filter(|c| app_of(c.id) == app).map(|c| one(c, state)).collect::<Vec<_>>()
    };
    let mut apps: Vec<Value> = states
        .iter()
        .map(|(id, state)| {
            let name = APPS.iter().find(|a| a.0 == *id).map_or("", |a| a.1);
            json!({ "id": id, "name": name, "commands": of(Some(id), state) })
        })
        .collect();
    if newsroom {
        apps.push(json!({ "id": "newsroom", "name": "Newsroom", "commands": of(Some("newsroom"), &Value::Null) }));
    }
    let players = states.iter().find(|x| x.0 == "air").map(|x| choices("air", "player", &x.1)).unwrap_or_default();
    json!({ "apps": apps, "own": of(None, &Value::Null), "players": players })
}

/// Une demande à un plugin.
#[derive(Debug, PartialEq)]
pub struct Ask {
    pub method: &'static str,
    pub path: String,
    pub body: Option<Value>,
}

fn post(path: String, body: Value) -> Result<Ask, String> {
    Ok(Ask { method: "POST", path, body: Some(body) })
}

/// Un choix gardé dans un bouton.
fn arg<'a>(args: &'a Map<String, Value>, k: &str) -> Result<&'a str, String> {
    args.get(k).and_then(Value::as_str).filter(|x| !x.is_empty()).ok_or_else(|| "this action is not complete".into())
}
fn num(args: &Map<String, Value>, k: &str, or: f64) -> f64 {
    args.get(k)
        .and_then(|v| v.as_f64().or_else(|| v.as_str()?.replace(',', ".").parse().ok()))
        .filter(|x| x.is_finite())
        .unwrap_or(or)
}

/// Les identifiants en texte : Air et Sound en ont en chiffres.
fn ids(v: &mut Value) {
    match v {
        Value::Array(l) => l.iter_mut().for_each(ids),
        Value::Object(m) => {
            for (k, x) in m {
                if x.is_number() && ["id", "item"].contains(&k.as_str()) {
                    *x = x.to_string().into();
                } else {
                    ids(x);
                }
            }
        }
        _ => {}
    }
}

const GONE: &str = "this is no longer here";

fn find<'a>(v: &'a [Value], k: &str, id: &str) -> Result<&'a Value, String> {
    v.iter().find(|x| s(x, k) == id).ok_or_else(|| GONE.into())
}

/// La page et la place d'un son, d'après « régie/son ».
fn cart<'a>(args: &'a Map<String, Value>, v: &'a Value) -> Result<(&'a str, &'a Value, &'a Value), String> {
    let (room, id) = arg(args, "cart")?.rsplit_once('/').ok_or(GONE)?;
    let at = |p: &'a Value| l(p, "carts").iter().find(|c| s(c, "id") == id).map(|c| (room, p, c));
    l(v, "pages").iter().find_map(at).ok_or_else(|| GONE.into())
}

/// Ce son dans les lecteurs de la régie.
fn deck<'a>(room: &str, cart: &str, v: &'a Value) -> Option<&'a Value> {
    let r = l(v, "rooms").iter().find(|r| s(r, "name") == room)?;
    l(r, "playing").iter().find(|d| s(d, "cart") == cart)
}

/// La demande d'une commande, d'après l'état du plugin ; aucune : il n'y a rien à faire.
pub fn ask(cmd: &str, args: &Map<String, Value>, v: &Value) -> Result<Option<Ask>, String> {
    let one = |r: Result<Ask, String>| r.map(Some);
    match cmd {
        "air.play" | "air.load" => {
            let c = find(l(v, "channels"), "id", arg(args, "player")?)?;
            let index = match arg(args, "item") {
                Ok(id) => Some(l(c, "playlist").iter().position(|i| s(i, "id") == id).ok_or(GONE)?),
                Err(e) if cmd == "air.load" => return Err(e),
                Err(_) => None,
            };
            one(post(format!("/api/channels/{}/cmd", enc(s(c, "id"))), json!({ "cmd": &cmd[4..], "index": index })))
        }
        "air.pause" | "air.stop" | "air.next" => {
            one(post(format!("/api/channels/{}/cmd", enc(arg(args, "player")?)), json!({ "cmd": &cmd[4..] })))
        }
        "air.rec" | "air.recStop" => {
            one(post(format!("/api/channels/{}/cmd", enc(arg(args, "recorder")?)), json!({ "cmd": &cmd[4..] })))
        }
        "sound.play" | "sound.toggle" => {
            let (room, p, c) = cart(args, v)?;
            // La même demande arrête un son qui joue.
            if cmd == "sound.play" && deck(room, s(c, "id"), v).is_some() {
                return Ok(None);
            }
            one(post(format!("/api/rooms/{}/play", enc(room)), json!({ "page": p["id"], "slot": n(c, "slot") - 1 })))
        }
        "sound.stop" | "sound.fade" | "sound.level" => {
            let (room, _, c) = cart(args, v)?;
            let Some(d) = deck(room, s(c, "id"), v) else { return Ok(None) };
            let body = match cmd {
                "sound.stop" => json!({ "cmd": "stop" }),
                "sound.fade" => json!({ "cmd": "fade" }),
                _ => json!({ "cmd": "fader", "db": num(args, "db", -20.0).clamp(-60.0, 6.0) }),
            };
            one(post(format!("/api/rooms/{}/decks/{}", enc(room), s(d, "id")), body))
        }
        "sound.stopAll" => one(post(format!("/api/rooms/{}/all", enc(arg(args, "room")?)), json!({ "cmd": "stop" }))),
        "sound.fadeAll" => one(post(format!("/api/rooms/{}/all", enc(arg(args, "room")?)), json!({ "cmd": "fade" }))),
        "graphics.take" => {
            let c = find(l(v, "channels"), "id", arg(args, "channel")?)?;
            let i = find(l(c, "items"), "id", arg(args, "item")?)?;
            one(post(format!("/api/v1/{}/take/{}", enc(s(c, "id")), enc(s(i, "id"))), json!({})))
        }
        "graphics.out" => {
            let c = find(l(v, "channels"), "id", arg(args, "channel")?)?;
            let id = arg(args, "item")?;
            // Retirer la zone où il est : rien si un autre l'a remplacé.
            let z = l(c, "zones").iter().find(|z| z["onAir"] == true && s(&z["item"], "id") == id);
            let Some(z) = z else { return Ok(None) };
            one(post(format!("/api/v1/{}/out/{}", enc(s(c, "id")), enc(s(z, "id"))), json!({})))
        }
        "graphics.next" => one(post(format!("/api/v1/{}/next", enc(arg(args, "channel")?)), json!({}))),
        "graphics.clear" => one(post(format!("/api/v1/{}/out", enc(arg(args, "channel")?)), json!({}))),
        "call.place" => {
            let line: i64 = arg(args, "line")?.parse().map_err(|_| GONE)?;
            let g = l(v, "waiting").first().ok_or("no guest is waiting")?;
            one(post("/api/place".into(), json!({ "guest": g["id"], "ch": line })))
        }
        "call.mute" | "call.unmute" => {
            one(post(format!("/api/channels/{}", enc(arg(args, "line")?)), json!({ "mute": cmd == "call.mute" })))
        }
        "call.hang" => one(post(format!("/api/channels/{}/hang", enc(arg(args, "line")?)), json!({}))),
        "multiview.recall" => {
            let (x, m) = arg(args, "memory")?.split_once('/').ok_or(GONE)?;
            one(post(format!("/api/screens/{}/memories/{}/recall", enc(x), enc(m)), json!({})))
        }
        "multiview.sound" => Ok(Some(Ask {
            method: "PUT",
            path: format!("/api/screens/{}/sound", enc(arg(args, "screen")?)),
            body: Some(json!({ "source": arg(args, "source")? })),
        })),
        "display.air" => {
            one(post(format!("/api/places/{}/air", enc(arg(args, "place")?)), json!({ "mode": arg(args, "red")? })))
        }
        "display.message" => {
            let text = args.get("text").and_then(Value::as_str).unwrap_or_default();
            let minutes = num(args, "minutes", 0.0).clamp(0.0, 240.0) as u32;
            one(post(
                format!("/api/screens/{}/message", enc(arg(args, "door")?)),
                json!({ "text": text, "minutes": minutes }),
            ))
        }
        "livecut.rec" => one(post(
            format!("/api/recorders/{}/recording", enc(arg(args, "recorder")?)),
            json!({ "mode": arg(args, "mode")? }),
        )),
        "restream.start" => one(post(
            "/api/streams".into(),
            json!({ "destination": arg(args, "destination")?, "source": arg(args, "program")? }),
        )),
        "restream.stop" => Ok(Some(Ask {
            method: "DELETE",
            path: format!("/api/streams/{}", enc(arg(args, "destination")?)),
            body: None,
        })),
        _ => Err("this action does not exist".into()),
    }
}

/// Ce qu'un bouton affiche : un mot, sa couleur (`air`, `ok`, `next`, `warn`), jusqu'à quand (ms) ou combien de temps.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Tell {
    pub text: String,
    #[serde(skip_serializing_if = "str::is_empty")]
    pub tone: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    /// En secondes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secs: Option<i64>,
}

fn say(text: impl Into<String>, tone: &'static str) -> Option<Tell> {
    Some(Tell { text: text.into(), tone, ..Tell::default() })
}

/// La durée d'une vidéo de la playlist, entre ses points.
fn length(i: &Value) -> i64 {
    i["outMs"].as_i64().unwrap_or_else(|| n(i, "durMs")) - n(i, "inMs")
}

/// Une voie d'Air : ce qui passe, jusqu'à quand.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub state: String,
    pub clip: String,
    /// La durée, ce qui reste (à l'arrêt), quand elle finit (en lecture), en ms.
    pub total: i64,
    pub left: i64,
    pub until: Option<i64>,
    pub error: String,
}

pub fn player(c: &Value, now: i64) -> Player {
    let p = &c["play"];
    let state = s(p, "state");
    let list = l(c, "playlist");
    let i = p["item"].as_str().and_then(|id| list.iter().find(|i| s(i, "id") == id));
    let end = p["outMs"].as_i64().unwrap_or_else(|| i.map_or(0, |i| n(i, "durMs")));
    let total = (end - n(p, "inMs")).max(0);
    let left = (end - n(p, "posMs")).clamp(0, total);
    Player {
        id: s(c, "id").into(),
        name: voice(c),
        state: state.into(),
        clip: i.map(|i| s(i, "name").to_string()).unwrap_or_default(),
        total,
        left: if state == "playing" { 0 } else { left },
        until: (state == "playing").then_some(now + left),
        error: s(p, "error").into(),
    }
}

/// Refusé parce qu'un autre poste commande déjà.
pub fn held(why: &str) -> bool {
    ["this channel is controlled by ", "in the hands of "].iter().any(|x| why.starts_with(x))
        || why.ends_with(" has control of this channel")
}

/// Où agit cette commande : la voie d'Air, le canal de Graphics, la régie de Sound.
pub fn place(cmd: &str, args: &Map<String, Value>) -> String {
    let a = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or_default();
    match app_of(cmd) {
        Some("air") => [a("player"), a("recorder")].into_iter().find(|x| !x.is_empty()).unwrap_or_default().into(),
        Some("sound") => a("cart").rsplit_once('/').map_or(a("room"), |x| x.0).into(),
        Some("graphics") => a("channel").into(),
        _ => String::new(),
    }
}

/// Prendre la main, comme dans la page du plugin.
pub fn hand(app: &str, at: &str) -> Option<Ask> {
    let of = match app {
        "air" | "graphics" => "channels",
        "sound" => "rooms",
        _ => return None,
    };
    (!at.is_empty()).then(|| post(format!("/api/{of}/{}/hand", enc(at)), json!({})).ok()).flatten()
}

/// Ce qui arrête ou retire : son bouton dit l'état, sans s'allumer.
fn ends(cmd: &str, args: &Map<String, Value>) -> bool {
    ["air.pause", "air.stop", "air.recStop", "sound.stop", "sound.fade", "graphics.out", "call.hang", "restream.stop"]
        .contains(&cmd)
        || (cmd == "display.air" && args.get("red") != Some(&json!("on")))
        || (cmd == "livecut.rec" && args.get("mode") == Some(&json!("off")))
}

/// L'état que dit une commande.
pub fn tell(cmd: &str, args: &Map<String, Value>, v: &Value, now: i64) -> Option<Tell> {
    let mut t = state(cmd, args, v, now)?;
    if ends(cmd, args) && t.tone != "warn" {
        t.tone = "";
    }
    Some(t)
}

fn state(cmd: &str, args: &Map<String, Value>, v: &Value, now: i64) -> Option<Tell> {
    let a = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or_default();
    match app_of(cmd)? {
        "air" if cmd.starts_with("air.rec") => {
            let c = find(l(v, "channels"), "id", a("recorder")).ok()?;
            if c["rec"]["active"] == true {
                say("Enregistre", "air")
            } else {
                say("Arrêté", "")
            }
        }
        "air" => {
            let c = find(l(v, "channels"), "id", a("player")).ok()?;
            let p = player(c, now);
            let mine = a("item").is_empty() || c["play"]["item"].as_str() == Some(a("item"));
            if !p.error.is_empty() && mine {
                return say("En erreur", "warn");
            }
            let secs = |ms: i64| Some((ms + 500) / 1000);
            match p.state.as_str() {
                "playing" if mine => Some(Tell { text: "Antenne".into(), tone: "air", until: p.until, secs: None }),
                "paused" | "held" if mine => {
                    Some(Tell { text: "En pause".into(), tone: "ok", until: None, secs: secs(p.left) })
                }
                "idle" if mine && a("item").is_empty() => say("Vide", ""),
                _ if mine => Some(Tell { text: "Prêt".into(), tone: "next", until: None, secs: secs(p.left) }),
                _ => {
                    let i = l(c, "playlist").iter().find(|i| s(i, "id") == a("item"));
                    i.map_or_else(
                        || say("Plus dans la liste", "warn"),
                        |i| {
                            if i["missing"] == true {
                                say("Vidéo absente", "warn")
                            } else {
                                Some(Tell { secs: secs(length(i)), ..Tell::default() })
                            }
                        },
                    )
                }
            }
        }
        "sound" => {
            let Ok((room, _, c)) = cart(args, v) else { return say("Plus dans Sound", "warn") };
            match deck(room, s(c, "id"), v) {
                Some(d) if d["paused"] == true => say("En pause", "ok"),
                Some(d) if d["loop"] == true => say("En boucle", "ok"),
                Some(d) => {
                    Some(Tell { text: "En lecture".into(), tone: "ok", until: Some(now + n(d, "leftMs")), secs: None })
                }
                None => {
                    Some(Tell { text: "Prêt".into(), secs: Some((n(c, "durMs") + 500) / 1000), ..Tell::default() })
                }
            }
        }
        "graphics" => {
            let c = find(l(v, "channels"), "id", a("channel")).ok()?;
            if cmd == "graphics.next" {
                return say(if c["next"].is_null() { "Rien à suivre" } else { s(&c["next"], "name") }, "");
            }
            let Ok(i) = find(l(c, "items"), "id", a("item")) else { return say("Plus dans Graphics", "warn") };
            match s(i, "tally") {
                "pgm" => say("À l’antenne", "air"),
                "pvw" | "cue" => say("Suivant", "next"),
                _ => say("Prêt", ""),
            }
        }
        "call" => {
            let line = a("line");
            let c = l(v, "channels").iter().find(|c| n(c, "n").to_string() == line)?;
            let g = &c["guest"];
            if g.is_null() {
                let k = l(v, "waiting").len();
                return if k > 0 { say(format!("{k} en attente"), "next") } else { say("Libre", "") };
            }
            let who = g["name"].as_str().or(g.as_str()).unwrap_or("Connecté").to_string();
            match (c["mute"] == true, s(c, "tally")) {
                (true, _) => say(format!("{who} · son coupé"), "warn"),
                (_, "pgm") => say(who, "air"),
                _ => say(who, "ok"),
            }
        }
        "multiview" if cmd == "multiview.recall" => {
            let (x, m) = a("memory").split_once('/')?;
            let x = find(l(v, "screens"), "id", x).ok()?;
            if x["memory"].as_str() == Some(m) {
                say("Affichée", "ok")
            } else {
                say("", "")
            }
        }
        "multiview" => {
            let x = find(l(v, "screens"), "id", a("screen")).ok()?;
            if x["layout"]["sound"].as_str() == Some(a("source")) {
                say("Écoutée", "ok")
            } else {
                say("", "")
            }
        }
        "display" if cmd == "display.air" => {
            let p = find(l(&v["state"], "places"), "id", a("place")).ok()?;
            if p["air"] == true {
                say("Allumé", "air")
            } else {
                say("Éteint", "")
            }
        }
        "display" => {
            let x = find(l(&v["state"], "screens"), "id", a("door")).ok()?;
            let on = x["message"].as_object().is_some_and(|m| m.get("text").and_then(Value::as_str) == Some(a("text")));
            if on && !a("text").is_empty() {
                say("Affiché", "ok")
            } else {
                say("", "")
            }
        }
        "livecut" => {
            let r = find(l(v, "recorders"), "id", a("recorder")).ok()?;
            if r["enabled"] == true {
                say("Enregistre", "air")
            } else {
                say("Arrêté", "")
            }
        }
        "restream" => {
            let Some(x) = l(v, "streams").iter().find(|x| s(x, "destination") == a("destination")) else {
                return say("Arrêté", "");
            };
            match s(x, "state") {
                "live" => say("En direct", "air"),
                "failed" => say("En erreur", "warn"),
                _ => say("Connexion", "next"),
            }
        }
        _ => None,
    }
}

/// Un message OSC 1.0 : l'adresse, puis des entiers, des nombres à virgule, `true`, `false` ou des textes.
pub fn osc(address: &str, values: &str) -> Result<Vec<u8>, String> {
    if !address.starts_with('/') || address.contains(char::is_whitespace) {
        return Err("an OSC address starts with /".into());
    }
    let text = |out: &mut Vec<u8>, t: &str| {
        out.extend(t.bytes().filter(|b| *b != 0));
        out.resize(out.len() / 4 * 4 + 4, 0);
    };
    let (mut tags, mut data) = (String::from(","), Vec::new());
    for w in words(values) {
        if let Ok(i) = w.parse::<i32>() {
            tags.push('i');
            data.extend(i.to_be_bytes());
        } else if let Some(f) = w.replace(',', ".").parse::<f32>().ok().filter(|f| f.is_finite()) {
            tags.push('f');
            data.extend(f.to_be_bytes());
        } else if w == "true" || w == "false" {
            tags.push(if w == "true" { 'T' } else { 'F' });
        } else {
            tags.push('s');
            text(&mut data, &w);
        }
    }
    let mut out = Vec::new();
    text(&mut out, address);
    text(&mut out, &tags);
    out.extend(data);
    Ok(out)
}

/// Des mots séparés par des blancs ; « entre guillemets » : un seul.
fn words(t: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut any) = (vec![], String::new(), false, false);
    for c in t.chars() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    fn air() -> Value {
        json!({ "channels": [
            { "id": "A", "kind": "player", "name": "", "rec": { "active": false },
              "playlist": [{ "id": "i1", "name": "Un", "inMs": 0, "outMs": null, "durMs": 60_000 }, { "id": "i2", "name": "Lyon", "inMs": 2000, "outMs": 104_000, "durMs": 200_000 }],
              "play": { "state": "playing", "item": "i2", "posMs": 12_000, "inMs": 2000, "outMs": 104_000 } },
            { "id": "R", "kind": "recorder", "name": "Direct", "playlist": [], "play": { "state": "idle" }, "rec": { "active": true } },
        ] })
    }

    #[test]
    fn every_command_is_one_of_an_app_control_reads() {
        for c in COMMANDS {
            match app_of(c.id) {
                None => assert!(["wait", "osc"].contains(&c.id)),
                Some("newsroom") => {}
                Some(a) => assert!(APPS.iter().any(|x| x.0 == a), "{}", c.id),
            }
            if app_of(c.id).is_some_and(|a| a != "newsroom") {
                let e = ask(c.id, &Map::new(), &json!({}));
                assert_ne!(e, Err("this action does not exist".into()), "{}", c.id);
            }
        }
    }

    #[test]
    fn air_players() {
        let v = air();
        let a = ask("air.play", &args(json!({ "player": "A", "item": "i1" })), &v).unwrap().unwrap();
        assert_eq!((a.path.as_str(), a.body.unwrap()), ("/api/channels/A/cmd", json!({ "cmd": "play", "index": 0 })));
        let a = ask("air.play", &args(json!({ "player": "A" })), &v).unwrap().unwrap();
        assert_eq!(a.body.unwrap(), json!({ "cmd": "play", "index": null }));
        assert!(ask("air.play", &args(json!({ "player": "A", "item": "gone" })), &v).is_err());
        assert!(ask("air.load", &args(json!({ "player": "A" })), &v).is_err());
        let t = tell("air.play", &args(json!({ "player": "A", "item": "i2" })), &v, 1000).unwrap();
        assert_eq!((t.tone, t.until), ("air", Some(93_000)));
        let t = tell("air.stop", &args(json!({ "player": "A" })), &v, 1000).unwrap();
        assert_eq!((t.tone, t.until), ("", Some(93_000)));
        let t = tell("air.play", &args(json!({ "player": "A", "item": "i1" })), &v, 1000).unwrap();
        assert_eq!((t.tone, t.secs), ("", Some(60)));
        assert_eq!(tell("air.rec", &args(json!({ "recorder": "R" })), &v, 0).unwrap().tone, "air");
        let p = player(&v["channels"][0], 1000);
        assert_eq!((p.name.as_str(), p.clip.as_str(), p.total, p.until), ("Player A", "Lyon", 102_000, Some(93_000)));
        assert_eq!(choices("air", "recorder", &v), [choice("R", "Direct")]);
        assert_eq!(choices("air", "item", &v)[1].of.as_deref(), Some("A"));
    }

    #[test]
    fn hands() {
        assert!(
            held("this channel is controlled by Régie 2")
                && held("in the hands of Léa")
                && held("Régie 2 has control of this channel")
                && !held("no such channel")
        );
        assert_eq!(place("air.play", &args(json!({ "player": "A" }))), "A");
        assert_eq!(place("sound.play", &args(json!({ "cart": "Régie A/c1" }))), "Régie A");
        assert_eq!(place("sound.stopAll", &args(json!({ "room": "Régie A" }))), "Régie A");
        assert_eq!(hand("sound", "Régie A").unwrap().path, "/api/rooms/R%C3%A9gie%20A/hand");
        assert!(hand("call", "x").is_none() && hand("air", "").is_none());
    }

    #[test]
    fn ids_are_texts() {
        let mut v = json!({ "l": [{ "id": 1798376864316u64, "n": 2 }], "play": { "item": 3 } });
        ids(&mut v);
        assert_eq!(v, json!({ "l": [{ "id": "1798376864316", "n": 2 }], "play": { "item": "3" } }));
    }

    #[test]
    fn sounds() {
        let v = json!({
            "rooms": [{ "id": "regie-a", "name": "Régie A", "playing": [{ "id": "7", "cart": "c1", "leftMs": 5000 }] }],
            "pages": [{ "id": "p", "name": "Jingles", "room": "", "carts": [{ "slot": 1, "id": "c1", "name": "Tapis", "durMs": 9000 }, { "slot": 3, "id": "c2", "name": "Virgule", "durMs": 4000 }] }],
        });
        assert_eq!(choices("sound", "cart", &v)[1], choice("Régie A/c2", "Jingles · Virgule"));
        let one = |c: &str| args(json!({ "cart": c, "db": "-20" }));
        assert_eq!(ask("sound.play", &one("Régie A/c1"), &v), Ok(None), "it plays already");
        let a = ask("sound.play", &one("Régie A/c2"), &v).unwrap().unwrap();
        assert_eq!(
            (a.path.as_str(), a.body.unwrap()),
            ("/api/rooms/R%C3%A9gie%20A/play", json!({ "page": "p", "slot": 2 }))
        );
        let a = ask("sound.level", &one("Régie A/c1"), &v).unwrap().unwrap();
        assert_eq!(
            (a.path.as_str(), a.body.unwrap()),
            ("/api/rooms/R%C3%A9gie%20A/decks/7", json!({ "cmd": "fader", "db": -20.0 }))
        );
        assert_eq!(ask("sound.fade", &one("Régie A/c2"), &v), Ok(None));
        assert!(ask("sound.play", &one("Régie A/gone"), &v).is_err());
        assert_eq!(tell("sound.play", &one("Régie A/c1"), &v, 0).unwrap().until, Some(5000));
        assert_eq!(tell("sound.play", &one("Régie A/c2"), &v, 0).unwrap().secs, Some(4));
    }

    #[test]
    fn a_graphic_leaves_only_its_own_zone() {
        let v = json!({ "channels": [{ "id": "1", "name": "PGM", "next": null,
            "items": [{ "id": "a", "name": "Titre", "tally": "pgm" }, { "id": "b", "name": "Bandeau", "tally": "off" }],
            "zones": [{ "id": "z1", "onAir": true, "item": { "id": "a", "name": "Titre" } }, { "id": "z2", "onAir": false, "item": null }] }] });
        let one = |i: &str| args(json!({ "channel": "1", "item": i }));
        assert_eq!(ask("graphics.out", &one("a"), &v).unwrap().unwrap().path, "/api/v1/1/out/z1");
        assert_eq!(ask("graphics.out", &one("b"), &v), Ok(None));
        assert_eq!(ask("graphics.take", &one("b"), &v).unwrap().unwrap().path, "/api/v1/1/take/b");
        assert_eq!(tell("graphics.take", &one("a"), &v, 0).unwrap().tone, "air");
    }

    #[test]
    fn an_osc_message() {
        let m = osc("/a", "1 0,5 true \"deux mots\"").unwrap();
        assert_eq!(&m[..12], b"/a\0\0,ifTs\0\0\0");
        assert_eq!(&m[12..16], &1i32.to_be_bytes());
        assert_eq!(&m[16..20], &0.5f32.to_be_bytes());
        assert_eq!(&m[20..], b"deux mots\0\0\0");
        assert_eq!(osc("/abc", "").unwrap(), b"/abc\0\0\0\0,\0\0\0");
        assert!(osc("abc", "").is_err());
        assert_eq!(words(" a  \"b c\" \"\""), ["a", "b c", ""]);
    }
}
