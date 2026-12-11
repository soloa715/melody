//! ListenBrainz scrobbling: an open, free alternative to Last.fm. The user pastes the
//! token from https://listenbrainz.org/settings/ into Settings.

use crate::db::Track;
use serde_json::{json, Value};

const API: &str = "https://api.listenbrainz.org/1";

/// Checks a token and returns the account name.
pub async fn validate(http: &reqwest::Client, token: &str) -> anyhow::Result<String> {
    let v: Value = http
        .get(format!("{API}/validate-token"))
        .header("Authorization", format!("Token {}", token.trim()))
        .send()
        .await?
        .json()
        .await?;
    if v["valid"].as_bool() != Some(true) {
        anyhow::bail!("ListenBrainz didn't accept that token");
    }
    Ok(v["user_name"].as_str().unwrap_or_default().to_string())
}

/// Whether a track is worth scrobbling: real songs with a known artist.
pub fn scrobbleable(t: &Track) -> bool {
    !matches!(t.source.as_str(), "radio" | "podcast")
        && !t.artist.trim().is_empty()
        && t.artist != "Unknown Artist"
        && !t.title.trim().is_empty()
}

/// The JSON ListenBrainz expects. `listened_at` is None for "playing now".
pub fn payload(t: &Track, listened_at: Option<i64>) -> Value {
    let mut meta = json!({
        "artist_name": t.artist,
        "track_name": t.title,
        "additional_info": {
            "media_player": "Melody",
            "submission_client": "Melody",
            "submission_client_version": env!("CARGO_PKG_VERSION"),
        }
    });
    if !t.album.is_empty() && t.album != "Unknown Album" {
        meta["release_name"] = json!(t.album);
    }
    if t.duration > 0.0 {
        meta["additional_info"]["duration_ms"] = json!((t.duration * 1000.0) as i64);
    }
    let mut listen = json!({ "track_metadata": meta });
    if let Some(ts) = listened_at {
        listen["listened_at"] = json!(ts);
    }
    json!({
        "listen_type": if listened_at.is_some() { "single" } else { "playing_now" },
        "payload": [listen],
    })
}

pub async fn submit(http: &reqwest::Client, token: &str, t: &Track, listened_at: Option<i64>) {
    if token.is_empty() || !scrobbleable(t) {
        return;
    }
    let r = http
        .post(format!("{API}/submit-listens"))
        .header("Authorization", format!("Token {token}"))
        .json(&payload(t, listened_at))
        .send()
        .await;
    if let Err(e) = r {
        log::info!("ListenBrainz submit failed: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_listens() {
        let t = Track {
            source: "local".into(),
            title: "Song".into(),
            artist: "Band".into(),
            album: "LP".into(),
            duration: 200.5,
            ..Default::default()
        };
        let p = payload(&t, Some(1700000000));
        assert_eq!(p["listen_type"], "single");
        assert_eq!(p["payload"][0]["listened_at"], 1700000000);
        assert_eq!(p["payload"][0]["track_metadata"]["release_name"], "LP");
        assert_eq!(
            p["payload"][0]["track_metadata"]["additional_info"]["duration_ms"],
            200500
        );
        let now = payload(&t, None);
        assert_eq!(now["listen_type"], "playing_now");
        assert!(now["payload"][0].get("listened_at").is_none());
        assert!(!scrobbleable(&Track {
            source: "radio".into(),
            ..t.clone()
        }));
        assert!(!scrobbleable(&Track {
            artist: "Unknown Artist".into(),
            ..t
        }));
    }
}
