//! Поиск ссылок на матчи Dota 2 и профили Steam в тексте сообщений.

use std::sync::LazyLock;

use regex::Regex;

static MATCH_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:dotabuff\.com|opendota\.com|stratz\.com)/matches/(\d{1,20})").unwrap()
});

static STEAM_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)steamcommunity\.com/(profiles|id)/([A-Za-z0-9_-]{2,64})").unwrap()
});

/// Сколько ссылок одного вида разбирать из одного сообщения, чтобы не спамить.
pub const MAX_LINKS_PER_MESSAGE: usize = 2;

/// Ссылка на профиль Steam: числовой SteamID64 или «красивое» имя (vanity URL).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SteamRef {
    Id64(u64),
    Vanity(String),
}

/// Номера матчей из ссылок dotabuff / opendota / stratz, без повторов.
pub fn match_ids(text: &str) -> Vec<u64> {
    let mut ids = Vec::new();
    for caps in MATCH_RE.captures_iter(text) {
        if let Ok(id) = caps[1].parse::<u64>()
            && !ids.contains(&id)
        {
            ids.push(id);
        }
        if ids.len() == MAX_LINKS_PER_MESSAGE {
            break;
        }
    }
    ids
}

/// Ссылки на профили Steam, без повторов.
pub fn steam_refs(text: &str) -> Vec<SteamRef> {
    let mut refs = Vec::new();
    for caps in STEAM_RE.captures_iter(text) {
        let value = &caps[2];
        let r = if caps[1].eq_ignore_ascii_case("profiles") {
            match value.parse::<u64>() {
                Ok(id) => SteamRef::Id64(id),
                Err(_) => continue,
            }
        } else {
            SteamRef::Vanity(value.to_owned())
        };
        if !refs.contains(&r) {
            refs.push(r);
        }
        if refs.len() == MAX_LINKS_PER_MESSAGE {
            break;
        }
    }
    refs
}

/// Номер матча из того, что пользователь передал в `/матч`: сам номер или ссылка.
pub fn match_id_from_input(input: &str) -> Option<u64> {
    let trimmed = input.trim();
    trimmed
        .parse()
        .ok()
        .or_else(|| match_ids(trimmed).into_iter().next())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_match_links() {
        let text = "гляньте https://www.dotabuff.com/matches/7412345678 и \
                    ru.dotabuff.com/matches/7412345678 и https://www.opendota.com/matches/42";
        assert_eq!(match_ids(text), vec![7412345678, 42]);
        assert_eq!(match_ids("https://stratz.com/matches/1/overview"), vec![1]);
        assert!(match_ids("https://dotabuff.com/players/123").is_empty());
    }

    #[test]
    fn caps_number_of_links() {
        let text = "dotabuff.com/matches/1 dotabuff.com/matches/2 dotabuff.com/matches/3";
        assert_eq!(match_ids(text).len(), MAX_LINKS_PER_MESSAGE);
    }

    #[test]
    fn finds_steam_profiles() {
        let text = "http://steamcommunity.com/profiles/76561197960287930 \
                    https://steamcommunity.com/id/gabelogannewell/";
        assert_eq!(
            steam_refs(text),
            vec![
                SteamRef::Id64(76561197960287930),
                SteamRef::Vanity("gabelogannewell".into())
            ]
        );
        assert!(steam_refs("https://steamcommunity.com/profiles/notanumber").is_empty());
    }

    #[test]
    fn match_id_input() {
        assert_eq!(match_id_from_input(" 123 "), Some(123));
        assert_eq!(
            match_id_from_input("https://dotabuff.com/matches/55"),
            Some(55)
        );
        assert_eq!(match_id_from_input("что-то"), None);
    }
}
