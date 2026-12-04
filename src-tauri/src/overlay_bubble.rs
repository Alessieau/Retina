use serde::Deserialize;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BubbleSyncParams {
    pub visible: bool,
    pub dark_theme: bool,
    pub tab_count: usize,
    pub active_idx: usize,
    pub sleeping_mask: u32,
    pub accent_rgb: [u8; 3],
    pub stage_left: f64,
    pub stage_top: f64,
    pub stage_height: f64,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DrawerOverlayParams {
    pub active: bool,
    pub ignore_cursor: bool,
    pub stage_left: f64,
    pub stage_top: f64,
    pub stage_height: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct VisualKey {
    dark_theme: bool,
    tab_count: usize,
    active_idx: usize,
    sleeping_mask: u32,
    accent_rgb: [u8; 3],
    phys_w: i32,
    phys_h: i32,
}

struct OverlayInner {
    hwnd: isize,
    last_params: Option<BubbleSyncParams>,
    last_visual: Option<VisualKey>,
    last_drawer: Option<DrawerOverlayParams>,
    last_drawer_size: Option<(i32, i32)>,
    last_drawer_ignore: Option<bool>,
}

#[derive(Clone)]
pub struct BubbleOverlayState {
    inner: Arc<Mutex<OverlayInner>>,
}

impl BubbleOverlayState {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(OverlayInner {
                hwnd: 0,
                last_params: None,
                last_visual: None,
                last_drawer: None,
                last_drawer_size: None,
                last_drawer_ignore: None,
            })),
        }
    }

    pub fn sync(&self, app: &AppHandle, params: BubbleSyncParams) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.last_params = Some(params);
        }
        self.apply_async(app);
    }

    pub fn sync_drawer(&self, app: &AppHandle, params: DrawerOverlayParams) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.last_drawer = Some(params);
        }
        self.apply_async(app);
    }

    pub fn reposition_for_main_window(&self, app: &AppHandle) {
        self.apply_async(app);
    }

    pub fn destroy(&self, app: &AppHandle) {
        #[cfg(windows)]
        {
            let inner = self.inner.clone();
            let app_c = app.clone();
            let _ = app.run_on_main_thread(move || {
                use windows::Win32::Foundation::HWND;
                use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;
                if let Ok(mut guard) = inner.lock() {
                    if guard.hwnd != 0 {
                        let hwnd = HWND(guard.hwnd as *mut std::ffi::c_void);
                        guard.hwnd = 0;
                        guard.last_visual = None;
                        unsafe {
                            let _ = DestroyWindow(hwnd);
                        }
                    }
                }
                if let Some(drawer_win) = app_c.get_webview_window("drawer-overlay") {
                    let _ = drawer_win.destroy();
                }
            });
        }
        #[cfg(not(windows))]
        let _ = app;
    }

    fn apply_async(&self, app: &AppHandle) {
        #[cfg(windows)]
        {
            let inner = self.inner.clone();
            let app_c = app.clone();
            let _ = app.run_on_main_thread(move || {
                apply_drawer_on_main_thread(&app_c, &inner);
                apply_bubble_on_main_thread(&app_c, &inner);
            });
        }
        #[cfg(not(windows))]
        let _ = app;
    }
}

#[cfg(windows)]
pub fn configure_drawer_overlay_window(app: &AppHandle) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    };
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowLongPtrW, GWLP_HWNDPARENT};

    let Some(main_win) = app.get_window("main") else {
        return;
    };
    let Some(drawer_win) = app.get_webview_window("drawer-overlay") else {
        return;
    };
    let (Ok(raw_main), Ok(raw_drawer)) = (main_win.hwnd(), drawer_win.hwnd()) else {
        return;
    };
    let main_hwnd = HWND(raw_main.0 as *mut std::ffi::c_void);
    let drawer_hwnd = HWND(raw_drawer.0 as *mut std::ffi::c_void);

    unsafe {
        // Attach as owned popup of main so it always floats over WebView2 tabs yet behind external apps
        SetWindowLongPtrW(drawer_hwnd, GWLP_HWNDPARENT, main_hwnd.0 as isize);

        // Disable Windows 11 DWM border & corner frame on transparent host
        let corner_pref = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            drawer_hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner_pref as *const _) as *const std::ffi::c_void,
            std::mem::size_of_val(&corner_pref) as u32,
        );
        let no_border_color: u32 = 0xFFFFFFFE; // DWMWA_COLOR_NONE
        let _ = DwmSetWindowAttribute(
            drawer_hwnd,
            DWMWA_BORDER_COLOR,
            (&no_border_color as *const _) as *const std::ffi::c_void,
            std::mem::size_of_val(&no_border_color) as u32,
        );
    }
    let _ = drawer_win.set_ignore_cursor_events(true);
}

#[cfg(windows)]
pub fn is_cursor_in_logical_rect(
    app: &AppHandle,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
) -> bool {
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let Some(main_win) = app.get_window("main") else {
        return false;
    };
    let Ok(raw_hwnd) = main_win.hwnd() else {
        return false;
    };
    let main_hwnd = HWND(raw_hwnd.0 as *mut std::ffi::c_void);
    unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() {
            return false;
        }
        if !ScreenToClient(main_hwnd, &mut pt).as_bool() {
            return false;
        }
        let dpi = GetDpiForWindow(main_hwnd);
        let scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };
        let lx = pt.x as f64 / scale;
        let ly = pt.y as f64 / scale;
        lx >= left && lx <= right && ly >= top && ly <= bottom
    }
}

#[cfg(not(windows))]
pub fn is_cursor_in_logical_rect(
    _app: &AppHandle,
    _left: f64,
    _top: f64,
    _right: f64,
    _bottom: f64,
) -> bool {
    false
}

#[cfg(windows)]
struct BubbleWindowData {
    app: AppHandle,
    last_emit_ms: std::sync::atomic::AtomicU64,
}

#[cfg(windows)]
fn monotonic_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(windows)]
unsafe extern "system" fn bubble_wnd_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use std::sync::atomic::Ordering;
    use windows::Win32::Foundation::LRESULT;
    use windows::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, GetWindowLongPtrW, SetWindowLongPtrW, GWLP_USERDATA, MA_NOACTIVATE,
        WM_LBUTTONDOWN, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCDESTROY,
    };

    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE | WM_LBUTTONDOWN => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const BubbleWindowData;
            if !ptr.is_null() {
                let data = &*ptr;
                let now = monotonic_ms();
                let prev = data.last_emit_ms.load(Ordering::Relaxed);
                if msg == WM_LBUTTONDOWN || now.saturating_sub(prev) > 90 {
                    data.last_emit_ms.store(now, Ordering::Relaxed);
                    let _ = data.app.emit("gateway://bubble-hover-enter", ());
                }
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut BubbleWindowData;
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[cfg(windows)]
fn ensure_bubble_hwnd(
    app: &AppHandle,
    main_hwnd: windows::Win32::Foundation::HWND,
) -> Option<windows::Win32::Foundation::HWND> {
    use std::ffi::c_void;
    use std::sync::Once;
    use windows::core::w;
    use windows::Win32::Foundation::HINSTANCE;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, RegisterClassExW, SetWindowLongPtrW, GWLP_USERDATA, WNDCLASSEXW,
        WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    };

    static REGISTER_CLASS: Once = Once::new();
    let class_name = w!("GatewayFloatingBubbleOverlay");

    REGISTER_CLASS.call_once(|| unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(bubble_wnd_proc),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
    });

    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            w!(""),
            WS_POPUP,
            0,
            0,
            24,
            84,
            Some(main_hwnd),
            None,
            Some(HINSTANCE::default()),
            None,
        )
        .ok()?;

        let data = Box::new(BubbleWindowData {
            app: app.clone(),
            last_emit_ms: std::sync::atomic::AtomicU64::new(0),
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(data) as isize);
        let _ = std::ptr::null::<c_void>();
        Some(hwnd)
    }
}

#[cfg(windows)]
fn apply_drawer_on_main_thread(app: &AppHandle, inner: &Arc<Mutex<OverlayInner>>) {
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, SetWindowPos, ShowWindow, HWND_TOP, SET_WINDOW_POS_FLAGS, SWP_NOACTIVATE,
        SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE,
    };

    let Some(main_win) = app.get_window("main") else {
        return;
    };
    let Some(drawer_win) = app.get_webview_window("drawer-overlay") else {
        return;
    };
    let (Ok(raw_main), Ok(raw_drawer)) = (main_win.hwnd(), drawer_win.hwnd()) else {
        return;
    };
    let main_hwnd = HWND(raw_main.0 as *mut std::ffi::c_void);
    let drawer_hwnd = HWND(raw_drawer.0 as *mut std::ffi::c_void);

    let (params, prev_size, prev_ignore) = {
        let Ok(guard) = inner.lock() else {
            return;
        };
        (
            guard.last_drawer.clone(),
            guard.last_drawer_size,
            guard.last_drawer_ignore,
        )
    };

    let Some(params) = params else {
        return;
    };

    let minimized = unsafe { IsIconic(main_hwnd).as_bool() };
    if !params.active || minimized {
        if prev_ignore != Some(true) {
            let _ = drawer_win.set_ignore_cursor_events(true);
            if let Ok(mut guard) = inner.lock() {
                guard.last_drawer_ignore = Some(true);
            }
        }
        unsafe {
            let _ = ShowWindow(drawer_hwnd, SW_HIDE);
        }
        return;
    }

    if prev_ignore != Some(params.ignore_cursor) {
        let _ = drawer_win.set_ignore_cursor_events(params.ignore_cursor);
        if let Ok(mut guard) = inner.lock() {
            guard.last_drawer_ignore = Some(params.ignore_cursor);
        }
    }

    let dpi = unsafe { GetDpiForWindow(main_hwnd) };
    let scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };

    let rel_x = params.stage_left.max(0.0);
    let rel_y = params.stage_top.max(4.0);
    let phys_w = (292.0 * scale).round().max(260.0) as i32;
    let phys_h = (params.stage_height * scale).round().max(200.0) as i32;

    let mut origin = POINT { x: 0, y: 0 };
    unsafe {
        let _ = ClientToScreen(main_hwnd, &mut origin);
    }
    let screen_x = origin.x + (rel_x * scale).round() as i32;
    let screen_y = origin.y + (rel_y * scale).round() as i32;

    let size_changed = prev_size != Some((phys_w, phys_h));
    if size_changed {
        if let Ok(mut guard) = inner.lock() {
            guard.last_drawer_size = Some((phys_w, phys_h));
        }
    }

    let mut flags: SET_WINDOW_POS_FLAGS = SWP_NOACTIVATE | SWP_SHOWWINDOW;
    if !size_changed {
        flags |= SWP_NOSIZE;
    }

    unsafe {
        let _ = SetWindowPos(
            drawer_hwnd,
            Some(HWND_TOP),
            screen_x,
            screen_y,
            phys_w,
            phys_h,
            flags,
        );
    }
}

#[cfg(windows)]
fn apply_bubble_on_main_thread(app: &AppHandle, inner: &Arc<Mutex<OverlayInner>>) {
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, SetWindowPos, ShowWindow, HWND_TOP, SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW,
        SW_HIDE,
    };

    let Some(main_win) = app.get_window("main") else {
        return;
    };
    let Ok(raw_main) = main_win.hwnd() else {
        return;
    };
    let main_hwnd = HWND(raw_main.0 as *mut std::ffi::c_void);

    let (params, existing_hwnd, last_visual) = {
        let Ok(guard) = inner.lock() else {
            return;
        };
        (
            guard.last_params.clone(),
            guard.hwnd,
            guard.last_visual.clone(),
        )
    };

    let Some(params) = params else {
        return;
    };

    let minimized = unsafe { IsIconic(main_hwnd).as_bool() };
    if !params.visible || minimized {
        if existing_hwnd != 0 {
            unsafe {
                let _ = ShowWindow(HWND(existing_hwnd as *mut std::ffi::c_void), SW_HIDE);
            }
        }
        return;
    }

    let hwnd = if existing_hwnd != 0 {
        HWND(existing_hwnd as *mut std::ffi::c_void)
    } else {
        let Some(created) = ensure_bubble_hwnd(app, main_hwnd) else {
            return;
        };
        if let Ok(mut guard) = inner.lock() {
            guard.hwnd = created.0 as isize;
        }
        created
    };

    let dpi = unsafe { GetDpiForWindow(main_hwnd) };
    let scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };

    let strokes = params.tab_count.clamp(1, 8);
    // Slightly fuller yet minimalist Clear Glass pill (18px visual pill inside 24px hover canvas)
    let logical_w = 24.0f64;
    let logical_h = (34.0 + (strokes as f64) * 9.0).clamp(62.0, 140.0);

    let phys_w = (logical_w * scale).round().max(18.0) as i32;
    let phys_h = (logical_h * scale).round().max(52.0) as i32;

    let rel_x = (params.stage_left + 4.0).max(3.0);
    let rel_y = params.stage_top + ((params.stage_height - logical_h) * 0.5).max(8.0);

    let mut origin = POINT { x: 0, y: 0 };
    unsafe {
        let _ = ClientToScreen(main_hwnd, &mut origin);
    }
    let screen_x = origin.x + (rel_x * scale).round() as i32;
    let screen_y = origin.y + (rel_y * scale).round() as i32;

    let vkey = VisualKey {
        dark_theme: params.dark_theme,
        tab_count: strokes,
        active_idx: params.active_idx.min(strokes.saturating_sub(1)),
        sleeping_mask: params.sleeping_mask,
        accent_rgb: params.accent_rgb,
        phys_w,
        phys_h,
    };

    if last_visual.as_ref() != Some(&vkey) {
        update_layered_pill_bitmap(hwnd, screen_x, screen_y, scale as f32, &vkey);
        if let Ok(mut guard) = inner.lock() {
            guard.last_visual = Some(vkey);
        }
    }

    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOP),
            screen_x,
            screen_y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

#[cfg(windows)]
fn blend_pixel(buf: &mut [u8], x: i32, y: i32, w: i32, h: i32, r: f32, g: f32, b: f32, a: f32) {
    if x < 0 || y < 0 || x >= w || y >= h || a <= 0.001 {
        return;
    }
    let idx = ((y * w + x) * 4) as usize;
    let dst_b = buf[idx] as f32 / 255.0;
    let dst_g = buf[idx + 1] as f32 / 255.0;
    let dst_r = buf[idx + 2] as f32 / 255.0;
    let dst_a = buf[idx + 3] as f32 / 255.0;

    let a_clamped = a.clamp(0.0, 1.0);
    let out_a = (a_clamped + dst_a * (1.0 - a_clamped)).clamp(0.0, 1.0);
    let out_r = (r * a_clamped + dst_r * (1.0 - a_clamped)).clamp(0.0, 1.0);
    let out_g = (g * a_clamped + dst_g * (1.0 - a_clamped)).clamp(0.0, 1.0);
    let out_b = (b * a_clamped + dst_b * (1.0 - a_clamped)).clamp(0.0, 1.0);

    buf[idx] = (out_b * 255.0).round().clamp(0.0, 255.0) as u8;
    buf[idx + 1] = (out_g * 255.0).round().clamp(0.0, 255.0) as u8;
    buf[idx + 2] = (out_r * 255.0).round().clamp(0.0, 255.0) as u8;
    buf[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

#[cfg(windows)]
fn draw_aa_rounded_rect(
    buf: &mut [u8],
    w: i32,
    h: i32,
    cx: f32,
    cy: f32,
    rw: f32,
    rh: f32,
    radius: f32,
    r: f32,
    g: f32,
    b: f32,
    alpha: f32,
) {
    let hw = rw * 0.5;
    let hh = rh * 0.5;
    let rad = radius.min(hw).min(hh);
    let x0 = ((cx - hw - 1.5).floor() as i32).max(0);
    let x1 = ((cx + hw + 1.5).ceil() as i32).min(w - 1);
    let y0 = ((cy - hh - 1.5).floor() as i32).max(0);
    let y1 = ((cy + hh + 1.5).ceil() as i32).min(h - 1);

    for py in y0..=y1 {
        for px in x0..=x1 {
            let dx = (px as f32 + 0.5 - cx).abs() - (hw - rad);
            let dy = (py as f32 + 0.5 - cy).abs() - (hh - rad);
            let qx = dx.max(0.0);
            let qy = dy.max(0.0);
            let sd = (qx * qx + qy * qy).sqrt() + dx.max(dy).min(0.0) - rad;
            let cov = (0.5 - sd).clamp(0.0, 1.0);
            if cov > 0.001 {
                blend_pixel(buf, px, py, w, h, r, g, b, alpha * cov);
            }
        }
    }
}

#[cfg(windows)]
fn update_layered_pill_bitmap(
    hwnd: windows::Win32::Foundation::HWND,
    screen_x: i32,
    screen_y: i32,
    scale: f32,
    key: &VisualKey,
) {
    use windows::Win32::Foundation::{COLORREF, POINT, SIZE};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
        AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS,
    };
    use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

    let w = key.phys_w;
    let h = key.phys_h;
    let mut pixels = vec![0u8; (w * h * 4) as usize];

    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let pill_w = 18.0 * scale;
    let pill_h = h as f32 - 6.0 * scale;
    let hw = pill_w * 0.5;
    let hh = pill_h * 0.5;
    let radius = hw;

    for py in 0..h {
        let fy = py as f32 + 0.5;
        let v_frac = ((fy - (cy - hh)) / pill_h).clamp(0.0, 1.0);
        for px in 0..w {
            let fx = px as f32 + 0.5;
            let dx = (fx - cx).abs() - (hw - radius);
            let dy = (fy - cy).abs() - (hh - radius);
            let qx = dx.max(0.0);
            let qy = dy.max(0.0);
            let sd = (qx * qx + qy * qy).sqrt() + dx.max(dy).min(0.0) - radius;

            if sd < 0.8 {
                let cov = (0.5 - sd).clamp(0.0, 1.0);
                // Clear glass capsule fill + delicate 1px rim highlight
                let rim = ((1.0 - (sd + 0.65 * scale).abs() / (0.9 * scale)).clamp(0.0, 1.0)) * 0.68;
                let top_sheen = (1.0 - v_frac).powf(2.1) * 0.16;
                if key.dark_theme {
                    let base_a = (0.44 + top_sheen + rim * 0.34).clamp(0.0, 0.84) * cov;
                    let fill_rgb = (0.15 + rim * 0.72 + top_sheen).clamp(0.0, 1.0);
                    blend_pixel(
                        &mut pixels,
                        px,
                        py,
                        w,
                        h,
                        fill_rgb,
                        fill_rgb * 1.03,
                        fill_rgb * 1.08,
                        base_a,
                    );
                } else {
                    let base_a = (0.34 + top_sheen + rim * 0.52).clamp(0.0, 0.86) * cov;
                    let rgb = 0.985;
                    blend_pixel(&mut pixels, px, py, w, h, rgb, rgb, 1.0, base_a);
                }
            } else if sd < 3.0 * scale {
                let halo = ((1.0 - sd / (3.0 * scale)).powf(1.8) * 0.15).max(0.01);
                blend_pixel(&mut pixels, px, py, w, h, 0.04, 0.06, 0.1, halo);
            }
        }
    }

    // Hairline horizontal tab strokes inside the Clear Glass capsule
    let strokes = key.tab_count;
    let row_step = 6.8 * scale;
    let total_strokes_h = (strokes as f32) * row_step;
    let sep_plus_h = 16.5 * scale;
    let group_h = total_strokes_h + sep_plus_h;
    let start_y = cy - group_h * 0.5 + 3.4 * scale;

    let ar = key.accent_rgb[0] as f32 / 255.0;
    let ag = key.accent_rgb[1] as f32 / 255.0;
    let ab = key.accent_rgb[2] as f32 / 255.0;

    for i in 0..strokes {
        let sy = start_y + (i as f32) * row_step;
        let is_active = i == key.active_idx;
        let is_sleep = (key.sleeping_mask & (1u32 << i)) != 0;

        if is_active {
            draw_aa_rounded_rect(
                &mut pixels,
                w,
                h,
                cx,
                sy,
                13.5 * scale,
                4.8 * scale,
                2.4 * scale,
                ar,
                ag,
                ab,
                0.32,
            );
            draw_aa_rounded_rect(
                &mut pixels,
                w,
                h,
                cx,
                sy,
                11.2 * scale,
                2.6 * scale,
                1.3 * scale,
                ar,
                ag,
                ab,
                0.96,
            );
        } else {
            let line_w = if is_sleep { 5.4 * scale } else { 8.4 * scale };
            let line_h = 2.0 * scale;
            let (lr, lg, lb, la) = if key.dark_theme {
                (0.92, 0.94, 0.98, if is_sleep { 0.25 } else { 0.48 })
            } else {
                (0.10, 0.12, 0.18, if is_sleep { 0.22 } else { 0.46 })
            };
            draw_aa_rounded_rect(
                &mut pixels,
                w,
                h,
                cx,
                sy,
                line_w,
                line_h,
                line_h * 0.5,
                lr,
                lg,
                lb,
                la,
            );
        }
    }

    let sep_y = start_y + total_strokes_h + 2.0 * scale;
    let (sr, sg, sb) = if key.dark_theme {
        (1.0, 1.0, 1.0)
    } else {
        (0.12, 0.14, 0.18)
    };
    draw_aa_rounded_rect(
        &mut pixels,
        w,
        h,
        cx,
        sep_y,
        9.0 * scale,
        1.1 * scale,
        0.55 * scale,
        sr,
        sg,
        sb,
        0.26,
    );

    let plus_y = sep_y + 8.6 * scale;
    draw_aa_rounded_rect(
        &mut pixels,
        w,
        h,
        cx,
        plus_y,
        7.6 * scale,
        1.6 * scale,
        0.8 * scale,
        sr,
        sg,
        sb,
        0.62,
    );
    draw_aa_rounded_rect(
        &mut pixels,
        w,
        h,
        cx,
        plus_y,
        1.6 * scale,
        7.6 * scale,
        0.8 * scale,
        sr,
        sg,
        sb,
        0.62,
    );

    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let Some(mem_dc) = Some(CreateCompatibleDC(None)).filter(|d| !d.is_invalid()) else {
            return;
        };
        let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        if let Ok(hbmp) = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
        {
            if !bits_ptr.is_null() {
                std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits_ptr as *mut u8, pixels.len());
                let old = SelectObject(mem_dc, hbmp.into());
                let pt_dst = POINT {
                    x: screen_x,
                    y: screen_y,
                };
                let sz = SIZE { cx: w, cy: h };
                let pt_src = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let _ = UpdateLayeredWindow(
                    hwnd,
                    None,
                    Some(&pt_dst),
                    Some(&sz),
                    Some(mem_dc),
                    Some(&pt_src),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                );
                SelectObject(mem_dc, old);
            }
            let _ = DeleteObject(hbmp.into());
        }
        let _ = DeleteDC(mem_dc);
    }
}
