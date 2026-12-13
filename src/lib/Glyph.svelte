<script lang="ts">
  // Custom solid SF-Symbol-inspired filled glyphs & brand marks (zero thin wireframe icons)
  let {
    name,
    size = 16,
    class: cls = '',
  }: {
    name: string;
    size?: number;
    class?: string;
  } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="currentColor"
  class="shrink-0 {cls}"
  aria-hidden="true"
>
  {#if name === 'home'}
    <rect x="3" y="3" width="8" height="8" rx="2.5" />
    <rect x="13" y="3" width="8" height="8" rx="2.5" opacity="0.65" />
    <rect x="3" y="13" width="18" height="8" rx="2.5" />
  {:else if name === 'agents'}
    <path d="M12 2c.7 4.4 2.6 6.3 7 7-4.4.7-6.3 2.6-7 7-.7-4.4-2.6-6.3-7-7 4.4-.7 6.3-2.6 7-7Z" />
    <circle cx="18.5" cy="18.5" r="2.5" opacity="0.7" />
  {:else if name === 'limits'}
    <path d="M12 4a9 9 0 0 0-9 9c0 2.6 1.1 5 2.9 6.6a1.2 1.2 0 0 0 1.7-.1l1.2-1.4a1 1 0 0 0-.1-1.4A5.5 5.5 0 0 1 6.5 13a5.5 5.5 0 1 1 11 0 5.5 5.5 0 0 1-2.2 3.7 1 1 0 0 0-.1 1.4l1.2 1.4a1.2 1.2 0 0 0 1.7.1A9 9 0 0 0 12 4Z" />
    <path d="M12.9 12.1a1.6 1.6 0 1 0-1.8 1.8l3.7-4.4-1.9 2.6Z" />
    <circle cx="12" cy="13.5" r="2.1" />
  {:else if name === 'pulse'}
    <rect x="3" y="12" width="3.6" height="9" rx="1.8" opacity="0.55" />
    <rect x="8.2" y="7" width="3.6" height="14" rx="1.8" opacity="0.8" />
    <rect x="13.4" y="3" width="3.6" height="18" rx="1.8" />
    <rect x="18.6" y="9" width="3.6" height="12" rx="1.8" opacity="0.7" />
  {:else if name === 'clipboard'}
    <rect x="7" y="2.5" width="10" height="4" rx="2" />
    <path d="M6.5 5H6a2.5 2.5 0 0 0-2.5 2.5v12A2.5 2.5 0 0 0 6 22h12a2.5 2.5 0 0 0 2.5-2.5v-12A2.5 2.5 0 0 0 18 5h-.5v1a2.5 2.5 0 0 1-2.5 2.5H9A2.5 2.5 0 0 1 6.5 6V5Zm2 7.2h7a1 1 0 1 1 0 2h-7a1 1 0 1 1 0-2Zm0 4h4.5a1 1 0 1 1 0 2h-4.5a1 1 0 1 1 0-2Z" />
  {:else if name === 'servers'}
    <rect x="2.5" y="4" width="19" height="16" rx="4" />
    <path d="M7.2 9.2 10.6 12l-3.4 2.8" fill="none" stroke="var(--notch-bg)" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" />
    <line x1="12.5" y1="15" x2="16.8" y2="15" stroke="var(--notch-bg)" stroke-width="2.1" stroke-linecap="round" />
  {:else if name === 'play'}
    <path d="M7 5.2c0-1.1 1.2-1.8 2.2-1.2l10.2 6.8a1.4 1.4 0 0 1 0 2.4L9.2 20c-1 .6-2.2-.1-2.2-1.2V5.2Z" />
  {:else if name === 'pause'}
    <rect x="5.5" y="4.5" width="4.8" height="15" rx="2" />
    <rect x="13.7" y="4.5" width="4.8" height="15" rx="2" />
  {:else if name === 'prev'}
    <rect x="4" y="5.5" width="3" height="13" rx="1.5" />
    <path d="M18.8 5.6c1-.6 2.2.1 2.2 1.2v10.4c0 1.1-1.2 1.8-2.2 1.2L9.2 13a1.2 1.2 0 0 1 0-2l9.6-5.4Z" />
  {:else if name === 'next'}
    <rect x="17" y="5.5" width="3" height="13" rx="1.5" />
    <path d="M5.2 5.6C4.2 5 3 5.7 3 6.8v10.4c0 1.1 1.2 1.8 2.2 1.2L14.8 13a1.2 1.2 0 0 0 0-2L5.2 5.6Z" />
  {:else if name === 'wifi'}
    <path d="M12 18.5a2 2 0 1 1 0-4 2 2 0 0 1 0 4Z" />
    <path d="M7.5 13.6a6.4 6.4 0 0 1 9 0 1.2 1.2 0 0 1-1.7 1.7 4 4 0 0 0-5.6 0 1.2 1.2 0 0 1-1.7-1.7Z" />
    <path d="M3.8 10a11.6 11.6 0 0 1 16.4 0 1.2 1.2 0 1 1-1.7 1.7 9.2 9.2 0 0 0-13 0A1.2 1.2 0 0 1 3.8 10Z" />
  {:else if name === 'bluetooth'}
    <path d="M12.2 2.4a1.1 1.1 0 0 1 1.1.3l4.6 4.3a1.2 1.2 0 0 1-.1 1.8L14 12l3.8 3.2a1.2 1.2 0 0 1 .1 1.8l-4.6 4.3a1.1 1.1 0 0 1-1.9-.8v-6.1l-3.4 2.9a1.1 1.1 0 1 1-1.4-1.7l4.3-3.6-4.3-3.6a1.1 1.1 0 1 1 1.4-1.7l3.4 2.9V3.5a1.1 1.1 0 0 1 .8-1.1Zm1.4 3.7v3.6l2-1.8-2-1.8Zm0 8.2v3.6l2-1.8-2-1.8Z" />
  {:else if name === 'volume'}
    <path d="M4 9.5a2 2 0 0 1 2-2h2.8l4.7-3.7c.9-.7 2.2-.1 2.2 1.1v14.2c0 1.2-1.3 1.8-2.2 1.1l-4.7-3.7H6a2 2 0 0 1-2-2v-5Z" />
    <path d="M18.3 8.8a1.1 1.1 0 0 1 1.6 0 4.6 4.6 0 0 1 0 6.4 1.1 1.1 0 1 1-1.6-1.5 2.4 2.4 0 0 0 0-3.4 1.1 1.1 0 0 1 0-1.5Z" />
  {:else if name === 'mute'}
    <path d="M4 9.5a2 2 0 0 1 2-2h2.8l4.7-3.7c.9-.7 2.2-.1 2.2 1.1v14.2c0 1.2-1.3 1.8-2.2 1.1l-4.7-3.7H6a2 2 0 0 1-2-2v-5Z" />
    <path d="m17.5 9.5 4 5m0-5-4 5" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" />
  {:else if name === 'battery'}
    <rect x="2" y="6.5" width="17.5" height="11" rx="3" />
    <rect x="20.5" y="9.8" width="2" height="4.4" rx="1" />
  {:else if name === 'bolt'}
    <path d="M13.5 2 4.5 13h6.2l-1.2 9 9.5-11.5h-6.2L13.5 2Z" />
  {:else if name === 'search'}
    <path d="M10.8 3.2a7.6 7.6 0 1 0 4.7 13.6l3.9 3.9a1.4 1.4 0 0 0 2-2l-3.9-3.9a7.6 7.6 0 0 0-6.7-11.6Zm0 3a4.6 4.6 0 1 1 0 9.2 4.6 4.6 0 0 1 0-9.2Z" />
  {:else if name === 'settings'}
    <path d="M10.4 2.5h3.2l.7 2.4c.6.2 1.2.5 1.7.8l2.3-1 2.2 2.2-1 2.3c.3.5.6 1.1.8 1.7l2.4.7v3.2l-2.4.7c-.2.6-.5 1.2-.8 1.7l1 2.3-2.2 2.2-2.3-1c-.5.3-1.1.6-1.7.8l-.7 2.4h-3.2l-.7-2.4c-.6-.2-1.2-.5-1.7-.8l-2.3 1-2.2-2.2 1-2.3c-.3-.5-.6-1.1-.8-1.7l-2.4-.7v-3.2l2.4-.7c.2-.6.5-1.2.8-1.7l-1-2.3 2.2-2.2 2.3 1c.5-.3 1.1-.6 1.7-.8l.7-2.4ZM12 8.7a3.3 3.3 0 1 0 0 6.6 3.3 3.3 0 0 0 0-6.6Z" />
  {:else if name === 'mic'}
    <rect x="8.5" y="2.5" width="7" height="11.5" rx="3.5" />
    <path d="M5.5 11.5a1.1 1.1 0 0 1 2.2 0 4.3 4.3 0 0 0 8.6 0 1.1 1.1 0 1 1 2.2 0 6.5 6.5 0 0 1-5.4 6.4V20h2.4a1.1 1.1 0 1 1 0 2.2h-7a1.1 1.1 0 1 1 0-2.2h2.4v-2.1a6.5 6.5 0 0 1-5.4-6.4Z" />
  {:else if name === 'mic-off'}
    <path d="M15.5 11.2V6a3.5 3.5 0 0 0-6.5-1.8l6.5 7ZM8.5 9.8v.7a3.5 3.5 0 0 0 5.3 3l-5.3-3.7Z" />
    <path d="M4.2 4.2 19.8 19.8" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" />
  {:else if name === 'coffee'}
    <path d="M4 6.5a1.5 1.5 0 0 1 1.5-1.5h11A1.5 1.5 0 0 1 18 6.5v1h1.3a3.2 3.2 0 1 1 0 6.4H18v.6a5.5 5.5 0 0 1-5.5 5.5h-3A5.5 5.5 0 0 1 4 14.5v-8Zm14 3.2v2h1.3a1 1 0 1 0 0-2H18Z" />
  {:else if name === 'camera'}
    <path d="M9.2 4.5h5.6l1.3 2H19a2.5 2.5 0 0 1 2.5 2.5v9A2.5 2.5 0 0 1 19 20.5H5A2.5 2.5 0 0 1 2.5 18V9A2.5 2.5 0 0 1 5 6.5h2.9l1.3-2ZM12 9.5a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z" />
  {:else if name === 'sun'}
    <circle cx="12" cy="12" r="4.5" />
    <path d="M12 2.5v2.2m0 14.6v2.2M2.5 12h2.2m14.6 0h2.2M5.3 5.3l1.6 1.6m10.2 10.2 1.6 1.6m0-13.4-1.6 1.6M6.9 17.1l-1.6 1.6" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" />
  {:else if name === 'headphones'}
    <path d="M12 3.5a8.5 8.5 0 0 0-8.5 8.5v5a3 3 0 0 0 3 3h1a2 2 0 0 0 2-2v-4a2 2 0 0 0-2-2H5.8a6.2 6.2 0 0 1 12.4 0h-1.7a2 2 0 0 0-2 2v4a2 2 0 0 0 2 2h1a3 3 0 0 0 3-3v-5A8.5 8.5 0 0 0 12 3.5Z" />
  {:else if name === 'timer'}
    <rect x="9" y="2" width="6" height="2.2" rx="1.1" />
    <path d="M12 5.5a8.2 8.2 0 1 0 8.2 8.2A8.2 8.2 0 0 0 12 5.5Zm1.1 8.6a1.1 1.1 0 0 1-2.2 0V9.5a1.1 1.1 0 1 1 2.2 0v4.6Z" />
  {:else if name === 'check'}
    <path d="M5 12.5 9.8 17.2 19 7.5" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" />
  {:else if name === 'close'}
    <path d="m6.5 6.5 11 11m0-11-11 11" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" />
  {:else if name === 'back'}
    <path d="M15 5.5 8.5 12l6.5 6.5" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" />
  {:else if name === 'pin'}
    <path d="m14.8 3.5 5.7 5.7-1.6 1.6-1.4-.5-3.3 3.3.5 3.1-1.5 1.5-3.5-3.5-4.4 4.4-1.4-1.4 4.4-4.4-3.5-3.5 1.5-1.5 3.1.5 3.3-3.3-.5-1.4 1.6-1.6Z" />
  {:else if name === 'copy'}
    <rect x="8.5" y="8" width="11.5" height="13" rx="2.8" />
    <path d="M6.5 16H6a2.5 2.5 0 0 1-2.5-2.5v-8A2.5 2.5 0 0 1 6 3h7.5A2.5 2.5 0 0 1 16 5.5v.8h-6A3.5 3.5 0 0 0 6.5 9.8V16Z" opacity="0.55" />
  {:else if name === 'trash'}
    <path d="M9 3h6l1 2h4v2.2H4V5h4l1-2Zm-3 6h12l-1 11a2 2 0 0 1-2 1.8H9A2 2 0 0 1 7 20L6 9Z" />
  {:else if name === 'external'}
    <path d="M14 4h6v6h-2.2V7.8l-6.6 6.6-1.6-1.6 6.6-6.6H14V4Z" />
    <path d="M5 6.5A2.5 2.5 0 0 0 2.5 9v10A2.5 2.5 0 0 0 5 21.5h10a2.5 2.5 0 0 0 2.5-2.5v-4.5h-2.3V19a.3.3 0 0 1-.3.3H5a.3.3 0 0 1-.3-.3V9a.3.3 0 0 1 .3-.3h4.5V6.5H5Z" opacity="0.7" />
  {:else if name === 'refresh'}
    <path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3L19.5 9V3.5l-1.9 1.9A9.7 9.7 0 1 0 21.7 12h-2.2Z" />
  {:else if name === 'wand'}
    <path d="m14.8 4.2 5 5-11 11-5-5 11-11Z" />
    <circle cx="6.5" cy="5.5" r="1.6" />
    <circle cx="19" cy="17.5" r="1.5" />
  {:else if name === 'music'}
    <path d="M19 4v11.2a3.3 3.3 0 1 1-2.2-3.1V8.4l-7.6 1.8v7A3.3 3.3 0 1 1 7 14.1V6.5L19 4Z" />
  {:else if name === 'spotify'}
    <circle cx="12" cy="12" r="11" fill="#1ed760" />
    <path d="M6.8 9.6c3.3-1 7.6-.8 10.6.9" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" />
    <path d="M7.6 12.9c2.7-.8 6.1-.6 8.6.8" fill="none" stroke="#000" stroke-width="1.8" stroke-linecap="round" />
    <path d="M8.5 16c2.1-.6 4.8-.4 6.8.6" fill="none" stroke="#000" stroke-width="1.5" stroke-linecap="round" />
  {:else if name === 'ytmusic'}
    <circle cx="12" cy="12" r="11" fill="#ff0033" />
    <circle cx="12" cy="12" r="6.8" fill="none" stroke="#fff" stroke-width="1.3" opacity="0.85" />
    <path d="M10.3 8.8 15.6 12l-5.3 3.2V8.8Z" fill="#fff" />
  {:else if name === 'claude'}
    <rect x="1.5" y="1.5" width="21" height="21" rx="6" fill="#d97757" />
    <path d="M12 5v14M5 12h14M7.2 7.2l9.6 9.6m0-9.6-9.6 9.6" stroke="#fff" stroke-width="2.1" stroke-linecap="round" />
  {:else if name === 'antigravity'}
    <rect x="1.5" y="1.5" width="21" height="21" rx="6" fill="#0ea5e9" />
    <path d="M12 5.5 17.5 17.5h-2.9l-1.1-2.5h-3L9.4 17.5H6.5L12 5.5Zm0 4.6-1 2.7h2l-1-2.7Z" fill="#fff" />
  {:else if name === 'codex'}
    <rect x="1.5" y="1.5" width="21" height="21" rx="6" fill="#10b981" />
    <path d="M12 5.5 17.6 8.8v6.4L12 18.5l-5.6-3.3V8.8L12 5.5Z" fill="none" stroke="#fff" stroke-width="2" stroke-linejoin="round" />
    <circle cx="12" cy="12" r="2.2" fill="#fff" />
  {:else if name === 'cursor'}
    <rect x="1.5" y="1.5" width="21" height="21" rx="6" fill="#6366f1" />
    <path d="M7.5 6.5 17.5 11l-4.5 1.6-1.6 4.5-3.9-10.6Z" fill="#fff" />
  {:else if name === 'power'}
    <path d="M12 3.5v7.5" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" />
    <path d="M7.2 6.8a7.2 7.2 0 1 0 9.6 0" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" />
  {:else if name === 'plus'}
    <path d="M12 5v14M5 12h14" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" />
  {:else if name === 'folder'}
    <path d="M3 6.5A2.5 2.5 0 0 1 5.5 4H10l2 2.2h6.5A2.5 2.5 0 0 1 21 8.7v8.8a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5v-11Z" />
  {:else if name === 'file'}
    <path d="M6 3h7.5L19 8.5V19a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Zm7 1.8V9h4.2L13 4.8Z" />
  {:else if name === 'app'}
    <rect x="3" y="3" width="18" height="18" rx="5" />
    <circle cx="12" cy="12" r="3.5" fill="var(--notch-bg)" />
  {:else if name === 'bell'}
    <path d="M12 2.5a1.5 1.5 0 0 1 1.5 1.5v.4A6.5 6.5 0 0 1 18.5 10.7v4.1l1.7 2a1 1 0 0 1-.8 1.7H4.6a1 1 0 0 1-.8-1.7l1.7-2v-4.1a6.5 6.5 0 0 1 5-6.3V4A1.5 1.5 0 0 1 12 2.5Zm-2.4 17.5h4.8a2.4 2.4 0 0 1-4.8 0Z" />
  {:else if name === 'dollar'}
    <circle cx="12" cy="12" r="10.5" />
    <path d="M12 6.5v11m2.8-8.2c0-1.2-1.2-2-2.8-2s-2.8.8-2.8 2c0 2.5 5.6 1.5 5.6 4.4 0 1.2-1.2 2-2.8 2s-2.8-.8-2.8-2" fill="none" stroke="var(--notch-bg)" stroke-width="2" stroke-linecap="round" />
  {/if}
</svg>
