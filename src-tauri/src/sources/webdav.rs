//! Music folders on WebDAV shares: Nextcloud, ownCloud, a NAS (Synology, QNAP, TrueNAS),
//! Apache/nginx WebDAV or rclone serve webdav.
//!
//! Folders are browsed with PROPFIND. Songs get a `webdav://<server>/<path>` URI, and the
//! media server adds the login only when it fetches the file. Unlike the other servers,
//! WebDAV has no token exchange, so the password is kept in Melody's database on this
//! computer; the connect form recommends an app password for that reason.

use super::{new_track, Item, Page, Server};
use crate::db::Track;

const PROPFIND_BODY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getcontenttype/><d:getcontentlength/><d:displayname/></d:prop></d:propfind>"#;

/// One entry of a folder listing.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Absolute path on the server, still percent-encoded, as the server sent it.
    pub href: String,
    pub name: String,
    pub is_dir: bool,
}

fn decode(s: &str) -> String {
    percent_encoding::percent_decode_str(s)
        .decode_utf8_lossy()
        .into_owned()
}

fn root_path(s: &Server) -> String {
    url::Url::parse(&s.url)
        .map(|u| u.path().to_string())
        .unwrap_or_else(|_| "/".into())
}

/// The real URL for a path on the server, with the login added for the media server.
pub fn file_url(s: &Server, path: &str) -> anyhow::Result<String> {
    let mut u = url::Url::parse(&s.url)?;
    u.set_path(&format!("/{}", path.trim_start_matches('/')));
    if !s.username.is_empty() {
        let _ = u.set_username(&s.username);
        let _ = u.set_password(Some(&s.token));
    }
    Ok(u.to_string())
}

/// Parses a PROPFIND multistatus answer, skipping the folder itself.
pub fn parse_listing(xml: &str, folder_href: &str) -> anyhow::Result<Vec<Entry>> {
    let doc = roxmltree::Document::parse(xml)?;
    let self_path = decode(folder_href.trim_end_matches('/'));
    let mut out = Vec::new();
    for resp in doc
        .descendants()
        .filter(|n| n.tag_name().name() == "response")
    {
        let Some(href) = resp
            .descendants()
            .find(|n| n.tag_name().name() == "href")
            .and_then(|n| n.text())
        else {
            continue;
        };
        // Some servers send full URLs in href.
        let href = match url::Url::parse(href) {
            Ok(u) => u.path().to_string(),
            Err(_) => href.trim().to_string(),
        };
        if decode(href.trim_end_matches('/')) == self_path {
            continue;
        }
        let is_dir = resp
            .descendants()
            .any(|n| n.tag_name().name() == "collection");
        let display = resp
            .descendants()
            .find(|n| n.tag_name().name() == "displayname")
            .and_then(|n| n.text())
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(String::from);
        let name = display
            .unwrap_or_else(|| decode(href.trim_end_matches('/').rsplit('/').next().unwrap_or("")));
        if name.starts_with('.') {
            continue;
        }
        out.push(Entry { href, name, is_dir });
    }
    out.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(out)
}

async fn list(http: &reqwest::Client, s: &Server, path: &str) -> anyhow::Result<Vec<Entry>> {
    let url = file_url(s, path)?;
    let r = http
        .request(reqwest::Method::from_bytes(b"PROPFIND")?, &url)
        .header("Depth", "1")
        .header("Content-Type", "application/xml")
        .body(PROPFIND_BODY)
        .send()
        .await?;
    let status = r.status();
    if status.as_u16() == 401 {
        anyhow::bail!("The share refused the login. Check the username and password.");
    }
    if !status.is_success() {
        anyhow::bail!("The share answered {status}. Check the folder address.");
    }
    parse_listing(&r.text().await?, path)
}

pub async fn connect(
    http: &reqwest::Client,
    name: &str,
    url: &str,
    username: &str,
    password: &str,
) -> anyhow::Result<Server> {
    let mut s = Server {
        id: format!("dav-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]),
        kind: "webdav".into(),
        name: String::new(),
        url: format!("{}/", url.trim_end_matches('/')),
        username: username.into(),
        token: password.into(),
        extra: String::new(),
    };
    let root = root_path(&s);
    list(http, &s, &root).await?;
    s.name = if name.is_empty() {
        let folder = decode(root.trim_end_matches('/').rsplit('/').next().unwrap_or(""));
        let host = super::subsonic::host_name(url);
        if folder.is_empty() {
            host
        } else {
            format!("{folder} on {host}")
        }
    } else {
        name.into()
    };
    Ok(s)
}

fn is_audio(name: &str) -> bool {
    crate::scanner::is_audio(std::path::Path::new(name))
}

fn is_cover(name: &str) -> bool {
    let n = name.to_lowercase();
    let stem = n.rsplit_once('.').map(|(s, _)| s).unwrap_or(&n);
    let ext = n.rsplit('.').next().unwrap_or("");
    matches!(stem, "cover" | "folder" | "front" | "album" | "artwork")
        && matches!(ext, "jpg" | "jpeg" | "png" | "webp")
}

/// Turns a folder listing into a page: subfolders as items, songs as tracks.
pub fn page_from(s: &Server, path: &str, entries: &[Entry]) -> Page {
    let folder = decode(path.trim_end_matches('/').rsplit('/').next().unwrap_or(""));
    let cover = entries
        .iter()
        .find(|e| !e.is_dir && is_cover(&e.name))
        .map(|e| format!("webdav://{}/art{}", s.id, e.href));
    let items = entries
        .iter()
        .filter(|e| e.is_dir)
        .map(|e| Item {
            id: e.href.clone(),
            kind: "folder".into(),
            title: e.name.clone(),
            subtitle: "Folder".into(),
            art: None,
            source: s.id.clone(),
        })
        .collect();
    let tracks = entries
        .iter()
        .filter(|e| !e.is_dir && is_audio(&e.name))
        .map(|e| {
            let (n, artist, title) = super::guess_from_filename(&e.name);
            let mut t: Track = new_track(
                &s.id,
                format!("webdav://{}{}", s.id, e.href),
                title,
                artist.unwrap_or_default(),
            );
            t.album = folder.clone();
            t.track_number = n;
            t.art = cover.clone();
            t
        })
        .collect();
    Page {
        item: Item {
            id: path.into(),
            kind: "folder".into(),
            title: if folder.is_empty() {
                s.name.clone()
            } else {
                folder
            },
            subtitle: s.name.clone(),
            art: cover,
            source: s.id.clone(),
        },
        tracks,
        items,
        description: None,
    }
}

/// Opens a folder; an empty id opens the share's top folder.
pub async fn open(http: &reqwest::Client, s: &Server, id: &str) -> anyhow::Result<Page> {
    let path = if id.is_empty() {
        root_path(s)
    } else {
        id.to_string()
    };
    let entries = list(http, s, &path).await?;
    Ok(page_from(s, &path, &entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0"?>
<d:multistatus xmlns:d="DAV:">
 <d:response><d:href>/dav/Music/Some%20Album/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response>
 <d:response><d:href>/dav/Music/Some%20Album/01%20-%20Band%20-%20Song.flac</d:href><d:propstat><d:prop><d:resourcetype/><d:getcontenttype>audio/flac</d:getcontenttype></d:prop></d:propstat></d:response>
 <d:response><d:href>https://cloud.example/dav/Music/Some%20Album/cover.jpg</d:href><d:propstat><d:prop><d:resourcetype/></d:prop></d:propstat></d:response>
 <d:response><d:href>/dav/Music/Some%20Album/Disc%202/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response>
 <d:response><d:href>/dav/Music/Some%20Album/.DS_Store</d:href><d:propstat><d:prop><d:resourcetype/></d:prop></d:propstat></d:response>
 <d:response><d:href>/dav/Music/Some%20Album/notes.txt</d:href><d:propstat><d:prop><d:resourcetype/></d:prop></d:propstat></d:response>
</d:multistatus>"#;

    #[test]
    fn lists_a_folder() {
        let s = Server {
            id: "dav-1".into(),
            kind: "webdav".into(),
            name: "Cloud".into(),
            url: "https://cloud.example/dav/Music/".into(),
            username: "me".into(),
            token: "app pass".into(),
            extra: String::new(),
        };
        let entries = parse_listing(XML, "/dav/Music/Some Album/").unwrap();
        assert_eq!(entries.len(), 4);
        assert!(entries[0].is_dir && entries[0].name == "Disc 2");
        let p = page_from(&s, "/dav/Music/Some%20Album/", &entries);
        assert_eq!(p.item.title, "Some Album");
        assert_eq!(p.items.len(), 1);
        assert_eq!(p.tracks.len(), 1);
        let t = &p.tracks[0];
        assert_eq!(
            (t.title.as_str(), t.artist.as_str(), t.track_number),
            ("Song", "Band", Some(1))
        );
        assert_eq!(
            t.uri,
            "webdav://dav-1/dav/Music/Some%20Album/01%20-%20Band%20-%20Song.flac"
        );
        assert_eq!(
            t.art.as_deref(),
            Some("webdav://dav-1/art/dav/Music/Some%20Album/cover.jpg")
        );
        assert_eq!(
            file_url(&s, "dav/Music/Some%20Album/x.mp3").unwrap(),
            "https://me:app%20pass@cloud.example/dav/Music/Some%20Album/x.mp3"
        );
    }

    #[tokio::test]
    async fn browses_and_streams_with_login() {
        use axum::{http::HeaderMap, response::IntoResponse, Router};

        async fn dav(
            method: axum::http::Method,
            uri: axum::http::Uri,
            h: HeaderMap,
        ) -> axum::response::Response {
            // "me:pw" in base64
            if h.get("authorization").and_then(|v| v.to_str().ok()) != Some("Basic bWU6cHc=") {
                return axum::http::StatusCode::UNAUTHORIZED.into_response();
            }
            match (method.as_str(), uri.path()) {
                ("PROPFIND", "/music/") => {
                    assert_eq!(h.get("depth").unwrap(), "1");
                    (
                        axum::http::StatusCode::MULTI_STATUS,
                        r#"<d:multistatus xmlns:d="DAV:">
                          <d:response><d:href>/music/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response>
                          <d:response><d:href>/music/A%20Song.mp3</d:href><d:propstat><d:prop><d:resourcetype/></d:prop></d:propstat></d:response>
                        </d:multistatus>"#,
                    )
                        .into_response()
                }
                ("GET", "/music/A%20Song.mp3") => "mp3-bytes".into_response(),
                _ => axum::http::StatusCode::NOT_FOUND.into_response(),
            }
        }

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            axum::serve(listener, Router::new().fallback(dav))
                .await
                .unwrap();
        });
        let http = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{port}/music");
        assert!(connect(&http, "", &url, "me", "nope").await.is_err());
        let s = connect(&http, "", &url, "me", "pw").await.unwrap();
        assert_eq!(s.name, "music on 127.0.0.1");
        let page = open(&http, &s, "").await.unwrap();
        assert_eq!(page.tracks.len(), 1);
        assert_eq!(page.tracks[0].title, "A Song");

        let db = std::sync::Arc::new(std::sync::Mutex::new(crate::db::Db::memory().unwrap()));
        db.lock().unwrap().save_server(&s).unwrap();
        let mport = crate::server::start("tok".into(), std::env::temp_dir(), http.clone(), db)
            .await
            .unwrap();
        let body = http
            .get(format!("http://127.0.0.1:{mport}/stream"))
            .query(&[("uri", page.tracks[0].uri.as_str()), ("t", "tok")])
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert_eq!(body, "mp3-bytes");
    }
}
