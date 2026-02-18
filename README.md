# GLM Coding Plan Monitor

GLM API 配额监控工具，支持悬浮球显示和完整 GUI 界面。

## 技术栈

| 层级 | 技术 |
|------|------|
| 前端框架 | React 18 + TypeScript |
| 构建工具 | Vite 5 |
| CSS 框架 | TailwindCSS 3 |
| 桌面框架 | Tauri v2 |
| 后端语言 | Rust |
| HTTP 客户端 | reqwest (rustls-tls) |
| 图标库 | lucide-react |

## 项目结构

```
glm-monitor-gui/
├── index.html              # 入口 HTML
├── package.json            # Node.js 依赖配置
├── pnpm-lock.yaml          # pnpm 锁文件
├── vite.config.ts          # Vite 配置
├── tsconfig.json           # TypeScript 配置
├── postcss.config.js       # PostCSS 配置
├── tailwind.config.js      # TailwindCSS 配置
├── src/                    # 前端源代码
│   ├── main.tsx            # React 入口
│   ├── App.tsx             # 主应用组件
│   ├── types.ts            # TypeScript 类型定义
│   ├── pages/              # 页面组件
│   │   ├── MainPanel.tsx   # 主面板
│   │   └── FloatingBall.tsx # 悬浮球
│   ├── components/         # UI 组件
│   │   ├── ConfigPanel.tsx # 配置面板
│   │   ├── LogList.tsx     # 日志列表
│   │   └── UsageCard.tsx   # 用量显示卡片
│   └── styles/             # 样式文件
│       └── index.css       # TailwindCSS 入口
├── src-tauri/              # Tauri/Rust 后端
│   ├── tauri.conf.json     # Tauri 配置
│   ├── Cargo.toml          # Rust 依赖配置
│   ├── Cargo.lock          # Rust 依赖锁文件
│   ├── build.rs            # Rust 构建脚本
│   ├── src/                # Rust 源代码
│   │   ├── lib.rs          # 主库入口
│   │   └── main.rs         # 程序入口
│   ├── icons/              # 应用图标
│   ├── capabilities/       # Tauri v2 权限配置
│   ├── permissions/        # Tauri v2 权限定义
│   ├── gen/                # Tauri 自动生成文件
│   │   └── schemas/        # 权限 Schema
│   └── target-portable/    # 便携版构建输出
│       └── release/
│           └── glm_coding_plan助手/  # 最终可执行程序目录
│               ├── glm_coding_plan助手.exe
│               ├── config.toml
│               └── resources/
└── node_modules/           # Node.js 依赖
```

## 开发环境要求

- Node.js >= 18
- pnpm >= 8
- Rust >= 1.70
- Windows 10/11 (目标平台)

## 安装依赖

```bash
# 安装前端依赖
pnpm install

# Rust 依赖会在首次构建时自动安装
```

## 开发运行

```bash
# 启动开发服务器（热重载）
pnpm tauri dev
```

## 打包构建

```bash
# 完整打包（生成 EXE + MSI 安装包）
pnpm tauri build

# 构建产物位置：
# EXE: src-tauri/target/release/glm-monitor-gui.exe
# MSI: src-tauri/target/release/bundle/msi/
```

## 便携版程序目录

最终可执行程序位于：

```
src-tauri/target-portable/release/glm_coding_plan助手/
├── glm_coding_plan助手.exe  # 主程序
├── config.toml              # 配置文件
└── resources/               # 资源文件
    ├── config.toml
    └── icon.ico
```

## 配置说明

`config.toml` 配置文件示例：

```toml
[api]
enabled = true
api_key = "your-api-key"
base_url = "https://open.bigmodel.cn"
quota_url = "https://open.bigmodel.cn/api/monitor/usage/quota/limit"

[poll]
interval_secs = 30

[warmup]
enabled = false
cooldown_secs = 60

[ui]
floating_ball_enabled = true
```

## 功能特性

- Token 配额实时监控
- MCP (Model Calling Plan) 用量监控
- **悬浮球快捷显示（双击悬浮球可立即刷新用量）**
- 系统托盘运行
- 配额耗尽提醒
- 自动重置时间显示

## 使用说明

### 悬浮球操作
- **双击悬浮球**：立即刷新配额数据
- **拖拽悬浮球**：移动到任意位置（位置会自动保存）
- **右键托盘图标**：显示/隐藏主界面、切换悬浮球显示、退出程序

## 作者

月明丶

## 许可证

MIT
