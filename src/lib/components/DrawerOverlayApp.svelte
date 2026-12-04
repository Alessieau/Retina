<script lang="ts">
  import { emit, listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { sound } from '../audio';
  import type { DrawerStatePayload, InternalRoute, TabFilter } from '../types';
  import SidebarDrawer from './SidebarDrawer.svelte';

  let statePayload = $state<DrawerStatePayload>({
    expanded: false,
    theme: 'light',
    accentColor: 'indigo',
    sidebarPinned: false,
    tabs: [],
    activeTabId: '',
    blockedTotal: 0,
    vaultUnlocked: false,
    tunnelMode: 'direct_doh',
    tunnelBadgeLabel: 'DoH',
    workingSetMb: 0,
    tabFilter: 'all',
    soundEnabled: true,
    soundVolume: 0.35,
  });

  let leaveTimer: ReturnType<typeof setTimeout> | null = null;

  $effect(() => {
    if (typeof document !== 'undefined') {
      document.documentElement.dataset.overlay = 'true';
      document.documentElement.dataset.theme = statePayload.theme;
      document.documentElement.dataset.accent = statePayload.accentColor || 'indigo';
    }
  });

  function sendAction(action: string, extra: Record<string, unknown> = {}) {
    void emit('gateway://drawer-action', { action, ...extra });
  }

  function handlePanelEnter() {
    if (leaveTimer) {
      clearTimeout(leaveTimer);
      leaveTimer = null;
    }
    sendAction('panel-pointer-confirm');
  }

  function handlePanelLeave() {
    if (leaveTimer) clearTimeout(leaveTimer);
    leaveTimer = setTimeout(() => {
      sendAction('hover-leave');
    }, 180);
  }

  onMount(() => {
    const onPointerDown = (e: PointerEvent) => {
      if (e.button !== 0) return;
      const target = e.target as HTMLElement | null;
      const pressEl = target?.closest('.spring-press') as HTMLElement | null;
      if (pressEl) {
        const rect = pressEl.getBoundingClientRect();
        if (rect.width > 0 && rect.height > 0) {
          const px = Math.max(0, Math.min(100, ((e.clientX - rect.left) / rect.width) * 100));
          const py = Math.max(0, Math.min(100, ((e.clientY - rect.top) / rect.height) * 100));
          pressEl.style.setProperty('--press-x', `${px.toFixed(1)}%`);
          pressEl.style.setProperty('--press-y', `${py.toFixed(1)}%`);
        }
      }
    };
    window.addEventListener('pointerdown', onPointerDown, true);

    let unlistenState: (() => void) | null = null;
    void listen<DrawerStatePayload>('gateway://drawer-state', (ev) => {
      statePayload = ev.payload;
      sound.setEnabled(ev.payload.soundEnabled);
      sound.setVolume(ev.payload.soundVolume);
    }).then((fn) => {
      unlistenState = fn;
      void emit('gateway://drawer-ready');
    });

    return () => {
      if (leaveTimer) clearTimeout(leaveTimer);
      window.removeEventListener('pointerdown', onPointerDown, true);
      if (unlistenState) unlistenState();
    };
  });
</script>

<div class="overlay-canvas">
  <SidebarDrawer
    tabs={statePayload.tabs}
    activeTabId={statePayload.activeTabId}
    sidebarPinned={statePayload.sidebarPinned}
    expanded={statePayload.expanded}
    floatingHost={true}
    tabFilter={statePayload.tabFilter}
    blockedTotal={statePayload.blockedTotal}
    vaultUnlocked={statePayload.vaultUnlocked}
    tunnelMode={statePayload.tunnelMode}
    tunnelBadgeLabel={statePayload.tunnelBadgeLabel}
    workingSetMb={statePayload.workingSetMb}
    onChangeFilter={(filter: TabFilter) => sendAction('set-filter', { filter })}
    onToggleSidebarMode={() => sendAction('toggle-sidebar-mode')}
    onCreateNewTab={() => sendAction('new-tab')}
    onSelectTab={(tabId: string) => sendAction('select-tab', { tabId })}
    onCloseTab={(tabId: string) => sendAction('close-tab', { tabId })}
    onSleepTab={(tabId: string) => sendAction('sleep-tab', { tabId })}
    onOpenInternal={(route: InternalRoute) => sendAction('open-internal', { route })}
    onPanelMouseEnter={handlePanelEnter}
    onPanelMouseMove={handlePanelEnter}
    onPanelMouseLeave={handlePanelLeave}
  />
</div>

<style>
  .overlay-canvas {
    position: relative;
    width: 100%;
    height: 100%;
    background: transparent;
    overflow: hidden;
    pointer-events: none;
  }
</style>
