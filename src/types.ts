export interface GlmUsageData {
    tokens_percentage: number;
    time_percentage: number;
    mcp_current: number;
    mcp_total: number;
    tokens_remaining: number;
    time_remaining: number;
    next_reset_time?: number;
    is_exhausted: boolean;
}

export interface ApiConfig {
    enabled: boolean;
    api_key: string;
    base_url: string;
    quota_url: string;
}

export interface PollConfig {
    interval_secs: number;
}

export interface WarmupConfig {
    enabled: boolean;
    cooldown_secs: number;
}

export interface UiConfig {
    floating_ball_enabled: boolean;
}

export interface AppConfig {
    poll: PollConfig;
    warmup: WarmupConfig;
    ui: UiConfig;
    api: ApiConfig;
}

export type LogLevel = "Info" | "Warn" | "Error";

export interface LogEntry {
    time: string;
    level: LogLevel;
    message: string;
}
