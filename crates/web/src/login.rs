//! The visible Google sign-in window (authentication flow Path A). It opens a real WebKitGTK window
//! with a spoofed desktop UA, refuses any navigation off Google/YouTube, watches for the redirect
//! back to music.youtube.com and harvests the youtube cookies from the shared jar.
//!
//! Persistent (the default `WebContext`) on purpose: the webview keeps its own Google session, so a
//! later re-login is one click with no password/paste.

use duskytunes_protocol::web::{allowed_in_login, What, LOGIN_URL};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// WebKitGTK is a WebKit engine, so a macOS Safari UA is the most internally-consistent spoof and
/// the least likely to trip Google's "this browser may not be secure" block. **Tune here** if
/// Google rejects it — this is the fragile part (authentication flow Path A).
const LOGIN_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 \
                        (KHTML, like Gecko) Version/17.4.1 Safari/605.1.15";

/// The cookie jar is read for this origin — the same one YouTube Music serves from.
const MUSIC_ORIGIN: &str = "https://music.youtube.com";

/// Open the sign-in window and wire its two exits: a finished load whose jar carries the auth
/// cookies, or the user closing it. `done` hears of the first of them.
pub fn open(done: impl FnOnce(What) + 'static) {
    use gtk::prelude::*;
    use webkit2gtk::{
        gio, CookieManagerExt, LoadEvent, NavigationPolicyDecision, NavigationPolicyDecisionExt,
        PolicyDecisionExt, PolicyDecisionType, SettingsExt, URIRequestExt, WebContext,
        WebContextExt, WebView, WebViewExt,
    };

    let done = Rc::new(RefCell::new(Some(done)));
    let view = WebView::new();
    if let Some(settings) = WebViewExt::settings(&view) {
        settings.set_user_agent(Some(LOGIN_UA));
    }

    // Allow-list: only https on Google/YouTube. A phishing redirect can never keep the window.
    view.connect_decide_policy(|_view, decision, kind| {
        if kind != PolicyDecisionType::NavigationAction
            && kind != PolicyDecisionType::NewWindowAction
        {
            return false; // not a navigation — let WebKit apply its default
        }
        let uri = decision
            .downcast_ref::<NavigationPolicyDecision>()
            .and_then(|d| d.navigation_action())
            .and_then(|a| a.request())
            .and_then(|r| r.uri());
        let allowed = uri
            .as_deref()
            .and_then(|u| url::Url::parse(u).ok())
            .map(|u| allowed_in_login(u.scheme(), u.host_str()))
            .unwrap_or(false);
        if allowed {
            decision.use_();
        } else {
            decision.ignore();
        }
        true // we made the decision
    });

    // On every finished load, read the youtube jar; once SAPISID is present sign-in is complete.
    let on_load = done.clone();
    view.connect_load_changed(move |view, event| {
        if event != LoadEvent::Finished {
            return;
        }
        let Some(cm) = WebContext::default().and_then(|c| c.cookie_manager()) else {
            return;
        };
        let done = on_load.clone();
        let view = view.clone();
        cm.cookies(MUSIC_ORIGIN, None::<&gio::Cancellable>, move |res| {
            let Ok(cookies) = res else {
                return;
            };
            // `soup::Cookie`'s accessors are inherent (`&mut self`) so no `soup` dependency is
            // needed to lift each cookie into a plain (name, value, domain) triple.
            let triples: Vec<(String, String, String)> = cookies
                .into_iter()
                .map(|mut c| {
                    (
                        c.name().map(|g| g.to_string()).unwrap_or_default(),
                        c.value().map(|g| g.to_string()).unwrap_or_default(),
                        c.domain().map(|g| g.to_string()).unwrap_or_default(),
                    )
                })
                .collect();
            let pairs = youtube_cookie_pairs(triples);
            if signed_in(&pairs) {
                if let Some(done) = done.take() {
                    done(What::Cookies(pairs));
                }
                if let Some(w) = view.toplevel() {
                    unsafe { w.destroy() };
                }
            }
        });
    });

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("Sign in to YouTube Music");
    window.set_default_size(480, 720);
    window.add(&view);

    // Closing the window before the cookies land is a cancel.
    window.connect_delete_event(move |_, _| {
        if let Some(done) = done.take() {
            done(What::Cancelled);
        }
        glib::Propagation::Proceed
    });

    window.show_all();
    view.load_uri(LOGIN_URL);
}

/// Domain-match by hand rather than with `cookies_for_url` (matches
/// `src-tauri/src/login_webview.rs`). Anything outside youtube.com is dropped, google.com included:
/// this becomes a `Cookie` header sent to YouTube, and a cookie without a domain we recognise
/// doesn't belong in it.
///
/// Input is `(name, value, domain)` triples: the daemon lifts them from `soup::Cookie` (whose
/// domain may keep a leading dot), the tests build them directly.
fn youtube_cookie_pairs(cookies: Vec<(String, String, String)>) -> Vec<(String, String)> {
    // Normalise the domain the way Tauri's `Cookie::domain()` did (leading dot stripped), then sort
    // so the most specific domain is inserted last and wins a name collision, the way a browser
    // resolves one.
    let mut cookies: Vec<(String, String, String)> = cookies
        .into_iter()
        .map(|(name, value, domain)| {
            let domain = domain.strip_prefix('.').map(str::to_owned).unwrap_or(domain);
            (name, value, domain)
        })
        .collect();
    cookies.sort_by_key(|(_, _, domain)| domain.len());
    let mut jar = BTreeMap::new();
    for (name, value, domain) in cookies {
        if domain == "youtube.com" || domain.ends_with(".youtube.com") {
            jar.insert(name, value);
        }
    }
    jar.into_iter().collect()
}

/// Without one of these cookies you are not signed in.
fn signed_in(pairs: &[(String, String)]) -> bool {
    pairs.iter().any(|(k, _)| k == "SAPISID" || k == "__Secure-3PAPISID")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cookie_header(pairs: &[(String, String)]) -> String {
        pairs.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
    }

    /// `"SAPISID=abc; Domain=.youtube.com"` → `(name, value, domain)`, as the cookie jar hands them.
    fn cookie(s: &str) -> (String, String, String) {
        let (nv, domain) = s.split_once("; Domain=").unwrap_or((s, ""));
        let (name, value) = nv.split_once('=').unwrap();
        (name.to_string(), value.to_string(), domain.to_string())
    }

    #[test]
    fn keeps_the_youtube_jar_and_drops_everything_else() {
        // `.youtube.com` is where the auth cookies actually live.
        let pairs = youtube_cookie_pairs(vec![
            cookie("SAPISID=abc; Domain=.youtube.com"),
            cookie("SID=def; Domain=.youtube.com"),
            cookie("VISITOR_INFO1_LIVE=xyz; Domain=music.youtube.com"),
            cookie("SAPISID=notthisone; Domain=.google.com"),
            cookie("nodomain=1"),
        ]);
        assert_eq!(cookie_header(&pairs), "SAPISID=abc; SID=def; VISITOR_INFO1_LIVE=xyz");
        // The check the harvest gates on: no SAPISID means sign-in silently gives up.
        assert!(signed_in(&pairs) && !signed_in(&pairs[1..]));
    }

    #[test]
    fn the_most_specific_domain_wins_a_name_collision() {
        let header = cookie_header(&youtube_cookie_pairs(vec![
            cookie("PREF=broad; Domain=.youtube.com"),
            cookie("PREF=specific; Domain=music.youtube.com"),
        ]));
        assert_eq!(header, "PREF=specific");
    }
}
