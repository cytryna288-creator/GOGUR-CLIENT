//! Latest uploads of the configured channel.
//! Order: your proxy (keeps the key server side) -> Data API with a locally stored key -> public RSS feed.
use crate::{
    accounts::store,
    error::{Error, Result},
    AppState,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

pub const KEY_NAME: &str = "youtube-api-key";
const CACHE: &str = "youtube_cache";
const TTL: u64 = 15 * 60;

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Video {
    pub id: String,
    pub title: String,
    pub published: String,
    pub thumbnail: String,
}

#[derive(Serialize, Deserialize)]
struct Cache {
    channel: String,
    at: u64,
    source: String,
    videos: Vec<Video>,
}

#[derive(Serialize)]
pub struct Feed {
    pub videos: Vec<Video>,
    /// "api" | "proxy" | "rss" | "none"
    pub source: String,
    pub stale: bool,
    pub error: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum Channel {
    Id(String),
    Handle(String),
}

fn valid_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn watch_url(id: &str) -> Result<String> {
    if valid_video_id(id) {
        Ok(format!("https://www.youtube.com/watch?v={id}"))
    } else {
        Err(Error::msg("Nieprawidłowy identyfikator filmu"))
    }
}

/// Accepts `https://youtube.com/@name` and `https://youtube.com/channel/UC…`.
pub fn parse_channel(link: &str) -> Result<Channel> {
    let bad = || Error::msg("Podaj link kanału: https://youtube.com/@nazwa lub /channel/UC…");
    let url = url::Url::parse(link.trim()).map_err(|_| bad())?;
    if url.scheme() != "https"
        || !matches!(
            url.host_str(),
            Some("youtube.com" | "www.youtube.com" | "m.youtube.com")
        )
    {
        return Err(bad());
    }
    let parts: Vec<&str> = url
        .path_segments()
        .ok_or_else(bad)?
        .filter(|s| !s.is_empty())
        .collect();
    let token = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.%".contains(&b))
    };
    match parts.as_slice() {
        ["channel", id, ..] if id.starts_with("UC") && id.len() == 24 && token(id) => {
            Ok(Channel::Id(id.to_string()))
        }
        [h, ..] if h.starts_with('@') && token(&h[1..]) => Ok(Channel::Handle(h[1..].to_string())),
        _ => Err(bad()),
    }
}

pub fn parse_api(v: &Value) -> Vec<Video> {
    v["items"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|i| {
                    let s = &i["snippet"];
                    let id = s["resourceId"]["videoId"].as_str()?.to_string();
                    valid_video_id(&id).then(|| Video {
                        title: s["title"].as_str().unwrap_or_default().into(),
                        published: i["contentDetails"]["videoPublishedAt"]
                            .as_str()
                            .or(s["publishedAt"].as_str())
                            .unwrap_or_default()
                            .into(),
                        thumbnail: thumbnail(&id),
                        id,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn thumbnail(id: &str) -> String {
    format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")
}

pub fn parse_rss(xml: &str) -> Result<Vec<Video>> {
    let doc =
        roxmltree::Document::parse(xml).map_err(|_| Error::msg("Błędna odpowiedź kanału RSS"))?;
    let child = |n: roxmltree::Node, name: &str| {
        n.children()
            .find(|c| c.tag_name().name() == name)
            .and_then(|c| c.text())
            .unwrap_or_default()
            .to_string()
    };
    Ok(doc
        .descendants()
        .filter(|n| n.tag_name().name() == "entry")
        .filter_map(|e| {
            let id = child(e, "videoId");
            valid_video_id(&id).then(|| Video {
                title: child(e, "title"),
                published: child(e, "published"),
                thumbnail: thumbnail(&id),
                id,
            })
        })
        .collect())
}

async fn api(state: &AppState, path: &str, params: &[(&str, &str)], key: &str) -> Result<Value> {
    let url = url::Url::parse_with_params(
        &format!("https://www.googleapis.com/youtube/v3/{path}"),
        params,
    )
    .map_err(|_| Error::msg("Błędny adres"))?;
    // The key travels in a header so it never shows up in URLs or error messages.
    let resp = state
        .http
        .get(url)
        .header("X-goog-api-key", key)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(Error::msg(format!(
            "YouTube API odrzuciło zapytanie ({}). Sprawdź klucz i limit.",
            resp.status()
        )));
    }
    Ok(resp.json().await?)
}

async fn via_api(state: &AppState, channel: &Channel, key: &str) -> Result<Vec<Video>> {
    let filter = match channel {
        Channel::Id(id) => ("id", id.as_str()),
        Channel::Handle(h) => ("forHandle", h.as_str()),
    };
    let info = api(
        state,
        "channels",
        &[("part", "contentDetails"), filter],
        key,
    )
    .await?;
    let uploads = info["items"][0]["contentDetails"]["relatedPlaylists"]["uploads"]
        .as_str()
        .ok_or_else(|| Error::msg("Nie znaleziono kanału"))?;
    let list = api(
        state,
        "playlistItems",
        &[
            ("part", "snippet,contentDetails"),
            ("maxResults", "12"),
            ("playlistId", uploads),
        ],
        key,
    )
    .await?;
    Ok(parse_api(&list))
}

async fn via_rss(state: &AppState, channel: &Channel) -> Result<Vec<Video>> {
    let id = match channel {
        Channel::Id(id) => id.clone(),
        Channel::Handle(h) => {
            // The feed needs the channel id; the channel page advertises it.
            let page = state
                .http
                .get(format!("https://www.youtube.com/@{h}"))
                .header("Cookie", "SOCS=CAI")
                .send()
                .await?
                .error_for_status()?
                .text()
                .await?;
            channel_id_from_page(&page).ok_or_else(|| {
                Error::msg("Nie udało się rozpoznać kanału. Podaj link /channel/UC…")
            })?
        }
    };
    let xml = state
        .http
        .get(format!(
            "https://www.youtube.com/feeds/videos.xml?channel_id={id}"
        ))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    parse_rss(&xml)
}

pub fn channel_id_from_page(page: &str) -> Option<String> {
    let marker = "channel_id=";
    let start = page.find(marker)? + marker.len();
    let id: String = page[start..].chars().take(24).collect();
    (id.len() == 24
        && id.starts_with("UC")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then_some(id)
}

async fn fetch(
    state: &AppState,
    channel: &Channel,
    link: &str,
    proxy: &str,
) -> Result<(Vec<Video>, &'static str)> {
    if !proxy.is_empty() {
        let v: Value = state
            .http
            .get(proxy)
            .query(&[("channel", link)])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        return Ok((parse_api(&v), "proxy"));
    }
    if let Ok(Some(key)) = store::get_secret(KEY_NAME) {
        return Ok((via_api(state, channel, &key).await?, "api"));
    }
    Ok((via_rss(state, channel).await?, "rss"))
}

pub async fn feed(state: &AppState, force: bool) -> Result<Feed> {
    let config = crate::admin::current(state)?;
    if config.youtube_url.is_empty() {
        return Ok(Feed {
            videos: vec![],
            source: "none".into(),
            stale: false,
            error: None,
        });
    }
    let channel = parse_channel(&config.youtube_url)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cached = state
        .db
        .get::<Cache>(CACHE)?
        .filter(|c| c.channel == config.youtube_url);
    if let Some(c) = &cached {
        if !force && now.saturating_sub(c.at) < TTL {
            return Ok(Feed {
                videos: c.videos.clone(),
                source: c.source.clone(),
                stale: false,
                error: None,
            });
        }
    }
    match fetch(
        state,
        &channel,
        &config.youtube_url,
        &config.youtube_proxy_url,
    )
    .await
    {
        Ok((videos, source)) => {
            let cache = Cache {
                channel: config.youtube_url,
                at: now,
                source: source.into(),
                videos,
            };
            state.db.set(CACHE, &cache)?;
            Ok(Feed {
                videos: cache.videos,
                source: cache.source,
                stale: false,
                error: None,
            })
        }
        // Offline or over quota: show what we had.
        Err(e) => match cached {
            Some(c) => Ok(Feed {
                videos: c.videos,
                source: c.source,
                stale: true,
                error: Some(e.to_string()),
            }),
            None => Err(e),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_links() {
        assert_eq!(
            parse_channel("https://www.youtube.com/@Foo").unwrap(),
            Channel::Handle("Foo".into())
        );
        assert_eq!(
            parse_channel("https://youtube.com/channel/UC1234567890123456789012/videos").unwrap(),
            Channel::Id("UC1234567890123456789012".into())
        );
        for bad in [
            "https://evil.com/@a",
            "http://youtube.com/@a",
            "https://youtube.com/watch?v=x",
            "@a",
        ] {
            assert!(parse_channel(bad).is_err(), "{bad}");
        }
        assert!(watch_url("dQw4w9WgXcQ").is_ok());
        assert!(watch_url("x&calc").is_err());
    }

    #[test]
    fn parsing() {
        let rss = r#"<feed xmlns="http://www.w3.org/2005/Atom" xmlns:yt="http://www.youtube.com/xml/schemas/2015">
          <entry><yt:videoId>abcdefghijk</yt:videoId><title>A &amp; B</title><published>2026-01-02T00:00:00Z</published></entry></feed>"#;
        let v = parse_rss(rss).unwrap();
        assert_eq!(
            (v[0].title.as_str(), v[0].id.as_str()),
            ("A & B", "abcdefghijk")
        );
        let api = serde_json::json!({"items":[{"snippet":{"title":"T","publishedAt":"2026","resourceId":{"videoId":"abcdefghijk"}}}]});
        assert_eq!(parse_api(&api)[0].title, "T");
        let page = r#"<link href="https://www.youtube.com/feeds/videos.xml?channel_id=UC1234567890123456789012">"#;
        assert_eq!(
            channel_id_from_page(page).unwrap(),
            "UC1234567890123456789012"
        );
    }
}
