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
    if (!stats.lastUpdatedTs) return 'Built-in native filter lists';
    const d = new Date(stats.lastUpdatedTs * 1000);
    return `EasyList + Peter Lowe · ${d.toLocaleDateString('en-US')}`;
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
      updateMsg = `${next.rulesLoaded.toLocaleString('en-US')} active rules loaded locally.`;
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
      <span class="eyebrow">Network Protection & Built-in Scriptlets</span>
      <h1 class="serif-title view-title">Web Shield</h1>
      <p class="view-sub">
        All-frame tracker interception without external extensions, tracking parameter stripping, and YouTube ad skipping.
      </p>
    </div>

    <div class="head-actions">
      <button
        type="button"
        class="update-btn spring-press"
        disabled={updatingLists}
        onclick={refreshFilterLists}
      >
        <span>{updatingLists ? 'Updating…' : 'Update Filter Lists ↗'}</span>
      </button>

      <button
        type="button"
        class="master-toggle spring-press"
        class:active={stats.enabled}
        onclick={() => toggleField('enabled')}
      >
        <Icon name={stats.enabled ? 'shield' : 'shield-off'} size={14.5} />
        <span>{stats.enabled ? 'Active' : 'Paused'}</span>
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
        <span class="tc-title">Cosmetic & YouTube Ad-Skip</span>
        <span class="pill-switch" class:on={stats.cosmeticEnabled}><span class="knob"></span></span>
      </div>
      <p class="tc-desc">Strips YouTube video ads (`adPlacements`), DOM banners, and sponsored slots.</p>
    </button>

    <button
      type="button"
      class="bento-card toggle-card spring-press"
      onclick={() => toggleField('stripTrackingParams')}
    >
      <div class="tc-top">
        <span class="tc-title">URL Tracking Parameter Stripper</span>
        <span class="pill-switch" class:on={stats.stripTrackingParams}><span class="knob"></span></span>
      </div>
      <p class="tc-desc">Automatically removes `utm_*`, `fbclid`, `gclid`, `igshid`, `ttclid`, and more.</p>
    </button>

    <button
      type="button"
      class="bento-card toggle-card spring-press"
      onclick={() => toggleField('fingerprintShield')}
    >
      <div class="tc-top">
        <span class="tc-title">Fingerprint Shield</span>
        <span class="pill-switch" class:on={stats.fingerprintShield}><span class="knob"></span></span>
      </div>
      <p class="tc-desc">Enables GPC/DNT, blocks `sendBeacon`, and normalizes hardware entropy.</p>
    </button>
  </section>

  <section class="bento-card log-card animate-enter" style="animation-delay: 100ms">
    <div class="log-head">
      <div>
        <strong>Blocked Requests Log ({stats.totalBlocked} total)</strong>
        <span class="muted-meta">
          · {stats.rulesLoaded.toLocaleString('en-US')} rules · {formattedUpdated}
        </span>
      </div>
      <button type="button" class="clear-btn spring-press" onclick={clearLogs}>
        Clear Log
      </button>
    </div>

    {#if stats.recentBlocked.length === 0}
      <div class="empty-state">
        No ad or tracker requests blocked yet. Browse any site or click “Update Filter Lists” to load ~70,000+ community rules locally.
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
    flex-wrap: wrap;
    padding-bottom: 8px;
  }

  .head-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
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
    max-width: 620px;
  }

  .update-btn,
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

  .update-btn:hover:not(:disabled) {
    background: var(--text-primary);
    color: var(--ink-inverse);
  }

  .update-btn:disabled {
    opacity: 0.6;
    cursor: wait;
  }

  .master-toggle.active {
    background: var(--text-primary);
    color: var(--ink-inverse);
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
    width: 38px;
    height: 22px;
    border-radius: 999px;
    background: var(--bg-input);
    padding: 2px;
    display: inline-flex;
    align-items: center;
    transition: background-color 0.25s ease;
    flex-shrink: 0;
  }

  .pill-switch.on {
    background: var(--accent);
  }

  .knob {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #ffffff;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.18);
    transition: transform 0.32s var(--spring-slime);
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
    padding: 7px 10px;
    border-radius: 2px;
    background: var(--bg-paper);
    border: 1px solid var(--border-dry);
    font-size: 12px;
  }

  .res-badge {
    font-size: 10px;
    padding: 2px 7px;
    border-radius: 2px;
    border: 1px solid var(--accent);
    background: var(--accent-soft);
    color: var(--accent-text);
    text-align: center;
    text-transform: uppercase;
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
