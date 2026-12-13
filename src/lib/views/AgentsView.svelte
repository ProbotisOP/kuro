<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import Glyph from '../Glyph.svelte';
  import type { AgentsSnapshot } from '../types';

  let {
    snapshot,
    onUpdate,
    onToast,
  }: {
    snapshot: AgentsSnapshot;
    onUpdate: (s: AgentsSnapshot) => void;
    onToast: (msg: string) => void;
  } = $props();

  const working = $derived(snapshot.agents.filter((a) => a.state !== 'done'));
  const done = $derived(snapshot.agents.filter((a) => a.state === 'done'));

  function agentBrand(id: string): string {
    const l = id.toLowerCase();
    if (l.includes('claude')) return 'claude';
    if (l.includes('codex')) return 'codex';
    if (l.includes('cursor')) return 'cursor';
    return 'antigravity';
  }

  async function decide(id: string, decision: 'allow' | 'deny') {
    onUpdate(await invoke<AgentsSnapshot>('respond_approval', { id, decision }));
  }

  async function clearOne(agentId: string) {
    onUpdate(await invoke<AgentsSnapshot>('clear_agent', { agentId }));
  }

  async function clearDone() {
    let cur = snapshot;
    for (const a of done) {
      cur = await invoke<AgentsSnapshot>('clear_agent', { agentId: a.agent_id });
    }
    onUpdate(cur);
  }

  async function copyHook() {
    const cmd = `$tok=(Get-Content "${snapshot.token_path}").Trim(); Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:${snapshot.port}/api/approve" -Headers @{Authorization="Bearer $tok"} -ContentType "application/json" -Body '{"agent_id":"claude","agent_name":"Claude · src","tool":"Bash","summary":"cargo build --release"}'`;
    await invoke('copy_text', { text: cmd });
    onToast('Copied hook snippet');
  }

  async function demo() {
    onUpdate(await invoke<AgentsSnapshot>('trigger_demo_approval'));
  }
</script>

<div class="view-enter flex flex-col gap-3 h-full overflow-y-auto kuro-scroll pr-1">
  {#if snapshot.approvals.length > 0}
    <section class="flex flex-col gap-1.5">
      <div class="flex items-center justify-between px-1">
        <div class="flex items-center gap-1.5 text-[10px] font-bold tracking-wider uppercase" style="color: var(--fg-dim);">
          <span>Pending Approvals</span>
          <span class="px-1.5 py-[1px] rounded-full bg-amber-500 text-black text-[9px]">
            {snapshot.approvals.length}
          </span>
        </div>
        <span class="text-[10px] font-mono" style="color: var(--fg-dim);">Ctrl+Alt+Y / N</span>
      </div>
      {#each snapshot.approvals as item (item.id)}
        <div
          class="rounded-2xl px-3.5 py-2.5 flex items-center justify-between gap-2.5"
          style="background: rgba(245, 158, 11, 0.14); border: 1px solid rgba(245, 158, 11, 0.35);"
        >
          <div class="flex items-center gap-2.5 min-w-0 flex-1">
            <Glyph name={agentBrand(item.agent_id)} size={24} />
            <div class="min-w-0 flex-1">
              <div class="flex items-center gap-1.5">
                <span class="text-[12px] font-bold truncate" style="color: var(--fg);">{item.agent_name}</span>
                <span class="text-[10px] font-mono px-1.5 py-0.5 rounded bg-black/30 text-amber-300">{item.tool}</span>
              </div>
              <div class="text-[11px] font-mono truncate mt-0.5" style="color: var(--fg-muted);">{item.summary}</div>
            </div>
          </div>
          <div class="flex items-center gap-1.5 shrink-0">
            <button
              onclick={() => decide(item.id, 'allow')}
              class="w-8 h-8 rounded-full bg-emerald-500 text-black flex items-center justify-center cursor-pointer hover:brightness-110"
              title="Allow"
            >
              <Glyph name="check" size={16} />
            </button>
            <button
              onclick={() => decide(item.id, 'deny')}
              class="w-8 h-8 rounded-full bg-rose-500/25 text-rose-400 flex items-center justify-center cursor-pointer hover:bg-rose-500/40"
              title="Deny"
            >
              <Glyph name="close" size={15} />
            </button>
          </div>
        </div>
      {/each}
    </section>
  {/if}

  {#if working.length > 0}
    <section class="flex flex-col gap-1.5">
      <div class="text-[10px] font-bold tracking-wider uppercase px-1" style="color: var(--fg-dim);">
        Working ({working.length})
      </div>
      {#each working as ag (ag.agent_id)}
        <div class="rounded-2xl px-3.5 py-2.5 flex items-center justify-between gap-2.5" style="background: var(--surface);">
          <div class="flex items-center gap-2.5 min-w-0">
            <Glyph name={agentBrand(ag.agent_id)} size={24} />
            <div class="min-w-0">
              <div class="text-[12px] font-bold truncate" style="color: var(--fg);">{ag.name}</div>
              <div class="text-[11px] truncate" style="color: var(--fg-muted);">{ag.message}</div>
            </div>
          </div>
          <div class="flex items-center gap-2 shrink-0">
            {#if ag.cost_usd != null}
              <span class="text-[11px] font-semibold tabular-nums" style="color: var(--fg-muted);">≈${ag.cost_usd.toFixed(2)}</span>
            {/if}
            <button onclick={() => clearOne(ag.agent_id)} class="w-6 h-6 rounded-full flex items-center justify-center hover:bg-white/10 cursor-pointer" style="color: var(--fg-dim);">
              <Glyph name="close" size={12} />
            </button>
          </div>
        </div>
      {/each}
    </section>
  {/if}

  {#if done.length > 0}
    <section class="flex flex-col gap-1.5">
      <div class="flex items-center justify-between px-1">
        <span class="text-[10px] font-bold tracking-wider uppercase" style="color: var(--fg-dim);">Done ({done.length})</span>
        <button onclick={clearDone} class="text-[10px] font-bold text-rose-500 hover:underline cursor-pointer">CLEAR</button>
      </div>
      {#each done as ag (ag.agent_id)}
        <div class="rounded-2xl px-3.5 py-2.5 flex items-center justify-between gap-2.5" style="background: var(--surface);">
          <div class="flex items-center gap-2.5 min-w-0">
            <Glyph name={agentBrand(ag.agent_id)} size={24} />
            <div class="min-w-0">
              <div class="text-[12px] font-bold truncate" style="color: var(--fg);">{ag.name}</div>
              <div class="text-[11px] truncate" style="color: var(--fg-muted);">{ag.message}</div>
            </div>
          </div>
          <button onclick={() => clearOne(ag.agent_id)} class="w-6 h-6 rounded-full flex items-center justify-center hover:bg-white/10 cursor-pointer" style="color: var(--fg-dim);">
            <Glyph name="close" size={12} />
          </button>
        </div>
      {/each}
    </section>
  {/if}

  {#if snapshot.approvals.length === 0 && snapshot.agents.length === 0}
    <div class="flex-1 flex flex-col items-center justify-center text-center gap-2.5 py-4">
      <div class="flex items-center gap-2">
        <Glyph name="antigravity" size={26} />
        <Glyph name="claude" size={26} />
        <Glyph name="codex" size={26} />
      </div>
      <div class="text-[13px] font-bold" style="color: var(--fg);">Coding Agent Bridge Ready</div>
      <div class="text-[11px] max-w-[310px]" style="color: var(--fg-muted);">
        Authenticated local server on <span class="font-mono">127.0.0.1:{snapshot.port}</span>. Approve or deny tool calls straight from the island.
      </div>
      <div class="flex items-center gap-2 mt-1">
        <button
          onclick={copyHook}
          class="flex items-center gap-1.5 px-3 py-1.5 rounded-full text-[11px] font-semibold cursor-pointer"
          style="background: var(--surface-2); color: var(--fg);"
        >
          <Glyph name="copy" size={13} /> Copy Hook
        </button>
        <button
          onclick={demo}
          class="flex items-center gap-1.5 px-3.5 py-1.5 rounded-full text-[11px] font-bold text-black cursor-pointer"
          style="background: var(--accent);"
        >
          <Glyph name="agents" size={13} /> Test Approval
        </button>
      </div>
    </div>
  {:else}
    <div class="mt-auto pt-1 flex items-center justify-end gap-2">
      <button onclick={copyHook} class="text-[10.5px] font-semibold px-2.5 py-1 rounded-full cursor-pointer" style="background: var(--surface-2); color: var(--fg-muted);">
        Copy Hook
      </button>
      <button onclick={demo} class="text-[10.5px] font-semibold px-2.5 py-1 rounded-full cursor-pointer" style="background: var(--surface-2); color: var(--fg-muted);">
        Test Alert
      </button>
    </div>
  {/if}
</div>
