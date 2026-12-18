//! SQLite-backed personal library. Thread-safe through an internal mutex.

use std::path::PathBuf;
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension};

use crate::models::Station;

pub struct Library {
    conn: Mutex<Connection>,
}

impl Library {
    pub fn open() -> Result<Self, String> {
        let db_path = data_dir().join("library.db");
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("无法创建数据目录：{error}"))?;
        }
        let conn = Connection::open(&db_path)
            .map_err(|error| format!("无法打开媒体库数据库：{error}"))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS stations (
                uuid TEXT PRIMARY KEY,
                is_local INTEGER NOT NULL DEFAULT 0,
                metadata TEXT NOT NULL,
                custom_cover BLOB,
                orphaned INTEGER NOT NULL DEFAULT 0,
                added_at INTEGER NOT NULL DEFAULT 0
             );",
        )
        .map_err(|error| format!("无法初始化媒体库：{error}"))?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    /// Insert a station or refresh its metadata while keeping its saved order.
    pub fn add_station(&self, station: &Station) -> Result<(), String> {
        let metadata = serde_json::to_string(&station.metadata)
            .map_err(|error| format!("无法序列化电台信息：{error}"))?;
        let conn = self.conn.lock().map_err(|_| "媒体库已锁定".to_string())?;
        conn.execute(
            "INSERT INTO stations (uuid, is_local, metadata, orphaned)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(uuid) DO UPDATE SET
                is_local = excluded.is_local,
                metadata = excluded.metadata,
                orphaned = excluded.orphaned",
            params![
                station.uuid,
                if station.is_local { 1 } else { 0 },
                metadata,
                if station.orphaned { 1 } else { 0 }
            ],
        )
        .map_err(|error| format!("无法添加到媒体库：{error}"))?;
        Ok(())
    }

    pub fn remove_station(&self, uuid: &str) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|_| "媒体库已锁定".to_string())?;
        let affected = conn
            .execute("DELETE FROM stations WHERE uuid = ?1", params![uuid])
            .map_err(|error| format!("无法从媒体库移除电台：{error}"))?;
        Ok(affected > 0)
    }

    pub fn contains(&self, uuid: &str) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|_| "媒体库已锁定".to_string())?;
        let found: Option<i64> = conn
            .query_row("SELECT 1 FROM stations WHERE uuid = ?1", params![uuid], |row| row.get(0))
            .optional()
            .map_err(|error| format!("无法读取媒体库：{error}"))?;
        Ok(found.is_some())
    }

    pub fn list_stations(&self) -> Vec<Station> {
        let Ok(conn) = self.conn.lock() else { return Vec::new() };
        let Ok(mut stmt) = conn.prepare(
            "SELECT uuid, is_local, metadata, orphaned FROM stations ORDER BY added_at ASC, rowid ASC",
        ) else {
            return Vec::new();
        };
        let rows = stmt.query_map([], |row| {
            let uuid: String = row.get(0)?;
            let is_local: i32 = row.get(1)?;
            let metadata_text: String = row.get(2)?;
            let orphaned: i32 = row.get(3)?;
            let metadata = serde_json::from_str(&metadata_text).unwrap_or_default();
            let mut station = Station::new(uuid, is_local != 0, metadata);
            station.orphaned = orphaned != 0;
            Ok(station)
        });
        match rows {
            Ok(rows) => rows.filter_map(Result::ok).collect(),
            Err(_) => Vec::new(),
        }
    }
}

fn data_dir() -> PathBuf {
    crate::api::cache::data_dir()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::StationMetadata;

    #[test]
    fn sqlite_roundtrip_and_remove() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE stations (uuid TEXT PRIMARY KEY, is_local INTEGER NOT NULL DEFAULT 0, metadata TEXT NOT NULL, custom_cover BLOB, orphaned INTEGER NOT NULL DEFAULT 0, added_at INTEGER NOT NULL DEFAULT 0);").unwrap();
        let library = Library { conn: Mutex::new(conn) };
        let url = url::Url::parse("https://example.org/live.mp3").unwrap();
        let station = Station::new("test-uuid".into(), false, StationMetadata::new("Test FM".into(), url));
        library.add_station(&station).unwrap();
        assert!(library.contains("test-uuid").unwrap());
        let list = library.list_stations();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].metadata.name, "Test FM");
        assert_eq!(list[0].stream_url().unwrap().as_str(), "https://example.org/live.mp3");
        assert!(library.remove_station("test-uuid").unwrap());
        assert!(library.list_stations().is_empty());
    }
}
