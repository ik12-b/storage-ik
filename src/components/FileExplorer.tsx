import { useState, useEffect, useRef, useCallback } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { 
  Search, 
  Folder, 
  File, 
  ArrowLeft, 
  Home,
  Filter,
  SortAsc,
  FileText,
  Image,
  Music,
  Video,
  Code,
  Archive,
  MoreHorizontal,
  CheckCircle2,
  X,
  Eye,
  Trash2,
  Copy,
  Scissors,
  ClipboardPaste,
  Edit3,
  RefreshCw,
  ChevronRight,
  Terminal,
  Maximize2,
  Loader2,
  AlertCircle,
  Download
} from 'lucide-react';

interface FileItem {
  name: string;
  type: 'file' | 'folder';
  size: number;
  modified: string;
  path: string;
  extension?: string;
}

interface FilePreview {
  type: 'image' | 'text' | 'code' | 'video' | 'audio' | 'binary';
  content?: string;
  thumbnail?: string;
  metadata: {
    size: number;
    created: string;
    modified: string;
    accessed: string;
    readonly: boolean;
    hidden: boolean;
    hash?: string;
  };
}

interface FileExplorerProps {
  initialPath?: string;
}

export function FileExplorer({ initialPath = 'C:\\' }: FileExplorerProps) {
  const [currentPath, setCurrentPath] = useState(initialPath);
  const [files, setFiles] = useState<FileItem[]>([]);
  const [searchQuery, setSearchQuery] = useState('');
  const [filterType, setFilterType] = useState<string>('all');
  const [sortBy, setSortBy] = useState<'name' | 'size' | 'date'>('name');
  const [selectedFiles, setSelectedFiles] = useState<Set<string>>(new Set());
  const [isLoading, setIsLoading] = useState(false);
  
  // Breadcrumb & Address bar
  const [isEditingPath, setIsEditingPath] = useState(false);
  const [editPathValue, setEditPathValue] = useState(currentPath);
  const pathInputRef = useRef<HTMLInputElement>(null);
  
  // Context Menu
  const [contextMenu, setContextMenu] = useState<{ x: number; y: number; file: FileItem | null } | null>(null);
  
  // File Preview
  const [previewFile, setPreviewFile] = useState<FileItem | null>(null);
  const [previewData, setPreviewData] = useState<FilePreview | null>(null);
  const [isLoadingPreview, setIsLoadingPreview] = useState(false);
  
  // Clipboard
  const [clipboard, setClipboard] = useState<{ files: string[]; operation: 'copy' | 'cut' } | null>(null);
  
  // Toast
  const [toast, setToast] = useState<{ message: string; type: 'success' | 'error' | 'info' } | null>(null);

  const loadDirectory = async (path: string) => {
    setIsLoading(true);
    try {
      const items = await invoke<FileItem[]>('read_directory', { path });
      setFiles(items);
    } catch (error) {
      console.error('Failed to read directory:', error);
      showToast('Failed to read directory', 'error');
    }
    setIsLoading(false);
  };

  useEffect(() => {
    loadDirectory(currentPath);
    setEditPathValue(currentPath);
  }, [currentPath]);

  useEffect(() => {
    if (isEditingPath && pathInputRef.current) {
      pathInputRef.current.focus();
      pathInputRef.current.select();
    }
  }, [isEditingPath]);

  // Keyboard shortcuts
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      // Ctrl+A - Select all
      if (e.ctrlKey && e.key === 'a') {
        e.preventDefault();
        handleSelectAll();
      }
      // Ctrl+C - Copy
      if (e.ctrlKey && e.key === 'c' && selectedFiles.size > 0) {
        e.preventDefault();
        handleCopy();
      }
      // Ctrl+X - Cut
      if (e.ctrlKey && e.key === 'x' && selectedFiles.size > 0) {
        e.preventDefault();
        handleCut();
      }
      // Ctrl+V - Paste
      if (e.ctrlKey && e.key === 'v' && clipboard) {
        e.preventDefault();
        handlePaste();
      }
      // F5 - Refresh
      if (e.key === 'F5') {
        e.preventDefault();
        loadDirectory(currentPath);
      }
      // Delete - Delete selected
      if (e.key === 'Delete' && selectedFiles.size > 0) {
        e.preventDefault();
        handleDelete();
      }
      // F2 - Rename
      if (e.key === 'F2' && selectedFiles.size === 1) {
        e.preventDefault();
        const fileName = Array.from(selectedFiles)[0];
        const file = files.find(f => f.name === fileName);
        if (file) handleRename(file);
      }
      // Ctrl+L - Edit address bar
      if (e.ctrlKey && e.key === 'l') {
        e.preventDefault();
        setIsEditingPath(true);
      }
      // Escape - Close preview/context menu
      if (e.key === 'Escape') {
        setPreviewFile(null);
        setContextMenu(null);
        setIsEditingPath(false);
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [selectedFiles, clipboard, currentPath, files]);

  const showToast = (message: string, type: 'success' | 'error' | 'info' = 'info') => {
    setToast({ message, type });
    setTimeout(() => setToast(null), 3000);
  };

  const handleNavigate = (path: string) => {
    setCurrentPath(path);
    setSelectedFiles(new Set());
    setIsEditingPath(false);
  };

  const handleNavigateUp = () => {
    if (currentPath === 'C:\\') return;
    const parentPath = currentPath.substring(0, currentPath.lastIndexOf('\\')) || 'C:\\';
    handleNavigate(parentPath);
  };

  const handlePathSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const newPath = editPathValue.trim();
    if (newPath) {
      handleNavigate(newPath);
    }
  };

  const getBreadcrumbs = () => {
    const parts = currentPath.split('\\').filter(Boolean);
    const breadcrumbs = [];
    let currentBuildPath = '';
    
    // Drive letter
    if (parts[0]) {
      breadcrumbs.push({ label: parts[0] + ':\\', path: parts[0] + ':\\' });
      currentBuildPath = parts[0] + ':\\';
    }
    
    // Rest of path
    for (let i = 1; i < parts.length; i++) {
      currentBuildPath += parts[i] + '\\';
      breadcrumbs.push({ label: parts[i], path: currentBuildPath });
    }
    
    return breadcrumbs;
  };

  const handleFileSelect = (fileName: string, isCtrlClick: boolean = false) => {
    if (isCtrlClick) {
      const newSelected = new Set(selectedFiles);
      if (newSelected.has(fileName)) {
        newSelected.delete(fileName);
      } else {
        newSelected.add(fileName);
      }
      setSelectedFiles(newSelected);
    } else {
      setSelectedFiles(new Set([fileName]));
    }
  };

  const handleSelectAll = () => {
    if (selectedFiles.size === filteredFiles.length) {
      setSelectedFiles(new Set());
    } else {
      setSelectedFiles(new Set(filteredFiles.map(f => f.name)));
    }
  };

  const handleContextMenu = (e: React.MouseEvent, file: FileItem) => {
    e.preventDefault();
    e.stopPropagation();
    setContextMenu({ x: e.clientX, y: e.clientY, file });
    if (!selectedFiles.has(file.name)) {
      setSelectedFiles(new Set([file.name]));
    }
  };

  const handleCopy = () => {
    const filesToCopy = Array.from(selectedFiles).map(name => 
      files.find(f => f.name === name)?.path || ''
    ).filter(Boolean);
    setClipboard({ files: filesToCopy, operation: 'copy' });
    showToast(`${filesToCopy.length} file(s) copied to clipboard`, 'success');
  };

  const handleCut = () => {
    const filesToCut = Array.from(selectedFiles).map(name => 
      files.find(f => f.name === name)?.path || ''
    ).filter(Boolean);
    setClipboard({ files: filesToCut, operation: 'cut' });
    showToast(`${filesToCut.length} file(s) cut to clipboard`, 'success');
  };

  const handlePaste = async () => {
    if (!clipboard) return;
    try {
      // TODO: Implement actual copy/move operations in backend
      showToast(`Pasting ${clipboard.files.length} file(s)...`, 'info');
      setClipboard(null);
      loadDirectory(currentPath);
    } catch (error) {
      showToast('Failed to paste files', 'error');
    }
  };

  const handleDelete = async () => {
    if (selectedFiles.size === 0) return;
    const confirmed = window.confirm(`Delete ${selectedFiles.size} item(s)?`);
    if (!confirmed) return;
    
    try {
      for (const fileName of selectedFiles) {
        const file = files.find(f => f.name === fileName);
        if (file) {
          if (file.type === 'folder') {
            await invoke('delete_directory', { path: file.path });
          } else {
            await invoke('delete_file', { path: file.path });
          }
        }
      }
      showToast(`${selectedFiles.size} item(s) deleted`, 'success');
      setSelectedFiles(new Set());
      loadDirectory(currentPath);
    } catch (error) {
      showToast('Failed to delete files', 'error');
    }
  };

  const handleRename = async (file: FileItem) => {
    const newName = prompt('New name:', file.name);
    if (!newName || newName === file.name) return;
    
    try {
      const newPath = currentPath + '\\' + newName;
      await invoke('rename_file', { oldPath: file.path, newPath });
      showToast('File renamed successfully', 'success');
      loadDirectory(currentPath);
    } catch (error) {
      showToast('Failed to rename file', 'error');
    }
  };

  const handlePreview = async (file: FileItem) => {
    setPreviewFile(file);
    setIsLoadingPreview(true);
    
    try {
      const preview = await invoke<FilePreview>('get_file_preview', { path: file.path });
      setPreviewData(preview);
    } catch (error) {
      console.error('Failed to load preview:', error);
      setPreviewData({
        type: 'binary',
        metadata: {
          size: file.size,
          created: 'Unknown',
          modified: file.modified,
          accessed: 'Unknown',
          readonly: false,
          hidden: false
        }
      });
    }
    setIsLoadingPreview(false);
  };

  const handleOpenFile = async (file: FileItem) => {
    try {
      await invoke('open_file', { path: file.path });
    } catch (error) {
      showToast('Failed to open file', 'error');
    }
  };

  const getFileIcon = (file: FileItem) => {
    if (file.type === 'folder') return <Folder className="w-5 h-5 text-yellow-500" />;
    
    const imageExts = ['jpg', 'jpeg', 'png', 'gif', 'bmp', 'webp'];
    const videoExts = ['mp4', 'avi', 'mkv', 'mov', 'wmv'];
    const audioExts = ['mp3', 'wav', 'flac', 'aac', 'ogg'];
    const codeExts = ['js', 'ts', 'html', 'css', 'json', 'xml', 'py', 'java', 'cpp', 'c', 'rs'];
    const archiveExts = ['zip', 'rar', '7z', 'tar', 'gz'];
    
    if (imageExts.includes(file.extension || '')) return <Image className="w-5 h-5 text-purple-500" />;
    if (videoExts.includes(file.extension || '')) return <Video className="w-5 h-5 text-red-500" />;
    if (audioExts.includes(file.extension || '')) return <Music className="w-5 h-5 text-green-500" />;
    if (codeExts.includes(file.extension || '')) return <Code className="w-5 h-5 text-blue-500" />;
    if (archiveExts.includes(file.extension || '')) return <Archive className="w-5 h-5 text-orange-500" />;
    
    return <FileText className="w-5 h-5 text-gray-400" />;
  };

  const formatSize = (bytes: number): string => {
    if (bytes === 0) return '-';
    const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
    const i = Math.floor(Math.log(bytes) / Math.log(1024));
    return Math.round(bytes / Math.pow(1024, i) * 100) / 100 + ' ' + sizes[i];
  };

  const formatDate = (dateStr: string): string => {
    try {
      const date = new Date(dateStr);
      return date.toLocaleDateString('en-US', { year: 'numeric', month: 'short', day: 'numeric' });
    } catch {
      return dateStr;
    }
  };

  const filteredFiles = files.filter(file => {
    const matchesSearch = file.name.toLowerCase().includes(searchQuery.toLowerCase());
    if (filterType === 'all') return matchesSearch;
    if (filterType === 'folders') return matchesSearch && file.type === 'folder';
    if (filterType === 'files') return matchesSearch && file.type === 'file';
    
    const extMap: Record<string, string[]> = {
      images: ['jpg', 'jpeg', 'png', 'gif', 'bmp', 'webp'],
      videos: ['mp4', 'avi', 'mkv', 'mov', 'wmv'],
      documents: ['pdf', 'doc', 'docx', 'txt', 'xlsx', 'pptx'],
      audio: ['mp3', 'wav', 'flac', 'aac', 'ogg'],
      code: ['js', 'ts', 'html', 'css', 'json', 'xml', 'py', 'java', 'cpp', 'c']
    };
    
    return matchesSearch && extMap[filterType]?.includes(file.extension || '');
  });

  filteredFiles.sort((a, b) => {
    if (a.type !== b.type) return a.type === 'folder' ? -1 : 1;
    if (sortBy === 'name') return a.name.localeCompare(b.name);
    if (sortBy === 'size') return b.size - a.size;
    if (sortBy === 'date') return new Date(b.modified).getTime() - new Date(a.modified).getTime();
    return 0;
  });

  const breadcrumbs = getBreadcrumbs();

  return (
    <div className="space-y-4">
      {/* Toast */}
      <AnimatePresence>
        {toast && (
          <motion.div
            initial={{ opacity: 0, y: -20 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -20 }}
            className={`fixed top-4 right-4 z-50 px-4 py-3 rounded-lg shadow-lg ${
              toast.type === 'success' ? 'bg-green-500/90 text-white' :
              toast.type === 'error' ? 'bg-red-500/90 text-white' :
              'bg-primary-500/90 text-white'
            }`}
          >
            <div className="flex items-center gap-2">
              {toast.type === 'success' && <CheckCircle2 className="w-4 h-4" />}
              {toast.type === 'error' && <AlertCircle className="w-4 h-4" />}
              <span>{toast.message}</span>
              <button onClick={() => setToast(null)} className="ml-2">
                <X className="w-4 h-4" />
              </button>
            </div>
          </motion.div>
        )}
      </AnimatePresence>

      {/* Breadcrumb & Address Bar */}
      <div className="flex items-center gap-2 p-3 bg-white/5 rounded-lg">
        <button onClick={() => handleNavigate('C:\\')} className="p-2 hover:bg-white/10 rounded-lg transition-colors" title="Home">
          <Home className="w-4 h-4 text-primary-400" />
        </button>
        {currentPath !== 'C:\\' && (
          <button onClick={handleNavigateUp} className="p-2 hover:bg-white/10 rounded-lg transition-colors" title="Go Up">
            <ArrowLeft className="w-4 h-4 text-gray-400" />
          </button>
        )}
        
        {/* Breadcrumb / Editable Path */}
        <div className="flex-1 px-3 py-2 bg-black/20 rounded-lg">
          {isEditingPath ? (
            <form onSubmit={handlePathSubmit} className="flex items-center gap-2">
              <input
                ref={pathInputRef}
                type="text"
                value={editPathValue}
                onChange={(e) => setEditPathValue(e.target.value)}
                onBlur={() => setIsEditingPath(false)}
                className="flex-1 bg-transparent text-sm font-mono text-gray-300 focus:outline-none"
              />
              <button type="submit" className="p-1 hover:bg-white/10 rounded">
                <CheckCircle2 className="w-4 h-4 text-green-400" />
              </button>
            </form>
          ) : (
            <div 
              className="flex items-center gap-1 text-sm font-mono text-gray-300 cursor-pointer hover:text-white"
              onClick={() => setIsEditingPath(true)}
              title="Click to edit path (Ctrl+L)"
            >
              {breadcrumbs.length === 0 ? (
                <span>C:\\</span>
              ) : (
                breadcrumbs.map((crumb, index) => (
                  <span key={crumb.path} className="flex items-center">
                    {index > 0 && <ChevronRight className="w-3 h-3 mx-1 text-gray-500" />}
                    <button
                      onClick={(e) => { e.stopPropagation(); handleNavigate(crumb.path); }}
                      className="hover:text-primary-400 hover:bg-white/10 px-1 rounded transition-colors"
                    >
                      {crumb.label}
                    </button>
                  </span>
                ))
              )}
            </div>
          )}
        </div>
        
        {/* Refresh */}
        <button 
          onClick={() => loadDirectory(currentPath)} 
          className="p-2 hover:bg-white/10 rounded-lg transition-colors"
          title="Refresh (F5)"
        >
          <RefreshCw className="w-4 h-4 text-gray-400" />
        </button>
        
        {selectedFiles.size > 0 && (
          <div className="flex items-center gap-2 px-3 py-2 bg-primary-500/20 rounded-lg">
            <CheckCircle2 className="w-4 h-4 text-primary-400" />
            <span className="text-sm text-primary-400">{selectedFiles.size} selected</span>
          </div>
        )}
      </div>

      {/* Toolbar */}
      <div className="flex flex-col sm:flex-row gap-3">
        {/* Search */}
        <div className="relative flex-1">
          <Search className="absolute left-3 top-1/2 transform -translate-y-1/2 w-4 h-4 text-gray-400" />
          <input
            type="text"
            placeholder="Search files and folders..."
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            className="w-full pl-10 pr-4 py-2.5 bg-white/5 border border-white/10 rounded-lg text-sm text-white placeholder-gray-500 focus:outline-none focus:ring-2 focus:ring-primary-500"
          />
        </div>
        
        {/* Filter */}
        <div className="relative">
          <Filter className="absolute left-3 top-1/2 transform -translate-y-1/2 w-4 h-4 text-gray-400" />
          <select
            value={filterType}
            onChange={(e) => setFilterType(e.target.value)}
            className="pl-10 pr-8 py-2.5 bg-white/5 border border-white/10 rounded-lg text-sm text-white focus:outline-none focus:ring-2 focus:ring-primary-500 appearance-none cursor-pointer"
          >
            <option value="all">All Items</option>
            <option value="folders">Folders Only</option>
            <option value="files">Files Only</option>
            <option value="images">Images</option>
            <option value="videos">Videos</option>
            <option value="documents">Documents</option>
            <option value="audio">Audio</option>
            <option value="code">Code</option>
          </select>
        </div>
        
        {/* Sort */}
        <div className="relative">
          <SortAsc className="absolute left-3 top-1/2 transform -translate-y-1/2 w-4 h-4 text-gray-400" />
          <select
            value={sortBy}
            onChange={(e) => setSortBy(e.target.value as 'name' | 'size' | 'date')}
            className="pl-10 pr-8 py-2.5 bg-white/5 border border-white/10 rounded-lg text-sm text-white focus:outline-none focus:ring-2 focus:ring-primary-500 appearance-none cursor-pointer"
          >
            <option value="name">Sort by Name</option>
            <option value="size">Sort by Size</option>
            <option value="date">Sort by Date</option>
          </select>
        </div>
      </div>

      {/* Action Bar */}
      <div className="flex items-center gap-2 px-3 py-2 bg-white/5 rounded-lg">
        <button
          onClick={handleSelectAll}
          className="text-sm text-gray-400 hover:text-white transition-colors"
        >
          {selectedFiles.size === filteredFiles.length && filteredFiles.length > 0 ? 'Deselect All' : 'Select All'}
        </button>
        <span className="text-gray-600">|</span>
        <span className="text-sm text-gray-400">({filteredFiles.length} items)</span>
        
        {selectedFiles.size > 0 && (
          <>
            <span className="text-gray-600">|</span>
            <button onClick={handleCopy} className="p-1.5 hover:bg-white/10 rounded transition-colors" title="Copy (Ctrl+C)">
              <Copy className="w-4 h-4 text-gray-400" />
            </button>
            <button onClick={handleCut} className="p-1.5 hover:bg-white/10 rounded transition-colors" title="Cut (Ctrl+X)">
              <Scissors className="w-4 h-4 text-gray-400" />
            </button>
            <button 
              onClick={handleDelete} 
              className="p-1.5 hover:bg-red-500/20 rounded transition-colors"
              title="Delete (Delete)"
            >
              <Trash2 className="w-4 h-4 text-red-400" />
            </button>
          </>
        )}
        
        {clipboard && (
          <>
            <span className="text-gray-600">|</span>
            <button 
              onClick={handlePaste} 
              className="flex items-center gap-1 px-2 py-1 bg-primary-500/20 rounded text-sm text-primary-400 hover:bg-primary-500/30 transition-colors"
              title="Paste (Ctrl+V)"
            >
              <ClipboardPaste className="w-3 h-3" />
              Paste {clipboard.files.length}
            </button>
          </>
        )}
      </div>

      {/* File List */}
      <div className="glass-card overflow-hidden">
        {isLoading ? (
          <div className="flex items-center justify-center p-8">
            <Loader2 className="w-8 h-8 animate-spin text-primary-500" />
          </div>
        ) : (
          <div className="divide-y divide-white/10">
            {/* Header */}
            <div className="grid grid-cols-12 gap-4 px-4 py-3 bg-white/5 text-xs font-medium text-gray-400 uppercase tracking-wider">
              <div className="col-span-6">Name</div>
              <div className="col-span-2">Size</div>
              <div className="col-span-3">Modified</div>
              <div className="col-span-1"></div>
            </div>
            
            {/* Files */}
            <AnimatePresence>
              {filteredFiles.map((file) => (
                <motion.div
                  key={file.name}
                  initial={{ opacity: 0, y: -10 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, y: -10 }}
                  className={`grid grid-cols-12 gap-4 px-4 py-3 hover:bg-white/5 transition-colors cursor-pointer ${
                    selectedFiles.has(file.name) ? 'bg-primary-500/10 border-l-2 border-l-primary-500' : ''
                  }`}
                  onClick={(e) => {
                    if (e.ctrlKey || e.metaKey) {
                      handleFileSelect(file.name, true);
                    } else if (file.type === 'folder') {
                      handleNavigate(file.path);
                    } else {
                      handleFileSelect(file.name, false);
                    }
                  }}
                  onContextMenu={(e) => handleContextMenu(e, file)}
                >
                  <div className="col-span-6 flex items-center gap-3">
                    <button
                      onClick={(e) => { e.stopPropagation(); handleFileSelect(file.name, true); }}
                      className={`w-5 h-5 rounded border-2 flex items-center justify-center transition-colors ${
                        selectedFiles.has(file.name) ? 'bg-primary-500 border-primary-500 text-white' : 'border-gray-500 hover:border-primary-500'
                      }`}
                    >
                      {selectedFiles.has(file.name) && <CheckCircle2 className="w-3 h-3" />}
                    </button>
                    {getFileIcon(file)}
                    <span className="text-sm text-white truncate">{file.name}</span>
                  </div>
                  <div className="col-span-2 flex items-center text-sm text-gray-400">{formatSize(file.size)}</div>
                  <div className="col-span-3 flex items-center text-sm text-gray-400">{formatDate(file.modified)}</div>
                  <div className="col-span-1 flex items-center justify-end gap-1">
                    <button 
                      className="p-1 hover:bg-white/10 rounded transition-colors" 
                      onClick={(e) => { e.stopPropagation(); handlePreview(file); }}
                      title="Preview"
                    >
                      <Eye className="w-4 h-4 text-gray-400" />
                    </button>
                    <button 
                      className="p-1 hover:bg-white/10 rounded transition-colors" 
                      onClick={(e) => handleContextMenu(e, file)}
                    >
                      <MoreHorizontal className="w-4 h-4 text-gray-400" />
                    </button>
                  </div>
                </motion.div>
              ))}
            </AnimatePresence>
            
            {filteredFiles.length === 0 && (
              <div className="flex flex-col items-center justify-center p-8 text-gray-500">
                <Search className="w-12 h-12 mb-4 opacity-50" />
                <p>No files found matching your search</p>
              </div>
            )}
          </div>
        )}
      </div>

      {/* Context Menu */}
      <AnimatePresence>
        {contextMenu && (
          <motion.div
            initial={{ opacity: 0, scale: 0.95 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.95 }}
            className="fixed z-50 bg-gray-900 border border-white/10 rounded-lg shadow-xl py-2 min-w-[180px]"
            style={{ top: contextMenu.y, left: contextMenu.x }}
            onClick={() => setContextMenu(null)}
          >
            {contextMenu.file?.type === 'file' && (
              <>
                <button 
                  onClick={() => handleOpenFile(contextMenu.file!)}
                  className="w-full px-4 py-2 text-left text-sm text-gray-300 hover:bg-white/10 flex items-center gap-2"
                >
                  <Maximize2 className="w-4 h-4" />
                  Open
                </button>
                <button 
                  onClick={() => handlePreview(contextMenu.file!)}
                  className="w-full px-4 py-2 text-left text-sm text-gray-300 hover:bg-white/10 flex items-center gap-2"
                >
                  <Eye className="w-4 h-4" />
                  Preview
                </button>
                <div className="my-1 border-t border-white/10" />
              </>
            )}
            <button 
              onClick={() => handleCopy()}
              className="w-full px-4 py-2 text-left text-sm text-gray-300 hover:bg-white/10 flex items-center gap-2"
            >
              <Copy className="w-4 h-4" />
              Copy
            </button>
            <button 
              onClick={() => handleCut()}
              className="w-full px-4 py-2 text-left text-sm text-gray-300 hover:bg-white/10 flex items-center gap-2"
            >
              <Scissors className="w-4 h-4" />
              Cut
            </button>
            <button 
              onClick={() => handleRename(contextMenu.file!)}
              className="w-full px-4 py-2 text-left text-sm text-gray-300 hover:bg-white/10 flex items-center gap-2"
            >
              <Edit3 className="w-4 h-4" />
              Rename
            </button>
            <div className="my-1 border-t border-white/10" />
            <button 
              onClick={() => handleDelete()}
              className="w-full px-4 py-2 text-left text-sm text-red-400 hover:bg-red-500/10 flex items-center gap-2"
            >
              <Trash2 className="w-4 h-4" />
              Delete
            </button>
          </motion.div>
        )}
      </AnimatePresence>

      {/* File Preview Modal */}
      <AnimatePresence>
        {previewFile && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4"
            onClick={() => setPreviewFile(null)}
          >
            <motion.div
              initial={{ scale: 0.9, opacity: 0 }}
              animate={{ scale: 1, opacity: 1 }}
              exit={{ scale: 0.9, opacity: 0 }}
              className="glass-card w-full max-w-4xl max-h-[80vh] overflow-hidden"
              onClick={e => e.stopPropagation()}
            >
              {/* Preview Header */}
              <div className="flex items-center justify-between p-4 border-b border-white/10">
                <div className="flex items-center gap-3">
                  {getFileIcon(previewFile)}
                  <div>
                    <h3 className="font-medium">{previewFile.name}</h3>
                    <p className="text-sm text-gray-400">{formatSize(previewFile.size)}</p>
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <button 
                    onClick={() => handleOpenFile(previewFile)}
                    className="glass-button px-3 py-1.5 text-sm"
                  >
                    Open
                  </button>
                  <button 
                    onClick={() => setPreviewFile(null)}
                    className="p-2 hover:bg-white/10 rounded-lg transition-colors"
                  >
                    <X className="w-5 h-5" />
                  </button>
                </div>
              </div>

              {/* Preview Content */}
              <div className="p-4 overflow-auto max-h-[60vh]">
                {isLoadingPreview ? (
                  <div className="flex items-center justify-center py-12">
                    <Loader2 className="w-8 h-8 animate-spin text-primary-500" />
                  </div>
                ) : previewData ? (
                  <div className="space-y-4">
                    {/* Image Preview */}
                    {previewData.type === 'image' && previewData.thumbnail && (
                      <div className="flex justify-center">
                        <img 
                          src={previewData.thumbnail} 
                          alt={previewFile.name}
                          className="max-w-full max-h-[50vh] rounded-lg"
                        />
                      </div>
                    )}

                    {/* Text/Code Preview */}
                    {(previewData.type === 'text' || previewData.type === 'code') && previewData.content && (
                      <pre className="bg-black/30 p-4 rounded-lg overflow-x-auto text-sm font-mono text-gray-300">
                        {previewData.content.slice(0, 5000)}
                        {previewData.content.length > 5000 && (
                          <span className="text-gray-500">... (truncated)</span>
                        )}
                      </pre>
                    )}

                    {/* Video/Audio Info */}
                    {(previewData.type === 'video' || previewData.type === 'audio') && (
                      <div className="text-center py-8 text-gray-400">
                        <Video className="w-16 h-16 mx-auto mb-4 opacity-50" />
                        <p>Preview not available for this file type</p>
                        <button 
                          onClick={() => handleOpenFile(previewFile)}
                          className="mt-4 glass-button px-4 py-2"
                        >
                          Open with default app
                        </button>
                      </div>
                    )}

                    {/* Metadata */}
                    <div className="grid grid-cols-2 gap-4 p-4 bg-white/5 rounded-lg">
                      <div>
                        <p className="text-sm text-gray-400">Size</p>
                        <p className="font-medium">{formatSize(previewData.metadata.size)}</p>
                      </div>
                      <div>
                        <p className="text-sm text-gray-400">Type</p>
                        <p className="font-medium">{previewData.type}</p>
                      </div>
                      <div>
                        <p className="text-sm text-gray-400">Created</p>
                        <p className="font-medium">{previewData.metadata.created}</p>
                      </div>
                      <div>
                        <p className="text-sm text-gray-400">Modified</p>
                        <p className="font-medium">{previewData.metadata.modified}</p>
                      </div>
                      {previewData.metadata.hash && (
                        <div className="col-span-2">
                          <p className="text-sm text-gray-400">Hash (xxh3)</p>
                          <p className="font-mono text-sm">{previewData.metadata.hash}</p>
                        </div>
                      )}
                    </div>
                  </div>
                ) : (
                  <div className="text-center py-8 text-gray-400">
                    <FileText className="w-16 h-16 mx-auto mb-4 opacity-50" />
                    <p>Unable to load preview</p>
                  </div>
                )}
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>

      {/* Click outside to close context menu */}
      {contextMenu && (
        <div 
          className="fixed inset-0 z-40" 
          onClick={() => setContextMenu(null)}
        />
      )}
    </div>
  );
}
