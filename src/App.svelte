<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import Glyph from './lib/Glyph.svelte';
  import RingGauge from './lib/gauges/RingGauge.svelte';
  import HomeView from './lib/views/HomeView.svelte';
  import AgentsView from './lib/views/AgentsView.svelte';
  import LimitsView from './lib/views/LimitsView.svelte';
  import StatsView from './lib/views/StatsView.svelte';
  import ClipboardView from './lib/views/ClipboardView.svelte';
  import ServersView from './lib/views/ServersView.svelte';
  import SystemSubView from './lib/views/SystemSubView.svelte';
  import { extractOtpCode, fmtTime } from './lib/transforms';
  import type {
    AgentsSnapshot,
    AiUsageSnapshot,
    AppAudioSession,
    AudioDevice,
    BatteryInfo,
    BluetoothBattery,
    CaffeineState,
    ClipItem,
    DevServer,
    HealthReport,
    MediaSnapshot,
    MicState,
    NotificationItem,
    NotificationsSnapshot,
    PanelSize,
    PrivacyStatus,
    RailTab,
    SavedCommand,
    ShellStyle,
    SubView,
    SystemVitals,
    ThemeMode,
    VolumeState,
    WifiInfo,
    WorkspacePreset,
  } from './lib/types';

  const WIN_W = 720;

  let tier = $state<'dormant' | 'peek' | 'panel'>('dormant');
  let activeRail = $state<RailTab>('home');
  let subView = $state<SubView>(null);
  let fullscreenActive = $state(false);
  let typingActive = $state(false);

  // Persisted Appearance (Liquid Glass + Floating Island default!)
  const savedTheme = localStorage.getItem('kuro.theme');
  let theme = $state<ThemeMode>(
    savedTheme === 'obsidian' || savedTheme === 'glass' || savedTheme === 'light'
      ? savedTheme
      : 'glass'
  );
  const savedShell = localStorage.getItem('kuro.shell');
  let shellStyle = $state<ShellStyle>(
    savedShell === 'bar' || savedShell === 'notch' || savedShell === 'island'
      ? savedShell
      : 'bar'
  );
  let accent = $state<string>(localStorage.getItem('kuro.accent') || '#10b981');
  let panelSize = $state<PanelSize>((localStorage.getItem('kuro.size') as PanelSize) || 'default');
  let hideFullscreen = $state<boolean>(localStorage.getItem('kuro.hideFs') !== 'false');

  // Live Clock
  let now = $state(new Date());
  const clockStr = $derived(
    now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: true }).toUpperCase()
  );
  const dateStr = $derived(
    now.toLocaleDateString([], { weekday: 'short', day: '2-digit', month: 'short' })
  );

  // Live Backend State
  let media = $state<MediaSnapshot>({
    active: false,
    app_id: '',
    app_label: '',
    title: '',
    artist: '',
    album: '',
    is_playing: false,
    position_secs: 0,
    duration_secs: 0,
    thumbnail_b64: null,
    accent_rgb: [30, 215, 96],
    sessions: [],
  });
  let spectrum = $state<number[]>([0.08, 0.08, 0.08, 0.08, 0.08, 0.08, 0.08, 0.08]);
  let volume = $state<VolumeState>({ level: 50, muted: false });
  let brightness = $state(75);
  let mic = $state<MicState>({ muted: false });
  let devices = $state<AudioDevice[]>([]);
  let inputDevices = $state<AudioDevice[]>([]);
  let appSessions = $state<AppAudioSession[]>([]);
  let battery = $state<BatteryInfo>({ percent: 100, charging: true, has_battery: false });
  let wifi = $state<WifiInfo>({ connected: true, ssid: '', signal_pct: 100 });
  let privacy = $state<PrivacyStatus>({ mic_active: false, mic_app: null, cam_active: false, cam_app: null });
  let caffeine = $state<CaffeineState>({ mode: 'off', remaining_secs: null });
  let vitals = $state<SystemVitals | null>(null);
  let health = $state<HealthReport | null>(null);
  let btDevices = $state<BluetoothBattery[]>([]);
  let clips = $state<ClipItem[]>([]);
  let aiUsage = $state<AiUsageSnapshot | null>(null);
  let usageLoading = $state(false);
  let workspaces = $state<WorkspacePreset[]>([]);
  let servers = $state<DevServer[]>([]);
  let commands = $state<SavedCommand[]>(JSON.parse(localStorage.getItem('kuro.commands') || '[]'));
  let agents = $state<AgentsSnapshot>({ agents: [], approvals: [], port: 47821, token_path: '' });
  let notifs = $state<NotificationsSnapshot>({ items: [], unread: 0, win_listener_status: 'unspecified' });
  let notifToast = $state<NotificationItem | null>(null);
  let notifTimer: ReturnType<typeof setTimeout> | null = null;

  // Focus Timer with Pause & Perimeter Progress Bezel (Reference Image 6)
  let timerSecs = $state(0);
  let timerTotal = $state(0);
  let timerPaused = $state(false);
  const timerPct = $derived(timerTotal > 0 ? Math.min(100, (timerSecs / timerTotal) * 100) : 0);

  let hudToast = $state<{ label: string; pct?: number; muted?: boolean } | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | null = null;
  let leaveTimer: ReturnType<typeof setTimeout> | null = null;

  const isHidden = $derived(hideFullscreen && fullscreenActive);
  const agentBadgeCount = $derived(
    agents.approvals.length + agents.agents.filter((a) => a.state !== 'done').length
  );
  const maxQuotaPct = $derived(
    aiUsage ? Math.max(0, ...aiUsage.tools.flatMap((t) => [t.primary.pct, t.secondary.pct])) : 0
  );
  const mediaBrand = $derived(
    media.app_label.toLowerCase().includes('spotify')
      ? 'spotify'
      : media.app_label.toLowerCase().includes('youtube')
        ? 'ytmusic'
        : 'music'
  );

  const panelDims = $derived(
    panelSize === 'small'
      ? { w: 536, h: 300 }
      : panelSize === 'large'
        ? { w: 660, h: 368 }
        : { w: 604, h: 332 }
  );

  const pillW = $derived(
    isHidden
      ? 0
      : tier === 'panel'
        ? panelDims.w
        : notifToast
          ? 384
          : hudToast
            ? 340
            : tier === 'peek'
              ? timerSecs > 0
                ? 356
                : media.active
                  ? 420
                  : 356
              : shellStyle === 'bar'
                ? timerSecs > 0 || media.is_playing || agentBadgeCount > 0 || notifs.unread > 0
                  ? 168
                  : 124
                : timerSecs > 0
                  ? 188
                  : media.is_playing
                    ? 206
                    : agentBadgeCount > 0
                      ? 186
                      : 138
  );

  const pillH = $derived(
    isHidden
      ? 0
      : tier === 'panel'
        ? panelDims.h
        : notifToast
          ? 60
          : hudToast
            ? 50
            : tier === 'peek'
              ? timerSecs > 0
                ? 104
                : 74
              : shellStyle === 'bar'
                ? timerSecs > 0 || media.is_playing || agentBadgeCount > 0 || notifs.unread > 0
                  ? 18
                  : 10
                : 34
  );

  const topOffset = $derived(shellStyle === 'island' ? 8 : 0);
  const borderRadius = $derived(
    shellStyle === 'island'
      ? tier === 'panel'
        ? '28px'
        : tier === 'peek'
          ? timerSecs > 0
            ? '30px'
            : '37px'
          : '999px'
      : tier === 'panel'
        ? '0 0 26px 26px'
        : tier === 'peek'
          ? '0 0 24px 24px'
          : notifToast || hudToast
            ? '0 0 20px 20px'
            : shellStyle === 'bar'
              ? '0 0 8px 8px'
              : '0 0 16px 16px'
  );

  // Sync theme + accent + localStorage
  $effect(() => {
    document.documentElement.setAttribute('data-theme', theme);
    document.documentElement.style.setProperty('--accent', accent);
    localStorage.setItem('kuro.theme', theme);
    localStorage.setItem('kuro.shell', shellStyle);
    localStorage.setItem('kuro.accent', accent);
    localStorage.setItem('kuro.size', panelSize);
    localStorage.setItem('kuro.hideFs', String(hideFullscreen));
  });

  $effect(() => {
    localStorage.setItem('kuro.commands', JSON.stringify(commands));
  });

  // Sync pixel-accurate Win32 click-through rect (tight vertical fit in dormant bar so Chrome tabs stay clickable!)
  $effect(() => {
    const padX = tier === 'dormant' && !notifToast && !hudToast ? 8 : 14;
    const padY = tier === 'dormant' && !notifToast && !hudToast ? 2 : 8;
    const x = Math.round((WIN_W - pillW) / 2) - padX;
    const w = pillW > 0 ? pillW + padX * 2 : 0;
    const h = pillH > 0 ? pillH + topOffset + padY : 0;
    invoke('set_hit_rect', { x, y: 0, w, h });
  });

  // Poll System Vitals & PC Health Explainer ONLY when Pulse tab is open
  $effect(() => {
    if (tier !== 'panel' || activeRail !== 'stats' || subView !== null) return;
    const pull = async () => {
      vitals = await invoke<SystemVitals>('get_vitals');
      health = await invoke<HealthReport>('get_health_report');
      caffeine = await invoke<CaffeineState>('get_caffeine');
    };
    pull();
    const id = setInterval(pull, 2500);
    return () => clearInterval(id);
  });

  // Countdown tick
  $effect(() => {
    if (timerSecs <= 0 || timerPaused) return;
    const id = setInterval(() => {
      timerSecs = Math.max(0, timerSecs - 1);
      if (timerSecs === 0) {
        timerTotal = 0;
        showToast('Timer complete');
      }
    }, 1000);
    return () => clearInterval(id);
  });

  function startTimer(secs: number) {
    timerSecs = secs;
    timerTotal = secs;
    timerPaused = false;
  }

  function showNotifBanner(item: NotificationItem) {
    notifToast = item;
    if (notifTimer) clearTimeout(notifTimer);
    notifTimer = setTimeout(() => {
      notifToast = null;
    }, 4200);
  }

  function showToast(label: string, pct?: number, muted?: boolean) {
    hudToast = { label, pct, muted };
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      hudToast = null;
    }, 1850);
  }

  function onEnterNotch() {
    if (leaveTimer) clearTimeout(leaveTimer);
    if (tier === 'dormant') {
      invoke('capture_prev_window');
      tier = 'peek';
    }
  }

  function onLeaveNotch() {
    if (typingActive) return;
    if (leaveTimer) clearTimeout(leaveTimer);
    leaveTimer = setTimeout(() => {
      if (!typingActive) {
        tier = 'dormant';
        subView = null;
      }
    }, 280);
  }

  function openPanel(rail?: RailTab, sub: SubView = null) {
    if (leaveTimer) clearTimeout(leaveTimer);
    if (tier !== 'panel') invoke('capture_prev_window');
    if (rail) activeRail = rail;
    subView = sub;
    tier = 'panel';
    refreshContext(activeRail, subView);
  }

  async function refreshContext(rail: RailTab, sub: SubView) {
    battery = await invoke<BatteryInfo>('get_battery');
    if (sub === 'wifi') {
      wifi = await invoke<WifiInfo>('get_wifi');
    } else if (sub === 'bluetooth') {
      btDevices = await invoke<BluetoothBattery[]>('get_bt_batteries');
    } else if (sub === 'volume') {
      volume = await invoke<VolumeState>('get_volume');
      brightness = await invoke<number>('get_brightness_level');
      devices = await invoke<AudioDevice[]>('get_audio_devices');
      inputDevices = await invoke<AudioDevice[]>('get_input_devices');
      appSessions = await invoke<AppAudioSession[]>('get_app_audio_sessions');
    } else if (rail === 'clipboard') {
      clips = await invoke<ClipItem[]>('list_clips', { query: '' });
    } else if (rail === 'limits') {
      refreshUsage();
    } else if (rail === 'agents' || rail === 'home') {
      agents = await invoke<AgentsSnapshot>('get_agents');
    } else if (rail === 'servers') {
      workspaces = await invoke<WorkspacePreset[]>('list_workspaces');
      servers = await invoke<DevServer[]>('get_dev_servers');
    }
  }

  async function refreshUsage() {
    if (usageLoading) return;
    usageLoading = true;
    try {
      aiUsage = await invoke<AiUsageSnapshot>('get_ai_usage');
    } finally {
      usageLoading = false;
    }
  }

  function handleTypingChange(active: boolean) {
    typingActive = active;
    invoke('set_typing_focus', { active });
  }

  async function onWheelNotch(e: WheelEvent) {
    if (tier === 'panel') return;
    e.preventDefault();
    const v = await invoke<VolumeState>('step_volume', { delta: e.deltaY < 0 ? 4 : -4 });
    volume = v;
    showToast(v.muted ? 'Muted' : `Volume ${v.level}%`, v.level, v.muted);
  }

  const subTitleMap: Record<Exclude<SubView, null>, string> = {
    wifi: 'Wi-Fi',
    bluetooth: 'Bluetooth',
    volume: 'Volume & Mixer',
    search: 'Search',
    settings: 'Settings',
  };

  // Perimeter timer SVG math for 356x104 capsule (Reference Image 6)
  const PERIM_W = 356;
  const PERIM_H = 104;
  const PERIM_LEN = 2 * (PERIM_W - 60) + 2 * (PERIM_H - 60) + 2 * Math.PI * 27;

  onMount(() => {
    const clockId = setInterval(() => {
      now = new Date();
    }, 10_000);
    const unsubs: Array<() => void> = [];

    (async () => {
      volume = await invoke<VolumeState>('get_volume');
      brightness = await invoke<number>('get_brightness_level');
      mic = await invoke<MicState>('get_mic');
      battery = await invoke<BatteryInfo>('get_battery');
      wifi = await invoke<WifiInfo>('get_wifi');
      devices = await invoke<AudioDevice[]>('get_audio_devices');
      inputDevices = await invoke<AudioDevice[]>('get_input_devices');
      agents = await invoke<AgentsSnapshot>('get_agents');
      notifs = await invoke<NotificationsSnapshot>('get_notifications');
      clips = await invoke<ClipItem[]>('list_clips', { query: '' });
      workspaces = await invoke<WorkspacePreset[]>('list_workspaces');
      servers = await invoke<DevServer[]>('get_dev_servers');
      refreshUsage();

      unsubs.push(
        await listen<MediaSnapshot>('kuro:media', (e) => (media = e.payload)),
        await listen<number[]>('kuro:spectrum', (e) => (spectrum = e.payload)),
        await listen<VolumeState>('kuro:volume', (e) => {
          volume = e.payload;
          showToast(e.payload.muted ? 'Muted' : `Volume ${e.payload.level}%`, e.payload.level, e.payload.muted);
        }),
        await listen<boolean>('kuro:fullscreen', (e) => {
          fullscreenActive = e.payload;
          if (e.payload && hideFullscreen) {
            tier = 'dormant';
            subView = null;
          }
        }),
        await listen<PrivacyStatus>('kuro:privacy', (e) => (privacy = e.payload)),
        await listen('kuro:toggle-dock', () => {
          if (tier === 'panel') {
            handleTypingChange(false);
            tier = 'dormant';
            subView = null;
          } else {
            openPanel('home', null);
          }
        }),
        await listen('kuro:force-collapse', () => {
          typingActive = false;
          tier = 'dormant';
          subView = null;
        }),
        await listen('kuro:clips-updated', async () => {
          if (tier === 'panel' && activeRail === 'clipboard') {
            clips = await invoke<ClipItem[]>('list_clips', { query: '' });
          }
        }),
        await listen<AgentsSnapshot>('kuro:agents', (e) => (agents = e.payload)),
        await listen('kuro:agent-alert', () => openPanel('agents', null)),
        await listen<NotificationsSnapshot>('kuro:notifs', (e) => (notifs = e.payload)),
        await listen<NotificationItem>('kuro:notif-toast', (e) => showNotifBanner(e.payload))
      );
    })();

    return () => {
      clearInterval(clockId);
      unsubs.forEach((u) => u());
    };
  });
</script>

<main
  oncontextmenu={(e) => e.preventDefault()}
  class="w-full h-full flex justify-center items-start bg-transparent pointer-events-none"
>
  {#if !isHidden}
    <div
      role="region"
      aria-label="Kuro Dynamic Island"
      onmouseenter={onEnterNotch}
      onmouseleave={onLeaveNotch}
      onwheel={onWheelNotch}
      class="relative flex items-start pointer-events-auto transition-[margin-top] duration-300"
      style="margin-top: {topOffset}px; transition-timing-function: var(--ease-fluid);"
    >
      {#if shellStyle === 'notch'}
        <svg width="18" height="16" viewBox="0 0 18 16" class="shrink-0 -mr-[1px]">
          <path d="M 0 0 L 18 0 L 18 16 C 18 6.5 10.5 0 0 0 Z" style="fill: {theme === 'light' ? '#fcfcfe' : '#000000'};" />
        </svg>
      {/if}

      <!-- Fluid Sculpted Obsidian / Liquid Glass Capsule -->
      <div
        class="relative overflow-hidden transition-[width,height,border-radius,box-shadow] duration-300"
        style="
          width: {pillW}px;
          height: {pillH}px;
          transition-timing-function: var(--ease-fluid);
          background: var(--notch-bg);
          backdrop-filter: var(--notch-backdrop);
          -webkit-backdrop-filter: var(--notch-backdrop);
          border-radius: {borderRadius};
          border: 1px solid var(--border-rim);
          border-top: {shellStyle === 'notch' ? 'none' : '1px solid var(--border-rim)'};
          box-shadow: var(--inset-rim), {tier === 'dormant' ? '0 8px 22px -6px rgba(0,0,0,0.62)' : 'var(--shadow)'};
        "
      >
        <!-- Liquid Glass Specular Top Caustic Sheen -->
        <div
          class="pointer-events-none absolute inset-0"
          style="background: var(--notch-sheen); border-radius: inherit;"
        ></div>

        {#if notifToast && tier !== 'panel'}
          {@const otp = extractOtpCode(`${notifToast.title} ${notifToast.body}`)}
          <!-- LIVE MESSAGE / NOTIFICATION BANNER (with 1-Click OTP Copy!) -->
          <div class="relative z-10 w-full h-full px-3.5 flex items-center justify-between gap-2.5">
            <button
              onclick={() => {
                notifToast = null;
                invoke('mark_notifications_read');
                openPanel('home', null);
              }}
              class="flex items-center gap-2.5 min-w-0 flex-1 text-left cursor-pointer"
            >
              <span
                class="w-9 h-9 rounded-full flex items-center justify-center shrink-0"
                style="background: color-mix(in srgb, var(--accent) 24%, transparent); color: var(--accent);"
              >
                <Glyph name="bell" size={16} />
              </span>
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-1.5">
                  <span class="text-[12px] font-bold truncate" style="color: var(--fg);">{notifToast.title || notifToast.app}</span>
                  <span class="text-[9.5px] font-semibold uppercase shrink-0" style="color: var(--accent);">{notifToast.app}</span>
                </div>
                {#if notifToast.body}
                  <div class="text-[11px] truncate mt-0.5" style="color: var(--fg-muted);">{notifToast.body}</div>
                {/if}
              </div>
            </button>
            {#if otp}
              <button
                onclick={() => {
                  invoke('copy_text', { text: otp });
                  notifToast = null;
                  showToast(`Copied OTP ${otp}`);
                }}
                class="px-2.5 py-1 rounded-full text-[11px] font-bold text-black cursor-pointer shrink-0"
                style="background: var(--accent);"
              >
                Copy {otp}
              </button>
            {/if}
            <button
              onclick={() => (notifToast = null)}
              class="w-7 h-7 rounded-full flex items-center justify-center hover:bg-white/10 cursor-pointer shrink-0"
              style="color: var(--fg-dim);"
            >
              <Glyph name="close" size={12} />
            </button>
          </div>

        {:else if hudToast && tier !== 'panel'}
          <!-- TRANSIENT HUD TOAST -->
          <div class="relative z-10 w-full h-full px-4 flex items-center gap-3">
            {#if hudToast.pct !== undefined}
              <span style="color: {hudToast.muted ? '#f43f5e' : 'var(--accent)'};">
                <Glyph name={hudToast.muted ? 'mute' : 'volume'} size={16} />
              </span>
              <div class="flex-1 h-1.5 rounded-full overflow-hidden" style="background: var(--surface-2);">
                <div
                  class="h-full rounded-full transition-all duration-100"
                  style="width: {hudToast.pct}%; background: {hudToast.muted ? '#f43f5e' : 'var(--accent)'};"
                ></div>
              </div>
              <span class="text-[12px] font-bold tabular-nums w-9 text-right" style="color: var(--fg);">
                {hudToast.pct}%
              </span>
            {:else}
              <span class="w-2 h-2 rounded-full shrink-0" style="background: var(--accent);"></span>
              <span class="text-[12px] font-semibold truncate" style="color: var(--fg);">{hudToast.label}</span>
            {/if}
          </div>

        {:else if tier === 'dormant'}
          {#if shellStyle === 'bar'}
            <!-- ULTRA-SLIM NON-INTRUSIVE SOLID TOP BAR (Never blocks Chrome tabs!) -->
            <button
              onclick={() => openPanel('home', null)}
              class="relative z-10 w-full h-full px-3 flex items-center justify-center gap-2 cursor-pointer"
              title="Hover or click to open Kuro"
            >
              {#if timerSecs > 0}
                <span class="w-1.5 h-1.5 rounded-full bg-amber-400"></span>
                <span class="text-[10px] font-bold tabular-nums text-amber-400 leading-none">{fmtTime(timerSecs)}</span>
              {:else if agentBadgeCount > 0}
                <span class="w-1.5 h-1.5 rounded-full bg-amber-400"></span>
                <span class="text-[10px] font-bold text-amber-400 leading-none">{agentBadgeCount} alert</span>
              {:else if notifs.unread > 0}
                <span class="w-1.5 h-1.5 rounded-full" style="background: var(--accent);"></span>
                <span class="text-[10px] font-bold leading-none" style="color: var(--fg);">{notifs.unread} msg</span>
              {:else if media.is_playing}
                <div class="flex items-end gap-[2px] h-2.5">
                  {#each spectrum.slice(0, 4) as bar}
                    <div
                      class="w-[2px] rounded-full"
                      style="height: {Math.max(3, Math.round(bar * 10))}px; background: rgb({media.accent_rgb[0]},{media.accent_rgb[1]},{media.accent_rgb[2]});"
                    ></div>
                  {/each}
                </div>
                <span class="text-[10px] font-semibold truncate max-w-[100px] leading-none" style="color: var(--fg-muted);">
                  {media.title || media.app_label}
                </span>
              {:else}
                <!-- Sleek minimal obsidian bar handle -->
                <span class="w-9 h-[3px] rounded-full" style="background: rgba(255,255,255,0.28);"></span>
              {/if}
            </button>
          {:else}
            <!-- TIER 0: LIVING DYNAMIC ISLAND CAPSULE (Reference Images 5 & 6 top!) -->
            <button
              onclick={() => openPanel('home', null)}
              class="relative z-10 w-full h-full px-3.5 flex items-center justify-between gap-2 cursor-pointer"
            >
              {#if timerSecs > 0}
                <RingGauge pct={timerPct} size={20} stroke={2.8} color="#f59e0b" showText={false} />
                <span class="text-[12.5px] font-bold tabular-nums text-amber-400">{fmtTime(timerSecs)}</span>
              {:else if media.is_playing}
                <div class="flex items-center gap-2">
                  <div class="flex items-end gap-[2px] h-3.5">
                    {#each spectrum.slice(0, 4) as bar}
                      <div
                        class="w-[2.5px] rounded-full transition-[height] duration-75"
                        style="height: {Math.max(4, Math.round(bar * 14))}px; background: rgb({media.accent_rgb[0]},{media.accent_rgb[1]},{media.accent_rgb[2]});"
                      ></div>
                    {/each}
                  </div>
                  <span class="text-[12px] font-semibold tabular-nums" style="color: var(--fg);">
                    {fmtTime(media.position_secs)}
                  </span>
                </div>
                <Glyph name={mediaBrand} size={18} />
              {:else if agentBadgeCount > 0}
                <span class="flex items-center gap-1.5 text-[11.5px] font-bold text-amber-400">
                  <Glyph name="agents" size={14} />
                  {agents.approvals.length > 0 ? 'Approve' : 'Working'}
                </span>
                <span class="px-1.5 py-0.5 rounded-full bg-amber-500 text-black text-[10px] font-bold">
                  {agentBadgeCount}
                </span>
              {:else}
                <span class="w-full text-center text-[12.5px] font-bold tracking-tight tabular-nums flex items-center justify-center gap-2" style="color: var(--fg);">
                  {clockStr}
                  {#if notifs.unread > 0}
                    <span class="w-2 h-2 rounded-full" style="background: var(--accent);"></span>
                  {:else if privacy.cam_active || privacy.mic_active}
                    <span class="w-2 h-2 rounded-full {privacy.cam_active ? 'bg-emerald-400' : 'bg-amber-400'}"></span>
                  {/if}
                </span>
              {/if}
            </button>
          {/if}

        {:else if tier === 'peek'}
          <!-- TIER 1: HOVER LIVE ACTIVITY ISLAND -->
          {#if timerSecs > 0}
            <!-- EXACT REFERENCE IMAGE 6: AMBER PERIMETER-BEZEL COUNTDOWN ISLAND -->
            <div class="relative z-10 w-full h-full flex items-center justify-between px-5">
              <svg
                class="pointer-events-none absolute inset-0 w-full h-full"
                viewBox="0 0 {PERIM_W} {PERIM_H}"
              >
                <rect
                  x="4"
                  y="4"
                  width={PERIM_W - 8}
                  height={PERIM_H - 8}
                  rx="26"
                  fill="none"
                  stroke="rgba(245,158,11,0.18)"
                  stroke-width="3.5"
                />
                <rect
                  x="4"
                  y="4"
                  width={PERIM_W - 8}
                  height={PERIM_H - 8}
                  rx="26"
                  fill="none"
                  stroke="#f59e0b"
                  stroke-width="3.5"
                  stroke-linecap="round"
                  stroke-dasharray={PERIM_LEN}
                  stroke-dashoffset={PERIM_LEN * (1 - timerPct / 100)}
                  style="transition: stroke-dashoffset 450ms linear;"
                />
              </svg>

              <button
                onclick={() => (timerPaused = !timerPaused)}
                class="relative z-10 w-12 h-12 rounded-full flex items-center justify-center transition active:scale-95 cursor-pointer"
                style="background: var(--surface-2); color: var(--fg);"
                title={timerPaused ? 'Resume' : 'Pause'}
              >
                <Glyph name={timerPaused ? 'play' : 'pause'} size={20} />
              </button>

              <button
                onclick={() => openPanel('home', null)}
                class="relative z-10 flex flex-col items-center cursor-pointer"
              >
                <span class="text-[28px] font-bold tabular-nums leading-none tracking-tight" style="color: var(--fg);">
                  {fmtTime(timerSecs)}
                </span>
                <span class="text-[11px] font-semibold mt-1" style="color: var(--fg-muted);">
                  {timerPaused ? 'Paused' : 'Focus Timer'}
                </span>
              </button>

              <button
                onclick={() => startTimer(0)}
                class="relative z-10 w-12 h-12 rounded-full bg-rose-500/25 text-rose-400 flex items-center justify-center hover:bg-rose-500/40 active:scale-95 transition cursor-pointer"
                title="Cancel timer"
              >
                <Glyph name="close" size={20} />
              </button>
            </div>

          {:else if media.active}
            <!-- EXACT REFERENCE IMAGE 5: SPOTIFY / DYNAMIC ISLAND MEDIA PILL -->
            <div class="relative z-10 w-full h-full px-3.5 flex items-center justify-between gap-3">
              <button
                onclick={() => openPanel('home', null)}
                class="flex items-center gap-3 min-w-0 flex-1 text-left cursor-pointer"
              >
                <div
                  class="w-11 h-11 rounded-2xl overflow-hidden shrink-0 flex items-center justify-center"
                  style="background: var(--surface-2); box-shadow: 0 6px 18px -4px rgba({media.accent_rgb[0]},{media.accent_rgb[1]},{media.accent_rgb[2]},0.55);"
                >
                  {#if media.thumbnail_b64}
                    <img src={media.thumbnail_b64} alt="" class="w-full h-full object-cover" />
                  {:else}
                    <Glyph name={mediaBrand} size={22} />
                  {/if}
                </div>

                {#if media.is_playing}
                  <div class="flex items-center gap-1.5 shrink-0">
                    <div class="flex items-end gap-[2px] h-4">
                      {#each spectrum.slice(0, 4) as bar}
                        <div
                          class="w-[2.5px] rounded-full transition-[height] duration-75"
                          style="height: {Math.max(4, Math.round(bar * 16))}px; background: rgb({media.accent_rgb[0]},{media.accent_rgb[1]},{media.accent_rgb[2]});"
                        ></div>
                      {/each}
                    </div>
                    <span class="text-[11px] font-semibold tabular-nums" style="color: var(--fg-muted);">
                      {fmtTime(media.position_secs)}
                    </span>
                  </div>
                {/if}

                <div class="min-w-0 flex-1">
                  <div class="text-[13px] font-bold truncate leading-tight" style="color: var(--fg);">
                    {media.title || media.app_label}
                  </div>
                  <div class="text-[11px] truncate mt-0.5" style="color: var(--fg-muted);">
                    {media.artist || media.app_label}
                  </div>
                </div>
              </button>

              <div class="flex items-center gap-2 shrink-0">
                <button
                  onclick={() => invoke('media_cmd', { action: 'play_pause', seekSecs: null })}
                  class="w-9 h-9 rounded-full flex items-center justify-center transition active:scale-95 cursor-pointer"
                  style="background: var(--surface-2); color: var(--fg);"
                  title={media.is_playing ? 'Pause' : 'Play'}
                >
                  <Glyph name={media.is_playing ? 'pause' : 'play'} size={15} />
                </button>
                <button
                  onclick={() => openPanel('home', null)}
                  class="cursor-pointer transition hover:scale-105"
                  title="Open full controls"
                >
                  <Glyph name={mediaBrand} size={28} />
                </button>
              </div>
            </div>

          {:else}
            <!-- Idle Hover Peek: Clock + Live AI Limit Ring + Quick Open -->
            <div class="relative z-10 w-full h-full px-4 flex items-center justify-between gap-3">
              <button onclick={() => openPanel('home', null)} class="text-left cursor-pointer">
                <div class="text-[15px] font-bold tabular-nums leading-tight" style="color: var(--fg);">{clockStr}</div>
                <div class="text-[10.5px]" style="color: var(--fg-muted);">{dateStr}</div>
              </button>

              <div class="flex items-center gap-2.5">
                {#if aiUsage}
                  <button
                    onclick={() => openPanel('limits', null)}
                    class="flex items-center gap-2 px-2.5 py-1 rounded-full cursor-pointer transition hover:bg-[var(--surface-hover)]"
                    style="background: var(--surface);"
                    title="AI Limits & Spend"
                  >
                    <RingGauge pct={maxQuotaPct} size={24} stroke={3} showText={false} />
                    <span class="text-[11px] font-bold tabular-nums" style="color: var(--fg);">
                      ${aiUsage.today_spend_usd.toFixed(1)}
                    </span>
                  </button>
                {/if}
                <button
                  onclick={() => openPanel('home', null)}
                  class="px-3.5 py-1.5 rounded-full text-[11.5px] font-bold cursor-pointer transition hover:opacity-90"
                  style="background: var(--fg); color: var(--notch-bg);"
                >
                  Open
                </button>
              </div>
            </div>
          {/if}

        {:else}
          <!-- TIER 2: FULL HARDWARE INSTRUMENT COMMAND CENTER -->
          <div class="relative z-10 w-full h-full flex flex-col">
            <header
              class="h-11 px-4 flex items-center justify-between shrink-0 border-b"
              style="border-color: var(--border);"
            >
              {#if subView}
                <button
                  onclick={() => {
                    handleTypingChange(false);
                    subView = null;
                  }}
                  class="flex items-center gap-1.5 text-[12.5px] font-bold cursor-pointer"
                  style="color: var(--fg);"
                >
                  <Glyph name="back" size={14} />
                  <span>{subTitleMap[subView]}</span>
                </button>
              {:else}
                <div class="flex items-center gap-2 text-[12.5px] tabular-nums">
                  <span class="font-medium" style="color: var(--fg-muted);">{dateStr}</span>
                  <span class="font-bold" style="color: var(--fg);">{clockStr}</span>
                </div>
              {/if}

              <!-- Crisp Solid Top-Bar Controls -->
              <div class="flex items-center gap-1">
                <button
                  onclick={() => openPanel(activeRail, subView === 'wifi' ? null : 'wifi')}
                  class="w-7 h-7 rounded-full flex items-center justify-center transition cursor-pointer"
                  style="background: {subView === 'wifi' ? 'var(--surface-2)' : 'transparent'}; color: {wifi.connected ? 'var(--fg)' : 'var(--fg-dim)'};"
                  title="Wi-Fi"
                >
                  <Glyph name="wifi" size={14} />
                </button>
                <button
                  onclick={() => openPanel(activeRail, subView === 'bluetooth' ? null : 'bluetooth')}
                  class="w-7 h-7 rounded-full flex items-center justify-center transition cursor-pointer"
                  style="background: {subView === 'bluetooth' ? 'var(--surface-2)' : 'transparent'}; color: var(--fg);"
                  title="Bluetooth"
                >
                  <Glyph name="bluetooth" size={14} />
                </button>
                <button
                  onclick={() => openPanel(activeRail, subView === 'volume' ? null : 'volume')}
                  class="w-7 h-7 rounded-full flex items-center justify-center transition cursor-pointer"
                  style="background: {subView === 'volume' ? 'var(--surface-2)' : 'transparent'}; color: {volume.muted ? '#f43f5e' : 'var(--fg)'};"
                  title="Volume & Mixer"
                >
                  <Glyph name={volume.muted ? 'mute' : 'volume'} size={14} />
                </button>

                {#if battery.has_battery}
                  <div class="flex items-center gap-1 px-1.5 text-[11px] font-bold tabular-nums" style="color: var(--fg);">
                    <span style="color: {battery.charging ? 'var(--accent)' : 'var(--fg)'};">
                      <Glyph name={battery.charging ? 'bolt' : 'battery'} size={13} />
                    </span>
                    <span>{battery.percent}%</span>
                  </div>
                {/if}

                <button
                  onclick={() => openPanel(activeRail, subView === 'search' ? null : 'search')}
                  class="w-7 h-7 rounded-full flex items-center justify-center transition cursor-pointer"
                  style="background: {subView === 'search' ? 'var(--surface-2)' : 'transparent'}; color: var(--fg);"
                  title="Search"
                >
                  <Glyph name="search" size={14} />
                </button>
                <button
                  onclick={() => openPanel(activeRail, subView === 'settings' ? null : 'settings')}
                  class="w-7 h-7 rounded-full flex items-center justify-center transition cursor-pointer"
                  style="background: {subView === 'settings' ? 'var(--surface-2)' : 'transparent'}; color: var(--fg);"
                  title="Settings (Liquid Glass / Obsidian / Light)"
                >
                  <Glyph name="settings" size={14} />
                </button>
              </div>
            </header>

            <div class="flex-1 min-h-0 flex">
              {#if subView}
                <div class="flex-1 min-w-0 p-3.5">
                  <SystemSubView
                    view={subView}
                    {wifi}
                    {btDevices}
                    {volume}
                    {brightness}
                    {devices}
                    {inputDevices}
                    {appSessions}
                    {theme}
                    {shellStyle}
                    {accent}
                    size={panelSize}
                    {hideFullscreen}
                    onWifiChange={(w) => (wifi = w)}
                    onVolumeChange={(v) => (volume = v)}
                    onBrightnessChange={(b) => (brightness = b)}
                    onDevicesChange={(d) => (devices = d)}
                    onInputDevicesChange={(d) => (inputDevices = d)}
                    onSessionsChange={(s) => (appSessions = s)}
                    onThemeChange={(t) => (theme = t)}
                    onShellStyleChange={(s) => (shellStyle = s)}
                    onAccentChange={(c) => (accent = c)}
                    onSizeChange={(s) => (panelSize = s)}
                    onHideFullscreenChange={(v) => (hideFullscreen = v)}
                    onTypingChange={handleTypingChange}
                    onToast={(m) => showToast(m)}
                  />
                </div>
              {:else}
                <!-- Left Solid-Glyph Vertical Rail -->
                <nav
                  class="w-13 py-2.5 flex flex-col items-center justify-between border-r shrink-0"
                  style="border-color: var(--border);"
                >
                  <div class="flex flex-col items-center gap-1.5">
                    {#each [
                      { id: 'home', label: 'Overview', glyph: 'home', badge: 0, warn: false },
                      { id: 'agents', label: 'Coding Agents', glyph: 'agents', badge: agentBadgeCount, warn: false },
                      { id: 'limits', label: 'AI Limits (AGY / Claude / Codex / Cursor)', glyph: 'limits', badge: 0, warn: maxQuotaPct >= 80 },
                      { id: 'stats', label: 'System Pulse', glyph: 'pulse', badge: 0, warn: false },
                      { id: 'clipboard', label: 'Clipboard', glyph: 'clipboard', badge: 0, warn: false },
                      { id: 'servers', label: 'Dev Servers', glyph: 'servers', badge: servers.length, warn: false },
                    ] as item}
                      <button
                        onclick={() => {
                          activeRail = item.id as RailTab;
                          refreshContext(activeRail, null);
                        }}
                        class="relative w-9 h-9 rounded-full flex items-center justify-center transition cursor-pointer"
                        style="background: {activeRail === item.id ? 'var(--fg)' : 'transparent'}; color: {activeRail === item.id ? 'var(--notch-bg)' : 'var(--fg-dim)'};"
                        title={item.label}
                      >
                        <Glyph name={item.glyph} size={16} />
                        {#if item.badge > 0}
                          <span
                            class="absolute -top-0.5 -right-0.5 min-w-[15px] h-[15px] px-1 rounded-full text-[9px] font-bold flex items-center justify-center text-black"
                            style="background: {item.id === 'agents' ? '#f59e0b' : 'var(--accent)'};"
                          >
                            {item.badge}
                          </span>
                        {:else if item.warn}
                          <span class="absolute top-1 right-1 w-2 h-2 rounded-full bg-amber-400"></span>
                        {/if}
                      </button>
                    {/each}
                  </div>

                  <button
                    onclick={() => {
                      handleTypingChange(false);
                      tier = 'dormant';
                    }}
                    class="w-7 h-7 rounded-full flex items-center justify-center opacity-45 hover:opacity-100 transition cursor-pointer"
                    style="color: var(--fg-muted);"
                    title="Collapse"
                  >
                    <Glyph name="power" size={14} />
                  </button>
                </nav>

                <div class="flex-1 min-w-0 p-3.5">
                  {#if activeRail === 'home'}
                    <HomeView
                      {media}
                      {spectrum}
                      {agents}
                      {notifs}
                      {timerSecs}
                      {timerTotal}
                      {timerPaused}
                      onAgentsChange={(s) => (agents = s)}
                      onNotifsChange={(n) => (notifs = n)}
                      onStartTimer={startTimer}
                      onToggleTimerPause={() => (timerPaused = !timerPaused)}
                    />
                  {:else if activeRail === 'agents'}
                    <AgentsView
                      snapshot={agents}
                      onUpdate={(s) => (agents = s)}
                      onToast={(m) => showToast(m)}
                    />
                  {:else if activeRail === 'limits'}
                    <LimitsView usage={aiUsage} loading={usageLoading} onRefresh={refreshUsage} />
                  {:else if activeRail === 'stats'}
                    <StatsView
                      {vitals}
                      {health}
                      {agents}
                      {mic}
                      {privacy}
                      {caffeine}
                      onHealthChange={(h) => (health = h)}
                      onMicChange={(m) => (mic = m)}
                      onCaffeineChange={(c) => (caffeine = c)}
                      onTypingChange={handleTypingChange}
                      onToast={(m) => showToast(m)}
                    />
                  {:else if activeRail === 'clipboard'}
                    <ClipboardView
                      {clips}
                      onUpdate={(items) => (clips = items)}
                      onToast={(m) => showToast(m)}
                      onTypingChange={handleTypingChange}
                    />
                  {:else if activeRail === 'servers'}
                    <ServersView
                      {workspaces}
                      {servers}
                      {commands}
                      onWorkspacesChange={(w) => (workspaces = w)}
                      onServersChange={(s) => (servers = s)}
                      onCommandsChange={(c) => (commands = c)}
                      onTypingChange={handleTypingChange}
                      onToast={(m) => showToast(m)}
                    />
                  {/if}
                </div>
              {/if}
            </div>
          </div>
        {/if}
      </div>

      {#if shellStyle === 'notch'}
        <svg width="18" height="16" viewBox="0 0 18 16" class="shrink-0 -ml-[1px]">
          <path d="M 18 0 L 0 0 L 0 16 C 0 6.5 7.5 0 18 0 Z" style="fill: {theme === 'light' ? '#fcfcfe' : '#000000'};" />
        </svg>
      {/if}
    </div>
  {/if}
</main>
