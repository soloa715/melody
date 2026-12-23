//! Picks what to play after a song that was started on its own (from search, for
//! example): songs that feel like it, not the next search result.
//!
//! Two sources say which songs go together: YouTube's mix of the song (what its
//! listeners play next to it) and Deezer (the artist's radio and similar artists).
//! Songs both agree on come first. Then tempo, loudness and age are compared with the
//! song that started it all, and the order is mixed so one artist doesn't take over.

use crate::db::Track;
use crate::import::normalize;
use crate::names::artist_key;
use crate::sources::{catalog, ytdlp, SharedDb};
use futures::StreamExt;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

/// How many songs one round adds.
const BATCH: usize = 12;
/// How many candidates are looked at closely. Each takes a few requests, and Deezer
/// allows 50 in 5 seconds.
const CLOSE_LOOK: usize = 18;

/// What Deezer knows about how a song sounds. Zero means unknown.
#[derive(Debug, Clone, Default, PartialEq)]
struct Sound {
    bpm: f64,
    /// Decibels; quiet, gentle songs are lower.
    loudness: f64,
    year: i32,
    artist: u64,
}

fn sound_of(v: &Value) -> Sound {
    let num = |k: &str| v[k].as_f64().unwrap_or(0.0);
    Sound {
        bpm: num("bpm"),
        loudness: num("gain"),
        year: v["release_date"]
            .as_str()
            .and_then(|d| d.get(..4)?.parse().ok())
            .unwrap_or(0),
        artist: v["artist"]["id"].as_u64().unwrap_or(0),
    }
}

/// How alike two songs sound, from 0 to about 4. Unknown values count as half alike.
fn alike(a: &Sound, b: &Sound) -> f64 {
    let known = |x: f64, y: f64, f: f64| {
        if x == 0.0 || y == 0.0 {
            0.5
        } else {
            f.max(0.0)
        }
    };
    // 85 and 170 beats per minute feel the same.
    let steps = (a.bpm.max(1.0) / b.bpm.max(1.0)).log2().abs().fract();
    let tempo = known(a.bpm, b.bpm, 1.0 - steps.min(1.0 - steps) / 0.25);
    let loud = known(
        a.loudness,
        b.loudness,
        1.0 - (a.loudness - b.loudness).abs() / 8.0,
    );
    let years = (a.year - b.year).abs() as f64;
    let age = known(a.year as f64, b.year as f64, 1.0 - years / 25.0);
    2.0 * tempo + loud + age
}

struct Candidate {
    track: Track,
    points: f64,
    sound: Sound,
}

/// Tells songs apart by artist and title, whatever source they come from.
fn name_key(artist: &str, title: &str) -> (String, String) {
    (artist_key(artist), normalize(title))
}

/// The title and artist of a track, cleaned when it is a video.
fn names(t: &Track) -> (String, String) {
    if t.source == "youtube" {
        let (title, artist) = crate::lyrics::clean_names(&t.title, &t.artist);
        // "Baddy Doub / إليسا - بدي دوب" has the name in two scripts.
        let first = title.split(" / ").next().unwrap_or(&title).trim();
        (first.to_string(), artist)
    } else {
        (t.title.clone(), t.artist.clone())
    }
}

fn wanted(t: &Track) -> catalog::Wanted {
    catalog::parse_find(&t.uri).unwrap_or_else(|| {
        let (title, artist) = names(t);
        catalog::Wanted {
            title,
            artist,
            album: String::new(),
            duration: t.duration,
            deezer: None,
        }
    })
}

/// Gathers candidates and adds up what the sources say about each.
#[derive(Default)]
struct Pool {
    songs: HashMap<(String, String), Candidate>,
}

impl Pool {
    fn add(&mut self, track: Track, points: f64) {
        let (title, artist) = names(&track);
        let key = name_key(&artist, &title);
        if key.0.is_empty() || key.1.is_empty() {
            return;
        }
        let c = self.songs.entry(key).or_insert(Candidate {
            track: track.clone(),
            points: 0.0,
            sound: Sound::default(),
        });
        c.points += points;
        // Catalogue songs have clean names and covers.
        if track.source == catalog::SOURCE && c.track.source != catalog::SOURCE {
            c.track = track;
        }
    }

    /// The best candidates that are neither the seeds nor in `not`.
    fn best(self, seeds: &[&Track], not: &HashSet<(String, String)>, n: usize) -> Vec<Candidate> {
        let titles: Vec<String> = seeds.iter().map(|s| normalize(&names(s).0)).collect();
        let mut all: Vec<Candidate> = self
            .songs
            .into_iter()
            // The same title again is a cover or another version of the song.
            .filter(|((_, title), _)| {
                !titles
                    .iter()
                    .any(|s| title == s || (s.contains(' ') && title.contains(s.as_str())))
            })
            .filter(|(key, _)| !not.contains(key))
            .map(|(_, c)| c)
            .filter(|c| !catalog::is_other_version(&c.track.title))
            .filter(|c| c.track.duration == 0.0 || (60.0..=720.0).contains(&c.track.duration))
            .collect();
        all.sort_by(|a, b| b.points.total_cmp(&a.points));
        // Some mixes hold one artist only; leave room for the others.
        let mut count: HashMap<String, usize> = HashMap::new();
        all.retain(|c| {
            let of = count.entry(artist_key(&names(&c.track).1)).or_default();
            *of += 1;
            *of <= 4
        });
        all.truncate(n);
        all
    }
}

/// Puts candidates in playing order: the best fit first, but songs of an artist are kept
/// apart and limited to three.
fn order(mut all: Vec<Candidate>, n: usize) -> Vec<Track> {
    let mut out: Vec<Track> = Vec::new();
    let mut artists: Vec<String> = Vec::new();
    while out.len() < n && !all.is_empty() {
        let value = |c: &Candidate| {
            let a = artist_key(&names(&c.track).1);
            let near = artists.iter().rev().take(3).any(|x| *x == a);
            c.points - if near { 4.0 } else { 0.0 }
        };
        let i = (0..all.len())
            .max_by(|a, b| value(&all[*a]).total_cmp(&value(&all[*b])))
            .unwrap();
        let c = all.swap_remove(i);
        let a = artist_key(&names(&c.track).1);
        if artists.iter().filter(|x| **x == a).count() >= 3 {
            continue;
        }
        artists.push(a);
        out.push(c.track);
    }
    out
}

/// Deezer's page about a song, remembered while Melody runs.
async fn sound(http: &reqwest::Client, id: u64) -> Option<Sound> {
    static SEEN: OnceLock<Mutex<HashMap<u64, Sound>>> = OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    if let Some(s) = seen.lock().unwrap().get(&id) {
        return Some(s.clone());
    }
    let s = sound_of(&catalog::get(http, format!("/track/{id}")).await.ok()?);
    seen.lock().unwrap().insert(id, s.clone());
    Some(s)
}

/// The song in the catalogue and how it sounds.
async fn look_up(http: &reqwest::Client, t: &Track) -> Option<(Track, Sound)> {
    let w = wanted(t);
    let (found, id) = match w.deezer {
        Some(id) => (t.clone(), id),
        None => {
            // Videos have intros, so their length says little.
            let w = catalog::Wanted { duration: 0.0, ..w };
            let found = catalog::lookup(http, &w).await?;
            if catalog::is_other_version(&found.title) {
                return None;
            }
            let id = catalog::parse_find(&found.uri)?.deezer?;
            (found, id)
        }
    };
    let s = sound(http, id).await?;
    Some((found, s))
}

/// A video with the clean names and cover of the same song in the catalogue. A video that
/// is longer or shorter than the song gives way to the song itself.
fn dressed(video: Track, song: Track) -> Track {
    if video.source != "youtube" || (video.duration - song.duration).abs() > 8.0 {
        return song;
    }
    Track {
        title: song.title,
        artist: song.artist,
        album: song.album,
        art: song.art.or(video.art.clone()),
        ..video
    }
}

/// The songs YouTube's listeners play together with this one.
async fn mix(db: &SharedDb, t: &Track) -> Vec<Track> {
    let uri = if t.uri.starts_with("youtube:") {
        t.uri.clone()
    } else {
        match catalog::source_for(db, &catalog::find_uri(&wanted(t))).await {
            Ok(u) => u,
            Err(_) => return vec![],
        }
    };
    let Some(id) = uri.strip_prefix("youtube:") else {
        return vec![];
    };
    ytdlp::radio(id).await.unwrap_or_default()
}

/// The radio of an artist, and the best-known songs of similar artists.
async fn neighbours(http: &reqwest::Client, artist: u64) -> (Vec<Track>, Vec<Track>) {
    let songs = |v: Value| -> Vec<Track> {
        let list = v["data"].as_array().cloned().unwrap_or_default();
        list.iter()
            .filter_map(|v| catalog::track_of(v, None))
            .collect()
    };
    let (radio, related) = tokio::join!(
        catalog::get(http, format!("/artist/{artist}/radio?limit=40")),
        catalog::get(http, format!("/artist/{artist}/related?limit=5")),
    );
    let mut near = Vec::new();
    let related = related.unwrap_or_default();
    let ids: Vec<u64> = related["data"]
        .as_array()
        .map(|l| l.iter().filter_map(|a| a["id"].as_u64()).collect())
        .unwrap_or_default();
    let tops = ids.into_iter().map(|id| {
        let http = http.clone();
        async move { catalog::get(&http, format!("/artist/{id}/top?limit=3")).await }
    });
    for top in futures::future::join_all(tops).await.into_iter().flatten() {
        near.extend(songs(top));
    }
    (radio.map(songs).unwrap_or_default(), near)
}

#[derive(serde::Deserialize)]
pub struct Ask {
    /// The song that's playing.
    pub seed: Track,
    /// The song the user picked, which sets the mood.
    pub anchor: Option<Track>,
    /// What's in the queue already.
    pub queue: Vec<Track>,
    /// Artists whose songs were skipped at once.
    #[serde(default)]
    pub skipped: Vec<String>,
}

/// Songs to play next. Empty when nothing could be found (offline, for example).
pub async fn next(db: &SharedDb, http: &reqwest::Client, ask: &Ask) -> Vec<Track> {
    let anchor = ask.anchor.as_ref().unwrap_or(&ask.seed);
    let picked = (anchor.id != ask.seed.id).then_some(anchor);
    let seeds: Vec<&Track> = std::iter::once(&ask.seed).chain(picked).collect();
    let of_mix = async {
        match picked {
            Some(a) => {
                let (x, y) = tokio::join!(mix(db, &ask.seed), mix(db, a));
                vec![x, y]
            }
            None => vec![mix(db, &ask.seed).await],
        }
    };
    let of_look = async {
        match picked {
            Some(a) => {
                let (x, y) = tokio::join!(look_up(http, &ask.seed), look_up(http, a));
                vec![x, y]
            }
            None => vec![look_up(http, &ask.seed).await],
        }
    };
    let (mixes, looks) = tokio::join!(of_mix, of_look);
    let mut pool = Pool::default();
    for (i, list) in mixes.into_iter().enumerate() {
        // The picked song keeps a say, so the mood doesn't drift away.
        let weight = if i == 0 { 5.0 } else { 3.5 };
        let n = list.len().max(1) as f64;
        for (at, t) in list.into_iter().enumerate() {
            pool.add(t, weight * (1.0 - 0.6 * at as f64 / n));
        }
    }
    let mood = looks.iter().rev().flatten().next().map(|(_, s)| s.clone());
    let artist = looks.iter().flatten().next().map_or(0, |(_, s)| s.artist);
    if artist > 0 {
        let (radio, near) = neighbours(http, artist).await;
        radio.into_iter().for_each(|t| pool.add(t, 2.0));
        near.into_iter().for_each(|t| pool.add(t, 1.2));
    }
    let mut not: HashSet<(String, String)> = HashSet::new();
    for t in &ask.queue {
        let (title, artist) = names(t);
        not.insert(name_key(&artist, &title));
    }
    let skipped: HashSet<String> = ask.skipped.iter().map(|a| artist_key(a)).collect();

    let close = pool.best(&seeds, &not, CLOSE_LOOK);
    let looks = close.into_iter().map(|mut c| {
        let http = http.clone();
        async move {
            if let Some((t, s)) = look_up(&http, &c.track).await {
                c.track = dressed(c.track, t);
                c.sound = s;
            } else {
                (c.track.title, c.track.artist) = names(&c.track);
            }
            c
        }
    });
    let mut close: Vec<Candidate> = futures::stream::iter(looks).buffered(5).collect().await;
    // Two uploads can turn out to be the same song.
    let mut once = not.clone();
    close.retain(|c| {
        let (title, artist) = names(&c.track);
        once.insert(name_key(&artist, &title))
    });
    let recent = crate::db::now() - 3 * 3600;
    {
        let db = db.lock().unwrap();
        for c in &mut close {
            if let Some(m) = &mood {
                c.points += alike(m, &c.sound);
            }
            if skipped.contains(&artist_key(&names(&c.track).1)) {
                c.points -= 4.0;
            }
            // The user's own copy plays without looking anything up.
            let (title, artist) = names(&c.track);
            let entry = crate::sources::links::Entry {
                title: title.clone(),
                artist,
                duration: c.track.duration,
                ..Default::default()
            };
            let mine = db.search(&normalize(&title)).unwrap_or_default();
            if let Some(t) = crate::import::best(&entry, &mine) {
                let same = c.track.duration == 0.0 || (t.duration - c.track.duration).abs() < 8.0;
                if t.favorite {
                    c.points += 0.7;
                }
                if t.last_played.is_some_and(|at| at > recent) {
                    c.points -= 3.0;
                }
                if same {
                    c.track = t.clone();
                }
            }
        }
    }
    order(close, BATCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(title: &str, artist: &str) -> Track {
        Track {
            id: format!("{artist}{title}"),
            title: title.into(),
            artist: artist.into(),
            source: catalog::SOURCE.into(),
            duration: 200.0,
            ..Default::default()
        }
    }
    fn c(title: &str, artist: &str, points: f64) -> Candidate {
        Candidate {
            track: t(title, artist),
            points,
            sound: Sound::default(),
        }
    }
    fn sounds(bpm: f64, loudness: f64, year: i32) -> Sound {
        Sound {
            bpm,
            loudness,
            year,
            artist: 1,
        }
    }

    #[test]
    fn compares_how_songs_sound() {
        let ballad = sounds(70.0, -14.0, 2005);
        assert!(alike(&ballad, &sounds(140.0, -13.0, 2008)) > 3.5);
        assert!(alike(&ballad, &sounds(100.0, -6.0, 2024)) < 1.0);
        let unknown = alike(&ballad, &Sound::default());
        assert!((unknown - 2.0).abs() < 0.01);
        assert_eq!(alike(&ballad, &ballad), 4.0);
    }

    #[test]
    fn agreement_wins_and_repeats_are_left_out() {
        let mut p = Pool::default();
        p.add(t("One", "A"), 2.0);
        p.add(t("Two", "B"), 1.5);
        p.add(t("Two (Official Video)", "B"), 1.5);
        p.add(t("Seed", "Cover Band"), 9.0);
        p.add(t("Three (Karaoke)", "C"), 9.0);
        p.add(t("Queued", "D"), 9.0);
        let not = HashSet::from([name_key("D", "Queued")]);
        let seed = t("Seed", "S");
        let best = p.best(&[&seed], &not, 10);
        let titles: Vec<&str> = best.iter().map(|c| c.track.title.as_str()).collect();
        assert_eq!(titles, ["Two", "One"]);
    }

    #[test]
    fn one_artist_does_not_fill_the_pool() {
        let mut p = Pool::default();
        for i in 0..20 {
            p.add(t(&format!("Song {i}"), "A"), 5.0);
        }
        p.add(t("Other", "B"), 1.0);
        let best = p.best(&[&t("Seed", "A")], &HashSet::new(), 18);
        assert_eq!(best.len(), 5);
    }

    #[test]
    fn artists_are_kept_apart() {
        let all = vec![
            c("1", "A", 9.0),
            c("2", "A", 8.9),
            c("3", "A", 8.8),
            c("4", "A", 8.7),
            c("5", "B", 6.0),
            c("6", "C", 5.5),
            c("7", "D", 5.0),
        ];
        let out = order(all, 10);
        let artists: String = out.iter().map(|t| t.artist.as_str()).collect();
        assert_eq!(artists, "ABCDAA");
    }

    /// MELODY_TEST_YTDLP=… cargo test -- --ignored --nocapture vibe_live
    #[tokio::test]
    #[ignore]
    async fn vibe_live() {
        let bin = std::env::var("MELODY_TEST_YTDLP").unwrap();
        let _turn = ytdlp::TEST_LOCK.lock().await;
        ytdlp::init(std::env::temp_dir().join("melody-live"), None, Some(bin));
        let http = reqwest::Client::new();
        let songs = [
            ("Tamally Maak", "Amr Diab", "youtube:EgmXTmj62ic"),
            ("Blinding Lights", "The Weeknd", "youtube:4NRXx6U8ABQ"),
            ("Experience", "Ludovico Einaudi", "youtube:hN_q-_nGv4U"),
            ("Du hast", "Rammstein", "youtube:W3q8Od5qJio"),
        ];
        let runs = songs.map(|(title, artist, uri)| {
            let http = http.clone();
            async move {
                let db: SharedDb =
                    std::sync::Arc::new(Mutex::new(crate::db::Db::memory().unwrap()));
                let mut seed = t(title, artist);
                seed.uri = uri.into();
                let ask = Ask {
                    seed,
                    anchor: None,
                    queue: vec![],
                    skipped: vec![],
                };
                let at = std::time::Instant::now();
                let list = next(&db, &http, &ask).await;
                (title, at.elapsed(), list)
            }
        });
        // One after the other, as in the app.
        for r in runs {
            let (title, took, list) = r.await;
            println!("== {title} ({took:.1?})");
            for x in list {
                println!("   {} – {} [{}]", x.artist, x.title, x.source);
            }
        }
    }
}
