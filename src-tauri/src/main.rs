#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adblock_engine;
mod audio_capture;
mod browser;
mod network;
mod overlay_bubble;
mod vault;
mod windows_native;

use adblock_engine::{AdBlockStats, AdblockState};
use audio_capture::AudioMonitorState;
use browser::{AppSettings, BrowserState, MemoryTelemetry, ViewportRect};
use network::{NetworkConfig, NetworkState, NetworkStatus};
use overlay_bubble::{BubbleOverlayState, BubbleSyncParams, DrawerOverlayParams};
use tauri::{AppHandle, Manager, RunEvent, State};
use vault::{VaultEntryMeta, VaultEntrySecret, VaultState, VaultStatus};

struct AppRuntime {
    adblock: AdblockState,
    audio: AudioMonitorState,
    bubble: BubbleOverlayState,
    vault: VaultState,
    network: NetworkState,
    browser: BrowserState,
}

#[tauri::command]
async fn tab_open_or_focus(
    app: AppHandle,
    state: State<'_, AppRuntime>,
    tab_id: String,
    url: String,
    rect: ViewportRect,
    show_immediately: bool,
) -> Result<(), String> {
    let browser = state.browser.clone();
    tokio::task::spawn_blocking(move || {
        browser.open_or_focus(&app, &tab_id, &url, rect, show_immediately)
    })
    .await
    .map_err(|e| format!("WebView task cancelled: {e}"))?
}

#[tauri::command]
async fn tab_navigate(
    app: AppHandle,
    state: State<'_, AppRuntime>,
    tab_id: String,
    url: String,
) -> Result<String, String> {
    let browser = state.browser.clone();
    tokio::task::spawn_blocking(move || browser.navigate(&app, &tab_id, &url))
        .await
        .map_err(|e| format!("Navigation cancelled: {e}"))?
}

#[tauri::command]
async fn tabs_hide_all(app: AppHandle, state: State<'_, AppRuntime>) -> Result<(), String> {
    let browser = state.browser.clone();
    tokio::task::spawn_blocking(move || browser.hide_all(&app))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn tab_resize(
    app: AppHandle,
    state: State<'_, AppRuntime>,
    tab_id: String,
    rect: ViewportRect,
) -> Result<(), String> {
    let browser = state.browser.clone();
    tokio::task::spawn_blocking(move || browser.resize(&app, &tab_id, rect))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn tab_sleep(app: AppHandle, state: State<'_, AppRuntime>, tab_id: String) -> Result<(), String> {
    let browser = state.browser.clone();
    tokio::task::spawn_blocking(move || browser.sleep_tab(&app, &tab_id))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn tab_close(app: AppHandle, state: State<'_, AppRuntime>, tab_id: String) -> Result<(), String> {
    let browser = state.browser.clone();
    tokio::task::spawn_blocking(move || browser.close_tab(&app, &tab_id))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn tab_go_back(app: AppHandle, state: State<'_, AppRuntime>, tab_id: String) -> Result<(), String> {
    let browser = state.browser.clone();
    tokio::task::spawn_blocking(move || browser.go_back(&app, &tab_id))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn tab_go_forward(app: AppHandle, state: State<'_, AppRuntime>, tab_id: String) -> Result<(), String> {
    let browser = state.browser.clone();
    tokio::task::spawn_blocking(move || browser.go_forward(&app, &tab_id))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn tab_reload(app: AppHandle, state: State<'_, AppRuntime>, tab_id: String) -> Result<(), String> {
    let browser = state.browser.clone();
    tokio::task::spawn_blocking(move || browser.reload(&app, &tab_id))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn tab_reveal_if_active(
    app: AppHandle,
    state: State<'_, AppRuntime>,
    tab_id: String,
) -> Result<(), String> {
    let browser = state.browser.clone();
    tokio::task::spawn_blocking(move || browser.reveal_if_active(&app, &tab_id))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn tab_autofill_credentials(
    app: AppHandle,
    state: State<'_, AppRuntime>,
    tab_id: String,
    username: String,
    password: String,
) -> Result<(), String> {
    let browser = state.browser.clone();
    tokio::task::spawn_blocking(move || {
        browser.autofill_credentials(&app, &tab_id, &username, &password)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn session_wipe_ephemeral(app: AppHandle, state: State<'_, AppRuntime>) -> Result<(), String> {
    let browser = state.browser.clone();
    tokio::task::spawn_blocking(move || browser.wipe_all_tabs(&app))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn window_close_app(app: AppHandle, state: State<'_, AppRuntime>) -> Result<(), String> {
    let browser = state.browser.clone();
    let app_c = app.clone();
    let _ = tokio::task::spawn_blocking(move || browser.cleanup_on_exit(&app_c)).await;
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn window_minimize_app(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_window("main") {
        w.minimize().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn window_toggle_maximize_app(app: AppHandle) -> Result<bool, String> {
    if let Some(w) = app.get_window("main") {
        let is_max = w.is_maximized().unwrap_or(false);
        if is_max {
            w.unmaximize().map_err(|e| e.to_string())?;
            return Ok(false);
        } else {
            w.maximize().map_err(|e| e.to_string())?;
            return Ok(true);
        }
    }
    Ok(false)
}

#[tauri::command]
async fn window_start_drag_app(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_window("main") {
        w.start_dragging().map_err(|e| e.to_string())?;
    }
    Ok(())
}

// AdBlock commands
#[tauri::command]
fn adblock_get_stats(state: State<AppRuntime>) -> AdBlockStats {
    state.adblock.stats()
}

#[tauri::command]
fn adblock_update_settings(
    app: AppHandle,
    state: State<AppRuntime>,
    enabled: bool,
    cosmetic_enabled: bool,
    strip_tracking_params: bool,
    fingerprint_shield: bool,
) -> AdBlockStats {
    let stats = state.adblock.update_settings(
        enabled,
        cosmetic_enabled,
        strip_tracking_params,
        fingerprint_shield,
    );
    state.browser.reload_open_tabs_for_adblock(&app);
    stats
}

#[tauri::command]
async fn adblock_update_lists(app: AppHandle, state: State<'_, AppRuntime>) -> Result<AdBlockStats, String> {
    let net = state.network.clone();
    let adblock = state.adblock.clone();
    let browser = state.browser.clone();

    let (pgl_res, el_res, ep_res) = tokio::join!(
        net.fetch_https_text(
            "pgl.yoyo.org",
            "/adservers/serverlist.php?hostformat=adblockplus&showintro=0",
            "text/plain",
            2 * 1024 * 1024,
        ),
        net.fetch_https_text("easylist.to", "/easylist/easylist.txt", "text/plain", 8 * 1024 * 1024),
        net.fetch_https_text("easylist.to", "/easylist/easyprivacy.txt", "text/plain", 6 * 1024 * 1024),
    );

    let mut combined = String::new();
    let mut fetched_any = false;
    for chunk in [pgl_res, el_res, ep_res].into_iter().flatten() {
        if !chunk.trim().is_empty() {
            fetched_any = true;
            combined.push_str(&chunk);
            combined.push('\n');
        }
    }
    if !fetched_any {
        return Err("Unable to fetch EasyList / Peter Lowe filter lists over the DoH relay.".to_string());
    }

    let stats = tokio::task::spawn_blocking(move || adblock.install_community_lists(combined))
        .await
        .map_err(|e| e.to_string())??;
    browser.reload_open_tabs_for_adblock(&app);
    Ok(stats)
}

#[tauri::command]
fn adblock_clear_logs(state: State<AppRuntime>) -> AdBlockStats {
    state.adblock.clear_logs()
}

// Vault commands
#[tauri::command]
fn vault_status(state: State<AppRuntime>) -> VaultStatus {
    state.vault.status()
}

#[tauri::command]
fn vault_set_enabled(state: State<AppRuntime>, enabled: bool) -> VaultStatus {
    state.vault.set_enabled(enabled)
}

#[tauri::command]
async fn vault_init(
    state: State<'_, AppRuntime>,
    master_password: String,
) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    tokio::task::spawn_blocking(move || vault.init_vault(&master_password))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn vault_unlock(
    state: State<'_, AppRuntime>,
    master_password: String,
) -> Result<VaultStatus, String> {
    let vault = state.vault.clone();
    tokio::task::spawn_blocking(move || vault.unlock(&master_password))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn vault_lock(state: State<AppRuntime>) -> VaultStatus {
    state.vault.lock()
}

#[tauri::command]
fn vault_list_entries(state: State<AppRuntime>) -> Result<Vec<VaultEntryMeta>, String> {
    state.vault.list_entries()
}

#[tauri::command]
fn vault_save_entry(
    state: State<AppRuntime>,
    id: Option<String>,
    title: String,
    domain: String,
    username: String,
    password: String,
    notes: String,
) -> Result<VaultEntryMeta, String> {
    state
        .vault
        .save_entry(id, title, domain, username, password, notes)
}

#[tauri::command]
fn vault_reveal_entry(state: State<AppRuntime>, id: String) -> Result<VaultEntrySecret, String> {
    state.vault.reveal_entry(&id)
}

#[tauri::command]
fn vault_delete_entry(state: State<AppRuntime>, id: String) -> Result<VaultStatus, String> {
    state.vault.delete_entry(&id)
}

#[tauri::command]
fn vault_generate_password(length: usize, symbols: bool) -> String {
    vault::generate_csprng_password(length, symbols)
}

#[tauri::command]
fn vault_copy_with_autoclear(secret: String, clear_after_seconds: u64) -> Result<(), String> {
    windows_native::copy_secret_with_autoclear(&secret, clear_after_seconds)
}

// Network / DoH / Tunnel commands
#[tauri::command]
fn network_get_status(state: State<AppRuntime>) -> NetworkStatus {
    state.network.status_sync()
}

#[tauri::command]
fn network_update_config(state: State<AppRuntime>, config: NetworkConfig) -> NetworkStatus {
    state.network.update_config(config)
}

#[tauri::command]
async fn network_check_exit_ip(state: State<'_, AppRuntime>) -> Result<NetworkStatus, String> {
    Ok(state.network.check_exit_ip().await)
}

// System memory & settings
#[tauri::command]
fn system_memory_telemetry(
    state: State<AppRuntime>,
    active_webviews: usize,
    sleeping_tabs: usize,
) -> MemoryTelemetry {
    state.browser.telemetry(active_webviews, sleeping_tabs)
}

#[tauri::command]
fn settings_get(state: State<AppRuntime>) -> AppSettings {
    state.browser.settings()
}

#[tauri::command]
fn settings_save(app: AppHandle, state: State<AppRuntime>, settings: AppSettings) -> AppSettings {
    if let Some(win) = app.get_window("main") {
        let theme = if settings.theme == "dark" {
            tauri::Theme::Dark
        } else {
            tauri::Theme::Light
        };
        let _ = win.set_theme(Some(theme));
    }
    state.browser.save_settings(settings)
}

#[tauri::command]
fn audio_loopback_set_active(state: State<AppRuntime>, active: bool) {
    state.audio.set_active(active);
}

#[tauri::command]
fn overlay_sync_bubble(app: AppHandle, state: State<AppRuntime>, params: BubbleSyncParams) {
    state.bubble.sync(&app, params);
}

#[tauri::command]
fn overlay_sync_drawer(app: AppHandle, state: State<AppRuntime>, params: DrawerOverlayParams) {
    state.bubble.sync_drawer(&app, params);
}

#[tauri::command]
fn overlay_focus_main(app: AppHandle) {
    if let Some(win) = app.get_window("main") {
        let _ = win.set_focus();
    }
}

#[tauri::command]
fn overlay_is_cursor_in_rect(
    app: AppHandle,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
) -> bool {
    overlay_bubble::is_cursor_in_logical_rect(&app, left, top, right, bottom)
}

fn main() {
    let app_data_dir = dirs_fallback();
    let adblock = AdblockState::new();
    let audio = AudioMonitorState::new();
    let bubble = BubbleOverlayState::new();
    let vault = VaultState::new(app_data_dir.clone());
    let network = NetworkState::start_relay(adblock.clone(), NetworkConfig::default());
    let browser = BrowserState::new(app_data_dir, adblock.clone(), network.clone());

    let browser_for_exit = browser.clone();
    let bubble_for_events = bubble.clone();
    let vault_for_timer = vault.clone();

    let app = tauri::Builder::default()
        .manage(AppRuntime {
            adblock,
            audio,
            bubble,
            vault,
            network,
            browser,
        })
        .setup(|app| {
            let (initial_theme, ephemeral_dir, shared_args) = {
                let st = app.state::<AppRuntime>();
                st.network.set_app_handle(app.handle().clone());
                st.audio.bind_and_start(app.handle().clone());
                (
                    st.browser.settings().theme,
                    st.browser.ephemeral_dir(),
                    st.browser.shared_browser_args(),
                )
            };
            let is_dark = initial_theme == "dark";
            let bg = if is_dark {
                tauri::window::Color(0x0B, 0x0B, 0x0C, 0xFF)
            } else {
                tauri::window::Color(0xF8, 0xF8, 0xF7, 0xFF)
            };

            let runtime_icon = build_gateway_window_icon(128);

            let main_win_wv = tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title("GATEWAY")
            .icon(runtime_icon)?
            .inner_size(1340.0, 860.0)
            .min_inner_size(920.0, 620.0)
            .decorations(false)
            .shadow(true)
            .center()
            .theme(Some(if is_dark {
                tauri::Theme::Dark
            } else {
                tauri::Theme::Light
            }))
            .background_color(bg)
            .incognito(true)
            .data_directory(ephemeral_dir.clone())
            .additional_browser_args(&shared_args)
            .build()?;

            #[cfg(windows)]
            if let Ok(hwnd) = main_win_wv.hwnd() {
                windows_native::apply_window_rounding(hwnd.0 as isize);
            }

            if let Some(main_wv) = app.get_webview("main") {
                browser::configure_webview_clipsiblings(&main_wv, false);
                browser::set_webview_memory_level(&main_wv, true);
            }

            let _drawer_win = tauri::WebviewWindowBuilder::new(
                app,
                "drawer-overlay",
                tauri::WebviewUrl::App("index.html?mode=drawer".into()),
            )
            .title("GATEWAY Drawer")
            .inner_size(292.0, 760.0)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            .visible(false)
            .theme(Some(if is_dark {
                tauri::Theme::Dark
            } else {
                tauri::Theme::Light
            }))
            .incognito(true)
            .data_directory(ephemeral_dir)
            .additional_browser_args(&shared_args)
            .build()?;

            overlay_bubble::configure_drawer_overlay_window(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            tab_open_or_focus,
            tab_navigate,
            tabs_hide_all,
            tab_resize,
            tab_sleep,
            tab_close,
            tab_go_back,
            tab_go_forward,
            tab_reload,
            tab_reveal_if_active,
            tab_autofill_credentials,
            session_wipe_ephemeral,
            window_close_app,
            window_minimize_app,
            window_toggle_maximize_app,
            window_start_drag_app,
            adblock_get_stats,
            adblock_update_settings,
            adblock_update_lists,
            adblock_clear_logs,
            vault_status,
            vault_set_enabled,
            vault_init,
            vault_unlock,
            vault_lock,
            vault_list_entries,
            vault_save_entry,
            vault_reveal_entry,
            vault_delete_entry,
            vault_generate_password,
            vault_copy_with_autoclear,
            network_get_status,
            network_update_config,
            network_check_exit_ip,
            system_memory_telemetry,
            settings_get,
            settings_save,
            audio_loopback_set_active,
            overlay_sync_bubble,
            overlay_sync_drawer,
            overlay_focus_main,
            overlay_is_cursor_in_rect,
        ])
        .build(tauri::generate_context!())
        .expect("error building GATEWAY Browser");

    // Background Vault auto-lock watchdog (lightweight 15s tick)
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(15)).await;
            let _ = vault_for_timer.check_auto_lock();
        }
    });

    app.run(move |handle, event| {
        if let RunEvent::WindowEvent { label, event, .. } = &event {
            if label == "main" {
                match event {
                    tauri::WindowEvent::Moved(_)
                    | tauri::WindowEvent::Resized(_)
                    | tauri::WindowEvent::Focused(_) => {
                        bubble_for_events.reposition_for_main_window(handle);
                    }
                    tauri::WindowEvent::CloseRequested { .. } => {
                        bubble_for_events.destroy(handle);
                        browser_for_exit.cleanup_on_exit(handle);
                    }
                    _ => {}
                }
            }
        }
        if let RunEvent::Exit = event {
            bubble_for_events.destroy(handle);
            browser_for_exit.cleanup_on_exit(handle);
        }
    });
}

fn dirs_fallback() -> std::path::PathBuf {
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let base = std::path::PathBuf::from(local_app);
        let new_dir = base.join("GatewayBrowser");
        if !new_dir.exists() {
            for legacy_name in ["RetinaBrowser", "AtlasBrowser"] {
                let legacy_dir = base.join(legacy_name);
                if legacy_dir.exists() {
                    if std::fs::rename(&legacy_dir, &new_dir).is_err() {
                        let _ = std::fs::create_dir_all(&new_dir);
                        let _ = std::fs::copy(
                            legacy_dir.join("settings.json"),
                            new_dir.join("settings.json"),
                        );
                    }
                    break;
                }
            }
        }
        new_dir
    } else {
        std::env::temp_dir().join("GatewayBrowser")
    }
}

fn build_gateway_window_icon(size: u32) -> tauri::image::Image<'static> {
    let mut out = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let sd_rbox = |px: f32, py: f32, hx: f32, hy: f32, r: f32| -> f32 {
        let qx = px.abs() - (hx - r);
        let qy = py.abs() - (hy - r);
        let ox = qx.max(0.0);
        let oy = qy.max(0.0);
        (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
    };

    for py in 0..size {
        for px in 0..size {
            let mut ar = 0.0f32;
            let mut ag = 0.0f32;
            let mut ab = 0.0f32;
            let mut aa = 0.0f32;

            for sy in 0..3 {
                for sx in 0..3 {
                    let u = ((px as f32) + (sx as f32 + 0.5) / 3.0) / s;
                    let v = ((py as f32) + (sy as f32 + 0.5) / 3.0) / s;
                    let cx = u - 0.5;
                    let cy = v - 0.5;
                    let d_bg = sd_rbox(cx, cy, 0.445, 0.445, 0.21);
                    if d_bg <= 0.0 {
                        let sheen = (1.0 - v).powf(1.8) * 0.055;
                        let mut r = 0.045 + sheen;
                        let mut g = 0.045 + sheen;
                        let mut b = 0.052 + sheen * 1.15;
                        if d_bg > -0.018 {
                            let rim = (1.0 - (-d_bg / 0.018)).clamp(0.0, 1.0) * 0.14;
                            r += rim;
                            g += rim;
                            b += rim * 1.05;
                        }
                        let arch_cy = -0.05;
                        let outer_r = 0.245;
                        let inner_r = 0.132;
                        let bottom_y = 0.265;
                        let in_outer = if cy <= arch_cy {
                            (cx * cx + (cy - arch_cy) * (cy - arch_cy)).sqrt() <= outer_r
                        } else {
                            cx.abs() <= outer_r && cy <= bottom_y
                        };
                        let in_inner = if cy <= arch_cy {
                            (cx * cx + (cy - arch_cy) * (cy - arch_cy)).sqrt() < inner_r
                        } else {
                            cx.abs() < inner_r && cy <= bottom_y + 0.02
                        };
                        let in_bar = cx >= -0.015 && cx <= outer_r && (cy - 0.065).abs() <= 0.046;
                        let in_slit =
                            cx > inner_r - 0.01 && cx <= outer_r + 0.01 && cy > 0.111 && cy < 0.158;
                        if (in_outer && !in_inner && !in_slit) || in_bar {
                            r = 0.973;
                            g = 0.973;
                            b = 0.969;
                        }
                        let ddx = cx + 0.015;
                        let ddy = cy - 0.065;
                        if (ddx * ddx + ddy * ddy).sqrt() <= 0.052 {
                            r = 0.22;
                            g = 0.35;
                            b = 1.0;
                        }
                        ar += r.clamp(0.0, 1.0);
                        ag += g.clamp(0.0, 1.0);
                        ab += b.clamp(0.0, 1.0);
                        aa += 1.0;
                    }
                }
            }

            let idx = ((py * size + px) * 4) as usize;
            if aa > 0.0 {
                let a_norm = aa / 9.0;
                out[idx] = ((ar / aa) * 255.0).round() as u8;
                out[idx + 1] = ((ag / aa) * 255.0).round() as u8;
                out[idx + 2] = ((ab / aa) * 255.0).round() as u8;
                out[idx + 3] = (a_norm * 255.0).round() as u8;
            }
        }
    }
    tauri::image::Image::new_owned(out, size, size)
}
