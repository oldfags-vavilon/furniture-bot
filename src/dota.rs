//! Матчи Dota 2 через OpenDota API (https://docs.opendota.com).
//! Старый `GetMatchDetails` из Steam Web API давно не отдаёт данные,
//! а локальные `heroes.json` / `items.json` устаревали с каждым патчем,
//! поэтому имена героев и предметов тоже берутся из OpenDota.

use std::collections::HashMap;

use anyhow::{Context as _, Result, bail};
use serde::Deserialize;
use tokio::sync::OnceCell;

const API: &str = "https://api.opendota.com/api";
/// Разница между SteamID64 и 32-битным account_id, который использует Dota.
pub const STEAM64_BASE: u64 = 76_561_197_960_265_728;

#[derive(Debug, Deserialize)]
pub struct Match {
    pub match_id: u64,
    pub radiant_win: bool,
    #[serde(default)]
    pub duration: u32,
    #[serde(default)]
    pub radiant_score: u32,
    #[serde(default)]
    pub dire_score: u32,
    pub players: Vec<Player>,
}

#[derive(Debug, Deserialize)]
pub struct Player {
    pub player_slot: u16,
    pub hero_id: u32,
    #[serde(default)]
    pub personaname: Option<String>,
    #[serde(default)]
    pub kills: u32,
    #[serde(default)]
    pub deaths: u32,
    #[serde(default)]
    pub assists: u32,
    #[serde(default)]
    pub last_hits: u32,
    #[serde(default)]
    pub denies: u32,
    #[serde(default)]
    pub gold_per_min: u32,
    #[serde(default)]
    pub xp_per_min: u32,
    #[serde(default)]
    pub item_0: u32,
    #[serde(default)]
    pub item_1: u32,
    #[serde(default)]
    pub item_2: u32,
    #[serde(default)]
    pub item_3: u32,
    #[serde(default)]
    pub item_4: u32,
    #[serde(default)]
    pub item_5: u32,
}

impl Player {
    pub fn is_radiant(&self) -> bool {
        self.player_slot < 128
    }

    fn items(&self) -> [u32; 6] {
        [
            self.item_0,
            self.item_1,
            self.item_2,
            self.item_3,
            self.item_4,
            self.item_5,
        ]
    }
}

#[derive(Debug, Deserialize)]
pub struct RecentMatch {
    pub match_id: u64,
    pub hero_id: u32,
    pub player_slot: u16,
    pub radiant_win: bool,
    #[serde(default)]
    pub kills: u32,
    #[serde(default)]
    pub deaths: u32,
    #[serde(default)]
    pub assists: u32,
}

impl RecentMatch {
    pub fn won(&self) -> bool {
        (self.player_slot < 128) == self.radiant_win
    }
}

/// Имена героев и предметов по их числовым ID.
#[derive(Debug, Default)]
pub struct Names {
    pub heroes: HashMap<u32, String>,
    pub items: HashMap<u32, String>,
}

impl Names {
    pub fn hero(&self, id: u32) -> String {
        self.heroes
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format!("Герой #{id}"))
    }

    pub fn item(&self, id: u32) -> String {
        self.items
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format!("Предмет #{id}"))
    }
}

pub struct OpenDota {
    http: reqwest::Client,
    names: OnceCell<Names>,
}

impl OpenDota {
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            http,
            names: OnceCell::new(),
        }
    }

    pub async fn get_match(&self, id: u64) -> Result<Match> {
        let resp = self.http.get(format!("{API}/matches/{id}")).send().await?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            bail!("матч {id} не найден");
        }
        Ok(resp.error_for_status()?.json().await?)
    }

    pub async fn recent_matches(&self, steam64: u64) -> Result<Vec<RecentMatch>> {
        let account = steam64
            .checked_sub(STEAM64_BASE)
            .context("это не SteamID64")?;
        Ok(self
            .http
            .get(format!("{API}/players/{account}/recentMatches"))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    /// Справочник героев и предметов. Загружается один раз за запуск.
    pub async fn names(&self) -> Result<&Names> {
        self.names
            .get_or_try_init(|| async {
                #[derive(Deserialize)]
                struct Hero {
                    id: u32,
                    localized_name: String,
                }
                #[derive(Deserialize)]
                struct Item {
                    id: Option<u32>,
                    dname: Option<String>,
                }
                let heroes: HashMap<String, Hero> = self
                    .http
                    .get(format!("{API}/constants/heroes"))
                    .send()
                    .await?
                    .error_for_status()?
                    .json()
                    .await?;
                let items: HashMap<String, Item> = self
                    .http
                    .get(format!("{API}/constants/items"))
                    .send()
                    .await?
                    .error_for_status()?
                    .json()
                    .await?;
                Ok::<_, anyhow::Error>(Names {
                    heroes: heroes
                        .into_values()
                        .map(|h| (h.id, h.localized_name))
                        .collect(),
                    items: items
                        .into_iter()
                        .filter_map(|(key, i)| Some((i.id?, i.dname.unwrap_or(key))))
                        .collect(),
                })
            })
            .await
    }
}

/// Таблица одной команды для эмбеда.
pub fn format_team(players: &[&Player], names: &Names) -> String {
    const SLOTS: [&str; 5] = ["1️⃣", "2️⃣", "3️⃣", "4️⃣", "5️⃣"];
    players
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let nick = p
                .personaname
                .as_deref()
                .map(|n| format!(" ({})", n.replace(['*', '_', '`', '~', '|'], "")))
                .unwrap_or_default();
            let items: Vec<String> = p
                .items()
                .into_iter()
                .filter(|&id| id != 0)
                .map(|id| names.item(id))
                .collect();
            let items = if items.is_empty() {
                "—".to_owned()
            } else {
                items.join(", ")
            };
            format!(
                "{} **{}**{nick}\nK/D/A {}/{}/{} · LH/DN {}/{} · GPM/XPM {}/{}\n🎒 {items}",
                SLOTS.get(i).copied().unwrap_or("▫️"),
                names.hero(p.hero_id),
                p.kills,
                p.deaths,
                p.assists,
                p.last_hits,
                p.denies,
                p.gold_per_min,
                p.xp_per_min,
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn format_duration(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(slot: u16, hero: u32, items: [u32; 6]) -> Player {
        Player {
            player_slot: slot,
            hero_id: hero,
            personaname: Some("Ри*ка".into()),
            kills: 10,
            deaths: 2,
            assists: 7,
            last_hits: 300,
            denies: 12,
            gold_per_min: 650,
            xp_per_min: 700,
            item_0: items[0],
            item_1: items[1],
            item_2: items[2],
            item_3: items[3],
            item_4: items[4],
            item_5: items[5],
        }
    }

    #[test]
    fn formats_team() {
        let names = Names {
            heroes: [(1, "Anti-Mage".to_owned())].into(),
            items: [(1, "Blink Dagger".to_owned())].into(),
        };
        let p = player(0, 1, [1, 0, 0, 0, 0, 999]);
        let text = format_team(&[&p], &names);
        assert_eq!(
            text,
            "1️⃣ **Anti-Mage** (Рика)\nK/D/A 10/2/7 · LH/DN 300/12 · GPM/XPM 650/700\n\
             🎒 Blink Dagger, Предмет #999"
        );
        assert!(p.is_radiant());
        assert!(!player(130, 1, [0; 6]).is_radiant());
    }

    #[test]
    fn parses_opendota_match() {
        let json = r#"{"match_id":1,"radiant_win":false,"duration":2461,
            "radiant_score":20,"dire_score":31,"extra":"ignored",
            "players":[{"player_slot":128,"hero_id":2,"personaname":null,"item_0":1}]}"#;
        let m: Match = serde_json::from_str(json).unwrap();
        assert!(!m.radiant_win);
        assert_eq!(m.players[0].item_0, 1);
        assert_eq!(format_duration(m.duration), "41:01");
    }

    #[test]
    fn recent_match_result() {
        let m = RecentMatch {
            match_id: 1,
            hero_id: 1,
            player_slot: 131,
            radiant_win: false,
            kills: 0,
            deaths: 0,
            assists: 0,
        };
        assert!(m.won());
    }
}
