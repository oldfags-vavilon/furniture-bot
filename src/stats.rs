//! Статистика использования команд в SQLite (раньше это был `stats.json`).

use std::sync::Mutex;

use anyhow::Result;
use rusqlite::{Connection, params};

pub struct Stats {
    conn: Mutex<Connection>,
}

impl Stats {
    pub fn open(path: &str) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS command_usage (
                 name  TEXT PRIMARY KEY,
                 count INTEGER NOT NULL DEFAULT 0
             );",
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn record(&self, command: &str) -> Result<()> {
        let conn = self.conn.lock().expect("stats mutex poisoned");
        conn.execute(
            "INSERT INTO command_usage (name, count) VALUES (?1, 1)
             ON CONFLICT(name) DO UPDATE SET count = count + 1",
            params![command],
        )?;
        Ok(())
    }

    /// Самые популярные команды: (имя, число вызовов), по убыванию.
    pub fn top(&self, limit: usize) -> Result<Vec<(String, u64)>> {
        let conn = self.conn.lock().expect("stats mutex poisoned");
        let mut stmt = conn
            .prepare("SELECT name, count FROM command_usage ORDER BY count DESC, name LIMIT ?1")?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                Ok((r.get(0)?, r.get::<_, i64>(1)? as u64))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}

/// Текст для `/топ`: доля каждой команды в процентах от всех вызовов из топа.
pub fn format_top(rows: &[(String, u64)]) -> String {
    let total: u64 = rows.iter().map(|(_, c)| c).sum();
    if total == 0 {
        return "Пока никто ничего не вызывал.".to_owned();
    }
    rows.iter()
        .map(|(name, count)| {
            let pct = (*count as f64 / total as f64 * 100.0).round();
            format!("`/{name}` — {pct}% ({count})")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_sorts() {
        let s = Stats::in_memory().unwrap();
        for c in ["гиф", "цитата", "гиф", "гиф", "аватар", "цитата"] {
            s.record(c).unwrap();
        }
        let top = s.top(2).unwrap();
        assert_eq!(top, vec![("гиф".into(), 3), ("цитата".into(), 2)]);
    }

    #[test]
    fn formats_percentages() {
        let rows = vec![("гиф".to_owned(), 3), ("цитата".to_owned(), 1)];
        assert_eq!(format_top(&rows), "`/гиф` — 75% (3)\n`/цитата` — 25% (1)");
        assert_eq!(format_top(&[]), "Пока никто ничего не вызывал.");
    }
}
