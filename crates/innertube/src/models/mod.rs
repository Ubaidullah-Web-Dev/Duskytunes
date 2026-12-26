pub mod browse;
pub mod context;
pub mod lyrics;
pub mod metadata;
pub mod player;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// YouTube changes its pages without telling anyone. These are made of the names the parsers
    /// look for, put together at random.
    #[test]
    fn pages_of_any_shape_never_panic() {
        let source = concat!(
            include_str!("browse.rs"),
            include_str!("metadata.rs"),
            include_str!("lyrics.rs"),
            include_str!("player.rs")
        );
        let mut names: Vec<&str> = source
            .split('"')
            .filter(|w| {
                w.len() < 60 && !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphanumeric())
            })
            .collect();
        names.sort_unstable();
        names.dedup();
        assert!(names.len() > 150);

        struct Dice(u64);
        impl Dice {
            fn roll(&mut self, n: usize) -> usize {
                self.0 ^= self.0 << 13;
                self.0 ^= self.0 >> 7;
                self.0 ^= self.0 << 17;
                (self.0 >> 11) as usize % n
            }
        }
        fn page(d: &mut Dice, names: &[&str], deep: usize) -> Value {
            match d.roll(if deep == 0 { 7 } else { 16 }) {
                0 => Value::Null,
                1 => json!(d.roll(2) == 0),
                2 => json!(-(d.roll(1000) as i64)),
                3 => json!(""),
                4 => json!(names[d.roll(names.len())]),
                5 => json!(
                    ["3:33", "1:99999999999:3", "\u{2022}", "1.2M \u{e9}", ":", "VL", "MPRE"]
                        [d.roll(7)]
                ),
                6 => json!([]),
                7..=9 => (0..d.roll(5)).map(|_| page(d, names, deep - 1)).collect(),
                _ => {
                    let mut o = serde_json::Map::new();
                    for _ in 0..d.roll(7) {
                        o.insert(names[d.roll(names.len())].into(), page(d, names, deep - 1));
                    }
                    Value::Object(o)
                }
            }
        }
        let mut d = Dice(0x9e37_79b9_7f4a_7c15);
        for _ in 0..12_000 {
            let v = page(&mut d, &names, 9);
            let _ = lyrics::parse_lyrics_timed(&v);
            let _ = lyrics::parse_lyrics_plain(&v);
            let _ = metadata::parse_search(&v);
            let _ = metadata::parse_next(&v);
            let _ = metadata::parse_account_menu(&v);
            let _ = metadata::parse_account_identities(&v);
            let _ = metadata::parse_suggestions(&v);
            let _ = browse::parse_home(&v);
            let _ = browse::parse_library(&v);
            let _ = browse::parse_playlist(&v);
            let _ = browse::parse_playlist_continuation(&v);
            let _ = browse::parse_search_all(&v);
            let _ = browse::parse_search_cards(&v);
            let _ = browse::parse_search_cards_page(&v);
            let _ = browse::parse_album(&v);
            let _ = browse::album_video_flags(&v);
            let _ = browse::parse_artist(&v, "UC");
        }
    }
}
