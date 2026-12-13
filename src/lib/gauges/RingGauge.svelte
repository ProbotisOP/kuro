<script lang="ts">
  // Circular luminous ring gauge (Dynamic Island ring style)
  let {
    pct,
    size = 36,
    stroke = 3.5,
    color = '',
    showText = true,
  }: {
    pct: number;
    size?: number;
    stroke?: number;
    color?: string;
    showText?: boolean;
  } = $props();

  const clamped = $derived(Math.max(0, Math.min(100, pct)));
  const r = $derived((size - stroke) / 2);
  const circ = $derived(2 * Math.PI * r);
  const offset = $derived(circ * (1 - clamped / 100));
  const ringColor = $derived(
    color || (clamped >= 90 ? '#f43f5e' : clamped >= 75 ? '#f59e0b' : 'var(--accent)')
  );
</script>

<div class="relative inline-flex items-center justify-center shrink-0" style="width: {size}px; height: {size}px;">
  <svg width={size} height={size} viewBox="0 0 {size} {size}" class="-rotate-90">
    <circle
      cx={size / 2}
      cy={size / 2}
      r={r}
      fill="none"
      stroke="var(--surface-2)"
      stroke-width={stroke}
    />
    <circle
      cx={size / 2}
      cy={size / 2}
      r={r}
      fill="none"
      stroke={ringColor}
      stroke-width={stroke}
      stroke-linecap="round"
      stroke-dasharray={circ}
      stroke-dashoffset={offset}
      style="transition: stroke-dashoffset 400ms var(--ease-fluid);"
    />
  </svg>
  {#if showText}
    <span
      class="absolute text-[9.5px] font-bold tabular-nums"
      style="color: var(--fg);"
    >
      {Math.round(clamped)}%
    </span>
  {/if}
</div>
