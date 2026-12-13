<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import Glyph from '../Glyph.svelte';
  import RingGauge from '../gauges/RingGauge.svelte';
  import type {
    AppAudioSession,
    AudioDevice,
    BluetoothBattery,
    PanelSize,
    SearchHit,
    ShellStyle,
    SubView,
    ThemeMode,
    VolumeState,
    WifiInfo,
  } from '../types';

  let {
    view,
    wifi,
    btDevices,
    volume,
    brightness,
    devices,
    inputDevices,
    appSessions,
    theme,
    shellStyle,
    accent,
    size,
    hideFullscreen,
    onWifiChange,
    onVolumeChange,
    onBrightnessChange,
    onDevicesChange,
    onInputDevicesChange,
    onSessionsChange,
    onThemeChange,
    onShellStyleChange,
    onAccentChange,
    onSizeChange,
    onHideFullscreenChange,
    onTypingChange,
    onToast,
  }: {
    view: Exclude<SubView, null>;
    wifi: WifiInfo;
    btDevices: BluetoothBattery[];
    volume: VolumeState;
    brightness: number;
    devices: AudioDevice[];
    inputDevices: AudioDevice[];
    appSessions: AppAudioSession[];
    theme: ThemeMode;
    shellStyle: ShellStyle;
    accent: string;
    size: PanelSize;
    hideFullscreen: boolean;
    onWifiChange: (w: WifiInfo) => void;
    onVolumeChange: (v: VolumeState) => void;
    onBrightnessChange: (b: number) => void;
    onDevicesChange: (d: AudioDevice[]) => void;
    onInputDevicesChange: (d: AudioDevice[]) => void;
    onSessionsChange: (s: AppAudioSession[]) => void;
    onThemeChange: (t: ThemeMode) => void;
    onShellStyleChange: (s: ShellStyle) => void;
    onAccentChange: (c: string) => void;
    onSizeChange: (s: PanelSize) => void;
    onHideFullscreenChange: (v: boolean) => void;
    onTypingChange: (active: boolean) => void;
    onToast: (msg: string) => void;
  } = $props();

  let searchQuery = $state('');
  let searchFilter = $state<'all' | 'apps' | 'settings' | 'recent' | 'files'>('all');
  let searchHits = $state<SearchHit[]>([]);

  const swatches = ['#10b981', '#0ea5e9', '#f59e0b', '#8b5cf6', '#f43f5e', '#a1a1aa'];

  async function runSearch() {
    if (!searchQuery.trim()) {
      searchHits = [];
      return;
    }
    searchHits = await invoke<SearchHit[]>('search_system', {
      query: searchQuery,
      filter: searchFilter,
    });
  }

  async function launchHit(hit: SearchHit) {
    await invoke('open_external', { target: hit.path });
    onToast(`Opened ${hit.name}`);
  }
</script>

<div class="sub-enter flex flex-col gap-3 h-full overflow-y-auto kuro-scroll pr-1">
  {#if view === 'wifi'}
    <div class="rounded-2xl p-3.5 flex items-center justify-between" style="background: var(--surface);">
      <div class="flex items-center gap-3">
        <span
          class="w-10 h-10 rounded-full flex items-center justify-center"
          style="background: {wifi.connected ? 'color-mix(in srgb, var(--accent) 22%, transparent)' : 'var(--surface-2)'}; color: {wifi.connected ? 'var(--accent)' : 'var(--fg-dim)'};"
        >
          <Glyph name="wifi" size={18} />
        </span>
        <div>
          <div class="text-[13px] font-bold" style="color: var(--fg);">
            {wifi.connected ? wifi.ssid || 'Connected' : 'Not connected'}
          </div>
          <div class="text-[11px]" style="color: var(--fg-muted);">
            {wifi.connected ? `Signal ${wifi.signal_pct}%` : 'Wi-Fi offline or Ethernet active'}
          </div>
        </div>
      </div>
      {#if wifi.connected}
        <button
          onclick={async () => onWifiChange(await invoke<WifiInfo>('disconnect_wifi'))}
          class="px-3.5 py-1.5 rounded-full text-[11px] font-semibold cursor-pointer"
          style="background: var(--surface-2); color: var(--fg);"
        >
          Disconnect
        </button>
      {/if}
    </div>

  {:else if view === 'bluetooth'}
    <div class="flex flex-col gap-2">
      {#if btDevices.length === 0}
        <div class="rounded-2xl p-5 text-center text-[12px]" style="background: var(--surface); color: var(--fg-muted);">
          No Bluetooth battery telemetry reported by connected devices.
        </div>
      {:else}
        {#each btDevices as dev}
          <div class="rounded-2xl px-3.5 py-2.5 flex items-center justify-between" style="background: var(--surface);">
            <div class="flex items-center gap-2.5 min-w-0">
              <span class="w-8 h-8 rounded-full bg-sky-500/20 text-sky-400 flex items-center justify-center shrink-0">
                <Glyph name="bluetooth" size={15} />
              </span>
              <span class="text-[12px] font-semibold truncate" style="color: var(--fg);">{dev.name}</span>
            </div>
            <RingGauge pct={dev.battery} size={34} stroke={3.5} />
          </div>
        {/each}
      {/if}
    </div>

  {:else if view === 'volume'}
    <div class="rounded-2xl p-3.5 flex flex-col gap-3" style="background: var(--surface);">
      <div class="flex items-center gap-3">
        <button
          onclick={async () => onVolumeChange(await invoke<VolumeState>('toggle_mute'))}
          class="w-7 h-7 rounded-full flex items-center justify-center cursor-pointer"
          style="background: var(--surface-2); color: {volume.muted ? '#f43f5e' : 'var(--accent)'};"
        >
          <Glyph name={volume.muted ? 'mute' : 'volume'} size={14} />
        </button>
        <input
          type="range"
          min="0"
          max="100"
          value={volume.level}
          oninput={async (e) => onVolumeChange(await invoke<VolumeState>('set_volume', { level: Number((e.target as HTMLInputElement).value) }))}
          class="kuro-slider flex-1"
        />
        <span class="text-[11px] font-bold tabular-nums w-8 text-right" style="color: var(--fg);">{volume.level}%</span>
      </div>

      <div class="flex items-center gap-3">
        <span class="w-7 h-7 rounded-full flex items-center justify-center" style="background: var(--surface-2); color: #f59e0b;">
          <Glyph name="sun" size={14} />
        </span>
        <input
          type="range"
          min="5"
          max="100"
          value={brightness}
          oninput={async (e) => onBrightnessChange(await invoke<number>('set_brightness_level', { level: Number((e.target as HTMLInputElement).value) }))}
          class="kuro-slider flex-1"
        />
        <span class="text-[11px] font-bold tabular-nums w-8 text-right" style="color: var(--fg-muted);">{brightness}%</span>
      </div>
    </div>

    {#if appSessions.length > 0}
      <div class="flex flex-col gap-1.5">
        <div class="text-[10px] font-bold tracking-wider uppercase px-1" style="color: var(--fg-dim);">App Mixer</div>
        {#each appSessions as app (app.pid)}
          <div class="rounded-xl px-3 py-2 flex items-center gap-3" style="background: var(--surface);">
            <span class="text-[11px] font-semibold truncate w-32" style="color: var(--fg);">{app.name}</span>
            <input
              type="range"
              min="0"
              max="100"
              value={app.level}
              oninput={async (e) =>
                onSessionsChange(
                  await invoke<AppAudioSession[]>('set_app_audio_volume', {
                    pid: app.pid,
                    level: Number((e.target as HTMLInputElement).value),
                  })
                )}
              class="kuro-slider flex-1"
            />
            <span class="text-[11px] font-semibold tabular-nums w-8 text-right" style="color: var(--fg-muted);">{app.level}%</span>
          </div>
        {/each}
      </div>
    {/if}

    <div class="flex flex-col gap-1.5">
      <div class="text-[10px] font-bold tracking-wider uppercase px-1" style="color: var(--fg-dim);">Output Device</div>
      <div class="flex flex-wrap gap-1.5">
        {#each devices as dev (dev.id)}
          <button
            onclick={async () => onDevicesChange(await invoke<AudioDevice[]>('set_audio_device', { id: dev.id }))}
            class="px-3 py-1.5 rounded-full text-[11px] font-semibold flex items-center gap-1.5 cursor-pointer transition"
            style="background: {dev.is_default ? 'var(--accent)' : 'var(--surface)'}; color: {dev.is_default ? '#000' : 'var(--fg-muted)'};"
          >
            <Glyph name="headphones" size={12} />
            <span class="truncate max-w-[190px]">{dev.name}</span>
          </button>
        {/each}
      </div>
    </div>

    {#if inputDevices.length > 0}
      <div class="flex flex-col gap-1.5">
        <div class="text-[10px] font-bold tracking-wider uppercase px-1" style="color: var(--fg-dim);">Microphone Input</div>
        <div class="flex flex-wrap gap-1.5">
          {#each inputDevices as dev (dev.id)}
            <button
              onclick={async () => onInputDevicesChange(await invoke<AudioDevice[]>('set_input_device', { id: dev.id }))}
              class="px-3 py-1.5 rounded-full text-[11px] font-semibold flex items-center gap-1.5 cursor-pointer transition"
              style="background: {dev.is_default ? 'var(--accent)' : 'var(--surface)'}; color: {dev.is_default ? '#000' : 'var(--fg-muted)'};"
            >
              <Glyph name="mic" size={12} />
              <span class="truncate max-w-[190px]">{dev.name}</span>
            </button>
          {/each}
        </div>
      </div>
    {/if}

    <div class="flex flex-col gap-1.5">
      <div class="text-[10px] font-bold tracking-wider uppercase px-1" style="color: var(--fg-dim);">Display Mode</div>
      <div class="grid grid-cols-4 gap-1.5">
        {#each [['internal', 'PC Only'], ['clone', 'Duplicate'], ['extend', 'Extend'], ['external', '2nd Only']] as [mode, lbl]}
          <button
            onclick={async () => {
              await invoke('switch_display', { mode });
              onToast(`Display: ${lbl}`);
            }}
            class="px-2 py-1.5 rounded-xl text-[10.5px] font-semibold cursor-pointer transition hover:bg-[var(--surface-hover)]"
            style="background: var(--surface); color: var(--fg);"
          >
            {lbl}
          </button>
        {/each}
      </div>
    </div>

  {:else if view === 'search'}
    <div class="flex flex-col gap-2.5 h-full">
      <div
        class="rounded-2xl px-3.5 py-2.5 flex items-center gap-2.5"
        style="background: var(--surface); border: 1px solid var(--border-rim);"
      >
        <span style="color: var(--fg-dim);"><Glyph name="search" size={15} /></span>
        <input
          type="text"
          bind:value={searchQuery}
          oninput={runSearch}
          onfocus={() => onTypingChange(true)}
          onblur={() => onTypingChange(false)}
          placeholder="Search apps, files and folders…"
          class="flex-1 bg-transparent text-[13px] outline-none"
          style="color: var(--fg);"
        />
      </div>

      <div class="flex items-center gap-1">
        {#each ['all', 'apps', 'settings', 'recent', 'files'] as f}
          <button
            onclick={() => {
              searchFilter = f as typeof searchFilter;
              runSearch();
            }}
            class="px-2.5 py-1 rounded-full text-[11px] font-semibold capitalize cursor-pointer transition"
            style="background: {searchFilter === f ? 'var(--surface-2)' : 'transparent'}; color: {searchFilter === f ? 'var(--fg)' : 'var(--fg-muted)'};"
          >
            {f}
          </button>
        {/each}
      </div>

      <div class="flex-1 overflow-y-auto kuro-scroll flex flex-col gap-1">
        {#if searchHits.length === 0}
          <div class="text-[11px] px-1 pt-2" style="color: var(--fg-dim);">
            {searchQuery.trim() ? 'No matches found.' : 'Search apps, Windows Settings (e.g. sound, display), Recent files & folders · Ctrl+Alt+Space'}
          </div>
        {:else}
          {#each searchHits as hit (hit.path)}
            <button
              onclick={() => launchHit(hit)}
              class="rounded-xl px-3 py-2 flex items-center justify-between gap-2 text-left cursor-pointer transition hover:bg-[var(--surface)]"
            >
              <div class="flex items-center gap-2.5 min-w-0">
                <span style="color: {hit.kind === 'setting' ? '#0ea5e9' : hit.kind === 'app' ? 'var(--accent)' : hit.kind === 'folder' ? '#f59e0b' : 'var(--fg-muted)'};">
                  <Glyph name={hit.kind === 'setting' ? 'settings' : hit.kind === 'app' ? 'app' : hit.kind === 'folder' ? 'folder' : 'file'} size={16} />
                </span>
                <div class="min-w-0">
                  <div class="text-[12px] font-semibold truncate" style="color: var(--fg);">{hit.name}</div>
                  <div class="text-[10px] truncate" style="color: var(--fg-dim);">{hit.path}</div>
                </div>
              </div>
              <span class="text-[10px] font-semibold uppercase shrink-0" style="color: var(--fg-dim);">{hit.kind}</span>
            </button>
          {/each}
        {/if}
      </div>
    </div>

  {:else if view === 'settings'}
    <div class="flex flex-col gap-3">
      <!-- Surface / Liquid Glass Switcher -->
      <div class="flex items-center justify-between">
        <span class="text-[12px] font-semibold" style="color: var(--fg);">Surface</span>
        <div class="flex items-center gap-1 p-1 rounded-full" style="background: var(--surface);">
          {#each [['obsidian', 'Obsidian'], ['glass', 'Liquid Glass'], ['light', 'Light']] as [val, lbl]}
            <button
              onclick={() => onThemeChange(val as ThemeMode)}
              class="px-3 py-1 rounded-full text-[11px] font-semibold cursor-pointer transition"
              style="background: {theme === val ? 'var(--fg)' : 'transparent'}; color: {theme === val ? 'var(--notch-bg)' : 'var(--fg-muted)'};"
            >
              {lbl}
            </button>
          {/each}
        </div>
      </div>

      <!-- Shape: Slim Top Bar (default, zero Chrome overlap) / Top Notch / Floating Island -->
      <div class="flex items-center justify-between">
        <span class="text-[12px] font-semibold" style="color: var(--fg);">Resting Bar</span>
        <div class="flex items-center gap-1 p-1 rounded-full" style="background: var(--surface);">
          {#each [['bar', 'Slim Bar'], ['notch', 'Notch'], ['island', 'Island']] as [val, lbl]}
            <button
              onclick={() => onShellStyleChange(val as ShellStyle)}
              class="px-2.5 py-1 rounded-full text-[11px] font-semibold cursor-pointer transition"
              style="background: {shellStyle === val ? 'var(--fg)' : 'transparent'}; color: {shellStyle === val ? 'var(--notch-bg)' : 'var(--fg-muted)'};"
            >
              {lbl}
            </button>
          {/each}
        </div>
      </div>

      <!-- Test Message / Notification -->
      <div class="flex items-center justify-between">
        <span class="text-[12px] font-semibold" style="color: var(--fg);">Live Notifications</span>
        <button
          onclick={async () => {
            await invoke('push_test_notification');
          }}
          class="px-3 py-1 rounded-full text-[11px] font-semibold cursor-pointer"
          style="background: var(--surface-2); color: var(--fg);"
        >
          Send Test Message
        </button>
      </div>

      <!-- Accent -->
      <div class="flex items-center justify-between">
        <span class="text-[12px] font-semibold" style="color: var(--fg);">Accent</span>
        <div class="flex items-center gap-2">
          {#each swatches as hex}
            <button
              onclick={() => onAccentChange(hex)}
              aria-label="Accent {hex}"
              class="w-5 h-5 rounded-full cursor-pointer transition-transform hover:scale-110"
              style="background: {hex}; box-shadow: {accent === hex ? `0 0 0 2px #000, 0 0 0 4px ${hex}` : 'none'};"
            ></button>
          {/each}
        </div>
      </div>

      <!-- Panel Size -->
      <div class="flex items-center justify-between">
        <span class="text-[12px] font-semibold" style="color: var(--fg);">Size</span>
        <div class="flex items-center gap-1 p-1 rounded-full" style="background: var(--surface);">
          {#each [['small', 'Small'], ['default', 'Default'], ['large', 'Large']] as [val, lbl]}
            <button
              onclick={() => onSizeChange(val as PanelSize)}
              class="px-2.5 py-1 rounded-full text-[11px] font-semibold cursor-pointer transition"
              style="background: {size === val ? 'var(--fg)' : 'transparent'}; color: {size === val ? 'var(--notch-bg)' : 'var(--fg-muted)'};"
            >
              {lbl}
            </button>
          {/each}
        </div>
      </div>

      <!-- Fullscreen auto-hide -->
      <div class="flex items-center justify-between">
        <span class="text-[12px] font-semibold" style="color: var(--fg);">Hide while an app is fullscreen</span>
        <button
          onclick={() => onHideFullscreenChange(!hideFullscreen)}
          aria-label="Toggle fullscreen auto-hide"
          class="w-11 h-6 rounded-full p-0.5 transition-colors cursor-pointer flex items-center"
          style="background: {hideFullscreen ? 'var(--accent)' : 'var(--surface-2)'}; justify-content: {hideFullscreen ? 'flex-end' : 'flex-start'};"
        >
          <span class="w-5 h-5 rounded-full bg-white shadow"></span>
        </button>
      </div>
    </div>
  {/if}
</div>
