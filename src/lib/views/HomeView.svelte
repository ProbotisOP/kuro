<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import Glyph from '../Glyph.svelte';
  import type { AgentsSnapshot, MediaSnapshot, NotificationsSnapshot } from '../types';
  import { extractFirstUrl, extractOtpCode, fmtAgo, fmtTime } from '../transforms';

  let {
    media,
    spectrum,
    agents,
    notifs,
    timerSecs,
    timerTotal,
    timerPaused,
    onAgentsChange,
    onNotifsChange,
    onStartTimer,
    onToggleTimerPause,
  }: {
    media: MediaSnapshot;
    spectrum: number[];
    agents: AgentsSnapshot;
    notifs: NotificationsSnapshot;
    timerSecs: number;
    timerTotal: number;
    timerPaused: boolean;
    onAgentsChange: (s: AgentsSnapshot) => void;
    onNotifsChange: (n: NotificationsSnapshot) => void;
    onStartTimer: (secs: number) => void;
    onToggleTimerPause: () => void;
  } = $props();

  const progressPct = $derived(
    media.duration_secs > 0 ? Math.min(100, (media.position_secs / media.duration_secs) * 100) : 0
  );
  const remainingSecs = $derived(Math.max(0, media.duration_secs - media.position_secs));
  const brandIcon = $derived(
    media.app_label.toLowerCase().includes('spotify')
      ? 'spotify'
      : media.app_label.toLowerCase().includes('youtube')
        ? 'ytmusic'
        : 'music'
  );

  async function mediaCmd(action: string, seekSecs?: number) {
    await invoke('media_cmd', { action, seekSecs: seekSecs ?? null });
  }

  function onSeek(e: MouseEvent) {
    if (media.duration_secs <= 0) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
    mediaCmd('seek', ratio * media.duration_secs);
  }

  async function decide(id: string, decision: 'allow' | 'deny') {
    onAgentsChange(await invoke<AgentsSnapshot>('respond_approval', { id, decision }));
  }

  async function dismissAgent(agentId: string) {
    onAgentsChange(await invoke<AgentsSnapshot>('clear_agent', { agentId }));
  }
</script>

<div class="view-enter flex flex-col gap-3 h-full overflow-y-auto kuro-scroll pr-1">
  <!-- Dynamic Island Media Instrument Card (Reference Images 2 & 4) -->
  <div
    class="rounded-[22px] p-3.5 flex flex-col gap-3 relative overflow-hidden"
    style="background: linear-gradient(135deg, rgba({media.accent_rgb[0]},{media.accent_rgb[1]},{media.accent_rgb[2]},0.22) 0%, var(--surface) 62%); border: 1px solid var(--border);"
  >
    <div class="flex items-center gap-3">
      <!-- Glowing Rounded Album Cover -->
      <div
        class="w-14 h-14 rounded-2xl overflow-hidden shrink-0 flex items-center justify-center relative"
        style="background: var(--surface-2); box-shadow: 0 10px 24px -6px rgba({media.accent_rgb[0]},{media.accent_rgb[1]},{media.accent_rgb[2]},0.45);"
      >
        {#if media.thumbnail_b64}
          <img src={media.thumbnail_b64} alt="" class="w-full h-full object-cover" />
        {:else}
          <Glyph name={brandIcon} size={26} />
        {/if}
      </div>

      <div class="flex-1 min-w-0">
        <div class="flex items-center justify-between gap-2">
          <div class="text-[14px] font-bold truncate leading-tight" style="color: var(--fg);">
            {media.active ? media.title || 'Untitled Track' : 'Nothing Playing'}
          </div>
          <!-- Live Multi-Bar Equalizer (Reference Image 5) -->
          <div class="flex items-center gap-2 shrink-0">
            {#if media.is_playing}
              <div class="flex items-end gap-[2.5px] h-4">
                {#each spectrum.slice(0, 6) as bar}
                  <div
                    class="w-[3px] rounded-full transition-[height] duration-75"
                    style="height: {Math.max(4, Math.round(bar * 16))}px; background: rgb({media.accent_rgb[0]},{media.accent_rgb[1]},{media.accent_rgb[2]});"
                  ></div>
                {/each}
              </div>
            {/if}
            <Glyph name={brandIcon} size={20} />
          </div>
        </div>

        <div class="text-[11.5px] truncate mt-0.5" style="color: var(--fg-muted);">
          {media.active ? media.artist || media.album || media.app_label : 'Play Spotify, YouTube Music, or any browser tab'}
        </div>

        {#if media.sessions.length > 1}
          <div class="flex items-center gap-1 mt-1.5">
            {#each media.sessions.slice(0, 3) as s}
              <button
                onclick={() => invoke('select_media_session', { appId: s.app_id })}
                class="text-[10px] font-semibold px-2 py-0.5 rounded-full transition cursor-pointer"
                style="background: {s.app_id === media.app_id ? 'var(--fg)' : 'var(--surface-2)'}; color: {s.app_id === media.app_id ? 'var(--notch-bg)' : 'var(--fg-muted)'};"
              >
                {s.label}
              </button>
            {/each}
          </div>
        {/if}
      </div>
    </div>

    <!-- Scrub Bar + Tactile Solid Transport Controls -->
    <div class="flex flex-col gap-2">
      <div class="flex items-center gap-2.5">
        <span class="text-[10px] font-semibold tabular-nums" style="color: var(--fg-muted);">
          {fmtTime(media.position_secs)}
        </span>
        <button
          onclick={onSeek}
          aria-label="Seek audio"
          class="flex-1 h-[5px] rounded-full overflow-hidden cursor-pointer"
          style="background: var(--surface-2);"
        >
          <div
            class="h-full rounded-full transition-all duration-300"
            style="width: {progressPct}%; background: var(--fg);"
          ></div>
        </button>
        <span class="text-[10px] font-semibold tabular-nums" style="color: var(--fg-dim);">
          -{fmtTime(remainingSecs)}
        </span>
      </div>

      <div class="flex items-center justify-center gap-5">
        <button
          onclick={() => mediaCmd('prev')}
          class="w-8 h-8 rounded-full flex items-center justify-center hover:bg-white/10 transition active:scale-90 cursor-pointer"
          style="color: var(--fg);"
          title="Previous"
        >
          <Glyph name="prev" size={18} />
        </button>
        <button
          onclick={() => mediaCmd('play_pause')}
          class="w-10 h-10 rounded-full flex items-center justify-center transition hover:scale-105 active:scale-95 cursor-pointer shadow-md"
          style="background: var(--fg); color: var(--notch-bg);"
          title={media.is_playing ? 'Pause' : 'Play'}
        >
          <Glyph name={media.is_playing ? 'pause' : 'play'} size={18} />
        </button>
        <button
          onclick={() => mediaCmd('next')}
          class="w-8 h-8 rounded-full flex items-center justify-center hover:bg-white/10 transition active:scale-90 cursor-pointer"
          style="color: var(--fg);"
          title="Next"
        >
          <Glyph name="next" size={18} />
        </button>
      </div>
    </div>
  </div>

  <!-- Pending Approvals (High-contrast Tactile Action Circles like Image 2) -->
  {#each agents.approvals as item (item.id)}
    <div
      class="rounded-2xl px-3.5 py-2.5 flex items-center justify-between gap-3"
      style="background: rgba(245, 158, 11, 0.14); border: 1px solid rgba(245, 158, 11, 0.35);"
    >
      <div class="min-w-0 flex-1">
        <div class="flex items-center gap-2">
          <span class="text-[12px] font-bold truncate" style="color: var(--fg);">{item.agent_name}</span>
          <span class="text-[10px] font-mono px-1.5 py-0.5 rounded-md bg-amber-500/20 text-amber-300">{item.tool}</span>
        </div>
        <div class="text-[11px] font-mono truncate mt-0.5" style="color: var(--fg-muted);">{item.summary}</div>
      </div>
      <div class="flex items-center gap-2 shrink-0">
        <button
          onclick={() => decide(item.id, 'allow')}
          class="w-8 h-8 rounded-full bg-emerald-500 text-black flex items-center justify-center hover:brightness-110 active:scale-95 transition cursor-pointer"
          title="Allow (Ctrl+Alt+Y)"
        >
          <Glyph name="check" size={16} />
        </button>
        <button
          onclick={() => decide(item.id, 'deny')}
          class="w-8 h-8 rounded-full bg-rose-500/25 text-rose-400 flex items-center justify-center hover:bg-rose-500/40 active:scale-95 transition cursor-pointer"
          title="Deny (Ctrl+Alt+N)"
        >
          <Glyph name="close" size={15} />
        </button>
      </div>
    </div>
  {/each}

  <!-- Active Agents -->
  {#each agents.agents as ag (ag.agent_id)}
    <div class="rounded-2xl px-3.5 py-2 flex items-center justify-between gap-2.5" style="background: var(--surface);">
      <div class="flex items-center gap-2.5 min-w-0">
        <Glyph name={ag.agent_id.includes('claude') ? 'claude' : ag.agent_id.includes('codex') ? 'codex' : 'antigravity'} size={22} />
        <div class="min-w-0">
          <div class="text-[12px] font-semibold truncate" style="color: var(--fg);">{ag.name}</div>
          <div class="text-[10.5px] truncate" style="color: var(--fg-muted);">{ag.message}</div>
        </div>
      </div>
      <button onclick={() => dismissAgent(ag.agent_id)} class="w-6 h-6 rounded-full flex items-center justify-center hover:bg-white/10 cursor-pointer" style="color: var(--fg-dim);">
        <Glyph name="close" size={12} />
      </button>
    </div>
  {/each}

  <!-- Messages & Notifications Feed -->
  {#if notifs.items.length > 0}
    <div class="flex flex-col gap-1.5">
      <div class="flex items-center justify-between px-1">
        <span class="text-[10px] font-bold uppercase tracking-wider" style="color: var(--fg-dim);">
          Notifications ({notifs.items.length})
        </span>
        <button
          onclick={async () => onNotifsChange(await invoke<NotificationsSnapshot>('clear_notifications'))}
          class="text-[10px] font-bold text-rose-500 hover:underline cursor-pointer"
        >
          CLEAR
        </button>
      </div>
      {#each notifs.items.slice(0, 4) as n (n.id)}
        {@const otp = extractOtpCode(`${n.title} ${n.body}`)}
        {@const url = extractFirstUrl(`${n.title} ${n.body}`)}
        <div class="rounded-2xl px-3.5 py-2 flex items-center justify-between gap-2" style="background: var(--surface);">
          <div class="flex items-start gap-2.5 min-w-0 flex-1">
            <span
              class="w-7 h-7 rounded-full flex items-center justify-center shrink-0 mt-0.5"
              style="background: color-mix(in srgb, var(--accent) 20%, transparent); color: var(--accent);"
            >
              <Glyph name="bell" size={13} />
            </span>
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-1.5">
                <span class="text-[11px] font-bold truncate" style="color: var(--fg);">{n.title || n.app}</span>
                <span class="text-[9.5px] shrink-0" style="color: var(--fg-dim);">{n.app} · {fmtAgo(n.created_at)}</span>
              </div>
              {#if n.body}
                <div class="text-[11px] truncate mt-0.5" style="color: var(--fg-muted);">{n.body}</div>
              {/if}
            </div>
          </div>
          <div class="flex items-center gap-1 shrink-0">
            {#if otp}
              <button
                onclick={() => invoke('copy_text', { text: otp })}
                class="px-2 py-0.5 rounded-full text-[10px] font-bold text-black cursor-pointer"
                style="background: var(--accent);"
                title="Copy OTP code"
              >
                {otp}
              </button>
            {:else if url}
              <button
                onclick={() => invoke('open_external', { target: url })}
                class="px-2 py-0.5 rounded-full text-[10px] font-semibold cursor-pointer"
                style="background: var(--surface-2); color: var(--fg);"
              >
                Open
              </button>
            {/if}
            <button
              onclick={async () => onNotifsChange(await invoke<NotificationsSnapshot>('snooze_notification', { id: n.id, mins: 15 }))}
              class="px-1.5 py-0.5 rounded-full text-[9.5px] font-semibold cursor-pointer"
              style="background: var(--surface-2); color: var(--fg-muted);"
              title="Snooze 15m"
            >
              15m
            </button>
            <button
              onclick={async () => onNotifsChange(await invoke<NotificationsSnapshot>('dismiss_notification', { id: n.id }))}
              class="w-6 h-6 rounded-full flex items-center justify-center hover:bg-white/10 cursor-pointer"
              style="color: var(--fg-dim);"
            >
              <Glyph name="close" size={11} />
            </button>
          </div>
        </div>
      {/each}
    </div>
  {/if}

  <!-- Focus Timer Pill Strip (Reference Image 6 Amber Timer Controls) -->
  <div class="rounded-2xl px-3.5 py-2 flex items-center justify-between gap-2" style="background: var(--surface);">
    <div class="flex items-center gap-2">
      <span class="w-6 h-6 rounded-full bg-amber-500/20 text-amber-400 flex items-center justify-center">
        <Glyph name="timer" size={13} />
      </span>
      <span class="text-[11.5px] font-semibold" style="color: var(--fg);">
        {timerSecs > 0 ? fmtTime(timerSecs) : 'Timer'}
      </span>
      {#if timerSecs > 0 && timerTotal > 0}
        <span class="text-[10px] tabular-nums" style="color: var(--fg-dim);">
          {Math.round((timerSecs / timerTotal) * 100)}%
        </span>
      {/if}
    </div>

    <div class="flex items-center gap-1.5">
      {#if timerSecs > 0}
        <button
          onclick={onToggleTimerPause}
          class="w-7 h-7 rounded-full bg-amber-500/25 text-amber-300 flex items-center justify-center cursor-pointer hover:bg-amber-500/35"
          title={timerPaused ? 'Resume' : 'Pause'}
        >
          <Glyph name={timerPaused ? 'play' : 'pause'} size={12} />
        </button>
        <button
          onclick={() => onStartTimer(0)}
          class="w-7 h-7 rounded-full bg-rose-500/25 text-rose-400 flex items-center justify-center cursor-pointer hover:bg-rose-500/35"
          title="Cancel timer"
        >
          <Glyph name="close" size={12} />
        </button>
      {:else}
        {#each [[300, '5m'], [900, '15m'], [1500, '25m']] as [sec, lbl]}
          <button
            onclick={() => onStartTimer(Number(sec))}
            class="text-[11px] font-semibold px-2.5 py-1 rounded-full transition cursor-pointer hover:bg-[var(--surface-hover)]"
            style="background: var(--surface-2); color: var(--fg);"
          >
            {lbl}
          </button>
        {/each}
      {/if}
    </div>
  </div>
</div>
