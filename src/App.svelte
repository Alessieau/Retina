<script lang="ts">
  import { emit, listen } from '@tauri-apps/api/event';
  import { onMount, tick } from 'svelte';
  import { cubicOut } from 'svelte/easing';
  import { fade } from 'svelte/transition';
  import { sound } from './lib/audio';
  import { ipc } from './lib/ipc';
  import type {
    AdBlockStats,
    AppSettings,
    BrowserTab,
    DrawerStatePayload,
    InternalRoute,
    MemoryTelemetry,
    NetworkStatus,
    TabFilter,
    VaultStatus,
    ViewportRect,
  } from './lib/types';
  import Icon from './lib/components/Icon.svelte';
  import NetworkView from './lib/components/NetworkView.svelte';
  import OrganicBackdrop from './lib/components/OrganicBackdrop.svelte';
  import SettingsView from './lib/components/SettingsView.svelte';
  import ShieldView from './lib/components/ShieldView.svelte';
  import SidebarDrawer from './lib/components/SidebarDrawer.svelte';
  import SlimeLoader from './lib/components/SlimeLoader.svelte';
  import StartPage from './lib/components/StartPage.svelte';
  import TrafficLights from './lib/components/TrafficLights.svelte';
  import VaultView from './lib/components/VaultView.svelte';

  let stageEl = $state<HTMLElement | null>(null);
  let omnibarEl = $state<HTMLInputElement | null>(null);

  let tabs = $state<BrowserTab[]>([
    {
      id: 'home-1',
      title: 'Start Page',
      url: 'gateway://start',
      isInternal: true,
      internalRoute: 'start',
      sleeping: false,
      loading: false,
      blockedCount: 0,
      lastActiveAt: Date.now(),
      faviconText: 'G',
      accentHue: 200,
      canGoBack: false,
      canGoForward: false,
    },
  ]);

  let activeTabId = $state('home-1');
  let previousTabId = $state<string | null>(null);
  let tabFilter = $state<TabFilter>('all');
  let tabQuery = $state('');
  let omnibarValue = $state('');
  let wakingTabId = $state<string | null>(null);

  // Floating Slim Bubble Dock state: auto-expands smoothly on hover (Bubble mode) or stays fixed (Static mode)
  let bubbleHovered = $state(false);
  let bubbleLeaveTimer: ReturnType<typeof setTimeout> | null = null;
  let bubbleReappearTimer: ReturnType<typeof setTimeout> | null = null;
  let bubblePillCooldown = $state(false);
  let hoveredFromOverlay = $state(false);
  let dockPointerConfirmed = $state(false);
  let overlayWatchdogTimer: ReturnType<typeof setTimeout> | null = null;
  let stageDims = $state({ left: 6, top: 46, height: 600 });

  interface ContextMenuState {
    open: boolean;
    x: number;
    y: number;
    tabId: string | null;
  }
  let ctxMenu = $state<ContextMenuState>({
    open: false,
    x: 0,
    y: 0,
    tabId: null,
  });

  let settings = $state<AppSettings>({
    theme: 'light',
    soundEnabled: true,
    soundVolume: 0.35,
    autoSleepMinutes: 5,
    searchEngine: 'duckduckgo',
    ephemeralSession: true,
    sidebarOpen: true,
    sidebarPinned: false,
    accentColor: 'indigo',
    wallpaperMode: 'minimal',
    customWallpaper: '',
    designEpoch: 2,
  });

  let adblock = $state<AdBlockStats>({
    enabled: true,
    cosmeticEnabled: true,
    stripTrackingParams: true,
    fingerprintShield: true,
    totalBlocked: 0,
    rulesLoaded: 0,
    communityListsActive: false,
    lastUpdatedTs: null,
    recentBlocked: [],
    dailyBuckets: new Array(56).fill(0),
  });

  let vault = $state<VaultStatus>({
    enabled: true,
    initialized: false,
    unlocked: false,
    entryCount: 0,
    autoLockSeconds: 300,
    clipboardClearSeconds: 20,
    cipherLabel: 'XChaCha20-Poly1305',
    kdfLabel: 'Argon2id',
  });

  let network = $state<NetworkStatus>({
    config: {
      enabled: true,
      mode: 'direct_doh',
      dohProvider: 'mullvad',
      customProxyUrl: '',
      torPort: 9050,
      blockWebRtcLeak: true,
    },
    relayPort: 0,
    relayActive: true,
    torDetected: false,
    dohQueriesHandled: 0,
    proxiedConnections: 0,
    lastExitIp: null,
    lastExitCountry: null,
    lastCheckError: null,
  });

  let telemetry = $state<MemoryTelemetry>({
    workingSetMb: 0,
    privateBytesMb: 0,
    activeWebviews: 0,
    sleepingTabs: 0,
    estimatedSavedMb: 0,
    processes: [],
  });

  const activeTab = $derived(tabs.find((t) => t.id === activeTabId) ?? tabs[0]);

  const activeWebTab = $derived(
    activeTab && !activeTab.isInternal
      ? activeTab
      : tabs.find((t) => !t.isInternal && !t.sleeping) ?? null,
  );

  // Pre-warm overlay as soon as navigating to any Web tab; show pill once loaded
  const drawerOverlayActive = $derived(
    Boolean(
      activeTab &&
        !activeTab.isInternal &&
        !activeTab.sleeping &&
        !activeTab.errorMsg &&
        !settings.sidebarPinned,
    ),
  );

  const isWebOverlayBubbleMode = $derived(
    Boolean(drawerOverlayActive && !activeTab?.loading),
  );

  const isLocalDrawerExpanded = $derived(
    !drawerOverlayActive && (settings.sidebarPinned || bubbleHovered),
  );

  const shouldShowNativeBubble = $derived(
    Boolean(isWebOverlayBubbleMode && !bubbleHovered && !bubblePillCooldown && !ctxMenu.open),
  );

  function getAccentRgb(palette: AppSettings['accentColor'], dark: boolean): [number, number, number] {
    switch (palette) {
      case 'amber':
        return dark ? [230, 255, 0] : [197, 220, 0];
      case 'emerald':
        return dark ? [52, 211, 153] : [5, 150, 105];
      case 'plum':
        return dark ? [167, 139, 250] : [124, 58, 237];
      case 'graphite':
        return dark ? [248, 248, 247] : [11, 11, 11];
      case 'indigo':
      default:
        return dark ? [61, 90, 254] : [43, 69, 255];
    }
  }

  const visibleTabs = $derived.by(() => {
    const q = tabQuery.trim().toLowerCase();
    return tabs.filter((t) => {
      if (tabFilter === 'active' && t.sleeping) return false;
      if (tabFilter === 'sleeping' && !t.sleeping) return false;
      if (!q) return true;
      return t.title.toLowerCase().includes(q) || t.url.toLowerCase().includes(q);
    });
  });

  const tunnelBadgeLabel = $derived.by(() => {
    if (!network.config.enabled) return 'Direct';
    if (network.config.mode === 'tor') return 'Tor';
    if (network.config.mode === 'custom_proxy') return 'Proxy';
    return 'DoH';
  });

  const ctxTargetTab = $derived(
    ctxMenu.tabId ? tabs.find((t) => t.id === ctxMenu.tabId) ?? null : null,
  );

  let safetyRevealTimer: ReturnType<typeof setTimeout> | null = null;
  let lastSyncedWidth = 0;

  $effect(() => {
    if (typeof document !== 'undefined') {
      document.documentElement.dataset.theme = settings.theme;
      document.documentElement.dataset.accent = settings.accentColor || 'indigo';
    }
  });

  $effect(() => {
    const visible = shouldShowNativeBubble;
    const darkTheme = settings.theme === 'dark';
    const accentRgb = getAccentRgb(settings.accentColor, darkTheme);
    const sample = visibleTabs.slice(0, 8);
    const activeIdx = Math.max(
      0,
      sample.findIndex((t) => t.id === activeTabId),
    );
    let sleepingMask = 0;
    sample.forEach((t, idx) => {
      if (t.sleeping) sleepingMask |= 1 << idx;
    });
    const dims = stageDims;
    void ipc.syncFloatingBubble({
      visible,
      darkTheme,
      tabCount: sample.length,
      activeIdx,
      sleepingMask,
      accentRgb,
      stageLeft: dims.left,
      stageTop: dims.top,
      stageHeight: dims.height,
    });
  });

  $effect(() => {
    const active = drawerOverlayActive;
    const expanded = isWebOverlayBubbleMode && bubbleHovered;
    const dims = stageDims;
    void ipc.syncDrawerOverlay({
      active,
      ignoreCursor: !expanded || ctxMenu.open,
      stageLeft: dims.left,
      stageTop: dims.top,
      stageHeight: dims.height,
    });

    const payload: DrawerStatePayload = {
      expanded,
      theme: settings.theme,
      accentColor: settings.accentColor,
      sidebarPinned: settings.sidebarPinned,
      tabs: $state.snapshot(tabs),
      activeTabId,
      blockedTotal: adblock.totalBlocked,
      vaultUnlocked: vault.unlocked,
      tunnelMode: network.config.mode,
      tunnelBadgeLabel,
      workingSetMb: telemetry.workingSetMb,
      tabFilter,
      soundEnabled: settings.soundEnabled,
      soundVolume: settings.soundVolume,
    };
    void emit('gateway://drawer-state', payload);
  });

  function handleChromeMouseDown(e: MouseEvent) {
    if (e.button !== 0) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest('button, input, textarea, select, a, [role="button"], [role="toolbar"]')) {
      return;
    }
    void ipc.windowStartDrag();
  }

  function handleChromeDblClick(e: MouseEvent) {
    const target = e.target as HTMLElement | null;
    if (target?.closest('button, input, textarea, select, a, [role="button"], [role="toolbar"]')) {
      return;
    }
    void ipc.windowToggleMaximize();
  }

  function clearBubbleReappear() {
    if (bubbleReappearTimer) {
      clearTimeout(bubbleReappearTimer);
      bubbleReappearTimer = null;
    }
    bubblePillCooldown = false;
  }

  function startBubbleReappearCooldown() {
    clearBubbleReappear();
    bubblePillCooldown = true;
    bubbleReappearTimer = setTimeout(() => {
      bubblePillCooldown = false;
    }, 460);
  }

  function clearOverlayWatchdog() {
    if (overlayWatchdogTimer) {
      clearTimeout(overlayWatchdogTimer);
      overlayWatchdogTimer = null;
    }
  }

  function collapseOverlayNow() {
    dockPointerConfirmed = false;
    hoveredFromOverlay = false;
    clearOverlayWatchdog();
    if (bubbleLeaveTimer) {
      clearTimeout(bubbleLeaveTimer);
      bubbleLeaveTimer = null;
    }
    if (bubbleHovered) {
      bubbleHovered = false;
      if (isWebOverlayBubbleMode) {
        startBubbleReappearCooldown();
      }
    }
  }

  function scheduleOverlayWatchdog() {
    clearOverlayWatchdog();
    overlayWatchdogTimer = setTimeout(async () => {
      if (!hoveredFromOverlay || dockPointerConfirmed || settings.sidebarPinned || !bubbleHovered) {
        return;
      }
      const inside = await ipc.isCursorInRect(0, stageDims.top - 4, 276, stageDims.top + stageDims.height + 6);
      if (!inside && !dockPointerConfirmed && !settings.sidebarPinned) {
        collapseOverlayNow();
      } else if (bubbleHovered && !dockPointerConfirmed && !settings.sidebarPinned) {
        scheduleOverlayWatchdog();
      }
    }, 340);
  }

  function handleBubbleEnter() {
    dockPointerConfirmed = true;
    hoveredFromOverlay = false;
    clearOverlayWatchdog();
    clearBubbleReappear();
    if (bubbleLeaveTimer) {
      clearTimeout(bubbleLeaveTimer);
      bubbleLeaveTimer = null;
    }
    if (!bubbleHovered) {
      bubbleHovered = true;
    }
  }

  function handleOverlayBubbleEnter() {
    if (settings.sidebarPinned || !isWebOverlayBubbleMode) return;
    if (bubbleLeaveTimer) {
      clearTimeout(bubbleLeaveTimer);
      bubbleLeaveTimer = null;
    }
    clearBubbleReappear();
    if (!bubbleHovered) {
      hoveredFromOverlay = true;
      dockPointerConfirmed = false;
      bubbleHovered = true;
      scheduleOverlayWatchdog();
    }
  }

  function handleBubbleLeave() {
    dockPointerConfirmed = false;
    hoveredFromOverlay = false;
    clearOverlayWatchdog();
    if (settings.sidebarPinned) return;
    if (bubbleLeaveTimer) clearTimeout(bubbleLeaveTimer);
    bubbleLeaveTimer = setTimeout(() => {
      bubbleHovered = false;
      if (isWebOverlayBubbleMode) {
        startBubbleReappearCooldown();
      }
    }, 200);
  }

  function toggleSidebarMode() {
    const nextPinned = !settings.sidebarPinned;
    sound.playClick(nextPinned ? 1.1 : 0.94);
    clearOverlayWatchdog();
    clearBubbleReappear();
    if (bubbleLeaveTimer) {
      clearTimeout(bubbleLeaveTimer);
      bubbleLeaveTimer = null;
    }
    bubbleHovered = false;
    hoveredFromOverlay = false;
    dockPointerConfirmed = false;
    settings = { ...settings, sidebarOpen: true, sidebarPinned: nextPinned };
    void ipc.saveSettings(settings);
    syncWebviewDuringTransition();
  }

  function openContextMenu(e: MouseEvent, tabId: string | null = null) {
    const target = e.target as HTMLElement | null;
    if (target?.closest('input, textarea')) return;
    e.preventDefault();
    e.stopPropagation();
    sound.playClick(1.08);
    const menuWidth = 234;
    const menuHeight = tabId ? 316 : 254;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const x = Math.min(e.clientX, Math.max(8, vw - menuWidth - 10));
    const y = Math.min(e.clientY, Math.max(8, vh - menuHeight - 10));
    ctxMenu = { open: true, x, y, tabId };
  }

  function closeContextMenu() {
    if (ctxMenu.open) {
      ctxMenu = { ...ctxMenu, open: false };
    }
  }

  function getStageRect(): ViewportRect {
    if (!stageEl) return { x: 86, y: 68, width: 800, height: 600 };
    const r = stageEl.getBoundingClientRect();
    return {
      x: Math.round(r.left) + 1,
      y: Math.round(r.top) + 1,
      width: Math.max(200, Math.round(r.width) - 2),
      height: Math.max(200, Math.round(r.height) - 2),
    };
  }

  function syncWebviewDuringTransition() {
    const start = performance.now();
    const step = () => {
      if (activeTab && !activeTab.isInternal && !activeTab.sleeping && stageEl) {
        const rect = getStageRect();
        if (Math.abs(rect.width - lastSyncedWidth) >= 2 || performance.now() - start > 660) {
          lastSyncedWidth = rect.width;
          void ipc.resizeActiveWebview(activeTab.id, rect);
        }
      }
      if (performance.now() - start < 760) {
        requestAnimationFrame(step);
      }
    };
    requestAnimationFrame(step);
  }

  function formatDisplayUrl(tab: BrowserTab | undefined): string {
    if (!tab) return '';
    if (tab.isInternal && tab.internalRoute === 'start') return '';
    return tab.url;
  }

  function resolveUserInputToUrl(input: string): string {
    const raw = input.trim();
    if (!raw) return 'gateway://start';
    if (raw.startsWith('gateway://')) return raw;
    if (/^https?:\/\//i.test(raw)) return raw;
    if (!raw.includes(' ') && (raw.includes('.') || raw.startsWith('localhost'))) {
      return `https://${raw}`;
    }
    const q = encodeURIComponent(raw);
    switch (settings.searchEngine) {
      case 'startpage':
        return `https://www.startpage.com/sp/search?query=${q}`;
      case 'brave':
        return `https://search.brave.com/search?q=${q}`;
      case 'qwant':
        return `https://www.qwant.com/?q=${q}`;
      default:
        return `https://duckduckgo.com/?q=${q}`;
    }
  }

  function hostFaviconText(url: string): string {
    try {
      const h = new URL(url).hostname.replace(/^www\./, '');
      return (h[0] || 'W').toUpperCase();
    } catch {
      return 'W';
    }
  }

  function hostTitleFromUrl(url: string): string {
    try {
      return new URL(url).hostname.replace(/^www\./, '') || url;
    } catch {
      return url;
    }
  }

  function scheduleSafetyReveal(tabId: string) {
    if (safetyRevealTimer) clearTimeout(safetyRevealTimer);
    safetyRevealTimer = setTimeout(() => {
      const t = tabs.find((x) => x.id === tabId);
      if (t && t.loading && !t.isInternal) {
        t.loading = false;
        wakingTabId = null;
        if (activeTabId === tabId) {
          void ipc.revealIfActive(tabId);
        }
      }
    }, 4500);
  }

  async function selectTab(tabId: string) {
    const target = tabs.find((t) => t.id === tabId);
    if (!target) return;

    const wasSleeping = target.sleeping;
    if (activeTabId !== tabId) {
      previousTabId = activeTabId;
    }
    activeTabId = tabId;
    target.lastActiveAt = Date.now();
    omnibarValue = formatDisplayUrl(target);

    if (target.isInternal) {
      sound.playClick();
      await ipc.hideAllWebviews();
      return;
    }

    if (wasSleeping) {
      target.sleeping = false;
      target.loading = true;
      target.errorMsg = null;
      wakingTabId = target.id;
      sound.playWake();
      scheduleSafetyReveal(target.id);
    } else {
      sound.playClick();
    }

    await tick();
    try {
      await ipc.openOrFocusTab(target.id, target.url, getStageRect(), !target.loading);
    } catch (err) {
      target.loading = false;
      target.errorMsg = String(err);
    }
  }

  async function navigateCurrentOrUrl(rawInput: string) {
    const resolved = resolveUserInputToUrl(rawInput);

    if (resolved.startsWith('gateway://')) {
      const route = resolved.replace('gateway://', '') as InternalRoute;
      openInternalRoute(route);
      return;
    }

    const cur = tabs.find((t) => t.id === activeTabId);
    if (!cur) return;

    const wasInternal = cur.isInternal;
    cur.isInternal = false;
    cur.internalRoute = undefined;
    cur.sleeping = false;
    cur.loading = true;
    cur.errorMsg = null;
    cur.url = resolved;
    cur.title = hostTitleFromUrl(resolved);
    cur.faviconText = hostFaviconText(resolved);
    cur.lastActiveAt = Date.now();
    omnibarValue = resolved;
    wakingTabId = null;

    scheduleSafetyReveal(cur.id);
    await tick();

    try {
      if (wasInternal) {
        await ipc.openOrFocusTab(cur.id, resolved, getStageRect(), false);
      } else {
        try {
          const clean = await ipc.navigateTab(cur.id, resolved);
          cur.url = clean;
          omnibarValue = clean;
        } catch {
          await ipc.openOrFocusTab(cur.id, resolved, getStageRect(), false);
        }
      }
    } catch (err) {
      cur.loading = false;
      cur.errorMsg = String(err);
    }
  }

  function createNewTab(initialUrl?: string) {
    const id = `t_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 6)}`;
    const isWeb = Boolean(initialUrl && !initialUrl.startsWith('gateway://'));
    const newTab: BrowserTab = {
      id,
      title: isWeb ? hostTitleFromUrl(initialUrl!) : 'Start Page',
      url: initialUrl || 'gateway://start',
      isInternal: !isWeb,
      internalRoute: isWeb ? undefined : 'start',
      sleeping: false,
      loading: isWeb,
      blockedCount: 0,
      lastActiveAt: Date.now(),
      faviconText: isWeb ? hostFaviconText(initialUrl!) : 'G',
      accentHue: 200,
      canGoBack: false,
      canGoForward: false,
    };

    tabs = [...tabs, newTab];
    sound.playWake();
    void selectTab(id);
    if (!isWeb) {
      setTimeout(() => omnibarEl?.focus(), 60);
    } else {
      scheduleSafetyReveal(id);
    }
  }

  function openInternalRoute(route: InternalRoute) {
    const cur = tabs.find((t) => t.id === activeTabId);
    if (cur && cur.isInternal && cur.internalRoute === route && previousTabId) {
      const back = tabs.find((t) => t.id === previousTabId);
      if (back) {
        void selectTab(back.id);
        return;
      }
    }

    const labelMap: Record<InternalRoute, string> = {
      start: 'Start Page',
      shield: 'Web Shield',
      vault: 'Password Vault',
      network: 'Network & DNS',
      settings: 'Settings & Memory',
    };

    const existing = tabs.find((t) => t.isInternal && t.internalRoute === route);
    if (existing) {
      void selectTab(existing.id);
      return;
    }

    if (cur && cur.isInternal) {
      cur.internalRoute = route;
      cur.url = `gateway://${route}`;
      cur.title = labelMap[route];
      cur.faviconText = route === 'vault' ? 'V' : route === 'shield' ? 'S' : route === 'network' ? 'N' : 'G';
      omnibarValue = formatDisplayUrl(cur);
      void ipc.hideAllWebviews();
      return;
    }

    const id = `int_${route}_${Date.now().toString(36)}`;
    tabs = [
      ...tabs,
      {
        id,
        title: labelMap[route],
        url: `gateway://${route}`,
        isInternal: true,
        internalRoute: route,
        sleeping: false,
        loading: false,
        blockedCount: 0,
        lastActiveAt: Date.now(),
        faviconText: labelMap[route][0],
        accentHue: 200,
        canGoBack: false,
        canGoForward: false,
      },
    ];
    void selectTab(id);
  }

  async function sleepTabById(tabId: string) {
    const t = tabs.find((x) => x.id === tabId);
    if (!t || t.isInternal || t.sleeping) return;

    sound.playSleep();
    t.sleeping = true;
    t.loading = false;
    void ipc.sleepTab(tabId);

    if (activeTabId === tabId) {
      const fallback = tabs.find((x) => x.id !== tabId && !x.sleeping);
      if (fallback) {
        await selectTab(fallback.id);
      } else {
        openInternalRoute('start');
      }
    }
    setTimeout(() => void refreshTelemetry(), 400);
  }

  async function sleepAllInactiveTabs() {
    for (const t of tabs) {
      if (t.id !== activeTabId && !t.isInternal && !t.sleeping) {
        t.sleeping = true;
        t.loading = false;
        void ipc.sleepTab(t.id);
      }
    }
    setTimeout(() => void refreshTelemetry(), 400);
  }

  async function closeTabById(tabId: string) {
    sound.playClick(0.92);
    const idx = tabs.findIndex((t) => t.id === tabId);
    if (idx === -1) return;

    const remaining = tabs.filter((t) => t.id !== tabId);

    if (remaining.length === 0) {
      const fresh: BrowserTab = {
        id: `home_${Date.now().toString(36)}`,
        title: 'Start Page',
        url: 'gateway://start',
        isInternal: true,
        internalRoute: 'start',
        sleeping: false,
        loading: false,
        blockedCount: 0,
        lastActiveAt: Date.now(),
        faviconText: 'G',
        accentHue: 200,
        canGoBack: false,
        canGoForward: false,
      };
      tabs = [fresh];
      void selectTab(fresh.id);
    } else {
      tabs = remaining;
      if (activeTabId === tabId) {
        const nextIdx = Math.min(idx, remaining.length - 1);
        void selectTab(remaining[nextIdx].id);
      }
    }

    void ipc.closeTab(tabId).finally(() => {
      setTimeout(() => void refreshTelemetry(), 720);
    });
  }

  async function burnSession() {
    await ipc.wipeEphemeralData();
    const fresh: BrowserTab = {
      id: `home_${Date.now().toString(36)}`,
      title: 'Session Cleared',
      url: 'gateway://start',
      isInternal: true,
      internalRoute: 'start',
      sleeping: false,
      loading: false,
      blockedCount: 0,
      lastActiveAt: Date.now(),
      faviconText: 'G',
      accentHue: 200,
      canGoBack: false,
      canGoForward: false,
    };
    tabs = [fresh];
    activeTabId = fresh.id;
    omnibarValue = '';
    await refreshAllStatus();
  }

  async function toggleTheme() {
    const nextTheme = settings.theme === 'light' ? 'dark' : 'light';
    sound.playClick(nextTheme === 'light' ? 1.12 : 0.94);
    settings = await ipc.saveSettings({ ...settings, theme: nextTheme });
  }

  async function toggleSound() {
    const next = !settings.soundEnabled;
    sound.setEnabled(next);
    if (next) sound.playToggle(true);
    settings = await ipc.saveSettings({ ...settings, soundEnabled: next });
  }

  async function refreshTelemetry() {
    const activeWebviews = tabs.filter((t) => !t.isInternal && !t.sleeping).length;
    const sleepingTabs = tabs.filter((t) => t.sleeping).length;
    telemetry = await ipc.getMemoryTelemetry(activeWebviews, sleepingTabs);
  }

  async function refreshAllStatus() {
    const [cfg, adb, vlt, net] = await Promise.all([
      ipc.getSettings(),
      ipc.getAdblockStats(),
      ipc.getVaultStatus(),
      ipc.getNetworkStatus(),
    ]);
    settings = cfg;
    sound.setEnabled(cfg.soundEnabled);
    sound.setVolume(cfg.soundVolume);
    adblock = adb;
    vault = vlt;
    network = net;
    await refreshTelemetry();
  }

  function handleOmnibarSubmit(e: SubmitEvent) {
    e.preventDefault();
    sound.playWake();
    void navigateCurrentOrUrl(omnibarValue);
    omnibarEl?.blur();
  }

  onMount(() => {
    omnibarValue = formatDisplayUrl(activeTab);
    void refreshAllStatus();

    const updateStageDims = () => {
      if (!stageEl) return;
      const r = stageEl.getBoundingClientRect();
      stageDims = { left: r.left, top: r.top, height: r.height };
    };
    updateStageDims();

    const ro = new ResizeObserver(() => {
      updateStageDims();
      if (activeTab && !activeTab.isInternal && !activeTab.sleeping) {
        void ipc.resizeActiveWebview(activeTab.id, getStageRect());
      }
    });
    if (stageEl) ro.observe(stageEl);

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        closeContextMenu();
      } else if (e.ctrlKey && (e.key === 'l' || e.key === 'k')) {
        e.preventDefault();
        omnibarEl?.focus();
        omnibarEl?.select();
      } else if (e.ctrlKey && e.key === 't') {
        e.preventDefault();
        createNewTab();
      } else if (e.ctrlKey && e.key === 'b') {
        e.preventDefault();
        toggleSidebarMode();
      } else if (e.ctrlKey && e.key === 'w') {
        e.preventDefault();
        void closeTabById(activeTabId);
      }
    };
    const onGlobalClick = () => closeContextMenu();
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
      if (target?.closest('button, [role="button"], .bento-card, .tab-row, .app-tile')) {
        const bloom = document.createElement('span');
        bloom.className = 'gateway-leftclick-bloom';
        bloom.style.left = `${e.clientX}px`;
        bloom.style.top = `${e.clientY}px`;
        document.body.appendChild(bloom);
        bloom.addEventListener('animationend', () => bloom.remove(), { once: true });
        setTimeout(() => bloom.remove(), 460);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('click', onGlobalClick);
    window.addEventListener('pointerdown', onPointerDown, true);

    const unlisteners: Array<() => void> = [];
    void listen<{ tabId: string; title: string }>('gateway://tab-title', (ev) => {
      const t = tabs.find((x) => x.id === ev.payload.tabId);
      if (t && ev.payload.title) {
        t.title = ev.payload.title;
      }
    }).then((u) => unlisteners.push(u));

    void listen<{
      tabId: string;
      url: string;
      event: string;
      canGoBack: boolean;
      canGoForward: boolean;
    }>('gateway://tab-load', (ev) => {
      const t = tabs.find((x) => x.id === ev.payload.tabId);
      if (!t) return;
      t.url = ev.payload.url;
      t.faviconText = hostFaviconText(ev.payload.url);
      t.canGoBack = ev.payload.canGoBack;
      t.canGoForward = ev.payload.canGoForward;
      if (activeTabId === t.id) {
        omnibarValue = ev.payload.url;
      }
      if (ev.payload.event === 'started') {
        t.loading = true;
      } else if (ev.payload.event === 'finished') {
        t.loading = false;
        if (wakingTabId === t.id) wakingTabId = null;
      }
    }).then((u) => unlisteners.push(u));

    void listen<{ tabId: string; url: string; canGoBack: boolean; canGoForward: boolean }>(
      'gateway://tab-source',
      (ev) => {
        const t = tabs.find((x) => x.id === ev.payload.tabId);
        if (!t) return;
        t.url = ev.payload.url;
        t.canGoBack = ev.payload.canGoBack;
        t.canGoForward = ev.payload.canGoForward;
        if (activeTabId === t.id) {
          omnibarValue = ev.payload.url;
        }
      },
    ).then((u) => unlisteners.push(u));

    void listen<string>('gateway://tab-blocked', (ev) => {
      const t = tabs.find((x) => x.id === ev.payload);
      if (t) t.blockedCount += 1;
      adblock.totalBlocked += 1;
    }).then((u) => unlisteners.push(u));

    void listen<{ url: string }>('gateway://new-tab-request', (ev) => {
      createNewTab(ev.payload.url);
    }).then((u) => unlisteners.push(u));

    void listen('gateway://bubble-hover-enter', () => {
      handleOverlayBubbleEnter();
    }).then((u) => unlisteners.push(u));

    void listen('gateway://drawer-ready', () => {
      const active = isWebOverlayBubbleMode;
      const expanded = active && bubbleHovered;
      const payload: DrawerStatePayload = {
        expanded,
        theme: settings.theme,
        accentColor: settings.accentColor,
        sidebarPinned: settings.sidebarPinned,
        tabs: $state.snapshot(tabs),
        activeTabId,
        blockedTotal: adblock.totalBlocked,
        vaultUnlocked: vault.unlocked,
        tunnelMode: network.config.mode,
        tunnelBadgeLabel,
        workingSetMb: telemetry.workingSetMb,
        tabFilter,
        soundEnabled: settings.soundEnabled,
        soundVolume: settings.soundVolume,
      };
      void emit('gateway://drawer-state', payload);
    }).then((u) => unlisteners.push(u));

    void listen<{
      action: string;
      tabId?: string;
      route?: InternalRoute;
      filter?: TabFilter;
    }>('gateway://drawer-action', (ev) => {
      const p = ev.payload;
      if (p.action === 'panel-pointer-confirm') {
        dockPointerConfirmed = true;
        hoveredFromOverlay = false;
        clearOverlayWatchdog();
      } else if (p.action === 'hover-leave') {
        collapseOverlayNow();
      } else if (p.action === 'toggle-sidebar-mode') {
        toggleSidebarMode();
        void ipc.focusMainWindow();
      } else if (p.action === 'new-tab') {
        bubbleHovered = false;
        createNewTab();
        void ipc.focusMainWindow();
      } else if (p.action === 'select-tab' && p.tabId) {
        const picked = tabs.find((t) => t.id === p.tabId);
        void selectTab(p.tabId);
        if (picked?.isInternal) {
          bubbleHovered = false;
          void ipc.focusMainWindow();
        }
      } else if (p.action === 'close-tab' && p.tabId) {
        void closeTabById(p.tabId);
      } else if (p.action === 'sleep-tab' && p.tabId) {
        void sleepTabById(p.tabId);
      } else if (p.action === 'open-internal' && p.route) {
        bubbleHovered = false;
        openInternalRoute(p.route);
        void ipc.focusMainWindow();
      } else if (p.action === 'set-filter' && p.filter) {
        tabFilter = p.filter;
      }
    }).then((u) => unlisteners.push(u));

    const interval = setInterval(() => {
      void refreshTelemetry();
      void ipc.getAdblockStats().then((s) => (adblock = s));
      void ipc.getVaultStatus().then((v) => (vault = v));

      if (settings.autoSleepMinutes > 0) {
        const cutoff = Date.now() - settings.autoSleepMinutes * 60_000;
        for (const t of tabs) {
          if (t.id !== activeTabId && !t.isInternal && !t.sleeping && t.lastActiveAt < cutoff) {
            void sleepTabById(t.id);
          }
        }
      }
    }, 5000);

    return () => {
      ro.disconnect();
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('click', onGlobalClick);
      window.removeEventListener('pointerdown', onPointerDown, true);
      clearInterval(interval);
      unlisteners.forEach((fn) => fn());
    };
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="gateway-window" oncontextmenu={(e) => openContextMenu(e, null)}>
  <!-- Custom / Organic Canvas Backdrop -->
  <OrganicBackdrop
    theme={settings.theme}
    wallpaperMode={settings.wallpaperMode}
    customWallpaper={settings.customWallpaper}
  />

  <!-- Floating Minimalist Studio Top Bar -->
  <header
    class="floating-topbar"
    onmousedown={handleChromeMouseDown}
    ondblclick={handleChromeDblClick}
  >
    <div class="tb-left">
      <TrafficLights />

      <button
        type="button"
        class="quiet-icon-btn spring-press"
        class:active={settings.sidebarPinned}
        title={settings.sidebarPinned
          ? 'Pinned sidebar — Switch to floating pill (Ctrl+B)'
          : 'Floating pill — Pin sidebar (Ctrl+B)'}
        onclick={toggleSidebarMode}
      >
        <Icon name="sidebar" size={15} stroke={1.85} />
      </button>

      <div class="nav-arrows" role="toolbar" aria-label="Navigation">
        <button
          type="button"
          class="quiet-icon-btn spring-press"
          disabled={!activeTab || activeTab.isInternal || !activeTab.canGoBack}
          title="Back"
          onclick={() => {
            sound.playClick();
            if (activeTab) void ipc.goBack(activeTab.id);
          }}
        >
          <Icon name="back" size={15} stroke={1.95} />
        </button>
        <button
          type="button"
          class="quiet-icon-btn spring-press"
          disabled={!activeTab || activeTab.isInternal || !activeTab.canGoForward}
          title="Forward"
          onclick={() => {
            sound.playClick();
            if (activeTab) void ipc.goForward(activeTab.id);
          }}
        >
          <Icon name="forward" size={15} stroke={1.95} />
        </button>
        <button
          type="button"
          class="quiet-icon-btn spring-press"
          disabled={!activeTab || activeTab.isInternal}
          title="Reload"
          onclick={() => {
            sound.playClick(1.06);
            if (activeTab && !activeTab.isInternal) {
              activeTab.loading = true;
              scheduleSafetyReveal(activeTab.id);
              void ipc.reloadTab(activeTab.id);
            }
          }}
        >
          <Icon name="reload" size={13.5} stroke={1.95} />
        </button>
      </div>
    </div>

    <form class="omnibar" onsubmit={handleOmnibarSubmit}>
      <span
        class="omni-ico"
        class:secure={!activeTab?.isInternal && activeTab?.url.startsWith('https://')}
      >
        <Icon name={activeTab?.isInternal ? 'search' : 'lock'} size={13} />
      </span>

      <input
        bind:this={omnibarEl}
        type="text"
        bind:value={omnibarValue}
        oninput={() => sound.playKeytick()}
        onfocus={() => omnibarEl?.select()}
        placeholder="Search or enter address…"
        spellcheck="false"
        autocomplete="off"
      />

      {#if activeTab && !activeTab.isInternal && !activeTab.sleeping}
        <button
          type="button"
          class="omni-sleep spring-press"
          title="Sleep this tab (0 MB RAM)"
          onclick={() => sleepTabById(activeTab.id)}
        >
          <Icon name="sleep" size={13} />
        </button>
      {/if}

      {#if activeTab?.loading}
        <div class="omni-progress" transition:fade={{ duration: 140 }}>
          <div class="omni-progress-bar"></div>
        </div>
      {/if}
    </form>

    <div class="tb-right">
      <button
        type="button"
        class="quiet-icon-btn shield-trigger spring-press"
        title="Web Shield ({adblock.totalBlocked} blocked)"
        onclick={() => {
          sound.playClick();
          openInternalRoute('shield');
        }}
      >
        <Icon name={adblock.enabled ? 'shield' : 'shield-off'} size={14.5} stroke={1.85} />
        {#if adblock.enabled}
          <span class="status-pip"></span>
        {/if}
      </button>

      <button
        type="button"
        class="quiet-icon-btn spring-press"
        title={settings.theme === 'light' ? 'Switch to dark mode' : 'Switch to light mode'}
        onclick={toggleTheme}
      >
        <Icon name={settings.theme === 'light' ? 'moon' : 'sun'} size={14.5} stroke={1.85} />
      </button>

      <button
        type="button"
        class="quiet-icon-btn spring-press"
        title="Settings, Network & Memory ({telemetry.workingSetMb.toFixed(0)} MB)"
        onclick={() => {
          sound.playClick();
          openInternalRoute('settings');
        }}
      >
        <Icon name="settings" size={14.5} stroke={1.85} />
      </button>

      <button
        type="button"
        class="new-tab-pill spring-press"
        title="New Tab (Ctrl+T)"
        onclick={() => createNewTab()}
      >
        <Icon name="plus" size={14.5} stroke={2.1} />
      </button>
    </div>
  </header>

  <!-- Main Workspace -->
  <div class="workspace" class:web-mode={!activeTab?.isInternal}>
    <!-- Left Slim Clear Glass Bubble Dock (overlay-float on internal pages, 0px on Web Bubble mode so WebView2 never reflows!) -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="bubble-dock"
      class:pinned={settings.sidebarPinned}
      class:expanded={isLocalDrawerExpanded}
      class:overlay-float={activeTab?.isInternal && !settings.sidebarPinned}
      class:web-collapsed={!settings.sidebarPinned && !activeTab?.isInternal}
      onmouseenter={handleBubbleEnter}
      onmousemove={() => {
        if (bubbleHovered) dockPointerConfirmed = true;
      }}
      onmouseleave={handleBubbleLeave}
    >
      <!-- Sleek Clear Glass Pill with Horizontal Indicator Strokes (Internal pages) -->
      <div class="clear-bubble" aria-label="Compact tab bar">
        <div class="bubble-lines">
          {#each visibleTabs.slice(0, 8) as tab (tab.id)}
            <button
              type="button"
              class="bubble-line-hit"
              title={tab.title}
              onclick={() => selectTab(tab.id)}
              oncontextmenu={(e) => openContextMenu(e, tab.id)}
            >
              <span
                class="bubble-line"
                class:active={tab.id === activeTabId}
                class:sleeping={tab.sleeping}
              ></span>
            </button>
          {/each}
        </div>
        <span class="bubble-sep" aria-hidden="true"></span>
        <button
          type="button"
          class="bubble-plus-line"
          title="New Tab (Ctrl+T)"
          onclick={() => createNewTab()}
        >
          <span></span><span></span>
        </button>
      </div>

      <SidebarDrawer
        {tabs}
        {activeTabId}
        sidebarPinned={settings.sidebarPinned}
        expanded={isLocalDrawerExpanded}
        {tabFilter}
        {tabQuery}
        blockedTotal={adblock.totalBlocked}
        vaultUnlocked={vault.unlocked}
        tunnelMode={network.config.mode}
        {tunnelBadgeLabel}
        workingSetMb={telemetry.workingSetMb}
        onChangeFilter={(f) => (tabFilter = f)}
        onChangeQuery={(q) => (tabQuery = q)}
        onToggleSidebarMode={toggleSidebarMode}
        onCreateNewTab={() => createNewTab()}
        onSelectTab={(tid) => void selectTab(tid)}
        onCloseTab={(tid) => void closeTabById(tid)}
        onSleepTab={(tid) => void sleepTabById(tid)}
        onOpenInternal={(route) => openInternalRoute(route)}
        onContextMenuTab={(e, tid) => openContextMenu(e, tid)}
      />
    </div>

    <!-- Main Content Viewport Stage -->
    <main class="stage" class:web-surface={!activeTab?.isInternal} bind:this={stageEl}>
      {#if activeTab?.isInternal}
        {#key activeTab.internalRoute}
          <div class="route-transition" in:fade={{ duration: 220, easing: cubicOut }}>
            {#if activeTab.internalRoute === 'shield'}
              <div class="internal-glass-host panel-shell">
                <ShieldView stats={adblock} onUpdate={(next) => (adblock = next)} />
              </div>
            {:else if activeTab.internalRoute === 'vault'}
              <div class="internal-glass-host panel-shell">
                <VaultView
                  status={vault}
                  activeWebTabId={activeWebTab?.id ?? null}
                  activeWebUrl={activeWebTab?.url ?? null}
                  onStatusChange={(next) => (vault = next)}
                />
              </div>
            {:else if activeTab.internalRoute === 'network'}
              <div class="internal-glass-host panel-shell">
                <NetworkView status={network} onUpdate={(next) => (network = next)} />
              </div>
            {:else if activeTab.internalRoute === 'settings'}
              <div class="internal-glass-host panel-shell">
                <SettingsView
                  {settings}
                  {telemetry}
                  {tabs}
                  onSaveSettings={(next) => {
                    settings = next;
                    void ipc.saveSettings(next);
                  }}
                  onRefreshTelemetry={() => void refreshTelemetry()}
                  onSleepAllInactive={() => void sleepAllInactiveTabs()}
                  onBurnSession={() => void burnSession()}
                />
              </div>
            {:else}
              <StartPage
                {adblock}
                {vault}
                {network}
                {telemetry}
                {settings}
                onNavigateUrl={(url) => void navigateCurrentOrUrl(url)}
                onOpenInternal={(route) => openInternalRoute(route)}
                onBurnSession={() => void burnSession()}
              />
            {/if}
          </div>
        {/key}
      {:else if activeTab?.errorMsg}
        <div class="internal-glass-host panel-shell error-stage" in:fade={{ duration: 180 }}>
          <h3>Unable to load page</h3>
          <p>{activeTab.errorMsg}</p>
          <button
            type="button"
            class="retry-btn spring-press"
            onclick={() => void navigateCurrentOrUrl(activeTab.url)}
          >
            Try again
          </button>
        </div>
      {:else if activeTab?.loading}
        <div class="internal-glass-host panel-shell">
          <SlimeLoader
            url={activeTab.url}
            waking={wakingTabId === activeTab.id}
            tunnelLabel={network.config.enabled
              ? network.config.mode === 'tor'
                ? 'Tor SOCKS5h'
                : network.config.mode === 'custom_proxy'
                  ? 'Custom Proxy'
                  : `Encrypted DNS · ${network.config.dohProvider}`
              : 'Direct connection'}
          />
        </div>
      {:else}
        <div class="webview-host-slot panel-shell"></div>
      {/if}
    </main>
  </div>

  <!-- Floating Satin Right-Click Context Menu -->
  {#if ctxMenu.open}
    <div
      class="ctx-menu glass-surface"
      style="left: {ctxMenu.x}px; top: {ctxMenu.y}px"
      tabindex="-1"
      out:fade={{ duration: 160 }}
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.key === 'Escape' && closeContextMenu()}
      role="menu"
    >
      <button
        type="button"
        class="ctx-item spring-press"
        onclick={() => {
          closeContextMenu();
          createNewTab();
        }}
      >
        <Icon name="plus" size={14} />
        <span>New Tab</span>
        <span class="ctx-kbd mono">Ctrl+T</span>
      </button>

      {#if ctxTargetTab}
        <button
          type="button"
          class="ctx-item spring-press"
          onclick={() => {
            const urlToDup = ctxTargetTab.url;
            closeContextMenu();
            createNewTab(urlToDup);
          }}
        >
          <Icon name="copy" size={14} />
          <span>Duplicate Tab</span>
        </button>

        {#if !ctxTargetTab.isInternal}
          {#if ctxTargetTab.sleeping}
            <button
              type="button"
              class="ctx-item spring-press"
              onclick={() => {
                const tid = ctxTargetTab.id;
                closeContextMenu();
                void selectTab(tid);
              }}
            >
              <Icon name="wake" size={14} />
              <span>Wake Tab</span>
            </button>
          {:else}
            <button
              type="button"
              class="ctx-item spring-press"
              onclick={() => {
                const tid = ctxTargetTab.id;
                closeContextMenu();
                void sleepTabById(tid);
              }}
            >
              <Icon name="sleep" size={14} />
              <span>Sleep Tab (0 MB)</span>
            </button>
          {/if}

          <button
            type="button"
            class="ctx-item spring-press"
            onclick={() => {
              const url = ctxTargetTab.url;
              closeContextMenu();
              void navigator.clipboard?.writeText(url);
            }}
          >
            <Icon name="copy" size={14} />
            <span>Copy Address</span>
          </button>
        {/if}
      {/if}

      <div class="ctx-sep"></div>

      <button
        type="button"
        class="ctx-item spring-press"
        onclick={() => {
          closeContextMenu();
          toggleSidebarMode();
        }}
      >
        <Icon name="pin" size={14} />
        <span>{settings.sidebarPinned ? 'Floating Pill Mode' : 'Pin Sidebar'}</span>
        <span class="ctx-kbd mono">Ctrl+B</span>
      </button>

      <button
        type="button"
        class="ctx-item spring-press"
        onclick={() => {
          closeContextMenu();
          void toggleTheme();
        }}
      >
        <Icon name={settings.theme === 'light' ? 'moon' : 'sun'} size={14} />
        <span>{settings.theme === 'light' ? 'Dark Mode' : 'Light Mode'}</span>
      </button>

      <button
        type="button"
        class="ctx-item spring-press"
        onclick={() => {
          closeContextMenu();
          openInternalRoute('settings');
        }}
      >
        <Icon name="settings" size={14} />
        <span>Settings & Memory</span>
      </button>

      {#if ctxTargetTab}
        <div class="ctx-sep"></div>
        <button
          type="button"
          class="ctx-item danger spring-press"
          onclick={() => {
            const tid = ctxTargetTab.id;
            closeContextMenu();
            void closeTabById(tid);
          }}
        >
          <Icon name="close" size={14} />
          <span>Close Tab</span>
        </button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .gateway-window {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--bg-paper);
  }

  /* Floating Studio Top Capsule */
  .floating-topbar {
    position: relative;
    z-index: 30;
    margin: 10px 18px 0;
    height: 40px;
    padding: 0 8px 0 10px;
    border-radius: 999px;
    background: var(--chrome-float);
    backdrop-filter: blur(26px) saturate(160%);
    -webkit-backdrop-filter: blur(26px) saturate(160%);
    border: 1px solid var(--border-hairline);
    box-shadow: var(--shadow-float);
    display: grid;
    grid-template-columns: 1fr minmax(260px, 480px) 1fr;
    align-items: center;
    gap: 12px;
    flex-shrink: 0;
  }

  .tb-left,
  .tb-right {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }

  .tb-left {
    justify-self: start;
  }

  .tb-right {
    justify-self: end;
  }

  .nav-arrows {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    margin-left: 2px;
  }

  .quiet-icon-btn {
    position: relative;
    width: 28px;
    height: 28px;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-secondary);
  }

  .quiet-icon-btn:hover:not(:disabled) {
    background: var(--bg-pill-hover);
    color: var(--text-primary);
  }

  .quiet-icon-btn.active {
    background: var(--accent-soft);
    color: var(--accent-text);
  }

  .quiet-icon-btn:disabled {
    opacity: 0.26;
    cursor: default;
  }

  .status-pip {
    position: absolute;
    top: 6px;
    right: 6px;
    width: 4.5px;
    height: 4.5px;
    border-radius: 50%;
    background: var(--accent);
  }

  .new-tab-pill {
    width: 28px;
    height: 28px;
    margin-left: 3px;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: var(--text-primary);
    color: var(--ink-inverse);
  }

  .new-tab-pill:hover {
    background: var(--accent);
    color: var(--accent-on);
  }

  .omnibar {
    position: relative;
    justify-self: center;
    width: 100%;
    height: 28px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 10px 0 12px;
    border-radius: 999px;
    background: var(--bg-input);
    overflow: hidden;
    transition: background-color 0.24s ease, box-shadow 0.28s var(--spring-fluid);
  }

  .omnibar:focus-within {
    background: var(--bg-panel);
    box-shadow: 0 0 0 1.5px var(--accent);
  }

  .omni-ico {
    color: var(--text-muted);
    display: inline-flex;
    flex-shrink: 0;
  }

  .omni-ico.secure {
    color: var(--text-primary);
  }

  .omnibar input {
    flex: 1;
    min-width: 0;
    background: transparent;
    border: none;
    outline: none;
    font-size: 12.5px;
    color: var(--text-primary);
  }

  .omnibar input::placeholder {
    color: var(--text-muted);
  }

  .omni-sleep {
    width: 22px;
    height: 22px;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-muted);
  }

  .omni-sleep:hover {
    background: var(--bg-pill-hover);
    color: var(--text-primary);
  }

  .omni-progress {
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: 0;
    height: 1.5px;
    background: transparent;
    overflow: hidden;
  }

  .omni-progress-bar {
    width: 36%;
    height: 100%;
    background: var(--accent);
    animation: omniSweep 1.15s var(--spring-fluid) infinite;
  }

  @keyframes omniSweep {
    0% {
      transform: translateX(-105%);
    }
    100% {
      transform: translateX(310%);
    }
  }

  /* Workspace */
  .workspace {
    position: relative;
    z-index: 10;
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 10px;
    padding: 8px 0 0;
  }

  .workspace.web-mode {
    gap: 0;
    padding: 6px;
  }

  /* Left Hover-Expanding Floating Pill Dock */
  .bubble-dock {
    position: relative;
    z-index: 40;
    width: 24px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: width 0.52s var(--spring-slime), margin-left 0.52s var(--spring-slime);
  }

  .bubble-dock.pinned {
    margin-left: 14px;
    margin-bottom: 12px;
  }

  .bubble-dock.web-collapsed {
    width: 0px;
    margin-right: 0px;
    overflow: hidden;
    pointer-events: none;
  }

  .bubble-dock.expanded:not(.overlay-float) {
    width: 264px;
  }

  .workspace.web-mode .bubble-dock.expanded {
    margin-right: 8px;
    margin-bottom: 0;
  }

  .bubble-dock.overlay-float {
    position: absolute;
    left: 12px;
    top: 10px;
    bottom: 14px;
    width: 24px;
    pointer-events: none;
  }

  /* Floating Rounded Satin Pill Handle */
  .clear-bubble {
    position: relative;
    z-index: 2;
    width: 18px;
    padding: 11px 0;
    border-radius: 999px;
    background: var(--glass-clear);
    backdrop-filter: blur(20px) saturate(160%);
    -webkit-backdrop-filter: blur(20px) saturate(160%);
    border: 1px solid var(--glass-clear-border);
    box-shadow: var(--shadow-float);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4.5px;
    opacity: 1;
    transform: scale(1);
    pointer-events: auto;
    transition:
      opacity 0.36s var(--spring-fluid),
      transform 0.48s var(--spring-slime),
      border-color 0.3s ease;
  }

  .bubble-dock.web-collapsed .clear-bubble,
  .bubble-dock.expanded .clear-bubble {
    opacity: 0;
    transform: scale(0.78);
    pointer-events: none;
  }

  .clear-bubble:hover {
    border-color: var(--accent);
  }

  .bubble-lines {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3.5px;
    width: 100%;
  }

  .bubble-line-hit {
    width: 100%;
    height: 8px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .bubble-line {
    width: 8px;
    height: 2px;
    border-radius: 99px;
    background: var(--text-primary);
    opacity: 0.38;
    transition:
      width 0.42s var(--spring-slime),
      opacity 0.3s ease,
      background-color 0.3s ease;
  }

  .bubble-line-hit:hover .bubble-line {
    width: 11px;
    opacity: 0.85;
  }

  .bubble-line.active {
    width: 11.5px;
    height: 2.5px;
    opacity: 1;
    background: var(--accent);
  }

  .bubble-line.sleeping {
    width: 5px;
    opacity: 0.2;
  }

  .bubble-sep {
    width: 8px;
    height: 1px;
    background: var(--border-dry);
    margin: 1.5px 0;
  }

  .bubble-plus-line {
    position: relative;
    width: 12px;
    height: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    opacity: 0.58;
    transition: opacity 0.25s ease, transform 0.38s var(--spring-slime);
  }

  .bubble-plus-line:hover {
    opacity: 1;
    transform: scale(1.12);
  }

  .bubble-plus-line span {
    position: absolute;
    background: var(--text-primary);
    border-radius: 99px;
  }

  .bubble-plus-line span:first-child {
    width: 7.5px;
    height: 1.5px;
  }

  .bubble-plus-line span:last-child {
    width: 1.5px;
    height: 7.5px;
  }

  /* Main Stage */
  .stage {
    flex: 1;
    min-width: 0;
    min-height: 0;
    position: relative;
    overflow: hidden;
  }

  .route-transition,
  .internal-glass-host {
    width: 100%;
    height: 100%;
  }

  .webview-host-slot {
    width: 100%;
    height: 100%;
    background: var(--bg-paper);
  }

  .error-stage {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    text-align: center;
    padding: 48px;
  }

  .error-stage h3 {
    font-family: var(--font-display);
    font-size: 28px;
    letter-spacing: -0.04em;
  }

  .error-stage p {
    color: var(--text-secondary);
    max-width: 440px;
    font-size: 13px;
  }

  .retry-btn {
    padding: 9px 20px;
    border-radius: 999px;
    background: var(--text-primary);
    color: var(--ink-inverse);
    font-size: 12.5px;
    font-weight: 600;
  }

  .retry-btn:hover {
    background: var(--accent);
    color: var(--accent-on);
  }

  /* Floating Satin Context Menu */
  .ctx-menu {
    position: fixed;
    z-index: 9999;
    width: 228px;
    padding: 6px;
    border-radius: 16px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    transform-origin: top left;
    animation: menuFloatIn 0.28s var(--spring-slime) both;
  }

  .ctx-item {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 8px 11px;
    border-radius: 10px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--text-primary);
    text-align: left;
  }

  .ctx-item:hover {
    background: var(--bg-pill-hover);
  }

  .ctx-item.danger {
    color: var(--danger);
  }

  .ctx-item.danger:hover {
    background: var(--danger-soft);
  }

  .ctx-kbd {
    margin-left: auto;
    font-size: 10.5px;
    color: var(--text-muted);
  }

  .ctx-sep {
    height: 1px;
    margin: 4px 8px;
    background: var(--border-hairline);
  }
</style>
