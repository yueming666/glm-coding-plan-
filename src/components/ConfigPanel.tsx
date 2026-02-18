import { useState, useEffect } from "react";
import { AppConfig } from "../types";
import { Eye, EyeOff, Save } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";

interface Props {
  config: AppConfig | null;
  onSave: () => void;
}

type BaseUrlMode = "cn" | "global" | "custom";

const PRESET_BASE_URLS: Record<Exclude<BaseUrlMode, "custom">, string> = {
  cn: "https://open.bigmodel.cn",
  global: "https://z.ai",
};

function ensureUrl(raw: string): URL | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  try {
    return new URL(trimmed);
  } catch {
    try {
      return new URL(`https://${trimmed}`);
    } catch {
      return null;
    }
  }
}

function trimTrailingSlashes(url: string): string {
  return url.trim().replace(/\/+$/, "");
}

function buildQuotaUrlFromBase(baseUrl: string): string {
  const parsed = ensureUrl(baseUrl);
  if (!parsed) return "";
  return `${parsed.origin}/api/monitor/usage/quota/limit`;
}

function buildWarmupUrlFromBase(baseUrl: string): string {
  const parsed = ensureUrl(baseUrl);
  if (!parsed) return "";

  const origin = parsed.origin;
  const path = parsed.pathname.replace(/\/+$/, "");

  if (!path) {
    return `${origin}/api/coding/paas/v4/chat/completions`;
  }
  if (path.endsWith("/chat/completions")) {
    return `${origin}${path}`;
  }
  if (path === "/api/coding/paas/v4" || path === "/v1") {
    return `${origin}${path}/chat/completions`;
  }
  if (path === "/api/paas/v4") {
    return `${origin}/api/coding/paas/v4/chat/completions`;
  }
  return `${origin}${path}/chat/completions`;
}

function detectBaseUrlMode(baseUrl: string): BaseUrlMode {
  const host = ensureUrl(baseUrl)?.hostname.toLowerCase();
  if (!host) return "custom";
  if (host === "open.bigmodel.cn" || host === "dev.bigmodel.cn") return "cn";
  if (host === "z.ai" || host === "api.z.ai") return "global";
  return "custom";
}

export default function ConfigPanel({ config: initialConfig, onSave }: Props) {
  const [formData, setFormData] = useState<AppConfig | null>(initialConfig);
  const [saving, setSaving] = useState(false);
  const [apiKeyVisible, setApiKeyVisible] = useState(false);
  const [baseUrlMode, setBaseUrlMode] = useState<BaseUrlMode>(
    detectBaseUrlMode(initialConfig?.api.base_url ?? "")
  );

  useEffect(() => {
      setFormData(initialConfig);
      setBaseUrlMode(detectBaseUrlMode(initialConfig?.api.base_url ?? ""));
  }, [initialConfig]);

  if (!formData) return null;

  const handleChange = (section: keyof AppConfig, field: string, value: any) => {
    setFormData((prev) => {
      if (!prev) return null;
      return {
        ...prev,
        [section]: {
          // @ts-ignore
          ...prev[section],
          [field]: value,
        },
      };
    });
  };

  const updateBaseUrl = (nextBaseUrlRaw: string) => {
    const nextBaseUrl = trimTrailingSlashes(nextBaseUrlRaw);
    setBaseUrlMode(detectBaseUrlMode(nextBaseUrl));
    setFormData((prev) => {
      if (!prev) return null;
      const prevAutoQuota = buildQuotaUrlFromBase(prev.api.base_url);
      const nextAutoQuota = buildQuotaUrlFromBase(nextBaseUrl);
      const shouldFollowBase =
        !prev.api.quota_url.trim() || prev.api.quota_url.trim() === prevAutoQuota;

      return {
        ...prev,
        api: {
          ...prev.api,
          base_url: nextBaseUrl,
          quota_url: shouldFollowBase && nextAutoQuota ? nextAutoQuota : prev.api.quota_url,
        },
      };
    });
  };

  const handleBaseUrlModeChange = (mode: BaseUrlMode) => {
    setBaseUrlMode(mode);
    if (mode === "cn" || mode === "global") {
      updateBaseUrl(PRESET_BASE_URLS[mode]);
    }
  };

  const handleSave = async () => {
    if (!formData) return;
    setSaving(true);
    try {
      await invoke("save_config", { config: formData });
      onSave();
    } catch (e) {
      console.error(e);
      alert("保存失败: " + e);
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="h-full overflow-y-auto space-y-4 rounded-xl bg-white p-4 shadow-sm border border-slate-200">
      <h2 className="text-lg font-semibold text-slate-800">设置</h2>
      
      {/* API Config */}
      <div className="space-y-4">
        <h3 className="text-sm font-medium text-slate-500 uppercase tracking-wider">API 设置</h3>
        <div className="grid gap-4">
            <div className="flex items-center gap-2">
                <input 
                    type="checkbox" 
                    id="api_enabled"
                    checked={formData.api.enabled}
                    onChange={(e) => handleChange("api", "enabled", e.target.checked)}
                    className="h-4 w-4 rounded border-slate-300 text-blue-600 focus:ring-blue-500"
                />
                <label htmlFor="api_enabled" className="text-sm text-slate-700">启用 API 监控</label>
            </div>
            
            <div>
                <label className="mb-1 block text-sm font-medium text-slate-700">API Key</label>
                <div className="relative">
                    <input
                        type={apiKeyVisible ? "text" : "password"}
                        value={formData.api.api_key}
                        onChange={(e) => handleChange("api", "api_key", e.target.value)}
                        className="w-full rounded-lg border border-slate-300 px-3 py-2 pr-10 text-sm focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
                        placeholder="sk-..."
                        autoComplete="off"
                    />
                    <button
                        type="button"
                        onClick={() => setApiKeyVisible((v) => !v)}
                        className="absolute right-2 top-1/2 -translate-y-1/2 rounded-md p-1 text-slate-500 hover:bg-slate-100 hover:text-slate-700"
                        aria-label={apiKeyVisible ? "隐藏 API Key" : "显示 API Key"}
                        title={apiKeyVisible ? "隐藏" : "显示"}
                    >
                        {apiKeyVisible ? (
                            <EyeOff className="h-4 w-4" />
                        ) : (
                            <Eye className="h-4 w-4" />
                        )}
                    </button>
                </div>
            </div>
            
            <div>
                <label className="mb-1 block text-sm font-medium text-slate-700">Base URL</label>
                <select
                    value={baseUrlMode}
                    onChange={(e) => handleBaseUrlModeChange(e.target.value as BaseUrlMode)}
                    className="mb-2 w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
                >
                    <option value="cn">中国大陆接口（open.bigmodel.cn）</option>
                    <option value="global">海外接口（z.ai）</option>
                    <option value="custom">自定义 URL（中转站/代理）</option>
                </select>
                <input
                    type="text"
                    value={formData.api.base_url}
                    onChange={(e) => updateBaseUrl(e.target.value)}
                    className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
                    placeholder={
                      baseUrlMode === "custom"
                        ? "例如 https://relay.example.com 或 https://open.bigmodel.cn/api/coding/paas/v4"
                        : undefined
                    }
                />
                <p className="mt-1 text-xs text-slate-500 break-all">
                    预热接口将使用: {buildWarmupUrlFromBase(formData.api.base_url) || "无效 Base URL"}
                </p>
            </div>
             
             <div>
                <label className="mb-1 block text-sm font-medium text-slate-700">Quota URL（可选覆盖）</label>
                <input
                    type="text"
                    value={formData.api.quota_url}
                    onChange={(e) => handleChange("api", "quota_url", e.target.value)}
                    className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
                />
                <button
                    type="button"
                    onClick={() => handleChange("api", "quota_url", buildQuotaUrlFromBase(formData.api.base_url))}
                    className="mt-2 rounded-md border border-slate-300 px-2.5 py-1 text-xs text-slate-700 hover:bg-slate-50"
                >
                    按 Base URL 自动生成 Quota URL
                </button>
             </div>
        </div>
      </div>

      <hr className="border-slate-100" />

      {/* Poll Config */}
      <div className="space-y-4">
        <h3 className="text-sm font-medium text-slate-500 uppercase tracking-wider">轮询设置</h3>
        <div className="grid gap-4 sm:grid-cols-2">
            <div>
                <label className="mb-1 block text-sm font-medium text-slate-700">轮询间隔 (秒)</label>
                <input
                    type="number"
                    min="10"
                    value={formData.poll.interval_secs}
                    onChange={(e) => handleChange("poll", "interval_secs", parseInt(e.target.value) || 60)}
                    className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
                />
            </div>
        </div>
      </div>

       <hr className="border-slate-100" />

      {/* Warmup & UI Config */}
      <div className="space-y-4">
        <h3 className="text-sm font-medium text-slate-500 uppercase tracking-wider">预热与界面</h3>
        <div className="space-y-3">
            <div className="flex items-center gap-2">
                <input
                    type="checkbox"
                    id="warmup_enabled"
                    checked={formData.warmup.enabled}
                    onChange={(e) => handleChange("warmup", "enabled", e.target.checked)}
                    className="h-4 w-4 rounded border-slate-300 text-blue-600 focus:ring-blue-500"
                />
                <label htmlFor="warmup_enabled" className="text-sm text-slate-700">启用自动预热 (额度满时触发)</label>
            </div>
            <div className="flex items-center gap-2">
                <input
                    type="checkbox"
                    id="floating_ball_enabled"
                    checked={formData.ui.floating_ball_enabled}
                    onChange={(e) => {
                        handleChange("ui", "floating_ball_enabled", e.target.checked);
                        invoke("toggle_floating_ball", { show: e.target.checked });
                    }}
                    className="h-4 w-4 rounded border-slate-300 text-blue-600 focus:ring-blue-500"
                />
                <label htmlFor="floating_ball_enabled" className="text-sm text-slate-700">显示悬浮球</label>
            </div>
            <div>
                <label className="mb-1 block text-sm font-medium text-slate-700">预热冷却时间 (秒)</label>
                <input
                    type="number"
                    min="60"
                    value={formData.warmup.cooldown_secs}
                    onChange={(e) => handleChange("warmup", "cooldown_secs", parseInt(e.target.value) || 300)}
                    className="w-full rounded-lg border border-slate-300 px-3 py-2 text-sm focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
                />
            </div>
        </div>
      </div>

      <div className="pt-4">
        <button
          onClick={handleSave}
          disabled={saving}
          className="flex w-full items-center justify-center gap-2 rounded-lg bg-blue-600 px-4 py-2.5 font-medium text-white hover:bg-blue-700 focus:outline-none focus:ring-2 focus:ring-blue-500 focus:ring-offset-2 disabled:bg-blue-400"
        >
          <Save className="h-4 w-4" />
          {saving ? "保存中..." : "保存设置"}
        </button>
      </div>
    </div>
  );
}
