#![cfg(feature = "integration-tests")]

use innertube::{
    find_format, AudioQuality, Clients, InnerTube, PlaylistSort, Session, STREAM_FALLBACK_ORDER,
};

const VIDEO_ID: &str = "xl9cFAOKg_Y";

async fn probe(url: &str, ua: Option<&str>) -> reqwest::StatusCode {
    let client = reqwest::Client::new();
    let mut req = client.get(url).header("Range", "bytes=0-1023");
    if let Some(ua) = ua {
        req = req.header("User-Agent", ua);
    }
    req.send().await.expect("probe request").status()
}

#[tokio::test]
async fn direct_clients_resolve_and_stream() {
    let it = InnerTube::new(Session::default(), None).unwrap();
    let vd = it.fetch_visitor_data().await.ok();
    let it = InnerTube::new(Session { visitor_data: vd, ..Session::default() }, None).unwrap();
    let clients = Clients::bundled();

    let mut any_ok = false;
    for key in STREAM_FALLBACK_ORDER {
        let client = clients.get(key).unwrap();
        let resp = match it.player(client, VIDEO_ID, None, None, None).await {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{key}: /player failed: {e}");
                continue;
            }
        };
        if !resp.playability_status.is_ok() {
            eprintln!("{key}: status {}", resp.playability_status.status);
            continue;
        }
        let sd = resp.streaming_data.as_ref().expect("streamingData");
        assert!(sd.expires_in_seconds.is_some(), "{key}: expiry must parse");
        let Some(format) = find_format(sd, AudioQuality::High) else {
            eprintln!("{key}: no audio format");
            continue;
        };
        let Some(url) = format.direct_url() else {
            eprintln!("{key}: itag {} cipher-only", format.itag);
            continue;
        };
        let status = probe(url, Some(&client.user_agent)).await;
        eprintln!("{key}: itag {} -> HTTP {status}", format.itag);
        if status.is_success() {
            any_ok = true;
        }
    }
    assert!(any_ok, "no direct client produced a playable (HTTP 2xx) stream URL");
}

#[tokio::test]
#[ignore]
async fn owned_continuation_not_doubled() {
    let Some(cookie) = std::env::var("DUSKYTUNES_COOKIE").ok().filter(|s| !s.is_empty()) else {
        eprintln!("skipped: set DUSKYTUNES_COOKIE (+DUSKYTUNES_VISITOR) to run");
        return;
    };
    let visitor = std::env::var("DUSKYTUNES_VISITOR").ok().filter(|s| !s.is_empty());
    let it = InnerTube::new(
        Session { cookie: Some(cookie), visitor_data: visitor, ..Session::default() },
        None,
    )
    .unwrap();
    let clients = Clients::bundled();
    let client = clients.get("WEB_REMIX").expect("WEB_REMIX client");

    let libs = it.library_playlists(client).await.expect("library playlists");
    let mut checked = 0;
    for c in &libs {
        let Ok(page) = it.playlist(client, &c.id, None).await else { continue };
        let Some(tok) = page.continuation.clone() else { continue };
        let cont = it.playlist_continuation(client, &tok).await.expect("continuation");
        if cont.items.is_empty() {
            continue;
        }
        checked += 1;
        let mut seen = std::collections::HashSet::new();
        for i in &cont.items {
            assert!(
                seen.insert(i.video_id.clone()),
                "playlist '{}' owned={} continuation doubled video {}",
                page.title.clone().unwrap_or_default(),
                page.owned,
                i.video_id
            );
        }
    }
    assert!(checked > 0, "no playlist with a track continuation found to verify");
    eprintln!("verified {checked} track continuations, no doubling");
}

#[tokio::test]
#[ignore]
async fn library_grids_page_past_the_first_response() {
    let Some(cookie) = std::env::var("DUSKYTUNES_COOKIE").ok().filter(|s| !s.is_empty()) else {
        eprintln!("skipped: set DUSKYTUNES_COOKIE (+DUSKYTUNES_VISITOR) to run");
        return;
    };
    let visitor = std::env::var("DUSKYTUNES_VISITOR").ok().filter(|s| !s.is_empty());
    let it = InnerTube::new(
        Session { cookie: Some(cookie), visitor_data: visitor, ..Session::default() },
        None,
    )
    .unwrap();
    let clients = Clients::bundled();
    let client = clients.get("WEB_REMIX").expect("WEB_REMIX client");

    let mut paged = 0;
    for (name, items) in [
        ("playlists", it.library_playlists(client).await.expect("library playlists")),
        ("albums", it.library_albums(client).await.expect("library albums")),
        ("artists", it.library_artists(client).await.expect("library artists")),
    ] {
        eprintln!("{name}: {} items", items.len());
        let mut seen = std::collections::HashSet::new();
        for i in &items {
            assert!(seen.insert(i.id.clone()), "{name} grid repeated {} across pages", i.id);
        }
        if items.len() > 25 {
            paged += 1;
        }
    }
    assert!(paged > 0, "no library grid exceeded one page — test this on a fuller account");
}

#[tokio::test]
#[ignore]
async fn playlist_sort_params_still_order_the_server_side_list() {
    let Some(cookie) = std::env::var("DUSKYTUNES_COOKIE").ok().filter(|s| !s.is_empty()) else {
        eprintln!("skipped: set DUSKYTUNES_COOKIE (+DUSKYTUNES_VISITOR) to run");
        return;
    };
    let visitor = std::env::var("DUSKYTUNES_VISITOR").ok().filter(|s| !s.is_empty());
    let it = InnerTube::new(
        Session { cookie: Some(cookie), visitor_data: visitor, ..Session::default() },
        None,
    )
    .unwrap();
    let clients = Clients::bundled();
    let client = clients.get("WEB_REMIX").expect("WEB_REMIX client");

    let plain = it.playlist(client, "VLLM", None).await.expect("liked music");
    let menu = plain.sort_menu.clone().expect("Liked Music still offers a sort menu");
    assert!(!menu.editable, "Liked Music sorts through browse params, not a playlist edit");
    assert!(plain.items.len() > 1, "need more than one track to tell an order from another");

    let titles = |p: &innertube::PlaylistPage| -> Vec<String> {
        p.items.iter().map(|i| i.title.clone()).collect()
    };
    let asc = it.playlist(client, "VLLM", Some((PlaylistSort::Title, false))).await.expect("A-Z");
    let desc = it.playlist(client, "VLLM", Some((PlaylistSort::Title, true))).await.expect("Z-A");
    assert_eq!(
        asc.sort_menu.as_ref().and_then(|m| m.selected),
        Some(PlaylistSort::Title),
        "the menu has to report back the order we asked for"
    );
    assert_ne!(titles(&asc), titles(&desc), "descending params must not return the same page");
    assert_ne!(titles(&asc), titles(&plain), "a title sort must not return the stored order");

    let restored = it.playlist(client, "VLLM", Some((PlaylistSort::Default, false))).await;
    assert!(restored.is_ok(), "failed to restore Liked Music to its stored order");
    eprintln!("title sort verified against {} tracks, Liked Music restored", plain.items.len());
}

#[tokio::test]
async fn every_surface_yields_a_scrobbleable_artist() {
    fn bad(artist: &str) -> Option<&'static str> {
        match artist {
            a if a.trim().is_empty() => Some("no artist (would never scrobble)"),
            a if a.contains('•') => {
                Some("display subtitle, not an artist (would scrobble wrong)")
            }
            _ => None,
        }
    }

    let it = InnerTube::new(Session::default(), None).unwrap();
    let vd = it.fetch_visitor_data().await.ok();
    let it = InnerTube::new(Session { visitor_data: vd, ..Session::default() }, None).unwrap();
    let clients = Clients::bundled();
    let c = clients.get(innertube::METADATA_CLIENT).expect("metadata client");

    let mut problems: Vec<String> = Vec::new();
    let mut checked = 0usize;
    let note = |problems: &mut Vec<String>, surface: &str, title: &str, artist: &str| {
        if let Some(why) = bad(artist) {
            problems.push(format!("{surface}: {title:?} → {artist:?} ({why})"));
        }
    };

    for q in ["Rumours Fleetwood Mac", "Midnights Taylor Swift", "IGOR Tyler The Creator"] {
        let cards = it.search_cards(c, q, "albums").await.expect("album search");
        let Some(card) = cards.iter().find(|b| b.kind == "album") else {
            problems.push(format!("album search {q:?} returned no album card"));
            continue;
        };
        let album = it.album(c, &card.id).await.expect("album page");
        assert!(!album.items.is_empty(), "album {q:?} parsed with no tracks");
        for t in &album.items {
            checked += 1;
            note(&mut problems, &format!("album {:?}", card.title), &t.title, &t.artists);
        }
    }

    let songs = it.search_songs(c, "Barbie Girl Aqua").await.expect("search");
    for t in songs.items.iter().take(5) {
        checked += 1;
        note(&mut problems, "search", &t.title, &t.artists);
    }
    if let Some(first) = songs.items.first() {
        for t in it.next(c, Some(&first.video_id), None).await.expect("next").items.iter().take(5) {
            checked += 1;
            note(&mut problems, "queue", &t.title, &t.artists);
        }
    }
    let found = it.search_all(c, "Aqua").await.expect("search_all");
    if let Some(artist) = found.artists.first() {
        let page = it.artist(c, &artist.id).await.expect("artist page");
        for t in &page.top_songs {
            checked += 1;
            note(&mut problems, "artist top songs", &t.title, &t.artists);
        }
        for carousel in &page.sections {
            for card in carousel.items.iter().filter(|i| i.kind == "song") {
                checked += 1;
                let sub = card.subtitle.clone().unwrap_or_default();
                note(&mut problems, &format!("card {:?}", carousel.title), &card.title, &sub);
            }
        }
    }

    assert!(
        checked > 40,
        "only {checked} tracks reached the check, so the surfaces came back empty"
    );
    assert!(
        problems.is_empty(),
        "{checked} tracks checked, {} unscrobbleable:\n  {}",
        problems.len(),
        problems.join("\n  ")
    );
    eprintln!("{checked} tracks across album / search / queue / artist surfaces, all with a usable artist");
}

#[tokio::test]
async fn rustypipe_url_is_fetchable() {
    let c =
        innertube::rustypipe_fallback::resolve(VIDEO_ID, true).await.expect("rustypipe resolve");
    let bare = probe(&c.url, None).await;
    eprintln!("rustypipe itag {}: no-UA -> HTTP {bare}", c.itag);
    let browser = probe(&c.url, Some("Mozilla/5.0 (X11; Linux x86_64)")).await;
    eprintln!("rustypipe itag {}: browser-UA -> HTTP {browser}", c.itag);
    assert!(
        bare.is_success() || browser.is_success(),
        "rustypipe URL not fetchable (Raw(-13) root cause)"
    );
}

#[tokio::test]
async fn radio_seeds_resolve() {
    let it = InnerTube::new(Session::default(), None).unwrap();
    let vd = it.fetch_visitor_data().await.ok();
    let it = InnerTube::new(Session { visitor_data: vd, ..Session::default() }, None).unwrap();
    let client = Clients::bundled().get(innertube::METADATA_CLIENT).unwrap().clone();

    let song = it
        .next(&client, Some(VIDEO_ID), Some(&format!("RDAMVM{VIDEO_ID}")))
        .await
        .expect("song radio /next");
    eprintln!("RDAMVM{VIDEO_ID}: {} tracks", song.items.len());
    assert!(song.items.len() > 1, "song radio came back with only the seed");

    let artist_id = song.items[0].artist_id.clone().expect("radio rows link their artist");
    let page = it.artist(&client, &artist_id).await.expect("artist page");
    let radio = page.radio_playlist_id.expect("artist header has no start-radio button");
    eprintln!("artist {:?} radio: {radio}", page.name);
    let artist_radio = it.next(&client, None, Some(&radio)).await.expect("artist radio /next");
    eprintln!("{radio}: {} tracks", artist_radio.items.len());
    assert!(artist_radio.items.len() > 1, "playlist-only /next returned nothing");

    let album_id =
        song.items.iter().find_map(|i| i.album_id.clone()).expect("a radio row with an album");
    let album = it.album(&client, &album_id).await.expect("album page");
    let pl = album.playlist_id.expect("album has no audio playlist");
    let album_radio =
        it.next(&client, None, Some(&format!("RDAMPL{pl}"))).await.expect("album radio /next");
    eprintln!("RDAMPL{pl}: {} tracks", album_radio.items.len());
    assert!(album_radio.items.len() > 1, "album radio came back empty");
}

#[tokio::test]
#[ignore]
async fn library_songs_browse_returns_tracks() {
    let Some(cookie) = std::env::var("DUSKYTUNES_COOKIE").ok().filter(|s| !s.is_empty()) else {
        eprintln!("skipped: set DUSKYTUNES_COOKIE (+DUSKYTUNES_VISITOR) to run");
        return;
    };
    let visitor = std::env::var("DUSKYTUNES_VISITOR").ok().filter(|s| !s.is_empty());
    let it = InnerTube::new(
        Session { cookie: Some(cookie), visitor_data: visitor, ..Session::default() },
        None,
    )
    .unwrap();
    let clients = Clients::bundled();
    let client = clients.get("WEB_REMIX").expect("WEB_REMIX client");

    let page = it.playlist(client, "FEmusic_liked_videos", None).await.expect("library songs");
    eprintln!(
        "{} songs, continuation: {}, sort menu: {:?}, title: {:?}, subtitle: {:?}",
        page.items.len(),
        page.continuation.is_some(),
        page.sort_menu,
        page.title,
        page.subtitle
    );
    assert!(!page.items.is_empty(), "no tracks came back — is the account's library empty?");
    for i in &page.items {
        assert!(!i.video_id.is_empty(), "row {:?} has no videoId", i.title);
    }
    let mut seen = std::collections::HashSet::new();
    for i in &page.items {
        assert!(seen.insert(i.video_id.clone()), "first page repeated {}", i.video_id);
    }
    if let Some(t) = &page.continuation {
        let more = it.playlist_continuation(client, t).await.expect("continuation");
        eprintln!("continuation: {} more songs", more.items.len());
        assert!(!more.items.is_empty(), "the paging token resolved to nothing");
    }
}
