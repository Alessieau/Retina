<script lang="ts">
  import { flip } from 'svelte/animate';
  import { cubicOut } from 'svelte/easing';
  import { fly } from 'svelte/transition';
  import { sound } from '../audio';
  import type { BrowserTab, InternalRoute, TabFilter, TunnelMode } from '../types';
  import Icon from './Icon.svelte';

  let {
    tabs,
    activeTabId,
    sidebarPinned,
    expanded,
    floatingHost = false,
    tabFilter = 'all',
    tabQuery = '',
    blockedTotal,
    vaultUnlocked,
    tunnelMode,
    tunnelBadgeLabel,
    workingSetMb,
    onChangeFilter,
    onChangeQuery,
    onToggleSidebarMode,
    onCreateNewTab,
    onSelectTab,
    onCloseTab,
    onSleepTab,
    onOpenInternal,
    onContextMenuTab,
    onPanelMouseEnter,
    onPanelMouseMove,
    onPanelMouseLeave,
  }: {
    tabs: BrowserTab[];
    activeTabId: string;
    sidebarPinned: boolean;
    expanded: boolean;
    floatingHost?: boolean;
    tabFilter?: TabFilter;
    tabQuery?: string;
    blockedTotal: number;
    vaultUnlocked: boolean;
    tunnelMode: TunnelMode;
    tunnelBadgeLabel: string;
    workingSetMb: number;
    onChangeFilter: (f: TabFilter) => void;
    onChangeQuery?: (q: string) => void;
    onToggleSidebarMode: () => void;
    onCreateNewTab: () => void;
    onSelectTab: (tabId: string) => void;
    onCloseTab: (tabId: string) => void;
    onSleepTab: (tabId: string) => void;
    onOpenInternal: (route: InternalRoute) => void;
    onContextMenuTab?: (e: MouseEvent, tabId: string) => void;
    onPanelMouseEnter?: () => void;
    onPanelMouseMove?: () => void;
    onPanelMouseLeave?: () => void;
  } = $props();

  let localQuery = $state('');

  $effect(() => {
    if (tabQuery !== localQuery) {
      localQuery = tabQuery;
    }
  });

  const activeTab = $derived(tabs.find((t) => t.id === activeTabId) ?? tabs[0]);

  const visibleTabs = $derived.by(() => {
    const q = localQuery.trim().toLowerCase();
    return tabs.filter((t) => {
      if (tabFilter === 'active' && t.sleeping) return false;
      if (tabFilter === 'sleeping' && !t.sleeping) return false;
      if (!q) return true;
      return t.title.toLowerCase().includes(q) || t.url.toLowerCase().includes(q);
    });
  });

  const filterPillIndex = $derived(tabFilter === 'all' ? 0 : tabFilter === 'active' ? 1 : 2);

  function smoothTabCollapse(node: Element, { duration = 320 }: { duration?: number } = {}) {
    const style = getComputedStyle(node);
    const height = parseFloat(style.height) || 37;
    return {
      duration,
      easing: cubicOut,
      css: (t: number) =>
        `height: ${(t * height).toFixed(2)}px; min-height: 0; opacity: ${t.toFixed(3)}; transform: translateX(${((1 - t) * -14).toFixed(1)}px) scale(${(0.92 + 0.08 * t).toFixed(3)}); overflow: hidden; padding-top: 0; padding-bottom: 0; margin-top: 0; margin-bottom: 0;`,
    };
  }
</script>

<!-- Satin Frosted Navigation Drawer (Persistent in DOM for silky bidirectional open & close) -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<aside
  class="drawer-panel"
  class:expanded
  class:floating-host={floatingHost}
  onmouseenter={onPanelMouseEnter}
  onmousemove={onPanelMouseMove}
  onmouseleave={onPanelMouseLeave}
>
  <div class="side-top-bar">
    <span class="side-top-title">Navigation GATEWAY</span>
    <div class="side-top-actions">
      <button
        type="button"
        class="collapse-pill spring-press"
        class:pinned={sidebarPinned}
        title={sidebarPinned
          ? 'Passer en mode Bulle auto (Ctrl+B)'
          : 'Passer en mode Statique fixe (Ctrl+B)'}
        onclick={onToggleSidebarMode}
      >
        <Icon name="pin" size={12.5} />
      </button>
      <button
        type="button"
        class="collapse-pill circle spring-press"
        title="Nouvel onglet (Ctrl+T)"
        onclick={onCreateNewTab}
      >
        <Icon name="plus" size={13} stroke={2.1} />
      </button>
    </div>
  </div>

  <div class="segmented" role="tablist">
    <div class="seg-thumb" style="transform: translateX({filterPillIndex * 100}%)"></div>
    <button
      type="button"
      class="seg-btn"
      class:active={tabFilter === 'all'}
      onclick={() => {
        sound.playClick();
        onChangeFilter('all');
      }}
    >
      Tous
    </button>
    <button
      type="button"
      class="seg-btn"
      class:active={tabFilter === 'active'}
      onclick={() => {
        sound.playClick();
        onChangeFilter('active');
      }}
    >
      Actifs
    </button>
    <button
      type="button"
      class="seg-btn"
      class:active={tabFilter === 'sleeping'}
      onclick={() => {
        sound.playClick();
        onChangeFilter('sleeping');
      }}
    >
      Veille
    </button>
  </div>

  <div class="side-search">
    <Icon name="search" size={12.5} />
    <input
      type="text"
      value={localQuery}
      oninput={(e) => {
        const val = (e.currentTarget as HTMLInputElement).value;
        localQuery = val;
        onChangeQuery?.(val);
        sound.playKeytick();
      }}
      placeholder="Rechercher des onglets…"
    />
  </div>

  <div class="side-section-label">ONGLETS OUVERTS</div>

  <div class="tab-list">
    {#each visibleTabs as tab (tab.id)}
      <div
        class="tab-row spring-press"
        class:selected={tab.id === activeTabId}
        class:sleeping={tab.sleeping}
        animate:flip={{ duration: 340, easing: cubicOut }}
        in:fly={{ y: 8, duration: 340, easing: cubicOut }}
        out:smoothTabCollapse={{ duration: 300 }}
        role="button"
        tabindex="0"
        onclick={() => onSelectTab(tab.id)}
        onauxclick={(e) => {
          if (e.button === 1) {
            e.preventDefault();
            onCloseTab(tab.id);
          }
        }}
        oncontextmenu={(e) => onContextMenuTab?.(e, tab.id)}
        onkeydown={(e) => e.key === 'Enter' && onSelectTab(tab.id)}
      >
        <div class="tab-badge" class:internal={tab.isInternal}>
          {tab.faviconText}
        </div>

        <div class="tab-meta">
          <span class="tab-title">{tab.title}</span>
          {#if tab.sleeping}
            <span class="tab-tag">Veille</span>
          {:else if tab.loading}
            <span class="tab-tag blue">Chargement</span>
          {:else if tab.blockedCount > 0}
            <span class="tab-tag blue">{tab.blockedCount}</span>
          {/if}
        </div>

        <div class="tab-actions">
          {#if !tab.isInternal && !tab.sleeping}
            <button
              type="button"
              class="row-btn spring-press"
              title="Mettre en veille (0 Mo RAM)"
              onclick={(e) => {
                e.stopPropagation();
                onSleepTab(tab.id);
              }}
            >
              <Icon name="sleep" size={12} />
            </button>
          {/if}
          <button
            type="button"
            class="row-btn close spring-press"
            title="Fermer l'onglet"
            onclick={(e) => {
              e.stopPropagation();
              onCloseTab(tab.id);
            }}
          >
            <Icon name="close" size={11} />
          </button>
        </div>
      </div>
    {/each}
  </div>

  <div class="side-nav-group">
    <div class="side-section-label">CONFIDENTIALITÉ</div>
    <button
      type="button"
      class="side-nav-item spring-press"
      class:active={activeTab?.isInternal && activeTab.internalRoute === 'shield'}
      onclick={() => {
        sound.playClick();
        onOpenInternal('shield');
      }}
    >
      <Icon name="shield" size={14} />
      <span>Bouclier Web</span>
      <span class="side-nav-pill mono">{blockedTotal}</span>
    </button>
    <button
      type="button"
      class="side-nav-item spring-press"
      class:active={activeTab?.isInternal && activeTab.internalRoute === 'vault'}
      onclick={() => {
        sound.playClick();
        onOpenInternal('vault');
      }}
    >
      <Icon name={vaultUnlocked ? 'unlock' : 'lock'} size={14} />
      <span>Coffre Argon2id</span>
      <span class="side-nav-pill">{vaultUnlocked ? 'Ouvert' : 'Scellé'}</span>
    </button>

    <div class="side-section-label mt">OUTILS & RÉSEAU</div>
    <button
      type="button"
      class="side-nav-item spring-press"
      class:active={activeTab?.isInternal && activeTab.internalRoute === 'network'}
      onclick={() => {
        sound.playClick();
        onOpenInternal('network');
      }}
    >
      <Icon name={tunnelMode === 'tor' ? 'onion' : 'globe'} size={14} />
      <span>Tunnel Réseau</span>
      <span class="side-nav-pill">{tunnelBadgeLabel}</span>
    </button>
    <button
      type="button"
      class="side-nav-item spring-press"
      class:active={activeTab?.isInternal && activeTab.internalRoute === 'settings'}
      onclick={() => {
        sound.playClick();
        onOpenInternal('settings');
      }}
    >
      <Icon name="settings" size={14} />
      <span>Paramètres & RAM</span>
      <span class="side-nav-pill mono">{workingSetMb.toFixed(0)} Mo</span>
    </button>
  </div>

  <div class="side-footer">
    <button type="button" class="new-tab-link spring-press" onclick={onCreateNewTab}>
      <Icon name="plus" size={13} /> Nouvel onglet
    </button>
    <span class="sleep-summary mono">
      {workingSetMb.toFixed(0)} Mo · {tabs.filter((t) => t.sleeping).length} veille
    </span>
  </div>
</aside>

<style>
  .drawer-panel {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 266px;
    padding: 12px 12px 10px;
    border-radius: 20px;
    background: var(--bg-sidebar);
    backdrop-filter: blur(36px) saturate(190%);
    -webkit-backdrop-filter: blur(36px) saturate(190%);
    border: 1px solid var(--border-hairline);
    box-shadow: var(--shadow-panel);
    display: flex;
    flex-direction: column;
    gap: 9px;
    transform-origin: left center;
    opacity: 0;
    visibility: hidden;
    pointer-events: none;
    transform: translateX(-22px) scaleX(0.32) scaleY(0.86);
    will-change: transform, opacity;
    transition:
      transform 0.68s var(--spring-slime),
      opacity 0.52s var(--spring-fluid),
      visibility 0s linear 0.68s;
  }

  .drawer-panel.floating-host {
    left: 2px;
    top: 4px;
    bottom: 6px;
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }

  .drawer-panel.expanded {
    opacity: 1;
    visibility: visible;
    pointer-events: auto;
    transform: translateX(0) scaleX(1) scaleY(1);
    transition:
      transform 0.68s var(--spring-slime),
      opacity 0.54s var(--spring-fluid),
      visibility 0s linear 0s;
  }

  .side-top-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 2px;
  }

  .side-top-title {
    font-family: var(--font-display);
    font-size: 15px;
    font-weight: 650;
    color: var(--text-primary);
    letter-spacing: -0.02em;
  }

  .side-top-actions {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .collapse-pill {
    width: 26px;
    height: 26px;
    border-radius: 8px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--glass-pill);
    border: 1px solid var(--border-hairline);
    color: var(--text-secondary);
  }

  .collapse-pill.circle {
    border-radius: 999px;
  }

  .collapse-pill.pinned,
  .collapse-pill:hover {
    border-color: var(--border-active);
    color: var(--accent-text);
  }

  .collapse-pill.pinned {
    background: var(--accent-soft);
  }

  .segmented {
    position: relative;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    padding: 2.5px;
    border-radius: 999px;
    background: var(--bg-input);
    border: 1px solid var(--border-hairline);
  }

  .seg-thumb {
    position: absolute;
    top: 2.5px;
    left: 2.5px;
    width: calc((100% - 5px) / 3);
    height: calc(100% - 5px);
    border-radius: 999px;
    background: var(--bg-card-elevated);
    box-shadow: var(--shadow-thumb);
    transition: transform 0.62s var(--spring-slime);
    pointer-events: none;
  }

  .seg-btn {
    position: relative;
    z-index: 1;
    padding: 4.5px 4px;
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-secondary);
    transition: color 0.18s ease;
  }

  .seg-btn.active {
    color: var(--text-primary);
    font-weight: 600;
  }

  .side-search {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 0 10px;
    height: 31px;
    border-radius: 10px;
    background: var(--bg-input);
    color: var(--text-muted);
    border: 1px solid var(--border-hairline);
    transition: border-color 0.2s ease, background-color 0.2s ease;
  }

  .side-search:focus-within {
    background: var(--bg-card-elevated);
    border-color: var(--border-active);
  }

  .side-search input {
    flex: 1;
    min-width: 0;
    background: transparent;
    border: none;
    outline: none;
    font-size: 12px;
    color: var(--text-primary);
  }

  .side-section-label {
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    padding: 2px 4px 0;
  }

  .side-section-label.mt {
    margin-top: 6px;
  }

  .tab-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .tab-row {
    height: 37px;
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 9px;
    border-radius: 11px;
    border: 1px solid transparent;
    cursor: pointer;
    flex-shrink: 0;
  }

  .tab-row:hover {
    background: var(--bg-pill-hover);
  }

  .tab-row.selected {
    background: var(--bg-tab-selected);
    border-color: var(--border-active);
    box-shadow: var(--shadow-thumb);
  }

  .tab-row.selected::before {
    content: '';
    position: absolute;
    left: 2px;
    top: 8px;
    bottom: 8px;
    width: 3px;
    border-radius: 99px;
    background: linear-gradient(180deg, var(--accent-bright), var(--accent-deep));
    box-shadow: 0 0 8px var(--accent-glow);
  }

  .tab-row.sleeping {
    opacity: 0.56;
  }

  .tab-badge {
    width: 22px;
    height: 22px;
    border-radius: 7px;
    background: var(--bg-input);
    color: var(--text-secondary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 650;
    flex-shrink: 0;
  }

  .tab-badge.internal {
    background: var(--accent-soft);
    color: var(--accent-text);
  }

  .tab-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .tab-title {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tab-tag {
    font-size: 10px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--bg-input);
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .tab-tag.blue {
    background: var(--accent-soft);
    color: var(--accent-text);
  }

  .tab-actions {
    display: flex;
    align-items: center;
    gap: 2px;
    opacity: 0;
    transition: opacity 0.16s ease;
  }

  .tab-row:hover .tab-actions {
    opacity: 1;
  }

  .tab-row.selected .tab-actions {
    opacity: 0.72;
  }

  .tab-row.selected:hover .tab-actions {
    opacity: 1;
  }

  .row-btn {
    width: 22px;
    height: 22px;
    border-radius: 6px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
  }

  .row-btn:hover {
    background: var(--bg-pill-hover);
    color: var(--accent-text);
  }

  .row-btn.close:hover {
    background: var(--danger-soft);
    color: var(--danger);
  }

  .side-nav-group {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding-top: 6px;
    border-top: 1px solid var(--border-hairline);
  }

  .side-nav-item {
    height: 31px;
    padding: 0 9px;
    border-radius: 9px;
    display: flex;
    align-items: center;
    gap: 9px;
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 500;
    text-align: left;
  }

  .side-nav-item:hover {
    background: var(--bg-pill-hover);
    color: var(--text-primary);
  }

  .side-nav-item.active {
    background: var(--accent-soft);
    color: var(--accent-text);
    font-weight: 600;
  }

  .side-nav-pill {
    margin-left: auto;
    font-size: 10.5px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--bg-input);
    color: var(--text-muted);
  }

  .side-nav-item.active .side-nav-pill {
    color: var(--accent-text);
  }

  .side-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-top: 8px;
    border-top: 1px solid var(--border-hairline);
  }

  .sleep-summary {
    font-size: 11px;
    color: var(--text-muted);
  }

  .new-tab-link {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 8px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 550;
    color: var(--accent-text);
  }

  .new-tab-link:hover {
    background: var(--accent-soft);
  }
</style>
