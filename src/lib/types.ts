export type InternalRoute = 'start' | 'shield' | 'vault' | 'network' | 'settings';

export type TabFilter = 'all' | 'active' | 'sleeping';

export interface BrowserTab {
  id: string;
  title: string;
  url: string;
  isInternal: boolean;
  internalRoute?: InternalRoute;
  sleeping: boolean;
  loading: boolean;
  blockedCount: number;
  lastActiveAt: number;
  faviconText: string;
  accentHue: number;
  canGoBack: boolean;
  canGoForward: boolean;
  errorMsg?: string | null;
}

export interface ViewportRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface AdBlockEventItem {
  id: number;
  domain: string;
  url: string;
  resourceType: string;
  rule: string;
  timestamp: number;
}

export interface AdBlockStats {
  enabled: boolean;
  cosmeticEnabled: boolean;
  stripTrackingParams: boolean;
  fingerprintShield: boolean;
  totalBlocked: number;
  rulesLoaded: number;
  communityListsActive: boolean;
  lastUpdatedTs: number | null;
  recentBlocked: AdBlockEventItem[];
  dailyBuckets: number[];
}

export interface VaultEntryMeta {
  id: string;
  title: string;
  domain: string;
  username: string;
  notes: string;
  updatedAt: number;
  strengthScore: number;
}

export interface VaultEntrySecret extends VaultEntryMeta {
  password: string;
}

export interface VaultStatus {
  enabled: boolean;
  initialized: boolean;
  unlocked: boolean;
  entryCount: number;
  autoLockSeconds: number;
  clipboardClearSeconds: number;
  cipherLabel: string;
  kdfLabel: string;
}

export type TunnelMode = 'direct_doh' | 'tor' | 'custom_proxy';

export type DohProvider = 'cloudflare' | 'mullvad' | 'quad9';

export interface NetworkConfig {
  enabled: boolean;
  mode: TunnelMode;
  dohProvider: DohProvider;
  customProxyUrl: string;
  torPort: number;
  blockWebRtcLeak: boolean;
}

export interface NetworkStatus {
  config: NetworkConfig;
  relayPort: number;
  relayActive: boolean;
  torDetected: boolean;
  dohQueriesHandled: number;
  proxiedConnections: number;
  lastExitIp: string | null;
  lastExitCountry: string | null;
  lastCheckError: string | null;
}

export interface ProcessMemoryDetail {
  pid: number;
  parentPid: number;
  name: string;
  role: string;
  category: 'host' | 'browser' | 'gpu' | 'utility' | 'renderer' | 'crashpad' | string;
  efficiencyMode: boolean;
  workingSetMb: number;
  privateBytesMb: number;
}

export interface MemoryTelemetry {
  workingSetMb: number;
  privateBytesMb: number;
  activeWebviews: number;
  sleepingTabs: number;
  estimatedSavedMb: number;
  processes: ProcessMemoryDetail[];
}

export type AccentPalette = 'indigo' | 'amber' | 'emerald' | 'plum' | 'graphite';

export interface BubbleSyncParams {
  visible: boolean;
  darkTheme: boolean;
  tabCount: number;
  activeIdx: number;
  sleepingMask: number;
  accentRgb: [number, number, number];
  stageLeft: number;
  stageTop: number;
  stageHeight: number;
}

export interface DrawerOverlayParams {
  active: boolean;
  ignoreCursor: boolean;
  stageLeft: number;
  stageTop: number;
  stageHeight: number;
}

export interface DrawerStatePayload {
  expanded: boolean;
  theme: 'light' | 'dark';
  accentColor: AccentPalette;
  sidebarPinned: boolean;
  tabs: BrowserTab[];
  activeTabId: string;
  blockedTotal: number;
  vaultUnlocked: boolean;
  tunnelMode: TunnelMode;
  tunnelBadgeLabel: string;
  workingSetMb: number;
  tabFilter: TabFilter;
  soundEnabled: boolean;
  soundVolume: number;
}

export interface PcAudioSpectrum {
  bars: number[];
  energy: number;
  playing: boolean;
}

export interface AppSettings {
  theme: 'light' | 'dark';
  soundEnabled: boolean;
  soundVolume: number;
  autoSleepMinutes: number;
  searchEngine: 'duckduckgo' | 'startpage' | 'brave' | 'qwant';
  ephemeralSession: boolean;
  sidebarOpen: boolean;
  sidebarPinned: boolean;
  accentColor: AccentPalette;
  wallpaperMode: 'frame205' | 'organic' | 'minimal' | 'custom';
  customWallpaper: string;
  designEpoch?: number;
}
