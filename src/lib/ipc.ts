import { invoke } from '@tauri-apps/api/core';
import type {
  AdBlockStats,
  AppSettings,
  BubbleSyncParams,
  DrawerOverlayParams,
  MemoryTelemetry,
  NetworkConfig,
  NetworkStatus,
  VaultEntryMeta,
  VaultEntrySecret,
  VaultStatus,
  ViewportRect,
} from './types';

export const ipc = {
  // Tabs & Multi-Webview lifecycle
  openOrFocusTab: (tabId: string, url: string, rect: ViewportRect, showImmediately: boolean) =>
    invoke<void>('tab_open_or_focus', { tabId, url, rect, showImmediately }),

  navigateTab: (tabId: string, url: string) =>
    invoke<string>('tab_navigate', { tabId, url }),

  hideAllWebviews: () => invoke<void>('tabs_hide_all'),

  resizeActiveWebview: (tabId: string, rect: ViewportRect) =>
    invoke<void>('tab_resize', { tabId, rect }),

  sleepTab: (tabId: string) => invoke<void>('tab_sleep', { tabId }),

  closeTab: (tabId: string) => invoke<void>('tab_close', { tabId }),

  goBack: (tabId: string) => invoke<void>('tab_go_back', { tabId }),

  goForward: (tabId: string) => invoke<void>('tab_go_forward', { tabId }),

  reloadTab: (tabId: string) => invoke<void>('tab_reload', { tabId }),

  revealIfActive: (tabId: string) => invoke<void>('tab_reveal_if_active', { tabId }),

  autofillInTab: (tabId: string, username: string, password: string) =>
    invoke<void>('tab_autofill_credentials', { tabId, username, password }),

  wipeEphemeralData: () => invoke<void>('session_wipe_ephemeral'),

  // Window controls (direct Rust async handlers, immune to drag-region conflicts)
  windowClose: () => invoke<void>('window_close_app'),
  windowMinimize: () => invoke<void>('window_minimize_app'),
  windowToggleMaximize: () => invoke<boolean>('window_toggle_maximize_app'),
  windowStartDrag: () => invoke<void>('window_start_drag_app'),

  // AdBlock & Anti-Tracker
  getAdblockStats: () => invoke<AdBlockStats>('adblock_get_stats'),

  updateAdblockSettings: (params: {
    enabled: boolean;
    cosmeticEnabled: boolean;
    stripTrackingParams: boolean;
    fingerprintShield: boolean;
  }) => invoke<AdBlockStats>('adblock_update_settings', params),

  updateAdblockLists: () => invoke<AdBlockStats>('adblock_update_lists'),

  clearAdblockLogs: () => invoke<AdBlockStats>('adblock_clear_logs'),

  // Armored Vault (Argon2id + XChaCha20-Poly1305)
  getVaultStatus: () => invoke<VaultStatus>('vault_status'),

  setVaultEnabled: (enabled: boolean) => invoke<VaultStatus>('vault_set_enabled', { enabled }),

  initVault: (masterPassword: string) =>
    invoke<VaultStatus>('vault_init', { masterPassword }),

  unlockVault: (masterPassword: string) =>
    invoke<VaultStatus>('vault_unlock', { masterPassword }),

  lockVault: () => invoke<VaultStatus>('vault_lock'),

  listVaultEntries: () => invoke<VaultEntryMeta[]>('vault_list_entries'),

  saveVaultEntry: (entry: {
    id?: string | null;
    title: string;
    domain: string;
    username: string;
    password: string;
    notes: string;
  }) => invoke<VaultEntryMeta>('vault_save_entry', entry),

  revealVaultEntry: (id: string) => invoke<VaultEntrySecret>('vault_reveal_entry', { id }),

  deleteVaultEntry: (id: string) => invoke<VaultStatus>('vault_delete_entry', { id }),

  generateStrongPassword: (length: number, symbols: boolean) =>
    invoke<string>('vault_generate_password', { length, symbols }),

  copySecretWithAutoClear: (secret: string, clearAfterSeconds: number) =>
    invoke<void>('vault_copy_with_autoclear', { secret, clearAfterSeconds }),

  // Network / DoH / Tunnel
  getNetworkStatus: () => invoke<NetworkStatus>('network_get_status'),

  updateNetworkConfig: (config: NetworkConfig) =>
    invoke<NetworkStatus>('network_update_config', { config }),

  checkExitIp: () => invoke<NetworkStatus>('network_check_exit_ip'),

  // RAM Telemetry & App Settings
  getMemoryTelemetry: (activeWebviews: number, sleepingTabs: number) =>
    invoke<MemoryTelemetry>('system_memory_telemetry', { activeWebviews, sleepingTabs }),

  getSettings: () => invoke<AppSettings>('settings_get'),

  saveSettings: (settings: AppSettings) => invoke<AppSettings>('settings_save', { settings }),

  // Native PC Audio WASAPI Loopback & Floating Layered Edge Bubble
  setAudioLoopbackActive: (active: boolean) =>
    invoke<void>('audio_loopback_set_active', { active }),

  syncFloatingBubble: (params: BubbleSyncParams) =>
    invoke<void>('overlay_sync_bubble', { params }),

  syncDrawerOverlay: (params: DrawerOverlayParams) =>
    invoke<void>('overlay_sync_drawer', { params }),

  focusMainWindow: () => invoke<void>('overlay_focus_main'),

  isCursorInRect: (left: number, top: number, right: number, bottom: number) =>
    invoke<boolean>('overlay_is_cursor_in_rect', { left, top, right, bottom }),
};
