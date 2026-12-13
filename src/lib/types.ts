export interface MediaSessionSummary {
  app_id: string;
  label: string;
  title: string;
  is_playing: boolean;
}

export interface MediaSnapshot {
  active: boolean;
  app_id: string;
  app_label: string;
  title: string;
  artist: string;
  album: string;
  is_playing: boolean;
  position_secs: number;
  duration_secs: number;
  thumbnail_b64: string | null;
  accent_rgb: [number, number, number];
  sessions: MediaSessionSummary[];
}

export interface VolumeState {
  level: number;
  muted: boolean;
}

export interface MicState {
  muted: boolean;
}

export interface AudioDevice {
  id: string;
  name: string;
  is_default: boolean;
}

export interface AppAudioSession {
  pid: number;
  name: string;
  level: number;
  muted: boolean;
}

export interface PrivacyStatus {
  mic_active: boolean;
  mic_app: string | null;
  cam_active: boolean;
  cam_app: string | null;
}

export interface BluetoothBattery {
  name: string;
  battery: number;
}

export interface TopCulprit {
  name: string;
  pid: number;
  cpu_pct: number;
  mem_mb: number;
  proc_count: number;
}

export interface HealthReport {
  status: string;
  headline: string;
  suggestion: string;
  disk_c_free_gb: number;
  disk_c_total_gb: number;
  top_cpu: TopCulprit[];
  top_mem: TopCulprit[];
}

export interface SavedWindow {
  app: string;
  exe_path: string;
  title: string;
  x: number;
  y: number;
  w: number;
  h: number;
  maximized: boolean;
}

export interface WorkspacePreset {
  id: string;
  name: string;
  windows: SavedWindow[];
  saved_at: number;
}

export interface SystemVitals {
  cpu_pct: number;
  mem_used_gb: number;
  mem_total_gb: number;
  mem_pct: number;
  net_rx_kbps: number;
  net_tx_kbps: number;
}

export interface CaffeineState {
  mode: string;
  remaining_secs: number | null;
}

export interface BatteryInfo {
  percent: number;
  charging: boolean;
  has_battery: boolean;
}

export interface WifiInfo {
  connected: boolean;
  ssid: string;
  signal_pct: number;
}

export interface DevServer {
  port: number;
  pid: number;
  process: string;
  url: string;
}

export interface SearchHit {
  name: string;
  path: string;
  kind: string;
}

export interface ClipItem {
  id: number;
  content: string;
  kind: string;
  pinned: boolean;
  created_at: number;
}

export interface QuotaWindow {
  label: string;
  pct: number;
  detail: string;
  reset_text: string;
}

export interface ToolQuota {
  id: string;
  name: string;
  badge: string;
  subtitle: string;
  primary: QuotaWindow;
  secondary: QuotaWindow;
  today_usd: number;
  month_usd: number;
  has_activity: boolean;
}

export interface AiUsageSnapshot {
  month_spend_usd: number;
  month_forecast_usd: number;
  today_spend_usd: number;
  today_sessions: number;
  tools: ToolQuota[];
  updated_at: number;
}

export interface AgentStatus {
  agent_id: string;
  name: string;
  state: string;
  message: string;
  context_pct: number | null;
  cost_usd: number | null;
  updated_at: number;
}

export interface ApprovalItem {
  id: string;
  agent_id: string;
  agent_name: string;
  tool: string;
  summary: string;
  created_at: number;
}

export interface AgentsSnapshot {
  agents: AgentStatus[];
  approvals: ApprovalItem[];
  port: number;
  token_path: string;
}

export interface SavedCommand {
  id: string;
  label: string;
  cmd: string;
}

export interface NotificationItem {
  id: string;
  app: string;
  title: string;
  body: string;
  created_at: number;
  read: boolean;
}

export interface NotificationsSnapshot {
  items: NotificationItem[];
  unread: number;
  win_listener_status: string;
}

export type RailTab = 'home' | 'agents' | 'limits' | 'stats' | 'clipboard' | 'servers';
export type SubView = null | 'wifi' | 'bluetooth' | 'volume' | 'search' | 'settings';
export type ThemeMode = 'obsidian' | 'glass' | 'light';
export type ShellStyle = 'bar' | 'notch' | 'island';
export type PanelSize = 'small' | 'default' | 'large';
