//! Matching songs from imported playlists (Spotify, Apple Music, YouTube Music, Deezer…
//! exports) to songs Melody can actually play: the local library first, then the user's
//! own servers.

use crate::db::Track;
use crate::sources::links::Entry;

/// Lowercases and strips the parts that differ between catalogues: bracketed notes,
/// "feat." credits, " - 2011 Remaster" suffixes and punctuation.
pub fn normalize(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    // An accent can be a character of its own, which would split the word.
    let mut s = s.nfc().collect::<String>().to_lowercase();
    // Drop bracketed parts: (feat. X), [Live], (Remastered 2009)…
    let mut out = String::with_capacity(s.len());
    let mut depth = 0i32;
    for c in s.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = (depth - 1).max(0),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    s = out;
    if let Some((head, tail)) = s.split_once(" - ") {
        const NOTES: &[&str] = &[
            "remaster", "live", "version", "edit", "mix", "mono", "stereo", "single", "demo",
            "acoustic", "bonus", "deluxe",
        ];
        if NOTES.iter().any(|n| tail.contains(n)) || tail.trim().chars().all(|c| c.is_ascii_digit())
        {
            s = head.to_string();
        }
    }
    for cut in [" feat.", " feat ", " ft.", " ft ", " featuring "] {
        if let Some(i) = s.find(cut) {
            s.truncate(i);
        }
    }
    let s = s.replace('&', " and ");
    s.chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// How well a track fits an entry; None when it isn't the same song.
pub fn score(e: &Entry, t: &Track) -> Option<u32> {
    let et = normalize(&e.title);
    let tt = normalize(&t.title);
    if et.is_empty() || tt.is_empty() {
        return None;
    }
    let mut s = if et == tt {
        4
    } else if et.contains(&tt) || tt.contains(&et) {
        2
    } else {
        return None;
    };
    let ea = normalize(&e.artist);
    if !ea.is_empty() {
        let ta = normalize(&t.artist);
        let taa = normalize(t.album_artist.as_deref().unwrap_or(""));
        let fits = |a: &str| !a.is_empty() && (a == ea || a.contains(&ea) || ea.contains(a));
        if fits(&ta) || fits(&taa) {
            s += 4;
        } else {
            return None;
        }
    }
    if !e.album.is_empty() && normalize(&e.album) == normalize(&t.album) {
        s += 1;
    }
    if e.duration > 0.0 && t.duration > 0.0 && (e.duration - t.duration).abs() <= 4.0 {
        s += 1;
    }
    Some(s)
}

/// The best candidate for an entry, preferring earlier candidates on ties.
pub fn best<'a>(e: &Entry, candidates: impl IntoIterator<Item = &'a Track>) -> Option<&'a Track> {
    let mut top: Option<(u32, &Track)> = None;
    for t in candidates {
        if let Some(s) = score(e, t) {
            if top.is_none_or(|(b, _)| s > b) {
                top = Some((s, t));
            }
        }
    }
    top.map(|(_, t)| t)
}

/// A search query that finds the song on most servers: the title without its notes.
pub fn query_for(e: &Entry) -> String {
    let n = normalize(&e.title);
    if n.is_empty() {
        e.title.clone()
    } else {
        n
    }
}

/// A readable label for a song that couldn't be matched.
pub fn label(e: &Entry) -> String {
    match (e.artist.is_empty(), e.title.is_empty()) {
        (_, true) => e.location.clone().unwrap_or_default(),
        (true, false) => e.title.clone(),
        (false, false) => format!("{} – {}", e.artist, e.title),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str, artist: &str, duration: f64) -> Track {
        Track {
            title: title.into(),
            artist: artist.into(),
            duration,
            ..Default::default()
        }
    }

    #[test]
    fn normalizes_catalogue_differences() {
        assert_eq!(normalize("Song (feat. Guest) - 2011 Remaster"), "song");
        assert_eq!(normalize("Song [Live]"), "song");
        assert_eq!(normalize("Rock & Roll"), "rock and roll");
        assert_eq!(normalize("Title - Part Two"), "title part two");
        assert_eq!(normalize("Beyoncé ft. Jay-Z"), "beyoncé");
    }

    #[test]
    fn picks_the_right_song() {
        let e = Entry {
            title: "Song - Remastered 2009".into(),
            artist: "The Band".into(),
            duration: 200.0,
            ..Default::default()
        };
        let cands = [
            track("Song", "Someone Else", 200.0),
            track("Song (Live)", "The Band", 260.0),
            track("Song", "The Band", 201.0),
        ];
        let b = best(&e, &cands).unwrap();
        assert_eq!(b.duration, 201.0);
        let no = Entry {
            title: "Other".into(),
            artist: "The Band".into(),
            ..Default::default()
        };
        assert!(best(&no, &cands).is_none());
        assert_eq!(label(&e), "The Band – Song - Remastered 2009");
    }
}
