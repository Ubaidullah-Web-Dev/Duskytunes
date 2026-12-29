//! Duskytunes' browser. The daemon starts it when YouTube's scripts have to be run or somebody
//! signs in, talks to it over stdin and stdout (`duskytunes_protocol::web`), and it leaves by
//! itself soon after its last page has closed.

mod login;

use duskytunes_protocol::web::{Ask, Told, What};
use gtk::prelude::*;
use javascriptcore::ValueExt;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::time::Duration;
use webkit2gtk::{gio, WebView, WebViewExt};

/// How long to stay open with nothing to do.
const LINGER: Duration = Duration::from_secs(1);

thread_local! {
    static VIEWS: RefCell<HashMap<String, WebView>> = RefCell::new(HashMap::new());
    static LOGINS: Cell<usize> = const { Cell::new(0) };
    /// Counts requests, to notice new ones while waiting to quit.
    static ASKED: Cell<u64> = const { Cell::new(0) };
}

fn main() {
    unsafe {
        // Always quit together with the daemon, however it ended.
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
        libc::mallopt(libc::M_ARENA_MAX, 2);
    }
    // The hidden pages are never drawn. Without this the graphics driver would load for nothing,
    // and crash the process where there is none. Nothing else runs yet, so this is safe.
    std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    std::env::set_var("GDK_GL", "disable");
    // Nobody sees these pages, so screen readers do not need them. The accessibility bridge can
    // also crash.
    std::env::set_var("NO_AT_BRIDGE", "1");
    // The browser used to be part of the daemon, and the Google sign-in is still stored under that
    // name.
    glib::set_prgname(Some("duskytunesd"));
    if let Err(e) = gtk::init() {
        eprintln!("duskytunes-web: no display: {e}");
        leave(1);
    }
    let ctx = glib::MainContext::default();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            match serde_json::from_str::<Ask>(&line) {
                Ok(ask) => ctx.invoke(move || answer(ask)),
                Err(e) => eprintln!("duskytunes-web: {e}"),
            }
        }
        leave(0);
    });
    linger();
    gtk::main();
}

/// WebKit's own teardown aborts when it runs on another thread than its first page did.
fn leave(code: i32) -> ! {
    let _ = std::io::stdout().flush();
    unsafe { libc::_exit(code) }
}

pub fn tell(id: u64, what: What) {
    if let Ok(line) = serde_json::to_string(&Told { id, what }) {
        let mut out = std::io::stdout().lock();
        if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
            leave(0);
        }
    }
}

/// Quits, unless a page is open or something new was asked.
fn linger() {
    let asked = ASKED.get();
    glib::timeout_add_local_once(LINGER, move || {
        let idle = VIEWS.with_borrow(HashMap::is_empty) && LOGINS.get() == 0;
        if idle && ASKED.get() == asked {
            leave(0);
        }
    });
}

fn answer(ask: Ask) {
    ASKED.set(ASKED.get() + 1);
    match ask {
        Ask::Create { id, label, html, init } => {
            close(&label);
            let view = page(&html, &init);
            VIEWS.with_borrow_mut(|v| v.insert(label, view));
            tell(id, What::Value(serde_json::Value::Null));
        }
        Ask::Run { label, js } => VIEWS.with_borrow(|v| {
            if let Some(view) = v.get(&label) {
                view.evaluate_javascript(&js, None, None, None::<&gio::Cancellable>, |_| {});
            }
        }),
        Ask::Eval { id, label, js } => VIEWS.with_borrow(|v| {
            let Some(view) = v.get(&label) else { return tell(id, What::Gone) };
            view.evaluate_javascript(&js, None, None, None::<&gio::Cancellable>, move |res| {
                tell(id, value(res));
            });
        }),
        Ask::Drop { id, label } => {
            close(&label);
            tell(id, What::Value(serde_json::Value::Null));
            linger();
        }
        Ask::Login { id } => {
            LOGINS.set(LOGINS.get() + 1);
            login::open(move |what| {
                tell(id, what);
                LOGINS.set(LOGINS.get() - 1);
                linger();
            });
        }
    }
}

fn value(res: Result<javascriptcore::Value, glib::Error>) -> What {
    let raw = match res {
        Ok(v) => v.to_json(0).map(|g| g.to_string()).unwrap_or_default(),
        Err(e) => return What::Failed(e.to_string()),
    };
    if raw.is_empty() || raw == "undefined" {
        return What::Value(serde_json::Value::Null);
    }
    match serde_json::from_str(&raw) {
        Ok(v) => What::Value(v),
        Err(e) => What::Failed(format!("bad json {raw:?}: {e}")),
    }
}

/// A hidden page that runs `init` before anything else.
fn page(html: &str, init: &str) -> WebView {
    use webkit2gtk::{
        UserContentInjectedFrames, UserContentManager, UserContentManagerExt, UserScript,
        UserScriptInjectionTime,
    };
    let ucm = UserContentManager::new();
    ucm.add_script(&UserScript::new(
        init,
        UserContentInjectedFrames::TopFrame,
        UserScriptInjectionTime::Start,
        &[],
        &[],
    ));
    let mut view = WebView::builder().user_content_manager(&ucm);
    // All pages share one process, and nothing is kept for later.
    if let Some(other) = VIEWS.with_borrow(|v| v.values().next().cloned()) {
        view = view.related_view(&other);
    } else if let Some(context) = webkit2gtk::WebContext::default() {
        webkit2gtk::WebContextExt::set_cache_model(
            &context,
            webkit2gtk::CacheModel::DocumentViewer,
        );
    }
    let view = view.build();
    let win = gtk::OffscreenWindow::new();
    win.add(&view);
    win.show_all();
    view.load_uri(&format!("data:text/html,{}", urlencoding::encode(html)));
    view
}

fn close(label: &str) {
    if let Some(w) = VIEWS.with_borrow_mut(|v| v.remove(label)).and_then(|v| v.toplevel()) {
        unsafe { w.destroy() };
    }
}
