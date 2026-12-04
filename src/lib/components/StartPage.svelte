<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import type {
    AdBlockStats,
    AppSettings,
    InternalRoute,
    MemoryTelemetry,
    NetworkStatus,
    PcAudioSpectrum,
    VaultStatus,
  } from '../types';
  import { sound, type AmbientPreset } from '../audio';
  import { ipc } from '../ipc';
  import GatewayLogo from './GatewayLogo.svelte';
  import Icon from './Icon.svelte';

  let {
    adblock,
    vault,
    network,
    telemetry,
    settings,
    onNavigateUrl,
    onOpenInternal,
    onBurnSession,
  }: {
    adblock: AdBlockStats;
    vault: VaultStatus;
    network: NetworkStatus;
    telemetry: MemoryTelemetry;
    settings: AppSettings;
    onNavigateUrl: (url: string) => void;
    onOpenInternal: (route: InternalRoute) => void;
    onBurnSession: () => void;
  } = $props();

  let quickInput = $state('');
  let scratchNotes = $state(
    '• Navigation 100 % isolée\n• Sans historique disque\n• Effacement total à la fermeture',
  );
  let now = $state(new Date());

  // Reactive Audio Studio state (100% local WASAPI PC Loopback + AnalyserNode, ZERO microphone)
  const BAR_COUNT = 22;
  let audioBars = $state<number[]>(new Array(BAR_COUNT).fill(14));
  let ambientPreset = $state<AmbientPreset>(sound.getAmbientMode());
  let audioEnergy = $state(0);
  let pcAudio: PcAudioSpectrum = { bars: new Array(BAR_COUNT).fill(0), energy: 0, playing: false };
  let pcUpdatedAt = 0;

  const favorites = [
    { id: 'ddg', name: 'DuckDuckGo', url: 'https://duckduckgo.com' },
    { id: 'sp', name: 'Startpage', url: 'https://www.startpage.com' },
    { id: 'wiki', name: 'Wikipedia', url: 'https://fr.wikipedia.org' },
    { id: 'gh', name: 'GitHub', url: 'https://github.com' },
    { id: 'mv', name: 'Mullvad', url: 'https://mullvad.net/fr/check' },
    { id: 'yt', name: 'YouTube', url: 'https://www.youtube.com' },
    { id: 'apple', name: 'Apple', url: 'https://www.apple.com' },
  ] as const;

  const timeString = $derived(
    now.toLocaleTimeString('fr-FR', {
      hour: '2-digit',
      minute: '2-digit',
    }),
  );

  const dateLabel = $derived(
    now.toLocaleDateString('fr-FR', {
      weekday: 'long',
      day: 'numeric',
      month: 'long',
    }),
  );

  const secDeg = $derived(now.getSeconds() * 6);
  const minDeg = $derived(now.getMinutes() * 6 + now.getSeconds() * 0.1);
  const hourDeg = $derived((now.getHours() % 12) * 30 + now.getMinutes() * 0.5);

  const tunnelLabel = $derived.by(() => {
    if (!network.config.enabled) return 'Direct OS';
    if (network.config.mode === 'tor') return `Tor :${network.config.torPort}`;
    if (network.config.mode === 'custom_proxy') return 'Proxy perso';
    return `DoT / DoH · ${network.config.dohProvider}`;
  });

  const chartData = $derived.by(() => {
    const pts = adblock.dailyBuckets.slice(-14);
    const maxV = Math.max(4, ...pts);
    const w = 240;
    const h = 44;
    const coords = pts.map((v, idx) => {
      const x = (idx / Math.max(1, pts.length - 1)) * w;
      const normalized = v > 0 ? v / maxV : 0.14 + Math.sin(idx * 0.85) * 0.08 + (idx / pts.length) * 0.18;
      const y = h - 4 - normalized * (h - 11);
      return [x, y] as const;
    });

    let line = `M ${coords[0][0].toFixed(1)} ${coords[0][1].toFixed(1)}`;
    for (let i = 1; i < coords.length; i++) {
      const [px, py] = coords[i - 1];
      const [cx, cy] = coords[i];
      const mx = ((px + cx) / 2).toFixed(1);
      line += ` C ${mx} ${py.toFixed(1)}, ${mx} ${cy.toFixed(1)}, ${cx.toFixed(1)} ${cy.toFixed(1)}`;
    }
    const area = `${line} L ${w} ${h} L 0 ${h} Z`;
    const last = coords[coords.length - 1];
    return { line, area, endX: last[0], endY: last[1] };
  });

  const ramPct = $derived(Math.min(0.95, Math.max(0.08, telemetry.workingSetMb / 800)));
  const ringCirc = 2 * Math.PI * 18;
  const ringOffset = $derived(ringCirc * (1 - ramPct));

  function selectAmbient(mode: AmbientPreset) {
    sound.setAmbientMode(mode);
    ambientPreset = mode;
    if (mode === 'off') {
      sound.playClick(0.92);
    } else {
      sound.playWake();
    }
  }

  onMount(() => {
    const t = setInterval(() => {
      now = new Date();
    }, 1000);

    let unlistenPcAudio: (() => void) | null = null;
    void ipc.setAudioLoopbackActive(true);
    void listen<PcAudioSpectrum>('gateway://pc-audio-spectrum', (ev) => {
      pcAudio = ev.payload;
      pcUpdatedAt = performance.now();
    }).then((fn) => {
      unlistenPcAudio = fn;
    });

    const bins = new Uint8Array(32);
    let rafId = 0;
    let framePhase = 0;

    const tickAudio = () => {
      const localActive = sound.hasRecentActivity(1800) && sound.getFrequencyBins(bins);
      const pcFresh = performance.now() - pcUpdatedAt < 1200 && (pcAudio.playing || pcAudio.energy > 0);

      if (localActive || pcFresh) {
        framePhase += 0.08;
        let sum = 0;
        const nextBars: number[] = [];
        for (let i = 0; i < BAR_COUNT; i++) {
          let level = 0.10;
          if (pcFresh) {
            const pcNorm = (pcAudio.bars[i] ?? 0) / 100;
            level = Math.max(level, Math.min(1, 0.12 + pcNorm * 0.88));
          }
          if (localActive) {
            const mirrorIdx = Math.abs(i - (BAR_COUNT - 1) / 2) / (BAR_COUNT / 2);
            const binIdx = Math.min(bins.length - 1, Math.floor(mirrorIdx * 18));
            const raw = bins[binIdx] / 255;
            const harmonic = Math.sin(framePhase * 1.4 + i * 0.45) * 0.08;
            const localLevel = Math.min(1, raw * 1.35 + (ambientPreset !== 'off' ? 0.16 + harmonic : 0.08));
            level = Math.max(level, localLevel);
          }
          sum += level;
          nextBars.push(Math.round(level * 100));
        }
        audioBars = nextBars;
        audioEnergy = pcFresh
          ? Math.max(pcAudio.energy, Math.min(100, Math.round((sum / BAR_COUNT) * 110)))
          : Math.min(100, Math.round((sum / BAR_COUNT) * 110));
      } else if (audioEnergy > 0 || audioBars.some((b) => b > 26)) {
        audioEnergy = 0;
        audioBars = audioBars.map((_, i) => {
          const centerCurve = 1 - Math.abs(i - (BAR_COUNT - 1) / 2) / (BAR_COUNT * 0.7);
          return Math.round(12 + centerCurve * 12);
        });
      }
      rafId = requestAnimationFrame(tickAudio);
    };
    rafId = requestAnimationFrame(tickAudio);

    return () => {
      clearInterval(t);
      cancelAnimationFrame(rafId);
      if (unlistenPcAudio) unlistenPcAudio();
      void ipc.setAudioLoopbackActive(false);
    };
  });

  function submitQuickSearch(e: SubmitEvent) {
    e.preventDefault();
    const q = quickInput.trim();
    if (!q) return;
    sound.playWake();
    onNavigateUrl(q);
    quickInput = '';
  }
</script>

<div class="organic-home">
  <div class="home-scroll">
    <div class="home-center">
      <!-- Clean Apple Emblem + Typography Hero -->
      <header class="hero-block animate-enter">
        <div class="hero-emblem">
          <GatewayLogo size={38} framed={true} />
        </div>
        <h1 class="gateway-title">GATEWAY</h1>
        <p class="hero-sub">Navigation privée isolée · Zéro trace locale</p>
      </header>

      <form
        class="hero-search animate-enter"
        style="animation-delay: 70ms"
        onsubmit={submitQuickSearch}
      >
        <span class="s-ico"><Icon name="search" size={16} /></span>
        <input
          type="text"
          bind:value={quickInput}
          oninput={() => sound.playKeytick()}
          placeholder="Rechercher en privé ({settings.searchEngine}) ou saisir un site web…"
          spellcheck="false"
          autocomplete="off"
        />
        {#if quickInput.trim()}
          <button type="submit" class="go-pill spring-press">Ouvrir</button>
        {:else}
          <span class="kbd-chip mono">Ctrl+L</span>
        {/if}
      </form>

      <!-- Symmetrical 3 × 2 Apple Widgets Grid -->
      <section class="widgets-3x2">
        <!-- 1. Favoris Apple Squircle Widget -->
        <div class="bento-card widget w-favs animate-enter" style="animation-delay: 130ms">
          <div class="w-head">
            <span class="w-kicker"><Icon name="star" size={12.5} /> FAVORIS</span>
            <span class="w-chip">{favorites.length} sites privés</span>
          </div>

          <div class="favs-grid">
            {#each favorites as fav}
              <button
                type="button"
                class="fav-btn spring-press"
                onclick={() => {
                  sound.playWake();
                  onNavigateUrl(fav.url);
                }}
              >
                <div class="app-squircle tile-{fav.id}">
                  {#if fav.id === 'ddg'}
                    <svg width="26" height="26" viewBox="0 0 24 24" fill="none">
                      <circle cx="12" cy="12" r="9" fill="#ffffff" fill-opacity="0.96" />
                      <path d="M9.5 10.5c0-1.6 1.2-2.8 2.8-2.8 1.5 0 2.7 1.1 2.7 2.6 0 1-.5 1.8-1.2 2.3l2.4 1.1-2.5 1.1c-.4.2-.8.7-.8 1.2V17h-2.4v-2.2c0-1.3-.9-2.2-1-4.3z" fill="#ea580c" />
                      <circle cx="12.7" cy="9.6" r="0.8" fill="#1e293b" />
                    </svg>
                  {:else if fav.id === 'sp'}
                    <span class="squircle-letter">S</span>
                  {:else if fav.id === 'wiki'}
                    <span class="wiki-w">W</span>
                  {:else if fav.id === 'gh'}
                    <svg width="26" height="26" viewBox="0 0 24 24" fill="#ffffff">
                      <path d="M12 2C6.48 2 2 6.58 2 12.23c0 4.52 2.87 8.35 6.84 9.7.5.1.68-.22.68-.49 0-.24-.01-1.04-.01-1.89-2.78.62-3.37-1.21-3.37-1.21-.45-1.18-1.11-1.49-1.11-1.49-.91-.64.07-.62.07-.62 1 .07 1.53 1.06 1.53 1.06.89 1.56 2.34 1.11 2.91.85.09-.66.35-1.11.63-1.36-2.22-.26-4.55-1.14-4.55-5.07 0-1.12.39-2.04 1.03-2.76-.1-.26-.45-1.31.1-2.72 0 0 .84-.27 2.75 1.05A9.3 9.3 0 0 1 12 6.84c.85 0 1.71.12 2.51.35 1.91-1.32 2.75-1.05 2.75-1.05.55 1.41.2 2.46.1 2.72.64.72 1.03 1.64 1.03 2.76 0 3.94-2.34 4.81-4.57 5.06.36.32.68.94.68 1.9 0 1.37-.01 2.47-.01 2.81 0 .27.18.6.69.49A10.22 10.22 0 0 0 22 12.23C22 6.58 17.52 2 12 2Z" />
                    </svg>
                  {:else if fav.id === 'mv'}
                    <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2">
                      <rect x="5" y="10.5" width="14" height="9.5" rx="2.5" fill="#ffffff" fill-opacity="0.92" stroke="none" />
                      <path d="M8.5 10.5V7.5a3.5 3.5 0 0 1 7 0v3" stroke="#ffffff" stroke-width="2.2" />
                      <circle cx="12" cy="15" r="1.4" fill="#16a34a" stroke="none" />
                    </svg>
                  {:else if fav.id === 'yt'}
                    <svg width="26" height="26" viewBox="0 0 24 24">
                      <rect x="2" y="5.5" width="20" height="13" rx="4" fill="#ef4444" />
                      <polygon points="10,9 16,12 10,15" fill="#ffffff" />
                    </svg>
                  {:else}
                    <svg width="24" height="24" viewBox="0 0 24 24" fill="currentColor">
                      <path d="M16.37 12.8c-.02-2.16 1.76-3.2 1.84-3.25-1-1.46-2.56-1.66-3.11-1.68-1.32-.14-2.58.78-3.25.78-.68 0-1.71-.76-2.82-.74-1.45.02-2.79.85-3.54 2.15-1.52 2.63-.39 6.52 1.08 8.65.72 1.04 1.58 2.21 2.71 2.17 1.09-.04 1.5-.7 2.82-.7 1.32 0 1.69.7 2.84.68 1.17-.02 1.91-1.06 2.63-2.11.83-1.21 1.17-2.38 1.19-2.44-.03-.01-2.37-.91-2.39-3.51zM14.23 6.54c.6-.73 1-1.74.89-2.75-.86.04-1.91.57-2.53 1.3-.55.64-1.03 1.67-.9 2.66.96.08 1.94-.49 2.54-1.21z" />
                    </svg>
                  {/if}
                </div>
                <span class="fav-name">{fav.name}</span>
              </button>
            {/each}
          </div>
        </div>

        <!-- 2. Apple Vibrant Blue Web Shield Widget -->
        <button
          type="button"
          class="bento-card widget w-shield spring-press animate-enter"
          style="animation-delay: 195ms"
          onclick={() => {
            sound.playClick();
            onOpenInternal('shield');
          }}
        >
          <div class="w-head">
            <span class="shield-kicker">
              <Icon name={adblock.enabled ? 'shield' : 'shield-off'} size={13.5} /> BOUCLIER WEB
            </span>
            <span class="shield-pill">{adblock.enabled ? 'Actif' : 'Pause'}</span>
          </div>

          <div class="shield-main">
            <span class="shield-num">{adblock.totalBlocked}</span>
            <div class="shield-text">
              <strong>requêtes bloquées</strong>
              <span>{adblock.rulesLoaded.toLocaleString('fr-FR')} règles actives</span>
            </div>
          </div>

          <svg class="shield-wave" viewBox="0 0 246 46" preserveAspectRatio="none" aria-hidden="true">
            <defs>
              <linearGradient id="shield-area-org" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stop-color="#ffffff" stop-opacity="0.34" />
                <stop offset="100%" stop-color="#ffffff" stop-opacity="0" />
              </linearGradient>
            </defs>
            <path d={chartData.area} fill="url(#shield-area-org)" />
            <path d={chartData.line} fill="none" stroke="#ffffff" stroke-width="2" stroke-opacity="0.88" />
            <circle cx={chartData.endX} cy={chartData.endY} r="3.6" fill="#ffffff" />
            <circle cx={chartData.endX} cy={chartData.endY} r="7" fill="#ffffff" fill-opacity="0.28" />
          </svg>

          <div class="shield-foot">
            <span class="foot-dot"></span>
            <span>Filtrage multi-cadres & YouTube actif</span>
          </div>
        </button>

        <!-- 3. Contrast Night-Glass Tunnel Network + Analog Clock Widget -->
        <button
          type="button"
          class="bento-card widget w-tunnel spring-press animate-enter"
          style="animation-delay: 260ms"
          onclick={() => {
            sound.playClick();
            onOpenInternal('network');
          }}
        >
          <div class="w-head">
            <span class="tunnel-kicker">
              <Icon name={network.config.mode === 'tor' ? 'onion' : 'globe'} size={13} /> TUNNEL RÉSEAU
            </span>
            <span class="tunnel-pill">{network.config.enabled ? 'DNS Chiffré' : 'Direct'}</span>
          </div>

          <div class="tunnel-sub">{tunnelLabel}</div>

          <div class="clock-duo">
            <div class="apple-dial" aria-hidden="true">
              {#each Array.from({ length: 12 }) as _, idx}
                <span class="tick" style="transform: rotate({idx * 30}deg)"></span>
              {/each}
              <span class="hand h" style="transform: translateX(-50%) rotate({hourDeg}deg)"></span>
              <span class="hand m" style="transform: translateX(-50%) rotate({minDeg}deg)"></span>
              <span class="hand s" style="transform: translateX(-50%) rotate({secDeg}deg)"></span>
              <span class="dial-dot"></span>
            </div>

            <div class="clock-copy">
              <div class="clock-time mono">{timeString}</div>
              <div class="clock-date">{dateLabel}</div>
              <div class="tunnel-live">
                <span class="live-dot"></span>
                {network.lastExitIp
                  ? `Sortie ${network.lastExitIp}`
                  : `${network.dohQueriesHandled} req. DNS · Tunnel actif`}
              </div>
            </div>
          </div>
        </button>

        <!-- 4. New Widget: 100% Local & Secure Sound-Reactive Studio (Zero Mic · PC Loopback) -->
        <div class="bento-card widget w-audio animate-enter" style="animation-delay: 325ms">
          <div class="w-head">
            <span class="w-kicker">
              <Icon name={settings.soundEnabled ? 'volume' : 'mute'} size={13} /> STUDIO SONORE
            </span>
            <span class="safe-audio-pill">Sans micro · Loopback</span>
          </div>

          <div class="audio-stage" aria-hidden="true">
            <div class="audio-glow" style="opacity: {0.22 + (audioEnergy / 100) * 0.65}"></div>
            <div class="eq-bars">
              {#each audioBars as hPct}
                <span
                  class="eq-bar"
                  class:lit={audioEnergy > 3}
                  style="height: {hPct}%; opacity: {0.42 + (hPct / 100) * 0.58}"
                ></span>
              {/each}
            </div>
          </div>

          <div class="audio-controls">
            <button
              type="button"
              class="audio-mode spring-press"
              class:active={ambientPreset === 'off'}
              onclick={() => selectAmbient('off')}
            >
              Audio PC
            </button>
            <button
              type="button"
              class="audio-mode spring-press"
              class:active={ambientPreset === 'rain'}
              onclick={() => selectAmbient('rain')}
            >
              Pluie douce
            </button>
            <button
              type="button"
              class="audio-mode spring-press"
              class:active={ambientPreset === 'ocean'}
              onclick={() => selectAmbient('ocean')}
            >
              Brise
            </button>
          </div>
        </div>

        <!-- 5. Performances & Activity Ring Widget -->
        <button
          type="button"
          class="bento-card widget w-perf spring-press animate-enter"
          style="animation-delay: 390ms"
          onclick={() => {
            sound.playClick();
            onOpenInternal('settings');
          }}
        >
          <div class="w-head">
            <span class="w-kicker">
              <Icon name="gauge" size={13} /> PERFORMANCES
            </span>
          </div>

          <div class="perf-body">
            <div>
              <div class="perf-val mono">{telemetry.workingSetMb.toFixed(0)} Mo</div>
              <div class="perf-sub">RAM système réelle</div>
              <div class="perf-meta">
                {telemetry.processes.length} processus · {telemetry.sleepingTabs} en veille
              </div>
            </div>

            <svg width="48" height="48" viewBox="0 0 48 48" class="ring-svg" aria-hidden="true">
              <circle cx="24" cy="24" r="18" fill="none" stroke="var(--border-hairline)" stroke-width="4.2" />
              <circle
                cx="24"
                cy="24"
                r="18"
                fill="none"
                stroke="var(--accent)"
                stroke-width="4.2"
                stroke-linecap="round"
                stroke-dasharray={ringCirc}
                stroke-dashoffset={ringOffset}
                transform="rotate(-90 24 24)"
              />
            </svg>
          </div>

          <div class="perf-foot">
            <Icon name={vault.unlocked ? 'unlock' : 'lock'} size={12.5} />
            <span>Coffre Argon2id · {vault.entryCount} accès</span>
          </div>
        </button>

        <!-- 6. Session Security + Embedded Volatile Notes Widget -->
        <div class="bento-card widget w-security animate-enter" style="animation-delay: 455ms">
          <div class="w-head">
            <span class="sec-kicker">
              <Icon name="lock" size={12.5} /> SÉCURITÉ DE SESSION
            </span>
          </div>

          <div class="notes-mini-box">
            <div class="notes-mini-hdr">Notes de session (Volatil · RAM)</div>
            <textarea
              bind:value={scratchNotes}
              oninput={() => sound.playKeytick()}
              spellcheck="false"
              aria-label="Notes volatiles de session"
            ></textarea>
          </div>

          <button
            type="button"
            class="sec-purge-btn spring-press"
            onclick={() => {
              sound.playToggle(false);
              onBurnSession();
            }}
          >
            <Icon name="reload" size={14} />
            <span>Purger la session</span>
          </button>

          <p class="sec-foot">
            Zéro trace locale · Données chiffrées en mémoire vive
          </p>
        </div>
      </section>
    </div>
  </div>
</div>

<style>
  .organic-home {
    position: relative;
    height: 100%;
    overflow: hidden;
  }

  /* Centered vertically and comfortably lowered inside viewport */
  .home-scroll {
    height: 100%;
    overflow-y: auto;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 46px 48px 24px;
  }

  .home-center {
    width: 100%;
    max-width: 1100px;
    margin: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 20px;
    padding-top: 10px;
  }

  /* Minimalist Apple Hero */
  .hero-block {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 8px;
  }

  .hero-emblem {
    transition: transform 0.6s var(--spring-slime);
  }

  .hero-emblem:hover {
    transform: scale(1.06);
  }

  .gateway-title {
    font-family: var(--font-display);
    font-size: 34px;
    font-weight: 650;
    letter-spacing: 0.04em;
    line-height: 1;
    color: var(--text-primary);
    text-shadow: 0 2px 18px rgba(255, 255, 255, 0.25);
  }

  .hero-sub {
    font-size: 13px;
    color: var(--text-primary);
    opacity: 0.78;
    font-weight: 500;
  }

  .hero-search {
    width: 100%;
    max-width: 540px;
    height: 44px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 8px 0 16px;
    border-radius: 15px;
    background: var(--bg-card-elevated);
    backdrop-filter: blur(26px) saturate(180%);
    -webkit-backdrop-filter: blur(26px) saturate(180%);
    border: 1px solid var(--border-hairline);
    box-shadow: var(--shadow-float);
    transition:
      border-color 0.35s ease,
      box-shadow 0.45s var(--spring-fluid),
      transform 0.45s var(--spring-slime);
  }

  .hero-search:focus-within {
    border-color: var(--border-active);
    box-shadow: 0 0 0 4px var(--accent-soft), var(--shadow-panel);
    transform: translateY(-1px);
  }

  .s-ico {
    color: var(--text-muted);
    display: inline-flex;
  }

  .hero-search input {
    flex: 1;
    min-width: 0;
    background: transparent;
    border: none;
    outline: none;
    font-size: 13.5px;
    color: var(--text-primary);
  }

  .hero-search input::placeholder {
    color: var(--text-muted);
  }

  .kbd-chip {
    font-size: 11px;
    color: var(--text-muted);
    padding: 3px 9px;
    border-radius: 7px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
  }

  .go-pill {
    padding: 6px 14px;
    border-radius: 9px;
    background: linear-gradient(135deg, var(--accent-bright), var(--accent-deep));
    color: #fff;
    font-size: 12.5px;
    font-weight: 600;
  }

  /* 3 × 2 Symmetrical Responsive Apple Widgets */
  .widgets-3x2 {
    width: 100%;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 14px;
    margin-top: 6px;
  }

  @media (max-width: 1020px) {
    .widgets-3x2 {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  @media (max-width: 660px) {
    .widgets-3x2 {
      grid-template-columns: 1fr;
    }
  }

  .widget {
    padding: 18px 20px;
    min-height: 212px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    text-align: left;
  }

  .w-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    width: 100%;
  }

  .w-kicker {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: var(--text-secondary);
  }

  .w-chip {
    font-size: 11px;
    font-weight: 600;
    padding: 3px 9px;
    border-radius: 999px;
    background: var(--bg-input);
    color: var(--text-secondary);
    border: 1px solid var(--border-hairline);
  }

  /* 1. Favoris Widget */
  .favs-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px 6px;
    width: 100%;
    margin-top: 6px;
  }

  .fav-btn {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    padding: 5px 2px;
    border-radius: 12px;
  }

  .fav-btn:hover {
    background: var(--bg-pill-hover);
  }

  .app-squircle {
    width: 44px;
    height: 44px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    box-shadow:
      0 6px 14px rgba(0, 0, 0, 0.16),
      inset 0 1px 0 rgba(255, 255, 255, 0.42);
  }

  .tile-ddg {
    background: linear-gradient(155deg, #fb923c 0%, #ea580c 100%);
  }
  .tile-sp {
    background: linear-gradient(155deg, #60a5fa 0%, #3b5bdb 100%);
    color: #fff;
  }
  .tile-wiki {
    background: linear-gradient(155deg, #ffffff 0%, #e2e8f0 100%);
    color: #1e293b;
  }
  .tile-gh {
    background: linear-gradient(155deg, #334155 0%, #111827 100%);
  }
  .tile-mv {
    background: linear-gradient(155deg, #4ade80 0%, #16a34a 100%);
  }
  .tile-yt {
    background: linear-gradient(155deg, #ffffff 0%, #f1f5f9 100%);
  }
  .tile-apple {
    background: linear-gradient(155deg, #f8fafc 0%, #cbd5e1 100%);
    color: #0f172a;
  }

  .squircle-letter {
    font-family: var(--font-display);
    font-size: 21px;
    font-weight: 700;
  }

  .wiki-w {
    font-family: Georgia, 'Times New Roman', serif;
    font-size: 22px;
    font-weight: 600;
  }

  .fav-name {
    font-size: 10.5px;
    font-weight: 500;
    color: var(--text-secondary);
    white-space: nowrap;
  }

  /* 2. Signature Jewel-Toned Web Shield Widget (Synced to active Accent Palette) */
  .w-shield {
    color: #ffffff;
    background: var(--shield-card-bg);
    border-color: var(--shield-card-border);
    box-shadow: var(--shield-card-shadow);
  }

  .shield-kicker {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: rgba(255, 255, 255, 0.94);
  }

  .shield-pill {
    padding: 2px 9px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 650;
    background: rgba(255, 255, 255, 0.24);
    color: #fff;
  }

  .shield-main {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .shield-num {
    font-family: var(--font-display);
    font-size: 40px;
    font-weight: 700;
    line-height: 1;
  }

  .shield-text {
    display: flex;
    flex-direction: column;
    font-size: 12px;
  }

  .shield-text span {
    opacity: 0.86;
    font-size: 11.5px;
  }

  .shield-wave {
    width: 100%;
    height: 44px;
  }

  .shield-foot {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: rgba(255, 255, 255, 0.92);
  }

  .foot-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #86efac;
    box-shadow: 0 0 8px #86efac;
  }

  /* 3. Contrast Night-Glass Tunnel Clock Widget */
  .w-tunnel {
    color: #f4f7fc;
    background: rgba(22, 29, 43, 0.84);
    border-color: rgba(255, 255, 255, 0.14);
    box-shadow: 0 12px 32px rgba(10, 14, 24, 0.28), inset 0 1px 0 rgba(255, 255, 255, 0.14);
  }

  .tunnel-kicker {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: #a5b4ce;
  }

  .tunnel-pill {
    padding: 3px 9px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
    background: var(--accent-soft);
    border: 1px solid var(--border-active);
    color: var(--accent-bright);
  }

  .tunnel-sub {
    font-size: 12px;
    color: #b7c4da;
    margin-top: 2px;
  }

  .clock-duo {
    display: flex;
    align-items: center;
    gap: 15px;
    margin-top: auto;
    margin-bottom: auto;
  }

  .apple-dial {
    position: relative;
    width: 82px;
    height: 82px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.14);
    flex-shrink: 0;
  }

  .tick {
    position: absolute;
    left: 50%;
    top: 3px;
    width: 1.4px;
    height: 4.5px;
    margin-left: -0.7px;
    background: rgba(255, 255, 255, 0.35);
    transform-origin: 50% 38px;
  }

  .hand {
    position: absolute;
    left: 50%;
    bottom: 50%;
    transform-origin: bottom center;
    border-radius: 99px;
  }

  .hand.h {
    width: 2.8px;
    height: 20px;
    background: #ffffff;
  }

  .hand.m {
    width: 2px;
    height: 28px;
    background: #cbd5e1;
  }

  .hand.s {
    width: 1.5px;
    height: 32px;
    background: var(--accent-bright);
  }

  .dial-dot {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent-bright);
    transform: translate(-50%, -50%);
  }

  .clock-copy {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .clock-time {
    font-size: 30px;
    font-weight: 700;
    line-height: 1;
    color: #ffffff;
  }

  .clock-date {
    font-size: 12px;
    color: #cbd5e1;
    text-transform: capitalize;
  }

  .tunnel-live {
    margin-top: 6px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--accent-bright);
  }

  .live-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent-bright);
  }

  /* 4. 100% Local Reactive Sound Visualizer Widget */
  .w-audio {
    gap: 10px;
  }

  .safe-audio-pill {
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 10.5px;
    font-weight: 600;
    background: var(--sage-soft);
    color: var(--sage);
  }

  .audio-stage {
    position: relative;
    flex: 1;
    min-height: 88px;
    border-radius: 14px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 12px 14px;
    overflow: hidden;
  }

  .audio-glow {
    position: absolute;
    width: 140px;
    height: 70px;
    border-radius: 50%;
    background: radial-gradient(circle, var(--accent-glow) 0%, transparent 72%);
    filter: blur(18px);
    transition: opacity 0.4s ease;
    pointer-events: none;
  }

  .eq-bars {
    position: relative;
    z-index: 1;
    width: 100%;
    height: 62px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
  }

  .eq-bar {
    flex: 1;
    min-height: 8px;
    border-radius: 999px;
    background: linear-gradient(180deg, var(--accent-bright), var(--accent-deep));
    transition: height 0.085s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.2s ease;
  }

  .eq-bar.lit {
    box-shadow: 0 0 10px var(--accent-glow);
  }

  .audio-controls {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }

  .audio-mode {
    padding: 6px 4px;
    border-radius: 9px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
    font-size: 11px;
    font-weight: 550;
    color: var(--text-secondary);
  }

  .audio-mode.active {
    background: var(--accent-soft);
    border-color: var(--border-active);
    color: var(--accent-text);
    font-weight: 650;
  }

  /* 5. Performance Widget */
  .perf-body {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .perf-val {
    font-family: var(--font-display);
    font-size: 30px;
    font-weight: 700;
    line-height: 1.05;
    color: var(--text-primary);
  }

  .perf-sub {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
    margin-top: 2px;
  }

  .perf-meta {
    font-size: 11px;
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .perf-foot {
    padding-top: 10px;
    border-top: 1px solid var(--border-hairline);
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  /* 6. Contrast Session Security + Volatile Notes Widget */
  .w-security {
    gap: 10px;
    color: #f5f7fc;
    background: rgba(24, 29, 38, 0.84);
    border-color: rgba(255, 255, 255, 0.14);
    box-shadow: 0 12px 32px rgba(10, 14, 24, 0.28), inset 0 1px 0 rgba(255, 255, 255, 0.14);
  }

  .sec-kicker {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: #cbd5e1;
  }

  .notes-mini-box {
    border-radius: 11px;
    overflow: hidden;
    background: rgba(217, 155, 30, 0.16);
    border: 1px solid rgba(245, 185, 58, 0.34);
    padding: 7px 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .notes-mini-hdr {
    font-size: 11px;
    font-weight: 650;
    color: #fbbf24;
  }

  .notes-mini-box textarea {
    width: 100%;
    height: 54px;
    resize: none;
    border: none;
    background: transparent;
    outline: none;
    font-size: 11px;
    line-height: 1.45;
    color: rgba(255, 255, 255, 0.88);
  }

  .sec-purge-btn {
    width: 100%;
    padding: 9px 12px;
    border-radius: 11px;
    background: linear-gradient(135deg, #22c55e 0%, #16a34a 100%);
    color: #fff;
    font-size: 12.5px;
    font-weight: 650;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    box-shadow: 0 4px 14px rgba(22, 163, 74, 0.32), inset 0 1px 0 rgba(255, 255, 255, 0.34);
  }

  .sec-foot {
    font-size: 10.5px;
    color: #94a3b8;
    text-align: center;
  }
</style>
