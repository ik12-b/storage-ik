use rusqlite::{Connection, Result, params};
use std::path::PathBuf;
use serde::{Serialize, Deserialize};
use chrono::Utc;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ScannedFile {
    pub path: String,
    pub size: i64,
    pub modified_time: i64,
    pub hash: Option<String>,
    pub last_scan_time: i64,
    pub is_directory: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ScanSession {
    pub id: String,
    pub root_path: String,
    pub start_time: i64,
    pub end_time: Option<i64>,
    pub status: String,
    pub files_processed: i64,
    pub total_files: Option<i64>,
    pub folders_queue: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LibraryInfo {
    pub id: Option<i64>,
    pub path: String,
    pub name: String,
    pub library_type: String,
    pub size: i64,
    pub file_count: i64,
    pub package_count: Option<i64>,
    pub parent_project: Option<String>,
    pub is_orphaned: bool,
    pub is_protected: bool,
    pub detected_at: i64,
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn new() -> Result<Self> {
        let db_path = Self::get_db_path()?;
        let conn = Connection::open(db_path)?;
        let db = Self { conn };
        db.init_tables()?;
        Ok(db)
    }

    fn get_db_path() -> Result<PathBuf> {
        let data_dir = dirs::data_local_dir()
            .ok_or_else(|| rusqlite::Error::InvalidPath("Could not get data directory".into()))?;
        let app_dir = data_dir.join("StorageManager");
        std::fs::create_dir_all(&app_dir)
            .map_err(|e| rusqlite::Error::InvalidPath(format!("Failed to create directory: {}", e).into()))?;
        Ok(app_dir.join("scans.db"))
    }

    fn init_tables(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS scanned_files (
                id INTEGER PRIMARY KEY,
                path TEXT UNIQUE NOT NULL,
                size INTEGER NOT NULL,
                modified_time INTEGER NOT NULL,
                hash TEXT,
                last_scan_time INTEGER NOT NULL,
                is_directory BOOLEAN NOT NULL DEFAULT 0
            );

            CREATE INDEX IF NOT EXISTS idx_scanned_files_path ON scanned_files(path);
            CREATE INDEX IF NOT EXISTS idx_scanned_files_modified ON scanned_files(modified_time);

            CREATE TABLE IF NOT EXISTS scan_sessions (
                id TEXT PRIMARY KEY,
                root_path TEXT NOT NULL,
                start_time INTEGER NOT NULL,
                end_time INTEGER,
                status TEXT NOT NULL,
                files_processed INTEGER DEFAULT 0,
                total_files INTEGER,
                folders_queue TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_scan_sessions_status ON scan_sessions(status);

            CREATE TABLE IF NOT EXISTS libraries (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT UNIQUE NOT NULL,
                name TEXT NOT NULL,
                library_type TEXT NOT NULL,
                size INTEGER NOT NULL,
                file_count INTEGER NOT NULL,
                package_count INTEGER,
                parent_project TEXT,
                is_orphaned BOOLEAN DEFAULT 0,
                is_protected BOOLEAN DEFAULT 0,
                detected_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_libraries_type ON libraries(library_type);
            CREATE INDEX IF NOT EXISTS idx_libraries_orphaned ON libraries(is_orphaned);

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            "
        )?;
        Ok(())
    }

    // Scanned Files Operations
    pub fn save_scanned_file(&self, file: &ScannedFile) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO scanned_files 
             (path, size, modified_time, hash, last_scan_time, is_directory)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                file.path,
                file.size,
                file.modified_time,
                file.hash,
                file.last_scan_time,
                file.is_directory
            ],
        )?;
        Ok(())
    }

    pub fn get_scanned_file(&self, path: &str) -> Result<Option<ScannedFile>> {
        let mut stmt = self.conn.prepare(
            "SELECT path, size, modified_time, hash, last_scan_time, is_directory 
             FROM scanned_files WHERE path = ?1"
        )?;
        
        let file = stmt.query_row([path], |row| {
            Ok(ScannedFile {
                path: row.get(0)?,
                size: row.get(1)?,
                modified_time: row.get(2)?,
                hash: row.get(3)?,
                last_scan_time: row.get(4)?,
                is_directory: row.get(5)?,
            })
        });

        match file {
            Ok(f) => Ok(Some(f)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn _delete_old_scans(&self, before_timestamp: i64) -> Result<usize> {
        let count = self.conn.execute(
            "DELETE FROM scanned_files WHERE last_scan_time < ?1",
            [before_timestamp],
        )?;
        Ok(count)
    }

    // Scan Session Operations
    pub fn create_scan_session(&self, root_path: &str) -> Result<String> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().timestamp();
        
        self.conn.execute(
            "INSERT INTO scan_sessions (id, root_path, start_time, status, folders_queue)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, root_path, now, "running", "[]"],
        )?;
        
        Ok(id)
    }

    pub fn update_scan_progress(&self, session_id: &str, files_processed: i64, total_files: Option<i64>, folders_queue: &str) -> Result<()> {
        let mut stmt = self.conn.prepare(
            "UPDATE scan_sessions 
             SET files_processed = ?1, total_files = ?2, folders_queue = ?3
             WHERE id = ?4"
        )?;
        
        stmt.execute(params![files_processed, total_files, folders_queue, session_id])?;
        Ok(())
    }

    pub fn complete_scan_session(&self, session_id: &str, status: &str) -> Result<()> {
        let now = Utc::now().timestamp();
        self.conn.execute(
            "UPDATE scan_sessions 
             SET status = ?1, end_time = ?2
             WHERE id = ?3",
            params![status, now, session_id],
        )?;
        Ok(())
    }

    pub fn get_scan_session(&self, session_id: &str) -> Result<Option<ScanSession>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, root_path, start_time, end_time, status, files_processed, total_files, folders_queue
             FROM scan_sessions WHERE id = ?1"
        )?;
        
        let session = stmt.query_row([session_id], |row| {
            Ok(ScanSession {
                id: row.get(0)?,
                root_path: row.get(1)?,
                start_time: row.get(2)?,
                end_time: row.get(3)?,
                status: row.get(4)?,
                files_processed: row.get(5)?,
                total_files: row.get(6)?,
                folders_queue: row.get(7)?,
            })
        });

        match session {
            Ok(s) => Ok(Some(s)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn _get_last_scan_time(&self, root_path: &str) -> Result<Option<i64>> {
        let mut stmt = self.conn.prepare(
            "SELECT MAX(start_time) FROM scan_sessions 
             WHERE root_path = ?1 AND status = 'completed'"
        )?;
        
        let result: Result<Option<i64>, _> = stmt.query_row([root_path], |row| row.get(0));
        result
    }

    // Library Operations
    pub fn save_library(&self, library: &LibraryInfo) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO libraries 
             (path, name, library_type, size, file_count, package_count, parent_project, 
              is_orphaned, is_protected, detected_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                library.path,
                library.name,
                library.library_type,
                library.size,
                library.file_count,
                library.package_count,
                library.parent_project,
                library.is_orphaned,
                library.is_protected,
                library.detected_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_libraries(&self, library_type: Option<&str>) -> Result<Vec<LibraryInfo>> {
        let query = if library_type.is_some() {
            "SELECT id, path, name, library_type, size, file_count, package_count, 
                    parent_project, is_orphaned, is_protected, detected_at
             FROM libraries WHERE library_type = ?1 ORDER BY size DESC"
        } else {
            "SELECT id, path, name, library_type, size, file_count, package_count, 
                    parent_project, is_orphaned, is_protected, detected_at
             FROM libraries ORDER BY size DESC"
        };

        let mut stmt = self.conn.prepare(query)?;
        
        let libraries: Vec<LibraryInfo> = if let Some(typ) = library_type {
            let rows = stmt.query_map([typ], |row| {
                Ok(LibraryInfo {
                    id: row.get(0)?,
                    path: row.get(1)?,
                    name: row.get(2)?,
                    library_type: row.get(3)?,
                    size: row.get(4)?,
                    file_count: row.get(5)?,
                    package_count: row.get(6)?,
                    parent_project: row.get(7)?,
                    is_orphaned: row.get(8)?,
                    is_protected: row.get(9)?,
                    detected_at: row.get(10)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        } else {
            let rows = stmt.query_map([], |row| {
                Ok(LibraryInfo {
                    id: row.get(0)?,
                    path: row.get(1)?,
                    name: row.get(2)?,
                    library_type: row.get(3)?,
                    size: row.get(4)?,
                    file_count: row.get(5)?,
                    package_count: row.get(6)?,
                    parent_project: row.get(7)?,
                    is_orphaned: row.get(8)?,
                    is_protected: row.get(9)?,
                    detected_at: row.get(10)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        
        Ok(libraries)
    }

    pub fn delete_library(&self, path: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM libraries WHERE path = ?1",
            [path],
        )?;
        Ok(())
    }

    pub fn set_library_protected(&self, path: &str, protected: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE libraries SET is_protected = ?1 WHERE path = ?2",
            params![protected, path],
        )?;
        Ok(())
    }

    // Settings Operations
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT value FROM settings WHERE key = ?1"
        )?;
        
        let value: Result<String, _> = stmt.query_row([key], |row| row.get(0));
        
        match value {
            Ok(v) => Ok(Some(v)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn _get_total_scanned_size(&self) -> Result<i64> {
        let mut stmt = self.conn.prepare(
            "SELECT COALESCE(SUM(size), 0) FROM scanned_files WHERE is_directory = 0"
        )?;
        let size: i64 = stmt.query_row([], |row| row.get(0))?;
        Ok(size)
    }

    pub fn _get_file_count_by_extension(&self, extension: &str) -> Result<i64> {
        let pattern = format!("%.{}", extension);
        let mut stmt = self.conn.prepare(
            "SELECT COUNT(*) FROM scanned_files WHERE path LIKE ?1 AND is_directory = 0"
        )?;
        let count: i64 = stmt.query_row([&pattern], |row| row.get(0))?;
        Ok(count)
    }
}

// Global database instance (singleton)
use std::sync::Mutex;

lazy_static::lazy_static! {
    static ref DB_INSTANCE: Mutex<Option<Database>> = Mutex::new(None);
}

pub fn init_database() -> Result<()> {
    let db = Database::new()?;
    let mut instance = DB_INSTANCE.lock().unwrap();
    *instance = Some(db);
    Ok(())
}

pub fn get_db() -> Result<std::sync::MutexGuard<'static, Option<Database>>> {
    Ok(DB_INSTANCE.lock().unwrap())
}
