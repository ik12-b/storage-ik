use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use sysinfo::{System, Disks};
use tauri::Emitter;
use std::fs;
use std::path::Path;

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
    
    // Simulate temperature based on CPU usage
    let temperature = 30.0 + (cpu_usage * 0.5);
    
    // Get disk I/O (simplified)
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
async fn toggle_overlay(window: tauri::Window) -> Result<(), String> {
    window.emit("overlay-toggled", true).map_err(|e| e.to_string())?;
    Ok(())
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
pub struct StorageAnalysis {
    file_types: Vec<FileTypeData>,
    large_files: Vec<LargeFile>,
    duplicates: Vec<Vec<String>>,
    total_size: u64,
    total_files: u32,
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

#[tauri::command]
async fn analyze_storage(path: String) -> Result<StorageAnalysis, String> {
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
                
                // Categorize file type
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
                
                // Large files (>100MB)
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
    
    // Sort large files by size (descending)
    large_files.sort_by(|a, b| b.size.cmp(&a.size));
    
    // Convert file_types to Vec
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
    
    // Simplified duplicates detection (empty for now - would need hash comparison)
    let duplicates: Vec<Vec<String>> = Vec::new();
    
    Ok(StorageAnalysis {
        file_types: file_types_vec,
        large_files,
        duplicates,
        total_size,
        total_files,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            get_storage_info,
            get_system_info,
            toggle_overlay,
            read_directory,
            analyze_storage,
        ])
        .setup(|_app| {
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
