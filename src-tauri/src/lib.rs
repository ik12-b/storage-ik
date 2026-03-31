use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use std::time::Duration;
use tokio::task::block_in_place;
use sysinfo::{System, Disks};
use tauri::{Emitter, Window};
use std::fs;
use std::path::Path;
use chrono::Utc;
use walkdir::WalkDir;
use xxhash_rust::xxh3::xxh3_64;

mod database;
use database::{ScannedFile, init_database, get_db, LibraryInfo};

#[cfg(test)]
mod database_tests;

#[cfg(test)]
mod lib_tests;

// Global scan state
lazy_static::lazy_static! {
    static ref SCAN_STATE: Arc<RwLock<ScanState>> = Arc::new(RwLock::new(ScanState::default()));
}

#[derive(Default, Debug)]
struct ScanState {
    is_running: bool,
    is_paused: bool,
    current_session_id: Option<String>,
    files_processed: u64,
    total_files: u64,
    current_path: String,
    folders_queue: Vec<String>,
    should_cancel: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StorageInfo {
    device: String,
    mountpoint: String,
    fstype: String,
    total: u64,
    used: u64,
    available: u64,
    usage_percent: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SystemInfo {
    cpu_usage: f32,
    memory_total: u64,
    memory_used: u64,
    memory_usage: f32,
    disk_read: u64,
    disk_write: u64,
    temperature: f32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FileItem {
    name: String,
    path: String,
    #[serde(rename = "type")]
    item_type: String,
    size: u64,
    modified: String,
    extension: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FileTypeData {
    #[serde(rename = "type")]
    file_type: String,
    count: u32,
    size: u64,
    color: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LargeFile {
    name: String,
    path: String,
    size: u64,
    #[serde(rename = "type")]
    file_type: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DuplicateGroup {
    hash: String,
    files: Vec<String>,
    total_size: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StorageAnalysis {
    file_types: Vec<FileTypeData>,
    large_files: Vec<LargeFile>,
    duplicates: Vec<DuplicateGroup>,
    total_size: u64,
    total_files: u32,
    scan_duration_secs: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ScanProgress {
    session_id: String,
    files_processed: u64,
    total_files: u64,
    current_path: String,
    percentage: f64,
    is_paused: bool,
    elapsed_secs: u64,
}

#[tauri::command]
async fn get_home_dir() -> Result<String, String> {
    dirs::home_dir()
        .map(|p| p.to_string_lossy().to_string())
        .ok_or_else(|| "Could not determine home directory".to_string())
}

#[tauri::command]
async fn get_storage_info() -> Result<Vec<StorageInfo>, String> {
    let disks = Disks::new_with_refreshed_list();
    
    let mut storage_info = Vec::new();
    
    for disk in disks.list() {
        let total = disk.total_space();
        let available = disk.available_space();
        let used = total.saturating_sub(available);
        let usage_percent = if total > 0 {
            (used as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        
        storage_info.push(StorageInfo {
            device: disk.name().to_string_lossy().to_string(),
            mountpoint: disk.mount_point().to_string_lossy().to_string(),
            fstype: std::fs::metadata(disk.mount_point())
                .map(|_| "NTFS".to_string())
                .unwrap_or_else(|_| "Unknown".to_string()),
            total,
            used,
            available,
            usage_percent,
        });
    }
    
    Ok(storage_info)
}

#[tauri::command]
async fn get_system_info() -> Result<SystemInfo, String> {
    let mut system = System::new_all();
    system.refresh_all();
    
    let cpu_usage = system.global_cpu_usage();
    let memory_total = system.total_memory();
    let memory_used = system.used_memory();
    let memory_usage = if memory_total > 0 {
        (memory_used as f32 / memory_total as f32) * 100.0
    } else {
        0.0
    };
    
    let temperature = 30.0 + (cpu_usage * 0.5);
    let disk_read = 0;
    let disk_write = 0;
    
    Ok(SystemInfo {
        cpu_usage,
        memory_total,
        memory_used,
        memory_usage,
        disk_read,
        disk_write,
        temperature,
    })
}

#[tauri::command]
async fn toggle_overlay(window: Window) -> Result<(), String> {
    window.emit("overlay-toggled", true).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn read_directory(path: String) -> Result<Vec<FileItem>, String> {
    let mut items = Vec::new();
    
    let entries = fs::read_dir(&path).map_err(|e| e.to_string())?;
    
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let metadata = entry.metadata().map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        let path_str = entry.path().to_string_lossy().to_string();
        
        let item_type = if metadata.is_dir() { "folder" } else { "file" }.to_string();
        
        let extension = if metadata.is_file() {
            entry.path().extension().map(|e| e.to_string_lossy().to_string())
        } else {
            None
        };
        
        let modified = metadata.modified()
            .map(|t| format!("{:?}", t))
            .unwrap_or_else(|_| "Unknown".to_string());
        
        items.push(FileItem {
            name,
            path: path_str,
            item_type,
            size: metadata.len(),
            modified,
            extension,
        });
    }
    
    Ok(items)
}

// Calculate file hash (first 4KB for speed, full if needed)
fn calculate_file_hash(path: &Path) -> Result<String, std::io::Error> {
    use std::io::Read;
    
    let mut file = fs::File::open(path)?;
    let mut buffer = vec![0u8; 4096]; // First 4KB only for initial scan
    let bytes_read = file.read(&mut buffer)?;
    buffer.truncate(bytes_read);
    
    let hash = xxh3_64(&buffer);
    Ok(format!("{:016x}", hash))
}

// Check if file needs rescan (modified since last scan)
fn _needs_rescan(path: &Path, cached: &ScannedFile) -> bool {
    match fs::metadata(path) {
        Ok(metadata) => {
            let modified = metadata.modified()
                .map(|t| t.duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64)
                .unwrap_or(0);
            let size = metadata.len() as i64;
            
            modified > cached.modified_time || size != cached.size
        }
        Err(_) => true, // If we can't read metadata, rescan
    }
}

#[tauri::command]
async fn start_scan_with_resume(path: String, resume: bool, window: Window) -> Result<String, String> {
    // Check if already running
    {
        let state = SCAN_STATE.read().await;
        if state.is_running && !state.is_paused {
            return Err("Scan already running".to_string());
        }
    }
    
    // Initialize database
    if let Err(e) = init_database() {
        return Err(format!("Failed to init database: {}", e));
    }
    
    // Do all DB operations in a block and drop db before await
    let (session_id, folders_queue) = {
        let db = get_db().map_err(|e| format!("Database error: {}", e))?;
        let db = db.as_ref().ok_or("Database not initialized")?;
        
        // Create scan session
        let session_id = db.create_scan_session(&path)
            .map_err(|e| format!("Failed to create session: {}", e))?;
        
        // Get folders queue
        let folders_queue = if resume {
            if let Ok(Some(last_session)) = db.get_scan_session(&session_id) {
                serde_json::from_str(&last_session.folders_queue)
                    .unwrap_or_else(|_| vec![path.clone()])
            } else {
                vec![path.clone()]
            }
        } else {
            vec![path.clone()]
        };
        
        (session_id, folders_queue)
    }; // db is dropped here
    
    // Setup scan state
    {
        let mut state = SCAN_STATE.write().await;
        state.is_running = true;
        state.is_paused = false;
        state.current_session_id = Some(session_id.clone());
        state.files_processed = 0;
        state.current_path = path.clone();
        state.should_cancel = false;
        state.folders_queue = folders_queue;
    }
    
    // Spawn scan task
    let session_id_for_spawn = session_id.clone();
    let window_clone = window.clone();
    
    tokio::spawn(async move {
        let start_time = Utc::now().timestamp();
        let session_id = session_id_for_spawn; // Use cloned value inside spawn
        
        // Count total files first (estimate)
        let mut total_estimate = 0u64;
        for entry in WalkDir::new(&path).into_iter().filter_map(|e| e.ok()) {
            if entry.file_type().is_file() {
                total_estimate += 1;
            }
            if total_estimate % 1000 == 0 {
                // Update estimate periodically
                let mut state = SCAN_STATE.write().await;
                state.total_files = total_estimate;
            }
        }
        
        {
            let mut state = SCAN_STATE.write().await;
            state.total_files = total_estimate;
        }
        
        // Process folders
        loop {
            // Check pause
            loop {
                let state = SCAN_STATE.read().await;
                if !state.is_paused {
                    break;
                }
                if state.should_cancel {
                    break;
                }
                drop(state);
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            
            // Check cancel
            {
                let state = SCAN_STATE.read().await;
                if state.should_cancel {
                    break;
                }
            }
            
            // Get next folder
            let current_folder = {
                let mut state = SCAN_STATE.write().await;
                if state.folders_queue.is_empty() {
                    break;
                }
                state.folders_queue.remove(0)
            };
            
            // Process folder
            if let Ok(entries) = fs::read_dir(&current_folder) {
                for entry in entries.filter_map(|e| e.ok()) {
                    // Check pause/cancel frequently
                    {
                        let state = SCAN_STATE.read().await;
                        if state.is_paused || state.should_cancel {
                            break;
                        }
                    }
                    
                    let path = entry.path();
                    let path_str = path.to_string_lossy().to_string();
                    
                    // Update current path
                    {
                        let mut state = SCAN_STATE.write().await;
                        state.current_path = path_str.clone();
                    }
                    
                    if let Ok(metadata) = entry.metadata() {
                        let modified = metadata.modified()
                            .map(|t| t.duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_secs() as i64)
                            .unwrap_or(0);
                        
                        let size = metadata.len() as i64;
                        let is_dir = metadata.is_dir();
                        
                        // Check if we need to rescan this file - use block_in_place for DB
                        let needs_scan = block_in_place(|| {
                            let db = get_db().ok()?;
                            let db = db.as_ref()?;
                            db.get_scanned_file(&path_str).ok().flatten()
                        }).map(|cached| modified > cached.modified_time || size != cached.size)
                        .unwrap_or(true);
                        
                        if needs_scan || is_dir {
                            // Calculate hash for files > 1KB
                            let hash = if !is_dir && size > 1024 {
                                calculate_file_hash(&path).ok().map(|h| h)
                            } else {
                                None
                            };
                            
                            let scanned_file = ScannedFile {
                                path: path_str.clone(),
                                size,
                                modified_time: modified,
                                hash,
                                last_scan_time: Utc::now().timestamp(),
                                is_directory: is_dir,
                            };
                            
                            // Use block_in_place for DB save
                            let _ = block_in_place(|| {
                                let db = get_db().ok()?;
                                let db = db.as_ref()?;
                                db.save_scanned_file(&scanned_file).ok()
                            });
                        }
                        
                        // Add subdirectories to queue
                        if is_dir {
                            let mut state = SCAN_STATE.write().await;
                            state.folders_queue.push(path_str);
                        }
                        
                        // Increment counter
                        if !is_dir {
                            let mut state = SCAN_STATE.write().await;
                            state.files_processed += 1;
                        }
                    }
                }
            }
            
            // Save progress every 100 files
            if {
                let state = SCAN_STATE.read().await;
                state.files_processed % 100 == 0
            } {
                let state = SCAN_STATE.read().await;
                let queue_json = serde_json::to_string(&state.folders_queue)
                    .unwrap_or_else(|_| "[]".to_string());
                let session_id_clone = session_id.clone();
                let files_processed = state.files_processed;
                let total_files = state.total_files;
                drop(state);
                let _ = block_in_place(|| {
                    let db = get_db().ok()?;
                    let db = db.as_ref()?;
                    db.update_scan_progress(&session_id_clone, files_processed as i64, Some(total_files as i64), &queue_json).ok()
                });
            }
            
            // Emit progress every 500ms
            if {
                let state = SCAN_STATE.read().await;
                state.files_processed % 50 == 0
            } {
                let state = SCAN_STATE.read().await;
                let elapsed = (Utc::now().timestamp() - start_time) as u64;
                let progress = ScanProgress {
                    session_id: session_id.clone(),
                    files_processed: state.files_processed,
                    total_files: state.total_files,
                    current_path: state.current_path.clone(),
                    percentage: if state.total_files > 0 {
                        (state.files_processed as f64 / state.total_files as f64) * 100.0
                    } else { 0.0 },
                    is_paused: state.is_paused,
                    elapsed_secs: elapsed,
                };
                let _ = window_clone.emit("scan-progress", &progress);
            }
        }
        
        // Complete session
        {
            let state = SCAN_STATE.read().await;
            let status = if state.should_cancel { "cancelled" } else { "completed" };
            let session_id_clone = session_id.clone();
            drop(state);
            let _ = block_in_place(|| {
                let db = get_db().ok()?;
                let db = db.as_ref()?;
                db.complete_scan_session(&session_id_clone, status).ok()
            });
        }
        
        // Reset state
        {
            let mut state = SCAN_STATE.write().await;
            state.is_running = false;
            state.is_paused = false;
        }
        
        // Emit completion
        let _ = window_clone.emit("scan-completed", &session_id);
    });
    
    Ok(session_id)
}

#[tauri::command]
async fn pause_scan() -> Result<bool, String> {
    let mut state = SCAN_STATE.write().await;
    if state.is_running {
        state.is_paused = true;
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
async fn resume_scan() -> Result<bool, String> {
    let mut state = SCAN_STATE.write().await;
    if state.is_running && state.is_paused {
        state.is_paused = false;
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
async fn cancel_scan() -> Result<bool, String> {
    let mut state = SCAN_STATE.write().await;
    if state.is_running {
        state.should_cancel = true;
        state.is_paused = false;
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
async fn get_scan_progress() -> Result<Option<ScanProgress>, String> {
    let state = SCAN_STATE.read().await;
    
    if !state.is_running {
        return Ok(None);
    }
    
    let session_id = state.current_session_id.clone()
        .ok_or("No active session")?;
    
    Ok(Some(ScanProgress {
        session_id,
        files_processed: state.files_processed,
        total_files: state.total_files,
        current_path: state.current_path.clone(),
        percentage: if state.total_files > 0 {
            (state.files_processed as f64 / state.total_files as f64) * 100.0
        } else { 0.0 },
        is_paused: state.is_paused,
        elapsed_secs: 0, // TODO: track elapsed time
    }))
}

#[tauri::command]
async fn analyze_storage(path: String, _use_cache: bool) -> Result<StorageAnalysis, String> {
    let start_time = Utc::now().timestamp();
    
    let mut file_types: HashMap<String, (u32, u64)> = HashMap::new();
    let mut large_files: Vec<LargeFile> = Vec::new();
    let mut total_size = 0u64;
    let mut total_files = 0u32;
    
    fn scan_dir(dir: &Path, file_types: &mut HashMap<String, (u32, u64)>, large_files: &mut Vec<LargeFile>, total_size: &mut u64, total_files: &mut u32) -> Result<(), String> {
        let entries = fs::read_dir(dir).map_err(|e| e.to_string())?;
        
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            let metadata = entry.metadata().map_err(|e| e.to_string())?;
            
            if metadata.is_dir() {
                let _ = scan_dir(&path, file_types, large_files, total_size, total_files);
            } else {
                let size = metadata.len();
                let name = entry.file_name().to_string_lossy().to_string();
                let extension = path.extension()
                    .map(|e| e.to_string_lossy().to_string().to_lowercase())
                    .unwrap_or_else(|| "other".to_string());
                
                let category = match extension.as_str() {
                    "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" => "Images",
                    "mp4" | "avi" | "mkv" | "mov" | "wmv" => "Videos",
                    "mp3" | "wav" | "flac" | "aac" | "ogg" => "Audio",
                    "pdf" | "doc" | "docx" | "txt" | "xlsx" | "pptx" => "Documents",
                    "zip" | "rar" | "7z" | "tar" | "gz" => "Archives",
                    "js" | "ts" | "html" | "css" | "json" | "xml" | "py" | "java" | "cpp" | "c" | "rs" => "Code",
                    _ => "Other",
                };
                
                let entry = file_types.entry(category.to_string()).or_insert((0, 0));
                entry.0 += 1;
                entry.1 += size;
                
                *total_size += size;
                *total_files += 1;
                
                if size > 100 * 1024 * 1024 {
                    let file_type = match category {
                        "Images" => "image",
                        "Videos" => "video",
                        "Audio" => "audio",
                        "Documents" => "document",
                        "Archives" => "archive",
                        "Code" => "code",
                        _ => "other",
                    }.to_string();
                    
                    large_files.push(LargeFile {
                        name,
                        path: path.to_string_lossy().to_string(),
                        size,
                        file_type,
                    });
                }
            }
        }
        
        Ok(())
    }
    
    scan_dir(Path::new(&path), &mut file_types, &mut large_files, &mut total_size, &mut total_files)?;
    
    large_files.sort_by(|a, b| b.size.cmp(&a.size));
    
    let file_types_vec: Vec<FileTypeData> = file_types.iter().map(|(k, v)| {
        let color = match k.as_str() {
            "Images" => "bg-purple-500",
            "Videos" => "bg-red-500",
            "Documents" => "bg-blue-500",
            "Audio" => "bg-green-500",
            "Archives" => "bg-orange-500",
            "Code" => "bg-cyan-500",
            _ => "bg-gray-500",
        }.to_string();
        
        FileTypeData {
            file_type: k.clone(),
            count: v.0,
            size: v.1,
            color,
        }
    }).collect();
    
    // Find duplicates using cached hashes
    let duplicates: Vec<DuplicateGroup> = Vec::new();
    
    let end_time = Utc::now().timestamp();
    let duration = (end_time - start_time) as u64;
    
    Ok(StorageAnalysis {
        file_types: file_types_vec,
        large_files,
        duplicates,
        total_size,
        total_files,
        scan_duration_secs: duration,
    })
}

#[tauri::command]
async fn deep_scan_with_hashes(path: String, window: Window) -> Result<Vec<DuplicateGroup>, String> {
    let _start_time = Utc::now().timestamp();
    let mut hash_groups: HashMap<String, Vec<(String, u64)>> = HashMap::new();
    
    // Scan all files and calculate hashes
    for entry in WalkDir::new(&path).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            let path = entry.path();
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            
            // Skip small files
            if size < 1024 {
                continue;
            }
            
            if let Ok(hash) = calculate_file_hash(&path) {
                let path_str = path.to_string_lossy().to_string();
                hash_groups.entry(hash)
                    .or_insert_with(Vec::new)
                    .push((path_str, size));
            }
        }
    }
    
    // Build duplicate groups
    let duplicates: Vec<DuplicateGroup> = hash_groups
        .into_iter()
        .filter(|(_, files)| files.len() > 1)
        .map(|(hash, files)| {
            let total_size = files.iter().map(|(_, size)| size).sum::<u64>();
            let paths = files.into_iter().map(|(p, _)| p).collect();
            DuplicateGroup {
                hash,
                files: paths,
                total_size,
            }
        })
        .collect();
    
    let _ = window.emit("deep-scan-completed", &duplicates);
    
    Ok(duplicates)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DevTool {
    pub name: String,
    pub command: String,
    pub version: Option<String>,
    pub path: Option<String>,
    pub is_installed: bool,
    pub tool_type: String,
    pub detected_at: i64,
}

// Check if a command exists in PATH and get its version
fn check_tool(name: &str, version_args: &[&str]) -> Option<(String, String)> {
    use std::process::Command;
    
    // Try to find the executable in PATH
    let output = Command::new(name)
        .args(version_args)
        .output();
    
    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            
            // Some tools output version to stderr (like ssh)
            let version = if stdout.trim().is_empty() {
                stderr.lines().next().unwrap_or("").trim()
            } else {
                stdout.lines().next().unwrap_or("").trim()
            };
            
            if version.is_empty() {
                return None;
            }
            
            // Try to get the full path
            let which_output = if cfg!(target_os = "windows") {
                Command::new("where").arg(name).output()
            } else {
                Command::new("which").arg(name).output()
            };
            
            let path = match which_output {
                Ok(out) if out.status.success() => {
                    String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .next()
                        .map(|s| s.trim().to_string())
                }
                _ => None,
            };
            
            Some((version.to_string(), path.unwrap_or_else(|| name.to_string())))
        }
        _ => None,
    }
}

#[tauri::command]
async fn detect_libraries(_root_path: String, _window: Window, force_rescan: Option<bool>) -> Result<Vec<DevTool>, String> {
    use std::time::{SystemTime, UNIX_EPOCH};
    use std::sync::Mutex;
    use lazy_static::lazy_static;
    
    lazy_static! {
        static ref TOOLS_CACHE: Mutex<Option<(Vec<DevTool>, i64)>> = Mutex::new(None);
    }
    
    const CACHE_VALIDITY_SECONDS: i64 = 7 * 24 * 60 * 60; // 7 days
    
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    
    // Check if we have valid cached results
    if !force_rescan.unwrap_or(false) {
        if let Ok(cache) = TOOLS_CACHE.lock() {
            if let Some((tools, timestamp)) = cache.as_ref() {
                if now - timestamp < CACHE_VALIDITY_SECONDS {
                    println!("Returning cached tools ({} items)", tools.len());
                    return Ok(tools.clone());
                }
            }
        }
    }
    
    let mut tools = Vec::new();
    
    // Define ALL tools to check: (name, version_args, tool_type)
    let tools_to_check: Vec<(&str, Vec<&str>, &str)> = vec![
        // Languages & Runtimes
        ("python", vec!["--version"], "Language"),
        ("python3", vec!["--version"], "Language"),
        ("python2", vec!["--version"], "Language"),
        ("node", vec!["--version"], "Language"),
        ("nodejs", vec!["--version"], "Language"),
        ("ruby", vec!["--version"], "Language"),
        ("php", vec!["--version"], "Language"),
        ("go", vec!["version"], "Language"),
        ("golang", vec!["version"], "Language"),
        ("rustc", vec!["--version"], "Language"),
        ("java", vec!["--version"], "Language"),
        ("javac", vec!["--version"], "Language"),
        ("dotnet", vec!["--version"], "Language"),
        ("perl", vec!["--version"], "Language"),
        ("lua", vec!["--version"], "Language"),
        ("lua5.1", vec!["--version"], "Language"),
        ("lua5.2", vec!["--version"], "Language"),
        ("lua5.3", vec!["--version"], "Language"),
        ("lua5.4", vec!["--version"], "Language"),
        ("swift", vec!["--version"], "Language"),
        ("kotlin", vec!["-version"], "Language"),
        ("scala", vec!["--version"], "Language"),
        ("scalac", vec!["--version"], "Language"),
        ("rscript", vec!["--version"], "Language"),
        ("R", vec!["--version"], "Language"),
        ("julia", vec!["--version"], "Language"),
        ("elixir", vec!["--version"], "Language"),
        ("erl", vec!["+V"], "Language"),
        ("ghc", vec!["--version"], "Language"),
        ("cabal", vec!["--version"], "Language"),
        ("stack", vec!["--version"], "Language"),
        ("ocaml", vec!["--version"], "Language"),
        ("ocamlc", vec!["--version"], "Language"),
        ("dmd", vec!["--version"], "Language"),
        ("ldc2", vec!["--version"], "Language"),
        ("gdc", vec!["--version"], "Language"),
        ("nim", vec!["--version"], "Language"),
        ("nimble", vec!["--version"], "Language"),
        ("crystal", vec!["--version"], "Language"),
        ("v", vec!["--version"], "Language"),
        ("zig", vec!["--version"], "Language"),
        ("ponyc", vec!["--version"], "Language"),
        ("tclsh", vec!["--version"], "Language"),
        ("wish", vec!["--version"], "Language"),
        ("awk", vec!["--version"], "Language"),
        ("gawk", vec!["--version"], "Language"),
        ("mawk", vec!["--version"], "Language"),
        ("sed", vec!["--version"], "Language"),
        ("bash", vec!["--version"], "Language"),
        ("sh", vec!["--version"], "Language"),
        ("zsh", vec!["--version"], "Language"),
        ("fish", vec!["--version"], "Language"),
        ("powershell", vec!["--version"], "Language"),
        ("pwsh", vec!["--version"], "Language"),
        ("cmd", vec!["/c", "ver"], "Language"),
        
        // Compilers & Assemblers
        ("gcc", vec!["--version"], "Compiler"),
        ("g++", vec!["--version"], "Compiler"),
        ("gcc-9", vec!["--version"], "Compiler"),
        ("gcc-10", vec!["--version"], "Compiler"),
        ("gcc-11", vec!["--version"], "Compiler"),
        ("gcc-12", vec!["--version"], "Compiler"),
        ("clang", vec!["--version"], "Compiler"),
        ("clang++", vec!["--version"], "Compiler"),
        ("clang-12", vec!["--version"], "Compiler"),
        ("clang-13", vec!["--version"], "Compiler"),
        ("clang-14", vec!["--version"], "Compiler"),
        ("clang-15", vec!["--version"], "Compiler"),
        ("cl", vec!["--version"], "Compiler"),
        ("cl.exe", vec!["--version"], "Compiler"),
        ("tcc", vec!["--version"], "Compiler"),
        ("icc", vec!["--version"], "Compiler"),
        ("icpc", vec!["--version"], "Compiler"),
        ("nasm", vec!["--version"], "Assembler"),
        ("yasm", vec!["--version"], "Assembler"),
        ("as", vec!["--version"], "Assembler"),
        ("gas", vec!["--version"], "Assembler"),
        ("fasm", vec!["--version"], "Assembler"),
        ("ml", vec!["--version"], "Assembler"),
        ("ml64", vec!["--version"], "Assembler"),
        
        // Version Control
        ("git", vec!["--version"], "Version Control"),
        ("git-lfs", vec!["--version"], "Version Control"),
        ("svn", vec!["--version"], "Version Control"),
        ("subversion", vec!["--version"], "Version Control"),
        ("hg", vec!["--version"], "Version Control"),
        ("mercurial", vec!["--version"], "Version Control"),
        ("bzr", vec!["--version"], "Version Control"),
        ("bazar", vec!["--version"], "Version Control"),
        ("fossil", vec!["--version"], "Version Control"),
        ("darcs", vec!["--version"], "Version Control"),
        ("p4", vec!["--version"], "Version Control"),
        ("perforce", vec!["--version"], "Version Control"),
        ("cvs", vec!["--version"], "Version Control"),
        ("rcs", vec!["--version"], "Version Control"),
        ("tfs", vec!["--version"], "Version Control"),
        
        // Build Tools & Task Runners
        ("cargo", vec!["--version"], "Build Tool"),
        ("make", vec!["--version"], "Build Tool"),
        ("gmake", vec!["--version"], "Build Tool"),
        ("cmake", vec!["--version"], "Build Tool"),
        ("ccmake", vec!["--version"], "Build Tool"),
        ("ninja", vec!["--version"], "Build Tool"),
        ("gradle", vec!["--version"], "Build Tool"),
        ("gradlew", vec!["--version"], "Build Tool"),
        ("mvn", vec!["--version"], "Build Tool"),
        ("mvnw", vec!["--version"], "Build Tool"),
        ("ant", vec!["--version"], "Build Tool"),
        ("msbuild", vec!["--version"], "Build Tool"),
        ("xcodebuild", vec!["--version"], "Build Tool"),
        ("xcrun", vec!["--version"], "Build Tool"),
        ("scons", vec!["--version"], "Build Tool"),
        ("meson", vec!["--version"], "Build Tool"),
        ("bazel", vec!["--version"], "Build Tool"),
        ("buck", vec!["--version"], "Build Tool"),
        ("buck2", vec!["--version"], "Build Tool"),
        ("pants", vec!["--version"], "Build Tool"),
        ("please", vec!["--version"], "Build Tool"),
        ("tup", vec!["--version"], "Build Tool"),
        ("redo", vec!["--version"], "Build Tool"),
        ("waf", vec!["--version"], "Build Tool"),
        ("qmake", vec!["--version"], "Build Tool"),
        ("jom", vec!["--version"], "Build Tool"),
        ("emake", vec!["--version"], "Build Tool"),
        ("rake", vec!["--version"], "Build Tool"),
        ("gulp", vec!["--version"], "Build Tool"),
        ("grunt", vec!["--version"], "Build Tool"),
        ("broccoli", vec!["--version"], "Build Tool"),
        ("brunch", vec!["--version"], "Build Tool"),
        ("webpack", vec!["--version"], "Build Tool"),
        ("rollup", vec!["--version"], "Build Tool"),
        ("parcel", vec!["--version"], "Build Tool"),
        ("vite", vec!["--version"], "Build Tool"),
        ("esbuild", vec!["--version"], "Build Tool"),
        ("swc", vec!["--version"], "Build Tool"),
        ("turborepo", vec!["--version"], "Build Tool"),
        ("nx", vec!["--version"], "Build Tool"),
        ("lerna", vec!["--version"], "Build Tool"),
        ("changesets", vec!["--version"], "Build Tool"),
        
        // Package Managers
        ("npm", vec!["--version"], "Package Manager"),
        ("yarn", vec!["--version"], "Package Manager"),
        ("yarnpkg", vec!["--version"], "Package Manager"),
        ("pnpm", vec!["--version"], "Package Manager"),
        ("bun", vec!["--version"], "Package Manager"),
        ("pip", vec!["--version"], "Package Manager"),
        ("pip3", vec!["--version"], "Package Manager"),
        ("pip2", vec!["--version"], "Package Manager"),
        ("easy_install", vec!["--version"], "Package Manager"),
        ("gem", vec!["--version"], "Package Manager"),
        ("bundle", vec!["--version"], "Package Manager"),
        ("composer", vec!["--version"], "Package Manager"),
        ("pear", vec!["--version"], "Package Manager"),
        ("pecl", vec!["--version"], "Package Manager"),
        ("cargo", vec!["--version"], "Package Manager"),
        ("rustup", vec!["--version"], "Package Manager"),
        ("conan", vec!["--version"], "Package Manager"),
        ("vcpkg", vec!["--version"], "Package Manager"),
        ("nuget", vec!["--version"], "Package Manager"),
        ("choco", vec!["--version"], "Package Manager"),
        ("chocolatey", vec!["--version"], "Package Manager"),
        ("scoop", vec!["--version"], "Package Manager"),
        ("winget", vec!["--version"], "Package Manager"),
        ("brew", vec!["--version"], "Package Manager"),
        ("homebrew", vec!["--version"], "Package Manager"),
        ("apt", vec!["--version"], "Package Manager"),
        ("apt-get", vec!["--version"], "Package Manager"),
        ("yum", vec!["--version"], "Package Manager"),
        ("dnf", vec!["--version"], "Package Manager"),
        ("pacman", vec!["--version"], "Package Manager"),
        ("yay", vec!["--version"], "Package Manager"),
        ("paru", vec!["--version"], "Package Manager"),
        ("snap", vec!["--version"], "Package Manager"),
        ("flatpak", vec!["--version"], "Package Manager"),
        ("port", vec!["--version"], "Package Manager"),
        ("fink", vec!["--version"], "Package Manager"),
        ("nix-env", vec!["--version"], "Package Manager"),
        ("nix", vec!["--version"], "Package Manager"),
        ("guix", vec!["--version"], "Package Manager"),
        ("rpm", vec!["--version"], "Package Manager"),
        ("dpkg", vec!["--version"], "Package Manager"),
        ("apk", vec!["--version"], "Package Manager"),
        ("opkg", vec!["--version"], "Package Manager"),
        
        // Container & Virtualization
        ("docker", vec!["--version"], "Container"),
        ("docker-compose", vec!["--version"], "Container"),
        ("podman", vec!["--version"], "Container"),
        ("podman-compose", vec!["--version"], "Container"),
        ("buildah", vec!["--version"], "Container"),
        ("skopeo", vec!["--version"], "Container"),
        ("crictl", vec!["--version"], "Container"),
        ("containerd", vec!["--version"], "Container"),
        ("ctr", vec!["--version"], "Container"),
        ("runc", vec!["--version"], "Container"),
        ("kubectl", vec!["version", "--client"], "Container"),
        ("minikube", vec!["--version"], "Container"),
        ("kind", vec!["--version"], "Container"),
        ("k3s", vec!["--version"], "Container"),
        ("k3d", vec!["--version"], "Container"),
        ("helm", vec!["version"], "Container"),
        ("istioctl", vec!["--version"], "Container"),
        ("linkerd", vec!["--version"], "Container"),
        ("consul", vec!["--version"], "Container"),
        ("nomad", vec!["--version"], "Container"),
        ("vagrant", vec!["--version"], "Virtualization"),
        ("packer", vec!["--version"], "Virtualization"),
        ("virtualbox", vec!["--version"], "Virtualization"),
        ("vboxmanage", vec!["--version"], "Virtualization"),
        ("vmware", vec!["--version"], "Virtualization"),
        ("vmrun", vec!["--version"], "Virtualization"),
        ("qemu-system-x86_64", vec!["--version"], "Virtualization"),
        ("qemu-img", vec!["--version"], "Virtualization"),
        ("libvirt", vec!["--version"], "Virtualization"),
        ("virsh", vec!["--version"], "Virtualization"),
        ("multipass", vec!["--version"], "Virtualization"),
        ("lxc", vec!["--version"], "Container"),
        ("lxd", vec!["--version"], "Container"),
        ("incus", vec!["--version"], "Container"),
        ("systemd-nspawn", vec!["--version"], "Container"),
        
        // Infrastructure & IaC
        ("terraform", vec!["--version"], "Infrastructure"),
        ("pulumi", vec!["--version"], "Infrastructure"),
        ("cdktf", vec!["--version"], "Infrastructure"),
        ("cdk", vec!["--version"], "Infrastructure"),
        ("aws", vec!["--version"], "Infrastructure"),
        ("aws2", vec!["--version"], "Infrastructure"),
        ("gcloud", vec!["--version"], "Infrastructure"),
        ("gsutil", vec!["--version"], "Infrastructure"),
        ("az", vec!["--version"], "Infrastructure"),
        ("azure", vec!["--version"], "Infrastructure"),
        ("cf", vec!["--version"], "Infrastructure"),
        ("flyctl", vec!["--version"], "Infrastructure"),
        ("heroku", vec!["--version"], "Infrastructure"),
        ("vercel", vec!["--version"], "Infrastructure"),
        ("netlify", vec!["--version"], "Infrastructure"),
        ("serverless", vec!["--version"], "Infrastructure"),
        ("sls", vec!["--version"], "Infrastructure"),
        ("sam", vec!["--version"], "Infrastructure"),
        ("amplify", vec!["--version"], "Infrastructure"),
        ("firebase", vec!["--version"], "Infrastructure"),
        ("supabase", vec!["--version"], "Infrastructure"),
        ("hasura", vec!["--version"], "Infrastructure"),
        ("prisma", vec!["--version"], "Infrastructure"),
        ("ansible", vec!["--version"], "Infrastructure"),
        ("ansible-playbook", vec!["--version"], "Infrastructure"),
        ("chef", vec!["--version"], "Infrastructure"),
        ("puppet", vec!["--version"], "Infrastructure"),
        ("salt", vec!["--version"], "Infrastructure"),
        ("salt-call", vec!["--version"], "Infrastructure"),
        ("vagrant", vec!["--version"], "Infrastructure"),
        
        // Databases
        ("psql", vec!["--version"], "Database"),
        ("pg_dump", vec!["--version"], "Database"),
        ("pg_restore", vec!["--version"], "Database"),
        ("mysql", vec!["--version"], "Database"),
        ("mysqldump", vec!["--version"], "Database"),
        ("mariadb", vec!["--version"], "Database"),
        ("mongo", vec!["--version"], "Database"),
        ("mongod", vec!["--version"], "Database"),
        ("mongosh", vec!["--version"], "Database"),
        ("redis-cli", vec!["--version"], "Database"),
        ("redis-server", vec!["--version"], "Database"),
        ("sqlite3", vec!["--version"], "Database"),
        ("sqlite", vec!["--version"], "Database"),
        ("cockroach", vec!["--version"], "Database"),
        ("cockroachdb", vec!["--version"], "Database"),
        ("cqlsh", vec!["--version"], "Database"),
        ("cassandra", vec!["--version"], "Database"),
        ("neo4j", vec!["--version"], "Database"),
        ("cypher-shell", vec!["--version"], "Database"),
        ("influx", vec!["--version"], "Database"),
        ("influxd", vec!["--version"], "Database"),
        ("influxdb", vec!["--version"], "Database"),
        ("clickhouse-client", vec!["--version"], "Database"),
        ("clickhouse-server", vec!["--version"], "Database"),
        ("duckdb", vec!["--version"], "Database"),
        ("rqlite", vec!["--version"], "Database"),
        ("etcd", vec!["--version"], "Database"),
        ("etcdctl", vec!["--version"], "Database"),
        
        // Code Editors & IDEs
        ("code", vec!["--version"], "Editor"),
        ("code-insiders", vec!["--version"], "Editor"),
        ("codium", vec!["--version"], "Editor"),
        ("vim", vec!["--version"], "Editor"),
        ("nvim", vec!["--version"], "Editor"),
        ("neovim", vec!["--version"], "Editor"),
        ("emacs", vec!["--version"], "Editor"),
        ("nano", vec!["--version"], "Editor"),
        ("pico", vec!["--version"], "Editor"),
        ("micro", vec!["--version"], "Editor"),
        ("jed", vec!["--version"], "Editor"),
        ("joe", vec!["--version"], "Editor"),
        ("ed", vec!["--version"], "Editor"),
        ("ex", vec!["--version"], "Editor"),
        ("vi", vec!["--version"], "Editor"),
        ("subl", vec!["--version"], "Editor"),
        ("sublime_text", vec!["--version"], "Editor"),
        ("atom", vec!["--version"], "Editor"),
        ("notepad++", vec!["--version"], "Editor"),
        ("notepadpp", vec!["--version"], "Editor"),
        ("gedit", vec!["--version"], "Editor"),
        ("kate", vec!["--version"], "Editor"),
        ("kwrite", vec!["--version"], "Editor"),
        ("mousepad", vec!["--version"], "Editor"),
        ("leafpad", vec!["--version"], "Editor"),
        ("geany", vec!["--version"], "Editor"),
        ("xed", vec!["--version"], "Editor"),
        ("pluma", vec!["--version"], "Editor"),
        ("mate-calc", vec!["--version"], "Editor"),
        ("rubymine", vec!["--version"], "Editor"),
        ("pycharm", vec!["--version"], "Editor"),
        ("webstorm", vec!["--version"], "Editor"),
        ("phpstorm", vec!["--version"], "Editor"),
        ("intellij", vec!["--version"], "Editor"),
        ("clion", vec!["--version"], "Editor"),
        ("goland", vec!["--version"], "Editor"),
        ("rider", vec!["--version"], "Editor"),
        ("datagrip", vec!["--version"], "Editor"),
        ("appcode", vec!["--version"], "Editor"),
        ("fleet", vec!["--version"], "Editor"),
        ("eclipse", vec!["--version"], "Editor"),
        ("netbeans", vec!["--version"], "Editor"),
        ("android-studio", vec!["--version"], "Editor"),
        
        // Linters & Formatters
        ("eslint", vec!["--version"], "Linter"),
        ("prettier", vec!["--version"], "Formatter"),
        ("black", vec!["--version"], "Formatter"),
        ("flake8", vec!["--version"], "Linter"),
        ("pylint", vec!["--version"], "Linter"),
        ("mypy", vec!["--version"], "Linter"),
        ("bandit", vec!["--version"], "Linter"),
        ("pycodestyle", vec!["--version"], "Linter"),
        ("pydocstyle", vec!["--version"], "Linter"),
        ("autopep8", vec!["--version"], "Formatter"),
        ("yapf", vec!["--version"], "Formatter"),
        ("isort", vec!["--version"], "Formatter"),
        ("rubocop", vec!["--version"], "Linter"),
        ("rufo", vec!["--version"], "Formatter"),
        ("htmlhint", vec!["--version"], "Linter"),
        ("stylelint", vec!["--version"], "Linter"),
        ("sass-lint", vec!["--version"], "Linter"),
        ("tslint", vec!["--version"], "Linter"),
        ("tslint", vec!["--version"], "Linter"),
        ("markdownlint", vec!["--version"], "Linter"),
        ("mdl", vec!["--version"], "Linter"),
        ("vale", vec!["--version"], "Linter"),
        ("write-good", vec!["--version"], "Linter"),
        ("proselint", vec!["--version"], "Linter"),
        ("shellcheck", vec!["--version"], "Linter"),
        ("shfmt", vec!["--version"], "Formatter"),
        ("hadolint", vec!["--version"], "Linter"),
        ("dockerfilelint", vec!["--version"], "Linter"),
        ("tflint", vec!["--version"], "Linter"),
        ("cfn-lint", vec!["--version"], "Linter"),
        ("yamllint", vec!["--version"], "Linter"),
        ("ansible-lint", vec!["--version"], "Linter"),
        ("salt-lint", vec!["--version"], "Linter"),
        ("puppet-lint", vec!["--version"], "Linter"),
        ("foodcritic", vec!["--version"], "Linter"),
        ("cookstyle", vec!["--version"], "Linter"),
        ("cppcheck", vec!["--version"], "Linter"),
        ("cpplint", vec!["--version"], "Linter"),
        ("clang-tidy", vec!["--version"], "Linter"),
        ("clang-format", vec!["--version"], "Formatter"),
        ("astyle", vec!["--version"], "Formatter"),
        ("uncrustify", vec!["--version"], "Formatter"),
        ("rustfmt", vec!["--version"], "Formatter"),
        ("clippy", vec!["--version"], "Linter"),
        ("cargo-audit", vec!["--version"], "Security"),
        ("cargo-deny", vec!["--version"], "Security"),
        ("cargo-outdated", vec!["--version"], "Security"),
        ("cargo-tree", vec!["--version"], "Security"),
        ("cargo-bloat", vec!["--version"], "Analyzer"),
        ("cargo-geiger", vec!["--version"], "Security"),
        ("cargo-fuzz", vec!["--version"], "Security"),
        
        // Testing Tools
        ("jest", vec!["--version"], "Testing"),
        ("mocha", vec!["--version"], "Testing"),
        ("cypress", vec!["--version"], "Testing"),
        ("playwright", vec!["--version"], "Testing"),
        ("puppeteer", vec!["--version"], "Testing"),
        ("selenium", vec!["--version"], "Testing"),
        ("pytest", vec!["--version"], "Testing"),
        ("nose", vec!["--version"], "Testing"),
        ("unittest", vec!["--version"], "Testing"),
        ("tox", vec!["--version"], "Testing"),
        ("nox", vec!["--version"], "Testing"),
        ("rspec", vec!["--version"], "Testing"),
        ("minitest", vec!["--version"], "Testing"),
        ("phpunit", vec!["--version"], "Testing"),
        ("pest", vec!["--version"], "Testing"),
        ("codeception", vec!["--version"], "Testing"),
        ("behat", vec!["--version"], "Testing"),
        ("kahlan", vec!["--version"], "Testing"),
        ("atoum", vec!["--version"], "Testing"),
        ("phpspec", vec!["--version"], "Testing"),
        ("go-test", vec!["--version"], "Testing"),
        ("ginkgo", vec!["--version"], "Testing"),
        ("goconvey", vec!["--version"], "Testing"),
        ("cargo-test", vec!["--version"], "Testing"),
        ("cargo-bench", vec!["--version"], "Testing"),
        ("junit", vec!["--version"], "Testing"),
        ("testng", vec!["--version"], "Testing"),
        ("spock", vec!["--version"], "Testing"),
        ("kotlintest", vec!["--version"], "Testing"),
        ("spek", vec!["--version"], "Testing"),
        ("swift-test", vec!["--version"], "Testing"),
        ("xctest", vec!["--version"], "Testing"),
        ("quick", vec!["--version"], "Testing"),
        ("nimble", vec!["--version"], "Testing"),
        ("bats", vec!["--version"], "Testing"),
        ("shunit2", vec!["--version"], "Testing"),
        ("zunit", vec!["--version"], "Testing"),
        ("cram", vec!["--version"], "Testing"),
        ("avocado", vec!["--version"], "Testing"),
        ("pytest-testmon", vec!["--version"], "Testing"),
        ("pytest-xdist", vec!["--version"], "Testing"),
        ("pytest-cov", vec!["--version"], "Testing"),
        ("coverage", vec!["--version"], "Testing"),
        ("codecov", vec!["--version"], "Testing"),
        ("coveralls", vec!["--version"], "Testing"),
        
        // Documentation Tools
        ("doxygen", vec!["--version"], "Documentation"),
        ("sphinx", vec!["--version"], "Documentation"),
        ("mkdocs", vec!["--version"], "Documentation"),
        ("gitbook", vec!["--version"], "Documentation"),
        ("mdbook", vec!["--version"], "Documentation"),
        ("rustdoc", vec!["--version"], "Documentation"),
        ("godoc", vec!["--version"], "Documentation"),
        ("javadoc", vec!["--version"], "Documentation"),
        ("pdoc", vec!["--version"], "Documentation"),
        ("pdoc3", vec!["--version"], "Documentation"),
        ("pydoctor", vec!["--version"], "Documentation"),
        ("phpdocumentor", vec!["--version"], "Documentation"),
        ("apigen", vec!["--version"], "Documentation"),
        ("sami", vec!["--version"], "Documentation"),
        ("yard", vec!["--version"], "Documentation"),
        ("rdoc", vec!["--version"], "Documentation"),
        ("jsdoc", vec!["--version"], "Documentation"),
        ("esdoc", vec!["--version"], "Documentation"),
        ("documentation", vec!["--version"], "Documentation"),
        ("typedoc", vec!["--version"], "Documentation"),
        ("compodoc", vec!["--version"], "Documentation"),
        ("storybook", vec!["--version"], "Documentation"),
        ("styleguidist", vec!["--version"], "Documentation"),
        ("docz", vec!["--version"], "Documentation"),
        ("docusaurus", vec!["--version"], "Documentation"),
        ("vuepress", vec!["--version"], "Documentation"),
        ("gitbook", vec!["--version"], "Documentation"),
        ("honkit", vec!["--version"], "Documentation"),
        ("hugo", vec!["--version"], "Documentation"),
        ("jekyll", vec!["--version"], "Documentation"),
        ("gatsby", vec!["--version"], "Documentation"),
        ("next", vec!["--version"], "Documentation"),
        ("nuxt", vec!["--version"], "Documentation"),
        
        // Network & Security Tools
        ("curl", vec!["--version"], "Network Tool"),
        ("wget", vec!["--version"], "Network Tool"),
        ("httpie", vec!["--version"], "Network Tool"),
        ("postman", vec!["--version"], "Network Tool"),
        ("newman", vec!["--version"], "Network Tool"),
        ("insomnia", vec!["--version"], "Network Tool"),
        ("hoppscotch", vec!["--version"], "Network Tool"),
        ("grpcurl", vec!["--version"], "Network Tool"),
        (" Evans", vec!["--version"], "Network Tool"),
        ("buf", vec!["--version"], "Network Tool"),
        ("protoc", vec!["--version"], "Network Tool"),
        ("grpc_cli", vec!["--version"], "Network Tool"),
        ("tcpdump", vec!["--version"], "Network Tool"),
        ("wireshark", vec!["--version"], "Network Tool"),
        ("tshark", vec!["--version"], "Network Tool"),
        ("nmap", vec!["--version"], "Network Tool"),
        ("nc", vec!["--version"], "Network Tool"),
        ("netcat", vec!["--version"], "Network Tool"),
        ("socat", vec!["--version"], "Network Tool"),
        ("ncat", vec!["--version"], "Network Tool"),
        ("iperf", vec!["--version"], "Network Tool"),
        ("iperf3", vec!["--version"], "Network Tool"),
        ("siege", vec!["--version"], "Network Tool"),
        ("ab", vec!["--version"], "Network Tool"),
        ("wrk", vec!["--version"], "Network Tool"),
        ("wrk2", vec!["--version"], "Network Tool"),
        ("hey", vec!["--version"], "Network Tool"),
        ("vegeta", vec!["--version"], "Network Tool"),
        ("ghz", vec!["--version"], "Network Tool"),
        ("k6", vec!["--version"], "Network Tool"),
        ("artillery", vec!["--version"], "Network Tool"),
        ("locust", vec!["--version"], "Network Tool"),
        ("jmeter", vec!["--version"], "Network Tool"),
        ("goreplay", vec!["--version"], "Network Tool"),
        ("mitmproxy", vec!["--version"], "Network Tool"),
        ("charles", vec!["--version"], "Network Tool"),
        ("fiddler", vec!["--version"], "Network Tool"),
        ("burp", vec!["--version"], "Network Tool"),
        ("owasp-zap", vec!["--version"], "Network Tool"),
        ("nikto", vec!["--version"], "Network Tool"),
        ("dirb", vec!["--version"], "Network Tool"),
        ("gobuster", vec!["--version"], "Network Tool"),
        ("ffuf", vec!["--version"], "Network Tool"),
        ("wfuzz", vec!["--version"], "Network Tool"),
        ("sqlmap", vec!["--version"], "Network Tool"),
        ("metasploit", vec!["--version"], "Network Tool"),
        ("beef", vec!["--version"], "Network Tool"),
        ("aircrack-ng", vec!["--version"], "Network Tool"),
        ("wifite", vec!["--version"], "Network Tool"),
        ("reaver", vec!["--version"], "Network Tool"),
        ("hashcat", vec!["--version"], "Network Tool"),
        ("john", vec!["--version"], "Network Tool"),
        ("hydra", vec!["--version"], "Network Tool"),
        
        // Security Tools
        ("ssh", vec!["-V"], "Security Tool"),
        ("ssh-keygen", vec!["--version"], "Security Tool"),
        ("ssh-agent", vec!["--version"], "Security Tool"),
        ("ssh-add", vec!["--version"], "Security Tool"),
        ("scp", vec!["--version"], "Security Tool"),
        ("sftp", vec!["--version"], "Security Tool"),
        ("rsync", vec!["--version"], "Security Tool"),
        ("openssl", vec!["version"], "Security Tool"),
        ("certbot", vec!["--version"], "Security Tool"),
        ("letsencrypt", vec!["--version"], "Security Tool"),
        ("gpg", vec!["--version"], "Security Tool"),
        ("gpg2", vec!["--version"], "Security Tool"),
        ("pgp", vec!["--version"], "Security Tool"),
        ("pass", vec!["--version"], "Security Tool"),
        ("keepassxc-cli", vec!["--version"], "Security Tool"),
        ("bitwarden", vec!["--version"], "Security Tool"),
        ("bw", vec!["--version"], "Security Tool"),
        ("1password", vec!["--version"], "Security Tool"),
        ("op", vec!["--version"], "Security Tool"),
        ("lastpass", vec!["--version"], "Security Tool"),
        ("lpass", vec!["--version"], "Security Tool"),
        ("vault", vec!["--version"], "Security Tool"),
        ("hashicorp-vault", vec!["--version"], "Security Tool"),
        ("sops", vec!["--version"], "Security Tool"),
        ("age", vec!["--version"], "Security Tool"),
        ("age-keygen", vec!["--version"], "Security Tool"),
        ("minisign", vec!["--version"], "Security Tool"),
        ("signify", vec!["--version"], "Security Tool"),
        ("cosign", vec!["--version"], "Security Tool"),
        ("notation", vec!["--version"], "Security Tool"),
        ("slsa-verifier", vec!["--version"], "Security Tool"),
        ("syft", vec!["--version"], "Security Tool"),
        ("grype", vec!["--version"], "Security Tool"),
        ("trivy", vec!["--version"], "Security Tool"),
        ("snyk", vec!["--version"], "Security Tool"),
        ("snyk-to-html", vec!["--version"], "Security Tool"),
        ("brakeman", vec!["--version"], "Security Tool"),
        ("bundler-audit", vec!["--version"], "Security Tool"),
        ("ruby-audit", vec!["--version"], "Security Tool"),
        ("gemnasium", vec!["--version"], "Security Tool"),
        ("safety", vec!["--version"], "Security Tool"),
        ("pip-audit", vec!["--version"], "Security Tool"),
        ("jake", vec!["--version"], "Security Tool"),
        ("ossaudit", vec!["--version"], "Security Tool"),
        ("npm-audit", vec!["--version"], "Security Tool"),
        ("yarn-audit", vec!["--version"], "Security Tool"),
        ("pnpm-audit", vec!["--version"], "Security Tool"),
        ("auditjs", vec!["--version"], "Security Tool"),
        ("retire", vec!["--version"], "Security Tool"),
        ("node-security", vec!["--version"], "Security Tool"),
        ("better-npm-audit", vec!["--version"], "Security Tool"),
        ("yarn-deduplicate", vec!["--version"], "Security Tool"),
        ("npm-check-updates", vec!["--version"], "Security Tool"),
        ("npm-outdated", vec!["--version"], "Security Tool"),
        
        // Data Processing Tools
        ("jq", vec!["--version"], "JSON Tool"),
        ("yq", vec!["--version"], "YAML Tool"),
        ("xq", vec!["--version"], "XML Tool"),
        ("fx", vec!["--version"], "JSON Tool"),
        ("jid", vec!["--version"], "JSON Tool"),
        ("jj", vec!["--version"], "JSON Tool"),
        ("json_pp", vec!["--version"], "JSON Tool"),
        ("json_xs", vec!["--version"], "JSON Tool"),
        ("jo", vec!["--version"], "JSON Tool"),
        ("gron", vec!["--version"], "JSON Tool"),
        ("jc", vec!["--version"], "JSON Tool"),
        ("csvkit", vec!["--version"], "CSV Tool"),
        ("csvcut", vec!["--version"], "CSV Tool"),
        ("csvgrep", vec!["--version"], "CSV Tool"),
        ("csvjson", vec!["--version"], "CSV Tool"),
        ("csvsql", vec!["--version"], "CSV Tool"),
        ("csvstat", vec!["--version"], "CSV Tool"),
        ("in2csv", vec!["--version"], "CSV Tool"),
        ("sql2csv", vec!["--version"], "CSV Tool"),
        ("q", vec!["--version"], "Data Tool"),
        ("textql", vec!["--version"], "Data Tool"),
        ("octosql", vec!["--version"], "Data Tool"),
        ("dsq", vec!["--version"], "Data Tool"),
        ("xsv", vec!["--version"], "CSV Tool"),
        ("mlr", vec!["--version"], "Data Tool"),
        ("miller", vec!["--version"], "Data Tool"),
        ("awk", vec!["--version"], "Data Tool"),
        ("gawk", vec!["--version"], "Data Tool"),
        ("mawk", vec!["--version"], "Data Tool"),
        ("sed", vec!["--version"], "Data Tool"),
        ("grep", vec!["--version"], "Data Tool"),
        ("egrep", vec!["--version"], "Data Tool"),
        ("fgrep", vec!["--version"], "Data Tool"),
        ("ripgrep", vec!["--version"], "Data Tool"),
        ("rg", vec!["--version"], "Data Tool"),
        ("ag", vec!["--version"], "Data Tool"),
        ("silver-searcher", vec!["--version"], "Data Tool"),
        ("pt", vec!["--version"], "Data Tool"),
        (" platinum-searcher", vec!["--version"], "Data Tool"),
        ("fd", vec!["--version"], "Data Tool"),
        ("fdfind", vec!["--version"], "Data Tool"),
        ("fzf", vec!["--version"], "Data Tool"),
        ("peco", vec!["--version"], "Data Tool"),
        ("percol", vec!["--version"], "Data Tool"),
        ("sk", vec!["--version"], "Data Tool"),
        ("skim", vec!["--version"], "Data Tool"),
        ("find", vec!["--version"], "Data Tool"),
        ("locate", vec!["--version"], "Data Tool"),
        ("updatedb", vec!["--version"], "Data Tool"),
        ("tree", vec!["--version"], "Data Tool"),
        ("tre", vec!["--version"], "Data Tool"),
        ("broot", vec!["--version"], "Data Tool"),
        ("nnn", vec!["--version"], "Data Tool"),
        ("ranger", vec!["--version"], "Data Tool"),
        ("lf", vec!["--version"], "Data Tool"),
        ("vifm", vec!["--version"], "Data Tool"),
        ("mc", vec!["--version"], "Data Tool"),
        ("midnight-commander", vec!["--version"], "Data Tool"),
        
        // Media Tools
        ("ffmpeg", vec!["--version"], "Media Tool"),
        ("ffprobe", vec!["--version"], "Media Tool"),
        ("ffplay", vec!["--version"], "Media Tool"),
        ("imagemagick", vec!["--version"], "Media Tool"),
        ("convert", vec!["--version"], "Media Tool"),
        ("identify", vec!["--version"], "Media Tool"),
        ("mogrify", vec!["--version"], "Media Tool"),
        ("composite", vec!["--version"], "Media Tool"),
        ("montage", vec!["--version"], "Media Tool"),
        ("stream", vec!["--version"], "Media Tool"),
        ("display", vec!["--version"], "Media Tool"),
        ("animate", vec!["--version"], "Media Tool"),
        ("import", vec!["--version"], "Media Tool"),
        ("conjure", vec!["--version"], "Media Tool"),
        ("gm", vec!["--version"], "Media Tool"),
        ("graphicsmagick", vec!["--version"], "Media Tool"),
        ("vips", vec!["--version"], "Media Tool"),
        ("vipsthumbnail", vec!["--version"], "Media Tool"),
        ("pillow", vec!["--version"], "Media Tool"),
        ("opencv", vec!["--version"], "Media Tool"),
        ("exiftool", vec!["--version"], "Media Tool"),
        ("exiv2", vec!["--version"], "Media Tool"),
        ("mediainfo", vec!["--version"], "Media Tool"),
        ("pdfinfo", vec!["--version"], "Media Tool"),
        ("pdftotext", vec!["--version"], "Media Tool"),
        ("pdftoppm", vec!["--version"], "Media Tool"),
        ("pdftocairo", vec!["--version"], "Media Tool"),
        ("pdfimages", vec!["--version"], "Media Tool"),
        ("mutool", vec!["--version"], "Media Tool"),
        ("qpdf", vec!["--version"], "Media Tool"),
        ("img2pdf", vec!["--version"], "Media Tool"),
        ("pdf2svg", vec!["--version"], "Media Tool"),
        ("pdf2ps", vec!["--version"], "Media Tool"),
        ("ps2pdf", vec!["--version"], "Media Tool"),
        ("enscript", vec!["--version"], "Media Tool"),
        ("ps2ascii", vec!["--version"], "Media Tool"),
        
        // Monitoring & Logging
        ("htop", vec!["--version"], "Monitoring"),
        ("btop", vec!["--version"], "Monitoring"),
        ("gtop", vec!["--version"], "Monitoring"),
        ("vtop", vec!["--version"], "Monitoring"),
        ("gotop", vec!["--version"], "Monitoring"),
        ("ytop", vec!["--version"], "Monitoring"),
        ("bashtop", vec!["--version"], "Monitoring"),
        ("glances", vec!["--version"], "Monitoring"),
        ("dstat", vec!["--version"], "Monitoring"),
        ("vmstat", vec!["--version"], "Monitoring"),
        ("iostat", vec!["--version"], "Monitoring"),
        ("mpstat", vec!["--version"], "Monitoring"),
        ("pidstat", vec!["--version"], "Monitoring"),
        ("sar", vec!["--version"], "Monitoring"),
        ("iotop", vec!["--version"], "Monitoring"),
        ("iftop", vec!["--version"], "Monitoring"),
        ("nethogs", vec!["--version"], "Monitoring"),
        ("slurm", vec!["--version"], "Monitoring"),
        ("s-tui", vec!["--version"], "Monitoring"),
        ("stress", vec!["--version"], "Monitoring"),
        ("stress-ng", vec!["--version"], "Monitoring"),
        ("sysbench", vec!["--version"], "Monitoring"),
        ("phoronix-test-suite", vec!["--version"], "Monitoring"),
        ("unigine", vec!["--version"], "Monitoring"),
        ("geekbench", vec!["--version"], "Monitoring"),
        ("prometheus", vec!["--version"], "Monitoring"),
        ("promtool", vec!["--version"], "Monitoring"),
        ("alertmanager", vec!["--version"], "Monitoring"),
        ("grafana-cli", vec!["--version"], "Monitoring"),
        ("grafana-server", vec!["--version"], "Monitoring"),
        ("loki", vec!["--version"], "Monitoring"),
        ("logcli", vec!["--version"], "Monitoring"),
        ("promtail", vec!["--version"], "Monitoring"),
        ("vector", vec!["--version"], "Monitoring"),
        ("fluent-bit", vec!["--version"], "Monitoring"),
        ("fluentd", vec!["--version"], "Monitoring"),
        ("telegraf", vec!["--version"], "Monitoring"),
        ("influxd", vec!["--version"], "Monitoring"),
        ("influx", vec!["--version"], "Monitoring"),
        ("chronograf", vec!["--version"], "Monitoring"),
        ("kapacitor", vec!["--version"], "Monitoring"),
        ("statsd", vec!["--version"], "Monitoring"),
        ("graphite", vec!["--version"], "Monitoring"),
        ("carbon-cache", vec!["--version"], "Monitoring"),
        ("carbon-relay", vec!["--version"], "Monitoring"),
        ("collectd", vec!["--version"], "Monitoring"),
        ("collectl", vec!["--version"], "Monitoring"),
        ("netdata", vec!["--version"], "Monitoring"),
        ("newrelic", vec!["--version"], "Monitoring"),
        ("datadog-agent", vec!["--version"], "Monitoring"),
        
        // GitHub & Collaboration
        ("gh", vec!["--version"], "GitHub Tool"),
        ("hub", vec!["--version"], "GitHub Tool"),
        ("glab", vec!["--version"], "GitLab Tool"),
        ("lab", vec!["--version"], "GitLab Tool"),
        ("gitea", vec!["--version"], "Git Tool"),
        ("tea", vec!["--version"], "Gitea Tool"),
        ("bitbucket", vec!["--version"], "Git Tool"),
        ("jira", vec!["--version"], "Project Tool"),
        ("jira-cli", vec!["--version"], "Project Tool"),
        ("trello", vec!["--version"], "Project Tool"),
        ("asana", vec!["--version"], "Project Tool"),
        ("linear", vec!["--version"], "Project Tool"),
        ("notion", vec!["--version"], "Project Tool"),
        ("confluence", vec!["--version"], "Project Tool"),
        ("slack", vec!["--version"], "Communication"),
        ("discord", vec!["--version"], "Communication"),
        ("teams", vec!["--version"], "Communication"),
        ("zoom", vec!["--version"], "Communication"),
        ("meet", vec!["--version"], "Communication"),
        
        // AI & ML Tools
        ("python", vec!["--version"], "ML Framework"),
        ("jupyter", vec!["--version"], "ML Framework"),
        ("jupyter-notebook", vec!["--version"], "ML Framework"),
        ("jupyter-lab", vec!["--version"], "ML Framework"),
        ("ipython", vec!["--version"], "ML Framework"),
        ("pip", vec!["--version"], "ML Framework"),
        ("conda", vec!["--version"], "ML Framework"),
        ("mamba", vec!["--version"], "ML Framework"),
        ("anaconda", vec!["--version"], "ML Framework"),
        ("miniconda", vec!["--version"], "ML Framework"),
        ("poetry", vec!["--version"], "ML Framework"),
        ("pipenv", vec!["--version"], "ML Framework"),
        ("virtualenv", vec!["--version"], "ML Framework"),
        ("venv", vec!["--version"], "ML Framework"),
        ("pyenv", vec!["--version"], "ML Framework"),
        ("pipx", vec!["--version"], "ML Framework"),
        ("hatch", vec!["--version"], "ML Framework"),
        ("pdm", vec!["--version"], "ML Framework"),
        ("flit", vec!["--version"], "ML Framework"),
        ("setuptools", vec!["--version"], "ML Framework"),
        ("wheel", vec!["--version"], "ML Framework"),
        ("twine", vec!["--version"], "ML Framework"),
        ("keyring", vec!["--version"], "ML Framework"),
        ("tensorboard", vec!["--version"], "ML Framework"),
        ("mlflow", vec!["--version"], "ML Framework"),
        ("kubeflow", vec!["--version"], "ML Framework"),
        ("dvc", vec!["--version"], "ML Framework"),
        ("cml", vec!["--version"], "ML Framework"),
        ("guild", vec!["--version"], "ML Framework"),
        ("sacred", vec!["--version"], "ML Framework"),
        ("wandb", vec!["--version"], "ML Framework"),
        ("comet", vec!["--version"], "ML Framework"),
        ("neptune", vec!["--version"], "ML Framework"),
        ("clearml", vec!["--version"], "ML Framework"),
        ("polyaxon", vec!["--version"], "ML Framework"),
        ("sigopt", vec!["--version"], "ML Framework"),
        ("ray", vec!["--version"], "ML Framework"),
        ("rllib", vec!["--version"], "ML Framework"),
        ("tune", vec!["--version"], "ML Framework"),
        ("train", vec!["--version"], "ML Framework"),
        ("serve", vec!["--version"], "ML Framework"),
        ("skypilot", vec!["--version"], "ML Framework"),
        ("coiled", vec!["--version"], "ML Framework"),
        ("modal", vec!["--version"], "ML Framework"),
        ("banana", vec!["--version"], "ML Framework"),
        ("replicate", vec!["--version"], "ML Framework"),
        ("baseten", vec!["--version"], "ML Framework"),
        ("huggingface", vec!["--version"], "ML Framework"),
        ("transformers", vec!["--version"], "ML Framework"),
        ("datasets", vec!["--version"], "ML Framework"),
        ("accelerate", vec!["--version"], "ML Framework"),
        ("diffusers", vec!["--version"], "ML Framework"),
        ("peft", vec!["--version"], "ML Framework"),
        ("trl", vec!["--version"], "ML Framework"),
        ("bitsandbytes", vec!["--version"], "ML Framework"),
        ("optimum", vec!["--version"], "ML Framework"),
        ("onnx", vec!["--version"], "ML Framework"),
        ("onnxruntime", vec!["--version"], "ML Framework"),
        ("openvino", vec!["--version"], "ML Framework"),
        ("tensorflow", vec!["--version"], "ML Framework"),
        ("tfjs", vec!["--version"], "ML Framework"),
        ("tflite", vec!["--version"], "ML Framework"),
        ("keras", vec!["--version"], "ML Framework"),
        ("pytorch", vec!["--version"], "ML Framework"),
        ("torch", vec!["--version"], "ML Framework"),
        ("torchvision", vec!["--version"], "ML Framework"),
        ("torchaudio", vec!["--version"], "ML Framework"),
        ("torchtext", vec!["--version"], "ML Framework"),
        ("torchdata", vec!["--version"], "ML Framework"),
        ("jax", vec!["--version"], "ML Framework"),
        ("flax", vec!["--version"], "ML Framework"),
        ("optax", vec!["--version"], "ML Framework"),
        ("haiku", vec!["--version"], "ML Framework"),
        ("dm-haiku", vec!["--version"], "ML Framework"),
        ("trax", vec!["--version"], "ML Framework"),
        ("t5x", vec!["--version"], "ML Framework"),
        ("paxml", vec!["--version"], "ML Framework"),
        ("praxis", vec!["--version"], "ML Framework"),
        ("lingvo", vec!["--version"], "ML Framework"),
        ("scikit-learn", vec!["--version"], "ML Framework"),
        ("sklearn", vec!["--version"], "ML Framework"),
        ("xgboost", vec!["--version"], "ML Framework"),
        ("lightgbm", vec!["--version"], "ML Framework"),
        ("catboost", vec!["--version"], "ML Framework"),
        ("pytorch-lightning", vec!["--version"], "ML Framework"),
        ("lightning", vec!["--version"], "ML Framework"),
        ("fastai", vec!["--version"], "ML Framework"),
        ("catalyst", vec!["--version"], "ML Framework"),
        ("ignite", vec!["--version"], "ML Framework"),
        ("skorch", vec!["--version"], "ML Framework"),
        ("stable-baselines3", vec!["--version"], "ML Framework"),
        ("sb3", vec!["--version"], "ML Framework"),
        ("rllib", vec!["--version"], "ML Framework"),
        ("tianshou", vec!["--version"], "ML Framework"),
        ("acme", vec!["--version"], "ML Framework"),
        ("dopamine", vec!["--version"], "ML Framework"),
        ("dlr", vec!["--version"], "ML Framework"),
        ("detectron2", vec!["--version"], "ML Framework"),
        ("mmdetection", vec!["--version"], "ML Framework"),
        ("mmsegmentation", vec!["--version"], "ML Framework"),
        ("mmocr", vec!["--version"], "ML Framework"),
        ("mmpose", vec!["--version"], "ML Framework"),
        ("mmaction2", vec!["--version"], "ML Framework"),
        ("mmtracking", vec!["--version"], "ML Framework"),
        ("mmclassification", vec!["--version"], "ML Framework"),
        ("mmselfsup", vec!["--version"], "ML Framework"),
        ("mmfewshot", vec!["--version"], "ML Framework"),
        ("mmgen", vec!["--version"], "ML Framework"),
        ("mmcv", vec!["--version"], "ML Framework"),
        ("timm", vec!["--version"], "ML Framework"),
        ("timm", vec!["--version"], "ML Framework"),
        ("albumentations", vec!["--version"], "ML Framework"),
        ("kornia", vec!["--version"], "ML Framework"),
        ("opencv-python", vec!["--version"], "ML Framework"),
        ("opencv", vec!["--version"], "ML Framework"),
        ("pillow", vec!["--version"], "ML Framework"),
        ("pil", vec!["--version"], "ML Framework"),
        ("imageio", vec!["--version"], "ML Framework"),
        ("scikit-image", vec!["--version"], "ML Framework"),
        ("skimage", vec!["--version"], "ML Framework"),
        ("mahotas", vec!["--version"], "ML Framework"),
        ("simpleitk", vec!["--version"], "ML Framework"),
        ("itk", vec!["--version"], "ML Framework"),
        ("nibabel", vec!["--version"], "ML Framework"),
        ("nilearn", vec!["--version"], "ML Framework"),
        ("dipy", vec!["--version"], "ML Framework"),
        ("antspy", vec!["--version"], "ML Framework"),
        ("medpy", vec!["--version"], "ML Framework"),
        ("pydicom", vec!["--version"], "ML Framework"),
        ("deid", vec!["--version"], "ML Framework"),
        ("highdicom", vec!["--version"], "ML Framework"),
        ("dicomsdl", vec!["--version"], "ML Framework"),
        ("pylibjpeg", vec!["--version"], "ML Framework"),
        ("openjpeg", vec!["--version"], "ML Framework"),
        ("gdcm", vec!["--version"], "ML Framework"),
        ("dcmtk", vec!["--version"], "ML Framework"),
        ("plastimatch", vec!["--version"], "ML Framework"),
        ("c3d", vec!["--version"], "ML Framework"),
        ("convert3d", vec!["--version"], "ML Framework"),
        ("fsl", vec!["--version"], "ML Framework"),
        ("freesurfer", vec!["--version"], "ML Framework"),
        ("spm", vec!["--version"], "ML Framework"),
        ("afni", vec!["--version"], "ML Framework"),
        ("ants", vec!["--version"], "ML Framework"),
        ("slicer", vec!["--version"], "ML Framework"),
        ("3dslicer", vec!["--version"], "ML Framework"),
        ("mitk", vec!["--version"], "ML Framework"),
        ("v3d", vec!["--version"], "ML Framework"),
        ("vaa3d", vec!["--version"], "ML Framework"),
        ("bigneuron", vec!["--version"], "ML Framework"),
        ("nat", vec!["--version"], "ML Framework"),
        ("neuprint", vec!["--version"], "ML Framework"),
        ("navis", vec!["--version"], "ML Framework"),
        ("flyem", vec!["--version"], "ML Framework"),
        ("neuromancer", vec!["--version"], "ML Framework"),
        ("salk", vec!["--version"], "ML Framework"),
        ("microns", vec!["--version"], "ML Framework"),
        ("iarpa", vec!["--version"], "ML Framework"),
        ("braincog", vec!["--version"], "ML Framework"),
        ("spaun", vec!["--version"], "ML Framework"),
        ("nengo", vec!["--version"], "ML Framework"),
        ("brian2", vec!["--version"], "ML Framework"),
        ("neuron", vec!["--version"], "ML Framework"),
        ("nest", vec!["--version"], "ML Framework"),
        ("arbor", vec!["--version"], "ML Framework"),
        ("bmtk", vec!["--version"], "ML Framework"),
        ("allensdk", vec!["--version"], "ML Framework"),
        ("bluepysnap", vec!["--version"], "ML Framework"),
        ("circuitexplorer", vec!["--version"], "ML Framework"),
        ("brion", vec!["--version"], "ML Framework"),
        ("bbpsdk", vec!["--version"], "ML Framework"),
        ("voxelyze", vec!["--version"], "ML Framework"),
        ("morphos", vec!["--version"], "ML Framework"),
        ("morphapi", vec!["--version"], "ML Framework"),
        ("neurom", vec!["--version"], "ML Framework"),
        ("pyneuroml", vec!["--version"], "ML Framework"),
        ("libneuroml", vec!["--version"], "ML Framework"),
        ("netpyne", vec!["--version"], "ML Framework"),
        ("moose", vec!["--version"], "ML Framework"),
        ("mcell", vec!["--version"], "ML Framework"),
        ("smoldyn", vec!["--version"], "ML Framework"),
        ("e-cell", vec!["--version"], "ML Framework"),
        ("copasi", vec!["--version"], "ML Framework"),
        ("tellurium", vec!["--version"], "ML Framework"),
        ("roadrunner", vec!["--version"], "ML Framework"),
        ("antimony", vec!["--version"], "ML Framework"),
        ("phrasedml", vec!["--version"], "ML Framework"),
        ("sbml", vec!["--version"], "ML Framework"),
        ("libsbml", vec!["--version"], "ML Framework"),
        ("sbgn", vec!["--version"], "ML Framework"),
        ("celldesigner", vec!["--version"], "ML Framework"),
        ("cytoscape", vec!["--version"], "ML Framework"),
        ("igraph", vec!["--version"], "ML Framework"),
        ("networkx", vec!["--version"], "ML Framework"),
        ("graph-tool", vec!["--version"], "ML Framework"),
        ("snap", vec!["--version"], "ML Framework"),
        ("snap-python", vec!["--version"], "ML Framework"),
        ("katana", vec!["--version"], "ML Framework"),
        ("gunrock", vec!["--version"], "ML Framework"),
        ("cugraph", vec!["--version"], "ML Framework"),
        ("cudf", vec!["--version"], "ML Framework"),
        ("cuml", vec!["--version"], "ML Framework"),
        ("cuspatial", vec!["--version"], "ML Framework"),
        ("cuxfilter", vec!["--version"], "ML Framework"),
        ("clx", vec!["--version"], "ML Framework"),
        ("rapids", vec!["--version"], "ML Framework"),
        ("dask", vec!["--version"], "ML Framework"),
        ("dask-ml", vec!["--version"], "ML Framework"),
        ("distributed", vec!["--version"], "ML Framework"),
        ("coiled", vec!["--version"], "ML Framework"),
        ("anyscale", vec!["--version"], "ML Framework"),
        ("ray", vec!["--version"], "ML Framework"),
        ("modin", vec!["--version"], "ML Framework"),
        ("pandas", vec!["--version"], "ML Framework"),
        ("polars", vec!["--version"], "ML Framework"),
        ("vaex", vec!["--version"], "ML Framework"),
        ("datatable", vec!["--version"], "ML Framework"),
        ("pyarrow", vec!["--version"], "ML Framework"),
        ("feather", vec!["--version"], "ML Framework"),
        ("fastparquet", vec!["--version"], "ML Framework"),
        ("pyspark", vec!["--version"], "ML Framework"),
        ("spark", vec!["--version"], "ML Framework"),
        ("spark-submit", vec!["--version"], "ML Framework"),
        ("spark-shell", vec!["--version"], "ML Framework"),
        ("py4j", vec!["--version"], "ML Framework"),
        ("hail", vec!["--version"], "ML Framework"),
        ("hailctl", vec!["--version"], "ML Framework"),
        ("batch", vec!["--version"], "ML Framework"),
        ("glow", vec!["--version"], "ML Framework"),
        ("adam", vec!["--version"], "ML Framework"),
        ("cannoli", vec!["--version"], "ML Framework"),
        ("mango", vec!["--version"], "ML Framework"),
        ("disq", vec!["--version"], "ML Framework"),
        ("seqtender", vec!["--version"], "ML Framework"),
        ("biodatagenomics", vec!["--version"], "ML Framework"),
        ("hdf5", vec!["--version"], "ML Framework"),
        ("h5py", vec!["--version"], "ML Framework"),
        ("pytables", vec!["--version"], "ML Framework"),
        ("zarr", vec!["--version"], "ML Framework"),
        ("xarray", vec!["--version"], "ML Framework"),
        ("netcdf4", vec!["--version"], "ML Framework"),
        ("cfgrib", vec!["--version"], "ML Framework"),
        ("eccodes", vec!["--version"], "ML Framework"),
        ("iris", vec!["--version"], "ML Framework"),
        ("cartopy", vec!["--version"], "ML Framework"),
        ("geopandas", vec!["--version"], "ML Framework"),
        ("rasterio", vec!["--version"], "ML Framework"),
        ("rio", vec!["--version"], "ML Framework"),
        ("xarray-spatial", vec!["--version"], "ML Framework"),
        ("xesmf", vec!["--version"], "ML Framework"),
        ("intake", vec!["--version"], "ML Framework"),
        ("intake-esm", vec!["--version"], "ML Framework"),
        ("intake-stac", vec!["--version"], "ML Framework"),
        ("stac", vec!["--version"], "ML Framework"),
        ("pystac", vec!["--version"], "ML Framework"),
        ("satsearch", vec!["--version"], "ML Framework"),
        ("sat-stac", vec!["--version"], "ML Framework"),
        ("stackstac", vec!["--version"], "ML Framework"),
        ("odc-stac", vec!["--version"], "ML Framework"),
        ("odc-geo", vec!["--version"], "ML Framework"),
        ("datacube", vec!["--version"], "ML Framework"),
        ("pcraster", vec!["--version"], "ML Framework"),
        ("whitebox", vec!["--version"], "ML Framework"),
        ("whitebox-tools", vec!["--version"], "ML Framework"),
        ("wbt", vec!["--version"], "ML Framework"),
        ("gdal", vec!["--version"], "ML Framework"),
        ("ogr", vec!["--version"], "ML Framework"),
        ("ogr2ogr", vec!["--version"], "ML Framework"),
        ("gdalwarp", vec!["--version"], "ML Framework"),
        ("gdal_translate", vec!["--version"], "ML Framework"),
        ("gdalinfo", vec!["--version"], "ML Framework"),
        ("ogrinfo", vec!["--version"], "ML Framework"),
        ("gdaldem", vec!["--version"], "ML Framework"),
        ("gdal_grid", vec!["--version"], "ML Framework"),
        ("gdal_rasterize", vec!["--version"], "ML Framework"),
        ("gdalbuildvrt", vec!["--version"], "ML Framework"),
        ("gdal_merge", vec!["--version"], "ML Framework"),
        ("gdal_pansharpen", vec!["--version"], "ML Framework"),
        ("gdal_retile", vec!["--version"], "ML Framework"),
        ("gdal_sieve", vec!["--version"], "ML Framework"),
        ("gdal_fillnodata", vec!["--version"], "ML Framework"),
        ("gdal_polygonize", vec!["--version"], "ML Framework"),
        ("gdal_proximity", vec!["--version"], "ML Framework"),
        ("gdal_trace_contour", vec!["--version"], "ML Framework"),
        ("nearblack", vec!["--version"], "ML Framework"),
        ("pct2rgb", vec!["--version"], "ML Framework"),
        ("rgb2pct", vec!["--version"], "ML Framework"),
        ("gdalmanage", vec!["--version"], "ML Framework"),
        ("gdalmove", vec!["--version"], "ML Framework"),
        ("gdal_edit", vec!["--version"], "ML Framework"),
        ("gdalcompare", vec!["--version"], "ML Framework"),
        ("ogrlineref", vec!["--version"], "ML Framework"),
        ("ogrtindex", vec!["--version"], "ML Framework"),
        ("ogrlayer", vec!["--version"], "ML Framework"),
        ("mapshaper", vec!["--version"], "ML Framework"),
        ("tippecanoe", vec!["--version"], "ML Framework"),
        ("mb-util", vec!["--version"], "ML Framework"),
        ("tilelive", vec!["--version"], "ML Framework"),
        ("tessera", vec!["--version"], "ML Framework"),
        ("t-rex", vec!["--version"], "ML Framework"),
        ("tegola", vec!["--version"], "ML Framework"),
        ("martin", vec!["--version"], "ML Framework"),
        ("postgis", vec!["--version"], "ML Framework"),
        ("shp2pgsql", vec!["--version"], "ML Framework"),
        ("pgsql2shp", vec!["--version"], "ML Framework"),
        ("raster2pgsql", vec!["--version"], "ML Framework"),
        ("postgis_restore", vec!["--version"], "ML Framework"),
        ("osm2pgsql", vec!["--version"], "ML Framework"),
        ("imposm", vec!["--version"], "ML Framework"),
        ("osmium", vec!["--version"], "ML Framework"),
        ("osmosis", vec!["--version"], "ML Framework"),
        ("osmfilter", vec!["--version"], "ML Framework"),
        ("osmconvert", vec!["--version"], "ML Framework"),
        ("osmupdate", vec!["--version"], "ML Framework"),
        ("osmwalk", vec!["--version"], "ML Framework"),
        ("osmgeocode", vec!["--version"], "ML Framework"),
        ("osrm", vec!["--version"], "ML Framework"),
        ("osrm-extract", vec!["--version"], "ML Framework"),
        ("osrm-partition", vec!["--version"], "ML Framework"),
        ("osrm-customize", vec!["--version"], "ML Framework"),
        ("osrm-routed", vec!["--version"], "ML Framework"),
        ("valhalla", vec!["--version"], "ML Framework"),
        ("valhalla_build_tiles", vec!["--version"], "ML Framework"),
        ("valhalla_build_admins", vec!["--version"], "ML Framework"),
        ("valhalla_build_timezones", vec!["--version"], "ML Framework"),
        ("valhalla_ways_to_edges", vec!["--version"], "ML Framework"),
        ("valhalla_validate", vec!["--version"], "ML Framework"),
        ("s2", vec!["--version"], "ML Framework"),
        ("s2geometry", vec!["--version"], "ML Framework"),
        ("h3", vec!["--version"], "ML Framework"),
        ("h3-py", vec!["--version"], "ML Framework"),
        ("s2sphere", vec!["--version"], "ML Framework"),
        ("geohash", vec!["--version"], "ML Framework"),
        ("python-geohash", vec!["--version"], "ML Framework"),
        ("geohash2", vec!["--version"], "ML Framework"),
        ("pygeohash", vec!["--version"], "ML Framework"),
        ("geohash-hilbert", vec!["--version"], "ML Framework"),
        ("geohash-poly", vec!["--version"], "ML Framework"),
        ("mgrs", vec!["--version"], "ML Framework"),
        ("utm", vec!["--version"], "ML Framework"),
        ("pyproj", vec!["--version"], "ML Framework"),
        ("proj", vec!["--version"], "ML Framework"),
        ("cs2cs", vec!["--version"], "ML Framework"),
        ("geod", vec!["--version"], "ML Framework"),
        ("projinfo", vec!["--version"], "ML Framework"),
        ("projsync", vec!["--version"], "ML Framework"),
        ("gnmmanage", vec!["--version"], "ML Framework"),
        ("gnmanalyse", vec!["--version"], "ML Framework"),
        ("sozip", vec!["--version"], "ML Framework"),
        ("gnutls", vec!["--version"], "ML Framework"),
        ("certtool", vec!["--version"], "ML Framework"),
        ("ocsptool", vec!["--version"], "ML Framework"),
        ("srptool", vec!["--version"], "ML Framework"),
        ("psktool", vec!["--version"], "ML Framework"),
        ("p11tool", vec!["--version"], "ML Framework"),
        ("tpmtool", vec!["--version"], "ML Framework"),
        ("nettle", vec!["--version"], "ML Framework"),
        ("nettle-hash", vec!["--version"], "ML Framework"),
        ("nettle-lfib-stream", vec!["--version"], "ML Framework"),
        ("nettle-pbkdf2", vec!["--version"], "ML Framework"),
        ("libgcrypt", vec!["--version"], "ML Framework"),
        ("dumpsexp", vec!["--version"], "ML Framework"),
        ("hmac256", vec!["--version"], "ML Framework"),
        ("mpicalc", vec!["--version"], "ML Framework"),
    ];
    
    for (name, version_args, tool_type) in tools_to_check {
        if let Some((version, path)) = check_tool(name, &version_args) {
            tools.push(DevTool {
                name: name.to_string(),
                command: name.to_string(),
                version: Some(version),
                path: Some(path),
                is_installed: true,
                tool_type: tool_type.to_string(),
                detected_at: now,
            });
        }
    }
    
    // Sort by tool type then name
    tools.sort_by(|a, b| {
        a.tool_type.cmp(&b.tool_type)
            .then_with(|| a.name.cmp(&b.name))
    });
    
    // Cache the results
    if let Ok(mut cache) = TOOLS_CACHE.lock() {
        *cache = Some((tools.clone(), now));
    }
    
    Ok(tools)
}

#[tauri::command]
async fn get_libraries(library_type: Option<String>) -> Result<Vec<LibraryInfo>, String> {
    init_database().map_err(|e| e.to_string())?;
    
    let db = get_db().map_err(|e| format!("Database error: {}", e))?;
    let db = db.as_ref().ok_or("Database not initialized")?;
    
    let type_ref = library_type.as_deref();
    let libraries = db.get_libraries(type_ref)
        .map_err(|e| e.to_string())?;
    
    Ok(libraries)
}

#[tauri::command]
async fn delete_library(path: String) -> Result<bool, String> {
    // Remove directory recursively
    match fs::remove_dir_all(&path) {
        Ok(_) => {
            // Remove from database
            if let Ok(_) = init_database() {
                if let Ok(db_guard) = get_db() {
                    if let Some(db) = db_guard.as_ref() {
                        let _ = db.delete_library(&path);
                    }
                }
            }
            Ok(true)
        }
        Err(e) => Err(format!("Failed to delete: {}", e)),
    }
}

#[tauri::command]
async fn set_library_protected(path: String, protected: bool) -> Result<bool, String> {
    init_database().map_err(|e| e.to_string())?;
    
    let db = get_db().map_err(|e| format!("Database error: {}", e))?;
    let db = db.as_ref().ok_or("Database not initialized")?;
    
    db.set_library_protected(&path, protected)
        .map_err(|e| e.to_string())?;
    
    Ok(true)
}

// Quick Clean Commands
#[tauri::command]
async fn analyze_cleanable_space() -> Result<serde_json::Value, String> {
    use std::env;
    
    let mut temp_size = 0u64;
    let mut temp_files = 0u32;
    
    // Windows Temp folder
    if let Ok(temp_dir) = env::var("TEMP") {
        for entry in WalkDir::new(&temp_dir)
            .max_depth(3)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if entry.file_type().is_file() {
                if let Ok(metadata) = entry.metadata() {
                    // Only count files older than 7 days
                    let modified = metadata.modified()
                        .map(|t| t.elapsed().unwrap_or_default().as_secs() > 7 * 24 * 60 * 60)
                        .unwrap_or(false);
                    
                    if modified {
                        temp_size += metadata.len();
                        temp_files += 1;
                    }
                }
            }
        }
    }
    
    Ok(serde_json::json!({
        "temp_files": {
            "size": temp_size,
            "count": temp_files,
            "name": "Temporary Files"
        },
        "total_recoverable": temp_size,
        "total_files": temp_files,
    }))
}

#[tauri::command]
async fn quick_clean(categories: Vec<String>) -> Result<serde_json::Value, String> {
    use std::env;
    use std::fs::remove_file;
    
    let mut cleaned_bytes = 0u64;
    let mut cleaned_files = 0u32;
    
    for category in categories {
        match category.as_str() {
            "temp_files" => {
                if let Ok(temp_dir) = env::var("TEMP") {
                    for entry in WalkDir::new(&temp_dir)
                        .max_depth(3)
                        .into_iter()
                        .filter_map(|e| e.ok())
                    {
                        if entry.file_type().is_file() {
                            if let Ok(metadata) = entry.metadata() {
                                let modified = metadata.modified()
                                    .map(|t| t.elapsed().unwrap_or_default().as_secs() > 7 * 24 * 60 * 60)
                                    .unwrap_or(false);
                                
                                if modified {
                                    let path = entry.path();
                                    if remove_file(&path).is_ok() {
                                        cleaned_bytes += metadata.len();
                                        cleaned_files += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    
    Ok(serde_json::json!({
        "cleaned_bytes": cleaned_bytes,
        "cleaned_files": cleaned_files,
    }))
}

// Settings Commands
#[tauri::command]
async fn get_setting(key: String) -> Result<Option<String>, String> {
    init_database().map_err(|e| e.to_string())?;
    
    let db = get_db().map_err(|e| format!("Database error: {}", e))?;
    let db = db.as_ref().ok_or("Database not initialized")?;
    
    let value = db.get_setting(&key)
        .map_err(|e| e.to_string())?;
    
    Ok(value)
}

#[tauri::command]
async fn set_setting(key: String, value: String) -> Result<bool, String> {
    init_database().map_err(|e| e.to_string())?;
    
    let db = get_db().map_err(|e| format!("Database error: {}", e))?;
    let db = db.as_ref().ok_or("Database not initialized")?;
    
    db.set_setting(&key, &value)
        .map_err(|e| e.to_string())?;
    
    Ok(true)
}

// File Operations Commands
#[tauri::command]
async fn delete_file(path: String) -> Result<bool, String> {
    match fs::remove_file(&path) {
        Ok(_) => Ok(true),
        Err(e) => Err(format!("Failed to delete file: {}", e)),
    }
}

#[tauri::command]
async fn delete_directory(path: String) -> Result<bool, String> {
    match fs::remove_dir_all(&path) {
        Ok(_) => Ok(true),
        Err(e) => Err(format!("Failed to delete directory: {}", e)),
    }
}

#[tauri::command]
async fn rename_file(old_path: String, new_path: String) -> Result<bool, String> {
    match fs::rename(&old_path, &new_path) {
        Ok(_) => Ok(true),
        Err(e) => Err(format!("Failed to rename: {}", e)),
    }
}

#[tauri::command]
async fn open_file(path: String) -> Result<bool, String> {
    use std::process::Command;
    
    #[cfg(target_os = "windows")]
    {
        match Command::new("cmd").args(["/c", "start", "", &path]).spawn() {
            Ok(_) => Ok(true),
            Err(e) => Err(format!("Failed to open file: {}", e)),
        }
    }
    
    #[cfg(not(target_os = "windows"))]
    {
        match Command::new("xdg-open").arg(&path).spawn() {
            Ok(_) => Ok(true),
            Err(e) => Err(format!("Failed to open file: {}", e)),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FilePreview {
    #[serde(rename = "type")]
    preview_type: String,
    content: Option<String>,
    thumbnail: Option<String>,
    metadata: FileMetadata,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FileMetadata {
    size: u64,
    created: String,
    modified: String,
    accessed: String,
    readonly: bool,
    hidden: bool,
    hash: Option<String>,
}

#[tauri::command]
async fn get_file_preview(path: String) -> Result<FilePreview, String> {
    let path_obj = Path::new(&path);
    
    // Get metadata
    let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
    let size = metadata.len();
    
    let created = metadata.created()
        .map(|t| format!("{:?}", t))
        .unwrap_or_else(|_| "Unknown".to_string());
    let modified = metadata.modified()
        .map(|t| format!("{:?}", t))
        .unwrap_or_else(|_| "Unknown".to_string());
    let accessed = metadata.accessed()
        .map(|t| format!("{:?}", t))
        .unwrap_or_else(|_| "Unknown".to_string());
    
    let readonly = metadata.permissions().readonly();
    let hidden = path_obj.file_name()
        .map(|n| n.to_string_lossy().starts_with('.'))
        .unwrap_or(false);
    
    // Determine file type and preview
    let extension = path_obj.extension()
        .map(|e| e.to_string_lossy().to_string().to_lowercase())
        .unwrap_or_default();
    
    let (preview_type, content, thumbnail, hash) = if is_image_file(&extension) {
        // For images, we could return base64 thumbnail, but for now just metadata
        let file_hash = if size < 10 * 1024 * 1024 { // Only hash files < 10MB
            calculate_file_hash(path_obj).ok()
        } else {
            None
        };
        ("image", None, None, file_hash)
    } else if is_text_file(&extension) && size < 1024 * 1024 { // Only preview text files < 1MB
        match fs::read_to_string(&path) {
            Ok(text) => {
                let file_hash = calculate_file_hash(path_obj).ok();
                let code_type = if is_code_file(&extension) { "code" } else { "text" };
                (code_type, Some(text), None, file_hash)
            }
            Err(_) => ("binary", None, None, None),
        }
    } else if is_video_file(&extension) {
        ("video", None, None, None)
    } else if is_audio_file(&extension) {
        ("audio", None, None, None)
    } else {
        ("binary", None, None, None)
    };
    
    Ok(FilePreview {
        preview_type: preview_type.to_string(),
        content,
        thumbnail,
        metadata: FileMetadata {
            size,
            created,
            modified,
            accessed,
            readonly,
            hidden,
            hash,
        },
    })
}

fn is_image_file(ext: &str) -> bool {
    matches!(ext, "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "svg" | "ico")
}

fn is_text_file(ext: &str) -> bool {
    matches!(ext, "txt" | "md" | "log" | "csv" | "json" | "xml" | "yaml" | "yml")
}

fn is_code_file(ext: &str) -> bool {
    matches!(ext, "js" | "ts" | "jsx" | "tsx" | "html" | "css" | "scss" | "sass" | "py" | "java" | "cpp" | "c" | "h" | "hpp" | "rs" | "go" | "rb" | "php" | "swift" | "kt" | "scala" | "r" | "m" | "mm" | "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" | "sql" | "lua" | "vim")
}

fn is_video_file(ext: &str) -> bool {
    matches!(ext, "mp4" | "avi" | "mkv" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "3gp")
}

fn is_audio_file(ext: &str) -> bool {
    matches!(ext, "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" | "aiff")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            get_home_dir,
            get_storage_info,
            get_system_info,
            toggle_overlay,
            read_directory,
            analyze_storage,
            start_scan_with_resume,
            pause_scan,
            resume_scan,
            cancel_scan,
            get_scan_progress,
            deep_scan_with_hashes,
            detect_libraries,
            get_libraries,
            delete_library,
            set_library_protected,
            analyze_cleanable_space,
            quick_clean,
            get_setting,
            set_setting,
            delete_file,
            delete_directory,
            rename_file,
            open_file,
            get_file_preview,
        ])
        .setup(|_app| {
            // Initialize database on startup
            let _ = init_database();
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
