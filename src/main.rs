#![cfg_attr(not(test), windows_subsystem = "windows")]

mod autostart;
mod config;
mod hotkey;
mod ime;
mod shell;

use std::path::PathBuf;
use std::ptr::null;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant};

use cpui::{App, AppControl, Color, FontSpec, Options, Ui, Window};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::core::PCWSTR;
use windows_sys::w;

use config::Config;
use hotkey::Hotkey;
use shell::{Event, Shell, Slot};

const NAME: &str = "ime-tc-sc-switcher";

const SETTINGS_TITLE: &str = "ime-tc-sc-switcher 設定";
const SETTINGS_TITLE_W: PCWSTR = w!("ime-tc-sc-switcher 設定");

const OSD_TITLE: &str = "ime-tc-sc-switcher OSD";
const OSD_TITLE_W: PCWSTR = w!("ime-tc-sc-switcher OSD");
/// 容納最長的提示文字；提示以外的部分是透明的。
const OSD_SIZE: (f32, f32) = (280.0, 72.0);
const OSD_TOP: f32 = 100.0;
const OSD_HOLD: Duration = Duration::from_millis(500);
const OSD_FADE: Duration = Duration::from_millis(1000);

struct Osd {
    text: &'static str,
    since: Instant,
    /// 視窗左上角的實體座標。
    at: (i32, i32),
    scale: f32,
}

struct Switcher {
    config: Config,
    path: PathBuf,
    shell: Option<(Shell, Receiver<Event>)>,
    osd: Option<Osd>,
    autostart: bool,
    /// 設定視窗剛開啟，還沒設圖示。
    needs_icon: bool,
    recording: Option<Slot>,
    /// 熱鍵欄位下方的錯誤，順序同 [`Slot`]。
    hotkey_errors: [Option<String>; 2],
    error: Option<String>,
}

fn settings_window() -> Window {
    Window::named("settings")
}

fn osd_window() -> Window {
    Window::named("osd")
}

/// 訊息方塊會停住執行緒，所以不在介面執行緒顯示。
fn report(title: &'static str, text: String) {
    thread::spawn(move || shell::error_box(title, &text));
}

impl Switcher {
    fn hotkey(&mut self, slot: Slot) -> &mut Hotkey {
        match slot {
            Slot::Toggle => &mut self.config.toggle,
            Slot::Notification => &mut self.config.notification,
        }
    }

    fn start(&mut self, app: &mut AppControl<'_>) {
        match Shell::start(app.waker()) {
            Ok(started) => self.shell = Some(started),
            Err(error) => {
                shell::error_box("啟動錯誤", &error);
                app.quit();
                return;
            }
        }
        for slot in [Slot::Toggle, Slot::Notification] {
            let key = *self.hotkey(slot);
            if !self.shell().set_hotkey(slot, key) {
                self.hotkey_errors[slot as usize - 1] =
                    Some(format!("{key} 已被其他程式使用，請改用別的組合"));
            }
        }
        if self.hotkey_errors.iter().any(Option::is_some) {
            self.open_settings(app);
        }
    }

    fn shell(&self) -> &Shell {
        &self.shell.as_ref().expect("Shell 在第一次 update 時啟動").0
    }

    fn handle(&mut self, event: Event, app: &mut AppControl<'_>) {
        match event {
            Event::Toggled(Ok(simplified)) => {
                if self.config.show_notification {
                    self.show_osd(if simplified { "簡體" } else { "繁體" });
                }
            }
            Event::Toggled(Err(error)) => report("切換失敗", error),
            Event::NotificationHotkey => {
                let on = !self.config.show_notification;
                self.set_notification(on);
                if let Some(error) = &self.error {
                    report("設定失敗", error.clone());
                } else {
                    self.show_osd(if on { "通知已開啟" } else { "通知已關閉" });
                }
            }
            Event::Recorded(key) => {
                if let (Some(slot), Some(key)) = (self.recording.take(), key) {
                    self.hotkey_errors[slot as usize - 1] = self.set_hotkey(slot, key).err();
                }
            }
            Event::OpenSettings => self.open_settings(app),
            Event::Exit => app.quit(),
        }
    }

    /// 套用並存檔；任何一步失敗都保留原本的熱鍵。
    fn set_hotkey(&mut self, slot: Slot, key: Hotkey) -> Result<(), String> {
        if !key.is_safe_global() {
            return Err("請搭配 Ctrl、Alt 或 Win，或使用 F1–F24".into());
        }
        let other = match slot {
            Slot::Toggle => self.config.notification,
            Slot::Notification => self.config.toggle,
        };
        if key == other {
            return Err("兩組熱鍵不能相同".into());
        }
        if !self.shell().set_hotkey(slot, key) {
            return Err(format!("{key} 已被其他程式使用，保留原本的熱鍵"));
        }
        let old = std::mem::replace(self.hotkey(slot), key);
        self.config.save(&self.path).map_err(|e| {
            *self.hotkey(slot) = old;
            self.shell().set_hotkey(slot, old);
            format!("無法寫入設定檔，保留原本的熱鍵：{e}")
        })
    }

    fn set_notification(&mut self, on: bool) {
        self.config.show_notification = on;
        self.error = self.config.save(&self.path).err().map(|e| {
            self.config.show_notification = !on;
            format!("無法寫入設定檔：{e}")
        });
    }

    fn set_autostart(&mut self, on: bool) {
        self.error = autostart::set_enabled(on).err().map(|e| format!("無法變更開機自動啟動：{e}"));
        self.autostart = autostart::is_enabled();
    }

    fn open_settings(&mut self, app: &mut AppControl<'_>) {
        if app.windows().contains(&settings_window()) {
            app.focus_window(settings_window());
            return;
        }
        self.autostart = autostart::is_enabled();
        self.error = None;
        self.needs_icon = true;
        let options = Options::new(SETTINGS_TITLE).size(480, 330).resizable(false).centered();
        app.open_window(settings_window(), options);
    }

    fn show_osd(&mut self, text: &'static str) {
        let (monitor, scale) = shell::active_monitor();
        let width = (OSD_SIZE.0 * scale) as i32;
        let at = (
            monitor.left + (monitor.right - monitor.left - width) / 2,
            monitor.top + (OSD_TOP * scale) as i32,
        );
        self.osd = Some(Osd { text, since: Instant::now(), at, scale });
    }

    fn osd_ui(&mut self, ui: &mut Ui<'_>) {
        let Some(osd) = &self.osd else {
            ui.close_window();
            return;
        };
        // 縮放比例不同的多螢幕上，開啟時的位置可能有誤差。
        shell::place_window(OSD_TITLE_W, osd.at.0, osd.at.1);
        let elapsed = osd.since.elapsed();
        let opacity = 1.0 - elapsed.saturating_sub(OSD_HOLD).as_secs_f32() / OSD_FADE.as_secs_f32();
        if opacity <= 0.0 {
            self.osd = None;
            ui.close_window();
            return;
        }
        ui.column().fill().items_center().children(|ui| {
            let pill = ui.row().px(20).py(10).rounded(10).bg(Color::hex(0x22_22_22)).opacity(opacity);
            pill.children(|ui| {
                ui.text(osd.text).text_size(26).font_bold().text_color(Color::hex(0xFF_FF_FF));
            });
        });
        if elapsed < OSD_HOLD {
            ui.request_repaint_after(OSD_HOLD - elapsed);
        } else {
            ui.request_repaint();
        }
    }

    fn settings_ui(&mut self, ui: &mut Ui<'_>) {
        if std::mem::take(&mut self.needs_icon) {
            shell::set_window_icon(SETTINGS_TITLE_W);
        }
        shell::disable_maximize(SETTINGS_TITLE_W);
        ui.column().fill().p(20).gap(16).children(|ui| {
            ui.column().w_fill().p(16).gap(14).bg_surface().bordered().rounded_lg().children(|ui| {
                self.hotkey_row(ui, Slot::Toggle, "切換輸出", "在簡體與繁體之間切換");
                ui.separator();
                self.hotkey_row(ui, Slot::Notification, "開關通知", "開啟或關閉切換時的提示");
            });
            ui.column().w_fill().p(16).gap(14).bg_surface().bordered().rounded_lg().children(|ui| {
                let mut on = self.config.show_notification;
                if ui.switch(&mut on, "顯示切換通知").changed() {
                    self.set_notification(on);
                }
                ui.separator();
                let mut on = self.autostart;
                if ui.switch(&mut on, "開機自動啟動").changed() {
                    self.set_autostart(on);
                }
            });
            match &self.error {
                Some(error) => {
                    let color = ui.theme().danger;
                    ui.text(error).text_sm().text_color(color);
                }
                None => {
                    ui.text("點一下熱鍵再按下新的組合鍵，立即生效並儲存。左右修飾鍵皆可。").text_sm().muted();
                }
            }
        });
    }

    fn hotkey_row(&mut self, ui: &mut Ui<'_>, slot: Slot, title: &str, hint: &str) {
        let recording = self.recording == Some(slot);
        ui.row().w_fill().items_center().gap(12).children(|ui| {
            ui.column().gap(2).children(|ui| {
                ui.text(title);
                match &self.hotkey_errors[slot as usize - 1] {
                    Some(error) => {
                        let color = ui.theme().danger;
                        ui.text(error).text_sm().text_color(color);
                    }
                    None => {
                        ui.text(hint).text_sm().muted();
                    }
                }
            });
            ui.spacer();
            let clicked = if recording {
                ui.button("請按組合鍵，Esc 取消").primary().clicked()
            } else {
                ui.button(*self.hotkey(slot)).outline().clicked()
            };
            if clicked {
                self.shell().stop_recording();
                self.recording = None;
                self.hotkey_errors[slot as usize - 1] = None;
                if !recording {
                    if self.shell().start_recording() {
                        self.recording = Some(slot);
                    } else {
                        self.error = Some("無法開始錄製熱鍵".into());
                    }
                }
            }
        });
    }
}

impl App for Switcher {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if ui.window() == osd_window() {
            self.osd_ui(ui);
        } else {
            self.settings_ui(ui);
        }
    }

    fn close_requested(&mut self, window: Window) -> bool {
        if window == settings_window() && self.recording.take().is_some() {
            self.shell().stop_recording();
        }
        true
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        if self.shell.is_none() {
            self.start(app);
        }
        while let Some(event) = self.shell.as_ref().and_then(|(_, events)| events.try_recv().ok()) {
            self.handle(event, app);
        }
        if let Some(osd) = &self.osd
            && !app.windows().contains(&osd_window())
        {
            let options = Options::new(OSD_TITLE)
                .size(OSD_SIZE.0, OSD_SIZE.1)
                .position(osd.at.0 as f32 / osd.scale, osd.at.1 as f32 / osd.scale)
                .resizable(false)
                .decorations(false)
                .transparent(true)
                .always_on_top(true)
                .click_through(true)
                .focused(false)
                .skip_taskbar(true);
            app.open_window(osd_window(), options);
        }
    }
}

impl Drop for Switcher {
    fn drop(&mut self) {
        if let Some((shell, _)) = &self.shell {
            shell.stop();
        }
    }
}

fn run() -> Result<(), String> {
    let path = config::path().map_err(|e| format!("找不到程式所在的資料夾：{e}"))?;
    let (config, first_start) =
        Config::load(&path).map_err(|e| format!("無法讀取設定檔：{}\n\n{e}", path.display()))?;
    if first_start {
        let text = format!(
            "切換簡繁：{}\n開關通知：{}\n\n程式會縮到右下角的系統匣，左鍵點圖示可以改熱鍵。",
            config.toggle, config.notification
        );
        thread::spawn(move || shell::info_box(NAME, &text));
    }
    let app = Switcher {
        config,
        path,
        shell: None,
        osd: None,
        autostart: false,
        needs_icon: false,
        recording: None,
        hotkey_errors: [None, None],
        error: None,
    };
    let options = Options::new(NAME)
        .font(FontSpec::Name("Microsoft JhengHei UI".into()))
        .font(FontSpec::Name("Microsoft JhengHei".into()));
    cpui::run_in_background(options, app).map_err(|e| e.to_string())
}

fn main() {
    if std::env::args().any(|arg| arg == "--exit") {
        shell::exit_running_instance();
        return;
    }
    // SAFETY: 名稱以零結尾。控制代碼刻意保留到程式結束。
    let already_running = unsafe {
        CreateMutexW(null(), 0, w!("Local\\ime-tc-sc-switcher.instance"));
        GetLastError() == ERROR_ALREADY_EXISTS
    };
    if already_running {
        shell::open_settings_of_running_instance();
    } else if let Err(error) = run() {
        shell::error_box("啟動錯誤", &error);
    }
}
