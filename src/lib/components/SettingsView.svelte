<script lang="ts">
  import type { AppSettings, BrowserTab, MemoryTelemetry, ProcessMemoryDetail } from '../types';
  import { sound } from '../audio';
  import Icon from './Icon.svelte';

  let {
    settings,
    telemetry,
    tabs = [],
    onSaveSettings,
    onRefreshTelemetry,
    onSleepAllInactive,
    onBurnSession,
  }: {
    settings: AppSettings;
    telemetry: MemoryTelemetry;
    tabs?: BrowserTab[];
    onSaveSettings: (next: AppSettings) => void;
    onRefreshTelemetry: () => void;
    onSleepAllInactive: () => void;
    onBurnSession: () => void;
  } = $props();

  let treeExpanded = $state(true);
  let fileInputEl = $state<HTMLInputElement | null>(null);

  const wallpaperModes: Array<{ id: AppSettings['wallpaperMode']; label: string }> = [
    { id: 'frame205', label: 'Fresque (Frame 205)' },
    { id: 'organic', label: 'Brume organique' },
    { id: 'minimal', label: 'Épuré' },
  ];

  const accentPalettes: Array<{ id: AppSettings['accentColor']; label: string; dot: string }> = [
    { id: 'indigo', label: 'Saphir Indigo', dot: '#4f46e5' },
    { id: 'amber', label: 'Cuivre Sienne', dot: '#b45309' },
    { id: 'emerald', label: 'Sauge Émeraude', dot: '#0d9488' },
    { id: 'plum', label: 'Rose Boisé', dot: '#be185d' },
    { id: 'graphite', label: 'Ardoise Titane', dot: '#475569' },
  ];

  async function handleCustomWallpaperPick(e: Event) {
    const file = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      const img = new Image();
      img.onload = () => {
        const maxW = 1920;
        const scale = img.width > maxW ? maxW / img.width : 1;
        const canvas = document.createElement('canvas');
        canvas.width = Math.round(img.width * scale);
        canvas.height = Math.round(img.height * scale);
        const ctx = canvas.getContext('2d');
        if (!ctx) return;
        ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
        const dataUrl = canvas.toDataURL('image/jpeg', 0.86);
        sound.playWake();
        onSaveSettings({
          ...settings,
          wallpaperMode: 'custom',
          customWallpaper: dataUrl,
        });
      };
      if (typeof reader.result === 'string') {
        img.src = reader.result;
      }
    };
    reader.readAsDataURL(file);
  }

  const sleepOptions = [
    { label: '2 min', value: 2 },
    { label: '5 min', value: 5 },
    { label: '10 min', value: 10 },
    { label: '15 min', value: 15 },
    { label: 'Jamais', value: 0 },
  ];

  const engines: Array<{ id: AppSettings['searchEngine']; label: string }> = [
    { id: 'duckduckgo', label: 'DuckDuckGo' },
    { id: 'startpage', label: 'Startpage' },
    { id: 'brave', label: 'Brave Search' },
    { id: 'qwant', label: 'Qwant' },
  ];

  const sleepingTabs = $derived(tabs.filter((t) => t.sleeping));

  function categoryIcon(cat: ProcessMemoryDetail['category']) {
    if (cat === 'host') return 'shield';
    if (cat === 'gpu') return 'cpu';
    if (cat === 'browser') return 'compass';
    if (cat === 'renderer') return 'globe';
    if (cat === 'crashpad') return 'bolt';
    return 'layers';
  }
</script>

<div class="view-wrap">
  <header class="animate-enter">
    <span class="eyebrow">Apparence · Moniteur Gestionnaire des tâches · Confidentialité</span>
    <h1 class="serif-title view-title">Réglages & Gestionnaire des tâches</h1>
    <p class="view-sub">
      Arborescence unifiée « GATEWAY ({telemetry.processes.length}) » à l’image d’Edge, mesure exacte Windows Private Working Set, mise en veille et thèmes.
    </p>
  </header>

  <!-- Edge-style Expandable Process Tree Task Manager -->
  <section class="bento-card proc-card animate-enter" style="animation-delay: 30ms">
    <div class="proc-head">
      <div>
        <h3>Gestionnaire des tâches GATEWAY</h3>
        <p class="card-desc">
          Chaque processus système et sous-processus WebView2 est inspecté via Win32 (`PrivateWorkingSetSize` = colonne « Mémoire » de Windows).
          <em>Note : le Gestionnaire des tâches natif de Windows regroupe les moteurs système sous « Microsoft Edge WebView2 » car GATEWAY partage le runtime Windows sans embarquer ~250 Mo de binaire dupliqué.</em>
        </p>
      </div>
      <button
        type="button"
        class="refresh-btn spring-press"
        onclick={() => {
          sound.playClick();
          onRefreshTelemetry();
        }}
      >
        <Icon name="reload" size={13} />
        Actualiser
      </button>
    </div>

    <div class="edge-tree">
      <div class="tree-hdr mono">
        <span>Nom du processus</span>
        <span>Statut</span>
        <span>Mémoire réelle</span>
        <span>Commit privé</span>
      </div>

      <button
        type="button"
        class="tree-group-row spring-press"
        onclick={() => {
          sound.playClick();
          treeExpanded = !treeExpanded;
        }}
      >
        <span class="tree-name-cell">
          <span class="chevron-wrap" class:rotated={treeExpanded}>
            <Icon name="chevron-right" size={13} />
          </span>
          <span class="gateway-badge">G</span>
          <strong>GATEWAY ({telemetry.processes.length})</strong>
        </span>
        <span class="tree-stat-badge">
          <span class="leaf-ico" title="Mode d’efficience actif sur les sous-processus en arrière-plan">
            <Icon name="leaf" size={12} />
          </span>
          {telemetry.activeWebviews} actives · {telemetry.sleepingTabs} veille
        </span>
        <span class="mono tree-mem-total">{telemetry.workingSetMb.toFixed(1)} Mo</span>
        <span class="mono tree-mem-muted">{telemetry.privateBytesMb.toFixed(1)} Mo</span>
      </button>

      {#if treeExpanded}
        <div class="tree-children">
          {#each telemetry.processes as proc (proc.pid)}
            <div class="tree-child-row">
              <span class="tree-child-name">
                <span class="role-ico"><Icon name={categoryIcon(proc.category)} size={13} /></span>
                <span class="role-text" title="{proc.name} · PID {proc.pid}">{proc.role}</span>
                <span class="pid-chip mono">#{proc.pid}</span>
              </span>
              <span class="child-status">
                {#if proc.efficiencyMode}
                  <span class="eff-pill">
                    <Icon name="leaf" size={11} /> Efficience
                  </span>
                {:else}
                  <span class="exe-chip mono">{proc.name}</span>
                {/if}
              </span>
              <span class="mono child-mem">{proc.workingSetMb.toFixed(1)} Mo</span>
              <span class="mono child-priv">{proc.privateBytesMb.toFixed(1)} Mo</span>
            </div>
          {/each}

          {#each sleepingTabs as stab (stab.id)}
            <div class="tree-child-row sleeping-row">
              <span class="tree-child-name">
                <span class="role-ico"><Icon name="sleep" size={13} /></span>
                <span class="role-text">Onglet en veille : {stab.title}</span>
              </span>
              <span class="child-status">
                <span class="eff-pill">
                  <Icon name="leaf" size={11} /> Détruit en RAM
                </span>
              </span>
              <span class="mono child-mem sage-txt">0.0 Mo</span>
              <span class="mono child-priv sage-txt">~{telemetry.sleepingTabs > 0 ? '45+' : '0'} Mo libérés</span>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </section>

  <div class="settings-grid animate-enter" style="animation-delay: 70ms">
    <section class="bento-card card">
      <div class="card-head">
        <Icon name="cpu" size={17} />
        <h3>Mise en veille automatique</h3>
      </div>
      <p class="card-desc">
        Un onglet mis en veille détruit totalement sa WebView native en RAM (0 Mo par onglet endormi).
      </p>

      <div class="ram-meter mono">
        <div>
          <span>Mémoire réelle (Private Working Set)</span>
          <strong>{telemetry.workingSetMb.toFixed(1)} Mo</strong>
        </div>
        <div>
          <span>Mémoire privée réservée (Commit)</span>
          <strong>{telemetry.privateBytesMb.toFixed(1)} Mo</strong>
        </div>
        <div>
          <span>WebViews actives / en veille</span>
          <strong>{telemetry.activeWebviews} / {telemetry.sleepingTabs}</strong>
        </div>
      </div>

      <div class="label">Délai de mise en veille</div>
      <div class="pill-row">
        {#each sleepOptions as opt}
          <button
            type="button"
            class="opt-pill spring-press"
            class:active={settings.autoSleepMinutes === opt.value}
            onclick={() => {
              sound.playClick();
              onSaveSettings({ ...settings, autoSleepMinutes: opt.value });
            }}
          >
            {opt.label}
          </button>
        {/each}
      </div>

      <button
        type="button"
        class="action-btn spring-press"
        onclick={() => {
          sound.playSleep();
          onSleepAllInactive();
        }}
      >
        <Icon name="sleep" size={14} /> Endormir les onglets inactifs
      </button>
    </section>

    <section class="bento-card card">
      <div class="card-head">
        <Icon name={settings.theme === 'light' ? 'sun' : 'moon'} size={17} />
        <h3>Apparence & Audio</h3>
      </div>

      <div class="label">Thème de l’interface</div>
      <div class="pill-row">
        <button
          type="button"
          class="opt-pill spring-press"
          class:active={settings.theme === 'light'}
          onclick={() => {
            sound.playClick();
            onSaveSettings({ ...settings, theme: 'light' });
          }}
        >
          Clair (Apple)
        </button>
        <button
          type="button"
          class="opt-pill spring-press"
          class:active={settings.theme === 'dark'}
          onclick={() => {
            sound.playClick();
            onSaveSettings({ ...settings, theme: 'dark' });
          }}
        >
          Sombre
        </button>
      </div>

      <label class="switch-row">
        <span>Bruitages tactiles Web Audio</span>
        <input
          type="checkbox"
          checked={settings.soundEnabled}
          onchange={(e) => {
            const val = (e.currentTarget as HTMLInputElement).checked;
            sound.setEnabled(val);
            if (val) sound.playToggle(true);
            onSaveSettings({ ...settings, soundEnabled: val });
          }}
        />
      </label>

      <div class="label">Volume ({Math.round(settings.soundVolume * 100)}%)</div>
      <input
        type="range"
        min="0.05"
        max="1"
        step="0.05"
        value={settings.soundVolume}
        oninput={(e) => {
          const vol = parseFloat((e.currentTarget as HTMLInputElement).value);
          sound.setVolume(vol);
          onSaveSettings({ ...settings, soundVolume: vol });
        }}
        onchange={() => sound.playClick()}
      />

      <div class="label">Couleur d’accentuation</div>
      <div class="pill-row">
        {#each accentPalettes as pal}
          <button
            type="button"
            class="opt-pill swatch-pill spring-press"
            class:active={settings.accentColor === pal.id}
            onclick={() => {
              sound.playClick();
              onSaveSettings({ ...settings, accentColor: pal.id });
            }}
          >
            <span class="swatch-dot" style="background: {pal.dot}"></span>
            <span>{pal.label}</span>
          </button>
        {/each}
      </div>

      <div class="label">Fond d’écran & Atmosphère</div>
      <div class="pill-row">
        {#each wallpaperModes as wp}
          <button
            type="button"
            class="opt-pill spring-press"
            class:active={settings.wallpaperMode === wp.id}
            onclick={() => {
              sound.playClick();
              onSaveSettings({ ...settings, wallpaperMode: wp.id });
            }}
          >
            {wp.label}
          </button>
        {/each}
        <button
          type="button"
          class="opt-pill spring-press"
          class:active={settings.wallpaperMode === 'custom'}
          onclick={() => {
            sound.playClick();
            fileInputEl?.click();
          }}
        >
          Importer une image…
        </button>
        <input
          bind:this={fileInputEl}
          type="file"
          accept="image/*"
          style="display: none"
          onchange={handleCustomWallpaperPick}
        />
      </div>

      <div class="label">Moteur de recherche privé</div>
      <div class="pill-row">
        {#each engines as eng}
          <button
            type="button"
            class="opt-pill spring-press"
            class:active={settings.searchEngine === eng.id}
            onclick={() => {
              sound.playClick();
              onSaveSettings({ ...settings, searchEngine: eng.id });
            }}
          >
            {eng.label}
          </button>
        {/each}
      </div>
    </section>
  </div>

  <section class="bento-card burn-card animate-enter" style="animation-delay: 110ms">
    <div>
      <h3>Purger la session éphémère</h3>
      <p class="card-desc">
        Ferme tous les onglets ouverts et supprime le répertoire temporaire WebView2 sur disque.
      </p>
    </div>
    <button
      type="button"
      class="burn-btn spring-press"
      onclick={() => {
        sound.playToggle(false);
        onBurnSession();
      }}
    >
      Tout effacer
    </button>
  </section>
</div>

<style>
  .view-wrap {
    height: 100%;
    padding: 26px 32px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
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

  .settings-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
  }

  .card,
  .proc-card {
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .card-head {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--accent-text);
  }

  .card-head h3,
  .proc-head h3 {
    color: var(--text-primary);
    font-size: 14.5px;
  }

  .card-desc {
    font-size: 12px;
    color: var(--text-secondary);
    line-height: 1.48;
  }

  .proc-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
  }

  .refresh-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 8px 13px;
    border-radius: 10px;
    background: var(--glass-pill);
    border: 1px solid var(--border-hairline);
    font-size: 12px;
    font-weight: 500;
    flex-shrink: 0;
  }

  .edge-tree {
    border-radius: 12px;
    overflow: hidden;
    border: 1px solid var(--border-hairline);
    background: var(--bg-surface);
  }

  .tree-hdr,
  .tree-group-row,
  .tree-child-row {
    display: grid;
    grid-template-columns: 1.75fr 1fr 110px 110px;
    align-items: center;
    gap: 10px;
    padding: 8px 14px;
    font-size: 12px;
  }

  .tree-hdr {
    background: var(--bg-input);
    font-size: 11px;
    color: var(--text-secondary);
    font-weight: 600;
    border-bottom: 1px solid var(--border-hairline);
  }

  .tree-group-row {
    width: 100%;
    text-align: left;
    background: var(--accent-soft);
    border-bottom: 1px solid var(--border-hairline);
    color: var(--text-primary);
  }

  .tree-group-row:hover {
    background: var(--bg-pill-hover);
  }

  .tree-name-cell {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .chevron-wrap {
    display: inline-flex;
    color: var(--text-secondary);
    transition: transform 0.28s var(--spring-slime);
  }

  .chevron-wrap.rotated {
    transform: rotate(90deg);
  }

  .gateway-badge {
    width: 20px;
    height: 20px;
    border-radius: 6px;
    background: linear-gradient(145deg, var(--accent-bright) 0%, var(--accent) 55%, var(--accent-deep) 100%);
    color: #fff;
    font-size: 11px;
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .tree-stat-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--text-secondary);
    font-size: 11.5px;
  }

  .leaf-ico {
    color: var(--sage);
    display: inline-flex;
  }

  .tree-mem-total {
    font-weight: 700;
    color: var(--accent-text);
  }

  .tree-mem-muted {
    color: var(--text-secondary);
  }

  .tree-children {
    display: flex;
    flex-direction: column;
  }

  .tree-child-row {
    padding: 7px 14px 7px 34px;
    border-bottom: 1px solid var(--border-hairline);
    transition: background-color 0.16s ease;
  }

  .tree-child-row:hover {
    background: var(--bg-input);
  }

  .tree-child-row:last-child {
    border-bottom: none;
  }

  .tree-child-name {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .role-ico {
    color: var(--text-secondary);
    display: inline-flex;
    flex-shrink: 0;
  }

  .role-text {
    color: var(--text-primary);
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .pid-chip,
  .exe-chip {
    font-size: 10.5px;
    color: var(--text-muted);
    background: var(--bg-input);
    padding: 1px 6px;
    border-radius: 5px;
    flex-shrink: 0;
  }

  .eff-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--sage);
    background: var(--sage-soft);
    padding: 2px 7px;
    border-radius: 999px;
  }

  .child-mem {
    font-weight: 600;
    color: var(--text-primary);
  }

  .child-priv {
    color: var(--text-muted);
  }

  .sage-txt {
    color: var(--sage);
  }

  .ram-meter {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 11px 13px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-hairline);
    font-size: 12px;
  }

  .ram-meter div {
    display: flex;
    justify-content: space-between;
  }

  .ram-meter span {
    color: var(--text-secondary);
  }

  .label {
    font-size: 12px;
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .pill-row {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
  }

  .opt-pill {
    padding: 7px 12px;
    border-radius: 9px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
    font-size: 12px;
  }

  .opt-pill.active {
    background: var(--accent-soft);
    border-color: var(--border-active);
    color: var(--accent-text);
    font-weight: 600;
  }

  .swatch-pill {
    display: inline-flex;
    align-items: center;
    gap: 7px;
  }

  .swatch-dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    box-shadow: inset 0 1px 2px rgba(255, 255, 255, 0.45), 0 0 0 1px rgba(0, 0, 0, 0.14);
    flex-shrink: 0;
  }

  .action-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 8px 14px;
    border-radius: 10px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
    font-size: 12px;
    font-weight: 500;
    margin-top: auto;
  }

  .action-btn:hover,
  .refresh-btn:hover {
    border-color: var(--border-active);
  }

  .switch-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--bg-surface);
    border: 1px solid var(--border-hairline);
  }

  .burn-card {
    padding: 16px 20px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .burn-btn {
    padding: 9px 16px;
    border-radius: 10px;
    background: var(--danger-soft);
    border: 1px solid rgba(255, 59, 48, 0.35);
    color: var(--danger);
    font-weight: 600;
    font-size: 12.5px;
    white-space: nowrap;
  }
</style>
