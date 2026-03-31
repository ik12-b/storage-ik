import { useState, useEffect } from 'react';
import { motion } from 'framer-motion';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import {
  BarChart3,
  Search,
  Pause,
  Play,
  X,
  Clock,
  FileWarning,
  HardDrive,
  Hash,
  RotateCcw,
  FileText,
  Image,
  Film,
  Music,
  FileArchive,
  FileCode,
  MoreHorizontal
} from 'lucide-react';

interface FileTypeData {
  file_type: string;
  count: number;
  size: number;
  color: string;
}

interface LargeFile {
  name: string;
  path: string;
  size: number;
  file_type: string;
}

interface DuplicateGroup {
  hash: string;
  files: string[];
  total_size: number;
}

interface StorageAnalysis {
  file_types: FileTypeData[];
  large_files: LargeFile[];
  duplicates: DuplicateGroup[];
  total_size: number;
  total_files: number;
  scan_duration_secs: number;
}

interface ScanProgress {
  session_id: string;
  files_processed: number;
  total_files: number;
  current_path: string;
  percentage: number;
  is_paused: boolean;
  elapsed_secs: number;
}

export function AdvancedAnalytics() {
  const [path, setPath] = useState('C:\\\\');
  const [isScanning, setIsScanning] = useState(false);
  const [isPaused, setIsPaused] = useState(false);
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [analysis, setAnalysis] = useState<StorageAnalysis | null>(null);
  const [showDuplicates, setShowDuplicates] = useState(false);

  useEffect(() => {
    let unlistenProgress: (() => void) | null = null;
    let unlistenCompleted: (() => void) | null = null;

    const setupListeners = async () => {
      unlistenProgress = await listen<ScanProgress>('scan-progress', (event) => {
        setProgress(event.payload);
      });

      unlistenCompleted = await listen<string>('scan-completed', () => {
        setIsScanning(false);
        setIsPaused(false);
        setProgress(null);
        // Fetch analysis results
        fetchAnalysis();
      });
    };

    setupListeners();

    return () => {
      if (unlistenProgress) unlistenProgress();
      if (unlistenCompleted) unlistenCompleted();
    };
  }, []);

  const startScan = async () => {
    setIsScanning(true);
    setIsPaused(false);
    setAnalysis(null);
    
    try {
      await invoke('start_scan', { path });
    } catch (error) {
      console.error('Failed to start scan:', error);
      setIsScanning(false);
    }
  };

  const pauseScan = async () => {
    try {
      await invoke('pause_scan');
      setIsPaused(true);
    } catch (error) {
      console.error('Failed to pause scan:', error);
    }
  };

  const resumeScan = async () => {
    try {
      await invoke('resume_scan');
      setIsPaused(false);
    } catch (error) {
      console.error('Failed to resume scan:', error);
    }
  };

  const cancelScan = async () => {
    try {
      await invoke('cancel_scan');
      setIsScanning(false);
      setIsPaused(false);
      setProgress(null);
    } catch (error) {
      console.error('Failed to cancel scan:', error);
    }
  };

  const fetchAnalysis = async () => {
    try {
      const result = await invoke<StorageAnalysis>('analyze_storage', { path, useCache: true });
      setAnalysis(result);
    } catch (error) {
      console.error('Failed to fetch analysis:', error);
    }
  };

  const startDeepScan = async () => {
    setIsScanning(true);
    try {
      await invoke('deep_scan_with_hashes', { path });
    } catch (error) {
      console.error('Failed to start deep scan:', error);
      setIsScanning(false);
    }
  };

  const formatSize = (bytes: number): string => {
    if (bytes === 0) return '0 B';
    const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
    const i = Math.floor(Math.log(bytes) / Math.log(1024));
    return Math.round(bytes / Math.pow(1024, i) * 100) / 100 + ' ' + sizes[i];
  };

  const formatDuration = (secs: number): string => {
    if (secs < 60) return `${secs}s`;
    const mins = Math.floor(secs / 60);
    const remainingSecs = secs % 60;
    return `${mins}m ${remainingSecs}s`;
  };

  const getFileIcon = (type: string) => {
    switch (type.toLowerCase()) {
      case 'image': return <Image className="w-4 h-4" />;
      case 'video': return <Film className="w-4 h-4" />;
      case 'audio': return <Music className="w-4 h-4" />;
      case 'archive': return <FileArchive className="w-4 h-4" />;
      case 'code': return <FileCode className="w-4 h-4" />;
      default: return <FileText className="w-4 h-4" />;
    }
  };

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-3">
          <div className="p-3 bg-blue-500/20 rounded-lg">
            <BarChart3 className="w-6 h-6 text-blue-400" />
          </div>
          <div>
            <h3 className="text-lg font-semibold">Advanced Analytics</h3>
            <p className="text-sm text-gray-400">Deep storage analysis & duplicate detection</p>
          </div>
        </div>

        <div className="flex gap-2">
          {!isScanning ? (
            <>
              <input
                type="text"
                value={path}
                onChange={(e) => setPath(e.target.value)}
                placeholder="Enter path to analyze..."
                className="glass-input px-4 py-2 w-64"
              />
              <button
                onClick={startScan}
                className="glass-button flex items-center gap-2 px-4 py-2 bg-blue-500/20 text-blue-400"
              >
                <Search className="w-4 h-4" />
                Analyze
              </button>
              <button
                onClick={startDeepScan}
                className="glass-button flex items-center gap-2 px-4 py-2 bg-purple-500/20 text-purple-400"
              >
                <Hash className="w-4 h-4" />
                Deep Scan
              </button>
            </>
          ) : (
            <div className="flex items-center gap-2">
              {isPaused ? (
                <button
                  onClick={resumeScan}
                  className="glass-button flex items-center gap-2 px-4 py-2 bg-green-500/20 text-green-400"
                >
                  <Play className="w-4 h-4" />
                  Resume
                </button>
              ) : (
                <button
                  onClick={pauseScan}
                  className="glass-button flex items-center gap-2 px-4 py-2 bg-yellow-500/20 text-yellow-400"
                >
                  <Pause className="w-4 h-4" />
                  Pause
                </button>
              )}
              <button
                onClick={cancelScan}
                className="glass-button flex items-center gap-2 px-4 py-2 bg-red-500/20 text-red-400"
              >
                <X className="w-4 h-4" />
                Cancel
              </button>
            </div>
          )}
        </div>
      </div>

      {/* Progress */}
      {isScanning && progress && (
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          className="glass-card p-4"
        >
          <div className="flex items-center justify-between mb-2">
            <div className="flex items-center gap-2">
              <RotateCcw className={`w-4 h-4 ${isPaused ? '' : 'animate-spin'}`} />
              <span className="font-medium">
                {isPaused ? 'Scan Paused' : 'Scanning...'}
              </span>
            </div>
            <span className="text-sm text-gray-400">
              {progress.files_processed.toLocaleString()} / {progress.total_files.toLocaleString()} files
            </span>
          </div>
          
          <div className="w-full bg-gray-700 rounded-full h-2 mb-2">
            <motion.div
              className="h-2 rounded-full bg-gradient-to-r from-blue-500 to-purple-500"
              initial={{ width: 0 }}
              animate={{ width: `${progress.percentage}%` }}
              transition={{ duration: 0.3 }}
            />
          </div>
          
          <div className="flex justify-between text-sm text-gray-400">
            <span className="truncate max-w-md">{progress.current_path}</span>
            <span>{progress.percentage.toFixed(1)}%</span>
          </div>
          
          <div className="flex items-center gap-2 mt-2 text-sm text-gray-500">
            <Clock className="w-4 h-4" />
            <span>Elapsed: {formatDuration(progress.elapsed_secs)}</span>
          </div>
        </motion.div>
      )}

      {/* Results */}
      {analysis && (
        <motion.div
          initial={{ opacity: 0, y: 10 }}
          animate={{ opacity: 1, y: 0 }}
          className="space-y-6"
        >
          {/* Summary */}
          <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
            <div className="glass-card p-4">
              <div className="flex items-center gap-2 mb-2">
                <HardDrive className="w-5 h-5 text-blue-400" />
                <span className="text-sm text-gray-400">Total Size</span>
              </div>
              <p className="text-2xl font-bold">{formatSize(analysis.total_size)}</p>
            </div>
            
            <div className="glass-card p-4">
              <div className="flex items-center gap-2 mb-2">
                <FileText className="w-5 h-5 text-green-400" />
                <span className="text-sm text-gray-400">Total Files</span>
              </div>
              <p className="text-2xl font-bold">{analysis.total_files.toLocaleString()}</p>
            </div>
            
            <div className="glass-card p-4">
              <div className="flex items-center gap-2 mb-2">
                <Clock className="w-5 h-5 text-yellow-400" />
                <span className="text-sm text-gray-400">Scan Duration</span>
              </div>
              <p className="text-2xl font-bold">{formatDuration(analysis.scan_duration_secs)}</p>
            </div>
            
            <div className="glass-card p-4">
              <div className="flex items-center gap-2 mb-2">
                <FileWarning className="w-5 h-5 text-red-400" />
                <span className="text-sm text-gray-400">Duplicates</span>
              </div>
              <p className="text-2xl font-bold">{analysis.duplicates.length}</p>
              <button
                onClick={() => setShowDuplicates(!showDuplicates)}
                className="text-xs text-blue-400 hover:underline mt-1"
              >
                {showDuplicates ? 'Hide' : 'View'}
              </button>
            </div>
          </div>

          {/* File Types */}
          <div className="glass-card p-4">
            <h4 className="font-semibold mb-4">File Types</h4>
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
              {analysis.file_types.map((type) => (
                <div
                  key={type.file_type}
                  className="flex items-center gap-3 p-3 bg-white/5 rounded-lg"
                >
                  <div className={`p-2 rounded-lg ${type.color}`}>
                    {getFileIcon(type.file_type)}
                  </div>
                  <div className="flex-1">
                    <p className="font-medium">{type.file_type}</p>
                    <p className="text-sm text-gray-400">
                      {type.count.toLocaleString()} files • {formatSize(type.size)}
                    </p>
                  </div>
                </div>
              ))}
            </div>
          </div>

          {/* Large Files */}
          {analysis.large_files.length > 0 && (
            <div className="glass-card p-4">
              <h4 className="font-semibold mb-4">Large Files (&gt;100MB)</h4>
              <div className="space-y-2 max-h-64 overflow-y-auto">
                {analysis.large_files.slice(0, 10).map((file, index) => (
                  <div
                    key={index}
                    className="flex items-center gap-3 p-2 bg-white/5 rounded-lg"
                  >
                    {getFileIcon(file.file_type)}
                    <div className="flex-1 min-w-0">
                      <p className="font-medium truncate">{file.name}</p>
                      <p className="text-xs text-gray-400 truncate">{file.path}</p>
                    </div>
                    <span className="text-red-400 font-medium">{formatSize(file.size)}</span>
                  </div>
                ))}
              </div>
            </div>
          )}

          {/* Duplicates */}
          {showDuplicates && analysis.duplicates.length > 0 && (
            <motion.div
              initial={{ opacity: 0, height: 0 }}
              animate={{ opacity: 1, height: 'auto' }}
              exit={{ opacity: 0, height: 0 }}
              className="glass-card p-4"
            >
              <h4 className="font-semibold mb-4">Duplicate Groups</h4>
              <div className="space-y-3 max-h-96 overflow-y-auto">
                {analysis.duplicates.map((group, index) => (
                  <div key={index} className="p-3 bg-white/5 rounded-lg">
                    <div className="flex items-center justify-between mb-2">
                      <div className="flex items-center gap-2">
                        <Hash className="w-4 h-4 text-purple-400" />
                        <span className="text-sm font-mono text-gray-400">
                          {group.hash.slice(0, 16)}...
                        </span>
                      </div>
                      <span className="text-sm text-red-400">
                        {formatSize(group.total_size)}
                      </span>
                    </div>
                    <div className="space-y-1">
                      {group.files.map((file, fileIndex) => (
                        <p key={fileIndex} className="text-sm text-gray-400 pl-6">
                          {file}
                        </p>
                      ))}
                    </div>
                  </div>
                ))}
              </div>
            </motion.div>
          )}
        </motion.div>
      )}
    </div>
  );
}
