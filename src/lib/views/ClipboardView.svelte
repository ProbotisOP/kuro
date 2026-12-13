<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import Glyph from '../Glyph.svelte';
  import type { ClipItem } from '../types';
  import { fmtAgo, getSmartAction } from '../transforms';

  let {
    clips,
    onUpdate,
    onToast,
    onTypingChange,
  }: {
    clips: ClipItem[];
    onUpdate: (items: ClipItem[]) => void;
    onToast: (msg: string) => void;
    onTypingChange: (active: boolean) => void;
  } = $props();

  let query = $state('');

  async function refresh() {
    onUpdate(await invoke<ClipItem[]>('list_clips', { query }));
  }

  async function paste(content: string, plainText = false) {
    await invoke('paste_clip', { content, plainText });
    onToast(plainText ? 'Pasted plain text' : 'Pasted');
  }

  async function togglePin(id: number) {
    onUpdate(await invoke<ClipItem[]>('toggle_pin_clip', { id }));
  }

  async function remove(id: number) {
    onUpdate(await invoke<ClipItem[]>('delete_clip', { id }));
  }

  async function clearAll() {
    onUpdate(await invoke<ClipItem[]>('clear_unpinned_clips'));
  }

  function lineCountLabel(s: string): string {
    const lines = s.split(/\r?\n/).length;
    return lines > 1 ? ` · ${lines} lines` : '';
  }
</script>

<div class="view-enter flex flex-col gap-2 h-full">
  <div class="flex items-center justify-between gap-2 px-0.5">
    <div class="flex items-center gap-1.5 text-[10px] font-bold tracking-wider uppercase" style="color: var(--fg-dim);">
      <span>Copied</span>
      {#if clips.length > 0}
        <span class="px-1.5 py-[1px] rounded-full text-[9px]" style="background: var(--surface-2); color: var(--fg);">
          {clips.length}
        </span>
      {/if}
    </div>

    <div class="flex items-center gap-2">
      <div class="flex items-center gap-1.5 rounded-full px-2.5 py-1 w-44" style="background: var(--surface);">
        <span style="color: var(--fg-dim);"><Glyph name="search" size={12} /></span>
        <input
          type="text"
          bind:value={query}
          oninput={refresh}
          onfocus={() => onTypingChange(true)}
          onblur={() => onTypingChange(false)}
          placeholder="Filter clips…"
          class="w-full bg-transparent text-[11px] outline-none"
          style="color: var(--fg);"
        />
      </div>
      {#if clips.length > 0}
        <button onclick={clearAll} class="text-[10px] font-bold text-rose-500 hover:underline cursor-pointer">
          CLEAR
        </button>
      {/if}
    </div>
  </div>

  {#if clips.length === 0}
    <div class="flex-1 flex flex-col items-center justify-center text-center gap-1.5 py-6">
      <span style="color: var(--fg-dim);"><Glyph name="clipboard" size={26} /></span>
      <div class="text-[13px] font-bold" style="color: var(--fg);">Nothing copied yet</div>
      <div class="text-[11px] max-w-[280px]" style="color: var(--fg-muted);">
        Your last 80 copies wait here (unpinned expire in 24h). Click any entry to paste right back.
      </div>
    </div>
  {:else}
    <div class="flex-1 overflow-y-auto kuro-scroll flex flex-col gap-1 pr-0.5">
      {#each clips as item (item.id)}
        {@const smart = getSmartAction(item.content, item.kind)}
        <div
          class="py-2 px-3 rounded-xl flex items-center justify-between gap-2 group transition-colors hover:bg-[var(--surface-hover)]"
          style="background: var(--surface);"
        >
          <button
            onclick={() => paste(item.content, false)}
            class="min-w-0 flex-1 text-left cursor-pointer flex items-start gap-2.5"
          >
            {#if item.kind === 'color'}
              <span
                class="w-4 h-4 rounded-full mt-0.5 shrink-0 border"
                style="background: {item.content.trim()}; border-color: var(--border-rim);"
              ></span>
            {/if}
            <div class="min-w-0 flex-1">
              <div class="text-[12px] font-semibold truncate" style="color: var(--fg);">
                {item.content.replace(/\s+/g, ' ')}
              </div>
              <div class="text-[10px] mt-0.5" style="color: var(--fg-dim);">
                {fmtAgo(item.created_at)}{lineCountLabel(item.content)}
              </div>
            </div>
          </button>

          <div class="flex items-center gap-1 shrink-0">
            {#if smart}
              <button
                onclick={() => {
                  invoke('copy_text', { text: smart.result });
                  onToast(`${smart.label} copied`);
                }}
                class="px-2 py-0.5 rounded-full text-[10px] font-semibold flex items-center gap-1 cursor-pointer"
                style="background: color-mix(in srgb, var(--accent) 20%, transparent); color: var(--accent);"
              >
                <Glyph name="wand" size={10} /> {smart.label}
              </button>
            {/if}
            <button
              onclick={() => {
                invoke('copy_text', { text: item.content });
                onToast('Copied');
              }}
              class="w-7 h-7 rounded-full flex items-center justify-center opacity-0 group-hover:opacity-100 transition cursor-pointer hover:bg-white/10"
              style="color: var(--fg-muted);"
              title="Copy again"
            >
              <Glyph name="copy" size={13} />
            </button>
            <button
              onclick={() => togglePin(item.id)}
              class="w-7 h-7 rounded-full flex items-center justify-center transition cursor-pointer {item.pinned ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'}"
              style="color: {item.pinned ? 'var(--accent)' : 'var(--fg-muted)'};"
              title={item.pinned ? 'Unpin' : 'Pin'}
            >
              <Glyph name="pin" size={13} />
            </button>
            <button
              onclick={() => remove(item.id)}
              class="w-7 h-7 rounded-full flex items-center justify-center opacity-40 hover:opacity-100 hover:text-rose-500 transition cursor-pointer"
              style="color: var(--fg-muted);"
              title="Delete"
            >
              <Glyph name="close" size={12} />
            </button>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>
