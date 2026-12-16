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
    { id: 'minimal', label: 'Pure Gallery' },
    { id: 'organic', label: 'Optical Halo' },
    { id: 'frame205', label: 'Fresco (Frame 205)' },
  ];

  const accentPalettes: Array<{ id: AppSettings['accentColor']; label: string; dot: string }> = [
    { id: 'indigo', label: 'Studio Cobalt', dot: '#2b45ff' },
    { id: 'amber', label: 'Optical Acid', dot: '#e6ff00' },
    { id: 'plum', label: 'Lavender', dot: '#a78bfa' },
    { id: 'emerald', label: 'Emerald', dot: '#10b981' },
    { id: 'graphite', label: 'Monochrome', dot: '#0b0b0b' },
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
    { label: 'Never', value: 0 },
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
  <header class="view-mast animate-enter">
    <span class="eyebrow">Preferences & Memory Monitor · Release 0.3.1</span>
    <h1 class="serif-title view-title">Settings</h1>
    <p class="view-sub">
      Real Windows Private Working Set inspection ({telemetry.processes.length} processes), zero-byte tab hibernation, and appearance.
    </p>
  </header>

  <!-- Edge-style Expandable Process Tree Task Manager -->
  <section class="bento-card proc-card animate-enter" style="animation-delay: 30ms">
    <div class="proc-head">
      <div>
        <h3>GATEWAY Task Manager</h3>
        <p class="card-desc">
          Every host and WebView2 subprocess is measured via Win32 (`PrivateWorkingSetSize` = Windows Task Manager “Memory” column).
          <em>Note: Windows Task Manager groups shared system engines under “Microsoft Edge WebView2” because GATEWAY shares the OS runtime instead of bundling ~250 MB of duplicate Chromium binaries.</em>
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
        Refresh
      </button>
    </div>

    <div class="edge-tree">
      <div class="tree-hdr mono">
        <span>Process Name</span>
        <span>Status</span>
        <span>Working Set</span>
        <span>Private Commit</span>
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
          <span class="leaf-ico" title="Efficiency Mode active on background subprocesses">
            <Icon name="leaf" size={12} />
          </span>
          {telemetry.activeWebviews} active · {telemetry.sleepingTabs} asleep
        </span>
        <span class="mono tree-mem-total">{telemetry.workingSetMb.toFixed(1)} MB</span>
        <span class="mono tree-mem-muted">{telemetry.privateBytesMb.toFixed(1)} MB</span>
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
                    <Icon name="leaf" size={11} /> Efficiency
                  </span>
                {:else}
                  <span class="exe-chip mono">{proc.name}</span>
                {/if}
              </span>
              <span class="mono child-mem">{proc.workingSetMb.toFixed(1)} MB</span>
              <span class="mono child-priv">{proc.privateBytesMb.toFixed(1)} MB</span>
            </div>
          {/each}

          {#each sleepingTabs as stab (stab.id)}
            <div class="tree-child-row sleeping-row">
              <span class="tree-child-name">
                <span class="role-ico"><Icon name="sleep" size={13} /></span>
                <span class="role-text">Sleeping tab: {stab.title}</span>
              </span>
              <span class="child-status">
                <span class="eff-pill">
                  <Icon name="leaf" size={11} /> Freed from RAM
                </span>
              </span>
              <span class="mono child-mem sage-txt">0.0 MB</span>
              <span class="mono child-priv sage-txt">~{telemetry.sleepingTabs > 0 ? '45+' : '0'} MB saved</span>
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
        <h3>Auto Tab Hibernation</h3>
      </div>
      <p class="card-desc">
        A sleeping tab completely destroys its native WebView in RAM (0 MB per sleeping tab).
      </p>

      <div class="ram-meter mono">
        <div>
          <span>Real Memory (Private Working Set)</span>
          <strong>{telemetry.workingSetMb.toFixed(1)} MB</strong>
        </div>
        <div>
          <span>Private Commit</span>
          <strong>{telemetry.privateBytesMb.toFixed(1)} MB</strong>
        </div>
        <div>
          <span>Active / Sleeping WebViews</span>
          <strong>{telemetry.activeWebviews} / {telemetry.sleepingTabs}</strong>
        </div>
      </div>

      <div class="label">Sleep after inactivity</div>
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
        <Icon name="sleep" size={14} /> Sleep Inactive Tabs Now
      </button>
    </section>

    <section class="bento-card card">
      <div class="card-head">
        <Icon name={settings.theme === 'light' ? 'sun' : 'moon'} size={17} />
        <h3>Appearance & Audio</h3>
      </div>

      <div class="label">Interface Theme</div>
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
          Light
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
          Dark
        </button>
      </div>

      <label class="switch-row">
        <span>Tactile Web Audio Sounds</span>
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

      <div class="label">Accent Color</div>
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

      <div class="label">Background & Atmosphere</div>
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
          Custom Image…
        </button>
        <input
          bind:this={fileInputEl}
          type="file"
          accept="image/*"
          style="display: none"
          onchange={handleCustomWallpaperPick}
        />
      </div>

      <div class="label">Private Search Engine</div>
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
      <h3>Wipe Ephemeral Session</h3>
      <p class="card-desc">
        Closes all open tabs and permanently erases the temporary WebView2 session directory from disk.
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
      Wipe Everything
    </button>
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

  .view-mast {
    padding-bottom: 12px;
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
    max-width: 640px;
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
    padding: 8px 16px;
    border-radius: 999px;
    background: var(--bg-panel);
    font-size: 12px;
    font-weight: 600;
    flex-shrink: 0;
  }

  .edge-tree {
    border-radius: 14px;
    overflow: hidden;
    background: var(--bg-panel);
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
    border-radius: 2px;
    background: var(--text-primary);
    color: var(--ink-inverse);
    font-family: var(--font-mono);
    font-size: 10.5px;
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
    gap: 7px;
    padding: 13px 15px;
    border-radius: 12px;
    background: var(--bg-panel);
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
    font-weight: 550;
    color: var(--text-secondary);
    margin-top: 4px;
  }

  .pill-row {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
  }

  .opt-pill {
    padding: 7px 14px;
    border-radius: 999px;
    background: var(--bg-panel);
    font-size: 12px;
    font-weight: 500;
  }

  .opt-pill:hover {
    background: var(--bg-pill-hover);
  }

  .opt-pill.active {
    background: var(--text-primary);
    color: var(--ink-inverse);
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
    box-shadow: inset 0 0 0 1px rgba(128, 128, 128, 0.28);
    flex-shrink: 0;
  }

  .action-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 10px 18px;
    border-radius: 999px;
    background: var(--text-primary);
    color: var(--ink-inverse);
    font-size: 12.5px;
    font-weight: 600;
    margin-top: auto;
  }

  .action-btn:hover {
    background: var(--accent);
    color: var(--accent-on);
  }

  .refresh-btn:hover {
    background: var(--text-primary);
    color: var(--ink-inverse);
  }

  .switch-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 11px 14px;
    border-radius: 12px;
    background: var(--bg-panel);
  }

  .burn-card {
    padding: 18px 22px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  .burn-btn {
    padding: 10px 20px;
    border-radius: 999px;
    background: var(--danger-soft);
    color: var(--danger);
    font-weight: 600;
    font-size: 12.5px;
    white-space: nowrap;
  }

  .burn-btn:hover {
    background: var(--danger);
    color: #ffffff;
  }
</style>
