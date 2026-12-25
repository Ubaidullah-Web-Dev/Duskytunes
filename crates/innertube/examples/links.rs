//! Debug tool: which clients' links open the way mpv opens them.
//!   cargo run -p innertube --example links -- <videoId>...
//! Per client: the status of a HEAD, and of the open-ended `Range: bytes=0-` GET mpv sends.

use innertube::{find_format, AudioQuality, Clients, InnerTube, Session, STREAM_FALLBACK_ORDER};

async fn open(http: &reqwest::Client, url: &str, ua: Option<&str>) -> String {
    let ask = |method: reqwest::Method, range: bool| {
        let mut req = http.request(method, url);
        if range {
            req = req.header("Range", "bytes=0-");
        }
        if let Some(ua) = ua {
            req = req.header("User-Agent", ua);
        }
        async move { req.send().await.map_or("error".to_owned(), |r| r.status().as_u16().to_string()) }
    };
    format!("{}/{}", ask(reqwest::Method::HEAD, false).await, ask(reqwest::Method::GET, true).await)
}

#[tokio::main]
async fn main() {
    let it = InnerTube::new(Session::default(), None).unwrap();
    it.set_visitor_data(it.fetch_visitor_data().await.ok());
    let clients = Clients::bundled();
    let http = reqwest::Client::new();
    println!("video        HEAD/GET per client");
    for id in std::env::args().skip(1) {
        let mut row = id.clone();
        for key in STREAM_FALLBACK_ORDER {
            let client = clients.get(key).unwrap();
            let said = match it.player(client, &id, None, None, None).await {
                Ok(r) if !r.playability_status.is_ok() => r.playability_status.status,
                Ok(r) => {
                    let url = r
                        .streaming_data
                        .as_ref()
                        .and_then(|s| find_format(s, AudioQuality::Max))
                        .and_then(|f| f.direct_url());
                    match url {
                        Some(url) => open(&http, url, Some(&client.user_agent)).await,
                        None => "no link".to_owned(),
                    }
                }
                Err(_) => "failed".to_owned(),
            };
            row += &format!("  {key} {said}");
        }
        let pipe = match innertube::rustypipe_fallback::resolve(&id, true).await {
            Ok(c) => open(&http, &c.url, None).await,
            Err(e) => e.to_string().chars().take(50).collect(),
        };
        println!("{row}  rustypipe {pipe}");
    }
}
