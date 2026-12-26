//! Artist and album names as people mean them, so the same artist or album coming from
//! different places (files, YouTube, servers, catalogue) shows up once.
//!
//! "Daft Punk", "daft punk", "Daft Punk - Topic", "DaftPunkVEVO" and "Daft Punk feat.
//! Pharrell Williams" are all Daft Punk; "Random Access Memories (Deluxe)" and
//! "Random Access Memories" are one album.

use crate::db::{Album, Artist, Track};
use std::collections::HashMap;

/// Lowercase letters and digits of every script, single-spaced; accents dropped from
/// Latin letters so "Beyoncé" and "Beyonce" match.
pub fn fold(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let mut out = String::with_capacity(s.len());
    // Take accents off letters, however they are written ("ş" can be one character or two).
    let bare = s
        .nfd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .nfc()
        .collect::<String>();
    for c in bare.to_lowercase().chars() {
        let c = match c {
            // Letters of their own to Unicode.
            'ø' => 'o',
            'ı' => 'i',
            'ł' => 'l',
            'đ' => 'd',
            '&' => {
                out.push_str(" and ");
                continue;
            }
            c => c,
        };
        out.push(if c.is_alphanumeric() { c } else { ' ' });
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The main artist of a credit, cleaned of channel suffixes.
pub fn artist_name(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    // Credits that list guests: keep the first artist.
    let lower = s.to_lowercase();
    // (Not commas: "Tyler, The Creator" and "Earth, Wind & Fire" are one artist.)
    for cut in [
        " feat. ",
        " feat ",
        " ft. ",
        " ft ",
        " featuring ",
        " with ",
        "; ",
        " / ",
    ] {
        if let Some(i) = lower.find(cut) {
            if i > 0 {
                s.truncate(i);
                break;
            }
        }
    }
    // YouTube channels: "Artist - Topic", "ArtistVEVO", "Artist Official".
    for suffix in [" - topic", "vevo", " official", " (official)", " music"] {
        if s.len() > suffix.len() + 1 && s.to_lowercase().ends_with(suffix) {
            // " music" only when it's clearly a channel name ("Adele Music").
            if suffix == " music" && s.split_whitespace().count() > 2 {
                continue;
            }
            s.truncate(s.len() - suffix.len());
        }
    }
    s.trim().to_string()
}

/// Spaces are dropped too, so channel names like "DaftPunkVEVO" still match.
pub fn artist_key(raw: &str) -> String {
    let k = fold(&artist_name(raw));
    let k = k.strip_prefix("the ").unwrap_or(&k);
    k.replace(' ', "")
}

/// An album title without edition notes: "(Deluxe Edition)", "[Remastered 2011]",
/// " - Single", " - EP".
pub fn album_key(raw: &str) -> String {
    let mut s = String::new();
    let mut depth = 0i32;
    for c in raw.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            c if depth == 0 => s.push(c),
            _ => {}
        }
    }
    let lower = s.to_lowercase();
    let s = match lower.rfind(" - ") {
        Some(i)
            if [
                "single", "ep", "remaster", "deluxe", "edition", "version", "expanded",
            ]
            .iter()
            .any(|w| lower[i..].contains(w)) =>
        {
            &s[..i]
        }
        _ => &s[..],
    };
    let k = fold(s);
    if k.is_empty() {
        fold(raw)
    } else {
        k
    }
}

/// The name to show for a group: the most common spelling, preferring clean ones.
fn display(names: &HashMap<String, i64>, clean: impl Fn(&str) -> String) -> String {
    let mut best: Option<(&String, i64, bool)> = None;
    for (n, c) in names {
        let is_clean = clean(n) == *n;
        let better = match best {
            None => true,
            Some((bn, bc, bclean)) => {
                (is_clean, *c, std::cmp::Reverse(n.len()))
                    > (bclean, bc, std::cmp::Reverse(bn.len()))
            }
        };
        if better {
            best = Some((n, *c, is_clean));
        }
    }
    best.map(|(n, _, _)| clean(n)).unwrap_or_default()
}

/// The artist a track belongs to in the Artists list.
pub fn track_artist(t: &Track) -> &str {
    t.album_artist
        .as_deref()
        .filter(|a| !a.trim().is_empty())
        .unwrap_or(&t.artist)
}

/// Artists from a library, merged by name.
pub fn artists(tracks: &[Track]) -> Vec<Artist> {
    struct G {
        names: HashMap<String, i64>,
        albums: std::collections::HashSet<String>,
        count: i64,
        art: Option<String>,
    }
    let mut groups: HashMap<String, G> = HashMap::new();
    for t in tracks {
        let raw = track_artist(t);
        let key = artist_key(raw);
        if key.is_empty() {
            continue;
        }
        let g = groups.entry(key).or_insert_with(|| G {
            names: HashMap::new(),
            albums: Default::default(),
            count: 0,
            art: None,
        });
        *g.names.entry(raw.trim().to_string()).or_default() += 1;
        if !t.album.is_empty() {
            g.albums.insert(album_key(&t.album));
        }
        g.count += 1;
        if g.art.is_none() || (t.source == "local" && t.art.is_some()) {
            g.art = t.art.clone().or(g.art.take());
        }
    }
    let mut out: Vec<Artist> = groups
        .into_values()
        .map(|g| Artist {
            name: display(&g.names, artist_name),
            album_count: g.albums.len() as i64,
            track_count: g.count,
            art: g.art,
        })
        .collect();
    out.sort_by_key(|a| fold(&a.name));
    out
}

/// Albums from a library, merged by title and artist.
pub fn albums(tracks: &[Track]) -> Vec<Album> {
    struct G {
        names: HashMap<String, i64>,
        artists: HashMap<String, i64>,
        year: Option<i32>,
        count: i64,
        art: Option<String>,
    }
    let mut groups: HashMap<(String, String), G> = HashMap::new();
    for t in tracks {
        if t.album.trim().is_empty() {
            continue;
        }
        let raw_artist = track_artist(t);
        let key = (artist_key(raw_artist), album_key(&t.album));
        let g = groups.entry(key).or_insert_with(|| G {
            names: HashMap::new(),
            artists: HashMap::new(),
            year: None,
            count: 0,
            art: None,
        });
        *g.names.entry(t.album.trim().to_string()).or_default() += 1;
        *g.artists.entry(raw_artist.trim().to_string()).or_default() += 1;
        g.year = g.year.max(t.year);
        g.count += 1;
        if g.art.is_none() || (t.source == "local" && t.art.is_some()) {
            g.art = t.art.clone().or(g.art.take());
        }
    }
    let mut out: Vec<Album> = groups
        .into_values()
        .map(|g| Album {
            name: display(&g.names, |s| s.trim().to_string()),
            artist: display(&g.artists, artist_name),
            year: g.year,
            track_count: g.count,
            art: g.art,
        })
        .collect();
    out.sort_by(|a, b| {
        fold(&a.artist)
            .cmp(&fold(&b.artist))
            .then(a.year.cmp(&b.year))
            .then(fold(&a.name).cmp(&fold(&b.name)))
    });
    out
}

/// Whether a track belongs to the artist shown under `name`.
pub fn is_by(t: &Track, name: &str) -> bool {
    let k = artist_key(name);
    artist_key(&t.artist) == k
        || t.album_artist
            .as_deref()
            .is_some_and(|a| artist_key(a) == k)
}

/// Whether a track is on the album shown as `album` by `artist`.
pub fn is_on(t: &Track, album: &str, artist: &str) -> bool {
    album_key(&t.album) == album_key(album) && artist_key(track_artist(t)) == artist_key(artist)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(artist: &str, album: &str) -> Track {
        Track {
            artist: artist.into(),
            album: album.into(),
            source: "local".into(),
            ..Default::default()
        }
    }

    #[test]
    fn same_artist_from_different_places() {
        for n in [
            "Daft Punk",
            "daft punk",
            "Daft Punk - Topic",
            "DaftPunkVEVO",
            "Daft Punk feat. Pharrell Williams",
            "Daft Punk / Julian Casablancas",
            "  Daft  Punk ",
        ] {
            assert_eq!(artist_key(n), artist_key("Daft Punk"), "{n}");
        }
        assert_eq!(artist_key("Beyoncé"), artist_key("Beyonce"));
        assert_eq!(artist_key("The Weeknd"), artist_key("Weeknd"));
        assert_ne!(artist_key("Simon & Garfunkel"), artist_key("Simon"));
        assert_ne!(artist_key("Tyler, The Creator"), artist_key("Tyler"));
        assert_eq!(artist_key("فيروز"), artist_key("فيروز - Topic"));
    }

    #[test]
    fn same_album_in_different_editions() {
        assert_eq!(
            album_key("Random Access Memories (Deluxe)"),
            album_key("random access memories")
        );
        assert_eq!(
            album_key("Abbey Road - Remastered 2019"),
            album_key("Abbey Road")
        );
        assert_eq!(album_key("Get Lucky - Single"), album_key("Get Lucky"));
        assert_ne!(album_key("Discovery"), album_key("Homework"));
    }

    #[test]
    fn lists_merge_and_show_clean_names() {
        let tracks = vec![
            t("Daft Punk", "Discovery"),
            t("Daft Punk", "Discovery"),
            t("Daft Punk - Topic", "discovery"),
            t("daft punk feat. Romanthony", "Discovery (2001)"),
            t("Justice", "Cross"),
        ];
        let a = artists(&tracks);
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].name, "Daft Punk");
        assert_eq!(a[0].track_count, 4);
        assert_eq!(a[0].album_count, 1);
        let al = albums(&tracks);
        assert_eq!(al.len(), 2);
        assert_eq!(al[0].name, "Discovery");
        assert_eq!(al[0].artist, "Daft Punk");
        assert_eq!(al[0].track_count, 4);
        assert!(tracks.iter().take(4).all(|x| is_by(x, "Daft Punk")));
        assert!(tracks
            .iter()
            .take(4)
            .all(|x| is_on(x, "Discovery", "Daft Punk")));
    }
}
