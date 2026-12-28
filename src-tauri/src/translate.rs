//! Lyrics in another language, and written in Latin letters. Uses Google Translate's web
//! service (the lyrics of a song are sent there, only when the user turned this on).
//! Answers are kept, so every song is asked about once.

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const API: &str = "https://translate.googleapis.com/translate_a/single";
/// Characters per request.
const MAX: usize = 3500;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Translated {
    /// Language the lyrics are in, like "ar".
    pub from: String,
    /// One for every line that was sent; empty where there's nothing to show.
    pub lines: Vec<String>,
    /// The same lines in Latin letters; empty when they already are.
    pub latin: Vec<String>,
}

/// Where answers are kept in the database.
pub fn key(lines: &[String], to: &str) -> String {
    let hash = blake3::hash(lines.join("\n").as_bytes()).to_hex();
    format!("tr:{to}:{}", &hash[..24])
}

/// Puts the pieces of an answer back on the lines they belong to.
fn read(v: &Value, count: usize) -> Translated {
    let mut lines = vec![String::new(); count];
    let mut latin = vec![String::new(); count];
    let mut at = 0;
    for piece in v[0].as_array().into_iter().flatten() {
        if let (Some(to), Some(from)) = (piece[0].as_str(), piece[1].as_str()) {
            for (i, part) in to.split('\n').enumerate() {
                if let Some(l) = lines.get_mut(at + i) {
                    l.push_str(part);
                }
            }
            at += from.matches('\n').count();
        } else if let Some(sound) = piece[3].as_str() {
            // How the lyrics themselves sound, all lines in one.
            let parts: Vec<&str> = sound.split('\n').collect();
            if parts.len() == count {
                latin = parts.into_iter().map(String::from).collect();
            }
        }
    }
    let tidy = |l: Vec<String>| l.into_iter().map(|s| s.trim().to_string()).collect();
    Translated {
        from: v[2].as_str().unwrap_or("").to_string(),
        lines: tidy(lines),
        latin: tidy(latin),
    }
}

async fn ask(http: &reqwest::Client, lines: &[&str], to: &str) -> Result<Translated> {
    let r = http
        .post(API)
        .query(&[("client", "gtx"), ("sl", "auto"), ("tl", to)])
        .query(&[("dt", "t"), ("dt", "rm")])
        .form(&[("q", lines.join("\n"))])
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|_| anyhow!("Couldn't reach the translation service"))?;
    if !r.status().is_success() {
        return Err(anyhow!(
            "The translation service is busy ({}). Try again in a few minutes.",
            r.status().as_u16()
        ));
    }
    Ok(read(&r.json().await?, lines.len()))
}

pub async fn translate(http: &reqwest::Client, lines: &[String], to: &str) -> Result<Translated> {
    let mut out = Translated {
        from: String::new(),
        lines: vec![String::new(); lines.len()],
        latin: vec![String::new(); lines.len()],
    };
    // Empty lines stay here: they'd only shift the answer.
    let full: Vec<(usize, String)> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| (i, l.split_whitespace().collect::<Vec<_>>().join(" ")))
        .filter(|(_, l)| !l.is_empty())
        .collect();
    let mut rest = full.as_slice();
    while !rest.is_empty() {
        let mut size = 0;
        let n = rest
            .iter()
            .take_while(|(_, l)| {
                size += l.chars().count() + 1;
                size <= MAX
            })
            .count()
            .max(1);
        let (now, later) = rest.split_at(n);
        let texts: Vec<&str> = now.iter().map(|(_, l)| l.as_str()).collect();
        let got = ask(http, &texts, to).await?;
        for (((i, from), line), latin) in now.iter().zip(got.lines).zip(got.latin) {
            // Lines already in that language need no second copy.
            if !line.eq_ignore_ascii_case(from) {
                out.lines[*i] = line;
            }
            out.latin[*i] = latin;
        }
        if out.from.is_empty() {
            out.from = got.from;
        }
        rest = later;
    }
    if out.from.split('-').next() == to.split('-').next() {
        out.lines.iter_mut().for_each(String::clear);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn answers_land_on_their_lines() {
        // As the service answers: a piece per sentence, then how the original sounds.
        let v = json!([
            [
                ["Oh my love, the night is long\n", "يا حبيبي الليل طويل\n"],
                ["One. ", "واحد. "],
                ["Two\n", "اثنان\n"],
                ["The moon", "والقمر"],
                [null, null, null, "ya habibi\nwahid. athnan\nwalqamar"]
            ],
            null,
            "ar"
        ]);
        let t = read(&v, 3);
        assert_eq!(t.from, "ar");
        assert_eq!(
            t.lines,
            ["Oh my love, the night is long", "One. Two", "The moon"]
        );
        assert_eq!(t.latin, ["ya habibi", "wahid. athnan", "walqamar"]);
        // Sounds that don't fit the lines are left out.
        assert_eq!(read(&v, 4).latin, ["", "", "", ""]);
    }

    #[test]
    fn kept_by_text_and_language() {
        let a = vec!["one".to_string()];
        assert_eq!(key(&a, "en"), key(&a, "en"));
        assert_ne!(key(&a, "en"), key(&a, "ar"));
    }

    /// cargo test translates_live -- --ignored
    #[tokio::test]
    #[ignore]
    async fn translates_live() {
        let lines: Vec<String> = ["يا حبيبي الليل طويل", "", "والقمر فوق البحر"]
            .map(String::from)
            .into();
        let t = translate(&reqwest::Client::new(), &lines, "en")
            .await
            .unwrap();
        assert_eq!(t.from, "ar");
        assert!(t.lines[0].contains("love") && t.lines[1].is_empty());
        assert!(
            t.lines[2].contains("moon") && t.latin[2].contains("bahr"),
            "{t:?}"
        );
    }
}
