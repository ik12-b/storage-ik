import { useState, useEffect } from 'react';
import { motion } from 'framer-motion';
import { invoke } from '@tauri-apps/api/core';
import { 
  Settings, 
  Folder, 
  Shield, 
  Database, 
  Monitor, 
  Palette, 
  Bell,
  Save,
  RotateCcw,
  CheckCircle2,
  AlertCircle,
  Trash2,
  Search,
  Plus,
  X,
  ChevronRight
} from 'lucide-react';

interface SettingsState {
  // Scan Settings
  excludeFolders: string[];
  maxScanDepth: number;
  scanThreadCount: number;
  hashAlgorithm: 'xxhash' | 'blake3' | 'none';
  
  // UI Settings
  theme: 'dark' | 'light' | 'auto';
  language: string;
  showNotifications: boolean;
  minimizeToTray: boolean;
  
  // Library Settings
  protectedLibraries: string[];
  autoDetectProjects: boolean;
  orphanThresholdDays: number;
  projectFolders: string[];
  
  // Overlay Settings
  overlayEnabled: boolean;
  overlayPosition: 'bottom-right' | 'bottom-left' | 'top-right' | 'top-left';
  overlayOpacity: number;
  overlayRefreshRate: number;
}

const DEFAULT_SETTINGS: SettingsState = {
  excludeFolders: ['C:\\Windows', 'C:\\Program Files', 'C:\\Program Files (x86)', 'node_modules', '.git'],
  maxScanDepth: 20,
  scanThreadCount: 4,
  hashAlgorithm: 'xxhash',
  theme: 'dark',
  language: 'en',
  showNotifications: true,
  minimizeToTray: true,
  protectedLibraries: [],
  autoDetectProjects: true,
  orphanThresholdDays: 90,
  projectFolders: ['C:\\Users\\%USERNAME%\\Projects', 'C:\\Projects'],
  overlayEnabled: false,
  overlayPosition: 'bottom-right',
  overlayOpacity: 0.8,
  overlayRefreshRate: 5,
};

export function SettingsPanel() {
  const [settings, setSettings] = useState<SettingsState>(DEFAULT_SETTINGS);
  const [activeTab, setActiveTab] = useState<'general' | 'scan' | 'library' | 'overlay'>('general');
  const [hasChanges, setHasChanges] = useState(false);
  const [saveStatus, setSaveStatus] = useState<'idle' | 'saving' | 'saved' | 'error'>('idle');
  const [newExcludeFolder, setNewExcludeFolder] = useState('');
  const [newProjectFolder, setNewProjectFolder] = useState('');

  useEffect(() => {
    loadSettings();
  }, []);

  const loadSettings = async () => {
    try {
      const saved = await invoke<string | null>('get_setting', { key: 'app_settings' });
      if (saved) {
        const parsed = JSON.parse(saved);
        setSettings({ ...DEFAULT_SETTINGS, ...parsed });
      }
    } catch (error) {
      console.error('Failed to load settings:', error);
    }
  };

  const saveSettings = async () => {
    setSaveStatus('saving');
    try {
      await invoke('set_setting', { 
        key: 'app_settings', 
        value: JSON.stringify(settings) 
      });
      setHasChanges(false);
      setSaveStatus('saved');
      setTimeout(() => setSaveStatus('idle'), 2000);
    } catch (error) {
      console.error('Failed to save settings:', error);
      setSaveStatus('error');
    }
  };

  const resetSettings = () => {
    if (confirm('Reset all settings to default?')) {
      setSettings(DEFAULT_SETTINGS);
      setHasChanges(true);
    }
  };

  const updateSetting = <K extends keyof SettingsState>(key: K, value: SettingsState[K]) => {
    setSettings(prev => ({ ...prev, [key]: value }));
    setHasChanges(true);
  };

  const addExcludeFolder = () => {
    if (newExcludeFolder && !settings.excludeFolders.includes(newExcludeFolder)) {
      updateSetting('excludeFolders', [...settings.excludeFolders, newExcludeFolder]);
      setNewExcludeFolder('');
    }
  };

  const removeExcludeFolder = (folder: string) => {
    updateSetting('excludeFolders', settings.excludeFolders.filter(f => f !== folder));
  };

  const addProjectFolder = () => {
    if (newProjectFolder && !settings.projectFolders.includes(newProjectFolder)) {
      updateSetting('projectFolders', [...settings.projectFolders, newProjectFolder]);
      setNewProjectFolder('');
    }
  };

  const removeProjectFolder = (folder: string) => {
    updateSetting('projectFolders', settings.projectFolders.filter(f => f !== folder));
  };

  const tabs = [
    { id: 'general', label: 'General', icon: Settings },
    { id: 'scan', label: 'Scanning', icon: Search },
    { id: 'library', label: 'Library', icon: Database },
    { id: 'overlay', label: 'Overlay', icon: Monitor },
  ];

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <h2 className="text-2xl font-bold flex items-center gap-2">
          <Settings className="w-6 h-6 text-gray-400" />
          Settings
        </h2>
        <div className="flex items-center gap-2">
          {hasChanges && (
            <span className="text-sm text-yellow-400 flex items-center gap-1">
              <AlertCircle className="w-4 h-4" />
              Unsaved changes
            </span>
          )}
          <button 
            onClick={resetSettings}
            className="glass-button flex items-center gap-2 px-3 py-2 text-sm"
          >
            <RotateCcw className="w-4 h-4" />
            Reset
          </button>
          <button 
            onClick={saveSettings}
            disabled={!hasChanges || saveStatus === 'saving'}
            className="glass-button flex items-center gap-2 px-4 py-2 bg-primary-500/20 text-primary-400 disabled:opacity-50"
          >
            {saveStatus === 'saving' ? (
              <RotateCcw className="w-4 h-4 animate-spin" />
            ) : saveStatus === 'saved' ? (
              <CheckCircle2 className="w-4 h-4" />
            ) : (
              <Save className="w-4 h-4" />
            )}
            {saveStatus === 'saved' ? 'Saved!' : saveStatus === 'saving' ? 'Saving...' : 'Save'}
          </button>
        </div>
      </div>

      {/* Tabs */}
      <div className="flex gap-2 p-1 bg-white/5 rounded-lg">
        {tabs.map((tab) => (
          <button
            key={tab.id}
            onClick={() => setActiveTab(tab.id as any)}
            className={`flex items-center gap-2 px-4 py-2 rounded-md text-sm transition-all ${
              activeTab === tab.id
                ? 'bg-primary-500 text-white'
                : 'text-gray-400 hover:text-white hover:bg-white/5'
            }`}
          >
            <tab.icon className="w-4 h-4" />
            {tab.label}
          </button>
        ))}
      </div>

      {/* Content */}
      <div className="glass-card p-6 space-y-6">
        {/* General Settings */}
        {activeTab === 'general' && (
          <div className="space-y-6">
            <div>
              <h3 className="text-lg font-medium mb-4 flex items-center gap-2">
                <Palette className="w-5 h-5 text-primary-400" />
                Appearance
              </h3>
              
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                <div>
                  <label className="block text-sm text-gray-400 mb-2">Theme</label>
                  <select
                    value={settings.theme}
                    onChange={(e) => updateSetting('theme', e.target.value as any)}
                    className="w-full bg-white/5 border border-white/10 rounded-lg px-3 py-2 text-sm focus:outline-none focus:border-primary-500"
                  >
                    <option value="dark">Dark</option>
                    <option value="light">Light</option>
                    <option value="auto">Auto (System)</option>
                  </select>
                </div>
                
                <div>
                  <label className="block text-sm text-gray-400 mb-2">Language</label>
                  <select
                    value={settings.language}
                    onChange={(e) => updateSetting('language', e.target.value)}
                    className="w-full bg-white/5 border border-white/10 rounded-lg px-3 py-2 text-sm focus:outline-none focus:border-primary-500"
                  >
                    <option value="en">English</option>
                    <option value="id">Indonesian</option>
                  </select>
                </div>
              </div>
            </div>

            <div className="border-t border-white/10 pt-6">
              <h3 className="text-lg font-medium mb-4 flex items-center gap-2">
                <Bell className="w-5 h-5 text-primary-400" />
                Notifications
              </h3>
              
              <div className="space-y-3">
                <label className="flex items-center justify-between p-3 bg-white/5 rounded-lg cursor-pointer hover:bg-white/10 transition-colors">
                  <span className="text-sm">Show Notifications</span>
                  <input
                    type="checkbox"
                    checked={settings.showNotifications}
                    onChange={(e) => updateSetting('showNotifications', e.target.checked)}
                    className="w-5 h-5 rounded border-white/20 bg-white/5 text-primary-500 focus:ring-primary-500"
                  />
                </label>
                
                <label className="flex items-center justify-between p-3 bg-white/5 rounded-lg cursor-pointer hover:bg-white/10 transition-colors">
                  <span className="text-sm">Minimize to System Tray</span>
                  <input
                    type="checkbox"
                    checked={settings.minimizeToTray}
                    onChange={(e) => updateSetting('minimizeToTray', e.target.checked)}
                    className="w-5 h-5 rounded border-white/20 bg-white/5 text-primary-500 focus:ring-primary-500"
                  />
                </label>
              </div>
            </div>
          </div>
        )}

        {/* Scan Settings */}
        {activeTab === 'scan' && (
          <div className="space-y-6">
            <div>
              <h3 className="text-lg font-medium mb-4 flex items-center gap-2">
                <Shield className="w-5 h-5 text-primary-400" />
                Scan Configuration
              </h3>
              
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-4 mb-6">
                <div>
                  <label className="block text-sm text-gray-400 mb-2">Max Scan Depth</label>
                  <input
                    type="number"
                    value={settings.maxScanDepth}
                    onChange={(e) => updateSetting('maxScanDepth', parseInt(e.target.value) || 20)}
                    min={1}
                    max={100}
                    className="w-full bg-white/5 border border-white/10 rounded-lg px-3 py-2 text-sm focus:outline-none focus:border-primary-500"
                  />
                </div>
                
                <div>
                  <label className="block text-sm text-gray-400 mb-2">Thread Count</label>
                  <input
                    type="number"
                    value={settings.scanThreadCount}
                    onChange={(e) => updateSetting('scanThreadCount', parseInt(e.target.value) || 4)}
                    min={1}
                    max={16}
                    className="w-full bg-white/5 border border-white/10 rounded-lg px-3 py-2 text-sm focus:outline-none focus:border-primary-500"
                  />
                </div>
                
                <div>
                  <label className="block text-sm text-gray-400 mb-2">Hash Algorithm</label>
                  <select
                    value={settings.hashAlgorithm}
                    onChange={(e) => updateSetting('hashAlgorithm', e.target.value as any)}
                    className="w-full bg-white/5 border border-white/10 rounded-lg px-3 py-2 text-sm focus:outline-none focus:border-primary-500"
                  >
                    <option value="xxhash">xxHash (Fast)</option>
                    <option value="blake3">BLAKE3 (Secure)</option>
                    <option value="none">None (Fastest)</option>
                  </select>
                </div>
              </div>
            </div>

            <div className="border-t border-white/10 pt-6">
              <h3 className="text-lg font-medium mb-4 flex items-center gap-2">
                <Folder className="w-5 h-5 text-primary-400" />
                Excluded Folders
              </h3>
              <p className="text-sm text-gray-400 mb-4">These folders will be skipped during scanning</p>
              
              <div className="space-y-2 mb-4">
                {settings.excludeFolders.map((folder) => (
                  <div key={folder} className="flex items-center justify-between p-3 bg-white/5 rounded-lg">
                    <span className="text-sm font-mono">{folder}</span>
                    <button 
                      onClick={() => removeExcludeFolder(folder)}
                      className="p-1.5 hover:bg-red-500/20 rounded transition-colors"
                    >
                      <Trash2 className="w-4 h-4 text-red-400" />
                    </button>
                  </div>
                ))}
              </div>
              
              <div className="flex gap-2">
                <input
                  type="text"
                  value={newExcludeFolder}
                  onChange={(e) => setNewExcludeFolder(e.target.value)}
                  placeholder="Add folder path..."
                  className="flex-1 bg-white/5 border border-white/10 rounded-lg px-3 py-2 text-sm focus:outline-none focus:border-primary-500"
                  onKeyPress={(e) => e.key === 'Enter' && addExcludeFolder()}
                />
                <button 
                  onClick={addExcludeFolder}
                  disabled={!newExcludeFolder}
                  className="glass-button px-3 py-2 disabled:opacity-50"
                >
                  <Plus className="w-4 h-4" />
                </button>
              </div>
            </div>
          </div>
        )}

        {/* Library Settings */}
        {activeTab === 'library' && (
          <div className="space-y-6">
            <div>
              <h3 className="text-lg font-medium mb-4 flex items-center gap-2">
                <Database className="w-5 h-5 text-primary-400" />
                Library Detection
              </h3>
              
              <div className="space-y-4">
                <label className="flex items-center justify-between p-3 bg-white/5 rounded-lg cursor-pointer hover:bg-white/10 transition-colors">
                  <div>
                    <span className="text-sm font-medium">Auto-detect Projects</span>
                    <p className="text-xs text-gray-400">Automatically scan for project folders</p>
                  </div>
                  <input
                    type="checkbox"
                    checked={settings.autoDetectProjects}
                    onChange={(e) => updateSetting('autoDetectProjects', e.target.checked)}
                    className="w-5 h-5 rounded border-white/20 bg-white/5 text-primary-500 focus:ring-primary-500"
                  />
                </label>
                
                <div>
                  <label className="block text-sm text-gray-400 mb-2">Orphan Threshold (Days)</label>
                  <input
                    type="number"
                    value={settings.orphanThresholdDays}
                    onChange={(e) => updateSetting('orphanThresholdDays', parseInt(e.target.value) || 90)}
                    min={7}
                    max={365}
                    className="w-full sm:w-48 bg-white/5 border border-white/10 rounded-lg px-3 py-2 text-sm focus:outline-none focus:border-primary-500"
                  />
                  <p className="text-xs text-gray-400 mt-1">
                    Libraries not modified for this many days will be marked as orphaned
                  </p>
                </div>
              </div>
            </div>

            <div className="border-t border-white/10 pt-6">
              <h3 className="text-lg font-medium mb-4 flex items-center gap-2">
                <Folder className="w-5 h-5 text-primary-400" />
                Project Folders to Scan
              </h3>
              
              <div className="space-y-2 mb-4">
                {settings.projectFolders.map((folder) => (
                  <div key={folder} className="flex items-center justify-between p-3 bg-white/5 rounded-lg">
                    <span className="text-sm font-mono">{folder}</span>
                    <button 
                      onClick={() => removeProjectFolder(folder)}
                      className="p-1.5 hover:bg-red-500/20 rounded transition-colors"
                    >
                      <Trash2 className="w-4 h-4 text-red-400" />
                    </button>
                  </div>
                ))}
              </div>
              
              <div className="flex gap-2">
                <input
                  type="text"
                  value={newProjectFolder}
                  onChange={(e) => setNewProjectFolder(e.target.value)}
                  placeholder="Add project folder path..."
                  className="flex-1 bg-white/5 border border-white/10 rounded-lg px-3 py-2 text-sm focus:outline-none focus:border-primary-500"
                  onKeyPress={(e) => e.key === 'Enter' && addProjectFolder()}
                />
                <button 
                  onClick={addProjectFolder}
                  disabled={!newProjectFolder}
                  className="glass-button px-3 py-2 disabled:opacity-50"
                >
                  <Plus className="w-4 h-4" />
                </button>
              </div>
            </div>
          </div>
        )}

        {/* Overlay Settings */}
        {activeTab === 'overlay' && (
          <div className="space-y-6">
            <div>
              <h3 className="text-lg font-medium mb-4 flex items-center gap-2">
                <Monitor className="w-5 h-5 text-primary-400" />
                Desktop Overlay
              </h3>
              
              <div className="space-y-4">
                <label className="flex items-center justify-between p-3 bg-white/5 rounded-lg cursor-pointer hover:bg-white/10 transition-colors">
                  <div>
                    <span className="text-sm font-medium">Enable Overlay</span>
                    <p className="text-xs text-gray-400">Show storage info on desktop</p>
                  </div>
                  <input
                    type="checkbox"
                    checked={settings.overlayEnabled}
                    onChange={(e) => updateSetting('overlayEnabled', e.target.checked)}
                    className="w-5 h-5 rounded border-white/20 bg-white/5 text-primary-500 focus:ring-primary-500"
                  />
                </label>
                
                <div className={settings.overlayEnabled ? '' : 'opacity-50 pointer-events-none'}>
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 mb-4">
                    <div>
                      <label className="block text-sm text-gray-400 mb-2">Position</label>
                      <select
                        value={settings.overlayPosition}
                        onChange={(e) => updateSetting('overlayPosition', e.target.value as any)}
                        className="w-full bg-white/5 border border-white/10 rounded-lg px-3 py-2 text-sm focus:outline-none focus:border-primary-500"
                      >
                        <option value="bottom-right">Bottom Right</option>
                        <option value="bottom-left">Bottom Left</option>
                        <option value="top-right">Top Right</option>
                        <option value="top-left">Top Left</option>
                      </select>
                    </div>
                    
                    <div>
                      <label className="block text-sm text-gray-400 mb-2">Refresh Rate (seconds)</label>
                      <input
                        type="number"
                        value={settings.overlayRefreshRate}
                        onChange={(e) => updateSetting('overlayRefreshRate', parseInt(e.target.value) || 5)}
                        min={1}
                        max={60}
                        className="w-full bg-white/5 border border-white/10 rounded-lg px-3 py-2 text-sm focus:outline-none focus:border-primary-500"
                      />
                    </div>
                  </div>
                  
                  <div>
                    <label className="block text-sm text-gray-400 mb-2">
                      Opacity: {Math.round(settings.overlayOpacity * 100)}%
                    </label>
                    <input
                      type="range"
                      min={0.1}
                      max={1}
                      step={0.05}
                      value={settings.overlayOpacity}
                      onChange={(e) => updateSetting('overlayOpacity', parseFloat(e.target.value))}
                      className="w-full"
                    />
                  </div>
                </div>
              </div>
            </div>
          </div>
        )}
      </div>

      {/* Keyboard Shortcuts Reference */}
      <div className="glass-card p-4">
        <h3 className="text-sm font-medium mb-3 text-gray-400">Keyboard Shortcuts</h3>
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 text-xs">
          <div className="flex items-center justify-between p-2 bg-white/5 rounded">
            <span>Ctrl + A</span>
            <span className="text-gray-400">Select All</span>
          </div>
          <div className="flex items-center justify-between p-2 bg-white/5 rounded">
            <span>Ctrl + C</span>
            <span className="text-gray-400">Copy</span>
          </div>
          <div className="flex items-center justify-between p-2 bg-white/5 rounded">
            <span>Ctrl + X</span>
            <span className="text-gray-400">Cut</span>
          </div>
          <div className="flex items-center justify-between p-2 bg-white/5 rounded">
            <span>Ctrl + V</span>
            <span className="text-gray-400">Paste</span>
          </div>
          <div className="flex items-center justify-between p-2 bg-white/5 rounded">
            <span>F5</span>
            <span className="text-gray-400">Refresh</span>
          </div>
          <div className="flex items-center justify-between p-2 bg-white/5 rounded">
            <span>F2</span>
            <span className="text-gray-400">Rename</span>
          </div>
          <div className="flex items-center justify-between p-2 bg-white/5 rounded">
            <span>Delete</span>
            <span className="text-gray-400">Delete</span>
          </div>
          <div className="flex items-center justify-between p-2 bg-white/5 rounded">
            <span>Ctrl + L</span>
            <span className="text-gray-400">Edit Path</span>
          </div>
        </div>
      </div>
    </div>
  );
}
