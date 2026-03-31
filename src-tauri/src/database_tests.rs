#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use tempfile::TempDir;

    fn setup_test_db() -> (Database, TempDir) {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");
        
        // Create database with test path
        let conn = Connection::open(&db_path).unwrap();
        let db = Database { conn };
        db.init_tables().unwrap();
        
        (db, temp_dir)
    }

    #[test]
    fn test_scanned_file_save_and_retrieve() {
        let (db, _temp) = setup_test_db();
        
        let file = ScannedFile {
            path: "/test/file.txt".to_string(),
            size: 1024,
            modified_time: 1234567890,
            hash: Some("abc123".to_string()),
            last_scan_time: 1234567890,
            is_directory: false,
        };
        
        // Test save
        db.save_scanned_file(&file).unwrap();
        
        // Test retrieve
        let retrieved = db.get_scanned_file("/test/file.txt").unwrap();
        assert!(retrieved.is_some());
        
        let retrieved = retrieved.unwrap();
        assert_eq!(retrieved.path, "/test/file.txt");
        assert_eq!(retrieved.size, 1024);
        assert_eq!(retrieved.hash, Some("abc123".to_string()));
    }

    #[test]
    fn test_scanned_file_update() {
        let (db, _temp) = setup_test_db();
        
        let file1 = ScannedFile {
            path: "/test/file.txt".to_string(),
            size: 1024,
            modified_time: 1234567890,
            hash: Some("abc123".to_string()),
            last_scan_time: 1234567890,
            is_directory: false,
        };
        
        db.save_scanned_file(&file1).unwrap();
        
        // Update with new size
        let file2 = ScannedFile {
            path: "/test/file.txt".to_string(),
            size: 2048,
            modified_time: 1234567900,
            hash: Some("def456".to_string()),
            last_scan_time: 1234567900,
            is_directory: false,
        };
        
        db.save_scanned_file(&file2).unwrap();
        
        let retrieved = db.get_scanned_file("/test/file.txt").unwrap().unwrap();
        assert_eq!(retrieved.size, 2048);
        assert_eq!(retrieved.hash, Some("def456".to_string()));
    }

    #[test]
    fn test_scan_session_operations() {
        let (db, _temp) = setup_test_db();
        
        // Create session
        let session_id = db.create_scan_session("/test/path").unwrap();
        assert!(!session_id.is_empty());
        
        // Get session
        let session = db.get_scan_session(&session_id).unwrap();
        assert!(session.is_some());
        
        let session = session.unwrap();
        assert_eq!(session.root_path, "/test/path");
        assert_eq!(session.status, "running");
        
        // Update progress
        db.update_scan_progress(&session_id, 50, Some(100), "[]").unwrap();
        
        let session = db.get_scan_session(&session_id).unwrap().unwrap();
        assert_eq!(session.files_processed, 50);
        assert_eq!(session.total_files, Some(100));
        
        // Complete session
        db.complete_scan_session(&session_id, "completed").unwrap();
        
        let session = db.get_scan_session(&session_id).unwrap().unwrap();
        assert_eq!(session.status, "completed");
        assert!(session.end_time.is_some());
    }

    #[test]
    fn test_library_operations() {
        let (db, _temp) = setup_test_db();
        
        let lib = LibraryInfo {
            id: None,
            path: "/test/node_modules".to_string(),
            name: "node_modules".to_string(),
            library_type: "node_modules".to_string(),
            size: 1000000,
            file_count: 500,
            package_count: Some(50),
            parent_project: Some("/test".to_string()),
            is_orphaned: false,
            is_protected: false,
            detected_at: 1234567890,
        };
        
        // Save library
        db.save_library(&lib).unwrap();
        
        // Get all libraries
        let libs = db.get_libraries(None).unwrap();
        assert_eq!(libs.len(), 1);
        assert_eq!(libs[0].name, "node_modules");
        
        // Get by type
        let node_libs = db.get_libraries(Some("node_modules")).unwrap();
        assert_eq!(node_libs.len(), 1);
        
        let python_libs = db.get_libraries(Some("venv")).unwrap();
        assert_eq!(python_libs.len(), 0);
        
        // Set protected
        db.set_library_protected("/test/node_modules", true).unwrap();
        let libs = db.get_libraries(None).unwrap();
        assert!(libs[0].is_protected);
        
        // Delete library
        db.delete_library("/test/node_modules").unwrap();
        let libs = db.get_libraries(None).unwrap();
        assert_eq!(libs.len(), 0);
    }

    #[test]
    fn test_settings_operations() {
        let (db, _temp) = setup_test_db();
        
        // Set setting
        db.set_setting("theme", "dark").unwrap();
        
        // Get setting
        let value = db.get_setting("theme").unwrap();
        assert_eq!(value, Some("dark".to_string()));
        
        // Update setting
        db.set_setting("theme", "light").unwrap();
        let value = db.get_setting("theme").unwrap();
        assert_eq!(value, Some("light".to_string()));
        
        // Get non-existent setting
        let value = db.get_setting("nonexistent").unwrap();
        assert_eq!(value, None);
    }

    #[test]
    fn test_nonexistent_scanned_file() {
        let (db, _temp) = setup_test_db();
        
        let result = db.get_scanned_file("/nonexistent/file.txt").unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_multiple_libraries() {
        let (db, _temp) = setup_test_db();
        
        let libs = vec![
            ("node_modules", "Node.js", 1000000),
            ("venv", "Python", 500000),
            ("target", "Rust", 2000000),
        ];
        
        for (i, (name, typ, size)) in libs.iter().enumerate() {
            let lib = LibraryInfo {
                id: None,
                path: format!("/test/{}_{}", name, i),
                name: name.to_string(),
                library_type: typ.to_string(),
                size: *size,
                file_count: 100,
                package_count: None,
                parent_project: None,
                is_orphaned: false,
                is_protected: false,
                detected_at: 1234567890,
            };
            db.save_library(&lib).unwrap();
        }
        
        // Check sorted by size descending
        let all_libs = db.get_libraries(None).unwrap();
        assert_eq!(all_libs.len(), 3);
        assert_eq!(all_libs[0].size, 2000000); // Rust largest
        assert_eq!(all_libs[1].size, 1000000); // Node.js
        assert_eq!(all_libs[2].size, 500000); // Python smallest
    }
}
