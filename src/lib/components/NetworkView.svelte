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
      <span class="eyebrow">Relais Rust local 127.0.0.1:{status.relayPort} · Zero fuite DNS</span>
      <h1 class="serif-title view-title">Tunnel Réseau, DoH & VPN</h1>
      <p class="view-sub">
        Chiffrement DNS natif (DoH), routage oignon Tor SOCKS5h ou branchement sur votre proxy/VPN WireGuard.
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
      <Icon name="globe" size={15} />
      <span>{status.config.enabled ? 'Relais chiffré actif' : 'Mode direct OS'}</span>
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
        <span class="mode-name">Direct + DoH chiffré</span>
      </div>
      <p class="mode-desc">
        Résout tous les domaines en HTTPS via Rust TLS sans passer par le DNS de votre FAI. Rapide et zéro compte requis.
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
        <span class="mode-name">Tor / Oignon (SOCKS5h)</span>
      </div>
      <p class="mode-desc">
        Masque votre IP gratuitement via Tor local ({status.torDetected ? 'Tor détecté !' : 'Tor non détecté sur le port'}). DNS résolus à distance.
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
        <span class="mode-name">Proxy / VPN Personnel</span>
      </div>
      <p class="mode-desc">
        Route GATEWAY dans votre tunnel Mullvad SOCKS5, Proton, WireGuard ou SSH `-D` sans affecter le reste de Windows.
      </p>
    </button>
  </section>

  <div class="split-grid animate-enter" style="animation-delay: 100ms">
    <section class="bento-card cfg-card">
      <h3>Configuration du routage</h3>

      {#if status.config.mode === 'direct_doh'}
        <div class="field-label">Fournisseur DNS-over-HTTPS (TLS direct par IP)</div>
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
        <div class="field-label">Port SOCKS5 Tor local (9050 service Tor · 9150 Tor Browser)</div>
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
            Appliquer le port
          </button>
        </div>
        <p class="hint">
          {status.torDetected
            ? 'Un service Tor local répond déjà — vous pouvez naviguer anonymement.'
            : 'Lancez Tor (ou Tor Browser en arrière-plan) sur ce PC pour activer le circuit Oignon.'}
        </p>
      {:else}
        <div class="field-label">Adresse Proxy SOCKS5 ou HTTP (ex: socks5://10.64.0.1:1080)</div>
        <div class="inline-form">
          <input
            type="text"
            bind:value={customProxy}
            oninput={() => sound.playKeytick()}
            placeholder="socks5://127.0.0.1:1080 ou http://user:pass@host:8080"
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
            Connecter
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
        <span>Bloquer les fuites d’adresse IP locale via WebRTC (`iceTransportPolicy: relay`)</span>
      </label>
    </section>

    <section class="bento-card cfg-card">
      <h3>Audit d’IP de sortie en direct</h3>
      <p class="hint">
        Vérifie l’IP publique vue par Internet en traversant exactement le pipeline actif de GATEWAY.
      </p>

      <div class="ip-box">
        <div>
          <span class="ip-label">IP publique détectée</span>
          <div class="ip-val mono">
            {status.lastExitIp ?? 'Non vérifiée'}
            {#if status.lastExitCountry}
              <span class="country-tag">{status.lastExitCountry}</span>
            {/if}
          </div>
        </div>

        <button type="button" class="primary-btn spring-press" onclick={runIpCheck} disabled={checkingIp}>
          {checkingIp ? 'Sondage TLS…' : 'Vérifier mon IP'}
        </button>
      </div>

      {#if status.lastCheckError}
        <div class="err-box">{status.lastCheckError}</div>
      {/if}

      <div class="stats-mini mono">
        <span>Requêtes DoH chiffrées : {status.dohQueriesHandled}</span>
        <span>Connexions relayées : {status.proxiedConnections}</span>
      </div>
    </section>
  </div>
</div>

<style>
  .view-wrap {
    height: 100%;
    padding: 26px 32px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .view-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 16px;
  }

  .eyebrow {
    font-size: 11.5px;
    color: var(--accent-text);
    font-weight: 500;
  }

  .view-title {
    font-size: 26px;
    margin: 4px 0;
  }

  .view-sub {
    color: var(--text-secondary);
    font-size: 13px;
  }

  .master-toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 9px 15px;
    border-radius: 999px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
    font-weight: 600;
    font-size: 12px;
  }

  .master-toggle.active {
    background: var(--accent-soft);
    border-color: var(--border-active);
    color: var(--accent-text);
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
    padding: 8px 12px;
    border-radius: 10px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
    font-size: 12px;
  }

  .doh-pill.active {
    background: var(--accent-soft);
    border-color: var(--border-active);
    color: var(--accent-text);
  }

  .inline-form {
    display: flex;
    gap: 8px;
  }

  .inline-form input {
    flex: 1;
    padding: 9px 12px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-hairline);
    outline: none;
    font-size: 12.5px;
  }

  .inline-form input:focus {
    border-color: var(--border-active);
  }

  .primary-btn {
    padding: 9px 15px;
    border-radius: 10px;
    background: linear-gradient(135deg, var(--accent-bright), var(--accent-deep));
    color: #fff;
    font-weight: 600;
    font-size: 12px;
    white-space: nowrap;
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
