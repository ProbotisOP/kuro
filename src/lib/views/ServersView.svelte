<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import Glyph from '../Glyph.svelte';
  import type { DevServer, SavedCommand, WorkspacePreset } from '../types';

  let {
    workspaces,
    servers,
    commands,
    onWorkspacesChange,
    onServersChange,
    onCommandsChange,
    onTypingChange,
    onToast,
  }: {
    workspaces: WorkspacePreset[];
    servers: DevServer[];
    commands: SavedCommand[];
    onWorkspacesChange: (w: WorkspacePreset[]) => void;
    onServersChange: (s: DevServer[]) => void;
    onCommandsChange: (c: SavedCommand[]) => void;
    onTypingChange: (active: boolean) => void;
    onToast: (msg: string) => void;
  } = $props();

  let savingWs = $state(false);
  let wsName = $state('');
  let addingCmd = $state(false);
  let newLabel = $state('');
  let newCmd = $state('');

  async function saveCurrentWorkspace() {
    const label = wsName.trim() || `Workspace ${workspaces.length + 1}`;
    const updated = await invoke<WorkspacePreset[]>('save_workspace', { name: label });
    onWorkspacesChange(updated);
    wsName = '';
    savingWs = false;
    onTypingChange(false);
    onToast(`Saved "${label}"`);
  }

  async function restoreWs(id: string) {
    try {
      const msg = await invoke<string>('restore_workspace', { id });
      onToast(msg);
    } catch (e) {
      onToast(String(e));
    }
  }

  async function deleteWs(id: string) {
    onWorkspacesChange(await invoke<WorkspacePreset[]>('delete_workspace', { id }));
  }

  async function refreshServers() {
    onServersChange(await invoke<DevServer[]>('get_dev_servers'));
  }

  async function killServer(pid: number) {
    onServersChange(await invoke<DevServer[]>('kill_dev_server', { pid }));
    onToast(`Stopped PID ${pid}`);
  }

  function addCommand() {
    const cmd = newCmd.trim();
    if (!cmd) return;
    const label = newLabel.trim() || cmd.slice(0, 24);
    onCommandsChange([...commands, { id: String(Date.now()), label, cmd }]);
    newLabel = '';
    newCmd = '';
    addingCmd = false;
    onTypingChange(false);
  }

  async function runCmd(item: SavedCommand) {
    try {
      const out = await invoke<string>('run_saved_cmd', { cmd: item.cmd });
      onToast(`${item.label}: ${out}`);
    } catch (e) {
      onToast(`${item.label} failed`);
    }
  }
</script>

<div class="view-enter flex flex-col gap-3 h-full overflow-y-auto kuro-scroll pr-1">
  <!-- Pillar 06: Workspace Memory (Save & Restore Open Window Arrangements) -->
  <section class="flex flex-col gap-1.5">
    <div class="flex items-center justify-between px-1">
      <div class="flex items-center gap-1.5 text-[10px] font-bold tracking-wider uppercase" style="color: var(--fg-dim);">
        <span>Workspaces</span>
        <span class="px-1.5 py-[1px] rounded-full text-[9px]" style="background: var(--surface-2); color: var(--fg);">
          {workspaces.length}
        </span>
      </div>
      <button
        onclick={() => (savingWs = !savingWs)}
        class="text-[10px] font-bold cursor-pointer flex items-center gap-0.5"
        style="color: var(--accent);"
      >
        <Glyph name="plus" size={11} /> {savingWs ? 'CANCEL' : 'SAVE LAYOUT'}
      </button>
    </div>

    {#if savingWs}
      <div class="rounded-2xl p-2 flex gap-1.5" style="background: var(--surface);">
        <input
          type="text"
          bind:value={wsName}
          onfocus={() => onTypingChange(true)}
          onblur={() => onTypingChange(false)}
          onkeydown={(e) => e.key === 'Enter' && saveCurrentWorkspace()}
          placeholder="Name (e.g. Coding, Study, Trading)…"
          class="flex-1 rounded-xl px-2.5 py-1 text-[11px] outline-none"
          style="background: var(--surface-2); color: var(--fg);"
        />
        <button
          onclick={saveCurrentWorkspace}
          class="px-3 py-1 rounded-xl text-[11px] font-bold text-black cursor-pointer"
          style="background: var(--accent);"
        >
          Capture
        </button>
      </div>
    {/if}

    {#if workspaces.length === 0 && !savingWs}
      <div class="text-[11px] px-1" style="color: var(--fg-muted);">
        Capture your open app windows & positions to restore any setup in 1 click.
      </div>
    {:else}
      {#each workspaces as ws (ws.id)}
        <div class="rounded-2xl px-3.5 py-2 flex items-center justify-between gap-2" style="background: var(--surface);">
          <div class="min-w-0 flex-1">
            <div class="text-[12px] font-bold truncate" style="color: var(--fg);">{ws.name}</div>
            <div class="text-[10px] truncate" style="color: var(--fg-muted);">
              {ws.windows.length} windows · {ws.windows.slice(0, 3).map((w) => w.app).join(', ')}
            </div>
          </div>
          <div class="flex items-center gap-1.5 shrink-0">
            <button
              onclick={() => restoreWs(ws.id)}
              class="px-2.5 py-1 rounded-full text-[10.5px] font-bold text-black cursor-pointer"
              style="background: var(--accent);"
            >
              Restore
            </button>
            <button
              onclick={() => deleteWs(ws.id)}
              class="w-7 h-7 rounded-full bg-rose-500/20 text-rose-400 flex items-center justify-center cursor-pointer"
            >
              <Glyph name="trash" size={12} />
            </button>
          </div>
        </div>
      {/each}
    {/if}
  </section>

  <!-- Running Dev Servers -->
  <section class="flex flex-col gap-1.5">
    <div class="flex items-center justify-between px-1">
      <div class="flex items-center gap-1.5 text-[10px] font-bold tracking-wider uppercase" style="color: var(--fg-dim);">
        <span>Dev Servers</span>
        <span class="px-1.5 py-[1px] rounded-full text-[9px]" style="background: var(--surface-2); color: var(--fg);">
          {servers.length}
        </span>
      </div>
      <button onclick={refreshServers} class="w-6 h-6 rounded-full flex items-center justify-center hover:bg-white/10 cursor-pointer" style="color: var(--fg-dim);">
        <Glyph name="refresh" size={12} />
      </button>
    </div>

    {#if servers.length === 0}
      <div class="text-[11px] px-1" style="color: var(--fg-muted);">No local dev servers detected.</div>
    {:else}
      {#each servers as srv (srv.port)}
        <div class="rounded-2xl px-3.5 py-2 flex items-center justify-between gap-2" style="background: var(--surface);">
          <div class="flex items-center gap-2.5 min-w-0">
            <span class="w-2.5 h-2.5 rounded-full shrink-0" style="background: var(--accent);"></span>
            <div class="min-w-0">
              <div class="text-[12px] font-bold truncate" style="color: var(--fg);">localhost:{srv.port}</div>
              <div class="text-[10px]" style="color: var(--fg-muted);">{srv.process} · PID {srv.pid}</div>
            </div>
          </div>
          <div class="flex items-center gap-1.5 shrink-0">
            <button
              onclick={() => invoke('open_external', { target: srv.url })}
              class="w-7 h-7 rounded-full flex items-center justify-center cursor-pointer"
              style="background: var(--surface-2); color: var(--fg);"
            >
              <Glyph name="external" size={13} />
            </button>
            <button
              onclick={() => killServer(srv.pid)}
              class="w-7 h-7 rounded-full bg-rose-500/20 text-rose-400 flex items-center justify-center cursor-pointer"
            >
              <Glyph name="trash" size={13} />
            </button>
          </div>
        </div>
      {/each}
    {/if}
  </section>

  <!-- Saved 1-Click Commands -->
  <section class="flex flex-col gap-1.5">
    <div class="flex items-center justify-between px-1">
      <span class="text-[10px] font-bold tracking-wider uppercase" style="color: var(--fg-dim);">Commands</span>
      <button
        onclick={() => (addingCmd = !addingCmd)}
        class="text-[10px] font-bold text-rose-500 hover:underline cursor-pointer flex items-center gap-0.5"
      >
        <Glyph name="plus" size={11} /> {addingCmd ? 'CANCEL' : 'ADD'}
      </button>
    </div>

    {#if addingCmd}
      <div class="rounded-2xl p-2 flex flex-col gap-1.5" style="background: var(--surface);">
        <input
          type="text"
          bind:value={newLabel}
          onfocus={() => onTypingChange(true)}
          onblur={() => onTypingChange(false)}
          placeholder="Label (e.g. Flush DNS)"
          class="w-full rounded-xl px-2.5 py-1 text-[11px] outline-none"
          style="background: var(--surface-2); color: var(--fg);"
        />
        <div class="flex gap-1.5">
          <input
            type="text"
            bind:value={newCmd}
            onfocus={() => onTypingChange(true)}
            onblur={() => onTypingChange(false)}
            onkeydown={(e) => e.key === 'Enter' && addCommand()}
            placeholder="PowerShell command…"
            class="flex-1 rounded-xl px-2.5 py-1 text-[11px] font-mono outline-none"
            style="background: var(--surface-2); color: var(--fg);"
          />
          <button onclick={addCommand} class="px-3 py-1 rounded-xl text-[11px] font-bold text-black cursor-pointer" style="background: var(--accent);">
            Save
          </button>
        </div>
      </div>
    {/if}

    {#each commands as c (c.id)}
      <div class="rounded-2xl px-3.5 py-2 flex items-center justify-between gap-2" style="background: var(--surface);">
        <div class="min-w-0 flex-1">
          <div class="text-[12px] font-bold truncate" style="color: var(--fg);">{c.label}</div>
          <div class="text-[10px] font-mono truncate" style="color: var(--fg-muted);">{c.cmd}</div>
        </div>
        <div class="flex items-center gap-1.5 shrink-0">
          <button onclick={() => runCmd(c)} class="w-7 h-7 rounded-full text-black flex items-center justify-center cursor-pointer" style="background: var(--accent);">
            <Glyph name="play" size={12} />
          </button>
          <button onclick={() => onCommandsChange(commands.filter((x) => x.id !== c.id))} class="w-7 h-7 rounded-full bg-rose-500/20 text-rose-400 flex items-center justify-center cursor-pointer">
            <Glyph name="trash" size={12} />
          </button>
        </div>
      </div>
    {/each}
  </section>
</div>
