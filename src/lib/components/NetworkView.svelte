<script lang="ts">
  import type { DohProvider, NetworkStatus, TunnelMode } from '../types';
  import { ipc } from '../ipc';
  import { sound } from '../audio';
  import Icon from './Icon.svelte';

  let {
    status,
    onUpdate,
  }: {
    status: NetworkStatus;
    onUpdate: (next: NetworkStatus) => void;
  } = $props();

  let customProxy = $state('');
  let torPort = $state(9050);
  let checkingIp = $state(false);

  $effect(() => {
    customProxy = status.config.customProxyUrl;
    torPort = status.config.torPort;
  });

  async function save(patch: Partial<NetworkStatus['config']>) {
    const nextCfg = { ...status.config, ...patch };
    onUpdate(await ipc.updateNetworkConfig(nextCfg));
  }

  async function setMode(mode: TunnelMode) {
    sound.playClick(1.06);
    await save({ mode, enabled: true });
  }

  async function setDoh(dohProvider: DohProvider) {
    sound.playClick();
    await save({ dohProvider });
  }

  async function runIpCheck() {
    sound.playWake();
    checkingIp = true;
    try {
      onUpdate(await ipc.checkExitIp());
    } finally {
      checkingIp = false;
    }
  }
</script>

<div class="view-wrap">
  <header class="view-head animate-enter">
    <div>
      <span class="eyebrow">Encrypted DNS, Tor & Dedicated Proxy</span>
      <h1 class="serif-title view-title">Network</h1>
      <p class="view-sub">
        Native DNS-over-HTTPS encryption with zero ISP leaks, Tor SOCKS5h routing, or personal VPN proxy tunneling.
      </p>
    </div>

    <button
      type="button"
      class="master-toggle spring-press"
      class:active={status.config.enabled}
      onclick={() => {
        sound.playToggle(!status.config.enabled);
        void save({ enabled: !status.config.enabled });
      }}
    >
      <Icon name="globe" size={14.5} />
      <span>{status.config.enabled ? 'Encrypted Relay Active' : 'OS Direct'}</span>
    </button>
  </header>

  <section class="mode-grid animate-enter" style="animation-delay: 50ms">
    <button
      type="button"
      class="bento-card mode-card spring-press"
      class:selected={status.config.mode === 'direct_doh'}
      onclick={() => setMode('direct_doh')}
    >
      <div class="mode-top">
        <Icon name="shield" size={18} />
        <span class="mode-name">Direct + Encrypted DoH</span>
      </div>
      <p class="mode-desc">
        Resolves all domains over HTTPS via Rust TLS, bypassing your ISP’s DNS. Fast with zero account required.
      </p>
    </button>

    <button
      type="button"
      class="bento-card mode-card spring-press"
      class:selected={status.config.mode === 'tor'}
      onclick={() => setMode('tor')}
    >
      <div class="mode-top">
        <Icon name="onion" size={18} />
        <span class="mode-name">Tor / Onion (SOCKS5h)</span>
      </div>
      <p class="mode-desc">
        Masks your IP via local Tor ({status.torDetected ? 'Tor detected!' : 'Tor not detected on port'}). Remote DNS resolution.
      </p>
    </button>

    <button
      type="button"
      class="bento-card mode-card spring-press"
      class:selected={status.config.mode === 'custom_proxy'}
      onclick={() => setMode('custom_proxy')}
    >
      <div class="mode-top">
        <Icon name="bolt" size={18} />
        <span class="mode-name">Custom Proxy / VPN</span>
      </div>
      <p class="mode-desc">
        Routes GATEWAY through your Mullvad SOCKS5, Proton, WireGuard, or SSH `-D` tunnel without affecting the rest of Windows.
      </p>
    </button>
  </section>

  <div class="split-grid animate-enter" style="animation-delay: 100ms">
    <section class="bento-card cfg-card">
      <h3>Routing Configuration</h3>

      {#if status.config.mode === 'direct_doh'}
        <div class="field-label">DNS-over-HTTPS Provider (Direct IP TLS)</div>
        <div class="doh-pills">
          <button
            type="button"
            class="doh-pill spring-press"
            class:active={status.config.dohProvider === 'mullvad'}
            onclick={() => setDoh('mullvad')}
          >
            Mullvad (194.242.2.2)
          </button>
          <button
            type="button"
            class="doh-pill spring-press"
            class:active={status.config.dohProvider === 'quad9'}
            onclick={() => setDoh('quad9')}
          >
            Quad9 (9.9.9.9)
          </button>
          <button
            type="button"
            class="doh-pill spring-press"
            class:active={status.config.dohProvider === 'cloudflare'}
            onclick={() => setDoh('cloudflare')}
          >
            Cloudflare (1.1.1.1)
          </button>
        </div>
      {:else if status.config.mode === 'tor'}
        <div class="field-label">Local Tor SOCKS5 Port (9050 Tor daemon · 9150 Tor Browser)</div>
        <div class="inline-form">
          <input type="number" bind:value={torPort} class="mono" min="1" max="65535" />
          <button
            type="button"
            class="primary-btn spring-press"
            onclick={() => {
              sound.playClick();
              void save({ torPort });
            }}
          >
            Apply Port
          </button>
        </div>
        <p class="hint">
          {status.torDetected
            ? 'A local Tor daemon is responding — ready for anonymous browsing.'
            : 'Start Tor (or Tor Browser in the background) on this PC to enable Onion routing.'}
        </p>
      {:else}
        <div class="field-label">SOCKS5 or HTTP Proxy URL (e.g. socks5://10.64.0.1:1080)</div>
        <div class="inline-form">
          <input
            type="text"
            bind:value={customProxy}
            oninput={() => sound.playKeytick()}
            placeholder="socks5://127.0.0.1:1080 or http://user:pass@host:8080"
            class="mono"
          />
          <button
            type="button"
            class="primary-btn spring-press"
            onclick={() => {
              sound.playClick();
              void save({ customProxyUrl: customProxy });
            }}
          >
            Connect
          </button>
        </div>
      {/if}

      <label class="webrtc-row">
        <input
          type="checkbox"
          checked={status.config.blockWebRtcLeak}
          onchange={(e) => {
            const val = (e.currentTarget as HTMLInputElement).checked;
            sound.playToggle(val);
            void save({ blockWebRtcLeak: val });
          }}
        />
        <span>Block local IP address leaks via WebRTC (`iceTransportPolicy: relay`)</span>
      </label>
    </section>

    <section class="bento-card cfg-card">
      <h3>Live Exit IP Audit</h3>
      <p class="hint">
        Checks your public IP as seen by the internet through GATEWAY’s active relay pipeline.
      </p>

      <div class="ip-box">
        <div>
          <span class="ip-label">Detected Public IP</span>
          <div class="ip-val mono">
            {status.lastExitIp ?? 'Not checked'}
            {#if status.lastExitCountry}
              <span class="country-tag">{status.lastExitCountry}</span>
            {/if}
          </div>
        </div>

        <button type="button" class="primary-btn spring-press" onclick={runIpCheck} disabled={checkingIp}>
          {checkingIp ? 'Probing TLS…' : 'Check My IP'}
        </button>
      </div>

      {#if status.lastCheckError}
        <div class="err-box">{status.lastCheckError}</div>
      {/if}

      <div class="stats-mini mono">
        <span>Encrypted DoH queries: {status.dohQueriesHandled}</span>
        <span>Relayed connections: {status.proxiedConnections}</span>
      </div>
    </section>
  </div>
</div>

<style>
  .view-wrap {
    height: 100%;
    padding: 34px clamp(32px, 6vw, 88px) 48px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 24px;
  }

  .view-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 16px;
    padding-bottom: 8px;
  }

  .eyebrow {
    font-size: 12.5px;
    color: var(--text-muted);
    font-weight: 500;
  }

  .view-title {
    font-size: clamp(2.6rem, 5vw, 4.2rem);
    letter-spacing: -0.052em;
    line-height: 0.9;
    margin: 6px 0 10px;
  }

  .view-sub {
    color: var(--text-secondary);
    font-size: 13.5px;
  }

  .master-toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 9px 18px;
    border-radius: 999px;
    background: var(--bg-surface);
    font-weight: 600;
    font-size: 12.5px;
  }

  .master-toggle.active {
    background: var(--text-primary);
    color: var(--ink-inverse);
  }

  .mode-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }

  .mode-card {
    padding: 16px;
    text-align: left;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .mode-card.selected {
    border-color: var(--border-active);
    background: var(--accent-soft);
  }

  .mode-top {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--accent-text);
  }

  .mode-name {
    font-weight: 600;
    color: var(--text-primary);
    font-size: 13.5px;
  }

  .mode-desc {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .split-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
  }

  .cfg-card {
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 13px;
  }

  .cfg-card h3 {
    font-size: 14px;
  }

  .field-label {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .doh-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .doh-pill {
    padding: 8px 15px;
    border-radius: 999px;
    background: var(--bg-panel);
    font-size: 12px;
    font-weight: 500;
  }

  .doh-pill.active {
    background: var(--text-primary);
    color: var(--ink-inverse);
    font-weight: 600;
  }

  .inline-form {
    display: flex;
    gap: 8px;
  }

  .inline-form input {
    flex: 1;
    padding: 10px 14px;
    border-radius: 999px;
    background: var(--bg-panel);
    border: 1px solid var(--border-dry);
    outline: none;
    font-size: 12.5px;
  }

  .inline-form input:focus {
    border-color: var(--accent);
  }

  .primary-btn {
    padding: 10px 18px;
    border-radius: 999px;
    background: var(--text-primary);
    color: var(--ink-inverse);
    font-weight: 600;
    font-size: 12.5px;
    white-space: nowrap;
  }

  .primary-btn:hover:not(:disabled) {
    background: var(--accent);
    color: var(--accent-on);
  }

  .webrtc-row {
    display: flex;
    align-items: center;
    gap: 9px;
    font-size: 12px;
    color: var(--text-secondary);
    margin-top: auto;
  }

  .hint {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .ip-box {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 13px 15px;
    border-radius: 11px;
    background: var(--bg-surface);
    border: 1px solid var(--border-hairline);
  }

  .ip-label {
    font-size: 11px;
    color: var(--text-muted);
  }

  .ip-val {
    font-size: 16px;
    font-weight: 600;
    color: var(--text-primary);
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .country-tag {
    font-size: 11px;
    padding: 2px 7px;
    border-radius: 6px;
    background: var(--sage-soft);
    color: var(--sage);
  }

  .err-box {
    padding: 9px 12px;
    border-radius: 9px;
    background: var(--danger-soft);
    border: 1px solid rgba(255, 59, 48, 0.35);
    color: var(--danger);
    font-size: 12px;
  }

  .stats-mini {
    display: flex;
    justify-content: space-between;
    font-size: 11.5px;
    color: var(--text-muted);
    margin-top: auto;
  }
</style>
