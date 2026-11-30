<script lang="ts">
  let {
    theme = 'light',
    wallpaperMode = 'frame205',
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

<div class="organic-canvas" class:dark={theme === 'dark'} aria-hidden="true">
  {#if resolvedImg}
    <img class="wallpaper-img" src={resolvedImg} alt="" decoding="async" />
    <div class="wallpaper-scrim"></div>
  {:else if wallpaperMode === 'organic'}
    <div class="paint-base"></div>
    <svg class="paint-clouds" viewBox="0 0 1600 1000" preserveAspectRatio="xMidYMid slice">
      <defs>
        <radialGradient id="wash-sky" cx="52%" cy="28%" r="65%">
          <stop offset="0%" stop-color={theme === 'dark' ? '#274b7a' : '#dcecf9'} stop-opacity="0.95" />
          <stop offset="60%" stop-color={theme === 'dark' ? '#13243f' : '#b7cce2'} stop-opacity="0.72" />
          <stop offset="100%" stop-color={theme === 'dark' ? '#090e1a' : '#d2cbbd'} stop-opacity="0" />
        </radialGradient>
        <radialGradient id="wash-gold" cx="50%" cy="50%" r="50%">
          <stop offset="0%" stop-color={theme === 'dark' ? '#92613a' : '#f4dfc1'} stop-opacity={theme === 'dark' ? '0.46' : '0.92'} />
          <stop offset="60%" stop-color={theme === 'dark' ? '#4a3123' : '#e0c098'} stop-opacity={theme === 'dark' ? '0.26' : '0.68'} />
          <stop offset="100%" stop-color="#c9a579" stop-opacity="0" />
        </radialGradient>
        <radialGradient id="wash-terra" cx="50%" cy="50%" r="50%">
          <stop offset="0%" stop-color={theme === 'dark' ? '#7a4033' : '#d9a48a'} stop-opacity={theme === 'dark' ? '0.42' : '0.72'} />
          <stop offset="100%" stop-color="#a86d57" stop-opacity="0" />
        </radialGradient>
        <radialGradient id="wash-sage" cx="50%" cy="50%" r="50%">
          <stop offset="0%" stop-color={theme === 'dark' ? '#1f5e59' : '#9eb8a7'} stop-opacity={theme === 'dark' ? '0.42' : '0.68'} />
          <stop offset="100%" stop-color="#607b6e" stop-opacity="0" />
        </radialGradient>
        <filter id="soft-oil" x="-15%" y="-15%" width="130%" height="130%">
          <feGaussianBlur stdDeviation="42" />
        </filter>
      </defs>
      <rect width="1600" height="1000" fill="url(#wash-sky)" />
      <g filter="url(#soft-oil)">
        <ellipse cx="340" cy="780" rx="520" ry="340" fill="url(#wash-terra)" />
        <ellipse cx="1280" cy="760" rx="540" ry="360" fill="url(#wash-sage)" />
        <ellipse cx="800" cy="480" rx="640" ry="330" fill="url(#wash-gold)" />
      </g>
    </svg>
  {:else}
    <div class="minimal-base"></div>
  {/if}
  <div class="canvas-vignette"></div>
</div>

<style>
  .organic-canvas {
    position: absolute;
    inset: 0;
    overflow: hidden;
    pointer-events: none;
    z-index: 0;
    background: #d9cfbf;
    transition: background-color 0.55s ease;
  }

  .organic-canvas.dark {
    background: #0a101c;
  }

  .wallpaper-img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center;
    transform: scale(1.01);
    transition: opacity 0.6s ease, filter 0.6s ease;
  }

  .organic-canvas.dark .wallpaper-img {
    filter: brightness(0.62) saturate(0.88) contrast(1.06);
  }

  .wallpaper-scrim {
    position: absolute;
    inset: 0;
    background: radial-gradient(
      ellipse 78% 60% at 50% 44%,
      rgba(255, 250, 242, 0.24) 0%,
      rgba(232, 224, 210, 0.08) 60%,
      rgba(30, 24, 18, 0.14) 100%
    );
  }

  .organic-canvas.dark .wallpaper-scrim {
    background: radial-gradient(
      ellipse 78% 60% at 50% 44%,
      rgba(12, 18, 30, 0.25) 0%,
      rgba(8, 12, 22, 0.55) 100%
    );
  }

  .paint-base {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(ellipse 90% 60% at 50% 18%, rgba(255, 250, 240, 0.65), transparent 72%),
      radial-gradient(ellipse 75% 55% at 15% 88%, rgba(196, 138, 108, 0.36), transparent 68%),
      radial-gradient(ellipse 75% 55% at 88% 85%, rgba(128, 164, 152, 0.38), transparent 68%);
  }

  .organic-canvas.dark .paint-base {
    background:
      radial-gradient(ellipse 85% 60% at 52% 16%, rgba(44, 108, 176, 0.35), transparent 70%),
      radial-gradient(ellipse 70% 50% at 14% 86%, rgba(126, 74, 54, 0.25), transparent 70%),
      radial-gradient(ellipse 70% 50% at 86% 84%, rgba(28, 86, 80, 0.28), transparent 70%);
  }

  .paint-clouds {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0.96;
  }

  .minimal-base {
    position: absolute;
    inset: 0;
    background: linear-gradient(155deg, #eef2f7 0%, #dfe7f2 100%);
  }

  .organic-canvas.dark .minimal-base {
    background: linear-gradient(155deg, #10151f 0%, #090d14 100%);
  }

  .canvas-vignette {
    position: absolute;
    inset: 0;
    background: radial-gradient(circle at 50% 42%, transparent 56%, rgba(15, 20, 30, 0.14) 100%);
  }

  .organic-canvas.dark .canvas-vignette {
    background: radial-gradient(circle at 50% 42%, transparent 45%, rgba(4, 8, 16, 0.42) 100%);
  }
</style>
