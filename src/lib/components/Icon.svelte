<script lang="ts">
  export type IconName =
    | 'shield'
    | 'shield-off'
    | 'lock'
    | 'unlock'
    | 'globe'
    | 'plus'
    | 'search'
    | 'sidebar'
    | 'back'
    | 'forward'
    | 'reload'
    | 'sleep'
    | 'wake'
    | 'close'
    | 'volume'
    | 'mute'
    | 'sparkles'
    | 'key'
    | 'copy'
    | 'eye'
    | 'eye-off'
    | 'trash'
    | 'check'
    | 'settings'
    | 'cpu'
    | 'onion'
    | 'compass'
    | 'bolt'
    | 'sun'
    | 'moon'
    | 'chevron-left'
    | 'chevron-right'
    | 'chevron-down'
    | 'leaf'
    | 'layers'
    | 'star'
    | 'folder'
    | 'gauge'
    | 'pin'
    | 'calendar';

  let {
    name,
    size = 15,
    stroke = 1.75,
    class: className = '',
  }: {
    name: IconName;
    size?: number;
    stroke?: number;
    class?: string;
  } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={stroke}
  stroke-linecap="round"
  stroke-linejoin="round"
  class={className}
  aria-hidden="true"
>
  {#if name === 'shield'}
    <path d="M12 2.5L4.5 5.5v6c0 5 3.2 8.9 7.5 10 4.3-1.1 7.5-5 7.5-10v-6L12 2.5z" />
    <path d="M9.5 12l1.8 1.8 3.6-3.8" />
  {:else if name === 'shield-off'}
    <path d="M19.5 11.5v-6L12 2.5 8.5 3.9" />
    <path d="M4.5 6.8v4.7c0 5 3.2 8.9 7.5 10 1.8-.5 3.4-1.5 4.7-2.8" />
    <path d="M3 3l18 18" />
  {:else if name === 'lock'}
    <rect x="4.5" y="10.5" width="15" height="10" rx="2.5" />
    <path d="M8 10.5V7a4 4 0 0 1 8 0v3.5" />
  {:else if name === 'unlock'}
    <rect x="4.5" y="10.5" width="15" height="10" rx="2.5" />
    <path d="M8 10.5V7a4 4 0 0 1 7.7-1.5" />
  {:else if name === 'globe'}
    <circle cx="12" cy="12" r="9" />
    <path d="M3.6 9h16.8M3.6 15h16.8" />
    <ellipse cx="12" cy="12" rx="4" ry="9" />
  {:else if name === 'plus'}
    <path d="M12 5v14M5 12h14" />
  {:else if name === 'search'}
    <circle cx="11" cy="11" r="7" />
    <path d="M20 20l-3.8-3.8" />
  {:else if name === 'sidebar'}
    <rect x="3" y="4" width="18" height="16" rx="3" />
    <path d="M9 4v16" />
  {:else if name === 'back'}
    <path d="M15 6l-6 6 6 6" />
  {:else if name === 'forward'}
    <path d="M9 6l6 6-6 6" />
  {:else if name === 'reload'}
    <path d="M20 11a8 8 0 1 0 2 5.3" />
    <path d="M20 4v7h-7" />
  {:else if name === 'sleep'}
    <path d="M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5a8.5 8.5 0 1 0 11 11z" />
  {:else if name === 'wake'}
    <circle cx="12" cy="12" r="4.5" />
    <path d="M12 2.5v2.2M12 19.3v2.2M4.7 4.7l1.6 1.6M17.7 17.7l1.6 1.6M2.5 12h2.2M19.3 12h2.2M4.7 19.3l1.6-1.6M17.7 6.3l1.6-1.6" />
  {:else if name === 'close'}
    <path d="M6.5 6.5l11 11M17.5 6.5l-11 11" />
  {:else if name === 'volume'}
    <path d="M11 5L6 9H3v6h3l5 4V5z" />
    <path d="M15.5 8.5a5 5 0 0 1 0 7" />
    <path d="M18.5 6a8.5 8.5 0 0 1 0 12" />
  {:else if name === 'mute'}
    <path d="M11 5L6 9H3v6h3l5 4V5z" />
    <path d="M16 9l5 6M21 9l-5 6" />
  {:else if name === 'sparkles'}
    <path d="M12 3l1.8 4.6L18.5 9.5l-4.7 1.9L12 16l-1.8-4.6L5.5 9.5l4.7-1.9L12 3z" />
    <path d="M18.5 16.5l.8 2 2 .8-2 .8-.8 2-.8-2-2-.8 2-.8.8-2z" />
  {:else if name === 'key'}
    <circle cx="8" cy="15" r="4" />
    <path d="M11 12l8.5-8.5M16.5 6.5l2.5 2.5M14 9l2 2" />
  {:else if name === 'copy'}
    <rect x="9" y="9" width="11" height="11" rx="2" />
    <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
  {:else if name === 'eye'}
    <path d="M2 12s3.8-6.5 10-6.5S22 12 22 12s-3.8 6.5-10 6.5S2 12 2 12z" />
    <circle cx="12" cy="12" r="2.8" />
  {:else if name === 'eye-off'}
    <path d="M3 3l18 18" />
    <path d="M10.6 5.6A10.6 10.6 0 0 1 12 5.5c6.2 0 10 6.5 10 6.5a17 17 0 0 1-3.2 4.1" />
    <path d="M6.4 6.7C3.8 8.6 2 12 2 12s3.8 6.5 10 6.5c1.6 0 3.1-.4 4.4-1" />
  {:else if name === 'trash'}
    <path d="M4 6h16M9 6V4h6v2M6.5 6l1 14h9l1-14" />
  {:else if name === 'check'}
    <path d="M5 12.5l4.5 4.5L19.5 7" />
  {:else if name === 'settings'}
    <circle cx="12" cy="12" r="3" />
    <path d="M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1a2 2 0 0 1-2.8 2.8l-.1-.1a1.6 1.6 0 0 0-1.8-.3 1.6 1.6 0 0 0-1 1.5V21a2 2 0 0 1-4 0v-.2a1.6 1.6 0 0 0-1-1.5 1.6 1.6 0 0 0-1.8.3l-.1.1a2 2 0 0 1-2.8-2.8l.1-.1a1.6 1.6 0 0 0 .3-1.8 1.6 1.6 0 0 0-1.5-1H3a2 2 0 0 1 0-4h.2a1.6 1.6 0 0 0 1.5-1 1.6 1.6 0 0 0-.3-1.8l-.1-.1a2 2 0 0 1 2.8-2.8l.1.1a1.6 1.6 0 0 0 1.8.3h.1a1.6 1.6 0 0 0 1-1.5V3a2 2 0 0 1 4 0v.2a1.6 1.6 0 0 0 1 1.5 1.6 1.6 0 0 0 1.8-.3l.1-.1a2 2 0 0 1 2.8 2.8l-.1.1a1.6 1.6 0 0 0-.3 1.8v.1a1.6 1.6 0 0 0 1.5 1H21a2 2 0 0 1 0 4h-.2a1.6 1.6 0 0 0-1.5 1z" />
  {:else if name === 'cpu'}
    <rect x="6" y="6" width="12" height="12" rx="2" />
    <rect x="9.5" y="9.5" width="5" height="5" rx="1" />
    <path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4" />
  {:else if name === 'onion'}
    <circle cx="12" cy="12" r="9" />
    <circle cx="12" cy="12" r="5.5" />
    <circle cx="12" cy="12" r="2" />
  {:else if name === 'compass'}
    <circle cx="12" cy="12" r="9.5" />
    <polygon points="15.5 8.5 13.5 13.5 8.5 15.5 10.5 10.5 15.5 8.5" />
  {:else if name === 'bolt'}
    <path d="M13 2L4.5 13.5H11L10 22l8.5-11.5H12L13 2z" />
  {:else if name === 'sun'}
    <circle cx="12" cy="12" r="4" />
    <path d="M12 2.5v2M12 19.5v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2.5 12h2M19.5 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
  {:else if name === 'moon'}
    <path d="M20.2 14.4A8.2 8.2 0 0 1 9.6 3.8a8.2 8.2 0 1 0 10.6 10.6z" />
  {:else if name === 'chevron-left'}
    <path d="M15 6l-6 6 6 6" />
  {:else if name === 'chevron-right'}
    <path d="M9 6l6 6-6 6" />
  {:else if name === 'chevron-down'}
    <path d="M6 9l6 6 6-6" />
  {:else if name === 'leaf'}
    <path d="M19 4c-7 0-12 4.2-12 11 0 1.9.6 3.6 1.6 5C10.5 15.8 14 12 19 10c-.6 4.8-3.8 8-8.2 8.8" />
  {:else if name === 'layers'}
    <polygon points="12 3 3 8 12 13 21 8 12 3" />
    <path d="M3 13l9 5 9-5" />
    <path d="M3 17.5l9 5 9-5" />
  {:else if name === 'star'}
    <polygon points="12 2.8 14.9 8.7 21.4 9.6 16.7 14.2 17.8 20.6 12 17.6 6.2 20.6 7.3 14.2 2.6 9.6 9.1 8.7 12 2.8" />
  {:else if name === 'folder'}
    <path d="M3 7a2 2 0 0 1 2-2h4.5l2 2H19a2 2 0 0 1 2 2v8.5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z" />
  {:else if name === 'gauge'}
    <path d="M12 14l3.5-3.5" />
    <path d="M4.6 17A8.5 8.5 0 1 1 19.4 17" />
  {:else if name === 'pin'}
    <path d="M12 17v5" />
    <path d="M8.5 4.5h7l-1.2 5.2L17 12.5v1.5H7v-1.5l2.7-2.8L8.5 4.5z" />
  {:else if name === 'calendar'}
    <rect x="3.5" y="5" width="17" height="15.5" rx="3" />
    <path d="M8 3.2v3M16 3.2v3M3.5 9.5h17" />
  {/if}
</svg>
