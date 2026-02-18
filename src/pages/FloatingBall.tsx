import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { GlmUsageData } from "../types";

export default function FloatingBall() {
  const [usage, setUsage] = useState<GlmUsageData | null>(null);

  useEffect(() => {
    invoke<GlmUsageData | null>("get_usage").then(setUsage).catch(console.error);
    const unlisten = listen<GlmUsageData>("usage-update", (event) => setUsage(event.payload));
    return () => { unlisten.then((f) => f()); };
  }, []);

  const handleDoubleClick = async () => {
    await invoke("refresh_now");
    const latestUsage = await invoke<GlmUsageData | null>("get_usage");
    setUsage(latestUsage);
  };

  // Same formula as GUI: 100 - percentage
  const tokenPercent = Math.min(Math.max(usage?.tokens_percentage ?? 0, 0), 100);
  const timePercent = Math.min(Math.max(usage?.time_percentage ?? 0, 0), 100);
  const tokenRemaining = 100 - tokenPercent;
  const timeRemaining = 100 - timePercent;

  return (
    <div
      style={{
        position: "fixed",
        top: 0,
        left: 0,
        width: "100vw",
        height: "100vh",
        borderRadius: "50%",
        backgroundColor: "#f97316",
        display: "flex",
        flexDirection: "column",
        alignItems: "center",
        justifyContent: "center",
        cursor: "grab",
        userSelect: "none",
        WebkitAppRegion: "drag",
        margin: 0,
        padding: 0,
      } as React.CSSProperties}
      data-tauri-drag-region
      onDoubleClick={handleDoubleClick}
    >
      <span style={{ color: "white", fontWeight: "bold", fontSize: 15, lineHeight: 1 }}>
        {tokenRemaining.toFixed(1)}%
      </span>
      <span style={{ color: "rgba(255,255,255,0.8)", fontWeight: 500, fontSize: 11, lineHeight: 1, marginTop: 2 }}>
        {timeRemaining.toFixed(1)}%
      </span>
    </div>
  );
}
