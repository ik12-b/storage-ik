import { useState, useEffect } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import {
  Terminal,
  Code2,
  Wrench,
  GitBranch,
  Package,
  Database,
  Box,
  FileCode,
  RefreshCw,
  Filter,
  ChevronDown,
  CheckCircle2,
  XCircle,
  ExternalLink,
  Copy,
  Search,
  Cpu,
  Globe,
  Shield,
  Container,
  Server,
  Monitor
} from 'lucide-react';

interface DevTool {
  name: string;
  command: string;
  version?: string;
  path?: string;
  is_installed: boolean;
  tool_type: string;
  detected_at: number;
}

const TOOL_ICONS: Record<string, typeof Terminal> = {
  'Language': Code2,
  'Compiler': Cpu,
  'Version Control': GitBranch,
  'Build Tool': Wrench,
  'Package Manager': Package,
  'Container': Box,
  'Database': Database,
  'Virtualization': Server,
  'Infrastructure': Globe,
  'Editor': Monitor,
  'Network Tool': Globe,
  'Security Tool': Shield,
  'JSON Tool': FileCode,
  'Media Tool': Monitor,
  'Assembler': Cpu,
};

const TOOL_COLORS: Record<string, string> = {
  'Language': 'bg-blue-500',
  'Compiler': 'bg-orange-500',
  'Version Control': 'bg-purple-500',
  'Build Tool': 'bg-green-500',
  'Package Manager': 'bg-yellow-500',
  'Container': 'bg-cyan-500',
  'Database': 'bg-pink-500',
  'Virtualization': 'bg-indigo-500',
  'Infrastructure': 'bg-teal-500',
  'Editor': 'bg-gray-500',
  'Network Tool': 'bg-sky-500',
  'Security Tool': 'bg-red-500',
  'JSON Tool': 'bg-lime-500',
  'Media Tool': 'bg-rose-500',
  'Assembler': 'bg-amber-500',
};

export function LibraryManager() {
  const [tools, setTools] = useState<DevTool[]>([]);
  const [isScanning, setIsScanning] = useState(false);
  const [filterType, setFilterType] = useState<string>('all');
  const [searchQuery, setSearchQuery] = useState('');
  const [expandedTool, setExpandedTool] = useState<string | null>(null);

  useEffect(() => {
    detectTools();
  }, []);

  const detectTools = async (forceRescan: boolean = false) => {
    setIsScanning(true);
    if (forceRescan) {
      setTools([]);
    }
    
    try {
      console.log('Detecting development tools...');
      const detectedTools = await invoke<DevTool[]>('detect_libraries', { 
        rootPath: '',
        forceRescan: forceRescan 
      });
      console.log('Detected tools:', detectedTools);
      setTools(detectedTools);
    } catch (error) {
      console.error('Failed to detect tools:', error);
      alert('Failed to detect tools: ' + error);
    } finally {
      setIsScanning(false);
    }
  };

  const copyToClipboard = (text: string) => {
    navigator.clipboard.writeText(text);
  };

  const openInExplorer = (path: string) => {
    const dir = path.replace(/\\[^\\]*$/, '');
    invoke('open_file', { path: dir });
  };

  const toolTypes = ['all', ...new Set(tools.map(t => t.tool_type))];

  const filteredTools = tools.filter(tool => {
    const matchesType = filterType === 'all' || tool.tool_type === filterType;
    const matchesSearch = searchQuery === '' || 
      tool.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
      tool.tool_type.toLowerCase().includes(searchQuery.toLowerCase());
    return matchesType && matchesSearch;
  });

  const groupedTools = filteredTools.reduce((acc, tool) => {
    if (!acc[tool.tool_type]) {
      acc[tool.tool_type] = [];
    }
    acc[tool.tool_type].push(tool);
    return acc;
  }, {} as Record<string, DevTool[]>);

  const installedCount = tools.length;

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-2xl font-bold text-white flex items-center gap-2">
            <Terminal className="w-6 h-6 text-blue-400" />
            Development Tools
          </h2>
          <p className="text-gray-400 mt-1">
            {isScanning 
              ? 'Scanning for installed tools...' 
              : `${installedCount} tools detected on your system`
            }
          </p>
        </div>
        <button
          onClick={() => detectTools(true)}
          disabled={isScanning}
          className="flex items-center gap-2 px-4 py-2 bg-blue-600 hover:bg-blue-500 
                     disabled:bg-gray-600 disabled:cursor-not-allowed
                     text-white rounded-lg transition-colors"
        >
          <RefreshCw className={`w-4 h-4 ${isScanning ? 'animate-spin' : ''}`} />
          {isScanning ? 'Scanning...' : 'Rescan'}
        </button>
      </div>

      {/* Stats */}
      {!isScanning && tools.length > 0 && (
        <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
          {toolTypes.filter(t => t !== 'all').map(type => {
            const count = tools.filter(t => t.tool_type === type).length;
            const Icon = TOOL_ICONS[type] || Terminal;
            return (
              <motion.div
                key={type}
                initial={{ opacity: 0, y: 20 }}
                animate={{ opacity: 1, y: 0 }}
                className="bg-gray-800 rounded-lg p-4"
              >
                <div className="flex items-center gap-3">
                  <div className={`p-2 rounded-lg ${TOOL_COLORS[type] || 'bg-gray-600'}`}>
                    <Icon className="w-5 h-5 text-white" />
                  </div>
                  <div>
                    <p className="text-2xl font-bold text-white">{count}</p>
                    <p className="text-sm text-gray-400">{type}</p>
                  </div>
                </div>
              </motion.div>
            );
          })}
        </div>
      )}

      {/* Filters */}
      <div className="flex flex-wrap items-center gap-4">
        <div className="relative">
          <Search className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4 text-gray-400" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search tools..."
            className="pl-10 pr-4 py-2 bg-gray-800 border border-gray-700 rounded-lg
                       text-white placeholder-gray-500 focus:outline-none focus:border-blue-500"
          />
        </div>

        <div className="flex items-center gap-2">
          <Filter className="w-4 h-4 text-gray-400" />
          <select
            value={filterType}
            onChange={(e) => setFilterType(e.target.value)}
            className="px-4 py-2 bg-gray-800 border border-gray-700 rounded-lg
                       text-white focus:outline-none focus:border-blue-500"
          >
            <option value="all">All Types</option>
            {toolTypes.filter(t => t !== 'all').map(type => (
              <option key={type} value={type}>{type}</option>
            ))}
          </select>
        </div>
      </div>

      {/* Tools Grid */}
      {isScanning ? (
        <div className="flex items-center justify-center py-20">
          <div className="text-center">
            <RefreshCw className="w-12 h-12 text-blue-400 animate-spin mx-auto mb-4" />
            <p className="text-gray-400">Scanning for development tools...</p>
          </div>
        </div>
      ) : tools.length === 0 ? (
        <div className="text-center py-20">
          <Terminal className="w-16 h-16 text-gray-600 mx-auto mb-4" />
          <p className="text-gray-400 text-lg">No development tools detected</p>
          <p className="text-gray-500 text-sm mt-2">
            Make sure your tools are installed and available in PATH
          </p>
        </div>
      ) : (
        <div className="space-y-6">
          {Object.entries(groupedTools).map(([type, typeTools]) => {
            const Icon = TOOL_ICONS[type] || Terminal;
            return (
              <motion.div
                key={type}
                initial={{ opacity: 0, y: 20 }}
                animate={{ opacity: 1, y: 0 }}
                className="bg-gray-800/50 rounded-xl overflow-hidden"
              >
                <div className="flex items-center gap-3 px-4 py-3 bg-gray-800 border-b border-gray-700">
                  <div className={`p-2 rounded-lg ${TOOL_COLORS[type] || 'bg-gray-600'}`}>
                    <Icon className="w-5 h-5 text-white" />
                  </div>
                  <h3 className="text-lg font-semibold text-white">{type}</h3>
                  <span className="px-2 py-1 bg-gray-700 rounded-full text-sm text-gray-300">
                    {typeTools.length}
                  </span>
                </div>

                <div className="divide-y divide-gray-700/50">
                  {typeTools.map((tool) => (
                    <motion.div
                      key={tool.name}
                      layout
                      className="p-4 hover:bg-gray-700/50 transition-colors cursor-pointer"
                      onClick={() => setExpandedTool(
                        expandedTool === tool.name ? null : tool.name
                      )}
                    >
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-3">
                          <CheckCircle2 className="w-5 h-5 text-green-400" />
                          <div>
                            <h4 className="font-medium text-white">{tool.name}</h4>
                            {tool.version && (
                              <p className="text-sm text-gray-400">{tool.version}</p>
                            )}
                          </div>
                        </div>
                        <ChevronDown 
                          className={`w-5 h-5 text-gray-400 transition-transform ${
                            expandedTool === tool.name ? 'rotate-180' : ''
                          }`} 
                        />
                      </div>

                      <AnimatePresence>
                        {expandedTool === tool.name && (
                          <motion.div
                            initial={{ height: 0, opacity: 0 }}
                            animate={{ height: 'auto', opacity: 1 }}
                            exit={{ height: 0, opacity: 0 }}
                            className="mt-4 pt-4 border-t border-gray-700 space-y-3"
                          >
                            {tool.path && (
                              <div className="flex items-start gap-2">
                                <span className="text-sm text-gray-400 w-16 shrink-0">Path:</span>
                                <code className="flex-1 text-sm text-blue-300 bg-gray-900 px-2 py-1 rounded break-all">
                                  {tool.path}
                                </code>
                                <button
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    copyToClipboard(tool.path!);
                                  }}
                                  className="p-1 hover:bg-gray-700 rounded"
                                  title="Copy path"
                                >
                                  <Copy className="w-4 h-4 text-gray-400" />
                                </button>
                                <button
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    openInExplorer(tool.path!);
                                  }}
                                  className="p-1 hover:bg-gray-700 rounded"
                                  title="Open in explorer"
                                >
                                  <ExternalLink className="w-4 h-4 text-gray-400" />
                                </button>
                              </div>
                            )}
                            <div className="flex items-center gap-2">
                              <span className="text-sm text-gray-400 w-16">Command:</span>
                              <code className="text-sm text-green-300 bg-gray-900 px-2 py-1 rounded">
                                {tool.command}
                              </code>
                            </div>
                          </motion.div>
                        )}
                      </AnimatePresence>
                    </motion.div>
                  ))}
                </div>
              </motion.div>
            );
          })}
        </div>
      )}
    </div>
  );
}
