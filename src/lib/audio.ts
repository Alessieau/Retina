// Procedural Web Audio API synthesizer + real-time AnalyserNode — 0 KB audio files, 0 microphone, 100% local.

export type AmbientPreset = 'off' | 'rain' | 'ocean';

class GatewaySoundEngine {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private analyser: AnalyserNode | null = null;
  private enabled = true;
  private volume = 0.35;
  private lastKeyAt = 0;
  private lastActivityAt = 0;
  private ambientMode: AmbientPreset = 'off';
  private ambientNodes: { stop: () => void } | null = null;

  setEnabled(value: boolean) {
    this.enabled = value;
    if (!value) {
      this.stopAmbient();
    }
    if (this.masterGain && this.ctx) {
      this.masterGain.gain.setTargetAtTime(value ? 1 : 0, this.ctx.currentTime, 0.04);
    }
  }

  isEnabled(): boolean {
    return this.enabled;
  }

  setVolume(value: number) {
    this.volume = Math.max(0, Math.min(1, value));
    if (this.masterGain && this.ctx && this.enabled) {
      this.masterGain.gain.setTargetAtTime(0.4 + this.volume * 0.6, this.ctx.currentTime, 0.05);
    }
  }

  getAmbientMode(): AmbientPreset {
    return this.ambientMode;
  }

  hasRecentActivity(windowMs = 1400): boolean {
    if (this.ambientMode !== 'off') return true;
    return performance.now() - this.lastActivityAt < windowMs;
  }

  private ensureContext(forceForAmbient = false): { ctx: AudioContext; out: AudioNode } | null {
    if (!this.enabled && !forceForAmbient) return null;
    if (typeof window === 'undefined') return null;

    if (!this.ctx) {
      const Ctx =
        window.AudioContext ||
        (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      if (!Ctx) return null;
      this.ctx = new Ctx();
      this.masterGain = this.ctx.createGain();
      this.masterGain.gain.value = 0.4 + this.volume * 0.6;
      this.analyser = this.ctx.createAnalyser();
      this.analyser.fftSize = 64;
      this.analyser.smoothingTimeConstant = 0.84;

      this.masterGain.connect(this.analyser);
      this.analyser.connect(this.ctx.destination);
    }
    if (this.ctx.state === 'suspended') {
      void this.ctx.resume();
    }
    return { ctx: this.ctx, out: this.masterGain! };
  }

  getFrequencyBins(outBins: Uint8Array): boolean {
    if (!this.analyser) return false;
    this.analyser.getByteFrequencyData(outBins as Uint8Array<ArrayBuffer>);
    return true;
  }

  private touchActivity() {
    this.lastActivityAt = performance.now();
  }

  // Local generative ambient synth (zero network, zero microphone)
  setAmbientMode(mode: AmbientPreset) {
    if (this.ambientMode === mode) return;
    this.stopAmbient();
    this.ambientMode = mode;
    if (mode === 'off') return;

    if (!this.enabled) {
      this.enabled = true;
    }
    const audio = this.ensureContext(true);
    if (!audio) return;

    const { ctx, out } = audio;
    const bufferSize = ctx.sampleRate * 3;
    const buffer = ctx.createBuffer(1, bufferSize, ctx.sampleRate);
    const data = buffer.getChannelData(0);

    // Pinkish warm filtered noise in RAM
    let b0 = 0,
      b1 = 0,
      b2 = 0,
      b3 = 0,
      b4 = 0,
      b5 = 0,
      b6 = 0;
    for (let i = 0; i < bufferSize; i++) {
      const white = Math.random() * 2 - 1;
      b0 = 0.99886 * b0 + white * 0.0555179;
      b1 = 0.99332 * b1 + white * 0.0750759;
      b2 = 0.969 * b2 + white * 0.153852;
      b3 = 0.8665 * b3 + white * 0.3104856;
      b4 = 0.55 * b4 + white * 0.5329522;
      b5 = -0.7616 * b5 - white * 0.016898;
      data[i] = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + white * 0.5362) * 0.04;
      b6 = white * 0.115926;
    }

    const src = ctx.createBufferSource();
    src.buffer = buffer;
    src.loop = true;

    const filter = ctx.createBiquadFilter();
    filter.type = mode === 'rain' ? 'bandpass' : 'lowpass';
    filter.frequency.value = mode === 'rain' ? 1150 : 420;
    filter.Q.value = mode === 'rain' ? 0.55 : 0.7;

    const lfo = ctx.createOscillator();
    const lfoGain = ctx.createGain();
    lfo.type = 'sine';
    lfo.frequency.value = mode === 'rain' ? 0.22 : 0.11;
    lfoGain.gain.value = mode === 'rain' ? 240 : 190;
    lfo.connect(lfoGain);
    lfoGain.connect(filter.frequency);

    const ambGain = ctx.createGain();
    ambGain.gain.setValueAtTime(0.001, ctx.currentTime);
    ambGain.gain.linearRampToValueAtTime(0.28 * this.volume + 0.08, ctx.currentTime + 0.45);

    src.connect(filter);
    filter.connect(ambGain);
    ambGain.connect(out);

    src.start();
    lfo.start();
    this.touchActivity();

    this.ambientNodes = {
      stop: () => {
        try {
          ambGain.gain.linearRampToValueAtTime(0.0001, ctx.currentTime + 0.15);
          setTimeout(() => {
            try {
              src.stop();
              lfo.stop();
              src.disconnect();
              filter.disconnect();
              ambGain.disconnect();
            } catch {
              // ignore cleanup race
            }
          }, 180);
        } catch {
          // ignore
        }
      },
    };
  }

  stopAmbient() {
    if (this.ambientNodes) {
      this.ambientNodes.stop();
      this.ambientNodes = null;
    }
    this.ambientMode = 'off';
  }

  // Soft Apple-style damped tactile click
  playClick(pitchBoost = 1) {
    const audio = this.ensureContext();
    if (!audio) return;
    this.touchActivity();

    const { ctx, out } = audio;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    const filter = ctx.createBiquadFilter();

    osc.type = 'sine';
    osc.frequency.setValueAtTime(420 * pitchBoost, now);
    osc.frequency.exponentialRampToValueAtTime(145 * pitchBoost, now + 0.032);

    filter.type = 'lowpass';
    filter.frequency.setValueAtTime(1400, now);

    gain.gain.setValueAtTime(0.001, now);
    gain.gain.linearRampToValueAtTime(0.18 * this.volume, now + 0.003);
    gain.gain.exponentialRampToValueAtTime(0.0008, now + 0.042);

    osc.connect(filter);
    filter.connect(gain);
    gain.connect(out);

    osc.start(now);
    osc.stop(now + 0.046);
  }

  // Crisp subtle key-tick for omnibar/vault typing with natural pitch micro-variation
  playKeytick() {
    const audio = this.ensureContext();
    if (!audio) return;

    const perf = performance.now();
    if (perf - this.lastKeyAt < 22) return;
    this.lastKeyAt = perf;
    this.touchActivity();

    const { ctx, out } = audio;
    const now = ctx.currentTime;
    const jitter = 0.94 + Math.random() * 0.12;

    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    const filter = ctx.createBiquadFilter();

    osc.type = 'triangle';
    osc.frequency.setValueAtTime(980 * jitter, now);
    osc.frequency.exponentialRampToValueAtTime(320 * jitter, now + 0.018);

    filter.type = 'bandpass';
    filter.frequency.setValueAtTime(1600 * jitter, now);
    filter.Q.setValueAtTime(1.8, now);

    gain.gain.setValueAtTime(0.001, now);
    gain.gain.linearRampToValueAtTime(0.1 * this.volume, now + 0.002);
    gain.gain.exponentialRampToValueAtTime(0.0008, now + 0.022);

    osc.connect(filter);
    filter.connect(gain);
    gain.connect(out);

    osc.start(now);
    osc.stop(now + 0.025);
  }

  // Organic two-step toggle sound
  playToggle(active: boolean) {
    const audio = this.ensureContext();
    if (!audio) return;
    this.touchActivity();

    const { ctx, out } = audio;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();

    osc.type = 'sine';
    const startFreq = active ? 360 : 510;
    const endFreq = active ? 590 : 290;

    osc.frequency.setValueAtTime(startFreq, now);
    osc.frequency.exponentialRampToValueAtTime(endFreq, now + 0.075);

    gain.gain.setValueAtTime(0.001, now);
    gain.gain.linearRampToValueAtTime(0.16 * this.volume, now + 0.006);
    gain.gain.exponentialRampToValueAtTime(0.0008, now + 0.085);

    osc.connect(gain);
    gain.connect(out);

    osc.start(now);
    osc.stop(now + 0.09);
  }

  // Soft liquid pop on new tab / wake
  playWake() {
    const audio = this.ensureContext();
    if (!audio) return;
    this.touchActivity();

    const { ctx, out } = audio;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();

    osc.type = 'sine';
    osc.frequency.setValueAtTime(310, now);
    osc.frequency.exponentialRampToValueAtTime(660, now + 0.095);

    gain.gain.setValueAtTime(0.001, now);
    gain.gain.linearRampToValueAtTime(0.15 * this.volume, now + 0.008);
    gain.gain.exponentialRampToValueAtTime(0.0008, now + 0.11);

    osc.connect(gain);
    gain.connect(out);

    osc.start(now);
    osc.stop(now + 0.12);
  }

  // Airy descending tone when hibernating a tab
  playSleep() {
    const audio = this.ensureContext();
    if (!audio) return;
    this.touchActivity();

    const { ctx, out } = audio;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();

    osc.type = 'sine';
    osc.frequency.setValueAtTime(520, now);
    osc.frequency.exponentialRampToValueAtTime(210, now + 0.12);

    gain.gain.setValueAtTime(0.001, now);
    gain.gain.linearRampToValueAtTime(0.12 * this.volume, now + 0.01);
    gain.gain.exponentialRampToValueAtTime(0.0008, now + 0.13);

    osc.connect(gain);
    gain.connect(out);

    osc.start(now);
    osc.stop(now + 0.14);
  }

  // Warm bell fifth chord when unlocking the Argon2id vault
  playUnlock() {
    const audio = this.ensureContext();
    if (!audio) return;
    this.touchActivity();

    const { ctx, out } = audio;
    const now = ctx.currentTime;
    [523.25, 783.99].forEach((freq, idx) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();

      osc.type = 'sine';
      osc.frequency.setValueAtTime(freq, now + idx * 0.055);

      gain.gain.setValueAtTime(0.001, now + idx * 0.055);
      gain.gain.linearRampToValueAtTime(0.11 * this.volume, now + idx * 0.055 + 0.01);
      gain.gain.exponentialRampToValueAtTime(0.0008, now + idx * 0.055 + 0.25);

      osc.connect(gain);
      gain.connect(out);

      osc.start(now + idx * 0.055);
      osc.stop(now + idx * 0.055 + 0.27);
    });
  }
}

export const sound = new GatewaySoundEngine();
