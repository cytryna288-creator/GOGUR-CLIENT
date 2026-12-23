//! SQLite storage: installations and a key/value table for settings and cached data.
use crate::error::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use std::{path::Path, sync::Mutex};

pub struct Db(Mutex<Connection>);

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        Self::init(Connection::open(path)?)
    }

    pub fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS instances (id TEXT PRIMARY KEY, data TEXT NOT NULL);",
        )?;
        Ok(Self(Mutex::new(conn)))
    }

    fn conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let raw: Option<String> = self
            .conn()
            .query_row("SELECT value FROM kv WHERE key=?1", [key], |r| r.get(0))
            .optional()?;
        // A value written by an older, incompatible version is treated as missing.
        Ok(raw.and_then(|s| serde_json::from_str(&s).ok()))
    }

    pub fn set<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        self.conn().execute(
            "INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2",
            params![key, serde_json::to_string(value)?],
        )?;
        Ok(())
    }

    pub fn delete(&self, key: &str) -> Result<()> {
        self.conn().execute("DELETE FROM kv WHERE key=?1", [key])?;
        Ok(())
    }

    pub fn list_instances<T: DeserializeOwned>(&self) -> Result<Vec<T>> {
        let conn = self.conn();
        let mut stmt = conn.prepare("SELECT data FROM instances ORDER BY rowid")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(serde_json::from_str(&row?)?);
        }
        Ok(out)
    }

    pub fn put_instance<T: Serialize>(&self, id: &str, value: &T) -> Result<()> {
        self.conn().execute(
            "INSERT INTO instances(id,data) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET data=?2",
            params![id, serde_json::to_string(value)?],
        )?;
        Ok(())
    }

    pub fn delete_instance(&self, id: &str) -> Result<()> {
        self.conn()
            .execute("DELETE FROM instances WHERE id=?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kv_and_instances_roundtrip() {
        let db = Db::init(Connection::open_in_memory().unwrap()).unwrap();
        db.set("a", &5u32).unwrap();
        db.set("a", &6u32).unwrap();
        assert_eq!(db.get::<u32>("a").unwrap(), Some(6));
        db.delete("a").unwrap();
        assert_eq!(db.get::<u32>("a").unwrap(), None);
        db.put_instance("x", &"one").unwrap();
        db.put_instance("x", &"two").unwrap();
        assert_eq!(db.list_instances::<String>().unwrap(), vec!["two"]);
        db.delete_instance("x").unwrap();
        assert!(db.list_instances::<String>().unwrap().is_empty());
    }
}
