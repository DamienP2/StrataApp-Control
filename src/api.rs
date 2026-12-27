//! L'API des pages (`/api`), avec une session du Core ; un droit par geste.
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};

use crate::{
    blocking, live,
    model::{self, Button, Page, Panel, Step},
    new_id, now_ms, plugs, run, state,
    user::{self, User},
    ApiResult, App,
};

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/api/me", get(me))
        .route("/api/state", get(wall))
        .route("/api/live", get(live::open))
        .route("/api/catalog", get(catalog))
        .route("/api/try", post(attempt))
        .route("/api/panels", post(add_panel))
        .route("/api/panels/{p}", put(set_panel).delete(del_panel))
        .route("/api/panels/{p}/rundown", post(rundown))
        .route("/api/panels/{p}/follow", post(follow))
        .route("/api/panels/{p}/players/{ch}/{cmd}", post(player))
        .route("/api/panels/{p}/buttons/{b}/press", post(press))
        .route("/api/hand", post(take_hand))
        .route("/api/panels/{p}/pages", post(add_page).put(order_pages))
        .route("/api/panels/{p}/pages/{g}", put(set_page).delete(del_page))
        .route("/api/panels/{p}/pages/{g}/buttons", put(set_button))
        .route("/api/panels/{p}/pages/{g}/buttons/{b}", put(move_button).delete(del_button))
}

const DONE: ApiResult<StatusCode> = Ok(StatusCode::NO_CONTENT);

async fn me(headers: HeaderMap, me: User) -> Json<Value> {
    Json(json!({
        "user": me,
        "rights": user::RIGHTS.iter().filter(|r| me.can(r)).collect::<Vec<_>>(),
        "version": env!("CARGO_PKG_VERSION"),
        "cockpit": headers.get("x-strata-cockpit").and_then(|v| v.to_str().ok()),
    }))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Since {
    v: u64,
    panel: String,
}

/// Ce que montre une régie, dès que ce n'est plus ce que la page connaît ; au bout de vingt secondes, rien.
async fn wall(State(s): State<Arc<App>>, _me: User, Query(q): Query<Since>) -> Response {
    let mut bell = s.bell.subscribe();
    let end = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        bell.borrow_and_update();
        let c = s.config();
        // Une régie supprimée, ou pas encore choisie : la première.
        let id = c.panels.iter().find(|p| p.id == q.panel).or(c.panels.first()).map_or("", |p| p.id.as_str());
        if !s.views.watched(id) {
            s.views.here(id);
            s.ring();
        }
        s.views.here(id);
        let now = s.views.get(id).filter(|x| x.0 != q.v);
        let late = tokio::time::Instant::now() >= end;
        if now.is_some() || late {
            let v = now.as_ref().map_or(q.v, |x| x.0);
            let body = json!({ "v": v, "now": now_ms(), "version": env!("CARGO_PKG_VERSION"), "state": now.as_ref().map(|x| &*x.1) });
            return ([(header::CACHE_CONTROL, "no-store")], Json(body)).into_response();
        }
        let _ = tokio::time::timeout_at(end, bell.changed()).await;
    }
}

/// Les plugins actifs, leurs commandes, leurs choix.
async fn catalog(State(s): State<Arc<App>>, me: User) -> ApiResult<Json<Value>> {
    if !me.can(user::BUTTONS) {
        me.need(user::PANELS)?;
    }
    let v = blocking(move || {
        std::thread::scope(|sc| {
            let l: Vec<_> = plugs::APPS.iter().map(|a| (a.0, sc.spawn(|| plugs::read(&s.core, a.0).ok()))).collect();
            let l: Vec<_> = l.into_iter().filter_map(|(id, t)| Some((id, t.join().ok()??))).collect();
            plugs::catalog(&l, s.day.read().unwrap().here)
        })
    })
    .await?;
    Ok(Json(v))
}

fn missed(l: Vec<run::Miss>) -> Json<Value> {
    Json(
        json!({ "missed": l.iter().map(|m| json!({ "step": m.step, "app": m.app, "why": m.why, "held": m.held })).collect::<Vec<_>>() }),
    )
}

async fn press(State(s): State<Arc<App>>, me: User, Path((p, b)): Path<(String, String)>) -> ApiResult<Json<Value>> {
    me.need(user::PRESS)?;
    let c = s.config();
    let panel = c.panels.iter().find(|x| x.id == p);
    let found = panel.and_then(|x| x.pages.iter().flat_map(|g| &g.buttons).find(|x| x.id == b)).cloned();
    let button = found.ok_or((StatusCode::NOT_FOUND, "this is no longer here".to_string()))?;
    if !s.running.lock().unwrap().insert(b.clone()) {
        return Err((StatusCode::CONFLICT, "this button is already running".into()));
    }
    s.ring();
    tracing::info!("{} appuie sur « {} »", me.name, button.name);
    let app = s.clone();
    let r = blocking(move || {
        let out = run::all(&app, &p, &button.steps, &state::hand(&me));
        app.running.lock().unwrap().remove(&b);
        for m in &out {
            tracing::warn!("WARN « {} » : {} : {}", button.name, m.app, m.why);
        }
        out
    })
    .await;
    s.ring();
    Ok(missed(r?))
}

#[derive(Deserialize)]
struct Trial {
    panel: String,
    steps: Vec<Step>,
}

/// Un bouton qu'on écrit, essayé avant de l'enregistrer.
async fn attempt(State(s): State<Arc<App>>, me: User, Json(b): Json<Trial>) -> ApiResult<Json<Value>> {
    me.need(user::BUTTONS)?;
    me.need(user::PRESS)?;
    let steps = model::button(Button { name: "essai".into(), steps: b.steps, ..Button::default() });
    let steps = steps.map_err(|e| crate::bad(&e))?.steps;
    Ok(missed(blocking(move || run::all(&s, &b.panel, &steps, &state::hand(&me))).await?))
}

/// Le refus d'un plugin, tel qu'il l'a dit.
fn told(r: Result<(), crate::core::No>) -> ApiResult<StatusCode> {
    r.map_err(|e| (StatusCode::from_u16(e.0).unwrap_or(StatusCode::BAD_GATEWAY), e.1))?;
    DONE
}

#[derive(Deserialize)]
struct HandBody {
    app: String,
    at: String,
}

/// Prendre la main sur un canal qu'un autre poste commande : le plugin vérifie le droit et le poste.
async fn take_hand(State(s): State<Arc<App>>, me: User, Json(b): Json<HandBody>) -> ApiResult<StatusCode> {
    if !me.can(user::PRESS) && !me.can(user::PLAYERS) {
        me.need(user::PRESS)?;
    }
    let a = plugs::hand(&b.app, &b.at).ok_or((StatusCode::NOT_FOUND, "this is no longer here".to_string()))?;
    tracing::info!("{} prend la main : {} {}", me.name, b.app, b.at);
    told(
        blocking(move || s.core.ask(&b.app, a.method, &a.path, a.body.as_ref(), Some(&state::hand(&me))).map(|_| ()))
            .await?,
    )
}

async fn player(
    State(s): State<Arc<App>>,
    me: User,
    Path((p, ch, cmd)): Path<(String, String, String)>,
) -> ApiResult<StatusCode> {
    me.need(user::PLAYERS)?;
    let known = s.config().panels.iter().any(|x| x.id == p && x.players.contains(&ch));
    if !known || !["play", "pause", "stop", "next"].contains(&cmd.as_str()) {
        return Err((StatusCode::NOT_FOUND, "this is no longer here".into()));
    }
    let args = json!({ "player": ch }).as_object().cloned().unwrap_or_default();
    told(blocking(move || run::command(&s, &format!("air.{cmd}"), &args, &state::hand(&me))).await?)
}

#[derive(Deserialize)]
struct Move {
    /// `next` (démarre s'il n'est pas à l'antenne) ou `stop`.
    op: String,
}

async fn rundown(
    State(s): State<Arc<App>>,
    me: User,
    Path(p): Path<String>,
    Json(b): Json<Move>,
) -> ApiResult<StatusCode> {
    me.need(user::RUNDOWN)?;
    told(blocking(move || run::story(&s, &p, &b.op, &state::hand(&me))).await?)
}

#[derive(Deserialize)]
struct Pick {
    /// L'émission à suivre ; aucune : d'après l'antenne et l'heure.
    show: Option<String>,
}

async fn follow(
    State(s): State<Arc<App>>,
    me: User,
    Path(p): Path<String>,
    Json(b): Json<Pick>,
) -> ApiResult<StatusCode> {
    me.need(user::RUNDOWN)?;
    let mut l = s.chosen.lock().unwrap();
    match b.show {
        Some(x) => l.insert(p, x),
        None => l.remove(&p),
    };
    drop(l);
    s.nudge.ring();
    s.ring();
    DONE
}

#[derive(Deserialize)]
struct Settings {
    name: String,
    #[serde(default)]
    room: String,
    #[serde(default)]
    players: Vec<String>,
    #[serde(default)]
    listen: Vec<String>,
}

impl Settings {
    fn put(self, p: &mut Panel) -> Result<(), String> {
        p.name = model::name(&self.name)?;
        p.room = self.room.trim().chars().take(60).collect();
        p.players = self.players.into_iter().take(4).collect();
        p.listen = self.listen.into_iter().take(40).collect();
        Ok(())
    }
}

async fn add_panel(State(s): State<Arc<App>>, me: User, Json(b): Json<Settings>) -> ApiResult<Json<Value>> {
    me.need(user::PANELS)?;
    let mut p = Panel { id: new_id(), ..Panel::default() };
    p.pages.push(Page { id: new_id(), name: "Émission".into(), buttons: vec![] });
    let id = p.id.clone();
    s.change(|c| {
        if c.panels.len() >= 40 {
            return Err("this is too many".into());
        }
        b.put(&mut p)?;
        c.panels.push(p);
        Ok(())
    })?;
    Ok(Json(json!({ "id": id })))
}

async fn set_panel(
    State(s): State<Arc<App>>,
    me: User,
    Path(p): Path<String>,
    Json(b): Json<Settings>,
) -> ApiResult<StatusCode> {
    me.need(user::PANELS)?;
    s.change(|c| b.put(c.panel(&p)?))?;
    DONE
}

async fn del_panel(State(s): State<Arc<App>>, me: User, Path(p): Path<String>) -> ApiResult<StatusCode> {
    me.need(user::REMOVE)?;
    s.change(|c| {
        c.panels.retain(|x| x.id != p);
        Ok(())
    })?;
    DONE
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

async fn add_page(
    State(s): State<Arc<App>>,
    me: User,
    Path(p): Path<String>,
    Json(b): Json<Named>,
) -> ApiResult<Json<Value>> {
    me.need(user::PAGES)?;
    let id = new_id();
    s.change(|c| {
        let p = c.panel(&p)?;
        if p.pages.len() >= 12 {
            return Err("this is too many".into());
        }
        p.pages.push(Page { id: id.clone(), name: model::name(&b.name)?, buttons: vec![] });
        Ok(())
    })?;
    Ok(Json(json!({ "id": id })))
}

async fn order_pages(
    State(s): State<Arc<App>>,
    me: User,
    Path(p): Path<String>,
    Json(ids): Json<Vec<String>>,
) -> ApiResult<StatusCode> {
    me.need(user::PAGES)?;
    s.change(|c| {
        c.panel(&p)?.pages.sort_by_key(|g| ids.iter().position(|i| *i == g.id).unwrap_or(usize::MAX));
        Ok(())
    })?;
    DONE
}

async fn set_page(
    State(s): State<Arc<App>>,
    me: User,
    Path((p, g)): Path<(String, String)>,
    Json(b): Json<Named>,
) -> ApiResult<StatusCode> {
    me.need(user::PAGES)?;
    s.change(|c| {
        c.panel(&p)?.page(&g)?.name = model::name(&b.name)?;
        Ok(())
    })?;
    DONE
}

async fn del_page(State(s): State<Arc<App>>, me: User, Path((p, g)): Path<(String, String)>) -> ApiResult<StatusCode> {
    me.need(user::REMOVE)?;
    s.change(|c| {
        let p = c.panel(&p)?;
        if p.pages.len() < 2 {
            return Err("a panel keeps one page".into());
        }
        p.pages.retain(|x| x.id != g);
        Ok(())
    })?;
    DONE
}

/// Un bouton, neuf (sans id) ou modifié.
async fn set_button(
    State(s): State<Arc<App>>,
    me: User,
    Path((p, g)): Path<(String, String)>,
    Json(b): Json<Button>,
) -> ApiResult<Json<Value>> {
    me.need(user::BUTTONS)?;
    let id = s.change(|c| {
        let mut b = model::button(b)?;
        let page = c.panel(&p)?.page(&g)?;
        if page.buttons.iter().any(|x| x.at == b.at && x.id != b.id) {
            return Err("this place is taken".into());
        }
        if b.id.is_empty() {
            b.id = new_id();
            let id = b.id.clone();
            page.buttons.push(b);
            return Ok(id);
        }
        let old = page.buttons.iter_mut().find(|x| x.id == b.id).ok_or("this is no longer here")?;
        *old = b;
        Ok(old.id.clone())
    })?;
    Ok(Json(json!({ "id": id })))
}

#[derive(Deserialize)]
struct Place {
    at: u8,
}

/// Un bouton changé de place ; celui qui y était prend la sienne.
async fn move_button(
    State(s): State<Arc<App>>,
    me: User,
    Path((p, g, b)): Path<(String, String, String)>,
    Json(to): Json<Place>,
) -> ApiResult<StatusCode> {
    me.need(user::BUTTONS)?;
    s.change(|c| {
        let page = c.panel(&p)?.page(&g)?;
        let from = page.buttons.iter().find(|x| x.id == b).ok_or("this is no longer here")?.at;
        if to.at >= model::PLACES {
            return Err("this button cannot be kept".into());
        }
        for x in &mut page.buttons {
            if x.id == b {
                x.at = to.at;
            } else if x.at == to.at {
                x.at = from;
            }
        }
        Ok(())
    })?;
    DONE
}

async fn del_button(
    State(s): State<Arc<App>>,
    me: User,
    Path((p, g, b)): Path<(String, String, String)>,
) -> ApiResult<StatusCode> {
    me.need(user::REMOVE)?;
    s.change(|c| {
        c.panel(&p)?.page(&g)?.buttons.retain(|x| x.id != b);
        Ok(())
    })?;
    DONE
}
