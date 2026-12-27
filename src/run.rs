//! Un bouton qu'on appuie : ses actions, l'une après l'autre, au nom de la personne.
use serde_json::{json, Value};
use std::{net::ToSocketAddrs, time::Duration};

use crate::{
    core::{Hand, No},
    model::{Step, WAIT},
    plugs, rundown, App,
};

/// Une action qui n'est pas passée : laquelle, chez qui, pourquoi.
#[derive(Debug, PartialEq)]
pub struct Miss {
    pub step: usize,
    pub app: String,
    pub why: String,
    /// Le canal ou la régie qu'un autre poste commande : la main peut s'y prendre.
    pub held: String,
}

/// Ce que Newsroom doit faire de son conducteur.
pub fn story(app: &App, panel: &str, op: &str, by: &Hand) -> Result<(), No> {
    let id = rundown::of(app, panel).ok_or(No(404, "no rundown to follow".into()))?;
    let op = if op == "next" && !on_air(app, &id) { "start" } else { op };
    let op = match op {
        "start" => "airStart",
        "next" => "airNext",
        _ => "airStop",
    };
    let path = format!("/api/rundowns/{}/ops", crate::core::enc(&id));
    app.core.ask("newsroom", "POST", &path, Some(&json!({ "ops": [{ "op": op }] })), Some(by))?;
    app.nudge.ring();
    Ok(())
}

fn on_air(app: &App, id: &str) -> bool {
    let d = app.day.read().unwrap();
    d.docs.get(id).is_some_and(|x| x["rundown"]["air"].is_object())
}

/// Une commande à un plugin.
pub fn command(app: &App, cmd: &str, args: &serde_json::Map<String, Value>, by: &Hand) -> Result<(), No> {
    let id = plugs::app_of(cmd).unwrap_or_default();
    let v = app.plugs.fresh(app, id)?;
    let Some(a) = plugs::ask(cmd, args, &v).map_err(|e| No(400, e))? else { return Ok(()) };
    app.core.ask(id, a.method, &a.path, a.body.as_ref(), Some(by))?;
    app.nudge.ring();
    Ok(())
}

fn osc(args: &serde_json::Map<String, Value>) -> Result<(), String> {
    let text = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or_default().trim();
    let port = args.get("port").and_then(|v| v.as_f64()).unwrap_or(0.0) as u16;
    if text("host").is_empty() || port == 0 {
        return Err("this action is not complete".into());
    }
    let m = plugs::osc(text("address"), text("values"))?;
    let to = (text("host"), port).to_socket_addrs().ok().and_then(|mut l| l.next()).ok_or("this device is unknown")?;
    let from = if to.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
    std::net::UdpSocket::bind(from).and_then(|s| s.send_to(&m, to)).map_err(|e| e.to_string())?;
    Ok(())
}

fn one(app: &App, panel: &str, s: &Step, by: &Hand) -> Result<(), No> {
    match s.cmd.as_str() {
        "wait" => {
            let secs = s.args.get("secs").and_then(Value::as_f64).unwrap_or(0.0);
            std::thread::sleep(Duration::from_secs_f64(secs.clamp(0.0, WAIT)));
            Ok(())
        }
        "osc" => osc(&s.args).map_err(|e| No(400, e)),
        c if c.starts_with("newsroom.") => story(app, panel, &c[9..], by),
        c => command(app, c, &s.args, by),
    }
}

/// Toutes les actions ; une qui ne passe pas n'arrête pas les autres.
pub fn all(app: &App, panel: &str, steps: &[Step], by: &Hand) -> Vec<Miss> {
    let mut out = vec![];
    for (i, s) in steps.iter().enumerate() {
        if let Err(No(code, why)) = one(app, panel, s, by) {
            let why = if why.is_empty() { format!("HTTP {code}") } else { why };
            let held = if plugs::held(&why) { plugs::place(&s.cmd, &s.args) } else { String::new() };
            out.push(Miss { step: i, app: plugs::app_of(&s.cmd).unwrap_or(&s.cmd).into(), why, held });
        }
    }
    out
}
