<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import Glyph from '../Glyph.svelte';
  import ArcGauge from '../gauges/ArcGauge.svelte';
  import type {
    AgentsSnapshot,
    CaffeineState,
    HealthReport,
    MicState,
    PrivacyStatus,
    SystemVitals,
  } from '../types';
  import { evalQuickCalc } from '../transforms';

  let {
    vitals,
    health,
    agents,
    mic,
    privacy,
    caffeine,
    onHealthChange,
    onMicChange,
    onCaffeineChange,
    onTypingChange,
    onToast,
  }: {
    vitals: SystemVitals | null;
    health: HealthReport | null;
    agents: AgentsSnapshot;
    mic: MicState;
    privacy: PrivacyStatus;
    caffeine: CaffeineState;
    onHealthChange: (h: HealthReport) => void;
    onMicChange: (m: MicState) => void;
    onCaffeineChange: (c: CaffeineState) => void;
    onTypingChange: (active: boolean) => void;
    onToast: (msg: string) => void;
  } = $props();

  let calcInput = $state('');
  let mirrorOn = $state(false);
  let videoEl = $state<HTMLVideoElement | null>(null);
  let stream: MediaStream | null = null;

  const calcResult = $derived(evalQuickCalc(calcInput));

  async function toggleMic() {
    onMicChange(await invoke<MicState>('toggle_mic'));
  }

  async function cycleCaffeine() {
    const modes = ['off', '30m', '2h', 'indefinite'];
    const next = modes[(modes.indexOf(caffeine.mode) + 1) % modes.length];
    onCaffeineChange(await invoke<CaffeineState>('set_caffeine', { mode: next }));
  }

  async function endApp(name: string) {
    const updated = await invoke<HealthReport>('end_app_process', { name });
    onHealthChange(updated);
    onToast(`Ended ${name}`);
  }

  async function toggleMirror() {
    if (mirrorOn) {
      stopCam();
      mirrorOn = false;
      return;
    }
    try {
      stream = await navigator.mediaDevices.getUserMedia({ video: { width: 320, height: 180 } });
      mirrorOn = true;
      queueMicrotask(() => {
        if (videoEl && stream) videoEl.srcObject = stream;
      });
    } catch {
      onToast('Camera unavailable');
    }
  }

  function stopCam() {
    if (stream) {
      stream.getTracks().forEach((t) => t.stop());
      stream = null;
    }
  }

  $effect(() => () => stopCam());
</script>

<div class="view-enter flex flex-col gap-2.5 h-full overflow-y-auto kuro-scroll pr-1">
  {#if mirrorOn}
    <div class="relative flex-1 rounded-2xl overflow-hidden bg-black">
      <video bind:this={videoEl} autoplay playsinline muted class="w-full h-full object-cover -scale-x-100"></video>
      <button
        onclick={toggleMirror}
        class="absolute top-2.5 right-2.5 px-3 py-1 rounded-full bg-black/75 text-white text-[11px] font-semibold cursor-pointer"
      >
        Close Mirror
      </button>
    </div>
  {:else}
    <!-- PC Health Explainer Diagnosis Banner (Pillar 07) -->
    {#if health}
      <div
        class="rounded-2xl px-3.5 py-2.5 flex items-center justify-between gap-2.5"
        style="background: {health.status === 'high'
          ? 'rgba(244,63,94,0.16)'
          : health.status === 'elevated'
            ? 'rgba(245,158,11,0.14)'
            : 'var(--surface)'}; border: 1px solid {health.status === 'high'
          ? 'rgba(244,63,94,0.35)'
          : health.status === 'elevated'
            ? 'rgba(245,158,11,0.3)'
            : 'var(--border)'};"
      >
        <div class="min-w-0 flex-1">
          <div class="text-[11.5px] font-bold truncate" style="color: var(--fg);">{health.headline}</div>
          <div class="text-[10px] truncate mt-0.5" style="color: var(--fg-muted);">{health.suggestion}</div>
        </div>
        <button
          onclick={() => invoke('open_external', { target: 'taskmgr.exe' })}
          class="text-[10px] font-semibold px-2.5 py-1 rounded-full shrink-0 cursor-pointer"
          style="background: var(--surface-2); color: var(--fg);"
        >
          Task Mgr
        </button>
      </div>
    {/if}

    <!-- Dual Luminous Semicircle Arc Gauges -->
    <div class="grid grid-cols-2 gap-2.5">
      <div class="rounded-2xl py-2 px-3 flex flex-col items-center justify-center" style="background: var(--surface);">
        <ArcGauge
          value={vitals?.cpu_pct ?? 0}
          label="CPU"
          detail={vitals ? `↓${Math.round(vitals.net_rx_kbps)}K  ↑${Math.round(vitals.net_tx_kbps)}K` : 'Sampling…'}
          size={112}
        />
      </div>
      <div class="rounded-2xl py-2 px-3 flex flex-col items-center justify-center" style="background: var(--surface);">
        <ArcGauge
          value={vitals?.mem_pct ?? 0}
          label="MEMORY"
          detail={vitals ? `${vitals.mem_used_gb.toFixed(1)} / ${vitals.mem_total_gb.toFixed(0)} GB` : 'Sampling…'}
          size={112}
        />
      </div>
    </div>

    <!-- Top Memory / CPU Culprits with 1-Click End Task -->
    {#if health && health.top_mem.length > 0}
      <div class="flex flex-col gap-1">
        <div class="flex items-center justify-between px-1 text-[10px] font-bold uppercase tracking-wider" style="color: var(--fg-dim);">
          <span>Top Consumers</span>
          {#if health.disk_c_total_gb > 0}
            <span>C: {health.disk_c_free_gb.toFixed(0)} GB free</span>
          {/if}
        </div>
        {#each health.top_mem.slice(0, 3) as c (c.name)}
          <div class="rounded-xl px-3 py-1.5 flex items-center justify-between gap-2" style="background: var(--surface);">
            <div class="min-w-0 flex items-center gap-2">
              <span class="text-[11.5px] font-semibold truncate" style="color: var(--fg);">{c.name}</span>
              {#if c.proc_count > 1}
                <span class="text-[9.5px]" style="color: var(--fg-dim);">×{c.proc_count}</span>
              {/if}
            </div>
            <div class="flex items-center gap-2 shrink-0">
              <span class="text-[10.5px] tabular-nums" style="color: var(--fg-muted);">
                {c.mem_mb >= 1024 ? `${(c.mem_mb / 1024).toFixed(1)} GB` : `${Math.round(c.mem_mb)} MB`} · {Math.round(c.cpu_pct)}%
              </span>
              <button
                onclick={() => endApp(c.name)}
                class="text-[10px] font-semibold px-2 py-0.5 rounded-full bg-rose-500/20 text-rose-400 hover:bg-rose-500/35 cursor-pointer"
                title="End all {c.name} processes"
              >
                End
              </button>
            </div>
          </div>
        {/each}
      </div>
    {/if}

    <!-- Tactile Hardware Toggles + Quick Calc -->
    <div class="grid grid-cols-3 gap-2">
      <button
        onclick={toggleMic}
        class="rounded-2xl px-2.5 py-1.5 flex items-center justify-between text-[11px] font-semibold cursor-pointer"
        style="background: {mic.muted ? 'rgba(244,63,94,0.22)' : 'var(--surface)'}; color: {mic.muted ? '#fb7185' : 'var(--fg)'};"
      >
        <span class="flex items-center gap-1.5">
          <Glyph name={mic.muted ? 'mic-off' : 'mic'} size={13} />
          {mic.muted ? 'Muted' : 'Mic'}
        </span>
        {#if privacy.mic_active}<span class="w-1.5 h-1.5 rounded-full bg-amber-400"></span>{/if}
      </button>

      <button
        onclick={cycleCaffeine}
        class="rounded-2xl px-2.5 py-1.5 flex items-center justify-between text-[11px] font-semibold cursor-pointer"
        style="background: {caffeine.mode !== 'off' ? 'rgba(245,158,11,0.2)' : 'var(--surface)'}; color: var(--fg);"
      >
        <span class="flex items-center gap-1.5">
          <Glyph name="coffee" size={13} />
          {caffeine.mode === 'off' ? 'Awake' : caffeine.mode}
        </span>
      </button>

      <button
        onclick={toggleMirror}
        class="rounded-2xl px-2.5 py-1.5 flex items-center justify-between text-[11px] font-semibold cursor-pointer"
        style="background: var(--surface); color: var(--fg);"
      >
        <span class="flex items-center gap-1.5">
          <Glyph name="camera" size={13} />
          Mirror
        </span>
        {#if privacy.cam_active}<span class="w-1.5 h-1.5 rounded-full bg-emerald-400"></span>{/if}
      </button>
    </div>

    <div class="rounded-2xl px-3 py-1.5 flex items-center gap-2" style="background: var(--surface);">
      <span class="text-[11px] font-bold" style="color: var(--fg-dim);">=</span>
      <input
        type="text"
        bind:value={calcInput}
        onfocus={() => onTypingChange(true)}
        onblur={() => onTypingChange(false)}
        placeholder="Quick calc — e.g. 1920 * 1080 / 16"
        class="flex-1 bg-transparent text-[11.5px] outline-none"
        style="color: var(--fg);"
      />
      {#if calcResult}
        <button
          onclick={() => {
            invoke('copy_text', { text: calcResult });
            onToast(`Copied ${calcResult}`);
          }}
          class="text-[11.5px] font-bold tabular-nums px-2 py-0.5 rounded-full cursor-pointer"
          style="background: var(--surface-2); color: var(--accent);"
        >
          {calcResult}
        </button>
      {/if}
    </div>
  {/if}
</div>
