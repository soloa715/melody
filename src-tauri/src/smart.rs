//! Smart playlists: saved rules ("genre contains jazz", "added in the last 30 days",
//! "played more than 5 times") that turn into a safe SQL query over the library.

use rusqlite::types::Value;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rule {
    /// title, artist, album, album_artist, genre, year, play_count, duration, favorite,
    /// date_added, last_played, source
    pub field: String,
    /// Text: contains, not_contains, is, is_not, starts_with.
    /// Numbers: eq, gt, lt. Dates: within_days, not_within_days. favorite: is_true, is_false.
    pub op: String,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rules {
    /// "all" or "any"
    #[serde(default = "all")]
    pub mode: String,
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// random, title, artist, album, year, date_added, play_count, last_played
    #[serde(default = "random")]
    pub sort: String,
    /// 0 = no limit
    #[serde(default)]
    pub limit: u32,
}

fn all() -> String {
    "all".into()
}
fn random() -> String {
    "random".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartPlaylist {
    pub id: String,
    pub name: String,
    pub rules: Rules,
}

const TEXT: &[&str] = &[
    "title",
    "artist",
    "album",
    "album_artist",
    "genre",
    "source",
];
const NUM: &[&str] = &["year", "play_count", "duration"];
const DATE: &[&str] = &["date_added", "last_played"];

fn like_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// Builds `WHERE … ORDER BY … LIMIT …` and its parameters. Field and operator names are
/// checked against fixed lists; values only ever travel as parameters.
pub fn to_sql(r: &Rules, now: i64) -> anyhow::Result<(String, Vec<Value>)> {
    let mut parts = Vec::new();
    let mut params: Vec<Value> = Vec::new();
    for rule in &r.rules {
        let f = rule.field.as_str();
        let v = rule.value.trim();
        let clause = if TEXT.contains(&f) {
            let col = format!("COALESCE({f}, '')");
            match rule.op.as_str() {
                "contains" | "not_contains" | "starts_with" => {
                    let pat = match rule.op.as_str() {
                        "starts_with" => format!("{}%", like_escape(v)),
                        _ => format!("%{}%", like_escape(v)),
                    };
                    params.push(Value::Text(pat));
                    let not = if rule.op == "not_contains" {
                        "NOT "
                    } else {
                        ""
                    };
                    format!("{col} {not}LIKE ? ESCAPE '\\'")
                }
                "is" | "is_not" => {
                    params.push(Value::Text(v.to_string()));
                    let op = if rule.op == "is" { "=" } else { "<>" };
                    format!("{col} {op} ? COLLATE NOCASE")
                }
                op => anyhow::bail!("unknown operator {op} for {f}"),
            }
        } else if NUM.contains(&f) {
            let n: f64 = v
                .parse()
                .map_err(|_| anyhow::anyhow!("{f} needs a number"))?;
            params.push(Value::Real(n));
            let op = match rule.op.as_str() {
                "eq" => "=",
                "gt" => ">",
                "lt" => "<",
                op => anyhow::bail!("unknown operator {op} for {f}"),
            };
            format!("COALESCE({f}, 0) {op} ?")
        } else if DATE.contains(&f) {
            let days: f64 = v
                .parse()
                .map_err(|_| anyhow::anyhow!("{f} needs a number of days"))?;
            params.push(Value::Integer(now - (days * 86400.0) as i64));
            match rule.op.as_str() {
                "within_days" => format!("COALESCE({f}, 0) >= ?"),
                "not_within_days" => format!("COALESCE({f}, 0) < ?"),
                op => anyhow::bail!("unknown operator {op} for {f}"),
            }
        } else if f == "favorite" {
            match rule.op.as_str() {
                "is_true" => "favorite = 1".into(),
                "is_false" => "favorite = 0".into(),
                op => anyhow::bail!("unknown operator {op} for favorite"),
            }
        } else {
            anyhow::bail!("unknown field {f}");
        };
        parts.push(format!("({clause})"));
    }
    let joiner = if r.mode == "any" { " OR " } else { " AND " };
    let mut sql = String::from("WHERE source NOT IN ('radio', 'podcast')");
    if !parts.is_empty() {
        sql.push_str(&format!(" AND ({})", parts.join(joiner)));
    }
    let order = match r.sort.as_str() {
        "title" => "title COLLATE NOCASE",
        "artist" => "artist COLLATE NOCASE, album COLLATE NOCASE, disc_number, track_number",
        "album" => "album COLLATE NOCASE, disc_number, track_number",
        "year" => "year DESC",
        "date_added" => "date_added DESC",
        "play_count" => "play_count DESC",
        "last_played" => "last_played DESC",
        _ => "RANDOM()",
    };
    sql.push_str(&format!(" ORDER BY {order}"));
    let limit = if r.limit == 0 {
        5000
    } else {
        r.limit.min(5000)
    };
    sql.push_str(&format!(" LIMIT {limit}"));
    Ok((sql, params))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(field: &str, op: &str, value: &str) -> Rule {
        Rule {
            field: field.into(),
            op: op.into(),
            value: value.into(),
        }
    }

    #[test]
    fn builds_safe_queries() {
        let r = Rules {
            mode: "all".into(),
            rules: vec![
                rule("genre", "contains", "50%_off"),
                rule("year", "gt", "1999"),
                rule("date_added", "within_days", "30"),
                rule("favorite", "is_true", ""),
            ],
            sort: "play_count".into(),
            limit: 25,
        };
        let (sql, p) = to_sql(&r, 1_000_000).unwrap();
        assert!(sql.contains("COALESCE(genre, '') LIKE ? ESCAPE"));
        assert!(sql.contains(" AND (COALESCE(year, 0) > ?)"));
        assert!(sql.ends_with("ORDER BY play_count DESC LIMIT 25"));
        assert_eq!(p[0], Value::Text("%50\\%\\_off%".into()));
        assert_eq!(p[2], Value::Integer(1_000_000 - 30 * 86400));

        let bad = Rules {
            rules: vec![rule("title; DROP TABLE tracks", "is", "x")],
            ..r.clone()
        };
        assert!(to_sql(&bad, 0).is_err());
        assert!(to_sql(
            &Rules {
                rules: vec![rule("year", "gt", "soon")],
                ..r
            },
            0
        )
        .is_err());
    }
}
