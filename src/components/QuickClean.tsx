import { useState, useEffect } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { invoke } from '@tauri-apps/api/core';
import { 
  Zap, 
  Trash2, 
  Clock, 
  Folder, 
  RotateCcw,
  AlertTriangle,
  CheckCircle2,
  HardDrive,
  X
} from 'lucide-react';

interface CleanableCategory {
  id: string;
  name: string;
  size: number;
  count: number;
  description: string;
  icon: React.ReactNode;
  selected: boolean;
}

interface CleanResult {
  cleaned_bytes: number;
  cleaned_files: number;
}

export function QuickClean() {
  const [categories, setCategories] = useState<CleanableCategory[]>([]);
  const [analyzing, setAnalyzing] = useState(false);
  const [cleaning, setCleaning] = useState(false);
  const [result, setResult] = useState<CleanResult | null>(null);
  const [showResult, setShowResult] = useState(false);
  const [totalRecoverable, setTotalRecoverable] = useState(0);

  const analyzeSpace = async () => {
    setAnalyzing(true);
    setResult(null);
    
    try {
      const data = await invoke<{
        temp_files: { size: number; count: number; name: string };
        total_recoverable: number;
        total_files: number;
      }>('analyze_cleanable_space');
      
      const cats: CleanableCategory[] = [
        {
          id: 'temp_files',
          name: 'Temporary Files',
          size: data.temp_files.size,
          count: data.temp_files.count,
          description: 'Windows temporary files older than 7 days',
          icon: <Clock className="w-5 h-5" />,
          selected: true,
        },
      ];
      
      setCategories(cats);
      setTotalRecoverable(data.total_recoverable);
    } catch (error) {
      console.error('Failed to analyze space:', error);
    } finally {
      setAnalyzing(false);
    }
  };

  const toggleCategory = (id: string) => {
    setCategories(prev => prev.map(cat => 
      cat.id === id ? { ...cat, selected: !cat.selected } : cat
    ));
    
    // Recalculate total
    const newTotal = categories
      .filter(c => c.id === id ? !c.selected : c.selected)
      .reduce((acc, cat) => acc + cat.size, 0);
    setTotalRecoverable(newTotal);
  };

  const runClean = async () => {
    const selectedIds = categories.filter(c => c.selected).map(c => c.id);
    if (selectedIds.length === 0) return;
    
    setCleaning(true);
    
    try {
      const result = await invoke<CleanResult>('quick_clean', { categories: selectedIds });
      setResult(result);
      setShowResult(true);
      
      // Refresh analysis
      await analyzeSpace();
    } catch (error) {
      console.error('Failed to clean:', error);
    } finally {
      setCleaning(false);
    }
  };

  useEffect(() => {
    analyzeSpace();
  }, []);

  const formatSize = (bytes: number): string => {
    if (bytes === 0) return '0 B';
    const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
    const i = Math.floor(Math.log(bytes) / Math.log(1024));
    return Math.round(bytes / Math.pow(1024, i) * 100) / 100 + ' ' + sizes[i];
  };

  const selectedSize = categories
    .filter(c => c.selected)
    .reduce((acc, cat) => acc + cat.size, 0);

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center gap-3">
          <div className="p-3 bg-green-500/20 rounded-lg">
            <Zap className="w-6 h-6 text-green-400" />
          </div>
          <div>
            <h3 className="text-lg font-semibold">Quick Clean</h3>
            <p className="text-sm text-gray-400">
              {formatSize(selectedSize)} can be recovered
            </p>
          </div>
        </div>
        
        <div className="flex gap-2">
          <button
            onClick={analyzeSpace}
            disabled={analyzing}
            className="glass-button p-2 disabled:opacity-50"
            title="Refresh analysis"
          >
            {analyzing ? (
              <RotateCcw className="w-4 h-4 animate-spin" />
            ) : (
              <RotateCcw className="w-4 h-4" />
            )}
          </button>
          
          <button
            onClick={runClean}
            disabled={cleaning || selectedSize === 0}
            className="glass-button flex items-center gap-2 px-4 py-2 bg-green-500/20 text-green-400 disabled:opacity-50 disabled:cursor-not-allowed"
          >
            {cleaning ? (
              <RotateCcw className="w-4 h-4 animate-spin" />
            ) : (
              <Trash2 className="w-4 h-4" />
            )}
            {cleaning ? 'Cleaning...' : 'Clean Now'}
          </button>
        </div>
      </div>

      {/* Categories */}
      <div className="space-y-2">
        {categories.length === 0 && !analyzing ? (
          <div className="text-center py-8 text-gray-400">
            <HardDrive className="w-12 h-12 mx-auto mb-4 opacity-50" />
            <p>No cleanable items found</p>
            <p className="text-sm">Your system looks clean!</p>
          </div>
        ) : (
          categories.map((cat) => (
            <motion.div
              key={cat.id}
              initial={{ opacity: 0, y: 10 }}
              animate={{ opacity: 1, y: 0 }}
              className={`flex items-center gap-4 p-4 bg-white/5 rounded-lg cursor-pointer transition-colors ${
                cat.selected ? 'ring-2 ring-green-500/50 bg-green-500/5' : ''
              }`}
              onClick={() => toggleCategory(cat.id)}
            >
              <input
                type="checkbox"
                checked={cat.selected}
                onChange={() => {}}
                className="w-5 h-5 rounded border-white/20 bg-white/5 text-green-500 focus:ring-green-500"
              />
              
              <div className="p-2 bg-green-500/20 rounded-lg text-green-400">
                {cat.icon}
              </div>
              
              <div className="flex-1">
                <h4 className="font-medium">{cat.name}</h4>
                <p className="text-sm text-gray-400">{cat.description}</p>
              </div>
              
              <div className="text-right">
                <p className="font-medium text-green-400">{formatSize(cat.size)}</p>
                <p className="text-xs text-gray-500">{cat.count} items</p>
              </div>
            </motion.div>
          ))
        )}
        
        {analyzing && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            className="flex items-center justify-center py-8 text-gray-400"
          >
            <RotateCcw className="w-6 h-6 animate-spin mr-2" />
            Analyzing...
          </motion.div>
        )}
      </div>

      {/* Result Modal */}
      <AnimatePresence>
        {showResult && result && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            className="fixed inset-0 bg-black/50 backdrop-blur-sm flex items-center justify-center z-50"
            onClick={() => setShowResult(false)}
          >
            <motion.div
              initial={{ scale: 0.9, opacity: 0 }}
              animate={{ scale: 1, opacity: 1 }}
              exit={{ scale: 0.9, opacity: 0 }}
              className="glass-card p-6 max-w-sm w-full mx-4 text-center"
              onClick={e => e.stopPropagation()}
            >
              <div className="p-4 bg-green-500/20 rounded-full w-fit mx-auto mb-4">
                <CheckCircle2 className="w-8 h-8 text-green-400" />
              </div>
              
              <h3 className="text-xl font-bold mb-2">Cleanup Complete!</h3>
              
              <div className="space-y-2 mb-6">
                <p className="text-3xl font-bold text-green-400">
                  {formatSize(result.cleaned_bytes)}
                </p>
                <p className="text-sm text-gray-400">
                  {result.cleaned_files} files removed
                </p>
              </div>
              
              <button
                onClick={() => setShowResult(false)}
                className="w-full glass-button py-2"
              >
                Done
              </button>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
