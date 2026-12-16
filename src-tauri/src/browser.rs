use crate::adblock_engine::{build_adblock_dom_script, AdblockState};
use crate::network::NetworkState;
use crate::windows_native::{self, ProcessMemoryDetail};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use tauri::webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl};
use url::Url;

#[cfg(windows)]
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Settings4, ICoreWebView2_19, ICoreWebView2_22,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
};
#[cfg(windows)]
use webview2_com::{take_pwstr, SourceChangedEventHandler, WebResourceRequestedEventHandler};
#[cfg(windows)]
use windows::core::{Interface, HSTRING, PWSTR};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewportRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn default_wallpaper_mode() -> String {
    "minimal".to_string()
}

fn default_accent_color() -> String {
    "indigo".to_string()
}

fn default_design_epoch() -> u8 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,
    pub sound_enabled: bool,
    pub sound_volume: f64,
    pub auto_sleep_minutes: u64,
    pub search_engine: String,
    pub ephemeral_session: bool,
    pub sidebar_open: bool,
    #[serde(default)]
    pub sidebar_pinned: bool,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    #[serde(default = "default_wallpaper_mode")]
    pub wallpaper_mode: String,
    #[serde(default)]
    pub custom_wallpaper: String,
    #[serde(default)]
    pub design_epoch: u8,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "light".to_string(),
            sound_enabled: true,
            sound_volume: 0.35,
            auto_sleep_minutes: 5,
            search_engine: "duckduckgo".to_string(),
            ephemeral_session: true,
            sidebar_open: true,
            sidebar_pinned: false,
            accent_color: default_accent_color(),
            wallpaper_mode: default_wallpaper_mode(),
            custom_wallpaper: String::new(),
            design_epoch: default_design_epoch(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryTelemetry {
    pub working_set_mb: f64,
    pub private_bytes_mb: f64,
    pub active_webviews: usize,
    pub sleeping_tabs: usize,
    pub estimated_saved_mb: usize,
    pub processes: Vec<ProcessMemoryDetail>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TabLoadPayload {
    tab_id: String,
    url: String,
    event: String,
    can_go_back: bool,
    can_go_forward: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TabTitlePayload {
    tab_id: String,
    title: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TabNavUpdatePayload {
    tab_id: String,
    url: String,
    can_go_back: bool,
    can_go_forward: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct NewTabRequestPayload {
    url: String,
}

struct BrowserInner {
    active_tab_id: Option<String>,
    open_webviews: HashSet<String>,
    webview_labels: HashMap<String, String>,
    next_seq: u64,
    last_urls: HashMap<String, String>,
    nav_flags: HashMap<String, (bool, bool)>,
    ephemeral_dir: PathBuf,
    settings_path: PathBuf,
    settings: AppSettings,
}

#[derive(Clone)]
pub struct BrowserState {
    inner: Arc<RwLock<BrowserInner>>,
    adblock: AdblockState,
    network: NetworkState,
}

impl BrowserState {
    pub fn new(app_data_dir: PathBuf, adblock: AdblockState, network: NetworkState) -> Self {
        let _ = fs::create_dir_all(&app_data_dir);
        let settings_path = app_data_dir.join("settings.json");
        let mut settings = fs::read_to_string(&settings_path)
            .ok()
            .and_then(|s| serde_json::from_str::<AppSettings>(&s).ok())
            .unwrap_or_default();

        if settings.design_epoch < 2 {
            settings.design_epoch = 2;
            settings.wallpaper_mode = "minimal".to_string();
            settings.accent_color = "indigo".to_string();
            if let Ok(raw) = serde_json::to_string_pretty(&settings) {
                let _ = fs::write(&settings_path, raw);
            }
        }

        let ephemeral_dir = std::env::temp_dir().join(format!("gateway-ephemeral-{}", std::process::id()));
        cleanup_stale_ephemeral_dirs(&ephemeral_dir);
        let _ = fs::create_dir_all(&ephemeral_dir);

        Self {
            inner: Arc::new(RwLock::new(BrowserInner {
                active_tab_id: None,
                open_webviews: HashSet::new(),
                webview_labels: HashMap::new(),
                next_seq: 1,
                last_urls: HashMap::new(),
                nav_flags: HashMap::new(),
                ephemeral_dir,
                settings_path,
                settings,
            })),
            adblock,
            network,
        }
    }

    fn get_tab_webview(&self, app: &AppHandle, tab_id: &str) -> Option<Webview> {
        let label = self
            .inner
            .read()
            .ok()
            .and_then(|g| g.webview_labels.get(tab_id).cloned())?;
        app.get_webview(&label)
    }

    fn allocate_webview_label(&self, tab_id: &str) -> String {
        if let Ok(mut guard) = self.inner.write() {
            let seq = guard.next_seq;
            guard.next_seq = guard.next_seq.saturating_add(1);
            let label = format!("tab-{tab_id}-g{seq}");
            guard.webview_labels.insert(tab_id.to_string(), label.clone());
            return label;
        }
        format!("tab-{tab_id}-g0")
    }

    pub fn set_nav_flags(&self, tab_id: &str, can_back: bool, can_fwd: bool) {
        if let Ok(mut guard) = self.inner.write() {
            guard.nav_flags.insert(tab_id.to_string(), (can_back, can_fwd));
        }
    }

    pub fn get_nav_flags(&self, tab_id: &str) -> (bool, bool) {
        self.inner
            .read()
            .ok()
            .and_then(|g| g.nav_flags.get(tab_id).copied())
            .unwrap_or((false, false))
    }

    pub fn reload_open_tabs_for_adblock(&self, app: &AppHandle) {
        let labels: Vec<String> = self
            .inner
            .read()
            .map(|g| {
                g.open_webviews
                    .iter()
                    .filter_map(|tid| g.webview_labels.get(tid).cloned())
                    .collect()
            })
            .unwrap_or_default();
        let enabled = self.adblock.is_enabled();
        let cosmetic = self.adblock.is_cosmetic_enabled();
        let dom_js = build_adblock_dom_script(enabled, cosmetic);
        for label in labels {
            if let Some(wv) = app.get_webview(&label) {
                if !enabled {
                    let _ = wv.eval(
                        "(function(){window.__gatewayAdblockConfig={enabled:false,cosmetic:false};const s=document.getElementById('gateway-shield-css');if(s)s.remove();const c=document.getElementById('gateway-cosmetic');if(c)c.remove();})();",
                    );
                } else {
                    let _ = wv.eval(&dom_js);
                }
            }
        }
    }

    pub fn settings(&self) -> AppSettings {
        self.inner.read().expect("browser lock").settings.clone()
    }

    pub fn save_settings(&self, mut new_settings: AppSettings) -> AppSettings {
        new_settings.design_epoch = new_settings.design_epoch.max(2);
        if let Ok(mut guard) = self.inner.write() {
            guard.settings = new_settings.clone();
            if let Ok(json) = serde_json::to_string_pretty(&new_settings) {
                let _ = fs::write(&guard.settings_path, json);
            }
        }
        new_settings
    }

    pub fn ephemeral_dir(&self) -> PathBuf {
        self.inner.read().expect("browser lock").ephemeral_dir.clone()
    }

    pub fn shared_browser_args(&self) -> String {
        let relay_port = self.network.relay_port();
        format!(
            "--proxy-server=http://127.0.0.1:{relay_port} \
             --proxy-bypass-list=<-loopback>;tauri.localhost;*.tauri.localhost \
             --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,InterestCohort,PrivacySandboxAdsAPIsOverride,OptimizationHints,MediaRouter,Translate \
             --disable-background-networking \
             --disable-component-update \
             --renderer-process-limit=3 \
             --no-pings \
             --disable-domain-reliability \
             --disable-breakpad \
             --disable-sync \
             --no-first-run"
        )
    }

    pub fn wipe_ephemeral_dir(&self) {
        let dir = self.ephemeral_dir();
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
    }

    pub fn cleanup_on_exit(&self, app: &AppHandle) {
        self.wipe_all_tabs(app);
        let dir = self.ephemeral_dir();
        let _ = fs::remove_dir_all(&dir);
    }

    pub fn active_webview_count(&self) -> usize {
        self.inner
            .read()
            .map(|g| g.open_webviews.len())
            .unwrap_or(0)
    }

    pub fn is_active_tab(&self, tab_id: &str) -> bool {
        self.inner
            .read()
            .map(|g| g.active_tab_id.as_deref() == Some(tab_id))
            .unwrap_or(false)
    }

    pub fn open_or_focus(
        &self,
        app: &AppHandle,
        tab_id: &str,
        raw_url: &str,
        rect: ViewportRect,
        show_immediately: bool,
    ) -> Result<(), String> {
        let clean_url = self.adblock.sanitize_url(raw_url);
        let parsed = Url::parse(&clean_url).map_err(|e| format!("URL invalide: {e}"))?;
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return Err("Seuls les protocoles HTTP/HTTPS sont autorisés.".to_string());
        }

        // Hide all other child webviews first
        self.hide_all_except(app, Some(tab_id));

        if let Ok(mut guard) = self.inner.write() {
            guard.active_tab_id = Some(tab_id.to_string());
            guard.last_urls.insert(tab_id.to_string(), clean_url.clone());
        }

        if let Some(existing) = self.get_tab_webview(app, tab_id) {
            let _ = existing.set_position(LogicalPosition::new(rect.x, rect.y));
            let _ = existing.set_size(LogicalSize::new(rect.width.max(100.0), rect.height.max(100.0)));
            if show_immediately {
                set_webview_memory_level(&existing, false);
                let _ = existing.show();
                promote_child_webview_zorder(app, &existing);
            } else {
                let _ = existing.hide();
            }
            return Ok(());
        }

        self.create_child_webview(app, tab_id, parsed, rect)
    }

    pub fn navigate(&self, app: &AppHandle, tab_id: &str, raw_url: &str) -> Result<String, String> {
        let clean_url = self.adblock.sanitize_url(raw_url);
        let parsed = Url::parse(&clean_url).map_err(|e| format!("URL invalide: {e}"))?;
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return Err("Seuls les protocoles HTTP/HTTPS sont autorisés.".to_string());
        }

        if let Ok(mut guard) = self.inner.write() {
            guard.last_urls.insert(tab_id.to_string(), clean_url.clone());
        }

        if let Some(wv) = self.get_tab_webview(app, tab_id) {
            let _ = wv.hide();
            wv.navigate(parsed).map_err(|e| format!("Navigation échouée: {e}"))?;
        }
        Ok(clean_url)
    }

    pub fn hide_all(&self, app: &AppHandle) {
        if let Ok(mut guard) = self.inner.write() {
            guard.active_tab_id = None;
        }
        self.hide_all_except(app, None);
    }

    fn hide_all_except(&self, app: &AppHandle, keep_tab_id: Option<&str>) {
        let labels: Vec<String> = self
            .inner
            .read()
            .map(|g| {
                g.open_webviews
                    .iter()
                    .filter(|tid| keep_tab_id != Some(tid.as_str()))
                    .filter_map(|tid| g.webview_labels.get(tid).cloned())
                    .collect()
            })
            .unwrap_or_default();

        for label in labels {
            if let Some(wv) = app.get_webview(&label) {
                set_webview_memory_level(&wv, true);
                let _ = wv.hide();
            }
        }
    }

    pub fn resize(&self, app: &AppHandle, tab_id: &str, rect: ViewportRect) {
        if let Some(wv) = self.get_tab_webview(app, tab_id) {
            let _ = wv.set_position(LogicalPosition::new(rect.x, rect.y));
            let _ = wv.set_size(LogicalSize::new(rect.width.max(100.0), rect.height.max(100.0)));
        }
    }

    pub fn sleep_tab(&self, app: &AppHandle, tab_id: &str) {
        let old_label = if let Ok(mut guard) = self.inner.write() {
            guard.open_webviews.remove(tab_id);
            if guard.active_tab_id.as_deref() == Some(tab_id) {
                guard.active_tab_id = None;
            }
            guard.webview_labels.remove(tab_id)
        } else {
            None
        };

        if let Some(label) = old_label {
            if let Some(wv) = app.get_webview(&label) {
                set_webview_memory_level(&wv, true);
                let _ = wv.hide();
            }
            // Defer heavy synchronous ICoreWebView2Controller::Close until close/switch animations finish
            let app_c = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(480));
                let app_main = app_c.clone();
                let _ = app_c.run_on_main_thread(move || {
                    if let Some(wv) = app_main.get_webview(&label) {
                        let _ = wv.close();
                    }
                });
            });
        }
    }

    pub fn close_tab(&self, app: &AppHandle, tab_id: &str) {
        self.sleep_tab(app, tab_id);
        if let Ok(mut guard) = self.inner.write() {
            guard.last_urls.remove(tab_id);
            guard.nav_flags.remove(tab_id);
        }
    }

    pub fn wipe_all_tabs(&self, app: &AppHandle) {
        let labels: Vec<String> = self
            .inner
            .read()
            .map(|g| g.webview_labels.values().cloned().collect())
            .unwrap_or_default();
        for label in labels {
            if let Some(wv) = app.get_webview(&label) {
                let _ = wv.close();
            }
        }
        if let Ok(mut guard) = self.inner.write() {
            guard.open_webviews.clear();
            guard.webview_labels.clear();
            guard.active_tab_id = None;
            guard.nav_flags.clear();
        }
        self.wipe_ephemeral_dir();
    }

    pub fn go_back(&self, app: &AppHandle, tab_id: &str) {
        if let Some(wv) = self.get_tab_webview(app, tab_id) {
            #[cfg(windows)]
            let _ = wv.with_webview(|pw| unsafe {
                if let Ok(core) = pw.controller().CoreWebView2() {
                    let _ = core.GoBack();
                }
            });
            #[cfg(not(windows))]
            let _ = wv.eval("window.history.back()");
        }
    }

    pub fn go_forward(&self, app: &AppHandle, tab_id: &str) {
        if let Some(wv) = self.get_tab_webview(app, tab_id) {
            #[cfg(windows)]
            let _ = wv.with_webview(|pw| unsafe {
                if let Ok(core) = pw.controller().CoreWebView2() {
                    let _ = core.GoForward();
                }
            });
            #[cfg(not(windows))]
            let _ = wv.eval("window.history.forward()");
        }
    }

    pub fn reload(&self, app: &AppHandle, tab_id: &str) {
        if let Some(wv) = self.get_tab_webview(app, tab_id) {
            let _ = wv.hide();
            let _ = wv.reload();
        }
    }

    pub fn reveal_if_active(&self, app: &AppHandle, tab_id: &str) {
        if self.is_active_tab(tab_id) {
            if let Some(wv) = self.get_tab_webview(app, tab_id) {
                set_webview_memory_level(&wv, false);
                let _ = wv.show();
                promote_child_webview_zorder(app, &wv);
            }
        }
    }

    pub fn autofill_credentials(
        &self,
        app: &AppHandle,
        tab_id: &str,
        username: &str,
        password: &str,
    ) -> Result<(), String> {
        let Some(wv) = self.get_tab_webview(app, tab_id) else {
            return Err("Ouvrez la page cible dans l'onglet actif avant le remplissage.".to_string());
        };
        let user_json = serde_json::to_string(username).unwrap_or_else(|_| "\"\"".to_string());
        let pass_json = serde_json::to_string(password).unwrap_or_else(|_| "\"\"".to_string());

        let js = format!(
            r#"(function() {{
                const u = {user_json};
                const p = {pass_json};
                const setNativeValue = (el, val) => {{
                    if (!el) return;
                    const proto = Object.getPrototypeOf(el);
                    const desc = Object.getOwnPropertyDescriptor(proto, 'value');
                    if (desc && desc.set) desc.set.call(el, val);
                    else el.value = val;
                    el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                    el.dispatchEvent(new Event('change', {{ bubbles: true }}));
                }};
                const pwField = document.querySelector('input[type="password"]:not([disabled])');
                const userField =
                    document.querySelector('input[autocomplete="username"]:not([disabled])') ||
                    document.querySelector('input[type="email"]:not([disabled])') ||
                    document.querySelector('input[name*="user" i]:not([type="hidden"]):not([disabled])') ||
                    document.querySelector('input[name*="mail" i]:not([type="hidden"]):not([disabled])') ||
                    document.querySelector('input[type="text"]:not([disabled])');
                if (userField) setNativeValue(userField, u);
                if (pwField) setNativeValue(pwField, p);
            }})();"#
        );
        wv.eval(js).map_err(|e| format!("Injection remplissage échouée: {e}"))
    }

    fn create_child_webview(
        &self,
        app: &AppHandle,
        tab_id: &str,
        parsed_url: Url,
        rect: ViewportRect,
    ) -> Result<(), String> {
        let main_win = app
            .get_window("main")
            .ok_or_else(|| "Fenêtre principale introuvable".to_string())?;

        let label = self.allocate_webview_label(tab_id);
        let ephemeral_dir = self.ephemeral_dir();
        let browser_args = self.shared_browser_args();

        let tid_title = tab_id.to_string();
        let app_title = app.clone();

        let tid_load = tab_id.to_string();
        let app_load = app.clone();
        let state_load = self.clone();

        let app_new_win = app.clone();

        let combined_init_script = format!(
            "{}\n{}",
            build_privacy_init_script(
                self.adblock.fingerprint_shield_enabled(),
                self.network.block_webrtc_enabled(),
            ),
            build_adblock_dom_script(
                self.adblock.is_enabled(),
                self.adblock.is_cosmetic_enabled(),
            )
        );

        let builder = WebviewBuilder::new(&label, WebviewUrl::External(parsed_url))
            .incognito(true)
            .data_directory(ephemeral_dir)
            .additional_browser_args(&browser_args)
            .focused(false)
            .initialization_script_for_all_frames(&combined_init_script)
            .on_new_window(move |url, _features| {
                if url.scheme() == "http" || url.scheme() == "https" {
                    let _ = app_new_win.emit(
                        "gateway://new-tab-request",
                        NewTabRequestPayload {
                            url: url.to_string(),
                        },
                    );
                }
                NewWindowResponse::Deny
            })
            .on_document_title_changed(move |_wv, title| {
                let _ = app_title.emit(
                    "gateway://tab-title",
                    TabTitlePayload {
                        tab_id: tid_title.clone(),
                        title,
                    },
                );
            })
            .on_page_load(move |wv, payload| {
                let url_str = payload.url().to_string();
                let (can_go_back, can_go_forward) = state_load.get_nav_flags(&tid_load);
                match payload.event() {
                    PageLoadEvent::Started => {
                        let _ = app_load.emit(
                            "gateway://tab-load",
                            TabLoadPayload {
                                tab_id: tid_load.clone(),
                                url: url_str,
                                event: "started".to_string(),
                                can_go_back,
                                can_go_forward,
                            },
                        );
                    }
                    PageLoadEvent::Finished => {
                        let dom_script = build_adblock_dom_script(
                            state_load.adblock.is_enabled(),
                            state_load.adblock.is_cosmetic_enabled(),
                        );
                        let _ = wv.eval(&dom_script);
                        if let Some(css) = state_load.adblock.cosmetic_css_for_url(&url_str) {
                            let css_json =
                                serde_json::to_string(&css).unwrap_or_else(|_| "\"\"".to_string());
                            let inject_js = format!(
                                "(function(){{let s=document.getElementById('gateway-cosmetic');if(!s){{s=document.createElement('style');s.id='gateway-cosmetic';(document.head||document.documentElement).appendChild(s);}}s.textContent={css_json};}})();"
                            );
                            let _ = wv.eval(inject_js);
                        }
                        if state_load.is_active_tab(&tid_load) {
                            set_webview_memory_level(&wv, false);
                            let _ = wv.show();
                            promote_child_webview_zorder(wv.app_handle(), &wv);
                        }
                        let _ = app_load.emit(
                            "gateway://tab-load",
                            TabLoadPayload {
                                tab_id: tid_load.clone(),
                                url: url_str,
                                event: "finished".to_string(),
                                can_go_back,
                                can_go_forward,
                            },
                        );
                    }
                }
            });

        let webview = main_win
            .add_child(
                builder,
                LogicalPosition::new(rect.x, rect.y),
                LogicalSize::new(rect.width.max(100.0), rect.height.max(100.0)),
            )
            .map_err(|e| format!("Création WebView onglet échouée: {e}"))?;

        // Keep hidden initially until PageLoadEvent::Finished so our Liquid Loader shines cleanly
        let _ = webview.hide();
        configure_webview_clipsiblings(&webview, false);

        if let Ok(mut guard) = self.inner.write() {
            guard.open_webviews.insert(tab_id.to_string());
        }

        // Attach Windows WebView2 deep request interception (AdBlock across frames/workers) + privacy settings
        #[cfg(windows)]
        {
            let adblock_hook = self.adblock.clone();
            let app_hook = app.clone();
            let tid_hook = tab_id.to_string();
            let app_src = app.clone();
            let tid_src = tab_id.to_string();
            let state_src = self.clone();
            let _ = webview.with_webview(move |platform_wv| unsafe {
                let controller = platform_wv.controller();
                let env = platform_wv.environment();
                if let Ok(core) = controller.CoreWebView2() {
                    if let Ok(settings) = core.Settings() {
                        let _ = settings.SetIsStatusBarEnabled(false);
                        if let Ok(s4) = settings.cast::<ICoreWebView2Settings4>() {
                            let _ = s4.SetIsGeneralAutofillEnabled(false);
                            let _ = s4.SetIsPasswordAutosaveEnabled(false);
                        }
                    }

                    // Intercept all HTTP/HTTPS subresources across documents, iframes & workers
                    let filter_star = HSTRING::from("*");
                    if let Ok(core22) = core.cast::<ICoreWebView2_22>() {
                        let _ = core22.AddWebResourceRequestedFilterWithRequestSourceKinds(
                            &filter_star,
                            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                            COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                        );
                    } else {
                        let _ = core.AddWebResourceRequestedFilter(
                            &filter_star,
                            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                        );
                    }

                    let mut tok_req = Default::default();
                    let _ = core.add_WebResourceRequested(
                        &WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
                            let Some(args) = args else {
                                return Ok(());
                            };
                            let req = args.Request()?;
                            let mut uri_ptr = PWSTR::null();
                            req.Uri(&mut uri_ptr)?;
                            let req_url = take_pwstr(uri_ptr);

                            let source_url = if let Some(wv) = sender {
                                let mut src_ptr = PWSTR::null();
                                if wv.Source(&mut src_ptr).is_ok() {
                                    take_pwstr(src_ptr)
                                } else {
                                    String::new()
                                }
                            } else {
                                String::new()
                            };

                            let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
                            let _ = args.ResourceContext(&mut ctx);
                            let rtype = map_resource_context(ctx);

                            if adblock_hook.should_block_request(&req_url, &source_url, rtype) {
                                if let Ok(resp) = env.CreateWebResourceResponse(
                                    None,
                                    403,
                                    &HSTRING::from("Blocked by GATEWAY Shield"),
                                    &HSTRING::from("Content-Type: text/plain"),
                                ) {
                                    let _ = args.SetResponse(&resp);
                                }
                                let _ = app_hook.emit("gateway://tab-blocked", &tid_hook);
                            }
                            Ok(())
                        })),
                        &mut tok_req,
                    );

                    // Track SPA URL changes (History API pushState / replaceState) + accurate back/fwd state
                    let mut tok_src = Default::default();
                    let _ = core.add_SourceChanged(
                        &SourceChangedEventHandler::create(Box::new(move |sender, _| {
                            let Some(wv) = sender else {
                                return Ok(());
                            };
                            let mut src_ptr = PWSTR::null();
                            if wv.Source(&mut src_ptr).is_ok() {
                                let url = take_pwstr(src_ptr);
                                let mut back = false.into();
                                let mut fwd = false.into();
                                let _ = wv.CanGoBack(&mut back);
                                let _ = wv.CanGoForward(&mut fwd);
                                state_src.set_nav_flags(&tid_src, back.as_bool(), fwd.as_bool());
                                let _ = app_src.emit(
                                    "gateway://tab-source",
                                    TabNavUpdatePayload {
                                        tab_id: tid_src.clone(),
                                        url,
                                        can_go_back: back.as_bool(),
                                        can_go_forward: fwd.as_bool(),
                                    },
                                );
                            }
                            Ok(())
                        })),
                        &mut tok_src,
                    );
                }
            });
        }

        Ok(())
    }

    pub fn telemetry(&self, active_ui_count: usize, sleeping_tabs: usize) -> MemoryTelemetry {
        let (working_set_mb, private_bytes_mb, processes) =
            windows_native::measure_process_tree_memory();
        let active_webviews = self.active_webview_count().max(active_ui_count);
        MemoryTelemetry {
            working_set_mb,
            private_bytes_mb,
            active_webviews,
            sleeping_tabs,
            estimated_saved_mb: sleeping_tabs * 68,
            processes,
        }
    }
}

fn cleanup_stale_ephemeral_dirs(current_dir: &PathBuf) {
    let temp = std::env::temp_dir();
    let Ok(entries) = fs::read_dir(&temp) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() || &path == current_dir {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some(pid_str) = name.strip_prefix("gateway-ephemeral-") {
            if let Ok(pid) = pid_str.parse::<u32>() {
                if !is_pid_running(pid) {
                    let _ = fs::remove_dir_all(&path);
                }
            }
        }
    }
}

#[cfg(windows)]
fn is_pid_running(pid: u32) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut code: u32 = 0;
            let active = GetExitCodeProcess(h, &mut code).is_ok() && code == 259;
            let _ = CloseHandle(h);
            return active;
        }
    }
    false
}

#[cfg(not(windows))]
fn is_pid_running(_pid: u32) -> bool {
    false
}

pub fn configure_webview_clipsiblings(wv: &Webview, bring_to_top: bool) {
    #[cfg(windows)]
    let _ = wv.with_webview(move |pw| unsafe {
        let mut container_hwnd = windows::Win32::Foundation::HWND::default();
        if pw.controller().ParentWindow(&mut container_hwnd).is_ok() {
            windows_native::apply_clipsiblings_and_zorder(container_hwnd, bring_to_top);
        }
    });
    #[cfg(not(windows))]
    let _ = (wv, bring_to_top);
}

pub fn promote_child_webview_zorder(app: &AppHandle, child_wv: &Webview) {
    if let Some(main_wv) = app.get_webview("main") {
        configure_webview_clipsiblings(&main_wv, false);
    }
    configure_webview_clipsiblings(child_wv, true);
}

pub fn set_webview_memory_level(wv: &Webview, low: bool) {
    #[cfg(windows)]
    let _ = wv.with_webview(move |pw| unsafe {
        if let Ok(core) = pw.controller().CoreWebView2() {
            if let Ok(core19) = core.cast::<ICoreWebView2_19>() {
                let lvl = if low {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                };
                let _ = core19.SetMemoryUsageTargetLevel(lvl);
            }
        }
    });
    #[cfg(not(windows))]
    let _ = (wv, low);
}

#[cfg(windows)]
fn map_resource_context(ctx: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
        "document"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT {
        "script"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE {
        "image"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET {
        "stylesheet"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST {
        "xmlhttprequest"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT {
        "font"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA {
        "media"
    } else if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING {
        "ping"
    } else {
        "other"
    }
}

fn build_privacy_init_script(fingerprint_shield: bool, block_webrtc: bool) -> String {
    let mut script = String::from(
        r#"(function() {
  try {
    Object.defineProperty(navigator, 'globalPrivacyControl', { get: () => true });
    Object.defineProperty(navigator, 'doNotTrack', { get: () => '1' });
"#,
    );

    if fingerprint_shield {
        script.push_str(
            r#"
    navigator.sendBeacon = function() { return true; };
    if ('getBattery' in navigator) {
      navigator.getBattery = () => Promise.reject(new DOMException('Blocked', 'SecurityError'));
    }
    try { Object.defineProperty(navigator, 'hardwareConcurrency', { get: () => 4 }); } catch (_) {}
    try { Object.defineProperty(navigator, 'deviceMemory', { get: () => 4 }); } catch (_) {}
"#,
        );
    }

    if block_webrtc {
        script.push_str(
            r#"
    const OrigRTC = window.RTCPeerConnection || window.webkitRTCPeerConnection;
    if (OrigRTC) {
      const WrappedRTC = function(config, constraints) {
        const safeCfg = Object.assign({}, config || {}, { iceTransportPolicy: 'relay' });
        return new OrigRTC(safeCfg, constraints);
      };
      WrappedRTC.prototype = OrigRTC.prototype;
      window.RTCPeerConnection = WrappedRTC;
      if (window.webkitRTCPeerConnection) window.webkitRTCPeerConnection = WrappedRTC;
    }
"#,
        );
    }

    script.push_str("  } catch (_) {}\n})();\n");
    script
}
