<script lang="ts">
  import type { AdBlockStats } from '../types';
  import { ipc } from '../ipc';
  import { sound } from '../audio';
  import Icon from './Icon.svelte';

  let {
    stats,
    onUpdate,
  }: {
    stats: AdBlockStats;
    onUpdate: (next: AdBlockStats) => void;
  } = $props();

  let updatingLists = $state(false);
  let updateMsg = $state<string | null>(null);

  const formattedUpdated = $derived.by(() => {
    if (!stats.lastUpdatedTs) return 'Listes natives embarquées';
    const d = new Date(stats.lastUpdatedTs * 1000);
    return `EasyList + Peter Lowe · ${d.toLocaleDateString('fr-FR')}`;
  });

  async function toggleField(
    field: 'enabled' | 'cosmeticEnabled' | 'stripTrackingParams' | 'fingerprintShield',
  ) {
    const next = {
      enabled: field === 'enabled' ? !stats.enabled : stats.enabled,
      cosmeticEnabled: field === 'cosmeticEnabled' ? !stats.cosmeticEnabled : stats.cosmeticEnabled,
      stripTrackingParams:
        field === 'stripTrackingParams' ? !stats.stripTrackingParams : stats.stripTrackingParams,
      fingerprintShield:
        field === 'fingerprintShield' ? !stats.fingerprintShield : stats.fingerprintShield,
    };
    sound.playToggle(next[field]);
    onUpdate(await ipc.updateAdblockSettings(next));
  }

  async function refreshFilterLists() {
    if (updatingLists) return;
    updatingLists = true;
    updateMsg = null;
    sound.playWake();
    try {
      const next = await ipc.updateAdblockLists();
      onUpdate(next);
      sound.playToggle(true);
      updateMsg = `${next.rulesLoaded.toLocaleString('fr-FR')} règles actives chargées localement.`;
    } catch (err) {
      updateMsg = String(err);
    } finally {
      updatingLists = false;
    }
  }

  async function clearLogs() {
    sound.playClick();
    onUpdate(await ipc.clearAdblockLogs());
  }
</script>

<div class="view-wrap">
  <header class="view-head animate-enter">
    <div>
      <span class="eyebrow">Extension intégrée · Moteur Rust `adblock-rust` + Scriptlets All-Frames</span>
      <h1 class="serif-title view-title">Bouclier & Anti-Tracker</h1>
      <p class="view-sub">
        Interception multi-cadres (iframes, workers, XHR/fetch), blocage au niveau du relais DNS/TLS et nettoyage vidéo YouTube & annonces sponsorisées.
      </p>
    </div>

    <div class="head-actions">
      <button
        type="button"
        class="update-btn spring-press"
        disabled={updatingLists}
        onclick={refreshFilterLists}
      >
        <Icon name="reload" size={14} />
        <span>{updatingLists ? 'Téléchargement sécurisé…' : 'Télécharger EasyList + EasyPrivacy'}</span>
      </button>

      <button
        type="button"
        class="master-toggle spring-press"
        class:active={stats.enabled}
        onclick={() => toggleField('enabled')}
      >
        <Icon name={stats.enabled ? 'shield' : 'shield-off'} size={16} />
        <span>{stats.enabled ? 'Bouclier actif' : 'Bouclier en pause'}</span>
      </button>
    </div>
  </header>

  {#if updateMsg}
    <div class="bento-card status-banner animate-enter">
      <span>{updateMsg}</span>
    </div>
  {/if}

  <section class="toggles-grid animate-enter" style="animation-delay: 50ms">
    <button
      type="button"
      class="bento-card toggle-card spring-press"
      onclick={() => toggleField('cosmeticEnabled')}
    >
      <div class="tc-top">
        <span class="tc-title">Cosmétique & YouTube Ad-Skip</span>
        <span class="pill-switch" class:on={stats.cosmeticEnabled}><span class="knob"></span></span>
      </div>
      <p class="tc-desc">Supprime les pubs YouTube (`adPlacements`), bannières DOM et annonces sponsorisées.</p>
    </button>

    <button
      type="button"
      class="bento-card toggle-card spring-press"
      onclick={() => toggleField('stripTrackingParams')}
    >
      <div class="tc-top">
        <span class="tc-title">Nettoyage paramètres URL</span>
        <span class="pill-switch" class:on={stats.stripTrackingParams}><span class="knob"></span></span>
      </div>
      <p class="tc-desc">Retire automatiquement `utm_*`, `fbclid`, `gclid`, `igshid`, `ttclid`, etc.</p>
    </button>

    <button
      type="button"
      class="bento-card toggle-card spring-press"
      onclick={() => toggleField('fingerprintShield')}
    >
      <div class="tc-top">
        <span class="tc-title">Bouclier d’empreinte</span>
        <span class="pill-switch" class:on={stats.fingerprintShield}><span class="knob"></span></span>
      </div>
      <p class="tc-desc">Active GPC/DNT, bloque `sendBeacon` et normalise l’empreinte matérielle.</p>
    </button>
  </section>

  <section class="bento-card log-card animate-enter" style="animation-delay: 100ms">
    <div class="log-head">
      <div>
        <strong>Journal des requêtes bloquées ({stats.totalBlocked} au total)</strong>
        <span class="muted-meta">
          · {stats.rulesLoaded.toLocaleString('fr-FR')} règles · {formattedUpdated}
        </span>
      </div>
      <button type="button" class="clear-btn spring-press" onclick={clearLogs}>
        Vider le journal
      </button>
    </div>

    {#if stats.recentBlocked.length === 0}
      <div class="empty-state">
        Aucune requête publicitaire bloquée pour le moment. Ouvrez un site ou cliquez sur « Télécharger EasyList + EasyPrivacy » pour enrichir à ~70 000+ règles locales.
      </div>
    {:else}
      <div class="log-list">
        {#each stats.recentBlocked as item (item.id)}
          <div class="log-row">
            <span class="res-badge mono">{item.resourceType}</span>
            <span class="log-domain">{item.domain}</span>
            <span class="log-rule mono">{item.rule}</span>
          </div>
        {/each}
      </div>
    {/if}
  </section>
</div>

<style>
  .view-wrap {
    height: 100%;
    padding: 26px 32px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  .view-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 16px;
    flex-wrap: wrap;
  }

  .head-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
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
    max-width: 650px;
  }

  .update-btn,
  .master-toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 9px 15px;
    border-radius: 999px;
    background: var(--glass-pill);
    border: 1px solid var(--border-hairline);
    font-weight: 600;
    font-size: 12.5px;
  }

  .update-btn:hover:not(:disabled) {
    border-color: var(--border-active);
    color: var(--accent-text);
  }

  .update-btn:disabled {
    opacity: 0.6;
    cursor: wait;
  }

  .master-toggle.active {
    background: var(--accent-soft);
    border-color: var(--border-active);
    color: var(--accent-text);
  }

  .status-banner {
    padding: 10px 14px;
    font-size: 12.5px;
    color: var(--accent-text);
    background: var(--accent-soft);
    border-color: var(--border-active);
  }

  .toggles-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }

  .toggle-card {
    padding: 16px;
    text-align: left;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .tc-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
  }

  .tc-title {
    font-weight: 600;
    font-size: 13px;
  }

  .tc-desc {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .pill-switch {
    width: 36px;
    height: 20px;
    border-radius: 999px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
    padding: 1px;
    display: inline-flex;
    align-items: center;
    transition: background-color 0.24s var(--spring-fluid);
    flex-shrink: 0;
  }

  .pill-switch.on {
    background: var(--accent-deep);
    border-color: transparent;
  }

  .knob {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.2);
    transition: transform 0.34s var(--spring-slime);
  }

  .pill-switch.on .knob {
    transform: translateX(16px);
  }

  .log-card {
    flex: 1;
    min-height: 220px;
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .log-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 13px;
    gap: 12px;
    flex-wrap: wrap;
  }

  .muted-meta {
    color: var(--text-muted);
    font-size: 12px;
  }

  .clear-btn {
    padding: 5px 11px;
    border-radius: 999px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
    font-size: 11.5px;
    color: var(--text-secondary);
  }

  .empty-state {
    margin: auto;
    color: var(--text-muted);
    font-size: 12.5px;
    text-align: center;
    max-width: 440px;
  }

  .log-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
    padding-right: 4px;
  }

  .log-row {
    display: grid;
    grid-template-columns: 92px 1fr auto;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 9px;
    background: var(--bg-surface);
    border: 1px solid var(--border-hairline);
    font-size: 12px;
  }

  .res-badge {
    font-size: 10.5px;
    padding: 2px 7px;
    border-radius: 6px;
    background: var(--accent-soft);
    color: var(--accent-text);
    text-align: center;
  }

  .log-domain {
    font-weight: 500;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .log-rule {
    font-size: 11px;
    color: var(--text-muted);
    max-width: 240px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
