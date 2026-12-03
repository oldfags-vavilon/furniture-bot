//! Общие типы бота и сборка эмбедов для матчей и профилей.

use anyhow::Result;
use poise::serenity_prelude::{self as serenity, CreateEmbed, CreateEmbedFooter, Timestamp};

use crate::config::Config;
use crate::dota::{self, OpenDota};
use crate::links::SteamRef;
use crate::stats::Stats;
use crate::steam::{self, Steam};

pub type Error = anyhow::Error;
pub type Context<'a> = poise::Context<'a, Data, Error>;

pub struct Data {
    pub config: Config,
    pub http: reqwest::Client,
    pub dota: OpenDota,
    pub steam: Option<Steam>,
    pub stats: Stats,
}

const RADIANT_COLOUR: u32 = 0x92A525;
const DIRE_COLOUR: u32 = 0xC23C2A;
const STEAM_COLOUR: u32 = 0x1B2838;
/// Ограничение Discord на длину значения поля эмбеда.
const FIELD_LIMIT: usize = 1024;

fn clip(mut s: String, limit: usize) -> String {
    if s.chars().count() > limit {
        s = s.chars().take(limit - 1).collect();
        s.push('…');
    }
    s
}

pub async fn match_embed(data: &Data, match_id: u64) -> Result<CreateEmbed> {
    let m = data.dota.get_match(match_id).await?;
    let names = data.dota.names().await?;
    let (radiant, dire): (Vec<_>, Vec<_>) = m.players.iter().partition(|p| p.is_radiant());
    let winner = if m.radiant_win { "Radiant" } else { "Dire" };
    Ok(CreateEmbed::new()
        .title(format!("Матч {}", m.match_id))
        .url(format!("https://www.dotabuff.com/matches/{}", m.match_id))
        .description(format!(
            "🏆 Победа **{winner}** · счёт {}:{} · длительность {}",
            m.radiant_score,
            m.dire_score,
            dota::format_duration(m.duration)
        ))
        .colour(if m.radiant_win {
            RADIANT_COLOUR
        } else {
            DIRE_COLOUR
        })
        .field(
            "Radiant",
            clip(dota::format_team(&radiant, names), FIELD_LIMIT),
            false,
        )
        .field(
            "Dire",
            clip(dota::format_team(&dire, names), FIELD_LIMIT),
            false,
        )
        .footer(CreateEmbedFooter::new("Данные: OpenDota")))
}

pub async fn profile_embed(data: &Data, r: &SteamRef) -> Result<CreateEmbed> {
    let Some(steam) = &data.steam else {
        anyhow::bail!("разбор профилей Steam выключен: не задан STEAM_API_KEY");
    };
    let id = steam.resolve(r).await?;
    let summary = steam.summary(id).await?;
    let bans = steam.bans(id).await?;

    let mut info = format!(
        "SteamID64: `{}`\nСейчас: {}",
        summary.steamid,
        steam::persona_state(summary.personastate)
    );
    if let Some(created) = summary.timecreated {
        info.push_str(&format!("\nВ Steam с <t:{created}:D>"));
    }
    if let Some(b) = &bans {
        info.push('\n');
        info.push_str(&steam::format_bans(b));
    }

    let recent = match data.dota.recent_matches(id).await {
        Ok(matches) if !matches.is_empty() => {
            let names = data.dota.names().await.ok();
            matches
                .iter()
                .take(5)
                .map(|m| {
                    let hero = names
                        .map(|n| n.hero(m.hero_id))
                        .unwrap_or_else(|| format!("Герой #{}", m.hero_id));
                    format!(
                        "{} [{hero}](https://www.dotabuff.com/matches/{}) {}/{}/{}",
                        if m.won() { "✅" } else { "❌" },
                        m.match_id,
                        m.kills,
                        m.deaths,
                        m.assists
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        Ok(_) => "Матчей не видно (профиль Dota скрыт или пуст)".to_owned(),
        Err(e) => {
            tracing::warn!("OpenDota recentMatches для {id}: {e:#}");
            "Статистика сейчас недоступна".to_owned()
        }
    };

    let mut embed = CreateEmbed::new()
        .title(summary.personaname.clone())
        .url(summary.profileurl.clone())
        .description(info)
        .colour(STEAM_COLOUR)
        .field("Последние матчи в Dota 2", clip(recent, FIELD_LIMIT), false)
        .timestamp(Timestamp::now());
    if let Some(avatar) = summary.avatarfull {
        embed = embed.thumbnail(avatar);
    }
    Ok(embed)
}

/// Короткое человеческое описание ошибки для ответа в чат.
pub fn user_error(e: &Error) -> String {
    let text = format!("{e}");
    if e.downcast_ref::<reqwest::Error>().is_some() {
        "внешний сервис не ответил, попробуйте позже".to_owned()
    } else {
        text
    }
}

pub fn is_from_bot(msg: &serenity::Message) -> bool {
    msg.author.bot
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clips_long_text() {
        assert_eq!(clip("абвгд".into(), 10), "абвгд");
        assert_eq!(clip("абвгд".into(), 3), "аб…");
    }
}
