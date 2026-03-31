#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;
    use tempfile::TempDir;

    // ==================== FILE TYPE DETECTION TESTS ====================

    #[test]
    fn test_is_image_file() {
        assert!(is_image_file("jpg"));
        assert!(is_image_file("jpeg"));
        assert!(is_image_file("png"));
        assert!(is_image_file("gif"));
        assert!(is_image_file("webp"));
        assert!(!is_image_file("exe"));
        assert!(!is_image_file("txt"));
    }

    #[test]
    fn test_is_text_file() {
        assert!(is_text_file("txt"));
        assert!(is_text_file("md"));
        assert!(is_text_file("json"));
        assert!(is_text_file("csv"));
        assert!(!is_text_file("jpg"));
    }

    #[test]
    fn test_is_code_file() {
        assert!(is_code_file("js"));
        assert!(is_code_file("ts"));
        assert!(is_code_file("py"));
        assert!(is_code_file("rs"));
        assert!(is_code_file("cpp"));
        assert!(!is_code_file("mp3"));
    }

    #[test]
    fn test_is_video_file() {
        assert!(is_video_file("mp4"));
        assert!(is_video_file("avi"));
        assert!(is_video_file("mkv"));
        assert!(!is_video_file("mp3"));
    }

    #[test]
    fn test_is_audio_file() {
        assert!(is_audio_file("mp3"));
        assert!(is_audio_file("wav"));
        assert!(is_audio_file("flac"));
        assert!(!is_audio_file("jpg"));
    }

    // ==================== STORAGE INFO TESTS ====================

    #[tokio::test]
    async fn test_get_storage_info() {
        let result = get_storage_info().await;
        assert!(result.is_ok());
        
        let storage = result.unwrap();
        assert!(!storage.is_empty());
        
        for disk in storage {
            assert!(!disk.device.is_empty());
            assert!(!disk.mountpoint.is_empty());
            assert!(disk.total > 0);
        }
    }

    // ==================== SYSTEM INFO TESTS ====================

    #[tokio::test]
    async fn test_get_system_info() {
        let result = get_system_info().await;
        assert!(result.is_ok());
        
        let info = result.unwrap();
        assert!(info.memory_total > 0);
        assert!(info.memory_used > 0);
    }

    // ==================== DIRECTORY READING TESTS ====================

    #[tokio::test]
    async fn test_read_directory() {
        let temp_dir = TempDir::new().unwrap();
        
        // Create test files
        let file1 = temp_dir.path().join("file1.txt");
        let file2 = temp_dir.path().join("file2.jpg");
        let subdir = temp_dir.path().join("subdir");
        
        fs::write(&file1, "test content").unwrap();
        fs::write(&file2, "image bytes").unwrap();
        fs::create_dir(&subdir).unwrap();
        
        let result = read_directory(temp_dir.path().to_string_lossy().to_string()).await;
        assert!(result.is_ok());
        
        let items = result.unwrap();
        assert_eq!(items.len(), 3);
        
        // Check for both files and directory
        let has_file1 = items.iter().any(|i| i.name == "file1.txt" && i.item_type == "file");
        let has_file2 = items.iter().any(|i| i.name == "file2.jpg" && i.item_type == "file");
        let has_subdir = items.iter().any(|i| i.name == "subdir" && i.item_type == "folder");
        
        assert!(has_file1);
        assert!(has_file2);
        assert!(has_subdir);
    }

    #[tokio::test]
    async fn test_read_directory_empty() {
        let temp_dir = TempDir::new().unwrap();
        
        let result = read_directory(temp_dir.path().to_string_lossy().to_string()).await;
        assert!(result.is_ok());
        assert!(result.unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_read_directory_invalid() {
        let result = read_directory("/nonexistent/path/that/does/not/exist".to_string()).await;
        assert!(result.is_err());
    }

    // ==================== FILE HASH TESTS ====================

    #[test]
    fn test_calculate_file_hash() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        
        fs::write(&file_path, "hello world").unwrap();
        
        let hash = calculate_file_hash(&file_path).unwrap();
        assert!(!hash.is_empty());
        assert_eq!(hash.len(), 16); // xxh3_64 produces 16 hex chars
    }

    #[test]
    fn test_calculate_file_hash_consistency() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        
        fs::write(&file_path, "consistent data").unwrap();
        
        let hash1 = calculate_file_hash(&file_path).unwrap();
        let hash2 = calculate_file_hash(&file_path).unwrap();
        
        assert_eq!(hash1, hash2);
    }

    // ==================== STORAGE ANALYSIS TESTS ====================

    #[tokio::test]
    async fn test_analyze_storage() {
        let temp_dir = TempDir::new().unwrap();
        
        // Create test files with different extensions
        fs::write(temp_dir.path().join("image1.jpg"), vec![0u8; 1000]).unwrap();
        fs::write(temp_dir.path().join("image2.png"), vec![0u8; 2000]).unwrap();
        fs::write(temp_dir.path().join("doc.pdf"), vec![0u8; 1500]).unwrap();
        fs::write(temp_dir.path().join("video.mp4"), vec![0u8; 200 * 1024 * 1024]).unwrap(); // Large file > 100MB
        
        let result = analyze_storage(temp_dir.path().to_string_lossy().to_string(), false).await;
        assert!(result.is_ok());
        
        let analysis = result.unwrap();
        assert!(analysis.total_files >= 4);
        assert!(analysis.total_size > 0);
        
        // Check file types are detected
        let has_images = analysis.file_types.iter().any(|ft| ft.file_type == "Images");
        let has_videos = analysis.file_types.iter().any(|ft| ft.file_type == "Videos");
        let has_documents = analysis.file_types.iter().any(|ft| ft.file_type == "Documents");
        
        assert!(has_images);
        assert!(has_videos);
        assert!(has_documents);
        
        // Check large file detection
        let has_large_file = analysis.large_files.iter().any(|f| f.name == "video.mp4");
        assert!(has_large_file);
    }

    // ==================== SCAN STATE TESTS ====================

    #[tokio::test]
    async fn test_pause_resume_scan() {
        // Reset scan state
        {
            let mut state = SCAN_STATE.write().await;
            state.is_running = true;
            state.is_paused = false;
        }
        
        // Test pause
        let result = pause_scan().await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        
        {
            let state = SCAN_STATE.read().await;
            assert!(state.is_paused);
        }
        
        // Test resume
        let result = resume_scan().await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        
        {
            let state = SCAN_STATE.read().await;
            assert!(!state.is_paused);
        }
    }

    #[tokio::test]
    async fn test_cancel_scan() {
        // Reset scan state
        {
            let mut state = SCAN_STATE.write().await;
            state.is_running = true;
            state.should_cancel = false;
        }
        
        let result = cancel_scan().await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        
        {
            let state = SCAN_STATE.read().await;
            assert!(state.should_cancel);
            assert!(!state.is_paused);
        }
    }

    // ==================== CLEANABLE SPACE TESTS ====================

    #[tokio::test]
    async fn test_analyze_cleanable_space() {
        let result = analyze_cleanable_space().await;
        assert!(result.is_ok());
        
        let analysis = result.unwrap();
        assert!(analysis.get("temp_files").is_some());
        assert!(analysis.get("total_recoverable").is_some());
    }

    // ==================== SETTINGS TESTS ====================

    #[tokio::test]
    #[serial_test::serial]
    async fn test_settings_crud() {
        // Initialize database
        let _ = init_database();
        
        // Test set setting
        let result = set_setting("test_key".to_string(), "test_value".to_string()).await;
        assert!(result.is_ok());
        
        // Test get setting
        let result = get_setting("test_key".to_string()).await;
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Some("test_value".to_string()));
        
        // Test update
        let result = set_setting("test_key".to_string(), "updated_value".to_string()).await;
        assert!(result.is_ok());
        
        let result = get_setting("test_key".to_string()).await;
        assert_eq!(result.unwrap(), Some("updated_value".to_string()));
        
        // Test non-existent
        let result = get_setting("nonexistent_key".to_string()).await;
        assert_eq!(result.unwrap(), None);
    }

    // ==================== STRUCT SERIALIZATION TESTS ====================

    #[test]
    fn test_storage_info_serialization() {
        let info = StorageInfo {
            device: "C:".to_string(),
            mountpoint: "C:\\".to_string(),
            fstype: "NTFS".to_string(),
            total: 1000000000,
            used: 500000000,
            available: 500000000,
            usage_percent: 50.0,
        };
        
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("C:"));
        assert!(json.contains("NTFS"));
    }

    #[test]
    fn test_file_item_serialization() {
        let item = FileItem {
            name: "test.txt".to_string(),
            path: "/test/test.txt".to_string(),
            item_type: "file".to_string(),
            size: 1024,
            modified: "2024-01-01".to_string(),
            extension: Some("txt".to_string()),
        };
        
        let json = serde_json::to_string(&item).unwrap();
        let deserialized: FileItem = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "test.txt");
    }

    #[test]
    fn test_scan_progress_serialization() {
        let progress = ScanProgress {
            session_id: "test-session".to_string(),
            files_processed: 50,
            total_files: 100,
            current_path: "/test/path".to_string(),
            percentage: 50.0,
            is_paused: false,
            elapsed_secs: 30,
        };
        
        let json = serde_json::to_string(&progress).unwrap();
        assert!(json.contains("test-session"));
        assert!(json.contains("50.0"));
    }

    // ==================== LIBRARY INFO TESTS ====================

    #[test]
    fn test_library_info_default() {
        let lib = LibraryInfo {
            id: None,
            path: "/test/lib".to_string(),
            name: "test_lib".to_string(),
            library_type: "node_modules".to_string(),
            size: 1000000,
            file_count: 100,
            package_count: None,
            parent_project: None,
            is_orphaned: false,
            is_protected: false,
            detected_at: 1234567890,
        };
        
        assert!(lib.id.is_none());
        assert!(!lib.is_orphaned);
        assert!(!lib.is_protected);
    }

    // ==================== DUPLICATE GROUP TESTS ====================

    #[test]
    fn test_duplicate_group_creation() {
        let group = DuplicateGroup {
            hash: "abc123".to_string(),
            files: vec![
                "/file1.txt".to_string(),
                "/file2.txt".to_string(),
            ],
            total_size: 2000,
        };
        
        assert_eq!(group.hash, "abc123");
        assert_eq!(group.files.len(), 2);
        assert_eq!(group.total_size, 2000);
    }

    // ==================== INTEGRATION TESTS ====================

    #[tokio::test]
    async fn test_full_scan_workflow() {
        let temp_dir = TempDir::new().unwrap();
        
        // Create nested structure
        fs::create_dir(temp_dir.path().join("level1")).unwrap();
        fs::create_dir(temp_dir.path().join("level1").join("level2")).unwrap();
        fs::write(temp_dir.path().join("root.txt"), "root").unwrap();
        fs::write(temp_dir.path().join("level1").join("file1.txt"), "file1").unwrap();
        fs::write(temp_dir.path().join("level1").join("level2").join("file2.txt"), "file2").unwrap();
        
        // Analyze storage
        let result = analyze_storage(temp_dir.path().to_string_lossy().to_string(), false).await;
        assert!(result.is_ok());
        
        let analysis = result.unwrap();
        assert_eq!(analysis.total_files, 3);
        assert!(analysis.total_size > 0);
    }
}
