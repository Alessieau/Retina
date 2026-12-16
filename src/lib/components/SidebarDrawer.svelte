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

  function smoothTabCollapse(node: Element, { duration = 280 }: { duration?: number } = {}) {
    const style = getComputedStyle(node);
    const height = parseFloat(style.height) || 38;
    return {
      duration,
      easing: cubicOut,
      css: (t: number) =>
        `height: ${(t * height).toFixed(2)}px; min-height: 0; opacity: ${t.toFixed(3)}; transform: translateX(${((1 - t) * -12).toFixed(1)}px); overflow: hidden; padding-top: 0; padding-bottom: 0; margin-top: 0; margin-bottom: 0;`,
    };
  }
</script>

<!-- Floating Satin Studio Navigation Drawer (Anti-Wireframe, Airy & Quiet) -->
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
    <span class="side-top-title">Tabs</span>
    <div class="side-top-actions">
      <button
        type="button"
        class="icon-pill spring-press"
        class:pinned={sidebarPinned}
        title={sidebarPinned
          ? 'Pinned mode — Switch to floating pill (Ctrl+B)'
          : 'Floating pill — Pin sidebar (Ctrl+B)'}
        onclick={onToggleSidebarMode}
      >
        <Icon name="pin" size={12.5} />
      </button>
      <button
        type="button"
        class="icon-pill contrast spring-press"
        title="New Tab (Ctrl+T)"
        onclick={onCreateNewTab}
      >
        <Icon name="plus" size={13.5} stroke={2.1} />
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
      All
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
      Active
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
      Sleeping
    </button>
  </div>

  {#if tabs.length > 3 || localQuery}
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
        placeholder="Filter tabs…"
      />
    </div>
  {/if}

  <div class="tab-list">
    {#each visibleTabs as tab (tab.id)}
      <div
        class="tab-row spring-press"
        class:selected={tab.id === activeTabId}
        class:sleeping={tab.sleeping}
        animate:flip={{ duration: 300, easing: cubicOut }}
        in:fly={{ y: 8, duration: 280, easing: cubicOut }}
        out:smoothTabCollapse={{ duration: 260 }}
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
        <span class="tab-dot" class:accent={tab.id === activeTabId}></span>

        <div class="tab-meta">
          <span class="tab-title">{tab.title}</span>
          {#if tab.sleeping}
            <span class="tab-state">Asleep</span>
          {/if}
        </div>

        <div class="tab-actions">
          {#if !tab.isInternal && !tab.sleeping}
            <button
              type="button"
              class="row-btn spring-press"
              title="Sleep tab (0 MB)"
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
            title="Close tab"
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
    <button
      type="button"
      class="side-nav-item spring-press"
      class:active={activeTab?.isInternal && activeTab.internalRoute === 'shield'}
      onclick={() => {
        sound.playClick();
        onOpenInternal('shield');
      }}
    >
      <span>Web Shield</span>
      <span class="side-nav-meta">{blockedTotal > 0 ? blockedTotal : 'Active'} ↗</span>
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
      <span>Password Vault</span>
      <span class="side-nav-meta">{vaultUnlocked ? 'Unlocked' : 'Locked'} ↗</span>
    </button>

    <button
      type="button"
      class="side-nav-item spring-press"
      class:active={activeTab?.isInternal && activeTab.internalRoute === 'network'}
      onclick={() => {
        sound.playClick();
        onOpenInternal('network');
      }}
    >
      <span>Network & {tunnelMode === 'tor' ? 'Tor' : 'DNS'}</span>
      <span class="side-nav-meta">{tunnelBadgeLabel} ↗</span>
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
      <span>Settings</span>
      <span class="side-nav-meta mono">{workingSetMb.toFixed(0)} MB ↗</span>
    </button>
  </div>
</aside>

<style>
  .drawer-panel {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 260px;
    padding: 16px 14px 14px;
    border-radius: 20px;
    background: var(--bg-sidebar);
    backdrop-filter: blur(32px) saturate(165%);
    -webkit-backdrop-filter: blur(32px) saturate(165%);
    border: 1px solid var(--border-hairline);
    box-shadow: var(--shadow-panel);
    display: flex;
    flex-direction: column;
    gap: 12px;
    transform-origin: left center;
    opacity: 0;
    visibility: hidden;
    pointer-events: none;
    transform: translateX(-18px) scale(0.95);
    will-change: transform, opacity;
    transition:
      transform 0.54s var(--spring-slime),
      opacity 0.38s var(--spring-fluid),
      visibility 0s linear 0.54s;
  }

  .drawer-panel.floating-host {
    left: 4px;
    top: 4px;
    bottom: 8px;
    backdrop-filter: none;
    -webkit-backdrop-filter: none;
  }

  .drawer-panel.expanded {
    opacity: 1;
    visibility: visible;
    pointer-events: auto;
    transform: translateX(0) scale(1);
    transition:
      transform 0.54s var(--spring-slime),
      opacity 0.38s var(--spring-fluid),
      visibility 0s linear 0s;
  }

  .side-top-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 4px;
  }

  .side-top-title {
    font-family: var(--font-display);
    font-size: 16px;
    font-weight: 700;
    letter-spacing: -0.03em;
    color: var(--text-primary);
  }

  .side-top-actions {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .icon-pill {
    width: 28px;
    height: 28px;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-input);
    color: var(--text-secondary);
  }

  .icon-pill:hover {
    color: var(--text-primary);
    background: var(--bg-pill-hover);
  }

  .icon-pill.pinned {
    background: var(--accent-soft);
    color: var(--accent-text);
  }

  .icon-pill.contrast {
    background: var(--text-primary);
    color: var(--ink-inverse);
  }

  .icon-pill.contrast:hover {
    background: var(--accent);
    color: var(--accent-on);
  }

  .segmented {
    position: relative;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    padding: 3px;
    border-radius: 999px;
    background: var(--bg-input);
  }

  .seg-thumb {
    position: absolute;
    top: 3px;
    left: 3px;
    width: calc((100% - 6px) / 3);
    height: calc(100% - 6px);
    border-radius: 999px;
    background: var(--bg-panel);
    box-shadow: var(--shadow-thumb);
    transition: transform 0.48s var(--spring-slime);
    pointer-events: none;
  }

  .seg-btn {
    position: relative;
    z-index: 1;
    padding: 4.5px 4px;
    font-size: 11.5px;
    font-weight: 500;
    color: var(--text-secondary);
    transition: color 0.2s ease;
  }

  .seg-btn.active {
    color: var(--text-primary);
    font-weight: 600;
  }

  .side-search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    height: 32px;
    border-radius: 999px;
    background: var(--bg-input);
    color: var(--text-muted);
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

  .tab-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .tab-row {
    height: 38px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 10px 0 12px;
    border-radius: 999px;
    cursor: pointer;
    flex-shrink: 0;
  }

  .tab-row:hover {
    background: var(--bg-pill-hover);
  }

  .tab-row.selected {
    background: var(--bg-tab-selected);
    color: var(--text-tab-selected);
  }

  .tab-row.sleeping {
    opacity: 0.52;
  }

  .tab-dot {
    width: 5.5px;
    height: 5.5px;
    border-radius: 50%;
    background: var(--text-muted);
    opacity: 0.45;
    flex-shrink: 0;
  }

  .tab-dot.accent {
    background: var(--accent-bright);
    opacity: 1;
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
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tab-row.selected .tab-title {
    font-weight: 600;
  }

  .tab-state {
    font-size: 10.5px;
    opacity: 0.65;
    flex-shrink: 0;
  }

  .tab-actions {
    display: flex;
    align-items: center;
    gap: 2px;
    opacity: 0;
    transition: opacity 0.16s ease;
  }

  .tab-row:hover .tab-actions,
  .tab-row.selected:hover .tab-actions {
    opacity: 1;
  }

  .row-btn {
    width: 22px;
    height: 22px;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: inherit;
    opacity: 0.65;
  }

  .row-btn:hover {
    opacity: 1;
    background: rgba(128, 128, 134, 0.22);
  }

  .side-nav-group {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-top: 10px;
    border-top: 1px solid var(--border-hairline);
  }

  .side-nav-item {
    height: 32px;
    padding: 0 10px;
    border-radius: 10px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    color: var(--text-secondary);
    font-size: 12.5px;
    font-weight: 500;
    text-align: left;
  }

  .side-nav-item:hover {
    background: var(--bg-pill-hover);
    color: var(--text-primary);
  }

  .side-nav-item.active {
    color: var(--text-primary);
    font-weight: 600;
    background: var(--bg-input);
  }

  .side-nav-meta {
    font-size: 11.5px;
    color: var(--text-muted);
  }
</style>
