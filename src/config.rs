//! Настройки бота. Всё берётся из переменных окружения (или файла `.env`),
//! чтобы ни один токен не попадал в репозиторий.

use std::collections::HashSet;
use std::env;

use anyhow::{Context as _, Result};
use poise::serenity_prelude::{ChannelId, GuildId, UserId};

#[derive(Debug, Clone)]
pub struct Config {
    /// Токен бота из Discord Developer Portal.
    pub discord_token: String,
    /// Ключ Giphy API. Без него команда `/гиф` отвечает, что выключена.
    pub giphy_api_key: Option<String>,
    /// Ключ Steam Web API. Без него разбор ссылок на профили Steam выключен.
    pub steam_api_key: Option<String>,
    /// Роль, которую получают новые участники сервера.
    pub newbie_role: String,
    /// Канал для приветствий. Если не задан, берётся системный канал сервера.
    pub welcome_channel: Option<ChannelId>,
    /// Если задан, слэш-команды регистрируются только на этом сервере (сразу, без задержки).
    pub dev_guild: Option<GuildId>,
    /// Путь к файлу SQLite со статистикой команд.
    pub database_path: String,
    /// Дополнительные владельцы бота (кроме владельца приложения в Discord).
    pub owners: HashSet<UserId>,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            discord_token: non_empty("DISCORD_TOKEN")
                .context("не задана переменная DISCORD_TOKEN (см. .env.example)")?,
            giphy_api_key: non_empty("GIPHY_API_KEY"),
            steam_api_key: non_empty("STEAM_API_KEY"),
            newbie_role: non_empty("NEWBIE_ROLE").unwrap_or_else(|| "Ньюфани".to_owned()),
            welcome_channel: parse_id("WELCOME_CHANNEL_ID")?.map(ChannelId::new),
            dev_guild: parse_id("DEV_GUILD_ID")?.map(GuildId::new),
            database_path: non_empty("DATABASE_PATH").unwrap_or_else(|| "furniture.db".to_owned()),
            owners: parse_id_list(&non_empty("OWNER_IDS").unwrap_or_default())?
                .into_iter()
                .map(UserId::new)
                .collect(),
        })
    }
}

fn non_empty(name: &str) -> Option<String> {
    env::var(name)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn parse_id(name: &str) -> Result<Option<u64>> {
    non_empty(name)
        .map(|v| {
            v.parse()
                .with_context(|| format!("{name}: «{v}» не похоже на ID"))
        })
        .transpose()
}

fn parse_id_list(raw: &str) -> Result<Vec<u64>> {
    raw.split([',', ' ', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse()
                .with_context(|| format!("OWNER_IDS: «{s}» не похоже на ID"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_owner_list() {
        assert_eq!(parse_id_list("1, 2;3  4").unwrap(), vec![1, 2, 3, 4]);
        assert!(parse_id_list("").unwrap().is_empty());
        assert!(parse_id_list("abc").is_err());
    }
}
