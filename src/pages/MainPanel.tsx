import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { GlmUsageData, LogEntry, AppConfig } from "../types";
import { Settings, RefreshCw, Activity, Terminal, Flame, CircleDot, CircleDotDashed } from "lucide-react";
import UsageCard from "../components/UsageCard";
import ConfigPanel from "../components/ConfigPanel";
import LogList from "../components/LogList";
import clsx from "clsx";

export default function MainPanel() {
  const [activeTab, setActiveTab] = useState<"dashboard" | "config">("dashboard");
  const [usage, setUsage] = useState<GlmUsageData | null>(null);
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [config, setConfig] = useState<AppConfig | null>(null);

  const fetchData = async () => {
    try {
      const u = await invoke<GlmUsageData | null>("get_usage");
      setUsage(u);
      const c = await invoke<AppConfig>("get_config");
      setConfig(c);
    } catch (e) {
      console.error(e);
    }
  };

  useEffect(() => {
    fetchData();

    invoke<LogEntry[]>("get_logs")
      .then((entries) => {
        console.debug("[MainPanel] get_logs() ok", { count: entries.length });
        setLogs(entries.slice().reverse());
      })
      .catch((e) => {
        console.error("[MainPanel] get_logs() failed", e);
      });

    const unlistenUsage = listen<GlmUsageData>("usage-update", (event) => {
      console.debug("[MainPanel] usage-update", event.payload);
      setUsage(event.payload);
    });

    const unlistenLog = listen<LogEntry>("log-new", (event) => {
      console.debug("[MainPanel] log-new", event.payload);
      setLogs((prev) => [event.payload, ...prev].slice(0, 500));
    });

    return () => {
      unlistenUsage.then((f) => f());
      unlistenLog.then((f) => f());
    };
  }, []);

  const handleRefresh = async () => {
    await invoke("refresh_now");
  };

  const handleManualWarmup = async () => {
    try {
        const res = await invoke<string>("manual_warmup");
        alert(res);
    } catch (e) {
        alert(String(e));
    }
  };

  return (
    <div className="flex h-screen flex-col bg-slate-50 font-sans">
      {/* Header */}
      <header className="flex items-center justify-between border-b border-slate-200 bg-white px-4 py-3 shadow-sm">
        <div className="flex items-center gap-2">
            <Activity className="h-5 w-5 text-orange-500" />
            <h1 className="text-lg font-bold text-slate-800">glm coding plan助手</h1>
        </div>
        <div className="flex items-center gap-2">
            <button
                onClick={handleManualWarmup}
                className="rounded-lg p-2 text-slate-600 hover:bg-slate-100 hover:text-orange-600 transition-colors"
                title="手动预热"
            >
                <Flame className="h-5 w-5" />
            </button>
            <button
                onClick={handleRefresh}
                className="rounded-lg p-2 text-slate-600 hover:bg-slate-100 hover:text-blue-600 transition-colors"
                title="立即刷新"
            >
                <RefreshCw className="h-5 w-5" />
            </button>
            <button
                onClick={() => {
                    if (config) {
                        const newState = !config.ui.floating_ball_enabled;
                        setConfig({ ...config, ui: { ...config.ui, floating_ball_enabled: newState }});
                        invoke("toggle_floating_ball", { show: newState });
                    }
                }}
                className={clsx(
                    "rounded-lg p-2 transition-colors",
                    config?.ui?.floating_ball_enabled
                        ? "bg-purple-50 text-purple-600"
                        : "text-slate-600 hover:bg-slate-100 hover:text-purple-600"
                )}
                title={config?.ui?.floating_ball_enabled ? "隐藏悬浮球" : "显示悬浮球"}
            >
                {config?.ui?.floating_ball_enabled ? (
                    <CircleDot className="h-5 w-5" />
                ) : (
                    <CircleDotDashed className="h-5 w-5" />
                )}
            </button>
            <button
                onClick={() => setActiveTab(activeTab === "config" ? "dashboard" : "config")}
                className={clsx(
                    "rounded-lg p-2 transition-colors",
                    activeTab === "config"
                        ? "bg-blue-50 text-blue-600"
                        : "text-slate-600 hover:bg-slate-100 hover:text-blue-600"
                )}
                title="设置"
            >
                <Settings className="h-5 w-5" />
            </button>
        </div>
      </header>

      {/* Content */}
      <main className="flex-1 min-h-0 overflow-hidden p-4">
        {activeTab === "dashboard" ? (
            <div className="flex h-full min-h-0 flex-col gap-3">
                <div className="flex-shrink-0">
                    <UsageCard usage={usage} />
                </div>
                <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border border-slate-200 bg-white shadow-sm">
                    <div className="flex items-center border-b border-slate-100 px-4 py-2">
                        <Terminal className="mr-2 h-4 w-4 text-slate-500" />
                        <span className="font-medium text-slate-700">运行日志</span>
                    </div>
                    <div className="flex-1 min-h-0 overflow-y-auto">
                        <LogList logs={logs} />
                    </div>
                </div>
            </div>
        ) : (
            <ConfigPanel config={config} onSave={() => {
                fetchData();
                setActiveTab("dashboard");
            }} />
        )}
      </main>
    </div>
  );
}
