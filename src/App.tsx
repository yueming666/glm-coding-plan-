import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import MainPanel from "./pages/MainPanel";
import FloatingBall from "./pages/FloatingBall";

function App() {
  const [windowLabel, setWindowLabel] = useState<string | null>(null);

  useEffect(() => {
    const win = getCurrentWindow();
    setWindowLabel(win.label);

    // 悬浮球窗口添加透明背景类
    if (win.label === "floating_ball") {
      document.documentElement.classList.add("transparent-window");
    }
  }, []);

  if (!windowLabel) return null;

  if (windowLabel === "floating_ball") {
    return <FloatingBall />;
  }

  return <MainPanel />;
}

export default App;
