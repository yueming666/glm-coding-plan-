import { GlmUsageData } from "../types";
import { Zap, Clock, AlertTriangle, CheckCircle2, RotateCcw } from "lucide-react";
import clsx from "clsx";

interface Props {
  usage: GlmUsageData | null;
}

export default function UsageCard({ usage }: Props) {
  if (!usage) {
    return (
      <div className="flex h-16 items-center justify-center rounded-lg border border-orange-100 bg-white shadow-sm">
        <div className="h-5 w-5 animate-spin rounded-full border-2 border-orange-200 border-t-orange-500" />
      </div>
    );
  }

  const tokenPercent = Math.min(Math.max(usage.tokens_percentage, 0), 100);
  const timePercent = Math.min(Math.max(usage.time_percentage, 0), 100);
  const tokenRemaining = 100 - tokenPercent;

  const getStatusColor = (p: number) => {
    if (p >= 100) return "text-red-600";
    if (p >= 80) return "text-orange-600";
    return "text-orange-500";
  };

  const getStatusBg = (p: number) => {
    if (p >= 100) return "bg-gradient-to-r from-red-500 to-red-600";
    if (p >= 80) return "bg-gradient-to-r from-orange-400 to-orange-500";
    return "bg-gradient-to-r from-orange-400 to-amber-500";
  };

  return (
    <div className="rounded-lg border border-orange-100 bg-gradient-to-r from-white to-orange-50/50 p-2.5 shadow-sm">
      <div className="flex items-center gap-4">
        {/* Token Limit */}
        <div className="flex-1">
          <div className="mb-1 flex items-center justify-between">
            <div className="flex items-center gap-1.5 text-slate-700">
              <Zap className="h-3.5 w-3.5 text-orange-500" />
              <span className="text-xs font-medium">Token</span>
            </div>
            <span className={clsx("text-xs font-bold", getStatusColor(tokenPercent))}>
              {tokenPercent.toFixed(1)}%
            </span>
          </div>
          <div className="h-1.5 w-full overflow-hidden rounded-full bg-orange-100">
            <div
              className={clsx("h-full rounded-full transition-all duration-500 ease-out", getStatusBg(tokenPercent))}
              style={{ width: `${tokenPercent}%` }}
            />
          </div>
          <div className="mt-0.5 text-[10px] text-slate-400 text-right">
            剩余 <span className="font-mono text-orange-600">{tokenRemaining.toFixed(1)}%</span>
          </div>
        </div>

        {/* Divider */}
        <div className="h-8 w-px bg-orange-200/50" />

        {/* MCP Limit */}
        <div className="flex-1">
          <div className="mb-1 flex items-center justify-between">
            <div className="flex items-center gap-1.5 text-slate-700">
              <Clock className="h-3.5 w-3.5 text-orange-500" />
              <span className="text-xs font-medium">MCP</span>
            </div>
            <span className={clsx("text-xs font-bold", getStatusColor(timePercent))}>
              {timePercent.toFixed(1)}%
            </span>
          </div>
          <div className="h-1.5 w-full overflow-hidden rounded-full bg-orange-100">
            <div
              className={clsx("h-full rounded-full transition-all duration-500 ease-out", getStatusBg(timePercent))}
              style={{ width: `${timePercent}%` }}
            />
          </div>
          <div className="mt-0.5 text-[10px] text-slate-400 text-right">
            <span className="font-mono text-orange-600">{usage.mcp_current}</span> / <span className="font-mono">{usage.mcp_total}</span>
          </div>
        </div>

        {/* Divider */}
        <div className="h-8 w-px bg-orange-200/50" />

        {/* Status & Reset Time */}
        <div className="flex items-center gap-3">
          <div className={clsx(
            "flex items-center gap-1 rounded-full px-2.5 py-1 text-xs font-medium",
            usage.is_exhausted
              ? "bg-red-100 text-red-700"
              : "bg-gradient-to-r from-orange-400 to-amber-400 text-white"
          )}>
            {usage.is_exhausted ? (
              <AlertTriangle className="h-3 w-3" />
            ) : (
              <CheckCircle2 className="h-3 w-3" />
            )}
            <span>{usage.is_exhausted ? "已耗尽" : "正常"}</span>
          </div>
          {usage.next_reset_time && (
            <div className="flex items-center gap-1 text-[10px] text-orange-500">
              <RotateCcw className="h-3 w-3" />
              <span>{new Date(usage.next_reset_time).toLocaleTimeString()}</span>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
