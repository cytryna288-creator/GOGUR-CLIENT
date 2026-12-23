//! Only real Discord invite links are accepted and opened.
use crate::error::{Error, Result};

pub fn validate(link: &str) -> Result<String> {
    let bad = || Error::msg("Podaj link zaproszenia, np. https://discord.gg/twoj-kod");
    let url = url::Url::parse(link.trim()).map_err(|_| bad())?;
    let path = url.path().trim_matches('/');
    let ok = url.scheme() == "https"
        && url.username().is_empty()
        && match url.host_str() {
            Some("discord.gg") => !path.is_empty() && !path.contains('/'),
            Some("discord.com") => path
                .strip_prefix("invite/")
                .is_some_and(|c| !c.is_empty() && !c.contains('/')),
            _ => false,
        };
    if ok {
        Ok(url.to_string())
    } else {
        Err(bad())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn invites() {
        assert!(super::validate("https://discord.gg/abc").is_ok());
        assert!(super::validate("https://discord.com/invite/abc").is_ok());
        for bad in [
            "http://discord.gg/a",
            "https://discord.gg.evil.com/a",
            "https://evil.com/discord.gg",
            "https://x@discord.gg/a",
            "javascript:alert(1)",
            "https://discord.gg/",
        ] {
            assert!(super::validate(bad).is_err(), "{bad}");
        }
    }
}
