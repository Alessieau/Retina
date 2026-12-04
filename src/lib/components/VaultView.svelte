<script lang="ts">
  import type { VaultEntryMeta, VaultStatus } from '../types';
  import { ipc } from '../ipc';
  import { sound } from '../audio';
  import Icon from './Icon.svelte';

  let {
    status,
    activeWebTabId,
    activeWebUrl,
    onStatusChange,
  }: {
    status: VaultStatus;
    activeWebTabId: string | null;
    activeWebUrl: string | null;
    onStatusChange: (next: VaultStatus) => void;
  } = $props();

  let masterPass = $state('');
  let confirmPass = $state('');
  let errorMsg = $state<string | null>(null);
  let infoMsg = $state<string | null>(null);
  let busy = $state(false);

  let entries = $state<VaultEntryMeta[]>([]);
  let search = $state('');
  let revealedMap = $state<Record<string, string>>({});

  // New/Edit entry form
  let showEditor = $state(false);
  let formTitle = $state('');
  let formDomain = $state('');
  let formUser = $state('');
  let formPass = $state('');
  let formNotes = $state('');

  // Generator controls
  let genLen = $state(22);
  let genSymbols = $state(true);

  const filteredEntries = $derived.by(() => {
    const q = search.trim().toLowerCase();
    if (!q) return entries;
    return entries.filter(
      (e) =>
        e.title.toLowerCase().includes(q) ||
        e.domain.toLowerCase().includes(q) ||
        e.username.toLowerCase().includes(q),
    );
  });

  $effect(() => {
    if (status.unlocked) {
      void refreshEntries();
    } else {
      entries = [];
      revealedMap = {};
    }
  });

  async function refreshEntries() {
    try {
      entries = await ipc.listVaultEntries();
    } catch {
      entries = [];
    }
  }

  async function toggleExtension() {
    const next = await ipc.setVaultEnabled(!status.enabled);
    sound.playToggle(next.enabled);
    onStatusChange(next);
  }

  async function handleInit(e: SubmitEvent) {
    e.preventDefault();
    errorMsg = null;
    if (masterPass !== confirmPass) {
      errorMsg = 'Les deux mots de passe maîtres ne correspondent pas.';
      return;
    }
    busy = true;
    try {
      const next = await ipc.initVault(masterPass);
      masterPass = '';
      confirmPass = '';
      sound.playUnlock();
      onStatusChange(next);
    } catch (err) {
      errorMsg = String(err);
    } finally {
      busy = false;
    }
  }

  async function handleUnlock(e: SubmitEvent) {
    e.preventDefault();
    errorMsg = null;
    busy = true;
    try {
      const next = await ipc.unlockVault(masterPass);
      masterPass = '';
      sound.playUnlock();
      onStatusChange(next);
    } catch (err) {
      errorMsg = String(err);
    } finally {
      busy = false;
    }
  }

  async function handleLock() {
    sound.playToggle(false);
    revealedMap = {};
    onStatusChange(await ipc.lockVault());
  }

  async function handleGenerateIntoForm() {
    sound.playClick(1.15);
    formPass = await ipc.generateStrongPassword(genLen, genSymbols);
  }

  function openNewEntry() {
    sound.playClick();
    let defaultHost = '';
    if (activeWebUrl) {
      try {
        defaultHost = new URL(activeWebUrl).hostname;
      } catch {
        defaultHost = '';
      }
    }
    formTitle = defaultHost ? defaultHost.replace(/^www\./, '') : '';
    formDomain = defaultHost;
    formUser = '';
    formPass = '';
    formNotes = '';
    showEditor = true;
    void handleGenerateIntoForm();
  }

  async function handleSaveEntry(e: SubmitEvent) {
    e.preventDefault();
    if (!formTitle.trim() || !formPass) return;
    errorMsg = null;
    try {
      await ipc.saveVaultEntry({
        title: formTitle,
        domain: formDomain,
        username: formUser,
        password: formPass,
        notes: formNotes,
      });
      formPass = '';
      showEditor = false;
      sound.playWake();
      await refreshEntries();
      onStatusChange(await ipc.getVaultStatus());
    } catch (err) {
      errorMsg = String(err);
    }
  }

  async function toggleReveal(id: string) {
    sound.playClick();
    if (revealedMap[id]) {
      const copy = { ...revealedMap };
      delete copy[id];
      revealedMap = copy;
      return;
    }
    try {
      const sec = await ipc.revealVaultEntry(id);
      revealedMap = { ...revealedMap, [id]: sec.password };
    } catch (err) {
      errorMsg = String(err);
    }
  }

  async function copyPassword(id: string) {
    try {
      const sec = await ipc.revealVaultEntry(id);
      await ipc.copySecretWithAutoClear(sec.password, status.clipboardClearSeconds);
      sound.playClick(1.2);
      infoMsg = `Mot de passe copié — effacement auto du presse-papier dans ${status.clipboardClearSeconds}s.`;
      setTimeout(() => (infoMsg = null), 3600);
    } catch (err) {
      errorMsg = String(err);
    }
  }

  async function autofillActive(id: string) {
    if (!activeWebTabId) return;
    try {
      const sec = await ipc.revealVaultEntry(id);
      await ipc.autofillInTab(activeWebTabId, sec.username, sec.password);
      sound.playUnlock();
      infoMsg = 'Identifiants injectés dans le formulaire de l’onglet actif.';
      setTimeout(() => (infoMsg = null), 3000);
    } catch (err) {
      errorMsg = String(err);
    }
  }

  async function deleteEntry(id: string) {
    sound.playClick(0.85);
    const next = await ipc.deleteVaultEntry(id);
    onStatusChange(next);
    await refreshEntries();
  }
</script>

<div class="view-wrap">
  <header class="view-head animate-enter">
    <div>
      <span class="eyebrow">{status.kdfLabel} · {status.cipherLabel}</span>
      <h1 class="serif-title view-title">Coffre-fort Blindé</h1>
      <p class="view-sub">
        Stockage 100 % local zero-knowledge, verrouillage auto ({status.autoLockSeconds}s) et effacement mémoire `zeroize`.
      </p>
    </div>

    <div class="head-actions">
      {#if status.unlocked}
        <button type="button" class="pill-btn spring-press" onclick={handleLock}>
          <Icon name="lock" size={14} /> Verrouiller
        </button>
      {/if}
      <button
        type="button"
        class="master-toggle spring-press"
        class:active={status.enabled}
        onclick={toggleExtension}
      >
        <Icon name="key" size={15} />
        <span>{status.enabled ? 'Extension active' : 'Désactivée'}</span>
      </button>
    </div>
  </header>

  {#if errorMsg}
    <div class="banner error">{errorMsg}</div>
  {/if}
  {#if infoMsg}
    <div class="banner ok">{infoMsg}</div>
  {/if}

  {#if !status.enabled}
    <div class="bento-card center-card animate-enter">
      <Icon name="lock" size={28} />
      <h3>Extension Coffre-fort désactivée</h3>
      <p>Les clés restent chiffrées sur disque et aucune donnée n’est chargée en mémoire.</p>
      <button type="button" class="primary-btn spring-press" onclick={toggleExtension}>
        Réactiver le coffre
      </button>
    </div>
  {:else if !status.initialized}
    <form class="bento-card auth-card animate-enter" onsubmit={handleInit}>
      <div class="auth-badge">Première configuration · Zero-Knowledge</div>
      <h2 class="serif-title">Créer votre mot de passe maître</h2>
      <p class="auth-desc">
        Il ne quitte jamais votre appareil et dérive votre clé 256 bits via Argon2id. S’il est perdu, le coffre est irrécupérable.
      </p>
      <input
        type="password"
        bind:value={masterPass}
        oninput={() => sound.playKeytick()}
        placeholder="Mot de passe maître (8+ caractères)"
        required
      />
      <input
        type="password"
        bind:value={confirmPass}
        oninput={() => sound.playKeytick()}
        placeholder="Confirmer le mot de passe maître"
        required
      />
      <button type="submit" class="primary-btn spring-press" disabled={busy}>
        {busy ? 'Dérivation Argon2id en cours…' : 'Initialiser et sceller le coffre'}
      </button>
    </form>
  {:else if !status.unlocked}
    <form class="bento-card auth-card animate-enter" onsubmit={handleUnlock}>
      <div class="auth-badge">Coffre scellé · {status.entryCount} secret(s)</div>
      <h2 class="serif-title">Déverrouiller GATEWAY Vault</h2>
      <p class="auth-desc">
        Déchiffrement authentifié XChaCha20-Poly1305 uniquement en RAM volatile.
      </p>
      <input
        type="password"
        bind:value={masterPass}
        oninput={() => sound.playKeytick()}
        placeholder="Entrez votre mot de passe maître"
        required
      />
      <button type="submit" class="primary-btn spring-press" disabled={busy}>
        {busy ? 'Déchiffrement…' : 'Déverrouiller'}
      </button>
    </form>
  {:else}
    <div class="vault-toolbar animate-enter">
      <div class="search-box">
        <Icon name="search" size={14} />
        <input
          type="text"
          bind:value={search}
          oninput={() => sound.playKeytick()}
          placeholder="Filtrer par site ou identifiant…"
        />
      </div>

      <button type="button" class="primary-btn spring-press" onclick={openNewEntry}>
        <Icon name="plus" size={14} /> Nouvel identifiant
      </button>
    </div>

    {#if showEditor}
      <form class="bento-card editor-card animate-enter" onsubmit={handleSaveEntry}>
        <div class="editor-grid">
          <input type="text" bind:value={formTitle} placeholder="Nom du service (ex: Proton)" required />
          <input type="text" bind:value={formDomain} placeholder="Domaine (ex: account.proton.me)" />
          <input type="text" bind:value={formUser} placeholder="Email / Identifiant" />
          <div class="pass-gen-row">
            <input type="text" bind:value={formPass} placeholder="Mot de passe" required class="mono" />
            <button type="button" class="pill-btn spring-press" onclick={handleGenerateIntoForm} title="Générer">
              <Icon name="sparkles" size={14} /> Générer ({genLen})
            </button>
          </div>
        </div>
        <div class="gen-controls">
          <label>Longueur ({genLen}) <input type="range" min="12" max="40" bind:value={genLen} /></label>
          <label class="chk"><input type="checkbox" bind:checked={genSymbols} /> Symboles spéciaux</label>
          <div class="editor-btns">
            <button type="button" class="pill-btn spring-press" onclick={() => (showEditor = false)}>
              Annuler
            </button>
            <button type="submit" class="primary-btn spring-press">Enregistrer & Chiffrer</button>
          </div>
        </div>
      </form>
    {/if}

    <div class="entries-list animate-enter" style="animation-delay: 80ms">
      {#if filteredEntries.length === 0}
        <div class="bento-card empty-vault">
          Aucun identifiant enregistré. Cliquez sur « Nouvel identifiant » pour en chiffrer un localement.
        </div>
      {:else}
        {#each filteredEntries as item (item.id)}
          <div class="bento-card entry-row">
            <div class="entry-avatar">{(item.title[0] || '?').toUpperCase()}</div>
            <div class="entry-meta">
              <div class="entry-title">
                <span>{item.title}</span>
                {#if item.domain}
                  <span class="domain-chip mono">{item.domain}</span>
                {/if}
              </div>
              <div class="entry-sub">
                <span>{item.username || 'Sans identifiant'}</span>
                <span class="strength-bars" title="Force {item.strengthScore}/4">
                  {#each [1, 2, 3, 4] as bar}
                    <i class:filled={item.strengthScore >= bar}></i>
                  {/each}
                </span>
              </div>
              {#if revealedMap[item.id]}
                <div class="revealed-pass mono">{revealedMap[item.id]}</div>
              {/if}
            </div>

            <div class="entry-actions">
              {#if activeWebTabId}
                <button
                  type="button"
                  class="icon-action spring-press"
                  title="Remplir dans l'onglet actif"
                  onclick={() => autofillActive(item.id)}
                >
                  <Icon name="bolt" size={14} />
                </button>
              {/if}
              <button
                type="button"
                class="icon-action spring-press"
                title="Révéler / Masquer"
                onclick={() => toggleReveal(item.id)}
              >
                <Icon name={revealedMap[item.id] ? 'eye-off' : 'eye'} size={14} />
              </button>
              <button
                type="button"
                class="icon-action spring-press"
                title="Copier (effacement auto)"
                onclick={() => copyPassword(item.id)}
              >
                <Icon name="copy" size={14} />
              </button>
              <button
                type="button"
                class="icon-action danger spring-press"
                title="Supprimer"
                onclick={() => deleteEntry(item.id)}
              >
                <Icon name="trash" size={14} />
              </button>
            </div>
          </div>
        {/each}
      {/if}
    </div>
  {/if}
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
  }

  .eyebrow {
    font-size: 11.5px;
    color: var(--sage);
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

  .head-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .master-toggle {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 8px 15px;
    border-radius: 999px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
    font-weight: 600;
    font-size: 12px;
  }

  .master-toggle.active {
    background: var(--sage-soft);
    border-color: rgba(52, 199, 89, 0.45);
    color: var(--sage);
  }

  .banner {
    padding: 10px 14px;
    border-radius: 10px;
    font-size: 12.5px;
  }
  .banner.error {
    background: var(--danger-soft);
    border: 1px solid rgba(255, 59, 48, 0.35);
    color: var(--danger);
  }
  .banner.ok {
    background: var(--sage-soft);
    border: 1px solid rgba(52, 199, 89, 0.35);
    color: var(--sage);
  }

  .center-card,
  .auth-card {
    margin: auto;
    width: 100%;
    max-width: 440px;
    padding: 28px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    align-items: stretch;
  }

  .center-card {
    align-items: center;
    text-align: center;
  }

  .auth-badge {
    font-size: 11px;
    color: var(--accent-text);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }

  .auth-desc {
    font-size: 12.5px;
    color: var(--text-secondary);
  }

  .auth-card input,
  .editor-grid input {
    padding: 10px 13px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-hairline);
    outline: none;
    font-size: 13px;
  }

  .auth-card input:focus,
  .editor-grid input:focus {
    border-color: var(--border-active);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }

  .primary-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 10px 16px;
    border-radius: 10px;
    background: linear-gradient(135deg, var(--accent-bright), var(--accent-deep));
    color: #fff;
    font-weight: 600;
    font-size: 12.5px;
  }

  .pill-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 13px;
    border-radius: 10px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
    font-size: 12px;
  }

  .vault-toolbar {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }

  .search-box {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 13px;
    border-radius: 10px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
    color: var(--text-muted);
  }

  .search-box input {
    flex: 1;
    background: transparent;
    border: none;
    outline: none;
    padding: 9px 0;
    font-size: 13px;
  }

  .editor-card {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .editor-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }

  .pass-gen-row {
    display: flex;
    gap: 8px;
  }
  .pass-gen-row input {
    flex: 1;
    min-width: 0;
  }

  .gen-controls {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .chk {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .editor-btns {
    display: flex;
    gap: 8px;
  }

  .entries-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .empty-vault {
    padding: 28px;
    text-align: center;
    color: var(--text-muted);
  }

  .entry-row {
    padding: 12px 15px;
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .entry-avatar {
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: var(--accent-soft);
    color: var(--accent-text);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    flex-shrink: 0;
  }

  .entry-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .entry-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 600;
  }

  .domain-chip {
    font-size: 11px;
    padding: 2px 7px;
    border-radius: 6px;
    background: var(--bg-input);
    color: var(--text-secondary);
  }

  .entry-sub {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 12px;
    color: var(--text-secondary);
  }

  .strength-bars {
    display: inline-flex;
    gap: 3px;
  }

  .strength-bars i {
    width: 10px;
    height: 4px;
    border-radius: 2px;
    background: var(--bg-input);
  }

  .strength-bars i.filled {
    background: var(--sage);
  }

  .revealed-pass {
    margin-top: 4px;
    padding: 5px 9px;
    border-radius: 7px;
    background: var(--bg-surface);
    border: 1px solid var(--border-hairline);
    color: var(--accent-text);
    font-size: 12px;
    user-select: text;
    width: fit-content;
  }

  .entry-actions {
    display: flex;
    gap: 6px;
  }

  .icon-action {
    width: 32px;
    height: 32px;
    border-radius: 9px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-secondary);
  }

  .icon-action:hover {
    color: var(--text-primary);
    border-color: var(--border-hover);
  }

  .icon-action.danger:hover {
    background: var(--danger-soft);
    color: var(--danger);
    border-color: rgba(226, 107, 100, 0.45);
  }
</style>
