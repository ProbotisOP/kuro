<script lang="ts">
  import Glyph from '../Glyph.svelte';
  import RingGauge from '../gauges/RingGauge.svelte';
  import SegMeter from '../gauges/SegMeter.svelte';
  import type { AiUsageSnapshot } from '../types';

  let {
    usage,
    loading,
    onRefresh,
  }: {
    usage: AiUsageSnapshot | null;
    loading: boolean;
    onRefresh: () => void;
  } = $props();

  let showIdle = $state(false);
  const activeTools = $derived(usage ? usage.tools.filter((t) => t.has_activity) : []);
  const idleTools = $derived(usage ? usage.tools.filter((t) => !t.has_activity) : []);
</script>

<div class="view-enter flex flex-col gap-2.5 h-full overflow-y-auto kuro-scroll pr-1">
  {#if !usage}
    <div class="flex-1 flex items-center justify-center text-[12px]" style="color: var(--fg-muted);">
      Scanning local AGY, Claude Code, Codex & Cursor telemetry…
    </div>
  {:else}
    <!-- Top Hardware Spend Instruments (Reference Images 1 & 3) -->
    <div class="grid grid-cols-2 gap-2.5">
      <div class="rounded-2xl px-3.5 py-2.5 flex items-center gap-3" style="background: var(--surface);">
        <span style="color: var(--accent);">
          <Glyph name="dollar" size={32} />
        </span>
        <div class="min-w-0">
          <div class="text-[10px] font-semibold uppercase tracking-wider" style="color: var(--fg-dim);">30d Spend</div>
          <div class="flex items-baseline gap-1.5">
            <span class="text-[19px] font-bold tabular-nums leading-tight" style="color: var(--fg);">
              ${usage.month_spend_usd.toFixed(0)}
            </span>
            <span class="text-[10.5px] tabular-nums" style="color: var(--fg-muted);">
              ${usage.month_forecast_usd.toFixed(0)} est
            </span>
          </div>
        </div>
      </div>

      <div class="rounded-2xl px-3.5 py-2.5 flex items-center justify-between gap-2" style="background: var(--surface);">
        <div class="min-w-0">
          <div class="text-[10px] font-semibold uppercase tracking-wider" style="color: var(--fg-dim);">Today</div>
          <div class="flex items-baseline gap-1.5">
            <span class="text-[19px] font-bold tabular-nums leading-tight" style="color: var(--fg);">
              ${usage.today_spend_usd.toFixed(2)}
            </span>
            <span class="text-[10.5px] tabular-nums" style="color: var(--fg-muted);">
              {usage.today_sessions} sess
            </span>
          </div>
        </div>
        <button
          onclick={onRefresh}
          disabled={loading}
          class="w-8 h-8 rounded-full flex items-center justify-center cursor-pointer transition hover:bg-[var(--surface-hover)] disabled:opacity-40"
          style="background: var(--surface-2); color: var(--fg);"
          title="Rescan local logs"
        >
          <Glyph name="refresh" size={14} class={loading ? 'animate-spin-slow' : ''} />
        </button>
      </div>
    </div>

    <!-- Per-Tool Circular 5h Ring + 16-Segment Weekly Bar Meter -->
    <div class="flex flex-col gap-2">
      {#each activeTools as tool (tool.id)}
        <div
          class="rounded-2xl px-3 py-2.5 flex items-center justify-between gap-3"
          style="background: var(--surface);"
        >
          <!-- Solid Brand Emblem + Name -->
          <div class="flex items-center gap-2.5 w-[132px] shrink-0">
            <Glyph name={tool.id} size={28} />
            <div class="min-w-0">
              <div class="text-[12px] font-bold truncate leading-tight" style="color: var(--fg);">{tool.name}</div>
              <div class="text-[9.5px] truncate mt-0.5" style="color: var(--fg-dim);">{tool.subtitle}</div>
            </div>
          </div>

          <!-- 5-Hour Circular Progress Ring (Reference Image 3) -->
          <div class="flex items-center gap-2 shrink-0">
            <RingGauge pct={tool.primary.pct} size={38} stroke={4} />
            <div class="w-[74px]">
              <div class="text-[10.5px] font-bold leading-tight" style="color: var(--fg);">{tool.primary.label}</div>
              <div class="text-[9px] truncate mt-0.5" style="color: var(--fg-dim);">{tool.primary.reset_text}</div>
            </div>
          </div>

          <!-- 7-Day 16-Segment Luminous Bar Meter (Reference Image 2) -->
          <div class="flex-1 min-w-0 flex flex-col gap-1">
            <div class="flex items-baseline justify-between text-[10px]">
              <span class="font-semibold" style="color: var(--fg-muted);">{tool.secondary.label}</span>
              <span class="font-bold tabular-nums" style="color: var(--fg);">{Math.round(tool.secondary.pct)}%</span>
            </div>
            <SegMeter pct={tool.secondary.pct} segments={14} height={11} />
            <div class="text-[9px] truncate" style="color: var(--fg-dim);">{tool.secondary.reset_text}</div>
          </div>
        </div>
      {/each}
    </div>

    {#if idleTools.length > 0}
      <button
        onclick={() => (showIdle = !showIdle)}
        class="text-[10.5px] font-medium px-2 py-0.5 text-left cursor-pointer"
        style="color: var(--fg-dim);"
      >
        {showIdle ? '▾' : '▸'} {idleTools.length} idle {idleTools.length === 1 ? 'tool' : 'tools'} ({idleTools.map((t) => t.name).join(', ')})
      </button>
    {/if}
  {/if}
</div>
