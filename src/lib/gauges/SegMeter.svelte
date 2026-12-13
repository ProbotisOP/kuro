<script lang="ts">
  // 16-segment vertical pill bar meter (inspired by reference image 2 espresso/timer meter)
  let {
    pct,
    segments = 16,
    height = 16,
  }: {
    pct: number;
    segments?: number;
    height?: number;
  } = $props();

  const clamped = $derived(Math.max(0, Math.min(100, pct)));
  const activeCount = $derived(Math.round((clamped / 100) * segments));
  const fill = $derived(
    clamped >= 90 ? '#f43f5e' : clamped >= 75 ? '#f59e0b' : 'var(--accent)'
  );
</script>

<div class="flex items-center gap-[2.5px] w-full" style="height: {height}px;">
  {#each Array(segments) as _, i}
    <div
      class="flex-1 h-full rounded-full transition-colors duration-200"
      style="background: {i < activeCount ? fill : 'var(--surface-2)'}; opacity: {i < activeCount ? 1 : 0.65};"
    ></div>
  {/each}
</div>
