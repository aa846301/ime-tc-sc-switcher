//! Win32 執行緒：全域熱鍵、系統匣圖示與熱鍵錄製。
//!
//! 結果透過 [`Event`] 送給介面；介面用 [`Shell`] 的方法下命令，命令會等到處理完才返回。

use std::cell::RefCell;
use std::mem::zeroed;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use cpui::Waker;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_REMOVE, RegisterRawInputDevices};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    MOD_NOREPEAT, RegisterHotKey, SendInput, UnregisterHotKey, VK_LCONTROL, VK_MENU, VK_RCONTROL,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::PCWSTR;
use windows_sys::w;

use crate::hotkey::{Hotkey, MOD_ALT, MOD_CTRL, MOD_SHIFT, MOD_WIN};
use crate::ime;

const CLASS: PCWSTR = w!("ime-tc-sc-switcher.shell");
const TITLE: PCWSTR = w!("ime-tc-sc-switcher");

const WM_TRAY: u32 = WM_APP + 1;
/// 再次執行程式時，由新的行程送來。
const WM_OPEN_SETTINGS: u32 = WM_APP + 2;
const WM_SET_HOTKEY: u32 = WM_APP + 3;
const WM_RECORD: u32 = WM_APP + 4;
/// 安裝與解除安裝時，由帶 `--exit` 的行程送來。
const WM_EXIT: u32 = WM_APP + 5;

const MENU_SETTINGS: usize = 1;
const MENU_EXIT: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Toggle = 1,
    Notification = 2,
}

pub enum Event {
    /// 已切換輸出；`true` 為簡體。
    Toggled(Result<bool, String>),
    NotificationHotkey,
    /// 錄到的組合鍵，`None` 表示取消。
    Recorded(Option<Hotkey>),
    OpenSettings,
    Exit,
}

struct State {
    events: Sender<Event>,
    waker: Waker,
    hotkeys: [Option<Hotkey>; 2],
    taskbar_created: u32,
}

#[derive(Default)]
struct Recorder {
    hook: Option<HHOOK>,
    mods: u32,
    /// 被攔下、還沒放開的按鍵。
    held: Vec<u32>,
    done: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static RECORDER: RefCell<Recorder> = RefCell::new(Recorder::default());
}

static TOGGLING: AtomicBool = AtomicBool::new(false);

pub struct Shell {
    window: isize,
}

impl Shell {
    pub fn start(waker: Waker) -> Result<(Shell, Receiver<Event>), String> {
        let (events, received) = channel();
        let (ready, started) = channel();
        thread::spawn(move || run(State { events, waker, hotkeys: [None; 2], taskbar_created: 0 }, &ready));
        let window = started.recv().map_err(|_| "無法啟動系統匣執行緒")??;
        Ok((Shell { window }, received))
    }

    fn send(&self, message: u32, wparam: usize, lparam: isize) -> bool {
        // SAFETY: 視窗屬於持續執行的 Win32 執行緒；訊息只帶數值。
        unsafe { SendMessageW(self.window as HWND, message, wparam, lparam) != 0 }
    }

    /// 註冊熱鍵並取代同一欄位原本的熱鍵；失敗時保留原本的，並回傳 `false`。
    pub fn set_hotkey(&self, slot: Slot, key: Hotkey) -> bool {
        self.send(WM_SET_HOTKEY, slot as usize, (key.mods << 8 | key.vk) as isize)
    }

    pub fn start_recording(&self) -> bool {
        self.send(WM_RECORD, 1, 0)
    }

    pub fn stop_recording(&self) {
        self.send(WM_RECORD, 0, 0);
    }

    /// 移除系統匣圖示。
    pub fn stop(&self) {
        self.send(WM_CLOSE, 0, 0);
    }
}

/// 已有另一個執行中的程式時，請它開啟設定視窗。
pub fn open_settings_of_running_instance() {
    // SAFETY: 訊息不帶指標。
    unsafe {
        let window = FindWindowW(CLASS, null());
        if !window.is_null() {
            let mut process = 0;
            GetWindowThreadProcessId(window, &mut process);
            AllowSetForegroundWindow(process);
            PostMessageW(window, WM_OPEN_SETTINGS, 0, 0);
        }
    }
}

/// 請執行中的程式正常結束，並等它結束（最多 5 秒）；沒有在執行就直接返回。
pub fn exit_running_instance() {
    // SAFETY: 訊息不帶指標；行程控制代碼用完即關閉。
    unsafe {
        let window = FindWindowW(CLASS, null());
        if window.is_null() {
            return;
        }
        let mut id = 0;
        GetWindowThreadProcessId(window, &mut id);
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, id);
        PostMessageW(window, WM_EXIT, 0, 0);
        if !process.is_null() {
            WaitForSingleObject(process, 5000);
            CloseHandle(process);
        }
    }
}

pub fn error_box(title: &str, text: &str) {
    message_box(title, text, MB_ICONERROR);
}

pub fn info_box(title: &str, text: &str) {
    message_box(title, text, MB_ICONINFORMATION);
}

fn message_box(title: &str, text: &str, icon: MESSAGEBOX_STYLE) {
    let [title, text] = [title, text].map(|s| s.encode_utf16().chain([0]).collect::<Vec<u16>>());
    // SAFETY: 兩個字串都以零結尾，且在呼叫期間有效。
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_SETFOREGROUND | icon) };
}

/// 目前視窗所在螢幕的實體範圍與縮放比例。
pub fn active_monitor() -> (RECT, f32) {
    // SAFETY: 輸出參數都是區域變數。
    unsafe {
        let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..zeroed() };
        GetMonitorInfoW(monitor, &mut info);
        let (mut x, mut y) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        (info.rcMonitor, x as f32 / 96.0)
    }
}

/// 把執行檔的圖示設給自己標題為 `title` 的視窗。
pub fn set_window_icon(title: PCWSTR) {
    // SAFETY: 圖示為共用資源，不需要釋放。
    unsafe {
        let window = FindWindowW(null(), title);
        for (kind, size) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            SendMessageW(window, WM_SETICON, kind as usize, load_icon(GetSystemMetrics(size)) as isize);
        }
    }
}

/// 拿掉自己標題為 `title` 的視窗的最大化功能：按鈕、雙擊標題列、Win+↑ 都不能放大。
/// CPUI 只能設定不可調整大小，沒有這個選項；winit 改變視窗狀態時會把樣式寫回來，所以要重複檢查。
pub fn disable_maximize(title: PCWSTR) {
    // SAFETY: 只操作屬於本行程的視窗。
    unsafe {
        let window = FindWindowW(null(), title);
        let mut process = 0;
        GetWindowThreadProcessId(window, &mut process);
        let style = GetWindowLongW(window, GWL_STYLE);
        if process == GetCurrentProcessId() && style as u32 & WS_MAXIMIZEBOX != 0 {
            SetWindowLongW(window, GWL_STYLE, style & !(WS_MAXIMIZEBOX as i32));
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
            SetWindowPos(window, null_mut(), 0, 0, 0, 0, flags);
        }
    }
}

/// 圖示資源的編號見 build.rs。
unsafe fn load_icon(size: i32) -> HICON {
    unsafe { LoadImageW(GetModuleHandleW(null()), 1 as PCWSTR, IMAGE_ICON, size, size, LR_SHARED) }
}

/// 把自己標題為 `title` 的視窗移到螢幕實體座標，不改變焦點。
pub fn place_window(title: PCWSTR, left: i32, top: i32) {
    // SAFETY: 只操作屬於本行程的視窗。
    unsafe {
        let window = FindWindowW(null(), title);
        let (mut process, mut rect) = (0, zeroed());
        GetWindowThreadProcessId(window, &mut process);
        if process == GetCurrentProcessId()
            && GetWindowRect(window, &mut rect) != 0
            && (rect.left, rect.top) != (left, top)
        {
            let flags = SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER;
            SetWindowPos(window, null_mut(), left, top, 0, 0, flags);
        }
    }
}

fn run(mut state: State, ready: &Sender<Result<isize, String>>) {
    // SAFETY: 視窗類別、視窗與訊息迴圈都在這個執行緒上建立和使用。
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: CLASS,
            ..zeroed()
        };
        RegisterClassW(&class);
        state.taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        STATE.set(Some(state));
        // 不顯示的一般視窗：只收訊息的視窗收不到 TaskbarCreated 廣播。
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW, CLASS, TITLE, WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), instance, null(),
        );
        if window.is_null() {
            let _ = ready.send(Err(format!("無法建立視窗：{}", std::io::Error::last_os_error())));
            return;
        }
        // 開機時工作列可能還沒準備好；之後會由 TaskbarCreated 補上圖示。
        tray_icon(window, NIM_ADD);
        let _ = ready.send(Ok(window as isize));
        let mut message = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn emit(event: Event) {
    STATE.with_borrow(|state| {
        if let Some(state) = state {
            let _ = state.events.send(event);
            state.waker.wake();
        }
    });
}

unsafe fn tray_icon(window: HWND, action: u32) {
    unsafe {
        let mut data: NOTIFYICONDATAW = zeroed();
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = window;
        data.uID = 1;
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = load_icon(GetSystemMetrics(SM_CXSMICON));
        for (to, from) in data.szTip.iter_mut().zip("ime-tc-sc-switcher".encode_utf16()) {
            *to = from;
        }
        Shell_NotifyIconW(action, &data);
    }
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_HOTKEY => {
                if lparam as u32 & (MOD_CTRL | MOD_ALT) == MOD_CTRL | MOD_ALT {
                    keep_focus_out_of_menu();
                }
                if wparam == Slot::Toggle as usize {
                    toggle();
                } else {
                    emit(Event::NotificationHotkey);
                }
            }
            WM_TRAY => match lparam as u32 {
                WM_LBUTTONUP => emit(Event::OpenSettings),
                WM_RBUTTONUP => tray_menu(window),
                _ => {}
            },
            WM_OPEN_SETTINGS => emit(Event::OpenSettings),
            WM_EXIT => emit(Event::Exit),
            WM_SET_HOTKEY => return LRESULT::from(set_hotkey(window, wparam, lparam as u32)),
            WM_RECORD => return LRESULT::from(record(wparam == 1)),
            WM_DESTROY => {
                record(false);
                tray_icon(window, NIM_DELETE);
                PostQuitMessage(0);
            }
            _ => {
                let created = STATE.with_borrow(|s| s.as_ref().map_or(0, |s| s.taskbar_created));
                if message == created && created != 0 {
                    tray_icon(window, NIM_ADD);
                }
                return DefWindowProcW(window, message, wparam, lparam);
            }
        }
        0
    }
}

/// Windows 11 記事本等程式看不到被攔下的主按鍵，先按 Ctrl 再按 Alt 時，會把放開 Alt 當成單獨按
/// Alt，把焦點移到選單列；切換因此不生效，接著打的字也變成選單快捷鍵。趁兩個鍵還按著時，讓 Ctrl
/// 放開再按回去就不會。最後仍是按住的狀態，所以不放開也能連續按熱鍵。
unsafe fn keep_focus_out_of_menu() {
    let down = |key: u16| unsafe { GetAsyncKeyState(key.into()) < 0 };
    let event = |key, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: key, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    };
    for (key, flags) in [(VK_LCONTROL, 0), (VK_RCONTROL, KEYEVENTF_EXTENDEDKEY)] {
        // 已經放開的鍵不能補按，否則會卡在按下的狀態。
        if down(key) && down(VK_MENU) {
            let inputs = [event(key, flags | KEYEVENTF_KEYUP), event(key, flags)];
            unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
        }
    }
}

/// 重新載入輸入法要等目標視窗回應，所以不在訊息迴圈裡做。
fn toggle() {
    if TOGGLING.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some((events, waker)) =
        STATE.with_borrow(|s| s.as_ref().map(|s| (s.events.clone(), s.waker.clone())))
    else {
        return;
    };
    thread::spawn(move || {
        let result = ime::toggle();
        let changed = result.is_ok();
        let _ = events.send(Event::Toggled(result));
        waker.wake();
        if changed {
            ime::reload();
        }
        TOGGLING.store(false, Ordering::Release);
    });
}

unsafe fn set_hotkey(window: HWND, slot: usize, packed: u32) -> bool {
    let key = Hotkey { mods: packed >> 8, vk: packed & 0xFF };
    let register = |key: Hotkey| unsafe {
        RegisterHotKey(window, slot as i32, key.mods | MOD_NOREPEAT, key.vk) != 0
    };
    STATE.with_borrow_mut(|state| {
        let Some(current) = state.as_mut().and_then(|s| s.hotkeys.get_mut(slot - 1)) else {
            return false;
        };
        if current.is_some() {
            unsafe { UnregisterHotKey(window, slot as i32) };
        }
        if register(key) {
            *current = Some(key);
            return true;
        }
        *current = current.filter(|&old| register(old));
        false
    })
}

unsafe fn tray_menu(window: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING, MENU_SETTINGS, w!("設定熱鍵"));
        AppendMenuW(menu, MF_STRING, MENU_EXIT, w!("結束"));
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        // 沒有前景視窗時，點選單以外的地方不會關閉選單。
        SetForegroundWindow(window);
        let flags = TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY;
        let chosen = TrackPopupMenu(menu, flags, at.x, at.y, 0, window, null()) as usize;
        DestroyMenu(menu);
        match chosen {
            MENU_SETTINGS => emit(Event::OpenSettings),
            MENU_EXIT => emit(Event::Exit),
            _ => {}
        }
    }
}

/// 錄製用低階鍵盤掛鉤，才能錄到 Win 組合鍵和已被註冊的熱鍵；只在錄製期間安裝。
unsafe fn record(start: bool) -> bool {
    RECORDER.with_borrow_mut(|recorder| unsafe {
        if let Some(hook) = recorder.hook.take() {
            UnhookWindowsHookEx(hook);
        }
        *recorder = Recorder::default();
        if start {
            ignore_raw_keyboard();
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), GetModuleHandleW(null()), 0);
            recorder.hook = (!hook.is_null()).then_some(hook);
        }
        recorder.hook.is_some() == start
    })
}

/// winit 啟動時會登記鍵盤 Raw Input，但 CPUI 沒有用到。只要行程登記著它，自己的視窗有焦點時
/// Windows 就不會呼叫自己的低階鍵盤掛鉤，所以要取消登記。
unsafe fn ignore_raw_keyboard() {
    let keyboard = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_REMOVE, hwndTarget: null_mut() };
    unsafe { RegisterRawInputDevices(&keyboard, 1, size_of::<RAWINPUTDEVICE>() as u32) };
}

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let vk = (*(lparam as *const KBDLLHOOKSTRUCT)).vkCode;
            let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            if intercept(vk, down) {
                return 1;
            }
        }
        CallNextHookEx(null_mut(), code, wparam, lparam)
    }
}

fn modifier(vk: u32) -> u32 {
    match vk {
        0x10 | 0xA0 | 0xA1 => MOD_SHIFT,
        0x11 | 0xA2 | 0xA3 => MOD_CTRL,
        0x12 | 0xA4 | 0xA5 => MOD_ALT,
        0x5B | 0x5C => MOD_WIN,
        _ => 0,
    }
}

/// 處理錄製中的一次按鍵，回傳是否攔下它。
fn intercept(vk: u32, down: bool) -> bool {
    let (swallow, finished, result) = RECORDER.with_borrow_mut(|r| {
        // 錄完後只等已攔下的按鍵放開，避免只有放開沒有按下的事件漏給別的程式。
        if !down {
            let held = r.held.len();
            r.held.retain(|&key| key != vk);
            r.mods = r.held.iter().fold(0, |mods, &key| mods | modifier(key));
            return (r.held.len() != held, r.done && r.held.is_empty(), None);
        }
        if r.done {
            return (r.held.contains(&vk), false, None);
        }
        if !is_foreground() {
            r.done = true;
            return (false, r.held.is_empty(), Some(None));
        }
        if !r.held.contains(&vk) {
            r.held.push(vk);
        }
        if modifier(vk) != 0 {
            r.mods |= modifier(vk);
            return (true, false, None);
        }
        r.done = true;
        let key = Hotkey { mods: r.mods, vk };
        let cancelled = key == Hotkey { mods: 0, vk: 0x1B };
        (true, false, Some((!cancelled).then_some(key)))
    });
    if finished {
        // SAFETY: 在安裝掛鉤的同一個執行緒上。
        unsafe { record(false) };
    }
    if let Some(result) = result {
        emit(Event::Recorded(result));
    }
    swallow
}

fn is_foreground() -> bool {
    let mut process = 0;
    // SAFETY: 輸出參數是區域變數。
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut process);
        process == GetCurrentProcessId()
    }
}
