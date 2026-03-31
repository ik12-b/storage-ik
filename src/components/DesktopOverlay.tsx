import { useState, useEffect } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { X, Minus, Maximize2, Cpu, HardDrive, Thermometer } from 'lucide-react';

interface SystemMetrics {
  cpu: number;
  memory: number;
  storage: number;
  temperature: number;
}

export function DesktopOverlay() {
  const [isVisible, setIsVisible] = useState(false);
  const [position, setPosition] = useState({ x: 20, y: 20 });
  const [isDragging, setIsDragging] = useState(false);
  const [dragStart, setDragStart] = useState({ x: 0, y: 0 });
  const [metrics, setMetrics] = useState<SystemMetrics>({
    cpu: 45,
    memory: 60,
    storage: 70,
    temperature: 42
  });

  // Simulate real-time metrics updates
  useEffect(() => {
    const interval = setInterval(() => {
      setMetrics(prev => ({
        cpu: Math.max(0, Math.min(100, prev.cpu + (Math.random() - 0.5) * 10)),
        memory: Math.max(0, Math.min(100, prev.memory + (Math.random() - 0.5) * 5)),
        storage: prev.storage, // Storage changes slowly
        temperature: Math.max(30, Math.min(80, prev.temperature + (Math.random() - 0.5) * 3))
      }));
    }, 2000);

    return () => clearInterval(interval);
  }, []);

  const handleMouseDown = (e: React.MouseEvent) => {
    setIsDragging(true);
    setDragStart({
      x: e.clientX - position.x,
      y: e.clientY - position.y
    });
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    if (isDragging) {
      setPosition({
        x: e.clientX - dragStart.x,
        y: e.clientY - dragStart.y
      });
    }
  };

  const handleMouseUp = () => {
    setIsDragging(false);
  };

  const getColor = (value: number) => {
    if (value > 80) return 'text-red-400';
    if (value > 60) return 'text-yellow-400';
    return 'text-green-400';
  };

  const getBgColor = (value: number) => {
    if (value > 80) return 'bg-red-500';
    if (value > 60) return 'bg-yellow-500';
    return 'bg-green-500';
  };

  return (
    <AnimatePresence>
      {isVisible && (
        <motion.div
          initial={{ opacity: 0, scale: 0.8 }}
          animate={{ opacity: 1, scale: 1 }}
          exit={{ opacity: 0, scale: 0.8 }}
          className="fixed z-50"
          style={{ left: position.x, top: position.y }}
        >
          <div 
            className="glass-card p-4 min-w-[200px] select-none cursor-move"
            onMouseDown={handleMouseDown}
            onMouseMove={handleMouseMove}
            onMouseUp={handleMouseUp}
            onMouseLeave={handleMouseUp}
          >
            {/* Header */}
            <div className="flex items-center justify-between mb-3">
              <span className="text-xs font-medium text-gray-400">System Monitor</span>
              <div className="flex items-center gap-1">
                <button 
                  onClick={() => setIsVisible(false)}
                  className="p-1 hover:bg-white/10 rounded transition-colors"
                >
                  <X className="w-3 h-3 text-gray-400" />
                </button>
              </div>
            </div>

            {/* Metrics */}
            <div className="space-y-3">
              {/* CPU */}
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <Cpu className="w-4 h-4 text-blue-400" />
                  <span className="text-xs text-gray-300">CPU</span>
                </div>
                <span className={`text-xs font-mono ${getColor(metrics.cpu)}`}>
                  {metrics.cpu.toFixed(0)}%
                </span>
              </div>
              <div className="w-full bg-gray-700 rounded-full h-1">
                <motion.div 
                  className={`h-1 rounded-full ${getBgColor(metrics.cpu)}`}
                  initial={{ width: 0 }}
                  animate={{ width: `${metrics.cpu}%` }}
                  transition={{ duration: 0.5 }}
                />
              </div>

              {/* Memory */}
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <div className="w-4 h-4 rounded bg-purple-500/20 flex items-center justify-center">
                    <span className="text-xs text-purple-400">M</span>
                  </div>
                  <span className="text-xs text-gray-300">RAM</span>
                </div>
                <span className={`text-xs font-mono ${getColor(metrics.memory)}`}>
                  {metrics.memory.toFixed(0)}%
                </span>
              </div>
              <div className="w-full bg-gray-700 rounded-full h-1">
                <motion.div 
                  className={`h-1 rounded-full ${getBgColor(metrics.memory)}`}
                  initial={{ width: 0 }}
                  animate={{ width: `${metrics.memory}%` }}
                  transition={{ duration: 0.5 }}
                />
              </div>

              {/* Storage */}
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <HardDrive className="w-4 h-4 text-cyan-400" />
                  <span className="text-xs text-gray-300">Disk</span>
                </div>
                <span className={`text-xs font-mono ${getColor(metrics.storage)}`}>
                  {metrics.storage.toFixed(0)}%
                </span>
              </div>
              <div className="w-full bg-gray-700 rounded-full h-1">
                <motion.div 
                  className={`h-1 rounded-full ${getBgColor(metrics.storage)}`}
                  initial={{ width: 0 }}
                  animate={{ width: `${metrics.storage}%` }}
                  transition={{ duration: 0.5 }}
                />
              </div>

              {/* Temperature */}
              <div className="flex items-center justify-between pt-2 border-t border-white/10">
                <div className="flex items-center gap-2">
                  <Thermometer className="w-4 h-4 text-red-400" />
                  <span className="text-xs text-gray-300">Temp</span>
                </div>
                <span className={`text-xs font-mono ${getColor(metrics.temperature)}`}>
                  {metrics.temperature.toFixed(0)}°C
                </span>
              </div>
            </div>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

// Toggle button component
export function OverlayToggle({ onToggle }: { onToggle: () => void }) {
  return (
    <button
      onClick={onToggle}
      className="glass-button flex items-center gap-2 px-4 py-2"
    >
      <Maximize2 className="w-4 h-4" />
      <span className="text-sm">Desktop Overlay</span>
    </button>
  );
}
