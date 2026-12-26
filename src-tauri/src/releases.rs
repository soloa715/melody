//! New albums and singles by the artists the user plays most, from Deezer's catalogue.

use crate::db::{now, Track};
use crate::names::{artist_key, artist_name};
use crate::sources::{catalog, Item, SharedDb};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const KEEP: i64 = 12 * 3600;
const ARTISTS: usize = 24;
/// How new "new" is, in days.
const DAYS: i64 = 60;

#[derive(Serialize, Deserialize)]
struct Kept {
    at: i64,
    artists: Vec<String>,
    items: Vec<Item>,
}

/// The artists played and liked most, best first.
fn favourites(tracks: &[Track]) -> Vec<String> {
    let mut score: HashMap<String, (f64, String)> = HashMap::new();
    for t in tracks {
        if matches!(t.source.as_str(), "radio" | "podcast") {
            continue;
        }
        let points = t.play_count as f64 + if t.favorite { 3.0 } else { 0.0 };
        let key = artist_key(&t.artist);
        if points == 0.0 || key.is_empty() || key.starts_with("unknown") {
            continue;
        }
        let e = score
            .entry(key)
            .or_insert_with(|| (0.0, artist_name(&t.artist)));
        e.0 += points;
    }
    let mut all: Vec<_> = score.into_values().collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    all.into_iter().take(ARTISTS).map(|(_, n)| n).collect()
}

/// Days since 1970 of a date like 2026-12-24.
fn day(date: &str) -> Option<i64> {
    let mut p = date.splitn(3, '-').map(|x| x.parse::<i64>().ok());
    let (y, m, d) = (p.next()??, p.next()??, p.next()??);
    if y < 1900 || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Counting years from March puts the leap day at the end.
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y / 400, y % 400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}

async fn artist_id(db: &SharedDb, http: &reqwest::Client, name: &str) -> Option<String> {
    let key = format!("dz-artist:{}", artist_key(name));
    if let Ok(Some(id)) = db.lock().unwrap().kv_get(&key) {
        return Some(id).filter(|i| !i.is_empty());
    }
    let q: String = url::form_urlencoded::byte_serialize(name.as_bytes()).collect();
    let v = catalog::get(http, format!("/search/artist?q={q}&limit=5"))
        .await
        .ok()?;
    let id = v["data"]
        .as_array()?
        .iter()
        .find(|a| artist_key(a["name"].as_str().unwrap_or("")) == artist_key(name))
        .and_then(|a| a["id"].as_u64())
        .map(|i| i.to_string());
    let _ = db
        .lock()
        .unwrap()
        .kv_set(&key, id.as_deref().unwrap_or_default());
    id
}

/// The new ones in an artist's list of albums, with the day they came out.
fn fresh(albums: &serde_json::Value, artist: &str, today: i64) -> Vec<(i64, Item)> {
    albums["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let out = day(a["release_date"].as_str()?)?;
            // Announced albums can't be played yet.
            if out > today || out < today - DAYS {
                return None;
            }
            let kind = match a["record_type"].as_str() {
                Some("album") => "Album",
                Some("ep") => "EP",
                Some("compile") => return None,
                _ => "Single",
            };
            Some((
                out,
                Item {
                    id: a["id"].as_u64()?.to_string(),
                    kind: "album".into(),
                    title: a["title"].as_str()?.to_string(),
                    subtitle: format!("{artist} · {kind}"),
                    art: ["cover_xl", "cover_big"]
                        .iter()
                        .find_map(|k| a[*k].as_str())
                        .map(String::from),
                    source: catalog::SOURCE.into(),
                },
            ))
        })
        .collect()
}

/// The newest first. Looked up at most twice a day, unless other artists came to the top.
pub async fn new_releases(db: &SharedDb, http: &reqwest::Client) -> Result<Vec<Item>> {
    use futures_util::StreamExt;
    let (artists, kept) = {
        let db = db.lock().unwrap();
        let kept: Option<Kept> = db
            .kv_get("new-releases")?
            .and_then(|s| serde_json::from_str(&s).ok());
        (favourites(&db.tracks()?), kept)
    };
    if artists.is_empty() {
        return Ok(vec![]);
    }
    if let Some(k) = &kept {
        let age = now() - k.at;
        let known: HashSet<&String> = k.artists.iter().collect();
        let others = artists.iter().filter(|a| !known.contains(a)).count();
        if (0..KEEP).contains(&age) && (others < 4 || age < 1800) {
            return Ok(kept.map(|k| k.items).unwrap_or_default());
        }
    }
    let today = now() / 86_400;
    let found: Vec<Option<Vec<(i64, Item)>>> = futures_util::stream::iter(artists.clone())
        .map(|name| async move {
            let id = artist_id(db, http, &name).await?;
            let v = catalog::get(http, format!("/artist/{id}/albums?limit=100"))
                .await
                .ok()?;
            Some(fresh(&v, &name, today))
        })
        .buffered(3)
        .collect()
        .await;
    if found.iter().all(Option::is_none) {
        // No internet: the ones from before are better than none.
        return Ok(kept.map(|k| k.items).unwrap_or_default());
    }
    let mut all: Vec<(i64, Item)> = found.into_iter().flatten().flatten().collect();
    all.sort_by_key(|(day, _)| std::cmp::Reverse(*day));
    let mut seen = HashSet::new();
    // The same record often comes in a clean and an explicit version.
    all.retain(|(_, i)| seen.insert((i.title.to_lowercase(), i.subtitle.clone())));
    let items: Vec<Item> = all.into_iter().map(|(_, i)| i).take(24).collect();
    let keep = Kept {
        at: now(),
        artists,
        items: items.clone(),
    };
    db.lock()
        .unwrap()
        .kv_set("new-releases", &serde_json::to_string(&keep)?)?;
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn counts_days() {
        assert_eq!(day("1970-01-01"), Some(0));
        assert_eq!(day("2000-03-01"), Some(11_017));
        assert_eq!(day("2026-12-26"), Some(20_813));
        assert_eq!(day("0000-00-00"), None);
        assert_eq!(day(""), None);
    }

    #[test]
    fn finds_what_is_new() {
        let v = json!({ "data": [
            { "id": 1, "title": "New", "release_date": "2026-12-20", "record_type": "single" },
            { "id": 2, "title": "Soon", "release_date": "2027-01-20", "record_type": "album" },
            { "id": 3, "title": "Old", "release_date": "2020-01-20", "record_type": "album" },
            { "id": 4, "title": "Best of", "release_date": "2026-12-20", "record_type": "compile" },
        ]});
        let got = fresh(&v, "Someone", day("2026-12-26").unwrap());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].1.subtitle, "Someone · Single");
    }

    #[test]
    fn ranks_artists_by_plays_and_likes() {
        let t = |artist: &str, plays: i64, favorite: bool| Track {
            artist: artist.into(),
            play_count: plays,
            favorite,
            ..Default::default()
        };
        let got = favourites(&[
            t("Daft Punk", 2, false),
            t("Daft Punk - Topic", 3, false),
            t("Fairuz", 1, true),
            t("Nobody", 0, false),
        ]);
        assert_eq!(got, ["Daft Punk", "Fairuz"]);
    }

    /// cargo test new_releases_live -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn new_releases_live() {
        let db = crate::db::Db::memory().unwrap();
        let songs: Vec<Track> = [
            "Drake",
            "Amr Diab",
            "David Guetta",
            "Taylor Swift",
            "Marwan Pablo",
        ]
        .iter()
        .map(|a| Track {
            id: a.to_string(),
            source: "catalog".into(),
            uri: format!("find:{a}"),
            title: "x".into(),
            artist: a.to_string(),
            ..Default::default()
        })
        .collect();
        db.import_tracks(&songs).unwrap();
        for s in &songs {
            db.record_play(&s.id).unwrap();
        }
        let db = std::sync::Arc::new(std::sync::Mutex::new(db));
        let http = reqwest::Client::new();
        let got = new_releases(&db, &http).await.unwrap();
        for i in &got {
            println!("{} | {}", i.title, i.subtitle);
        }
        assert!(!got.is_empty());
        let again = std::time::Instant::now();
        assert_eq!(new_releases(&db, &http).await.unwrap(), got);
        assert!(again.elapsed().as_millis() < 100);
    }
}
