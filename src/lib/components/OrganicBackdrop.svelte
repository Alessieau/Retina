<script lang="ts">
  let {
    theme = 'light',
    wallpaperMode = 'minimal',
    customWallpaper = '',
  }: {
    theme?: 'light' | 'dark';
    wallpaperMode?: 'frame205' | 'organic' | 'minimal' | 'custom';
    customWallpaper?: string;
  } = $props();

  const resolvedImg = $derived.by(() => {
    if (wallpaperMode === 'custom' && customWallpaper) return customWallpaper;
    if (wallpaperMode === 'frame205') return '/wallpapers/frame-205.jpg';
    return null;
  });
</script>

<div class="editorial-backdrop" class:dark={theme === 'dark'} aria-hidden="true">
  {#if resolvedImg}
    <img class="wallpaper-img" src={resolvedImg} alt="" decoding="async" />
    <div class="wallpaper-scrim"></div>
  {:else if wallpaperMode === 'organic'}
    <div class="ambient-aura"></div>
  {/if}
</div>

<style>
  .editorial-backdrop {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
    z-index: 0;
    background: var(--bg-paper);
    transition: background-color 0.38s ease;
  }

  .wallpaper-img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center;
    opacity: 0.24;
    transition: opacity 0.5s ease;
  }

  .editorial-backdrop.dark .wallpaper-img {
    filter: brightness(0.5);
    opacity: 0.28;
  }

  .wallpaper-scrim {
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, rgba(248, 248, 247, 0.65) 0%, rgba(248, 248, 247, 0.35) 100%);
  }

  .editorial-backdrop.dark .wallpaper-scrim {
    background: linear-gradient(180deg, rgba(11, 11, 12, 0.72) 0%, rgba(11, 11, 12, 0.45) 100%);
  }

  .ambient-aura {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(ellipse 65% 45% at 72% 18%, var(--accent-soft), transparent 72%);
  }
</style>
