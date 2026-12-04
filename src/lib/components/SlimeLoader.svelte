<script lang="ts">
  let {
    url,
    waking = false,
    tunnelLabel = 'Direct + DoH',
  }: {
    url: string;
    waking?: boolean;
    tunnelLabel?: string;
  } = $props();

  const host = $derived.by(() => {
    try {
      return new URL(url).hostname || url;
    } catch {
      return url;
    }
  });
</script>

<div class="slime-stage">
  <svg class="svg-defs" aria-hidden="true">
    <defs>
      <filter id="gateway-slime-goo">
        <feGaussianBlur in="SourceGraphic" stdDeviation="10" result="blur" />
        <feColorMatrix
          in="blur"
          mode="matrix"
          values="1 0 0 0 0  0 1 0 0 0  0 0 1 0 0  0 0 0 26 -11"
          result="goo"
        />
        <feComposite in="SourceGraphic" in2="goo" operator="atop" />
      </filter>
    </defs>
  </svg>

  <div class="ambient-glow"></div>
  <div class="ripple-ring ring-1"></div>
  <div class="ripple-ring ring-2"></div>

  <div class="loader-center">
    <div class="goo-box">
      <div class="goo-core">
        <div class="goo-sheen"></div>
      </div>
      <div class="goo-drop drop-a"></div>
      <div class="goo-drop drop-b"></div>
      <div class="goo-drop drop-c"></div>
      <div class="goo-drop drop-d"></div>
    </div>

    <div class="halo-ring"></div>

    <div class="copy-stack">
      <span class="badge-pill glass-surface">
        <span class="pulse-dot"></span>
        {waking ? 'Réveil instantané depuis la veille' : tunnelLabel}
      </span>
      <h2 class="serif-title target-host">{host}</h2>
      <p class="sub-status">
        {waking
          ? 'Restauration du conteneur éphémère isolé…'
          : 'Tunnel chiffré & filtrage anti-traqueurs actifs…'}
      </p>
    </div>

    <div class="progress-track">
      <div class="progress-liquid"></div>
    </div>
  </div>
</div>

<style>
  .slime-stage {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    background:
      radial-gradient(circle at 50% 42%, var(--accent-soft), transparent 62%),
      var(--bg-surface);
  }

  .svg-defs {
    position: absolute;
    width: 0;
    height: 0;
    pointer-events: none;
  }

  .ambient-glow {
    position: absolute;
    width: 360px;
    height: 360px;
    border-radius: 50%;
    background: radial-gradient(circle, var(--accent-glow) 0%, transparent 70%);
    filter: blur(34px);
    animation: glowBreath 3.2s ease-in-out infinite;
    pointer-events: none;
  }

  .ripple-ring {
    position: absolute;
    width: 120px;
    height: 120px;
    border-radius: 50%;
    border: 1px solid var(--accent-soft);
    pointer-events: none;
    animation: slimeRipple 2.8s cubic-bezier(0.16, 1, 0.3, 1) infinite;
  }

  .ring-2 {
    animation-delay: 1.4s;
  }

  .loader-center {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 20px;
    z-index: 2;
    animation: fadeSlideUp 0.36s var(--spring-soft) both;
  }

  .goo-box {
    position: relative;
    width: 158px;
    height: 158px;
    display: flex;
    align-items: center;
    justify-content: center;
    filter: url(#gateway-slime-goo);
  }

  .goo-core {
    position: relative;
    width: 54px;
    height: 54px;
    border-radius: 50%;
    background: linear-gradient(135deg, var(--accent-bright) 0%, var(--accent) 50%, var(--accent-deep) 100%);
    animation: slimePulse 2.6s ease-in-out infinite;
  }

  .goo-sheen {
    position: absolute;
    top: 9px;
    left: 11px;
    width: 16px;
    height: 10px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.52);
    transform: rotate(-28deg);
  }

  .goo-drop {
    position: absolute;
    border-radius: 50%;
    background: linear-gradient(145deg, var(--accent-bright) 0%, var(--accent-deep) 100%);
  }

  .drop-a {
    width: 26px;
    height: 26px;
    animation: slimeOrbitA 2.2s cubic-bezier(0.45, 0.05, 0.55, 0.95) infinite;
  }

  .drop-b {
    width: 22px;
    height: 22px;
    animation: slimeOrbitB 2.7s cubic-bezier(0.45, 0.05, 0.55, 0.95) infinite;
  }

  .drop-c {
    width: 16px;
    height: 16px;
    animation: slimeOrbitC 1.95s ease-in-out infinite;
  }

  .drop-d {
    width: 13px;
    height: 13px;
    animation: slimeOrbitD 2.4s ease-in-out infinite;
  }

  .halo-ring {
    position: absolute;
    top: 13px;
    width: 132px;
    height: 132px;
    border-radius: 50%;
    border: 1px solid var(--border-hairline);
    box-shadow: inset 0 0 28px var(--accent-soft);
    pointer-events: none;
  }

  .copy-stack {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    text-align: center;
  }

  .badge-pill {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 5px 13px;
    border-radius: 999px;
    color: var(--text-primary);
    font-size: 11.5px;
    font-weight: 550;
  }

  .pulse-dot {
    width: 6.5px;
    height: 6.5px;
    border-radius: 50%;
    background: var(--accent);
    box-shadow: 0 0 8px var(--accent-glow);
    animation: dotFlash 1.4s ease-in-out infinite;
  }

  .target-host {
    font-size: 24px;
    color: var(--text-primary);
    max-width: 440px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sub-status {
    font-size: 12.5px;
    color: var(--text-secondary);
  }

  .progress-track {
    width: 230px;
    height: 4.5px;
    border-radius: 999px;
    background: var(--bg-input);
    overflow: hidden;
    position: relative;
  }

  .progress-liquid {
    position: absolute;
    top: 0;
    left: 0;
    height: 100%;
    width: 48%;
    border-radius: 999px;
    background: linear-gradient(90deg, transparent, var(--accent-bright), var(--accent-deep), transparent);
    animation: liquidSweep 1.25s var(--spring-fluid) infinite;
  }

  @keyframes slimeOrbitC {
    0%, 100% {
      transform: translate(0px, -32px) scale(0.9);
    }
    50% {
      transform: translate(0px, 34px) scale(1.25, 0.88);
    }
  }

  @keyframes slimeOrbitD {
    0%, 100% {
      transform: translate(-30px, 0px) scale(0.85);
    }
    50% {
      transform: translate(34px, -6px) scale(1.18, 0.92);
    }
  }

  @keyframes slimeRipple {
    0% {
      transform: scale(0.75);
      opacity: 0.7;
    }
    100% {
      transform: scale(2.1);
      opacity: 0;
    }
  }

  @keyframes liquidSweep {
    0% {
      transform: translateX(-110%) scaleX(0.8);
    }
    50% {
      transform: translateX(65%) scaleX(1.3);
    }
    100% {
      transform: translateX(240%) scaleX(0.8);
    }
  }

  @keyframes glowBreath {
    0%, 100% {
      transform: scale(0.94);
      opacity: 0.6;
    }
    50% {
      transform: scale(1.1);
      opacity: 1;
    }
  }

  @keyframes dotFlash {
    0%, 100% {
      opacity: 1;
      transform: scale(1);
    }
    50% {
      opacity: 0.4;
      transform: scale(0.75);
    }
  }
</style>
