import { LogEntry } from "../types";
import clsx from "clsx";

interface Props {
  logs: LogEntry[];
}

export default function LogList({ logs }: Props) {
  return (
    <div className="bg-white p-0">
      <table className="min-w-full text-left text-sm">
        <thead className="sticky top-0 bg-slate-50 font-medium text-slate-500">
          <tr>
            <th className="px-2 py-1 w-24">时间</th>
            <th className="px-2 py-1 w-16">级别</th>
            <th className="px-2 py-1">内容</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-slate-100">
          {logs.map((log, i) => (
            <tr key={i} className="hover:bg-slate-50/50">
              <td className="whitespace-nowrap px-2 py-1 text-slate-500">
                 {/* Try to parse time, or display as is if failed */}
                 {(() => {
                    try {
                        return new Date(log.time).toLocaleTimeString();
                    } catch {
                        return log.time;
                    }
                 })()}
              </td>
              <td className="px-2 py-1">
                <span
                  className={clsx(
                    "inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium",
                    log.level === "Info" && "bg-blue-50 text-blue-700",
                    log.level === "Warn" && "bg-amber-50 text-amber-700",
                    log.level === "Error" && "bg-red-50 text-red-700"
                  )}
                >
                  {log.level === "Info" ? "信息" : log.level === "Warn" ? "警告" : "错误"}
                </span>
              </td>
              <td className="px-2 py-1 text-slate-700 break-all">{log.message}</td>
            </tr>
          ))}
          {logs.length === 0 && (
            <tr>
              <td colSpan={3} className="px-4 py-8 text-center text-slate-400">
                暂无日志
              </td>
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}
