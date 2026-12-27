//! Strata Control : la page tactile d'une régie. Un plugin derrière le Core (docs/APPLIS.md du Core) : il écoute
//! sur `STRATA_APP_BIND`, le Core le relaie et dit qui est connecté ; ses commandes aux autres plugins passent
//! par le Core, au nom de la personne qui appuie.
mod api;
mod core;
mod feeds;
mod live;
mod model;
mod plugs;
mod run;
mod rundown;
mod scale;
mod state;
mod strata;
mod user;

use axum::{
    http::{header, HeaderValue, StatusCode, Uri},
    response::{IntoResponse, Response},
    Router,
};
use model::Config;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Condvar, Mutex, RwLock,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use strata_mxl::Mxl;

pub type ApiResult<T> = Result<T, (StatusCode, String)>;

/// Une demande qui ne va pas.
pub fn bad(m: &str) -> (StatusCode, String) {
    (StatusCode::BAD_REQUEST, m.into())
}

/// Du travail bloquant (fichiers, appels au Core) hors des fils d'axum.
pub async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> ApiResult<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

/// L'heure, en millisecondes.
pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Un identifiant neuf, court, sûr dans un chemin.
pub fn new_id() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64);
    format!("{t:x}{:02x}", N.fetch_add(1, Ordering::Relaxed) & 0xff)
}

/// Une sonnette : ceux qui attendent repartent.
#[derive(Default)]
pub struct Nudge(Mutex<u64>, Condvar);

impl Nudge {
    pub fn ring(&self) {
        *self.0.lock().unwrap() += 1;
        self.1.notify_all();
    }

    pub fn wait(&self, most: Duration) {
        let g = self.0.lock().unwrap();
        let was = *g;
        let _ = self.1.wait_timeout_while(g, most, |n| *n == was);
    }
}

pub struct App {
    pub data_dir: PathBuf,
    pub core: core::Core,
    config: RwLock<Arc<Config>>,
    pub zone: RwLock<jiff::tz::TimeZone>,
    pub plugs: state::Plugs,
    pub day: RwLock<rundown::Day>,
    /// L'émission choisie à la main, par régie.
    pub chosen: Mutex<HashMap<String, String>>,
    /// Les boutons dont les actions sont en cours.
    pub running: Mutex<HashSet<String>>,
    pub views: state::Views,
    pub count: AtomicU64,
    /// Sonne quand l'état a changé : les pages qui attendent repartent.
    pub bell: tokio::sync::watch::Sender<u64>,
    /// Relire les plugins maintenant.
    pub nudge: Nudge,
    /// Recalculer l'état maintenant ; revoir les sources maintenant.
    due: Nudge,
    wake: Nudge,
    pub feeds: feeds::Feeds,
    pub shots: live::Shots,
    domain: Mutex<Option<String>>,
    mxl: Mutex<(Option<Arc<Mxl>>, Option<String>)>,
}

impl App {
    pub fn new(data_dir: PathBuf, core_url: &str) -> App {
        App {
            core: core::Core::new(core_url),
            config: RwLock::new(Arc::new(model::load(&data_dir))),
            zone: RwLock::new(jiff::tz::TimeZone::system()),
            plugs: Default::default(),
            day: Default::default(),
            chosen: Default::default(),
            running: Default::default(),
            views: Default::default(),
            // Jamais deux fois le même numéro, même après un redémarrage.
            count: AtomicU64::new(now_ms() as u64),
            bell: tokio::sync::watch::channel(0).0,
            nudge: Default::default(),
            due: Default::default(),
            wake: Default::default(),
            feeds: Default::default(),
            shots: Default::default(),
            domain: Default::default(),
            mxl: Mutex::default(),
            data_dir,
        }
    }

    pub fn config(&self) -> Arc<Config> {
        self.config.read().unwrap().clone()
    }

    /// L'heure du serveur, dans son fuseau.
    pub fn now(&self) -> jiff::Zoned {
        jiff::Timestamp::now().to_zoned(self.zone.read().unwrap().clone())
    }

    /// Change ce qui est réglé : gardé sur le disque avant d'être pris.
    pub fn change<T>(&self, f: impl FnOnce(&mut Config) -> Result<T, String>) -> ApiResult<T> {
        let mut c = self.config.write().unwrap();
        let mut new = (**c).clone();
        let r = f(&mut new).map_err(|e| bad(&e))?;
        if new != **c {
            model::write(&self.data_dir, &new).map_err(|e| {
                tracing::error!("ERROR the settings are not kept: {e}");
                (StatusCode::INTERNAL_SERVER_ERROR, "the settings cannot be written".to_string())
            })?;
            *c = Arc::new(new);
            drop(c);
            self.ring();
        }
        Ok(r)
    }

    /// MXL, ouvert au premier besoin sur le domaine que donne le Core (ou `STRATA_MXL_DOMAIN`).
    pub fn mxl(&self) -> Option<Arc<Mxl>> {
        let given = std::env::var("STRATA_MXL_DOMAIN").ok().filter(|d| !d.is_empty());
        let domain = given.or_else(|| self.domain.lock().unwrap().clone())?;
        let mut m = self.mxl.lock().unwrap();
        if m.0.is_none() {
            match Mxl::open_at(Path::new(&domain)) {
                Ok(x) => m.0 = Some(Arc::new(x)),
                Err(e) => {
                    if m.1.as_ref() != Some(&e) {
                        tracing::warn!("WARN MXL: {e}");
                        m.1 = Some(e);
                    }
                }
            }
        }
        m.0.clone()
    }

    /// Recalculer l'état maintenant.
    pub fn ring(&self) {
        self.due.ring();
    }

    /// Revoir les sources maintenant.
    pub fn poke(&self) {
        self.wake.ring();
    }
}

/// Tient l'état à jour : quatre fois par seconde, ou dès que quelque chose bouge.
fn keep(app: &App) {
    loop {
        if state::tick(app) {
            app.bell.send_modify(|n| *n += 1);
        }
        app.due.wait(Duration::from_millis(250));
    }
}

/// Suit Newsroom tant qu'une page est ouverte : le jour et les conducteurs montrés.
fn news(app: &App) {
    let mut n = 0u32;
    loop {
        let c = app.config();
        if c.panels.iter().any(|p| app.views.watched(&p.id)) {
            rundown::read(app, n.is_multiple_of(60));
            app.ring();
            n = n.wrapping_add(1);
        }
        let here = app.day.read().unwrap().here;
        app.nudge.wait(Duration::from_millis(if here { 700 } else { 3000 }));
    }
}

/// Suit les sources du Core et son fuseau, toutes les trois secondes.
fn follow(app: &Arc<App>) {
    let mut zone = String::new();
    let mut n = 0u32;
    loop {
        if let Ok((l, domain)) = app.core.sources() {
            *app.domain.lock().unwrap() = domain;
            let c = app.config();
            let of = |i: &model::Input| l.iter().find(|s| s.key == i.source);
            app.feeds.follow(app, c.inputs.iter().filter_map(|i| Some((i.id.clone(), of(i)?.clone()))).collect());
            if c.inputs.iter().any(|i| of(i).is_some_and(|s| !s.name.is_empty() && s.name != i.name)) {
                let _ = app.change(|c| {
                    for i in &mut c.inputs {
                        if let Some(s) = l.iter().find(|s| s.key == i.source && !s.name.is_empty()) {
                            i.name = s.name.clone();
                        }
                    }
                    Ok(())
                });
            }
        }
        if n.is_multiple_of(20) {
            if let Some(z) = app.core.timezone().filter(|z| *z != zone) {
                if let Ok(t) = jiff::tz::TimeZone::get(&z) {
                    *app.zone.write().unwrap() = t;
                    zone = z;
                }
            }
        }
        n = n.wrapping_add(1);
        app.wake.wait(Duration::from_secs(3));
    }
}

#[derive(rust_embed::RustEmbed)]
#[folder = "web/dist"]
#[allow_missing = true]
struct Web;

/// Seulement ce qui vient d'ici.
const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self'; font-src 'self' data:; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

/// L'interface (React), servie par le binaire ; toute autre adresse rend la page.
async fn web(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.starts_with("api/") {
        return (StatusCode::NOT_FOUND, "nothing here").into_response();
    }
    let (file, path) = match Web::get(path) {
        Some(f) if !path.is_empty() => (f, path.to_string()),
        _ => match Web::get("index.html") {
            Some(f) => (f, "index.html".to_string()),
            None => return (StatusCode::NOT_FOUND, "the interface is not built (web/dist)").into_response(),
        },
    };
    let mime = mime_guess::from_path(&path).first_or_octet_stream();
    let cache = if path.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    let head = [(header::CONTENT_TYPE, mime.as_ref().to_string()), (header::CACHE_CONTROL, cache.to_string())];
    let mut res = (head, file.data).into_response();
    if path == "index.html" {
        let h = res.headers_mut();
        h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static(CSP));
        h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    }
    res
}

pub fn router(app: Arc<App>) -> Router {
    Router::new().merge(strata::routes()).merge(api::routes()).fallback(web).with_state(app)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with_ansi(false)
        .init();
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("strata-control {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.into());
    let bind = env("STRATA_APP_BIND", "127.0.0.1:8115");
    let core_url = env("STRATA_CORE_URL", "http://127.0.0.1:8080");
    let data_dir = PathBuf::from(env("STRATA_APP_DATA", "data"));
    if let Err(e) = std::fs::create_dir_all(&data_dir) {
        tracing::error!("ERROR cannot create {}: {e}", data_dir.display());
    }
    let app = Arc::new(App::new(data_dir, &core_url));
    tracing::info!("Strata Control {} on {bind}, Core {core_url}", env!("CARGO_PKG_VERSION"));
    type Work = Box<dyn FnOnce(&Arc<App>) + Send>;
    let thread = |name: &str, f: Work| {
        let a = app.clone();
        std::thread::Builder::new().name(name.into()).spawn(move || f(&a)).expect("a thread");
    };
    thread("ctl-suivi", Box::new(follow));
    thread("ctl-etat", Box::new(|a| keep(a)));
    thread("ctl-news", Box::new(|a| news(a)));
    thread("ctl-son", Box::new(|a| feeds::listen(a)));
    thread("ctl-vues", Box::new(|a| live::sources(a)));
    for (id, ..) in plugs::APPS {
        thread("ctl-plugin", Box::new(move |a| state::poll(a, id)));
    }
    let listener = match tokio::net::TcpListener::bind(&bind).await {
        Ok(l) => l,
        Err(e) => {
            tracing::error!("ERROR cannot listen on {bind}: {e}");
            std::process::exit(1);
        }
    };
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("SIGTERM");
    // Les pages ouvertes ne retiennent pas l'arrêt.
    tokio::select! {
        r = async { axum::serve(listener, router(app)).await } => {
            if let Err(e) = r {
                tracing::error!("ERROR {e}");
            }
        }
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
    std::process::exit(0);
}
