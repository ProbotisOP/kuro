<script lang="ts">
  // Semicircular luminous segmented instrument gauge (Apple Watch Ultra style)
  let {
    value,
    label,
    detail = '',
    size = 114,
  }: {
    value: number;
    label: string;
    detail?: string;
    size?: number;
  } = $props();

  const clamped = $derived(Math.max(0, Math.min(100, value)));
  const r = 42;
  const cx = 56;
  const cy = 54;
  const arcLen = Math.PI * r;
  const dashOffset = $derived(arcLen * (1 - clamped / 100));
  const needleAngle = $derived(-180 + (clamped / 100) * 180);
  const rad = $derived((needleAngle * Math.PI) / 180);
  const nx = $derived(cx + r * Math.cos(rad));
  const ny = $derived(cy + r * Math.sin(rad));

  const gaugeColor = $derived(
    clamped >= 85 ? '#f43f5e' : clamped >= 65 ? '#f59e0b' : 'var(--accent)'
  );
</script>

<div class="flex flex-col items-center">
  <svg width={size} height={size * 0.62} viewBox="0 0 112 68" class="overflow-visible">
    <!-- Segmented background zones -->
    <path
      d="M 14 54 A 42 42 0 0 1 98 54"
      fill="none"
      stroke="var(--surface-2)"
      stroke-width="9"
      stroke-linecap="round"
    />
    <!-- Active luminous progress arc -->
    <path
      d="M 14 54 A 42 42 0 0 1 98 54"
      fill="none"
      stroke={gaugeColor}
      stroke-width="9"
      stroke-linecap="round"
      stroke-dasharray={arcLen}
      stroke-dashoffset={dashOffset}
      style="transition: stroke-dashoffset 400ms var(--ease-fluid), stroke 250ms ease;"
    />
    <!-- Crisp hardware indicator bead -->
    <circle
      cx={nx}
      cy={ny}
      r="4.5"
      fill="#ffffff"
      stroke={gaugeColor}
      stroke-width="2"
      style="transition: cx 400ms var(--ease-fluid), cy 400ms var(--ease-fluid);"
    />
    <!-- Centered numeric readout -->
    <text
      x={cx}
      y={cy - 4}
      text-anchor="middle"
      fill="var(--fg)"
      font-size="18"
      font-weight="700"
      style="font-variant-numeric: tabular-nums;"
    >
      {Math.round(clamped)}%
    </text>
    <text x={cx} y={cy + 10} text-anchor="middle" fill="var(--fg-muted)" font-size="9.5" font-weight="600">
      {label}
    </text>
  </svg>
  {#if detail}
    <span class="text-[10px] tabular-nums -mt-0.5" style="color: var(--fg-dim);">{detail}</span>
  {/if}
</div>
