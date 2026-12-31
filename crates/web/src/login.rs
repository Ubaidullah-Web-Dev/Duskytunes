use duskytunes_protocol::web::{allowed_in_login, What, LOGIN_URL};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

const LOGIN_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 \
                        (KHTML, like Gecko) Version/17.4.1 Safari/605.1.15";

const MUSIC_ORIGIN: &str = "https://music.youtube.com";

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
            return false;
        }
        let uri = decision
            .downcast_ref::<NavigationPolicyDecision>()
            .and_then(NavigationPolicyDecisionExt::navigation_action)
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
        true
    });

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

    window.connect_delete_event(move |_, _| {
        if let Some(done) = done.take() {
            done(What::Cancelled);
        }
        glib::Propagation::Proceed
    });

    window.show_all();
    view.load_uri(LOGIN_URL);
}

fn youtube_cookie_pairs(cookies: Vec<(String, String, String)>) -> Vec<(String, String)> {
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

fn signed_in(pairs: &[(String, String)]) -> bool {
    pairs.iter().any(|(k, _)| k == "SAPISID" || k == "__Secure-3PAPISID")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cookie_header(pairs: &[(String, String)]) -> String {
        pairs.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
    }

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
