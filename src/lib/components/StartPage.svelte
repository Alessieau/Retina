<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { fly } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import type {
    AdBlockStats,
    AppSettings,
    InternalRoute,
    MemoryTelemetry,
    NetworkStatus,
    PcAudioSpectrum,
    VaultStatus,
  } from '../types';
  import { sound } from '../audio';
  import { ipc } from '../ipc';

  let {
    adblock: _adblock,
    vault: _vault,
    network: _network,
    telemetry: _telemetry,
    settings,
    onNavigateUrl,
    onOpenInternal,
    onBurnSession: _onBurnSession,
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
  let inputEl = $state<HTMLInputElement | null>(null);
  let wordmarkWrapEl = $state<HTMLDivElement | null>(null);
  let canvasEl = $state<HTMLCanvasElement | null>(null);

  // Rotating witty English placeholders
  const searchQuips = [
    'Searching something ?',
    'Zero history. What happens here stays in RAM.',
    'Trackers hate this one weird search bar…',
    'Looking up how to exit Vim again ?',
    'No cookies here. Sorry, Cookie Monster.',
    'Browse the web without becoming the product.',
    '404: Ad networks not invited.',
    'Incognito, minus the creepy guy in the hat.',
    'Type fast, look extraordinarily busy…',
  ] as const;

  let quipIndex = $state(0);

  const tiles = [
    { id: 'github', name: 'GitHub', url: 'https://github.com' },
    { id: 'youtube', name: 'YouTube', url: 'https://www.youtube.com' },
    { id: 'duckduckgo', name: 'DuckDuckGo', url: 'https://duckduckgo.com' },
    { id: 'mullvad', name: 'Mullvad VPN', url: 'https://mullvad.net/en/check' },
    { id: 'claude', name: 'Claude', url: 'https://claude.ai' },
    { id: 'chatgpt', name: 'ChatGPT', url: 'https://chatgpt.com' },
  ] as const;

  interface DotParticle {
    hx: number;
    hy: number;
    x: number;
    y: number;
    vx: number;
    vy: number;
    scale: number;
    vScale: number;
    normX: number;
    normY: number;
    nx: number;
    ny: number;
    edgeWeight: number;
    spatialBand: number;
    neighbors: number[];
  }

  const BLEED_X = 36;
  const BLEED_Y = 32;

  let pcAudio: PcAudioSpectrum = { bars: new Array(22).fill(0), energy: 0, playing: false };
  let pcUpdatedAt = 0;

  let pointer = { x: -9999, y: -9999, active: false };
  let manualKickQueue = 0;

  // Smooth, irregular multi-harmonic spatial wave field (C-infinity continuous in x,y -> neighbor harmony!)
  function evaluateOrganicContourLobe(
    x: number,
    y: number,
    t: number,
    beatPhase: number,
  ): [number, number] {
    const w1 = Math.sin(x * 0.029 + y * 0.021 - t * 2.1 + beatPhase);
    const w2 = Math.cos(x * 0.047 - y * 0.038 + t * 1.65 - beatPhase * 0.7);
    const w3 = Math.sin((x + y) * 0.071 - t * 2.85 + Math.cos(x * 0.019 + t));
    // Half-wave rectified irregular pockets so only organic sections of the contour swell at once
    const rawLobe = w1 * 0.46 + w2 * 0.34 + w3 * 0.2;
    const outwardLobe = Math.pow(Math.max(0, rawLobe + 0.38) / 1.38, 1.55);
    const tangentGlide = Math.sin(x * 0.034 - y * 0.041 + t * 1.9) * 0.45;
    return [outwardLobe, tangentGlide];
  }

  function triggerManualKick(e: MouseEvent) {
    if (!wordmarkWrapEl) return;
    const rect = wordmarkWrapEl.getBoundingClientRect();
    pointer.x = e.clientX - rect.left + BLEED_X;
    pointer.y = e.clientY - rect.top + BLEED_Y;
    manualKickQueue = 1.0;
    sound.playClick(0.82);
  }

  function handlePointerMove(e: PointerEvent) {
    if (!wordmarkWrapEl) return;
    const rect = wordmarkWrapEl.getBoundingClientRect();
    pointer.x = e.clientX - rect.left + BLEED_X;
    pointer.y = e.clientY - rect.top + BLEED_Y;
    pointer.active = true;
  }

  function handlePointerLeave() {
    pointer.active = false;
    pointer.x = -9999;
    pointer.y = -9999;
  }

  function getAccentRgb(palette: AppSettings['accentColor'], dark: boolean): [number, number, number] {
    switch (palette) {
      case 'amber':
        return dark ? [230, 255, 0] : [180, 205, 0];
      case 'plum':
        return dark ? [167, 139, 250] : [124, 58, 237];
      case 'emerald':
        return dark ? [52, 211, 153] : [5, 150, 105];
      case 'graphite':
        return dark ? [255, 255, 255] : [11, 11, 11];
      case 'indigo':
      default:
        return dark ? [82, 112, 255] : [43, 69, 255];
    }
  }

  onMount(() => {
    const quipTimer = setInterval(() => {
      quipIndex = (quipIndex + 1) % searchQuips.length;
    }, 3600);

    let unlistenPcAudio: (() => void) | null = null;
    void ipc.setAudioLoopbackActive(true);
    void listen<PcAudioSpectrum>('gateway://pc-audio-spectrum', (ev) => {
      pcAudio = ev.payload;
      pcUpdatedAt = performance.now();
    }).then((fn) => {
      unlistenPcAudio = fn;
    });

    let dots: DotParticle[] = [];
    let boxW = 640;
    let boxH = 128;
    let logicalW = boxW + BLEED_X * 2;
    let logicalH = boxH + BLEED_Y * 2;
    let baseDotR = 2.1;

    const rebuildDots = () => {
      if (!canvasEl || !wordmarkWrapEl) return;
      const dpr = Math.min(2.5, window.devicePixelRatio || 1);
      const rect = wordmarkWrapEl.getBoundingClientRect();
      boxW = Math.max(320, Math.floor(rect.width));
      const fontSize = Math.max(58, Math.min(126, Math.floor(boxW * 0.195)));
      boxH = Math.round(fontSize * 1.16);
      wordmarkWrapEl.style.height = `${boxH}px`;

      logicalW = boxW + BLEED_X * 2;
      logicalH = boxH + BLEED_Y * 2;

      canvasEl.width = Math.round(logicalW * dpr);
      canvasEl.height = Math.round(logicalH * dpr);
      canvasEl.style.width = `${logicalW}px`;
      canvasEl.style.height = `${logicalH}px`;

      const off = document.createElement('canvas');
      off.width = logicalW;
      off.height = logicalH;
      const octx = off.getContext('2d');
      if (!octx) return;

      octx.clearRect(0, 0, logicalW, logicalH);
      octx.fillStyle = '#000000';
      octx.textBaseline = 'middle';
      octx.font = `900 ${fontSize}px "Inter Display", "Inter", "Helvetica Neue", "Segoe UI", Arial, sans-serif`;
      if ('letterSpacing' in octx) {
        (octx as unknown as { letterSpacing: string }).letterSpacing = `${(-fontSize * 0.035).toFixed(1)}px`;
      }
      octx.fillText('GATEWAY', BLEED_X + 2, BLEED_Y + boxH * 0.53);

      const img = octx.getImageData(0, 0, logicalW, logicalH).data;
      const alphaAt = (px: number, py: number): number => {
        const ix = Math.round(px);
        const iy = Math.round(py);
        if (ix < 0 || iy < 0 || ix >= logicalW || iy >= logicalH) return 0;
        return img[(iy * logicalW + ix) * 4 + 3] / 255;
      };

      const step = Math.max(4.4, Math.min(6.2, fontSize * 0.051));
      baseDotR = step * 0.37;

      let minX = logicalW;
      let maxX = 0;
      let minY = logicalH;
      let maxY = 0;
      const rawPts: Array<{
        x: number;
        y: number;
        nx: number;
        ny: number;
        edgeWeight: number;
      }> = [];

      // Sample 12 angular directions around each dot to find smooth outward contour normal & edge depth
      const DIRS = 12;
      const dirCos = Array.from({ length: DIRS }, (_, k) => Math.cos((k / DIRS) * Math.PI * 2));
      const dirSin = Array.from({ length: DIRS }, (_, k) => Math.sin((k / DIRS) * Math.PI * 2));

      let row = 0;
      for (let y = BLEED_Y + 2; y < BLEED_Y + boxH - 2; y += step * 0.92) {
        const xOffset = (row % 2) * (step * 0.48);
        for (let x = BLEED_X + 2 + xOffset; x < BLEED_X + boxW - 2; x += step) {
          if (alphaAt(x, y) > 0.52) {
            let gradX = 0;
            let gradY = 0;
            let emptyRing1 = 0;
            let emptyRing2 = 0;

            for (let k = 0; k < DIRS; k++) {
              const c = dirCos[k];
              const s = dirSin[k];
              const a1 = alphaAt(x + c * step * 1.08, y + s * step * 1.08);
              const a2 = alphaAt(x + c * step * 2.15, y + s * step * 2.15);
              const emptiness = (1 - a1) * 1.35 + (1 - a2) * 0.65;
              gradX += c * emptiness;
              gradY += s * emptiness;
              if (a1 < 0.48) emptyRing1 += 1;
              if (a2 < 0.48) emptyRing2 += 1;
            }

            const gLen = Math.hypot(gradX, gradY);
            // Smooth edgeWeight: 1.0 on outer contour, ~0.42 on second inner ring, 0.06 deep inside letter core
            let edgeWeight = 0.06;
            if (emptyRing1 > 0) {
              edgeWeight = Math.min(1.0, 0.72 + (emptyRing1 / DIRS) * 0.55);
            } else if (emptyRing2 > 0) {
              edgeWeight = 0.24 + (emptyRing2 / DIRS) * 0.34;
            }

            const nx = gLen > 0.001 ? gradX / gLen : 0;
            const ny = gLen > 0.001 ? gradY / gLen : -1;

            rawPts.push({ x, y, nx, ny, edgeWeight });
            if (x < minX) minX = x;
            if (x > maxX) maxX = x;
            if (y < minY) minY = y;
            if (y > maxY) maxY = y;
          }
        }
        row++;
      }

      const spanX = Math.max(1, maxX - minX);
      const spanY = Math.max(1, maxY - minY);
      const neighborRadiusSq = Math.pow(step * 1.55, 2);

      // Build particles + precompute immediate spatial neighbors so adjacent dots move in liquid harmony
      dots = rawPts.map((pt) => {
        const normX = (pt.x - minX) / spanX;
        const normY = (pt.y - minY) / spanY;
        // Spatially smooth frequency mapping along contour position (no random jumps between neighbors!)
        const smoothPos =
          normX * 0.72 + (Math.sin(normX * Math.PI * 3 + normY * Math.PI * 1.6) * 0.5 + 0.5) * 0.28;
        const spatialBand = Math.min(21, Math.max(0, smoothPos * 21));

        return {
          hx: pt.x,
          hy: pt.y,
          x: pt.x,
          y: pt.y,
          vx: 0,
          vy: 0,
          scale: 1,
          vScale: 0,
          normX,
          normY,
          nx: pt.nx,
          ny: pt.ny,
          edgeWeight: pt.edgeWeight,
          spatialBand,
          neighbors: [],
        };
      });

      for (let i = 0; i < dots.length; i++) {
        const di = dots[i];
        for (let j = i + 1; j < dots.length; j++) {
          const dj = dots[j];
          const dx = di.hx - dj.hx;
          if (Math.abs(dx) > step * 1.6) continue;
          const dy = di.hy - dj.hy;
          if (dx * dx + dy * dy <= neighborRadiusSq) {
            di.neighbors.push(j);
            dj.neighbors.push(i);
          }
        }
      }

      // Smooth outward normals across immediate contour neighbors so curves breathe without kinks
      const smoothedNormals = dots.map((d) => {
        if (d.edgeWeight < 0.2 || d.neighbors.length === 0) return { nx: d.nx, ny: d.ny };
        let sx = d.nx * 1.5;
        let sy = d.ny * 1.5;
        for (const nIdx of d.neighbors) {
          const nb = dots[nIdx];
          sx += nb.nx * nb.edgeWeight;
          sy += nb.ny * nb.edgeWeight;
        }
        const len = Math.hypot(sx, sy) || 1;
        return { nx: sx / len, ny: sy / len };
      });
      for (let i = 0; i < dots.length; i++) {
        dots[i].nx = smoothedNormals[i].nx;
        dots[i].ny = smoothedNormals[i].ny;
      }
    };

    rebuildDots();
    const ro = new ResizeObserver(() => rebuildDots());
    if (wordmarkWrapEl) ro.observe(wordmarkWrapEl);

    const bins = new Uint8Array(32);
    const smoothBands = new Float32Array(22);

    let prevBass = 0;
    let avgBass = 0.08;
    let kickEnv = 0;
    let lastKickMs = 0;
    let beatPhase = 0;
    let clickPreviewEnv = 0;
    let waveTime = 0;
    let rafId = 0;

    const tick = () => {
      const nowMs = performance.now();
      const localActive = sound.hasRecentActivity(1400) && sound.getFrequencyBins(bins);
      const pcFresh = nowMs - pcUpdatedAt < 1000 && (pcAudio.playing || pcAudio.energy > 0);

      // Spatially smooth the 22 spectrum bands too so adjacent frequencies blend organically
      for (let i = 0; i < 22; i++) {
        let raw = 0;
        if (pcFresh) {
          raw = Math.max(raw, (pcAudio.bars[i] ?? 0) / 100);
        }
        if (localActive) {
          const bIdx = Math.min(bins.length - 1, Math.floor((i / 22) * 18));
          raw = Math.max(raw, (bins[bIdx] / 255) * 0.85);
        }
        const rate = raw > smoothBands[i] ? 0.45 : 0.14;
        smoothBands[i] += (raw - smoothBands[i]) * rate;
      }

      const bassNow =
        (smoothBands[0] * 1.3 +
          smoothBands[1] * 1.35 +
          smoothBands[2] * 1.1 +
          smoothBands[3] * 0.75) /
        4.5;
      const midHighNow =
        (smoothBands[6] + smoothBands[10] + smoothBands[14] + smoothBands[18]) * 0.25;

      const bassDelta = bassNow - prevBass;
      prevBass = bassNow;
      avgBass = avgBass * 0.93 + bassNow * 0.07;

      // Subtle, crisp kick detector: shifts organic lobe phase around the letter contours
      let firedKick = 0;
      if (manualKickQueue > 0) {
        firedKick = manualKickQueue;
        manualKickQueue = 0;
        clickPreviewEnv = 0.85;
        beatPhase += 1.35;
      } else if (
        bassDelta > 0.05 &&
        bassNow > Math.max(0.10, avgBass * 1.13) &&
        nowMs - lastKickMs > 92
      ) {
        lastKickMs = nowMs;
        firedKick = Math.min(1.15, bassDelta * 3.1 + bassNow * 0.55);
        // Advance lobe phase so each kick swells slightly different irregular contour sections!
        beatPhase += 0.95 + firedKick * 0.55;
      }

      if (firedKick > 0) {
        kickEnv = Math.min(1.2, kickEnv + firedKick * 0.78);
      }
      kickEnv *= 0.87;
      clickPreviewEnv *= 0.94;

      const activeLevel = Math.max(bassNow, midHighNow, kickEnv, clickPreviewEnv);
      waveTime += 0.015 + activeLevel * 0.038;

      if (canvasEl && dots.length > 0) {
        const ctx = canvasEl.getContext('2d');
        if (ctx) {
          const dpr = canvasEl.width / logicalW;
          ctx.save();
          ctx.scale(dpr, dpr);
          ctx.clearRect(0, 0, logicalW, logicalH);

          const isDark = settings.theme === 'dark';
          const baseInk: [number, number, number] = isDark ? [248, 248, 247] : [11, 11, 12];
          const accentRgb = getAccentRgb(settings.accentColor, isDark);

          // Pass 1: Individual organic contour target & velocity update
          for (let i = 0; i < dots.length; i++) {
            const d = dots[i];

            // Interpolate local spectrum smoothly across fractional spatialBand
            const b0 = Math.floor(d.spatialBand);
            const b1 = Math.min(21, b0 + 1);
            const bf = d.spatialBand - b0;
            const localBand =
              smoothBands[b0] * (1 - bf) + smoothBands[b1] * bf + clickPreviewEnv * 0.55;

            // Evaluate smooth irregular wave lobe at this dot's home contour coordinate
            const [outwardLobe, tangentGlide] = evaluateOrganicContourLobe(
              d.hx,
              d.hy,
              waveTime,
              beatPhase,
            );

            // Idle whisper-subtle contour breathing (0.4px) vs Music irregular contour wave (up to ~8.5px on outer edge, <0.8px inside core!)
            const idleSwell = outwardLobe * 0.45;
            const musicSwell =
              outwardLobe * (kickEnv * 6.8 + localBand * 4.4 + bassNow * 2.2);
            const outwardDist = (idleSwell + musicSwell) * d.edgeWeight;
            const tangentDist =
              tangentGlide * (localBand * 2.6 + midHighNow * 1.8) * d.edgeWeight;

            // Target position stays anchored inside letter cores, while contours ripple harmoniously
            let targetX = d.hx + d.nx * outwardDist - d.ny * tangentDist;
            let targetY = d.hy + d.ny * outwardDist + d.nx * tangentDist;

            // Gentle, soft magnetic ripple when gliding the cursor near the contour
            if (pointer.active) {
              const pdx = d.hx - pointer.x;
              const pdy = d.hy - pointer.y;
              const pDistSq = pdx * pdx + pdy * pdy;
              if (pDistSq < 3000 && pDistSq > 0.1) {
                const pDist = Math.sqrt(pDistSq);
                const push = Math.pow((54.7 - pDist) / 54.7, 1.6) * (2.2 + d.edgeWeight * 4.8);
                targetX += (pdx / pDist) * push;
                targetY += (pdy / pDist) * push;
              }
            }

            d.vx += (targetX - d.x) * 0.19;
            d.vy += (targetY - d.y) * 0.19;

            // Scale modulation: contour dots swell delicately on active lobes; core dots pulse lightly
            const targetScale =
              1 +
              d.edgeWeight * outwardLobe * (kickEnv * 0.42 + localBand * 0.32) +
              (1 - d.edgeWeight) * kickEnv * 0.08;
            d.vScale += (targetScale - d.scale) * 0.22;
          }

          // Pass 2: Neighbor-Harmony Coupling (Pulls adjacent dots gently together like elastic surface tension!)
          for (let i = 0; i < dots.length; i++) {
            const d = dots[i];
            const nCount = d.neighbors.length;
            if (nCount > 0 && d.edgeWeight > 0.15) {
              let avgDx = 0;
              let avgDy = 0;
              let avgScale = 0;
              for (let k = 0; k < nCount; k++) {
                const nb = dots[d.neighbors[k]];
                avgDx += nb.x - nb.hx;
                avgDy += nb.y - nb.hy;
                avgScale += nb.scale;
              }
              avgDx /= nCount;
              avgDy /= nCount;
              avgScale /= nCount;

              const curDx = d.x - d.hx;
              const curDy = d.y - d.hy;
              // Harmonic surface-tension blend between this dot and its neighbors
              d.vx += (avgDx - curDx) * 0.14;
              d.vy += (avgDy - curDy) * 0.14;
              d.vScale += (avgScale - d.scale) * 0.12;
            }
          }

          // Pass 3: Integrate & Render Crisp Circular Dots (GATEWAY always clean & legible!)
          for (let i = 0; i < dots.length; i++) {
            const d = dots[i];
            d.vx *= 0.76;
            d.vy *= 0.76;
            d.x += d.vx;
            d.y += d.vy;

            d.vScale *= 0.74;
            d.scale = Math.max(0.75, Math.min(1.58, d.scale + d.vScale));

            const r = baseDotR * d.scale;
            const disp = Math.hypot(d.x - d.hx, d.y - d.hy);

            // Subtle surgical accent tint only on the active outer contour crests
            const crestMix = Math.min(0.85, Math.max(0, (disp - 2.2) / 7.5) * d.edgeWeight);
            if (crestMix > 0.05 && settings.accentColor !== 'graphite') {
              const cr = Math.round(baseInk[0] + (accentRgb[0] - baseInk[0]) * crestMix);
              const cg = Math.round(baseInk[1] + (accentRgb[1] - baseInk[1]) * crestMix);
              const cb = Math.round(baseInk[2] + (accentRgb[2] - baseInk[2]) * crestMix);
              ctx.fillStyle = `rgb(${cr}, ${cg}, ${cb})`;
            } else {
              ctx.fillStyle = isDark ? '#f8f8f7' : '#0b0b0c';
            }

            ctx.beginPath();
            ctx.arc(d.x, d.y, r, 0, Math.PI * 2);
            ctx.fill();
          }

          ctx.restore();
        }
      }

      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);

    return () => {
      clearInterval(quipTimer);
      cancelAnimationFrame(rafId);
      ro.disconnect();
      if (unlistenPcAudio) unlistenPcAudio();
      void ipc.setAudioLoopbackActive(false);
    };
  });

  function submitQuickSearch(e: SubmitEvent) {
    e.preventDefault();
    const q = quickInput.trim();
    if (!q) {
      inputEl?.focus();
      return;
    }
    sound.playWake();
    onNavigateUrl(q);
    quickInput = '';
  }
</script>

<div class="gallery-home">
  <div class="gallery-stage">
    <!-- 1. Kick-Reactive Full Dot-Matrix GATEWAY Logo -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="wordmark-wrap animate-enter"
      bind:this={wordmarkWrapEl}
      onpointermove={handlePointerMove}
      onpointerleave={handlePointerLeave}
      onclick={triggerManualKick}
      title="GATEWAY — Reactive to PC music kicks (click to pulse)"
    >
      <canvas class="dot-wordmark" bind:this={canvasEl} aria-label="GATEWAY"></canvas>
    </div>

    <!-- 2. Search Bar with Animated Rotating Witty English Placeholders -->
    <form
      class="quip-search animate-enter"
      style="animation-delay: 65ms"
      onsubmit={submitQuickSearch}
    >
      <div class="quip-input-area">
        {#if quickInput.length === 0}
          <div class="quip-rotator" aria-hidden="true">
            {#key quipIndex}
              <span
                class="quip-line"
                in:fly={{ y: 13, duration: 380, easing: cubicOut }}
                out:fly={{ y: -13, duration: 320, easing: cubicOut }}
              >
                {searchQuips[quipIndex]}
              </span>
            {/key}
          </div>
        {/if}

        <input
          bind:this={inputEl}
          type="text"
          bind:value={quickInput}
          oninput={() => sound.playKeytick()}
          aria-label="Search the web or enter an address"
          spellcheck="false"
          autocomplete="off"
        />
      </div>

      <button type="submit" class="play-submit spring-press" aria-label="Go">
        <svg width="17" height="17" viewBox="0 0 20 20" fill="currentColor">
          <path
            d="M5.4 3.7c0-1.1 1.2-1.8 2.15-1.22l9.3 5.78c.9.56.9 1.88 0 2.44l-9.3 5.78C6.6 17.06 5.4 16.36 5.4 15.26V3.7z"
          />
        </svg>
      </button>
    </form>

    <!-- 3. Six Large Bespoke App Squircles -->
    <section
      class="squircles-row animate-enter"
      style="animation-delay: 120ms"
      aria-label="Quick Launch"
    >
      {#each tiles as tile}
        <button
          type="button"
          class="app-tile tile-{tile.id} spring-press"
          title={tile.name}
          aria-label={tile.name}
          onclick={() => {
            sound.playWake();
            onNavigateUrl(tile.url);
          }}
        >
          {#if tile.id === 'github'}
            <!-- Cosmic Blue/Indigo Glow Spheres + White Octocat -->
            <span class="gh-orb gh-orb-cyan" aria-hidden="true"></span>
            <span class="gh-orb gh-orb-blue" aria-hidden="true"></span>
            <svg class="tile-svg gh-svg" viewBox="0 0 24 24" fill="#ffffff">
              <path
                d="M12 2C6.48 2 2 6.58 2 12.23c0 4.52 2.87 8.35 6.84 9.7.5.1.68-.22.68-.49 0-.24-.01-1.04-.01-1.89-2.78.62-3.37-1.21-3.37-1.21-.45-1.18-1.11-1.49-1.11-1.49-.91-.64.07-.62.07-.62 1 .07 1.53 1.06 1.53 1.06.89 1.56 2.34 1.11 2.91.85.09-.66.35-1.11.63-1.36-2.22-.26-4.55-1.14-4.55-5.07 0-1.12.39-2.04 1.03-2.76-.1-.26-.45-1.31.1-2.72 0 0 .84-.27 2.75 1.05A9.3 9.3 0 0 1 12 6.84c.85 0 1.71.12 2.51.35 1.91-1.32 2.75-1.05 2.75-1.05.55 1.41.2 2.46.1 2.72.64.72 1.03 1.64 1.03 2.76 0 3.94-2.34 4.81-4.57 5.06.36.32.68.94.68 1.9 0 1.37-.01 2.47-.01 2.81 0 .27.18.6.69.49A10.22 10.22 0 0 0 22 12.23C22 6.58 17.52 2 12 2Z"
              />
            </svg>
          {:else if tile.id === 'youtube'}
            <!-- Vibrant YouTube Red + Crisp Play Triangle -->
            <svg class="tile-svg yt-svg" viewBox="0 0 100 100">
              <polygon points="38,28 74,50 38,72" fill="#ffffff" />
            </svg>
          {:else if tile.id === 'duckduckgo'}
            <!-- DuckDuckGo Terracotta + White Ring + Detailed Dax Duck & Green Bow Tie -->
            <svg class="tile-svg ddg-svg" viewBox="0 0 120 120" fill="none">
              <defs>
                <clipPath id="ddg-ring-clip">
                  <circle cx="60" cy="60" r="45" />
                </clipPath>
              </defs>
              <circle cx="60" cy="60" r="46" stroke="#ffffff" stroke-width="3.2" />
              <g clip-path="url(#ddg-ring-clip)">
                <!-- White head & neck -->
                <path
                  d="M36 110 C35 84 37 64 41 47 C44 33 54 27 64 31 C73 35 76 46 74 59 C72 72 74 90 79 110 Z"
                  fill="#ffffff"
                />
                <!-- Tuft feathers on top -->
                <path
                  d="M49 30 C45 23 49 20 55 26 C54 20 59 19 62 27"
                  stroke="#ffffff"
                  stroke-width="3.2"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                />
                <!-- Eyes & eyebrows -->
                <ellipse cx="52" cy="46" rx="2.3" ry="3.1" fill="#1d3557" />
                <ellipse cx="66" cy="45" rx="2.2" ry="3" fill="#1d3557" />
                <circle cx="51.3" cy="44.8" r="0.8" fill="#ffffff" />
                <circle cx="65.3" cy="43.8" r="0.8" fill="#ffffff" />
                <path d="M47.5 39.5 Q52 37 55.5 39.5" stroke="#1d3557" stroke-width="1.8" stroke-linecap="round" />
                <path d="M62.5 38.5 Q66.5 36.5 69.5 39" stroke="#1d3557" stroke-width="1.8" stroke-linecap="round" />
                <!-- Golden smiling duck bill -->
                <path
                  d="M58 53 C67 49 81 51 92 49 C96 48.5 97 53 90 57 C82 61 72 60 65 61 C72 64 81 64 87 62 C89 64.5 83 70 72 70 C62 70 55 64 56 57 Z"
                  fill="#f7a61c"
                />
                <path
                  d="M62 59.5 C71 61.5 80 60.5 87 57"
                  stroke="#c96e08"
                  stroke-width="1.8"
                  stroke-linecap="round"
                />
                <!-- Green Bow Tie -->
                <path d="M47 84 L60 90 L47 97 Z" fill="#65b741" />
                <path d="M74 82 L60 90 L74 96 Z" fill="#65b741" />
                <rect x="57" y="86.5" width="6.5" height="7" rx="2.2" fill="#4e992d" />
              </g>
            </svg>
          {:else if tile.id === 'mullvad'}
            <!-- Mullvad VPN Navy Badge + Mole in Yellow Hard Hat + Circular Motto -->
            <svg class="tile-svg mv-svg" viewBox="0 0 140 140" fill="none">
              <defs>
                <path id="mv-top-arc" d="M 24,72 A 46,46 0 1,1 116,72" />
                <path id="mv-bot-arc" d="M 28,80 A 44,44 0 0,0 112,80" />
              </defs>
              <!-- Mole body -->
              <path
                d="M49 98 C49 76 57 60 71 60 C85 60 92 75 93 98 C82 103 60 103 49 98 Z"
                fill="#b87333"
              />
              <!-- Snout pointing top-left -->
              <path
                d="M58 64 C47 61 38 56 36 52 C35 49 41 47 52 50 C60 52 66 56 69 62 Z"
                fill="#c68342"
              />
              <!-- Pink nose tip -->
              <circle cx="36.5" cy="51" r="2.8" fill="#e5989b" />
              <!-- Smile / mouth crease -->
              <path d="M47 61 Q54 64 58 62" stroke="#5c3310" stroke-width="1.8" stroke-linecap="round" />
              <!-- Yellow Hard Hat -->
              <path
                d="M55 52 C57 37 73 32 86 40 C96 46 98 58 93 65 L52 54 Z"
                fill="#f4c418"
              />
              <path
                d="M49 52 L95 66"
                stroke="#d9a406"
                stroke-width="3.4"
                stroke-linecap="round"
              />
              <!-- Headlamp on hard hat -->
              <ellipse cx="60" cy="44" rx="3.4" ry="4.4" transform="rotate(-15 60 44)" fill="#ffffff" stroke="#3d405b" stroke-width="1.6" />
              <!-- Circular Badge Typography & Arcs -->
              <text fill="#ffffff" font-size="7.3" font-weight="700" letter-spacing="1.25">
                <textPath href="#mv-top-arc" startOffset="50%" text-anchor="middle">
                  PRIVACY IS A UNIVERSAL RIGHT
                </textPath>
              </text>
              <path d="M27 77 A 45 45 0 0 0 38 99" stroke="#ffffff" stroke-width="1.6" stroke-linecap="round" />
              <path d="M113 77 A 45 45 0 0 1 102 99" stroke="#ffffff" stroke-width="1.6" stroke-linecap="round" />
              <text x="70" y="114" fill="#ffffff" font-size="8.2" font-weight="800" letter-spacing="1.3" text-anchor="middle">
                MULLVAD VPN
              </text>
            </svg>
          {:else if tile.id === 'claude'}
            <!-- Claude Terracotta + Organic White Starburst Emblem -->
            <svg class="tile-svg claude-svg" viewBox="0 0 120 120">
              <g transform="translate(60, 60)" fill="#ffffff">
                {#each [
                  { a: 0, len: 39, w: 7.4 },
                  { a: 31, len: 35, w: 6.6 },
                  { a: 60, len: 40, w: 7.6 },
                  { a: 92, len: 34, w: 6.8 },
                  { a: 123, len: 39, w: 7.4 },
                  { a: 152, len: 36, w: 6.8 },
                  { a: 183, len: 38, w: 7.2 },
                  { a: 214, len: 40, w: 7.6 },
                  { a: 245, len: 35, w: 6.6 },
                  { a: 274, len: 39, w: 7.4 },
                  { a: 304, len: 36, w: 6.8 },
                  { a: 332, len: 38, w: 7.2 },
                ] as ray}
                  <path
                    d="M 0,-2 C {ray.w * 0.36},{-ray.len * 0.45} {ray.w * 0.52},{-ray.len * 0.86} 0,{-ray.len} C {-ray.w * 0.52},{-ray.len * 0.86} {-ray.w * 0.36},{-ray.len * 0.45} 0,-2 Z"
                    transform="rotate({ray.a})"
                  />
                {/each}
                <circle cx="0" cy="0" r="10.5" />
              </g>
            </svg>
          {:else if tile.id === 'chatgpt'}
            <!-- ChatGPT Obsidian Constellation Mesh + White OpenAI Blossom Knot -->
            <svg class="tile-svg gpt-mesh" viewBox="0 0 120 120" aria-hidden="true">
              <g stroke="rgba(255,255,255,0.16)" stroke-width="0.7">
                <line x1="0" y1="22" x2="120" y2="54" />
                <line x1="0" y1="78" x2="120" y2="18" />
                <line x1="18" y1="0" x2="96" y2="120" />
                <line x1="88" y1="0" x2="14" y2="120" />
                <line x1="0" y1="104" x2="120" y2="88" />
                <line x1="46" y1="0" x2="52" y2="120" />
                <line x1="104" y1="0" x2="72" y2="120" />
                <line x1="0" y1="46" x2="120" y2="112" />
              </g>
              <g fill="rgba(255,255,255,0.42)">
                <circle cx="21" cy="28" r="1.3" />
                <circle cx="48" cy="19" r="1.1" />
                <circle cx="93" cy="26" r="1.4" />
                <circle cx="102" cy="68" r="1.2" />
                <circle cx="84" cy="98" r="1.3" />
                <circle cx="28" cy="94" r="1.4" />
                <circle cx="15" cy="64" r="1.1" />
              </g>
            </svg>
            <svg class="tile-svg gpt-knot" viewBox="0 0 24 24" fill="#ffffff">
              <path
                d="M22.282 9.821a5.985 5.985 0 0 0-.516-4.91 6.046 6.046 0 0 0-6.51-2.9A6.065 6.065 0 0 0 4.981 4.18a5.985 5.985 0 0 0-3.998 2.9 6.046 6.046 0 0 0 .743 7.097 5.98 5.98 0 0 0 .51 4.911 6.051 6.051 0 0 0 6.515 2.9A5.985 5.985 0 0 0 13.26 24a6.056 6.056 0 0 0 5.772-4.206 5.99 5.99 0 0 0 3.997-2.9 6.056 6.056 0 0 0-.747-7.073zM13.26 22.43a4.476 4.476 0 0 1-2.876-1.04l.141-.081 4.779-2.758a.795.795 0 0 0 .392-.681v-6.737l2.02 1.168a.071.071 0 0 1 .038.052v5.583a4.504 4.504 0 0 1-4.494 4.494zM3.6 18.304a4.47 4.47 0 0 1-.535-3.014l.142.085 4.783 2.759a.771.771 0 0 0 .78 0l5.843-3.369v2.332a.08.08 0 0 1-.033.062L9.74 19.95a4.5 4.5 0 0 1-6.14-1.646zM2.34 7.896a4.485 4.485 0 0 1 2.366-1.973V11.6a.766.766 0 0 0 .388.676l5.815 3.355-2.02 1.168a.076.076 0 0 1-.071 0l-4.83-2.786A4.504 4.504 0 0 1 2.34 7.872zm16.597 3.855-5.833-3.387L15.119 7.2a.076.076 0 0 1 .071 0l4.83 2.791a4.494 4.494 0 0 1-.676 8.105v-5.678a.79.79 0 0 0-.407-.667zm2.01-3.023-.141-.085-4.774-2.782a.776.776 0 0 0-.785 0L9.409 9.23V6.897a.066.066 0 0 1 .028-.061l4.83-2.787a4.5 4.5 0 0 1 6.68 4.66zm-12.64 4.135-2.02-1.164a.08.08 0 0 1-.038-.057V6.075a4.5 4.5 0 0 1 7.375-3.453l-.142.08-4.778 2.758a.795.795 0 0 0-.393.681zm1.097-2.365 2.602-1.5 2.607 1.5v2.999l-2.597 1.5-2.607-1.5Z"
              />
            </svg>
          {/if}
        </button>
      {/each}
    </section>
  </div>

  <!-- Subtle Bottom-Right Version Watermark -->
  <button
    type="button"
    class="release-tag"
    title="Open GATEWAY Settings"
    onclick={() => {
      sound.playClick();
      onOpenInternal('settings');
    }}
  >
    Release 0.3.1
  </button>
</div>

<style>
  .gallery-home {
    position: relative;
    width: 100%;
    height: 100%;
    overflow-y: auto;
    overflow-x: hidden;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 28px clamp(44px, 5.8vw, 96px) 44px;
  }

  .gallery-stage {
    width: 100%;
    max-width: 1240px;
    margin: auto;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }

  /* 1. Full-Dots Autonomous Particle GATEWAY Wordmark (Open bleed canvas so particles soar freely) */
  .wordmark-wrap {
    position: relative;
    width: min(100%, 630px);
    height: 124px;
    cursor: pointer;
    margin-left: -4px;
    margin-bottom: 12px;
    user-select: none;
    overflow: visible;
    z-index: 6;
  }

  .dot-wordmark {
    position: absolute;
    left: -36px;
    top: -32px;
    display: block;
    pointer-events: none;
  }

  /* 2. Floating Search Bar with Rotating Witty Placeholders */
  .quip-search {
    position: relative;
    z-index: 5;
    width: min(100%, 545px);
    height: 46px;
    border-radius: 13px;
    background: #ffffff;
    border: 1px solid rgba(11, 11, 12, 0.09);
    box-shadow:
      0 4px 16px rgba(11, 11, 12, 0.065),
      0 1px 3px rgba(11, 11, 12, 0.04);
    display: flex;
    align-items: center;
    padding: 0 10px 0 18px;
    gap: 10px;
    margin-bottom: clamp(36px, 5.2vh, 56px);
    transition:
      box-shadow 0.32s var(--spring-fluid),
      border-color 0.24s ease,
      transform 0.36s var(--spring-slime);
  }

  :global(:root[data-theme='dark']) .quip-search {
    background: #161619;
    border-color: rgba(248, 248, 247, 0.11);
    box-shadow: 0 8px 26px rgba(0, 0, 0, 0.42);
  }

  .quip-search:focus-within {
    border-color: rgba(11, 11, 12, 0.24);
    box-shadow:
      0 10px 28px rgba(11, 11, 12, 0.10),
      0 1px 3px rgba(11, 11, 12, 0.05);
    transform: translateY(-1px);
  }

  :global(:root[data-theme='dark']) .quip-search:focus-within {
    border-color: rgba(248, 248, 247, 0.28);
  }

  .quip-input-area {
    position: relative;
    flex: 1;
    height: 100%;
    display: flex;
    align-items: center;
    overflow: hidden;
  }

  .quip-rotator {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    pointer-events: none;
    overflow: hidden;
  }

  .quip-line {
    position: absolute;
    left: 0;
    right: 0;
    font-size: 15.5px;
    font-weight: 450;
    letter-spacing: -0.012em;
    color: #56565c;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  :global(:root[data-theme='dark']) .quip-line {
    color: #96969e;
  }

  .quip-input-area input {
    position: relative;
    z-index: 2;
    width: 100%;
    height: 100%;
    background: transparent;
    border: none;
    outline: none;
    font-size: 15.5px;
    font-weight: 460;
    letter-spacing: -0.012em;
    color: var(--text-primary);
  }

  .play-submit {
    width: 32px;
    height: 32px;
    border-radius: 9px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: #1c1c1e;
    flex-shrink: 0;
  }

  :global(:root[data-theme='dark']) .play-submit {
    color: #f8f8f7;
  }

  .play-submit:hover {
    transform: translateX(2px) scale(1.06);
    color: var(--accent);
  }

  /* 3. Six Large Bespoke App Squircles */
  .squircles-row {
    width: 100%;
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: clamp(16px, 2.2vw, 28px);
  }

  .app-tile {
    position: relative;
    width: 100%;
    aspect-ratio: 1 / 1;
    border-radius: 22.5%;
    overflow: hidden;
    display: flex;
    align-items: center;
    justify-content: center;
    box-shadow:
      0 10px 26px rgba(11, 11, 12, 0.11),
      0 2px 6px rgba(11, 11, 12, 0.06);
    transition:
      transform 0.46s var(--spring-slime),
      box-shadow 0.42s var(--spring-fluid);
  }

  .app-tile:hover {
    transform: translateY(-6px) scale(1.028);
    box-shadow:
      0 20px 38px rgba(11, 11, 12, 0.16),
      0 4px 10px rgba(11, 11, 12, 0.08);
  }

  .app-tile:active {
    transform: scale(0.965);
  }

  .tile-svg {
    position: relative;
    z-index: 2;
    pointer-events: none;
  }

  /* Tile 1: GitHub Cosmic Indigo */
  .tile-github {
    background:
      radial-gradient(circle at 78% 18%, #1034ff 0%, #06127a 46%, #030516 88%);
  }

  .gh-orb {
    position: absolute;
    border-radius: 50%;
    pointer-events: none;
    z-index: 1;
  }

  .gh-orb-cyan {
    width: 56%;
    height: 56%;
    left: -14%;
    bottom: -18%;
    background: radial-gradient(circle at 38% 35%, #5effc8 0%, #2b66ff 62%, rgba(8, 16, 84, 0) 100%);
    opacity: 0.92;
  }

  .gh-orb-blue {
    width: 64%;
    height: 64%;
    right: -14%;
    bottom: -24%;
    background: radial-gradient(circle at 42% 32%, #3a66ff 0%, #161c8c 68%, rgba(4, 6, 28, 0) 100%);
    opacity: 0.88;
  }

  .gh-svg {
    width: 30%;
    height: 30%;
  }

  /* Tile 2: YouTube Pure Red */
  .tile-youtube {
    background: #ff0000;
  }

  .yt-svg {
    width: 54%;
    height: 54%;
  }

  /* Tile 3: DuckDuckGo Terracotta */
  .tile-duckduckgo {
    background: #de5833;
  }

  .ddg-svg {
    width: 84%;
    height: 84%;
  }

  /* Tile 4: Mullvad Slate Navy */
  .tile-mullvad {
    background: #2b4f73;
  }

  .mv-svg {
    width: 86%;
    height: 86%;
  }

  /* Tile 5: Claude Warm Clay */
  .tile-claude {
    background: #d97757;
  }

  .claude-svg {
    width: 78%;
    height: 78%;
  }

  /* Tile 6: ChatGPT Obsidian Network */
  .tile-chatgpt {
    background: #08080a;
  }

  .gpt-mesh {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    z-index: 1;
  }

  .gpt-knot {
    width: 48%;
    height: 48%;
  }

  /* Subtle Release Tag */
  .release-tag {
    position: fixed;
    right: 26px;
    bottom: 16px;
    font-size: 12px;
    font-style: italic;
    color: var(--text-muted);
    opacity: 0.72;
    transition: opacity 0.2s ease, color 0.2s ease;
  }

  .release-tag:hover {
    opacity: 1;
    color: var(--text-primary);
  }

  @media (max-width: 980px) {
    .squircles-row {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }

  @media (max-width: 560px) {
    .squircles-row {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
