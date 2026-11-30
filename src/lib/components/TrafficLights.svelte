<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';
  import { sound } from '../audio';
  import { ipc } from '../ipc';

  let hovered = $state(false);
  let focused = $state(true);
  let maximized = $state(false);

  const win = getCurrentWindow();

  onMount(() => {
    const onFocus = () => (focused = true);
    const onBlur = () => (focused = false);
    window.addEventListener('focus', onFocus);
    window.addEventListener('blur', onBlur);

    let unlistenResize: (() => void) | undefined;
    void win.isMaximized().then((m) => (maximized = m)).catch(() => {});
    void win
      .onResized(async () => {
        try {
          maximized = await win.isMaximized();
        } catch {}
      })
      .then((fn) => (unlistenResize = fn))
      .catch(() => {});

    return () => {
      window.removeEventListener('focus', onFocus);
      window.removeEventListener('blur', onBlur);
      if (unlistenResize) unlistenResize();
    };
  });

  function stopDrag(e: MouseEvent) {
    e.stopPropagation();
  }

  async function handleClose() {
    sound.playClick(0.9);
    await ipc.windowClose();
  }

  async function handleMinimize() {
    sound.playClick(1.0);
    await ipc.windowMinimize();
  }

  async function handleMaximize() {
    sound.playClick(1.12);
    maximized = await ipc.windowToggleMaximize();
  }
</script>

<div
  class="traffic-lights"
  class:dimmed={!focused && !hovered}
  role="toolbar"
  tabindex="-1"
  aria-label="Contrôles fenêtre"
  onmouseenter={() => (hovered = true)}
  onmouseleave={() => (hovered = false)}
  onmousedown={stopDrag}
>
  <button
    type="button"
    class="dot close spring-press"
    title="Fermer"
    onmousedown={stopDrag}
    onclick={handleClose}
    aria-label="Fermer la fenêtre"
  >
    {#if hovered}
      <svg viewBox="0 0 12 12" class="glyph">
        <path d="M3.5 3.5l5 5M8.5 3.5l-5 5" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" />
      </svg>
    {/if}
  </button>

  <button
    type="button"
    class="dot minimize spring-press"
    title="Réduire"
    onmousedown={stopDrag}
    onclick={handleMinimize}
    aria-label="Réduire la fenêtre"
  >
    {#if hovered}
      <svg viewBox="0 0 12 12" class="glyph">
        <path d="M2.8 6h6.4" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
      </svg>
    {/if}
  </button>

  <button
    type="button"
    class="dot maximize spring-press"
    title={maximized ? 'Restaurer' : 'Agrandir'}
    onmousedown={stopDrag}
    onclick={handleMaximize}
    aria-label={maximized ? 'Restaurer la fenêtre' : 'Agrandir la fenêtre'}
  >
    {#if hovered}
      <svg viewBox="0 0 12 12" class="glyph">
        {#if maximized}
          <path d="M3.2 4.8h4v4h-4zM5 3.2h3.8V7" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round" />
        {:else}
          <polygon points="3.5,3.5 7.5,3.5 3.5,7.5" fill="currentColor" />
          <polygon points="8.5,8.5 4.5,8.5 8.5,4.5" fill="currentColor" />
        {/if}
      </svg>
    {/if}
  </button>
</div>

<style>
  .traffic-lights {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 6px;
    position: relative;
    z-index: 10;
  }

  .dot {
    width: 12.5px;
    height: 12.5px;
    border-radius: 50%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    box-shadow: inset 0 0 0 0.5px rgba(0, 0, 0, 0.22);
    transition:
      transform 0.25s var(--spring-snappy),
      background-color 0.18s ease,
      filter 0.18s ease;
  }

  .dot:hover {
    transform: scale(1.12);
    filter: brightness(0.95);
  }

  .close {
    background: #ff5f57;
    color: #4d0000;
  }

  .minimize {
    background: #febc2e;
    color: #794c00;
  }

  .maximize {
    background: #28c840;
    color: #00550d;
  }

  .dimmed .dot {
    background: var(--dot-inactive);
    box-shadow: none;
  }

  .glyph {
    width: 8.5px;
    height: 8.5px;
    opacity: 0.85;
  }
</style>
