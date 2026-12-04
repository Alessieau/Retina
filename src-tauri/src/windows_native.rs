use serde::Serialize;

#[cfg(windows)]
use std::collections::{HashMap, HashSet};
#[cfg(windows)]
use std::ffi::c_void;
#[cfg(windows)]
use std::ptr::{copy_nonoverlapping, null_mut};
#[cfg(windows)]
use windows::Wdk::System::Threading::{NtQueryInformationProcess, ProcessCommandLineInformation};
#[cfg(windows)]
use windows::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE, HWND, UNICODE_STRING};
#[cfg(windows)]
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
#[cfg(windows)]
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, OpenClipboard, SetClipboardData,
};
#[cfg(windows)]
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
#[cfg(windows)]
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
#[cfg(windows)]
use windows::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX, PROCESS_MEMORY_COUNTERS_EX2,
};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    GetPriorityClass, OpenProcess, BELOW_NORMAL_PRIORITY_CLASS, IDLE_PRIORITY_CLASS,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_STYLE, HWND_BOTTOM, HWND_TOP,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_CLIPSIBLINGS,
};

#[cfg(windows)]
const CF_UNICODETEXT_ID: u32 = 13;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessMemoryDetail {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub role: String,
    pub category: String,
    pub efficiency_mode: bool,
    pub working_set_mb: f64,
    pub private_bytes_mb: f64,
}

#[cfg(windows)]
pub fn apply_window_rounding(hwnd: isize) {
    unsafe {
        let pref = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            HWND(hwnd as *mut c_void),
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&pref as *const _) as *const c_void,
            std::mem::size_of_val(&pref) as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn apply_window_rounding(_hwnd: isize) {}

/// Ensures sibling WebView container HWNDs clip each other cleanly and maintain proper Z-order.
#[cfg(windows)]
pub fn apply_clipsiblings_and_zorder(container_hwnd: HWND, bring_to_top: bool) {
    unsafe {
        let style = GetWindowLongPtrW(container_hwnd, GWL_STYLE);
        let desired = style | (WS_CLIPSIBLINGS.0 as isize);
        if desired != style {
            SetWindowLongPtrW(container_hwnd, GWL_STYLE, desired);
        }
        let insert_after = if bring_to_top { HWND_TOP } else { HWND_BOTTOM };
        let _ = SetWindowPos(
            container_hwnd,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

#[cfg(windows)]
unsafe fn read_process_command_line(handle: HANDLE) -> String {
    let mut needed: u32 = 0;
    let _ = NtQueryInformationProcess(
        handle,
        ProcessCommandLineInformation,
        null_mut(),
        0,
        &mut needed,
    );
    let byte_cap = (needed as usize).max(512).min(64 * 1024);
    let u64_len = byte_cap.div_ceil(8) + 2;
    let mut aligned_buf = vec![0u64; u64_len];
    let status = NtQueryInformationProcess(
        handle,
        ProcessCommandLineInformation,
        aligned_buf.as_mut_ptr() as *mut c_void,
        (aligned_buf.len() * 8) as u32,
        &mut needed,
    );
    if !status.is_ok() {
        return String::new();
    }
    let unicode = &*(aligned_buf.as_ptr() as *const UNICODE_STRING);
    if unicode.Buffer.is_null() || unicode.Length == 0 {
        return String::new();
    }
    let utf16_len = (unicode.Length as usize) / 2;
    let slice = std::slice::from_raw_parts(unicode.Buffer.0, utf16_len);
    String::from_utf16_lossy(slice)
}

#[cfg(any(windows, test))]
pub(crate) fn classify_process_role(
    pid: u32,
    root_pid: u32,
    exe_name: &str,
    cmd_line: &str,
) -> (String, String) {
    if pid == root_pid {
        return (
            "Hôte GATEWAY (Cœur Rust, Coffre & DoH)".to_string(),
            "host".to_string(),
        );
    }

    let lower = cmd_line.to_ascii_lowercase();
    if let Some(flag_pos) = lower.find("--type=") {
        let rest = &cmd_line[flag_pos + 7..];
        let ptype = rest.split_whitespace().next().unwrap_or("").to_ascii_lowercase();

        match ptype.as_str() {
            "gpu-process" => ("Processus GPU".to_string(), "gpu".to_string()),
            "crashpad-handler" => ("Crashpad".to_string(), "crashpad".to_string()),
            "renderer" => {
                if lower.contains("--instant-process") || lower.contains("--extension-process") {
                    ("Sous-cadre / Service Web".to_string(), "renderer".to_string())
                } else {
                    ("Onglet Web (Renderer)".to_string(), "renderer".to_string())
                }
            }
            "utility" => {
                let sub = if let Some(spos) = lower.find("--utility-sub-type=") {
                    let srest = &cmd_line[spos + 19..];
                    srest.split_whitespace().next().unwrap_or("")
                } else {
                    ""
                };
                let sub_lower = sub.to_ascii_lowercase();
                let label = if sub_lower.contains("networkservice") {
                    "Utilitaire : Network Service".to_string()
                } else if sub_lower.contains("storageservice") {
                    "Utilitaire : Storage Service".to_string()
                } else if sub_lower.contains("audioservice") {
                    "Utilitaire : Audio Service".to_string()
                } else if sub_lower.contains("videocapture") {
                    "Utilitaire : Video Capture".to_string()
                } else if sub_lower.contains("datadecoder") {
                    "Utilitaire : Convertisseur".to_string()
                } else if sub.is_empty() {
                    "Utilitaire WebView2".to_string()
                } else {
                    let short = sub.rsplit('.').next().unwrap_or(sub);
                    format!("Utilitaire : {short}")
                };
                (label, "utility".to_string())
            }
            other if !other.is_empty() => (format!("Processus : {other}"), "utility".to_string()),
            _ => ("Navigateur WebView2".to_string(), "browser".to_string()),
        }
    } else if exe_name.to_ascii_lowercase().contains("webview2") {
        ("Navigateur WebView2".to_string(), "browser".to_string())
    } else {
        (exe_name.to_string(), "utility".to_string())
    }
}

/// Measures actual RAM (Windows Task Manager "Private Working Set" + commit) of Atlas + every subprocess.
#[cfg(windows)]
pub fn measure_process_tree_memory() -> (f64, f64, Vec<ProcessMemoryDetail>) {
    let root_pid = std::process::id();
    let mut tree_pids = HashSet::new();
    tree_pids.insert(root_pid);

    let mut name_by_pid = HashMap::<u32, String>::new();
    let mut parent_by_pid = HashMap::<u32, u32>::new();

    unsafe {
        if let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut edges: Vec<(u32, u32)> = Vec::new();
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snapshot, &mut entry).is_ok() {
                loop {
                    let end = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let exe_name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                    name_by_pid.insert(entry.th32ProcessID, exe_name);
                    parent_by_pid.insert(entry.th32ProcessID, entry.th32ParentProcessID);
                    edges.push((entry.th32ProcessID, entry.th32ParentProcessID));
                    if Process32NextW(snapshot, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snapshot);

            for _ in 0..6 {
                let mut added = false;
                for &(pid, ppid) in &edges {
                    if tree_pids.contains(&ppid) && tree_pids.insert(pid) {
                        added = true;
                    }
                }
                if !added {
                    break;
                }
            }
        }

        let mut total_ws: u64 = 0;
        let mut total_private: u64 = 0;
        let mut details = Vec::new();

        for pid in tree_pids {
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                continue;
            };

            let mut counters2 = PROCESS_MEMORY_COUNTERS_EX2 {
                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
                ..Default::default()
            };
            let ok_ex2 = K32GetProcessMemoryInfo(
                handle,
                (&mut counters2 as *mut PROCESS_MEMORY_COUNTERS_EX2) as *mut _,
                std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
            );

            let (mem_bytes, priv_commit_bytes) = if ok_ex2.as_bool() {
                let pws = if counters2.PrivateWorkingSetSize > 0 {
                    counters2.PrivateWorkingSetSize
                } else {
                    counters2.WorkingSetSize
                };
                (pws as u64, counters2.PrivateUsage as u64)
            } else {
                let mut counters = PROCESS_MEMORY_COUNTERS_EX {
                    cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
                    ..Default::default()
                };
                let ok = K32GetProcessMemoryInfo(
                    handle,
                    (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX) as *mut _,
                    std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
                );
                if !ok.as_bool() {
                    let _ = CloseHandle(handle);
                    continue;
                }
                (counters.WorkingSetSize as u64, counters.PrivateUsage as u64)
            };

            let cmd_line = read_process_command_line(handle);
            let prio = GetPriorityClass(handle);
            let efficiency_mode =
                prio == IDLE_PRIORITY_CLASS.0 || prio == BELOW_NORMAL_PRIORITY_CLASS.0;
            let _ = CloseHandle(handle);

            total_ws += mem_bytes;
            total_private += priv_commit_bytes;

            let ws_mb = ((mem_bytes as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0;
            let priv_mb = ((priv_commit_bytes as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0;
            let name = name_by_pid
                .get(&pid)
                .cloned()
                .unwrap_or_else(|| "process.exe".to_string());
            let parent_pid = *parent_by_pid.get(&pid).unwrap_or(&0);
            let (role, category) = classify_process_role(pid, root_pid, &name, &cmd_line);

            details.push(ProcessMemoryDetail {
                pid,
                parent_pid,
                name,
                role,
                category,
                efficiency_mode,
                working_set_mb: ws_mb,
                private_bytes_mb: priv_mb,
            });
        }

        details.sort_by(|a, b| {
            let a_host = a.category == "host";
            let b_host = b.category == "host";
            match (a_host, b_host) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => b
                    .working_set_mb
                    .partial_cmp(&a.working_set_mb)
                    .unwrap_or(std::cmp::Ordering::Equal),
            }
        });

        let ws_mb = ((total_ws as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0;
        let priv_mb = ((total_private as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0;
        (ws_mb, priv_mb, details)
    }
}

#[cfg(not(windows))]
pub fn measure_process_tree_memory() -> (f64, f64, Vec<ProcessMemoryDetail>) {
    (0.0, 0.0, Vec::new())
}

#[cfg(windows)]
pub fn copy_secret_with_autoclear(secret: &str, clear_after_seconds: u64) -> Result<(), String> {
    let utf16: Vec<u16> = secret.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = utf16.len() * std::mem::size_of::<u16>();

    let seq_at_copy = unsafe {
        OpenClipboard(Some(HWND(null_mut())))
            .map_err(|e| format!("Impossible d'ouvrir le presse-papier: {e}"))?;
        if let Err(e) = EmptyClipboard() {
            let _ = CloseClipboard();
            return Err(format!("Impossible de vider le presse-papier: {e}"));
        }

        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len).map_err(|e| {
            let _ = CloseClipboard();
            format!("Allocation mémoire presse-papier échouée: {e}")
        })?;

        let ptr = GlobalLock(hmem);
        if ptr.is_null() {
            let _ = GlobalFree(Some(hmem));
            let _ = CloseClipboard();
            return Err("Verrouillage mémoire presse-papier échoué".to_string());
        }
        copy_nonoverlapping(utf16.as_ptr() as *const u8, ptr as *mut u8, byte_len);
        let _ = GlobalUnlock(hmem);

        if let Err(e) = SetClipboardData(CF_UNICODETEXT_ID, Some(HANDLE(hmem.0))) {
            let _ = GlobalFree(Some(hmem));
            let _ = CloseClipboard();
            return Err(format!("Écriture presse-papier échouée: {e}"));
        }
        let _ = CloseClipboard();
        GetClipboardSequenceNumber()
    };

    if clear_after_seconds > 0 {
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(clear_after_seconds)).await;
            unsafe {
                if GetClipboardSequenceNumber() == seq_at_copy {
                    if OpenClipboard(Some(HWND(null_mut()))).is_ok() {
                        let _ = EmptyClipboard();
                        let _ = CloseClipboard();
                    }
                }
            }
        });
    }

    Ok(())
}

#[cfg(not(windows))]
pub fn copy_secret_with_autoclear(_secret: &str, _clear_after_seconds: u64) -> Result<(), String> {
    Err("Presse-papier natif Windows requis".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_webview2_process_roles() {
        let (role, cat) = classify_process_role(
            200,
            100,
            "msedgewebview2.exe",
            r#""C:\Program Files (x86)\...\msedgewebview2.exe" --type=utility --utility-sub-type=network.mojom.NetworkService"#,
        );
        assert_eq!(role, "Utilitaire : Network Service");
        assert_eq!(cat, "utility");

        let (gpu_role, gpu_cat) = classify_process_role(
            201,
            100,
            "msedgewebview2.exe",
            "msedgewebview2.exe --type=gpu-process --gpu-preferences=abc",
        );
        assert_eq!(gpu_role, "Processus GPU");
        assert_eq!(gpu_cat, "gpu");

        let (host_role, host_cat) = classify_process_role(100, 100, "gateway-browser.exe", "");
        assert!(host_role.contains("GATEWAY"));
        assert_eq!(host_cat, "host");
    }
}
