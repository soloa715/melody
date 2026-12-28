//! Spotify-style search: songs, albums and artists come from Deezer's free public
//! catalogue (clean names and big covers, no account needed). A catalogue song is a
//! `find:` URI holding its title, artist, album and length; when it is played, Melody
//! looks for the same recording on YouTube Music (then YouTube) and plays that.

use super::{new_track, Item, Page, SearchResults, SharedDb};
use crate::db::Track;
use crate::import::normalize;
use crate::sources::ytdlp;
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

const API: &str = "https://api.deezer.com";
pub const SOURCE: &str = "catalog";

/// What a `find:` URI says about the song it stands for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wanted {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub deezer: Option<u64>,
}

pub fn is_find(uri: &str) -> bool {
    uri.starts_with("find:") || ytdlp::was_soundcloud(uri)
}

/// The song to look for. One saved from SoundCloud goes by its name in the library.
fn wanted_for(db: &SharedDb, uri: &str) -> Option<Wanted> {
    if !ytdlp::was_soundcloud(uri) {
        return parse_find(uri);
    }
    let id = super::track_id(uri);
    let t = db.lock().unwrap().track(&id).ok().flatten()?;
    let (artist, title) = super::youtube::split_title(&t.title, &t.artist);
    Some(Wanted {
        title,
        artist,
        duration: t.duration,
        ..Default::default()
    })
}

pub fn find_uri(w: &Wanted) -> String {
    let mut q = url::form_urlencoded::Serializer::new(String::new());
    if let Some(id) = w.deezer {
        q.append_pair("x", &id.to_string());
    }
    q.append_pair("t", &w.title);
    q.append_pair("a", &w.artist);
    if !w.album.is_empty() {
        q.append_pair("al", &w.album);
    }
    if w.duration > 0.0 {
        q.append_pair("d", &format!("{}", w.duration.round() as u64));
    }
    format!("find:{}", q.finish())
}

pub fn parse_find(uri: &str) -> Option<Wanted> {
    let q = uri.strip_prefix("find:")?;
    let mut w = Wanted::default();
    for (k, v) in url::form_urlencoded::parse(q.as_bytes()) {
        match &*k {
            "t" => w.title = v.into_owned(),
            "a" => w.artist = v.into_owned(),
            "al" => w.album = v.into_owned(),
            "d" => w.duration = v.parse().unwrap_or(0.0),
            "x" => w.deezer = v.parse().ok(),
            _ => {}
        }
    }
    (!w.title.is_empty()).then_some(w)
}

/// A catalogue song as a Melody track.
pub fn song(w: Wanted, art: Option<String>) -> Track {
    let uri = find_uri(&w);
    let mut t = new_track(SOURCE, uri, w.title, w.artist);
    t.album = w.album;
    t.duration = w.duration;
    t.art = art;
    t
}

// ---------- Deezer ----------

/// Deezer's code for "too many requests"; it allows 50 in 5 seconds.
const TOO_MANY: i64 = 4;

pub async fn get(http: &reqwest::Client, path: String) -> Result<Value> {
    let mut tries = 0;
    let v = loop {
        let v: Value = http
            .get(format!("{API}{path}"))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        if v["error"]["code"].as_i64() != Some(TOO_MANY) || tries == 3 {
            break v;
        }
        tries += 1;
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    };
    if let Some(e) = v.get("error") {
        let msg = e.get("message").and_then(Value::as_str).unwrap_or("error");
        return Err(anyhow!("The song catalogue answered: {msg}"));
    }
    Ok(v)
}

fn st<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

fn data(v: &Value) -> &[Value] {
    v.get("data")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn cover(v: &Value) -> Option<String> {
    ["cover_xl", "cover_big", "picture_xl", "picture_big"]
        .iter()
        .map(|k| st(v, k))
        .find(|s| s.starts_with("https://"))
        .map(String::from)
}

/// A Deezer track object as a song. `album` fills in when the object has none (album
/// track lists leave it out).
pub fn track_of(v: &Value, album: Option<&Value>) -> Option<Track> {
    let title = st(v, "title");
    if title.is_empty() || v.get("readable") == Some(&Value::Bool(false)) {
        return None;
    }
    let artist = v.get("artist").map(|a| st(a, "name")).unwrap_or("");
    let al = v.get("album").or(album);
    let w = Wanted {
        title: title.to_string(),
        artist: artist.to_string(),
        album: al.map(|a| st(a, "title")).unwrap_or("").to_string(),
        duration: v.get("duration").and_then(Value::as_f64).unwrap_or(0.0),
        deezer: v.get("id").and_then(Value::as_u64),
    };
    let mut t = song(w, al.and_then(cover));
    t.track_number = v
        .get("track_position")
        .and_then(Value::as_u64)
        .map(|n| n as u32);
    t.disc_number = v
        .get("disk_number")
        .and_then(Value::as_u64)
        .map(|n| n as u32);
    Some(t)
}

fn album_item(v: &Value) -> Option<Item> {
    let id = v.get("id")?.as_u64()?;
    let artist = v.get("artist").map(|a| st(a, "name")).unwrap_or("");
    let year = st(v, "release_date").get(..4).unwrap_or("");
    let subtitle = match (artist.is_empty(), year.is_empty()) {
        (false, false) => format!("{artist} · {year}"),
        (false, true) => artist.to_string(),
        (true, _) => year.to_string(),
    };
    Some(Item {
        id: id.to_string(),
        kind: "album".into(),
        title: st(v, "title").to_string(),
        subtitle,
        art: cover(v),
        source: SOURCE.into(),
    })
}

fn artist_item(v: &Value) -> Option<Item> {
    let id = v.get("id")?.as_u64()?;
    let fans = v.get("nb_fan").and_then(Value::as_u64).unwrap_or(0);
    Some(Item {
        id: id.to_string(),
        kind: "artist".into(),
        title: st(v, "name").to_string(),
        subtitle: if fans > 0 {
            format!("Artist · {} fans", short_count(fans))
        } else {
            "Artist".into()
        },
        art: cover(v),
        source: SOURCE.into(),
    })
}

fn short_count(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.0}K", n as f64 / 1e3),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}

fn enc(q: &str) -> String {
    url::form_urlencoded::byte_serialize(q.as_bytes()).collect()
}

/// Songs, artists and albums for a search, best matches first.
pub async fn search(http: &reqwest::Client, q: &str) -> Result<SearchResults> {
    let q = q.trim();
    if q.is_empty() {
        return Ok(SearchResults::default());
    }
    let e = enc(q);
    let (songs, artists, albums) = tokio::join!(
        get(http, format!("/search?q={e}&limit=30")),
        get(http, format!("/search/artist?q={e}&limit=6")),
        get(http, format!("/search/album?q={e}&limit=12")),
    );
    let songs = songs?;
    let mut items: Vec<Item> = Vec::new();
    if let Ok(a) = artists {
        items.extend(data(&a).iter().filter_map(artist_item));
    }
    // "artist + song" searches find no artists by name; show the top songs' artists.
    if items.is_empty() {
        for a in data(&songs).iter().take(5).filter_map(|t| t.get("artist")) {
            if let Some(i) = artist_item(a) {
                if !items.iter().any(|x| x.id == i.id) {
                    items.push(i);
                }
            }
        }
    }
    if let Ok(a) = albums {
        items.extend(data(&a).iter().filter_map(album_item));
    }
    Ok(SearchResults {
        tracks: data(&songs)
            .iter()
            .filter_map(|v| track_of(v, None))
            .collect(),
        items,
    })
}

/// An album or an artist (top songs and albums).
pub async fn open(http: &reqwest::Client, kind: &str, id: &str) -> Result<Page> {
    let id: u64 = id.parse().map_err(|_| anyhow!("Unknown album or artist"))?;
    if kind == "artist" {
        let (a, top, albums) = tokio::join!(
            get(http, format!("/artist/{id}")),
            get(http, format!("/artist/{id}/top?limit=25")),
            get(http, format!("/artist/{id}/albums?limit=50")),
        );
        let a = a?;
        let mut item = artist_item(&a).ok_or_else(|| anyhow!("Unknown artist"))?;
        item.subtitle = "Popular songs".into();
        return Ok(Page {
            item,
            tracks: top
                .map(|t| data(&t).iter().filter_map(|v| track_of(v, None)).collect())
                .unwrap_or_default(),
            items: albums
                .map(|t| {
                    data(&t)
                        .iter()
                        .filter_map(|v| {
                            let mut i = album_item(v)?;
                            // The artist's own album list leaves the artist out.
                            if !i.subtitle.contains('·') {
                                i.subtitle = format!("{} · {}", a["name"].as_str()?, i.subtitle);
                            }
                            Some(i)
                        })
                        .collect()
                })
                .unwrap_or_default(),
            description: None,
        });
    }
    let a = get(http, format!("/album/{id}")).await?;
    let item = album_item(&a).ok_or_else(|| anyhow!("Unknown album"))?;
    let tracks = a
        .get("tracks")
        .map(|t| {
            data(t)
                .iter()
                .filter_map(|v| track_of(v, Some(&a)))
                .enumerate()
                .map(|(i, mut t)| {
                    t.track_number = t.track_number.or(Some(i as u32 + 1));
                    t
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Page {
        item,
        tracks,
        items: vec![],
        description: None,
    })
}

/// Looks a song up in the catalogue to fill in its album and cover (used for
/// imported playlists, which only have titles and artists). Tries an exact
/// artist/title search first, then a plain one.
pub async fn lookup(http: &reqwest::Client, w: &Wanted) -> Option<Track> {
    let strict = format!(
        "artist:\"{}\" track:\"{}\"",
        w.artist.replace('"', ""),
        normalize(&w.title).replace('"', "")
    );
    let loose = format!("{} {}", w.artist, normalize(&w.title));
    for q in [strict, loose] {
        let Ok(v) = get(http, format!("/search?q={}&limit=15", enc(&q))).await else {
            continue;
        };
        let found: Vec<Track> = data(&v).iter().filter_map(|v| track_of(v, None)).collect();
        if let Some(t) = closest(w, &found) {
            return Some(t);
        }
    }
    None
}

/// The catalogue song that is the same song as `w`, if any.
fn closest(w: &Wanted, found: &[Track]) -> Option<Track> {
    let want_t = normalize(&w.title);
    let want_a = crate::names::artist_key(&w.artist);
    let mut best: Option<(u32, f64, &Track)> = None;
    for t in found {
        let got_t = normalize(&t.title);
        let title = if got_t == want_t {
            2
        } else if !want_t.is_empty() && (got_t.contains(&want_t) || want_t.contains(&got_t)) {
            1
        } else {
            continue;
        };
        let got_a = crate::names::artist_key(&t.artist);
        if !want_a.is_empty() && !got_a.contains(&want_a) && !want_a.contains(&got_a) {
            continue;
        }
        let off = if w.duration > 0.0 && t.duration > 0.0 {
            (t.duration - w.duration).abs()
        } else {
            0.0
        };
        if off > 10.0 {
            continue;
        }
        if best.is_none_or(|(bt, bo, _)| (title, -off) > (bt, -bo)) {
            best = Some((title, off, t));
        }
    }
    best.map(|(_, _, t)| t.clone())
}

/// Gives saved catalogue songs without a cover (from imports) their cover and album,
/// from the catalogue or else from the recording found for them. Runs in the
/// background; each song is tried at most once a week. Returns how many changed.
pub async fn fill_covers(db: &SharedDb, http: &reqwest::Client) -> usize {
    let todo: Vec<Track> = {
        let db = db.lock().unwrap();
        let week_ago = crate::db::now() - 7 * 24 * 3600;
        db.tracks_by_source(SOURCE)
            .unwrap_or_default()
            .into_iter()
            .filter(|t| t.art.is_none())
            .filter(|t| {
                db.kv_get(&format!("cover-tried:{}", t.id))
                    .ok()
                    .flatten()
                    .and_then(|v| v.parse::<i64>().ok())
                    .is_none_or(|at| at < week_ago)
            })
            .take(500)
            .collect()
    };
    let mut changed = 0;
    for mut t in todo {
        let Some(w) = parse_find(&t.uri) else {
            continue;
        };
        let mut art = None;
        if let Some(found) = lookup(http, &w).await {
            art = found.art;
            if t.album.is_empty() {
                t.album = found.album;
            }
        }
        if art.is_none() {
            // The YouTube recording already found for it has a picture too.
            let key = match_key(&w);
            let matched = found()
                .lock()
                .unwrap()
                .get(&key)
                .cloned()
                .or_else(|| db.lock().unwrap().kv_get(&key).ok().flatten());
            art = matched
                .and_then(|u| u.strip_prefix("youtube:").map(String::from))
                .map(|id| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"));
        }
        {
            let db = db.lock().unwrap();
            let _ = db.kv_set(
                &format!("cover-tried:{}", t.id),
                &crate::db::now().to_string(),
            );
            if art.is_some() {
                t.art = art;
                if db.import_tracks(std::slice::from_ref(&t)).is_ok() {
                    changed += 1;
                }
            }
        }
        // Deezer allows 50 requests every 5 seconds.
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    changed
}

// ---------- finding something to play ----------

fn found() -> &'static Mutex<HashMap<String, String>> {
    static F: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    F.get_or_init(Default::default)
}

/// Where the match for a song is kept. The number goes up when matching gets better, so
/// that old mistakes are looked up again.
fn match_key(w: &Wanted) -> String {
    old_match_key(w).replacen("match:", "match2:", 1)
}

/// Where versions before 0.10 kept it.
fn old_match_key(w: &Wanted) -> String {
    match w.deezer {
        Some(id) => format!("match:dz:{id}"),
        None => format!(
            "match:{}|{}|{}",
            normalize(&w.artist),
            normalize(&w.title),
            w.duration.round()
        ),
    }
}

/// Words that mark a different recording than the one asked for.
const OTHER_VERSIONS: &[&str] = &[
    "karaoke",
    "instrumental",
    "cover",
    "remix",
    "remixed",
    "rmx",
    "bootleg",
    "mashup",
    "mash up",
    "workout",
    "phonk",
    "hoodtrap",
    "remake",
    "live",
    "acoustic",
    "slowed",
    "sped up",
    "speed up",
    "spedup",
    "nightcore",
    "chipmunk",
    "chipmunks",
    "السناجب",
    "8d",
    "reverb",
    "lyrics",
    "lyric",
    "1 hour",
    "10 hours",
    "loop",
    "backing track",
    "reaction",
    "tutorial",
    "歌ってみた",
    "ريمكس",
    "ريميكس",
    "رمكس",
    "רמיקס",
    "קאבר",
    "קריוקי",
    "كاريوكي",
    "مسرع",
    "مسرعه",
    "مسرعة",
    "بطيء",
];

/// Words that often mark a remix, but also stand in the names of real recordings
/// ("Radio Edit", "Original Mix"). A result with one is tried after the others.
const MAYBE_OTHER: &[&str] = &[
    "mix",
    "edit",
    "version",
    "extended",
    "club",
    "dj",
    "flip",
    "vip",
    "speed",
    "house",
    "techno",
    "trap",
    "drill",
    "amapiano",
    "piano",
    "ميكس",
    "توزيع",
    "دي جي",
    "مهرجان",
];

/// Whether a result may be another version than the one asked for: its title has a word
/// for one that the song's title doesn't have, or misses the one that was asked for.
fn maybe_other(w: &Wanted, t: &Track) -> bool {
    let (want, got) = (words(&w.title), words(&t.title));
    OTHER_VERSIONS
        .iter()
        .chain(MAYBE_OTHER)
        .filter(|v| !v.starts_with("lyric"))
        .any(|v| {
            let v = format!(" {v} ");
            want.contains(&v) != got.contains(&v)
        })
}

/// Folds what differs in how a name is written: accents, and the Arabic letters and
/// vowel marks people use interchangeably.
fn plain(s: &str) -> String {
    let mut out = String::new();
    for c in normalize(&crate::names::fold(s)).chars() {
        match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => out.push('ا'),
            'ة' => out.push('ه'),
            'ى' => out.push('ي'),
            '\u{64b}'..='\u{652}' | '\u{640}' => {}
            c => out.push(c),
        }
    }
    out
}

/// The people in a credit such as "A, B & C", without spaces so channel names fit.
fn credits(artist: &str) -> Vec<String> {
    let mut all: Vec<String> = artist
        .to_lowercase()
        .replace(" feat. ", ",")
        .replace(" ft. ", ",")
        .replace(" x ", ",")
        .split([',', '&', ';', '/'])
        .map(|a| plain(a).replace(' ', ""))
        .filter(|a| a.chars().count() >= 2 && a != "the" && a != "thecreator")
        .collect();
    let whole = plain(artist).replace(' ', "");
    if !whole.is_empty() && !all.contains(&whole) {
        all.push(whole);
    }
    all
}

const ARABIC: std::ops::RangeInclusive<char> = '\u{600}'..='\u{6ff}';

/// The consonants of a name, the same whether it's written in Arabic or in Latin letters:
/// "Hob Aldaarwish" and "حب الدراويش" are both "bldrx". Vowels go, as Arabic mostly
/// leaves them out, and so do h, w and y, which people write as they like.
fn sounds(s: &str) -> String {
    let mut s = plain(s);
    // One Arabic letter, written with two in Latin.
    for (two, one) in [
        ("sh", "x"),
        ("ch", "x"),
        ("kh", "k"),
        ("gh", "g"),
        ("th", "s"),
        ("dh", "z"),
    ] {
        s = s.replace(two, one);
    }
    let mut out = String::new();
    for c in s.chars() {
        let to = match c {
            'ب' | 'b' | 'p' => 'b',
            'ت' | 'ط' | 't' => 't',
            'ج' | 'غ' | 'j' | 'g' => 'g',
            'خ' | 'ق' | 'ك' | 'k' | 'q' | 'c' => 'k',
            'د' | 'ض' | 'd' => 'd',
            'ز' | 'ذ' | 'ظ' | 'z' => 'z',
            'س' | 'ص' | 'ث' | 's' => 's',
            'ش' | 'x' => 'x',
            'ف' | 'f' | 'v' => 'f',
            'ر' | 'r' => 'r',
            'ل' | 'l' => 'l',
            'م' | 'm' => 'm',
            'ن' | 'n' => 'n',
            _ => continue,
        };
        if !out.ends_with(to) {
            out.push(to);
        }
    }
    out
}

/// The sounds of each word of a name. In Arabic written with Latin letters, 2, 3 and 7
/// stand for letters that `sounds` leaves out as well, and 5 for kh.
fn word_sounds(s: &str) -> Vec<String> {
    plain(s)
        .split(' ')
        .map(|w| {
            if w.chars().all(|c| c.is_ascii_digit()) {
                w.to_string()
            } else {
                sounds(&w.replace('5', "kh").replace('6', "t").replace('9', "s"))
            }
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// Whether two names sound the same though they are spelled differently ("Ala Hesb Wedad"
/// and "Ala Hasab Wedad"), or the words of one all follow each other in the other. That
/// alone isn't sure: the artist has to be right too. `least` is how many consonants two
/// whole names need.
fn sounds_like(a: &str, b: &str, least: usize) -> bool {
    let (a, b) = (word_sounds(a), word_sounds(b));
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let letters = short.concat().len();
    if short == long {
        return letters >= least;
    }
    short.len() >= 2 && letters >= 3 && long.windows(short.len()).any(|w| w == short)
}

/// Whether two names are the same one, the first in Arabic and the other in Latin letters
/// or the other way round. Names with few consonants could be anything.
fn same_in_other_script(a: &str, b: &str) -> bool {
    let arabic = |s: &str| s.chars().any(|c| ARABIC.contains(&c));
    let a_sounds = sounds(a);
    arabic(a) != arabic(b) && a_sounds.len() >= 3 && a_sounds == sounds(b)
}

/// Whether one of the wanted artists is named in a result.
fn names_artist(w: &Wanted, t: &Track) -> bool {
    let text = format!(
        "{} {} {}",
        t.artist,
        t.album_artist.as_deref().unwrap_or(""),
        t.title.replace(['(', ')', '[', ']'], " ")
    );
    let there = plain(&text).replace(' ', "");
    let artists = credits(&w.artist);
    artists.iter().any(|a| there.contains(a))
        || std::iter::once(plain(&t.artist))
            .chain(parts(&t.title))
            .any(|n| {
                let n_sounds = sounds(&n);
                // "Umm Kulthum", "Om Kolthoum" and "أم كلثوم".
                artists.iter().any(|a| {
                    // Three consonants are few: then the names have to begin the same too.
                    let sure = n_sounds.len() >= 4
                        || (n_sounds.len() == 3 && a.chars().next() == n.chars().next());
                    same_in_other_script(a, &n) || (sure && sounds(a) == n_sounds)
                })
            })
}

/// The parts of a title like "Kadabeen | شيرين - كدابين", which often holds the name in
/// two scripts, or the artist or show next to it.
fn parts(title: &str) -> Vec<String> {
    title
        .replace(['\'', '’', '‘', '`'], "") // "Ma'aya" is "Maaya".
        .split(['|', '/', '-', '–', '—', ':', '"', '•'])
        .map(|p| {
            let p = plain(p);
            // "El Kadabeen" and "Kadabeen" are the same name.
            let bare = ["el ", "al ", "the "]
                .iter()
                .find_map(|a| p.strip_prefix(a));
            bare.map(String::from).unwrap_or(p)
        })
        .filter(|p| p.chars().count() >= 2)
        .collect()
}

/// The parts of a result's title that aren't just the artist's name.
fn song_names(w: &Wanted, title: &str) -> Vec<String> {
    let artists: Vec<String> = credits(&w.artist).iter().map(|a| sounds(a)).collect();
    let own = |p: &str| {
        let s = sounds(p);
        s.len() >= 3
            && artists.iter().any(|a| a.contains(&s))
            && !parts(&w.title).iter().any(|x| x == p)
    };
    parts(title).into_iter().filter(|p| !own(p)).collect()
}

/// A second, more forgiving look at a result `fit` turned down: one part of the title is
/// the song's name, and either the artist is named or the length is the same.
fn loosely(w: &Wanted, t: &Track) -> bool {
    let other = |word: &&str| words(&t.title).contains(&format!(" {word} "));
    let asked = |word: &&str| words(&w.title).contains(&format!(" {word} "));
    if OTHER_VERSIONS
        .iter()
        .any(|v| !v.starts_with("lyric") && other(v) && !asked(v))
    {
        return false;
    }
    let artists = credits(&w.artist);
    let want: Vec<String> = parts(&w.title)
        .into_iter()
        .filter(|p| !artists.contains(&p.replace(' ', "")))
        .collect();
    let got = song_names(w, &t.title);
    let other_script = || {
        got.iter()
            .any(|p| want.iter().any(|x| same_in_other_script(x, p)))
    };
    let same_length =
        w.duration > 0.0 && t.duration > 0.0 && (t.duration - w.duration).abs() <= 3.0;
    let other_spelling = || {
        same_length
            && names_artist(w, t)
            && got
                .iter()
                .any(|p| want.iter().any(|x| sounds_like(x, p, 1)))
    };
    if !got.iter().any(|p| want.contains(p)) && !other_script() && !other_spelling() {
        return false;
    }
    names_artist(w, t) || same_length
}

/// Whether a video has the full title of an edit, like "Song (TikTok Version)".
fn same_edit(want: &str, got: &str) -> bool {
    let want = words(want);
    ["tiktok", "tik tok", "best part"]
        .iter()
        .any(|e| want.contains(&format!(" {e} ")))
        && want.split_whitespace().count() >= 4
        && words(got).contains(&want)
}

/// When nothing else plays: the same song by the same artist at another length, such as a
/// concert instead of the studio recording. That's better than skipping it, but a remix or
/// a sped up version isn't. Edits that made the rounds on TikTok are uploaded by anybody,
/// so for them the whole title is enough.
fn last_resorts(w: &Wanted, found: &[Track]) -> Vec<Candidate> {
    let live = |s: &str| words(s).replace(" live ", " ");
    let same_song = |t: &Track| {
        let want = parts(&w.title);
        song_names(w, &t.title)
            .iter()
            .any(|p| want.iter().any(|x| x == p || sounds_like(x, p, 3)))
    };
    let mut c: Vec<(f64, &Track)> = found
        .iter()
        .filter(|t| w.duration > 0.0 && t.duration > 0.0)
        .map(|t| (t.duration / w.duration, t))
        .filter(|(times, t)| {
            let plain_version = is_other_version(&w.title) || !is_other_version(&live(&t.title));
            let theirs = (0.5..=4.0).contains(times) && names_artist(w, t) && same_song(t);
            let edit = (0.3..=4.0).contains(times) && same_edit(&w.title, &t.title);
            plain_version && (theirs || edit)
        })
        .collect();
    c.sort_by(|a, b| a.0.ln().abs().total_cmp(&b.0.ln().abs()));
    c.dedup_by(|a, b| a.1.uri == b.1.uri);
    c.into_iter()
        .take(3)
        .map(|(_, t)| Candidate {
            uri: t.uri.clone(),
            allowed: f64::INFINITY,
            spare: f64::INFINITY,
        })
        .collect()
}

/// How well a search result's title and artist fit; None when it's another song.
pub fn fit(w: &Wanted, t: &Track) -> Option<u32> {
    let want = normalize(&w.title);
    let raw = t.title.to_lowercase();
    let got = normalize(&t.title);
    if want.is_empty() || got.is_empty() {
        return None;
    }
    let has = |text: &str, word: &str| words(text).contains(&format!(" {word} "));
    for word in OTHER_VERSIONS {
        if has(&t.title, word) && !has(&w.title, word) {
            // "Lyrics" videos are the right recording, just a worse source.
            if !matches!(*word, "lyrics" | "lyric") {
                return None;
            }
        }
    }
    let mut s: u32 = if want == got {
        6
    } else if got.contains(&want) || want.contains(&got) {
        3
    } else {
        return None;
    };
    let wa = normalize(&w.artist);
    let ta = normalize(&format!(
        "{} {}",
        t.artist,
        t.album_artist.as_deref().unwrap_or("")
    ));
    if !wa.is_empty() && !ta.trim().is_empty() {
        let first = wa.split(" and ").next().unwrap_or(&wa);
        if ta.contains(first) || normalize(&t.title).contains(first) || names_artist(w, t) {
            s += 4;
        } else if normalize(&format!("{} {}", t.artist, t.title)).contains(&want) {
            // "Artist - Title" uploads by someone else.
            s += 1;
        } else {
            return None;
        }
    }
    if raw.contains("lyric") {
        s = s.saturating_sub(1);
    }
    if raw.contains("official audio") || raw.contains("topic") {
        s += 1;
    }
    Some(s)
}

/// Whether a title says it is a live, karaoke, sped-up… version of a song.
pub fn is_other_version(title: &str) -> bool {
    let title = words(title);
    OTHER_VERSIONS
        .iter()
        .filter(|w| !w.starts_with("lyric"))
        .any(|w| title.contains(&format!(" {w} ")))
}

/// Lowercase words with a space on each side, for whole-word checks.
fn words(s: &str) -> String {
    let w: Vec<String> = s
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect();
    format!(" {} ", w.join(" "))
}

fn ranked<'a>(w: &Wanted, found: &'a [Track]) -> Vec<&'a Track> {
    let mut c: Vec<(bool, u32, f64, usize, &Track)> = found
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            let s = fit(w, t)?;
            let off = if w.duration > 0.0 && t.duration > 0.0 {
                (t.duration - w.duration).abs()
            } else {
                0.0
            };
            (off <= 20.0).then_some((maybe_other(w, t), s, off, i, t))
        })
        .collect();
    c.sort_by(|a, b| {
        (a.0.cmp(&b.0))
            .then(b.1.cmp(&a.1))
            .then(a.2.total_cmp(&b.2))
            .then(a.3.cmp(&b.3))
    });
    c.into_iter().map(|(.., t)| t).collect()
}

/// How far a recording's length may be from the catalogue's: another edit of the song
/// is fine when nothing closer plays, a different recording isn't.
const FAR: f64 = 45.0;

/// A search result worth trying, and how many seconds its length may be off.
#[derive(Clone)]
struct Candidate {
    uri: String,
    allowed: f64,
    /// Seconds off at which it still serves when nothing better plays.
    spare: f64,
}

/// The results to try, best first.
fn candidates(w: &Wanted, music: &[Track], videos: &[Track]) -> Vec<Candidate> {
    let off = |t: &Track| {
        if w.duration > 0.0 && t.duration > 0.0 {
            (t.duration - w.duration).abs()
        } else {
            0.0
        }
    };
    let mut out: Vec<((bool, bool), Candidate)> = Vec::new();
    let mut add = |t: &Track, allowed: f64, spare: f64| {
        if !out.iter().any(|(_, c)| c.uri == t.uri) {
            let someone_else = !t.artist.is_empty() && !names_artist(w, t);
            out.push((
                (maybe_other(w, t), someone_else),
                Candidate {
                    uri: t.uri.clone(),
                    allowed,
                    spare,
                },
            ));
        }
    };
    // YouTube Music's song results are the official recordings; its quick results
    // don't say how long they are or who sings, so looking them up has to tell.
    for t in ranked(w, music).into_iter().take(3) {
        add(t, 6.0, 20.0);
    }
    for t in ranked(w, videos).into_iter().take(4) {
        add(t, 20.0, 20.0);
    }
    for t in music.iter().filter(|t| loosely(w, t)).take(2) {
        add(t, 6.0, 20.0);
    }
    let mut rest: Vec<&Track> = videos
        .iter()
        .filter(|t| off(t) <= FAR && names_or_close(w, t, off(t)))
        .filter(|t| loosely(w, t) || fit(w, t).is_some())
        .collect();
    rest.sort_by(|a, b| off(a).total_cmp(&off(b)));
    for t in rest.into_iter().take(3) {
        add(t, FAR, FAR);
    }
    // What may be a remix or a cover only gets its turn when nothing else plays.
    out.sort_by_key(|(other, _)| *other);
    out.into_iter().map(|(_, c)| c).collect()
}

fn names_or_close(w: &Wanted, t: &Track, off: f64) -> bool {
    off <= 20.0 || names_artist(w, t)
}

/// Recordings that turned out not to play (removed, blocked in this country,
/// age-restricted), so the next search picks another one.
fn unplayable() -> &'static Mutex<HashSet<String>> {
    static U: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    U.get_or_init(Default::default)
}

/// What to search for, one after the other until something plays.
fn queries(w: &Wanted) -> Vec<String> {
    let first = w.artist.split(", ").next().unwrap_or("");
    let mut queries = vec![
        format!("{} {}", w.artist, normalize(&w.title)),
        format!("{} {first}", w.title),
    ];
    queries.dedup_by_key(|q| plain(q));
    queries
}

/// Finds a recording of a catalogue song that really plays and returns its URI
/// (`youtube:<id>`). Answers are remembered so each song is searched for once.
pub async fn source_for(db: &SharedDb, uri: &str) -> Result<String> {
    let got = look_up(db, uri).await;
    if got.is_err() {
        // An older version's match still serves, such as when there's no connection.
        let old = wanted_for(db, uri).and_then(|w| {
            let db = db.lock().unwrap();
            db.kv_get(&old_match_key(&w)).ok().flatten()
        });
        if let Some(u) = old.filter(|u| !u.is_empty() && !unplayable().lock().unwrap().contains(u))
        {
            return Ok(u);
        }
    }
    got
}

/// The YouTube video of a song, if it is known already.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn known_video(db: &SharedDb, uri: &str) -> Option<String> {
    if let Some(id) = uri.strip_prefix("youtube:") {
        return Some(id.to_string());
    }
    let key = match_key(&wanted_for(db, uri)?);
    let saved = db.lock().unwrap().kv_get(&key).ok().flatten()?;
    saved.strip_prefix("youtube:").map(String::from)
}

async fn look_up(db: &SharedDb, uri: &str) -> Result<String> {
    let w = wanted_for(db, uri).ok_or_else(|| anyhow!("Melody doesn't know this song's name"))?;
    let key = match_key(&w);
    if let Some(u) = found().lock().unwrap().get(&key) {
        return Ok(u.clone());
    }
    let saved = db.lock().unwrap().kv_get(&key).ok().flatten();
    if let Some(u) = saved.filter(|u| !u.is_empty()) {
        found().lock().unwrap().insert(key, u.clone());
        return Ok(u);
    }
    let mut trouble = None;
    let mut all = Vec::new();
    for q in queries(&w) {
        let (music, videos) =
            tokio::join!(ytdlp::search("music", &q), ytdlp::search("youtube", &q));
        if let (Err(_), Err(e)) = (&music, &videos) {
            return Err(anyhow!("{e}"));
        }
        let (music, videos) = (music.unwrap_or_default(), videos.unwrap_or_default());
        match first_playable(&w, candidates(&w, &music, &videos)).await {
            Ok(Some(u)) => return Ok(remember(db, key, &u)),
            Ok(None) => {}
            // Nothing on YouTube plays right now, so another search won't help.
            Err(e) if ytdlp::is_general_trouble(&e.to_string()) => return Err(e),
            Err(e) => trouble = Some(e),
        }
        all.extend(music);
        all.extend(videos);
    }
    if let Ok(Some(u)) = first_playable(&w, last_resorts(&w, &all)).await {
        return Ok(remember(db, key, &u));
    }
    Err(trouble.unwrap_or_else(|| anyhow!("Couldn't find \"{}\" by {} to play", w.title, w.artist)))
}

/// The first candidate that plays and has the right length, or else the closest one that
/// plays. The error says why the last one didn't.
async fn first_playable(w: &Wanted, list: Vec<Candidate>) -> Result<Option<String>> {
    let mut spare: Option<(f64, String)> = None;
    let mut last = None;
    let mut general = 0;
    for c in list {
        if unplayable().lock().unwrap().contains(&c.uri) {
            continue;
        }
        let mut got = ytdlp::resolve(&c.uri).await;
        // A hiccup of YouTube or the connection is often over a moment later.
        if general == 0
            && got
                .as_ref()
                .is_err_and(|e| ytdlp::is_general_trouble(&e.to_string()))
        {
            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
            got = ytdlp::resolve(&c.uri).await;
        }
        let s = match got {
            Ok(s) => s,
            Err(e) => {
                if ytdlp::is_general_trouble(&e.to_string()) {
                    general += 1;
                    // Once can be this one video; twice is everything.
                    if general == 2 && spare.is_none() {
                        return Err(e);
                    }
                } else {
                    unplayable().lock().unwrap().insert(c.uri);
                }
                last = Some(e);
                continue;
            }
        };
        let off = if w.duration > 0.0 && s.duration > 0.0 {
            (s.duration - w.duration).abs()
        } else {
            0.0
        };
        if off <= c.allowed {
            return Ok(Some(c.uri));
        }
        if off <= c.spare && spare.as_ref().is_none_or(|(o, _)| off < *o) {
            spare = Some((off, c.uri));
        }
    }
    match (spare, last) {
        (Some((_, u)), _) => Ok(Some(u)),
        (None, Some(e)) => Err(e),
        (None, None) => Ok(None),
    }
}

fn remember(db: &SharedDb, key: String, uri: &str) -> String {
    let _ = db.lock().unwrap().kv_set(&key, uri);
    found().lock().unwrap().insert(key, uri.to_string());
    uri.to_string()
}

/// Forgets a match that turned out not to play, so the next try finds another one.
/// `why` is the reason; trouble with all of YouTube says nothing about the match.
pub fn forget(db: &SharedDb, uri: &str, why: &str) {
    if ytdlp::is_general_trouble(why) {
        return;
    }
    if let Some(w) = wanted_for(db, uri) {
        let key = match_key(&w);
        if let Some(u) = found().lock().unwrap().remove(&key) {
            unplayable().lock().unwrap().insert(u);
        }
        let db = db.lock().unwrap();
        let _ = db.kv_set(&key, "");
        let _ = db.kv_set(&old_match_key(&w), "");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yt(title: &str, artist: &str, duration: f64) -> Track {
        let mut t = new_track(
            "youtube",
            format!("youtube:{title}"),
            title.into(),
            artist.into(),
        );
        t.duration = duration;
        t
    }

    fn wanted(title: &str, artist: &str, duration: f64) -> Wanted {
        Wanted {
            title: title.into(),
            artist: artist.into(),
            duration,
            ..Default::default()
        }
    }

    /// The titles of the videos that would be tried, in order.
    fn tried(w: &Wanted, videos: Vec<Track>) -> Vec<String> {
        let videos: Vec<Track> = videos
            .into_iter()
            .enumerate()
            .map(|(i, mut t)| {
                t.uri = format!("youtube:{i}");
                t
            })
            .collect();
        candidates(w, &[], &videos)
            .iter()
            .map(|c| {
                let t = videos.iter().find(|t| t.uri == c.uri).unwrap();
                t.title.clone()
            })
            .collect()
    }

    // Results YouTube really gave for songs that used to say "Couldn't find".
    #[test]
    fn finds_names_in_two_scripts() {
        let w = wanted("El Kadabeen", "Sherine", 248.0);
        let yt = |t: &str, a: &str, d| yt(t, a, d);
        assert_eq!(
            tried(
                &w,
                vec![
                    yt(
                        "I Knew It – Liars (Kan 3lbali – Kadabeen) MIX 2026",
                        "HOUARI",
                        243.0
                    ),
                    yt("Kadabeen | شيرين - كدابين", "Sherine", 248.0),
                ]
            ),
            ["Kadabeen | شيرين - كدابين"]
        );
        let w = wanted(
            "يا حبيبنا | ريدبُل مزيكا صالونات",
            "Red Bull Sika, Hakim, Houda",
            220.0,
        );
        assert_eq!(
            tried(
                &w,
                vec![yt("يا حبيبنا (كلمات) [Red Bull Sika]", "حكيم", 219.0)]
            )
            .len(),
            1
        );
    }

    // The first of these used to be skipped: the catalogue writes its name in Latin
    // letters, YouTube only in Arabic.
    #[test]
    fn finds_arabic_titles_written_in_latin_letters() {
        let artist = "هبه مسعود";
        let w = wanted("Hob Aldaarwish", artist, 300.0);
        let songs = [
            yt("حب الدارويش", artist, 301.0),
            yt("مغرورة", artist, 277.0),
            yt("هبة مسعود حب الدراويش مسرعه", "حسن", 301.0),
            yt("على العلا", artist, 300.0),
        ];
        let uris = |w: &Wanted, l: &[Track]| -> Vec<String> {
            candidates(w, l, &[]).into_iter().map(|c| c.uri).collect()
        };
        assert_eq!(uris(&w, &songs), ["youtube:حب الدارويش"]);
        let w = wanted("Maghoroorah", artist, 276.0);
        assert_eq!(uris(&w, &songs), ["youtube:مغرورة"]);
        assert!(same_in_other_script("sherine", "شيرين"));
        assert!(!same_in_other_script("hob", "حب"), "too short to be sure");
        assert!(!same_in_other_script("ghaltana", "على العلا"));
    }

    #[test]
    fn finds_other_spellings_of_the_right_artist() {
        let w = wanted("Ala Hesb Wedad Live", "Abdel Halim Hafez", 636.0);
        let right = yt("Ala Hasab Wedad Live", "Abdel Halim Hafez", 637.0);
        let cover = yt("Ala Hasab Wedad Live", "Majid Al Mohandis", 636.0);
        assert_eq!(tried(&w, vec![cover, right]).len(), 1);
        let w = wanted("Bonbony Sa2et Fi Nutella", "Hassan Shakosh", 266.0);
        let t = yt(
            "Mahragan Bonbony Sa'et Fe Neutella",
            "Hassan Shakosh",
            267.0,
        );
        assert_eq!(tried(&w, vec![t]).len(), 1);
        assert!(names_artist(
            &wanted("Aini", "Umm Kulthum", 0.0),
            &yt("Aini", "Om Kolthoum", 0.0)
        ));
        // Someone else's recording waits for the artist's own.
        let w = wanted("Khalik Maaya", "Amr Diab", 232.0);
        let list = vec![
            yt("KHALIK MAAYA", "Amira Zouhair", 232.0),
            yt("Khaleek Maaya", "Amr Diab", 235.0),
        ];
        assert_eq!(tried(&w, list)[0], "Khaleek Maaya");
    }

    #[test]
    fn accents_can_be_written_in_two_ways() {
        let w = wanted("Kurs\u{327}uni Renkler", "Sezen Aksu", 277.0);
        let list = vec![yt("Kur\u{15f}uni Renkler", "Sezen Aksu", 278.0)];
        assert_eq!(ranked(&w, &list).len(), 1);
        assert_eq!(plain("Kur\u{15f}un"), "kursun");
    }

    #[test]
    fn another_length_is_better_than_nothing() {
        let w = wanted("Zidini Ishqan", "Kadim Al Sahir", 331.0);
        let list = [
            yt("Zeidini Ishqan (Remix)", "Kadim Al Sahir", 331.0),
            yt("Zeidini Ishqan", "Somebody", 331.0),
            yt("Zeidini Ishqan (Live)", "Kadim Al Sahir", 463.0),
            yt("Another Song", "Kadim Al Sahir", 331.0),
        ];
        let got = last_resorts(&w, &list);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].uri, list[2].uri);
    }

    // The results YouTube really gave.
    #[test]
    fn edits_are_found_by_their_whole_title() {
        let uri = |t: &str| format!("youtube:{t}");
        let w = wanted("Government Hooker (Tiktok Version)", "Altered", 234.0);
        let list = [
            yt(
                "Lady Gaga Government Hooker (Tiktok Version)",
                "RoseSenpai",
                113.0,
            ),
            yt(
                "Lady Gaga - Government Hooker (D00nik Remix)",
                "D00nik",
                177.0,
            ),
            yt(
                "[1 HOUR] Lady Gaga Government Hooker (Tiktok Version)",
                "Hour Loop",
                3602.0,
            ),
        ];
        let got = last_resorts(&w, &list);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].uri, uri(&list[0].title));
        let w = wanted(
            "Sir This Is A Cutthroat Fashion - Best Part",
            "Underdog",
            74.0,
        );
        let list = [
            yt(
                "Sir This Is A Cutthroat Fashion (Best Part)",
                "eternal!",
                74.0,
            ),
            yt("Sir, This Is A Cutthroat Fashion", "Her Words Kill", 320.0),
        ];
        let got = last_resorts(&w, &list);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].uri, uri(&list[0].title));
        // Not for songs in general: that would be somebody's cover.
        let w = wanted("Someone Like You - Live Version", "Adele", 285.0);
        let list = [yt("Someone Like You (Live Version)", "Somebody", 285.0)];
        assert!(last_resorts(&w, &list).is_empty());
    }

    #[test]
    fn remixes_come_after_the_original() {
        let w = wanted("Infinity", "Jaymes Young", 238.0);
        let list = vec![
            yt("Infinity (PRETTY YOUNG Remix)", "Jaymes Young", 238.0),
            yt("Infinity (Piano Version)", "Jaymes Young", 238.0),
            yt("Infinity (Some DJ Edit)", "Jaymes Young", 238.0),
            yt("Jaymes Young - Infinity", "A Fan", 241.0),
        ];
        let got = tried(&w, list.clone());
        assert_eq!(got[0], "Jaymes Young - Infinity");
        assert!(got.iter().all(|t| !t.contains("Remix")));
        // Also when the song search has only the edits, and the videos the original.
        let c = candidates(&w, &list[..3], &list[3..]);
        assert_eq!(c[0].uri, list[3].uri);
        // Whoever asks for the remix gets the remix.
        let w = wanted("Infinity (PRETTY YOUNG Remix)", "Jaymes Young", 238.0);
        assert!(tried(&w, list)[0].contains("Remix"));
    }

    #[test]
    fn songs_from_soundcloud_are_looked_up_by_name() {
        let db: SharedDb = std::sync::Arc::new(Mutex::new(crate::db::Db::memory().unwrap()));
        let uri = "ytdlp://https://soundcloud.com/label/tune";
        assert!(is_find(uri) && wanted_for(&db, uri).is_none());
        let mut t = new_track(
            "soundcloud",
            uri.into(),
            "Band - Tune".into(),
            "Label".into(),
        );
        t.duration = 181.0;
        db.lock().unwrap().import_tracks(&[t]).unwrap();
        assert_eq!(wanted_for(&db, uri), Some(wanted("Tune", "Band", 181.0)));
    }

    #[test]
    fn known_videos_go_to_the_watch() {
        let db: SharedDb = std::sync::Arc::new(Mutex::new(crate::db::Db::memory().unwrap()));
        assert_eq!(known_video(&db, "youtube:abc").as_deref(), Some("abc"));
        let w = wanted("Hello", "Adele", 295.0);
        let uri = find_uri(&w);
        assert_eq!(known_video(&db, &uri), None);
        remember(&db, match_key(&w), "youtube:xyz");
        assert_eq!(known_video(&db, &uri).as_deref(), Some("xyz"));
    }

    #[test]
    fn matches_of_older_versions_are_looked_up_again() {
        let w = wanted("Infinity", "Jaymes Young", 238.0);
        assert_eq!(old_match_key(&w), "match:jaymes young|infinity|238");
        assert_eq!(match_key(&w), "match2:jaymes young|infinity|238");
    }

    #[test]
    fn another_edit_is_a_last_resort() {
        let w = wanted("مكسرات", "Ahmed Saad", 151.0);
        let lyrics = "مكسرات مع الكلمات / Ahmed Saad - Mekassarat";
        assert_eq!(tried(&w, vec![yt(lyrics, "أحمد سعد", 181.0)]), [lyrics]);
        // The same title by someone else at another length is another song.
        let w = wanted("Edge of Sleep", "Dalby", 166.0);
        assert!(tried(&w, vec![yt("Edge of Sleep", "Audiolaby", 340.0)]).is_empty());
        assert!(tried(&w, vec![yt("Edge of Sleep", "Audiolaby", 195.0)]).is_empty());
    }

    #[test]
    fn any_of_the_artists_will_do() {
        let w = wanted("Tremendo", "Myke Towers, Rauw Alejandro", 200.0);
        let named = yt("Tremendo", "Rauw Alejandro", 203.0);
        let other = yt("Tremendo", "Somebody", 200.0);
        assert_eq!(ranked(&w, &[other, named])[0].artist, "Rauw Alejandro");
        assert_eq!(plain("أغنية"), plain("اغنيه"));
    }

    /// Needs the network and yt-dlp: MELODY_TEST_YTDLP=… cargo test -- --ignored finds_live
    #[tokio::test]
    #[ignore]
    async fn finds_live() {
        let Ok(bin) = std::env::var("MELODY_TEST_YTDLP") else {
            return;
        };
        let _turn = ytdlp::TEST_LOCK.lock().await;
        ytdlp::init(std::env::temp_dir().join("melody-live"), None, Some(bin));
        let db: SharedDb = std::sync::Arc::new(Mutex::new(crate::db::Db::memory().unwrap()));
        for w in [
            wanted("نام الليل", "Fadel Chaker", 250.0),
            wanted("مكسرات", "Ahmed Saad", 151.0),
            wanted("step by step", "morning stroll", 130.0),
            wanted("El Kadabeen", "Sherine", 248.0),
            wanted("Hob Aldaarwish", "هبه مسعود", 300.0),
            wanted("Ghaltana", "هبه مسعود", 285.0),
            wanted("Ala Keefi", "هبه مسعود", 259.0),
            wanted("Tannesh", "هبه مسعود", 204.0),
            wanted("Yagamal", "هبه مسعود", 276.0),
        ] {
            let got = source_for(&db, &find_uri(&w)).await;
            println!("{} | {} -> {got:?}", w.artist, w.title);
        }
    }

    #[test]
    fn find_uris_round_trip() {
        let w = Wanted {
            title: "Get Lucky (feat. Pharrell & Nile)".into(),
            artist: "Daft Punk".into(),
            album: "Random Access Memories".into(),
            duration: 369.0,
            deezer: Some(67238735),
        };
        let uri = find_uri(&w);
        assert!(is_find(&uri));
        assert_eq!(parse_find(&uri), Some(w));
        assert_eq!(parse_find("find:a=x"), None);
    }

    #[test]
    fn picks_the_real_recording() {
        let w = Wanted {
            title: "Get Lucky (Radio Edit - feat. Pharrell Williams and Nile Rodgers)".into(),
            artist: "Daft Punk".into(),
            duration: 248.0,
            ..Default::default()
        };
        let found = vec![
            yt("Get Lucky (Karaoke Version)", "Sing King", 248.0),
            yt("Get Lucky - 10 hours", "", 36000.0),
            yt("Get Lucky (Official Audio)", "Daft Punk", 369.0),
            yt("Get Lucky (Radio Edit)", "Daft Punk", 248.0),
            yt("Nothing like it", "Daft Punk", 248.0),
        ];
        let r = ranked(&w, &found);
        assert_eq!(r[0].title, "Get Lucky (Radio Edit)");
        assert!(r.iter().all(|t| !t.title.contains("Karaoke")));
        assert!(r.iter().all(|t| !t.title.contains("Nothing")));
    }

    #[test]
    fn music_results_without_artist_still_count() {
        let w = Wanted {
            title: "Veridis Quo".into(),
            artist: "Daft Punk".into(),
            ..Default::default()
        };
        let found = vec![yt("Veridis Quo", "", 0.0)];
        assert_eq!(ranked(&w, &found).len(), 1);
        // Whole words only: "Alive" isn't a live recording.
        let w = Wanted {
            title: "Alive".into(),
            artist: "Daft Punk".into(),
            ..Default::default()
        };
        assert_eq!(ranked(&w, &[yt("Alive", "Daft Punk", 0.0)]).len(), 1);
        assert!(ranked(&w, &[yt("Alive (Live)", "Daft Punk", 0.0)]).is_empty());
    }

    #[test]
    fn reads_deezer_tracks() {
        let v: Value = serde_json::json!({
            "id": 66609426, "readable": true,
            "title": "Get Lucky (Radio Edit - feat. Pharrell Williams and Nile Rodgers)",
            "duration": 248,
            "artist": {"name": "Daft Punk"},
            "album": {"title": "Get Lucky", "cover_xl": "https://cdn-images.dzcdn.net/x/1000.jpg"}
        });
        let t = track_of(&v, None).unwrap();
        assert_eq!(t.source, SOURCE);
        assert_eq!(t.artist, "Daft Punk");
        assert_eq!(t.album, "Get Lucky");
        assert_eq!(t.duration, 248.0);
        assert_eq!(
            t.art.as_deref(),
            Some("https://cdn-images.dzcdn.net/x/1000.jpg")
        );
        assert_eq!(parse_find(&t.uri).unwrap().deezer, Some(66609426));
    }
}

#[cfg(test)]
mod live_tests {
    /// Needs the network: cargo test -- --ignored catalog_live
    #[tokio::test]
    #[ignore]
    async fn catalog_live() {
        let http = reqwest::Client::new();
        let r = super::search(&http, "daft punk").await.unwrap();
        assert!(!r.tracks.is_empty());
        println!(
            "{:?}",
            r.tracks
                .iter()
                .take(3)
                .map(|t| (&t.title, &t.artist, &t.album, t.duration))
                .collect::<Vec<_>>()
        );
        println!(
            "{:?}",
            r.items
                .iter()
                .take(4)
                .map(|i| (&i.kind, &i.title, &i.subtitle))
                .collect::<Vec<_>>()
        );
        let a = r.items.iter().find(|i| i.kind == "album").unwrap();
        let p = super::open(&http, "album", &a.id).await.unwrap();
        println!(
            "album {} {} tracks, first {:?}",
            p.item.title,
            p.tracks.len(),
            p.tracks.first().map(|t| (&t.title, t.track_number))
        );
        let ar = r.items.iter().find(|i| i.kind == "artist").unwrap();
        let p = super::open(&http, "artist", &ar.id).await.unwrap();
        println!(
            "artist {} {} top, {} albums",
            p.item.title,
            p.tracks.len(),
            p.items.len()
        );
        let w = super::Wanted {
            title: "Blinding Lights".into(),
            artist: "The Weeknd".into(),
            duration: 200.0,
            ..Default::default()
        };
        println!(
            "lookup {:?}",
            super::lookup(&http, &w).await.map(|t| (t.album, t.art))
        );
        let (name, e) = crate::sources::spotify_link::fetch(
            &http,
            "https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M",
        )
        .await
        .unwrap();
        if let Ok(bin) = std::env::var("MELODY_TEST_YTDLP") {
            let _turn = crate::sources::ytdlp::TEST_LOCK.lock().await;
            crate::sources::ytdlp::init(std::env::temp_dir().join("melody-live"), None, Some(bin));
            for (t, a, d) in [
                ("Blinding Lights", "The Weeknd", 200.0),
                (
                    "Get Lucky (Radio Edit - feat. Pharrell Williams and Nile Rodgers)",
                    "Daft Punk",
                    248.0,
                ),
                ("لما بدا يتثنى", "Fairuz", 0.0),
            ] {
                let w = super::Wanted {
                    title: t.into(),
                    artist: a.into(),
                    duration: d,
                    ..Default::default()
                };
                let q = format!("{} {}", w.artist, crate::import::normalize(&w.title));
                let music = crate::sources::ytdlp::search("music", &q).await.unwrap();
                let videos = crate::sources::ytdlp::search("youtube", &q).await.unwrap();
                println!(
                    "{t}: music {:?}",
                    super::ranked(&w, &music)
                        .iter()
                        .take(3)
                        .map(|t| (&t.title, &t.artist))
                        .collect::<Vec<_>>()
                );
                println!(
                    "{t}: videos {:?}",
                    super::ranked(&w, &videos)
                        .iter()
                        .take(3)
                        .map(|t| (&t.title, &t.artist, t.duration))
                        .collect::<Vec<_>>()
                );
            }
        }
        println!(
            "spotify {name}: {} songs, first {:?}",
            e.len(),
            e.first().map(|e| (&e.title, &e.artist, e.duration))
        );
    }
}
