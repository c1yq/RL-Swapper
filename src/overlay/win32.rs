//! Windows foreground/FSO detector, XInput/hotkey poller, SMTC media reader & Win32 layered overlay window.

#[allow(unused_imports)]
use super::*;
#[allow(unused_imports)]
use super::config_and_feed::*;
#[allow(unused_imports)]
use super::ranks::*;
#[allow(unused_imports)]
use super::render::*;

// ── 3. Windows Foreground Detector, XInput/Key Trigger & SMTC Now Playing ────

#[cfg(target_os = "windows")]
pub fn foreground_rocket_league_rect() -> Option<(i32, i32, i32, i32)> {
    use winapi::shared::minwindef::{DWORD, FALSE};
    use winapi::shared::windef::RECT;
    use winapi::um::handleapi::CloseHandle;
    use winapi::um::processthreadsapi::OpenProcess;
    use winapi::um::winnt::PROCESS_QUERY_LIMITED_INFORMATION;
    use winapi::um::winuser::{GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId};

    extern "system" {
        fn QueryFullProcessImageNameW(
            hProcess: winapi::um::winnt::HANDLE,
            dwFlags: DWORD,
            lpExeName: *mut u16,
            lpdwSize: *mut DWORD,
        ) -> i32;
    }

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid: DWORD = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
        if hproc.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut sz = buf.len() as DWORD;
        let ok = QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut sz);
        CloseHandle(hproc);
        if ok == 0 || sz == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..sz as usize]).to_lowercase();
        if !(path.ends_with("\\rocketleague.exe") || path.ends_with("/rocketleague.exe")) {
            return None;
        }
        let mut rc: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut rc) != 0 {
            Some((rc.left, rc.top, rc.right, rc.bottom))
        } else {
            Some((0, 0, 1920, 1080))
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn foreground_rocket_league_rect() -> Option<(i32, i32, i32, i32)> {
    None
}

pub fn is_rocket_league_foreground() -> bool {
    foreground_rocket_league_rect().is_some()
}

/// Checks if Windows Fullscreen Optimizations (FSO / DXGI Flip-Model) has been explicitly disabled
/// for `RocketLeague.exe` or globally in `GameConfigStore` (`GameDVR_FSEBehaviorMode == 2`).
/// When FSO is disabled, DX11 uses legacy DWM-bypass Exclusive Fullscreen which blocks all non-injected overlays.
#[cfg(target_os = "windows")]
pub fn is_fullscreen_optimizations_disabled() -> bool {
    use std::os::windows::ffi::OsStrExt;
    use winapi::shared::minwindef::{DWORD, HKEY};
    use winapi::um::winnt::{KEY_READ, REG_DWORD, REG_SZ};
    use winapi::um::winreg::{
        RegCloseKey, RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER,
        HKEY_LOCAL_MACHINE,
    };
    const ERROR_SUCCESS: i32 = 0;
    const ERROR_MORE_DATA: i32 = 234;

    pub(super) fn to_wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    unsafe {
        // 1. Check per-user (HKCU) and all-users (HKLM) AppCompatFlags\Layers for DISABLEDXMAXIMIZEDWINDOWEDMODE
        let sub = to_wide("Software\\Microsoft\\Windows NT\\CurrentVersion\\AppCompatFlags\\Layers");
        for root_key in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            let mut hkey: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(root_key, sub.as_ptr(), 0, KEY_READ, &mut hkey) == ERROR_SUCCESS {
                let mut idx: DWORD = 0;
                loop {
                    let mut name_buf = [0u16; 512];
                    let mut name_len: DWORD = name_buf.len() as DWORD;
                    let mut val_type: DWORD = 0;
                    let mut data_buf = [0u8; 1024];
                    let mut data_len: DWORD = data_buf.len() as DWORD;
                    let st = RegEnumValueW(
                        hkey,
                        idx,
                        name_buf.as_mut_ptr(),
                        &mut name_len,
                        std::ptr::null_mut(),
                        &mut val_type,
                        data_buf.as_mut_ptr(),
                        &mut data_len,
                    );
                    if st == ERROR_MORE_DATA {
                        idx += 1;
                        continue;
                    }
                    if st != ERROR_SUCCESS {
                        break;
                    }
                    idx += 1;
                    if val_type == REG_SZ && name_len > 0 {
                        let name = String::from_utf16_lossy(&name_buf[..name_len as usize]).to_lowercase();
                        if name.ends_with("rocketleague.exe") {
                            let u16s: Vec<u16> = data_buf[..data_len as usize]
                                .chunks_exact(2)
                                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                                .take_while(|&w| w != 0)
                                .collect();
                            let val = String::from_utf16_lossy(&u16s).to_ascii_uppercase();
                            if val.contains("DISABLEDXMAXIMIZEDWINDOWEDMODE") {
                                RegCloseKey(hkey);
                                return true;
                            }
                        }
                    }
                }
                RegCloseKey(hkey);
            }
        }

        // 2. Check global GameConfigStore\GameDVR_FSEBehaviorMode == 2 (forces legacy exclusive fullscreen)
        let sub2 = to_wide("System\\GameConfigStore");
        let mut hkey2: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub2.as_ptr(), 0, KEY_READ, &mut hkey2) == ERROR_SUCCESS as i32 {
            let vname = to_wide("GameDVR_FSEBehaviorMode");
            let mut vtype: DWORD = 0;
            let mut val: DWORD = 0;
            let mut vlen: DWORD = std::mem::size_of::<DWORD>() as DWORD;
            let st = RegQueryValueExW(
                hkey2,
                vname.as_ptr(),
                std::ptr::null_mut(),
                &mut vtype,
                &mut val as *mut DWORD as *mut u8,
                &mut vlen,
            );
            RegCloseKey(hkey2);
            if st == ERROR_SUCCESS as i32 && vtype == REG_DWORD && val == 2 {
                return true;
            }
        }
    }
    false
}

#[cfg(not(target_os = "windows"))]
pub fn is_fullscreen_optimizations_disabled() -> bool {
    false
}

#[cfg(target_os = "windows")]
pub(super) fn poll_hotkey_and_xinput() -> (bool, bool, bool) {
    // Returns `(hold_tab_or_back, toggle_f8_or_combo_down, f7_mode_cycle_down)`
    use std::sync::OnceLock;
    use winapi::um::libloaderapi::{GetProcAddress, LoadLibraryA};
    use winapi::um::winuser::{GetAsyncKeyState, VK_F7, VK_F8, VK_TAB};

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct XInputGamepad {
        buttons: u16,
        left_trigger: u8,
        right_trigger: u8,
        thumb_lx: i16,
        thumb_ly: i16,
        thumb_rx: i16,
        thumb_ry: i16,
    }
    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    struct XInputState {
        packet_number: u32,
        gamepad: XInputGamepad,
    }
    type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;

    static XINPUT_FN: OnceLock<Option<XInputGetStateFn>> = OnceLock::new();
    let xfn = XINPUT_FN.get_or_init(|| unsafe {
        for dll in [b"xinput1_4.dll\0".as_slice(), b"xinput1_3.dll\0".as_slice(), b"xinput9_1_0.dll\0".as_slice()] {
            let h = LoadLibraryA(dll.as_ptr() as *const i8);
            if !h.is_null() {
                let p = GetProcAddress(h, b"XInputGetState\0".as_ptr() as *const i8);
                if !p.is_null() {
                    return Some(std::mem::transmute::<
                        winapi::shared::minwindef::FARPROC,
                        XInputGetStateFn,
                    >(p));
                }
            }
        }
        None
    });

    unsafe {
        let tab_down = (GetAsyncKeyState(VK_TAB) as u16 & 0x8000) != 0;
        let f8_down = (GetAsyncKeyState(VK_F8) as u16 & 0x8000) != 0;
        let f7_down = (GetAsyncKeyState(VK_F7) as u16 & 0x8000) != 0;
        let mut pad_back = false;
        let mut pad_combo = false;
        let mut pad_mode = false;
        if let Some(get_state) = xfn {
            for idx in 0..4 {
                let mut st = XInputState::default();
                if get_state(idx, &mut st) == 0 {
                    // XINPUT_GAMEPAD_BACK = 0x0020, LB = 0x0100, RB = 0x0200
                    let b = st.gamepad.buttons;
                    if (b & 0x0020) != 0 {
                        pad_back = true;
                        if (b & 0x0200) != 0 {
                            pad_combo = true;
                        }
                        if (b & 0x0100) != 0 {
                            pad_mode = true;
                        }
                    }
                }
            }
        }
        (tab_down || pad_back, f8_down || pad_combo, f7_down || pad_mode)
    }
}

#[cfg(not(target_os = "windows"))]
pub(super) fn poll_hotkey_and_xinput() -> (bool, bool, bool) {
    (false, false, false)
}

#[cfg(target_os = "windows")]
pub(super) fn query_windows_smtc_once() -> Option<NowPlayingInfo> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let script = r#"
$ErrorActionPreference = 'Stop'
[void][Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Await($op, $t) { $m = $asTaskGeneric.MakeGenericMethod($t); $tk = $m.Invoke($null, @($op)); $tk.Wait(1200) | Out-Null; $tk.Result }
$mgr = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$s = $mgr.GetCurrentSession()
if ($null -eq $s) { exit 0 }
$info = $s.GetPlaybackInfo()
$playing = ($info.PlaybackStatus -eq [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionPlaybackStatus]::Playing)
$p = Await ($s.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
Write-Output "$($playing)|$($p.Title)|$($p.Artist)"
"#;

    let out = std::process::Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .ok()?;
    let line = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if line.is_empty() {
        return None;
    }
    let mut parts = line.splitn(3, '|');
    let playing = parts.next().unwrap_or("").eq_ignore_ascii_case("true");
    let title = parts.next().unwrap_or("").trim().to_string();
    let artist = parts.next().unwrap_or("").trim().to_string();
    if title.is_empty() {
        return None;
    }
    Some(NowPlayingInfo {
        title,
        artist,
        is_playing: playing,
    })
}

#[cfg(not(target_os = "windows"))]
pub(super) fn query_windows_smtc_once() -> Option<NowPlayingInfo> {
    None
}

#[cfg(target_os = "windows")]
pub(super) fn spawn_win32_layered_overlay_thread(
    running: Arc<AtomicBool>,
    settings: Arc<Mutex<OverlaySettings>>,
    match_state: Arc<Mutex<MatchStateSnapshot>>,
    now_playing: Arc<Mutex<Option<NowPlayingInfo>>>,
    player_ranks: Arc<Mutex<HashMap<String, PlayerRankProfile>>>,
) {
    thread::spawn(move || unsafe {
        use std::os::windows::ffi::OsStrExt;
        use winapi::shared::minwindef::UINT;
        use winapi::shared::windef::{HDC, HWND, POINT, SIZE};
        use winapi::um::libloaderapi::GetModuleHandleW;
        use winapi::um::wingdi::{
            CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject,
            AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
            DIB_RGB_COLORS,
        };
        use winapi::um::winuser::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow,
            PeekMessageW, RegisterClassW, SetWindowPos, ShowWindow, TranslateMessage,
            UpdateLayeredWindow, HWND_TOPMOST, MSG, PM_REMOVE, SWP_NOACTIVATE, SWP_NOMOVE,
            SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, ULW_ALPHA, WNDCLASSW,
            WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
            WS_POPUP,
        };

        let cls_name: Vec<u16> = std::ffi::OsStr::new("RLSwapperLiveOverlayClass")
            .encode_wide()
            .chain(Some(0))
            .collect();
        let hinst = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(DefWindowProcW),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: cls_name.as_ptr(),
        };
        RegisterClassW(&wc);

        let ex_style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd: HWND = CreateWindowExW(
            ex_style,
            cls_name.as_ptr(),
            cls_name.as_ptr(),
            WS_POPUP,
            24,
            24,
            500,
            240,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            return;
        }

        let mut visible = false;
        let mut toggled_on = false;
        let mut prev_toggle_down = false;
        let mut prev_f7_down = false;
        let mut last_paint = Instant::now() - Duration::from_secs(2);
        let mut last_z_assert = Instant::now() - Duration::from_secs(2);
        let mut last_fg: HWND = std::ptr::null_mut();
        let mut last_render_sig: u64 = 0;
        let ui_scale = read_rl_ui_scale();

        while running.load(Ordering::Relaxed) {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let mut cfg = settings.lock().map(|g| g.clone()).unwrap_or_default();
            if !cfg.enabled {
                if visible {
                    ShowWindow(hwnd, SW_HIDE);
                    visible = false;
                    last_render_sig = 0;
                }
                thread::sleep(Duration::from_millis(120));
                continue;
            }

            let rl_rect = foreground_rocket_league_rect();
            let rl_front = cfg.desktop_preview || rl_rect.is_some();

            let (hold_down, toggle_down, f7_down) = poll_hotkey_and_xinput();
            // Only toggle F8 when Rocket League is foreground (or Preview is enabled)
            if rl_front && toggle_down && !prev_toggle_down {
                toggled_on = !toggled_on;
            }
            prev_toggle_down = toggle_down;

            let in_match = match_state.lock().map(|s| s.in_match).unwrap_or(false) || cfg.desktop_preview;
            let want_show = rl_front
                && match cfg.trigger_mode {
                    OverlayTriggerMode::HoldTabOrSelect => hold_down || cfg.desktop_preview,
                    OverlayTriggerMode::ToggleF8OrCombo => toggled_on || cfg.desktop_preview,
                    OverlayTriggerMode::AlwaysInMatch => in_match,
                };

            // `[Hotkey] + F7` mode cycling (Tab+F7 in Hold mode, F8+F7 or F7 while visible in Toggle/Always/Preview)
            let cycle_allowed = match cfg.trigger_mode {
                OverlayTriggerMode::HoldTabOrSelect => hold_down || cfg.desktop_preview,
                OverlayTriggerMode::ToggleF8OrCombo => toggle_down || toggled_on || cfg.desktop_preview,
                OverlayTriggerMode::AlwaysInMatch => want_show,
            };
            if f7_down && !prev_f7_down && cycle_allowed && rl_front {
                let next_mode = cfg.active_mode.next();
                cfg.active_mode = next_mode;
                if let Ok(mut g) = settings.lock() {
                    g.active_mode = next_mode;
                }
                last_render_sig = 0;
                last_paint = Instant::now() - Duration::from_secs(2);
            }
            prev_f7_down = f7_down;

            if !want_show {
                if visible {
                    ShowWindow(hwnd, SW_HIDE);
                    visible = false;
                    last_render_sig = 0;
                }
                thread::sleep(Duration::from_millis(45));
                continue;
            }

            let cur_fg = GetForegroundWindow();
            let need_initial_show = !visible;
            if need_initial_show {
                last_render_sig = 0;
                last_paint = Instant::now() - Duration::from_secs(2);
            }

            let (anchor_x, anchor_y) = match rl_rect {
                Some((left, top, _, _)) => (left + 24, top + 24),
                None => (24, 24),
            };

            if need_initial_show || last_paint.elapsed() >= Duration::from_millis(200) {
                let live_snap = match_state.lock().map(|g| g.clone()).unwrap_or_default();
                let live_ranks = player_ranks.lock().map(|g| g.clone()).unwrap_or_default();
                let np = if cfg.show_now_playing {
                    now_playing.lock().ok().and_then(|g| g.clone())
                } else {
                    None
                };

                // Compute a lightweight visual fingerprint so we skip GDI allocation & UpdateLayeredWindow when unchanged
                use std::hash::{Hash, Hasher};
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                anchor_x.hash(&mut hasher);
                anchor_y.hash(&mut hasher);
                cfg.active_mode.hash(&mut hasher);
                ((cfg.scale * 100.0) as i32).hash(&mut hasher);
                cfg.desktop_preview.hash(&mut hasher);
                live_snap.packets_received.hash(&mut hasher);
                live_snap.time_seconds.hash(&mut hasher);
                live_snap.blue_score.hash(&mut hasher);
                live_snap.orange_score.hash(&mut hasher);
                live_snap.players.len().hash(&mut hasher);
                live_ranks.len().hash(&mut hasher);
                for (k, pr) in &live_ranks {
                    k.hash(&mut hasher);
                    pr.modes.len().hash(&mut hasher);
                    pr.rlstats_gg_games.hash(&mut hasher);
                }
                if let Some(ref npi) = np {
                    npi.title.hash(&mut hasher);
                    npi.artist.hash(&mut hasher);
                }
                let sig = hasher.finish();
                last_paint = Instant::now();

                if need_initial_show || sig != last_render_sig {
                    let (snap, ranks) = if live_snap.players.is_empty() && live_ranks.is_empty() && cfg.desktop_preview {
                        build_preview_ranked_snapshot()
                    } else {
                        (live_snap, live_ranks)
                    };
                    let card = render_overlay_card_rgba_with_ranks(
                        &snap,
                        np.as_ref(),
                        cfg.active_mode,
                        &ranks,
                        cfg.scale * ui_scale,
                    );
                    let cw = card.width() as i32;
                    let ch = card.height() as i32;

                    let hdc_mem: HDC = CreateCompatibleDC(std::ptr::null_mut());
                    let bmi = BITMAPINFO {
                        bmiHeader: BITMAPINFOHEADER {
                            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: cw,
                            biHeight: -ch, // top-down
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB,
                            biSizeImage: 0,
                            biXPelsPerMeter: 0,
                            biYPelsPerMeter: 0,
                            biClrUsed: 0,
                            biClrImportant: 0,
                        },
                        bmiColors: [std::mem::zeroed()],
                    };
                    let mut bits_ptr: *mut winapi::ctypes::c_void = std::ptr::null_mut();
                    let hbmp = CreateDIBSection(hdc_mem, &bmi, DIB_RGB_COLORS, &mut bits_ptr, std::ptr::null_mut(), 0);
                    if !hbmp.is_null() && !bits_ptr.is_null() {
                        let old = SelectObject(hdc_mem, hbmp as *mut _);
                        let dst_slice = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, (cw * ch * 4) as usize);
                        // Premultiplied BGRA for UpdateLayeredWindow
                        for (i, px) in card.pixels().enumerate() {
                            let a = px[3] as u16;
                            dst_slice[i * 4] = ((px[2] as u16 * a) / 255) as u8;
                            dst_slice[i * 4 + 1] = ((px[1] as u16 * a) / 255) as u8;
                            dst_slice[i * 4 + 2] = ((px[0] as u16 * a) / 255) as u8;
                            dst_slice[i * 4 + 3] = px[3];
                        }
                        let mut pt_dst = POINT { x: anchor_x, y: anchor_y };
                        let mut sz_wnd = SIZE { cx: cw, cy: ch };
                        let mut pt_src = POINT { x: 0, y: 0 };
                        let mut blend = BLENDFUNCTION {
                            BlendOp: AC_SRC_OVER,
                            BlendFlags: 0,
                            SourceConstantAlpha: 255,
                            AlphaFormat: AC_SRC_ALPHA,
                        };
                        UpdateLayeredWindow(
                            hwnd,
                            std::ptr::null_mut(),
                            &mut pt_dst,
                            &mut sz_wnd,
                            hdc_mem,
                            &mut pt_src,
                            0,
                            &mut blend,
                            ULW_ALPHA as UINT,
                        );
                        SelectObject(hdc_mem, old);
                        DeleteObject(hbmp as *mut _);
                    }
                    DeleteDC(hdc_mem);
                    // Re-assert HWND_TOPMOST above Fullscreen (FSO / Flip-Model) game surfaces without stealing focus
                    SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        anchor_x,
                        anchor_y,
                        cw,
                        ch,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
                    );
                    visible = true;
                    last_render_sig = sig;
                    last_fg = cur_fg;
                    last_z_assert = Instant::now();
                } else if visible && (cur_fg != last_fg || last_z_assert.elapsed() >= Duration::from_millis(300)) {
                    SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
                    );
                    last_fg = cur_fg;
                    last_z_assert = Instant::now();
                }
            } else if visible && (cur_fg != last_fg || last_z_assert.elapsed() >= Duration::from_millis(300)) {
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
                );
                last_fg = cur_fg;
                last_z_assert = Instant::now();
            }

            thread::sleep(Duration::from_millis(45));
        }
        ShowWindow(hwnd, SW_HIDE);
        DestroyWindow(hwnd);
    });
}

#[cfg(not(target_os = "windows"))]
pub(super) fn spawn_win32_layered_overlay_thread(
    _running: Arc<AtomicBool>,
    _settings: Arc<Mutex<OverlaySettings>>,
    _match_state: Arc<Mutex<MatchStateSnapshot>>,
    _now_playing: Arc<Mutex<Option<NowPlayingInfo>>>,
    _player_ranks: Arc<Mutex<HashMap<String, PlayerRankProfile>>>,
) {
}
