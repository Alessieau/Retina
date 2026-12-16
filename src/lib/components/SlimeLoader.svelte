<script lang="ts">
  let {
    url,
    waking = false,
    tunnelLabel = 'Encrypted DNS',
  }: {
    url: string;
    waking?: boolean;
    tunnelLabel?: string;
  } = $props();

  const host = $derived.by(() => {
    try {
      return new URL(url).hostname.replace(/^www\./, '') || url;
    } catch {
      return url;
    }
  });
</script>

<div class="studio-loader">
  <div class="aura-orb" aria-hidden="true"></div>

  <div class="loader-copy">
    <span class="loader-kicker">
      <span class="live-dot"></span>
      {waking ? 'Instant wake' : tunnelLabel}
    </span>
    <h2 class="loader-host">{host}</h2>
    <div class="thin-progress">
      <div class="thin-sweep"></div>
    </div>
  </div>
</div>

<style>
  .studio-loader {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    background: var(--bg-paper);
    padding: 40px;
  }

  .aura-orb {
    position: absolute;
    width: 420px;
    height: 420px;
    border-radius: 50%;
    background: radial-gradient(circle, var(--accent-glow) 0%, transparent 68%);
    filter: blur(42px);
    animation: auraBreath 3s ease-in-out infinite;
    pointer-events: none;
  }

  .loader-copy {
    position: relative;
    z-index: 2;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 14px;
    width: 100%;
    max-width: 520px;
    animation: fadeSlideUp 0.4s var(--spring-slime) both;
  }

  .loader-kicker {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    color: var(--text-secondary);
  }

  .live-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }

  .loader-host {
    font-family: var(--font-display);
    font-size: clamp(2.4rem, 5.5vw, 4.4rem);
    font-weight: 800;
    letter-spacing: -0.052em;
    line-height: 0.9;
    color: var(--text-primary);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .thin-progress {
    position: relative;
    width: 180px;
    height: 1.5px;
    background: var(--border-dry);
    overflow: hidden;
    margin-top: 4px;
  }

  .thin-sweep {
    position: absolute;
    top: 0;
    left: 0;
    width: 40%;
    height: 100%;
    background: var(--accent);
    animation: sweep 1.15s var(--spring-fluid) infinite;
  }

  @keyframes sweep {
    0% {
      transform: translateX(-105%);
    }
    100% {
      transform: translateX(280%);
    }
  }

  @keyframes auraBreath {
    0%, 100% {
      transform: scale(0.92);
      opacity: 0.55;
    }
    50% {
      transform: scale(1.08);
      opacity: 0.95;
    }
  }
</style>
