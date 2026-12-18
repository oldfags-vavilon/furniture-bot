//! Профили Steam через Steam Web API (https://steamcommunity.com/dev).
//! Раньше бот читал XML-версию страницы профиля, теперь используется
//! официальный API: он стабильнее и отдаёт баны отдельным методом.

use anyhow::{Result, bail};
use serde::Deserialize;

use crate::links::SteamRef;

const API: &str = "https://api.steampowered.com";

#[derive(Debug, Deserialize)]
pub struct Summary {
    pub steamid: String,
    pub personaname: String,
    pub profileurl: String,
    #[serde(default)]
    pub avatarfull: Option<String>,
    #[serde(default)]
    pub personastate: u8,
    /// Видно только у открытых профилей.
    #[serde(default)]
    pub timecreated: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Bans {
    #[serde(rename = "VACBanned")]
    pub vac_banned: bool,
    #[serde(rename = "NumberOfVACBans")]
    pub number_of_vac_bans: u32,
    pub number_of_game_bans: u32,
    pub community_banned: bool,
    /// "none", "probation" или "banned".
    pub economy_ban: String,
}

pub struct Steam {
    http: reqwest::Client,
    key: String,
}

impl Steam {
    pub fn new(http: reqwest::Client, key: String) -> Self {
        Self { http, key }
    }

    pub async fn resolve(&self, r: &SteamRef) -> Result<u64> {
        match r {
            SteamRef::Id64(id) => Ok(*id),
            SteamRef::Vanity(name) => {
                #[derive(Deserialize)]
                struct Outer {
                    response: Inner,
                }
                #[derive(Deserialize)]
                struct Inner {
                    success: u8,
                    steamid: Option<String>,
                }
                let out: Outer = self
                    .http
                    .get(format!("{API}/ISteamUser/ResolveVanityURL/v1/"))
                    .query(&[("key", self.key.as_str()), ("vanityurl", name.as_str())])
                    .send()
                    .await?
                    .error_for_status()?
                    .json()
                    .await?;
                match (out.response.success, out.response.steamid) {
                    (1, Some(id)) => Ok(id.parse()?),
                    _ => bail!("профиль «{name}» не найден"),
                }
            }
        }
    }

    pub async fn summary(&self, steam64: u64) -> Result<Summary> {
        #[derive(Deserialize)]
        struct Outer {
            response: Inner,
        }
        #[derive(Deserialize)]
        struct Inner {
            players: Vec<Summary>,
        }
        let out: Outer = self
            .http
            .get(format!("{API}/ISteamUser/GetPlayerSummaries/v2/"))
            .query(&[
                ("key", self.key.as_str()),
                ("steamids", &steam64.to_string()),
            ])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        match out.response.players.into_iter().next() {
            Some(s) => Ok(s),
            None => bail!("профиль {steam64} не найден"),
        }
    }

    pub async fn bans(&self, steam64: u64) -> Result<Option<Bans>> {
        #[derive(Deserialize)]
        struct Outer {
            players: Vec<Bans>,
        }
        let out: Outer = self
            .http
            .get(format!("{API}/ISteamUser/GetPlayerBans/v1/"))
            .query(&[
                ("key", self.key.as_str()),
                ("steamids", &steam64.to_string()),
            ])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(out.players.into_iter().next())
    }
}

pub fn persona_state(state: u8) -> &'static str {
    match state {
        0 => "не в сети",
        1 => "в сети",
        2 => "занят",
        3 => "отошёл",
        4 => "спит",
        5 => "хочет обменяться",
        6 => "хочет поиграть",
        _ => "неизвестно",
    }
}

pub fn format_bans(bans: &Bans) -> String {
    let mut lines = Vec::new();
    lines.push(if bans.vac_banned {
        format!("‼️ **VAC-бан** ({})", bans.number_of_vac_bans)
    } else {
        "VAC-бан: нет".to_owned()
    });
    if bans.number_of_game_bans > 0 {
        lines.push(format!(
            "‼️ **Игровых банов:** {}",
            bans.number_of_game_bans
        ));
    }
    lines.push(match bans.economy_ban.as_str() {
        "none" | "" => "Трейд-бан: нет".to_owned(),
        "probation" => "⚠️ Трейд: испытательный срок".to_owned(),
        _ => "‼️ **Трейд-бан**".to_owned(),
    });
    if bans.community_banned {
        lines.push("‼️ **Бан в сообществе**".to_owned());
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_bans() {
        let json = r#"{"SteamId":"1","CommunityBanned":false,"VACBanned":true,
            "NumberOfVACBans":2,"DaysSinceLastBan":10,"NumberOfGameBans":0,"EconomyBan":"none"}"#;
        let b: Bans = serde_json::from_str(json).unwrap();
        assert_eq!(format_bans(&b), "‼️ **VAC-бан** (2)\nТрейд-бан: нет");
    }

    #[test]
    fn persona_states() {
        assert_eq!(persona_state(1), "в сети");
        assert_eq!(persona_state(42), "неизвестно");
    }
}
