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
    z: number;
    vx: number;
    vy: number;
    vz: number;
    scale: number;
    vScale: number;
    normX: number;
    dirX: number;
    dirY: number;
    letterIdx: number;
    letterCx: number;
    letterCy: number;
    freqBand: number;
    isContour: boolean;
    freedom: number;
    springK: number;
    damping: number;
    orbitSign: number;
    seed: number;
    scatterHold: number;
  }

  interface Shockwave {
    cx: number;
    cy: number;
    radius: number;
    speed: number;
    strength: number;
    width: number;
    spin: number;
  }

  const BLEED_X = 72;
  const BLEED_Y = 64;

  let pcAudio: PcAudioSpectrum = { bars: new Array(22).fill(0), energy: 0, playing: false };
  let pcUpdatedAt = 0;

  let pointer = { x: -9999, y: -9999, vx: 0, vy: 0, active: false };
  let manualKickQueue = 0;

  // Divergence-free 2D analytic curl-noise field for silky individual fluid trajectories
  function sampleCurlField(x: number, y: number, t: number): [number, number] {
    const s1 = 0.017;
    const s2 = 0.036;
    // Partial derivatives of multi-octave stream function psi(x, y, t)
    const dPsiDy =
      Math.cos(y * s1 + t * 1.15) * Math.sin(x * s1 - t * 0.85) +
      0.55 * Math.cos(y * s2 - t * 1.9 + Math.sin(x * 0.022 + t));
    const dPsiDx =
      Math.sin(y * s1 + t * 1.15) * Math.cos(x * s1 - t * 0.85) +
      0.55 * Math.sin(x * s2 + t * 1.65 + Math.cos(y * 0.024 - t));
    return [dPsiDy, -dPsiDx];
  }

  function triggerManualKick(e: MouseEvent) {
    if (!wordmarkWrapEl) return;
    const rect = wordmarkWrapEl.getBoundingClientRect();
    pointer.x = e.clientX - rect.left + BLEED_X;
    pointer.y = e.clientY - rect.top + BLEED_Y;
    manualKickQueue = 1.32;
    sound.playClick(0.76);
  }

  function handlePointerMove(e: PointerEvent) {
    if (!wordmarkWrapEl) return;
    const rect = wordmarkWrapEl.getBoundingClientRect();
    const nx = e.clientX - rect.left + BLEED_X;
    const ny = e.clientY - rect.top + BLEED_Y;
    if (pointer.active) {
      pointer.vx = (nx - pointer.x) * 0.45;
      pointer.vy = (ny - pointer.y) * 0.45;
    }
    pointer.x = nx;
    pointer.y = ny;
    pointer.active = true;
  }

  function handlePointerLeave() {
    pointer.active = false;
    pointer.vx = 0;
    pointer.vy = 0;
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
    let waves: Shockwave[] = [];
    let boxW = 640;
    let boxH = 128;
    let logicalW = boxW + BLEED_X * 2;
    let logicalH = boxH + BLEED_Y * 2;
    let baseDotR = 2.1;
    let centerX = logicalW * 0.5;
    let centerY = logicalH * 0.5;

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

      // Rasterize bold tight-tracked "GATEWAY" onto an offscreen mask to sample individual particles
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
        return img[(iy * logicalW + ix) * 4 + 3];
      };

      const step = Math.max(4.4, Math.min(6.3, fontSize * 0.052));
      baseDotR = step * 0.365;

      let minX = logicalW;
      let maxX = 0;
      let minY = logicalH;
      let maxY = 0;
      const sampled: Array<{ x: number; y: number; isContour: boolean }> = [];

      let row = 0;
      for (let y = BLEED_Y + 2; y < BLEED_Y + boxH - 2; y += step * 0.92) {
        const xOffset = (row % 2) * (step * 0.48);
        for (let x = BLEED_X + 2 + xOffset; x < BLEED_X + boxW - 2; x += step) {
          if (alphaAt(x, y) > 135) {
            // Detect outer contour dots so edge particles can break free and orbit further
            const isContour =
              alphaAt(x - step, y) <= 115 ||
              alphaAt(x + step, y) <= 115 ||
              alphaAt(x, y - step) <= 115 ||
              alphaAt(x, y + step) <= 115;
            sampled.push({ x, y, isContour });
            if (x < minX) minX = x;
            if (x > maxX) maxX = x;
            if (y < minY) minY = y;
            if (y > maxY) maxY = y;
          }
        }
        row++;
      }

      const spanX = Math.max(1, maxX - minX);
      centerX = (minX + maxX) * 0.5;
      centerY = (minY + maxY) * 0.5;

      // Compute approximate centroids for each of the 7 letters (G-A-T-E-W-A-Y)
      const letterSums = Array.from({ length: 7 }, () => ({ sx: 0, sy: 0, n: 0 }));
      for (const pt of sampled) {
        const nx = (pt.x - minX) / spanX;
        const li = Math.min(6, Math.max(0, Math.floor(nx * 7)));
        letterSums[li].sx += pt.x;
        letterSums[li].sy += pt.y;
        letterSums[li].n += 1;
      }
      const letterCenters = letterSums.map((ls, idx) =>
        ls.n > 0
          ? { cx: ls.sx / ls.n, cy: ls.sy / ls.n }
          : { cx: minX + ((idx + 0.5) / 7) * spanX, cy: centerY },
      );

      dots = sampled.map((pt, i) => {
        const normX = (pt.x - minX) / spanX;
        const letterIdx = Math.min(6, Math.max(0, Math.floor(normX * 7)));
        const lc = letterCenters[letterIdx];

        const dx = pt.x - centerX;
        const dy = pt.y - centerY;
        const dist = Math.hypot(dx, dy) || 1;

        // Deterministic golden-ratio pseudo-random traits so every single dot behaves uniquely
        const h1 = ((i * 2654435761) >>> 0) / 4294967296;
        const h2 = (((i + 97) * 2246822519) >>> 0) / 4294967296;

        // Mix frequency bands within EVERY letter so adjacent dots dance to different instruments
        const freqBand = (letterIdx * 3 + ((i * 13) % 11) + Math.floor(h1 * 6)) % 22;
        const freedom = pt.isContour ? 1.35 + h1 * 1.45 : 0.45 + h1 * 0.85;
        const springK = pt.isContour ? 0.052 + h2 * 0.042 : 0.088 + h2 * 0.068;
        const damping = pt.isContour ? 0.84 + h1 * 0.05 : 0.79 + h1 * 0.05;

        return {
          hx: pt.x,
          hy: pt.y,
          x: pt.x,
          y: pt.y,
          z: 0,
          vx: 0,
          vy: 0,
          vz: 0,
          scale: 1,
          vScale: 0,
          normX,
          dirX: dx / dist,
          dirY: dy / dist,
          letterIdx,
          letterCx: lc.cx,
          letterCy: lc.cy,
          freqBand,
          isContour: pt.isContour,
          freedom,
          springK,
          damping,
          orbitSign: i % 2 === 0 ? 1 : -1,
          seed: h1 * Math.PI * 20,
          scatterHold: 0,
        };
      });
    };

    rebuildDots();
    const ro = new ResizeObserver(() => rebuildDots());
    if (wordmarkWrapEl) ro.observe(wordmarkWrapEl);

    const bins = new Uint8Array(32);
    const smoothBands = new Float32Array(22);
    const prevBands = new Float32Array(22);
    const bandFlux = new Float32Array(22);

    let prevBass = 0;
    let avgBass = 0.08;
    let prevMid = 0;
    let avgMid = 0.08;
    let kickEnv = 0;
    let snareEnv = 0;
    let lastKickMs = 0;
    let lastSnareMs = 0;
    let beatCount = 0;
    let showcaseEnergy = 0;
    let flowTime = 0;
    let idleTime = 0;
    let rafId = 0;

    const tick = () => {
      const nowMs = performance.now();
      const localActive = sound.hasRecentActivity(1400) && sound.getFrequencyBins(bins);
      const pcFresh = nowMs - pcUpdatedAt < 1000 && (pcAudio.playing || pcAudio.energy > 0);

      let totalSpectrum = 0;
      for (let i = 0; i < 22; i++) {
        let raw = 0;
        if (pcFresh) {
          raw = Math.max(raw, (pcAudio.bars[i] ?? 0) / 100);
        }
        if (localActive) {
          const bIdx = Math.min(bins.length - 1, Math.floor((i / 22) * 18));
          raw = Math.max(raw, (bins[bIdx] / 255) * 0.85);
        }
        const rate = raw > smoothBands[i] ? 0.58 : 0.16;
        prevBands[i] = smoothBands[i];
        smoothBands[i] += (raw - smoothBands[i]) * rate;
        bandFlux[i] = Math.max(0, smoothBands[i] - prevBands[i]);
        totalSpectrum += smoothBands[i];
      }
      const overallEnergy = Math.min(1.2, totalSpectrum / 13.5 + showcaseEnergy * 0.65);

      const bassNow =
        (smoothBands[0] * 1.35 +
          smoothBands[1] * 1.4 +
          smoothBands[2] * 1.15 +
          smoothBands[3] * 0.8) /
        4.7;
      const midNow =
        (smoothBands[5] + smoothBands[7] + smoothBands[9] + smoothBands[11] + smoothBands[12]) *
        0.2;
      const highNow =
        (smoothBands[14] + smoothBands[16] + smoothBands[18] + smoothBands[20] + smoothBands[21]) *
        0.2;

      const bassDelta = bassNow - prevBass;
      prevBass = bassNow;
      avgBass = avgBass * 0.93 + bassNow * 0.07;

      const midDelta = midNow - prevMid;
      prevMid = midNow;
      avgMid = avgMid * 0.93 + midNow * 0.07;

      // 1. Kick Transient Detector (Rotates through 4 choreographed particle behaviors!)
      let firedKick = 0;
      let kickMode = 0;
      if (manualKickQueue > 0) {
        firedKick = manualKickQueue;
        manualKickQueue = 0;
        beatCount += 1;
        kickMode = beatCount % 4;
        showcaseEnergy = 1.0;
        waves.push({
          cx: pointer.x > 0 ? pointer.x : centerX,
          cy: pointer.y > 0 ? pointer.y : centerY,
          radius: 6,
          speed: 11.5,
          strength: firedKick,
          width: 64,
          spin: beatCount % 2 === 0 ? 1 : -1,
        });
      } else if (
        bassDelta > 0.05 &&
        bassNow > Math.max(0.105, avgBass * 1.13) &&
        nowMs - lastKickMs > 86
      ) {
        lastKickMs = nowMs;
        beatCount += 1;
        kickMode = beatCount % 4;
        firedKick = Math.min(1.45, bassDelta * 3.8 + bassNow * 0.65);
        waves.push({
          cx: BLEED_X + boxW * (0.15 + ((beatCount * 0.29) % 0.7)),
          cy: centerY + Math.sin(beatCount * 1.7) * 16,
          radius: 8,
          speed: 10.5 + firedKick * 4.5,
          strength: firedKick,
          width: 62,
          spin: beatCount % 2 === 0 ? 1 : -1,
        });
      }

      // 2. Snare / Clap Mid-High Transient Detector
      let firedSnare = 0;
      if (
        midDelta > 0.048 &&
        midNow > Math.max(0.10, avgMid * 1.15) &&
        nowMs - lastSnareMs > 110
      ) {
        lastSnareMs = nowMs;
        firedSnare = Math.min(1.25, midDelta * 3.4 + highNow * 0.55);
      }

      if (firedKick > 0) {
        kickEnv = Math.min(1.5, kickEnv + firedKick * 0.9);
      }
      if (firedSnare > 0) {
        snareEnv = Math.min(1.3, snareEnv + firedSnare * 0.85);
      }

      kickEnv *= 0.88;
      snareEnv *= 0.86;
      showcaseEnergy *= 0.955;

      idleTime += 0.016;
      flowTime += 0.014 + overallEnergy * 0.052 + kickEnv * 0.035;

      for (let w = waves.length - 1; w >= 0; w--) {
        waves[w].radius += waves[w].speed;
        waves[w].strength *= 0.952;
        if (waves[w].strength < 0.025 || waves[w].radius > logicalW * 1.1) {
          waves.splice(w, 1);
        }
      }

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

          const musicAlive =
            pcFresh ||
            localActive ||
            kickEnv > 0.025 ||
            snareEnv > 0.025 ||
            showcaseEnergy > 0.03 ||
            waves.length > 0;

          const airborneSparks: DotParticle[] = [];

          for (let i = 0; i < dots.length; i++) {
            const d = dots[i];
            const myBand = smoothBands[d.freqBand];
            const myFlux = bandFlux[d.freqBand];

            if (d.scatterHold > 0) {
              d.scatterHold -= 1;
            }

            // A. Individual Kick Choreography (Every dot reacts according to its own role, letter & freedom!)
            if (firedKick > 0) {
              const bassAffinity = d.freqBand <= 5 ? 1.45 : d.isContour ? 1.25 : 0.65;
              const amp = firedKick * d.freedom * bassAffinity;

              // Vector from this dot's own letter centroid
              const ldx = d.hx - d.letterCx;
              const ldy = d.hy - d.letterCy;
              const ldist = Math.hypot(ldx, ldy) || 1;
              const lnx = ldx / ldist;
              const lny = ldy / ldist;

              if (kickMode === 0) {
                // Supernova Curved Spiral Ejection
                const angle = Math.sin(d.seed) * 0.9 + d.orbitSign * 0.55;
                const cosA = Math.cos(angle);
                const sinA = Math.sin(angle);
                const rx = lnx * cosA - lny * sinA;
                const ry = lnx * sinA + lny * cosA;
                d.vx += rx * amp * 4.6;
                d.vy += ry * amp * 4.6;
                d.vz += (d.isContour ? 1 : -0.4) * amp * 0.55;
                if (d.isContour && ((i + beatCount) % 4 === 0)) {
                  d.scatterHold = 16;
                }
              } else if (kickMode === 1) {
                // Counter-Rotating Letter Vortex Eddies
                const letterSpin = d.letterIdx % 2 === 0 ? 1 : -1;
                d.vx += (-lny * letterSpin * 5.2 + lnx * 1.6) * amp;
                d.vy += (lnx * letterSpin * 5.2 + lny * 1.6) * amp;
                d.vz += Math.sin(d.seed + beatCount) * amp * 0.6;
                if (d.isContour) d.scatterHold = 12;
              } else if (kickMode === 2) {
                // 3D Depth Ribbon & Fountain Lift
                const harmonic = Math.sin(d.normX * Math.PI * 3.5 + d.seed * 0.3);
                d.vx += lnx * amp * 3.1 + Math.cos(d.seed) * amp * 2.2;
                d.vy += harmonic * amp * 5.4 - (d.isContour ? amp * 2.4 : 0);
                d.vz += harmonic * amp * 0.85;
              } else {
                // Constellation Scatter (Selected subset detaches into a swirling nebula!)
                const selected = (i * 7 + beatCount * 3) % 5 < 2 || d.isContour;
                if (selected) {
                  const burstAngle = d.seed + beatCount * 1.3;
                  d.vx += Math.cos(burstAngle) * amp * 5.8;
                  d.vy += Math.sin(burstAngle) * amp * 5.4;
                  d.vz += 0.75 * amp;
                  d.scatterHold = 22;
                } else {
                  d.vScale += amp * 0.55;
                }
              }
              d.vScale += amp * 0.38;
            }

            // B. Snare / Clap Tangential Whip on Mid & Treble Particles
            if (firedSnare > 0 && (d.freqBand >= 6 || d.isContour)) {
              const whip = firedSnare * d.freedom * (d.freqBand >= 12 ? 1.35 : 0.85);
              const tangAngle = d.seed * 1.7 + flowTime * 3;
              d.vx += Math.cos(tangAngle) * whip * 3.8;
              d.vy += Math.sin(tangAngle) * whip * 3.8;
              d.vScale += whip * 0.35;
            }

            // C. Traveling Swirling Shockwaves
            for (let w = 0; w < waves.length; w++) {
              const sw = waves[w];
              const dx = d.x - sw.cx;
              const dy = d.y - sw.cy;
              const dist = Math.hypot(dx, dy) || 1;
              const diff = Math.abs(dist - sw.radius);
              if (diff < sw.width) {
                const env = (1 - diff / sw.width) * sw.strength * (0.55 + d.freedom * 0.55);
                const nx = dx / dist;
                const ny = dy / dist;
                // Radial push + tangential vortex swirl
                d.vx += (nx * 1.25 - ny * sw.spin * 0.95) * env;
                d.vy += (ny * 1.25 + nx * sw.spin * 0.95) * env;
                d.vz += env * 0.22;
                d.vScale += env * 0.16;
              }
            }

            // D. Continuous Individual Curl-Noise Fluid Swimming Driven by Each Dot's Frequency Band!
            if (musicAlive) {
              const drive = Math.max(myBand, showcaseEnergy * 0.55) + myFlux * 1.8;
              if (drive > 0.03) {
                const [cxVel, cyVel] = sampleCurlField(
                  d.x + d.seed * 11,
                  d.y + d.letterIdx * 23,
                  flowTime + d.freqBand * 0.14,
                );
                const swim = drive * d.freedom * (d.scatterHold > 0 ? 2.35 : 1.25);
                d.vx += cxVel * swim;
                d.vy += cyVel * swim;
                d.vz += Math.sin(flowTime * 2.4 + d.seed) * drive * 0.09;
              }

              // Crisp hi-hat twinkle on high-band particles
              if (d.freqBand >= 14 && highNow > 0.08) {
                d.vx += Math.cos(flowTime * 7 + d.seed) * highNow * d.freedom * 0.55;
                d.vy += Math.sin(flowTime * 7 + d.seed) * highNow * d.freedom * 0.55;
              }
            } else {
              // Poetic individual Lissajous micro-drift at silence so dots breathe independently
              const driftX = Math.sin(idleTime * 1.1 + d.seed) * 0.035 * d.freedom;
              const driftY = Math.cos(idleTime * 0.9 + d.seed * 1.3) * 0.035 * d.freedom;
              d.vx += driftX;
              d.vy += driftY;
            }

            // E. Interactive Magnetic Cursor Wake (Swirls & parts dots like stardust in water)
            if (pointer.active) {
              const pdx = d.x - pointer.x;
              const pdy = d.y - pointer.y;
              const pDistSq = pdx * pdx + pdy * pdy;
              if (pDistSq < 5200 && pDistSq > 0.1) {
                const pDist = Math.sqrt(pDistSq);
                const influence = Math.pow((72 - pDist) / 72, 1.5);
                const nx = pdx / pDist;
                const ny = pdy / pDist;
                d.vx += nx * influence * 2.1 + pointer.vx * influence * 0.32 - ny * influence * 0.65;
                d.vy += ny * influence * 2.1 + pointer.vy * influence * 0.32 + nx * influence * 0.65;
                d.vz += influence * 0.25;
                d.vScale += influence * 0.14;
              }
            }

            // F. Elastic Magnetic Return to Letterform (Looser while scattered so dots truly travel!)
            const activeSpring =
              d.scatterHold > 0
                ? d.springK * 0.18
                : musicAlive
                  ? d.springK * Math.max(0.34, 1 - myBand * 0.52)
                  : d.springK * 1.25;

            d.vx += (d.hx - d.x) * activeSpring;
            d.vy += (d.hy - d.y) * activeSpring;
            d.vx *= d.damping;
            d.vy *= d.damping;
            d.x += d.vx;
            d.y += d.vy;

            d.vz += (0 - d.z) * 0.12;
            d.vz *= 0.82;
            d.z = Math.max(-1.1, Math.min(1.4, d.z + d.vz));

            const depthScale = 1 + d.z * 0.34;
            const targetScale = (1 + myBand * 0.52 + myFlux * 0.9) * depthScale;
            d.vScale += (targetScale - d.scale) * 0.22;
            d.vScale *= 0.74;
            d.scale = Math.max(0.42, Math.min(2.45, d.scale + d.vScale));

            // Render Particle (Sleek velocity-stretched kinetic droplet when flying fast!)
            const speed = Math.hypot(d.vx, d.vy);
            const displacement = Math.hypot(d.x - d.hx, d.y - d.hy);
            const r = baseDotR * d.scale;

            if (displacement > 10 && d.isContour && airborneSparks.length < 64) {
              airborneSparks.push(d);
            }

            const alpha = Math.max(0.28, Math.min(1, 0.94 + d.z * 0.22));
            const energyMix = Math.min(
              1,
              Math.max(0, displacement / 26 + (d.scale - 1.18) * 0.85),
            );

            if (energyMix > 0.06 && settings.accentColor !== 'graphite') {
              const cr = Math.round(baseInk[0] + (accentRgb[0] - baseInk[0]) * energyMix);
              const cg = Math.round(baseInk[1] + (accentRgb[1] - baseInk[1]) * energyMix);
              const cb = Math.round(baseInk[2] + (accentRgb[2] - baseInk[2]) * energyMix);
              ctx.fillStyle = `rgba(${cr}, ${cg}, ${cb}, ${alpha.toFixed(3)})`;
            } else {
              ctx.fillStyle = `rgba(${baseInk[0]}, ${baseInk[1]}, ${baseInk[2]}, ${alpha.toFixed(3)})`;
            }

            if (speed > 1.75) {
              // Motion-aligned capsule droplet for silky 120fps kinetic trails
              const tail = Math.min(r * 3.4, speed * 1.35);
              const ux = d.vx / speed;
              const uy = d.vy / speed;
              ctx.strokeStyle = ctx.fillStyle;
              ctx.lineWidth = r * 1.92;
              ctx.lineCap = 'round';
              ctx.beginPath();
              ctx.moveTo(d.x - ux * tail, d.y - uy * tail);
              ctx.lineTo(d.x, d.y);
              ctx.stroke();
            } else {
              ctx.beginPath();
              ctx.arc(d.x, d.y, r, 0, Math.PI * 2);
              ctx.fill();
            }
          }

          // Delicate constellation filaments linking nearby airborne spark particles on beat drops
          if (airborneSparks.length > 2) {
            ctx.lineWidth = 0.75;
            for (let a = 0; a < airborneSparks.length; a++) {
              const pa = airborneSparks[a];
              for (let b = a + 1; b < airborneSparks.length; b++) {
                const pb = airborneSparks[b];
                const dx = pa.x - pb.x;
                const dy = pa.y - pb.y;
                const d2 = dx * dx + dy * dy;
                if (d2 < 960) {
                  const linkAlpha = (1 - Math.sqrt(d2) / 31) * 0.24;
                  ctx.strokeStyle =
                    settings.accentColor !== 'graphite'
                      ? `rgba(${accentRgb[0]}, ${accentRgb[1]}, ${accentRgb[2]}, ${linkAlpha.toFixed(3)})`
                      : `rgba(${baseInk[0]}, ${baseInk[1]}, ${baseInk[2]}, ${linkAlpha.toFixed(3)})`;
                  ctx.beginPath();
                  ctx.moveTo(pa.x, pa.y);
                  ctx.lineTo(pb.x, pb.y);
                  ctx.stroke();
                }
              }
            }
          }

          pointer.vx *= 0.85;
          pointer.vy *= 0.85;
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
    left: -72px;
    top: -64px;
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
