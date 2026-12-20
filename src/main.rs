//! MewSa EQ — giao diện Rust nhẹ, phong cách sakura hồng tím,
//! điều khiển Equalizer APO để chỉnh EQ toàn hệ thống trên Windows.
//!
//! App này KHÔNG chứa driver và KHÔNG xử lý âm thanh trực tiếp:
//! nó ghi file cấu hình cho Equalizer APO (độ trễ rất thấp, tốn ít CPU),
//! nên đóng app lại hiệu ứng vẫn chạy, chơi game không sợ trễ tiếng.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apo;
mod platform;
mod video;

use apo::{EqState, NightMode, BAND_LABELS10, BAND_LABELS15, PRESETS};
use eframe::egui;
use platform::{Platform, PlatformEvent};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DOWNLOAD_URL: &str = "https://sourceforge.net/projects/equalizerapo/";
const RELEASES_URL: &str = "https://github.com/nguyennsanguwu/mewsa-eq/releases";
const VERSION: &str = env!("CARGO_PKG_VERSION");

// ---------------------------------------------------------------------------
// Ngôn ngữ
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    Vi,
    En,
}

struct Strings {
    subtitle: &'static str,
    on: &'static str,
    off: &'static str,
    tab_sound: &'static str,
    tab_preset: &'static str,
    tab_settings: &'static str,
    applied: &'static str,
    turned_off: &'static str,
    not_found: &'static str,
    install_hint: &'static str,
    download_apo: &'static str,
    recheck: &'static str,
    config_dir: &'static str,
    config_hint: &'static str,
    open_folder: &'static str,
    preset: &'static str,
    custom: &'static str,
    eq_bands: &'static str,
    drag_hint: &'static str,
    bass: &'static str,
    treble: &'static str,
    balance: &'static str,
    left: &'static str,
    right: &'static str,
    spatial: &'static str,
    night: &'static str,
    night_off: &'static str,
    night_on: &'static str,
    night_auto: &'static str,
    preamp: &'static str,
    anti_clip: &'static str,
    reset_eq: &'static str,
    ab_hold: &'static str,
    undo: &'static str,
    clip_warn: &'static str,
    clip_ok: &'static str,
    speaker: &'static str,
    headphone: &'static str,
    auto_profile: &'static str,
    device: &'static str,
    spectrum: &'static str,
    spectrum_note: &'static str,
    test_headphone: &'static str,
    test_left: &'static str,
    test_right: &'static str,
    test_low: &'static str,
    test_high: &'static str,
    my_presets: &'static str,
    preset_name_hint: &'static str,
    save_preset: &'static str,
    delete: &'static str,
    export_preset: &'static str,
    import_preset: &'static str,
    auto_switch: &'static str,
    auto_switch_hint: &'static str,
    backup: &'static str,
    restore: &'static str,
    language: &'static str,
    theme: &'static str,
    custom_color: &'static str,
    petals: &'static str,
    spectrum_toggle: &'static str,
    animated_bg: &'static str,
    toast_toggle: &'static str,
    background: &'static str,
    choose_bg: &'static str,
    clear_bg: &'static str,
    bg_opacity: &'static str,
    bg_note: &'static str,
    autostart: &'static str,
    tray: &'static str,
    hotkeys: &'static str,
    update_available: &'static str,
    check_update: &'static str,
    up_to_date: &'static str,
    note: &'static str,
}

const VI: Strings = Strings {
    subtitle: "EQ toàn hệ thống cho game & nghe nhạc — nhẹ, ít trễ tiếng",
    on: "Đang BẬT",
    off: "Đang TẮT",
    tab_sound: "Âm thanh",
    tab_preset: "Preset",
    tab_settings: "Cài đặt",
    applied: "Đã áp dụng",
    turned_off: "Đã tắt hiệu ứng (âm thanh gốc)",
    not_found: "Chưa thấy Equalizer APO — cài xong bấm \"Kiểm tra lại\"",
    install_hint: "Cần cài Equalizer APO (miễn phí) một lần: tải bản x64 → khi cài tick đúng loa/tai nghe đang dùng → khởi động lại máy. Xong mở lại MewSa EQ là chỉnh được ngay.",
    download_apo: "Tải Equalizer APO (trang chính thức)",
    recheck: "Kiểm tra lại",
    config_dir: "Thư mục config (để trống = tự dò):",
    config_hint: "Để trống = tự dò Equalizer APO",
    open_folder: "Mở thư mục",
    preset: "Preset",
    custom: "Tuỳ chỉnh",
    eq_bands: "dải (dB)",
    drag_hint: "kéo để chỉnh, tự áp dụng ngay",
    bass: "Bass",
    treble: "Treble",
    balance: "Cân bằng trái-phải",
    left: "Trái",
    right: "Phải",
    spatial: "Âm thanh 3D tai nghe",
    night: "Chế độ đêm",
    night_off: "Tắt",
    night_on: "Bật",
    night_auto: "Theo Windows",
    preamp: "Âm lượng tổng (preamp)",
    anti_clip: "Tự chống rè",
    reset_eq: "Đặt lại EQ",
    ab_hold: "Giữ để nghe gốc (A/B)",
    undo: "Hoàn tác (Ctrl+Z)",
    clip_warn: "Cảnh báo rè: tổng tăng đang vượt 0 dB, hạ preamp hoặc bấm Tự chống rè",
    clip_ok: "Mức tiếng an toàn",
    speaker: "Loa",
    headphone: "Tai nghe",
    auto_profile: "Tự nhận diện loa/tai nghe",
    device: "Thiết bị",
    spectrum: "Sóng nhạc",
    spectrum_note: "Sóng nhạc thật qua WASAPI loopback (chỉ Windows); nơi khác cột để phẳng",
    test_headphone: "Kiểm tra tai nghe",
    test_left: "Tiếng trái",
    test_right: "Tiếng phải",
    test_low: "Trầm 60 Hz",
    test_high: "Cao 8 kHz",
    my_presets: "Preset của tôi",
    preset_name_hint: "Tên preset mới…",
    save_preset: "Lưu preset hiện tại",
    delete: "Xoá",
    export_preset: "Xuất preset",
    import_preset: "Nhập preset",
    auto_switch: "Tự chuyển preset theo game/app đang mở",
    auto_switch_hint: "Mỗi dòng một gán, dạng: tenfile.exe=Tên preset (vd valorant.exe=Valorant/CS2)",
    backup: "Sao lưu cài đặt",
    restore: "Khôi phục cài đặt",
    language: "Ngôn ngữ",
    theme: "Màu giao diện",
    custom_color: "Màu chính tự chọn",
    petals: "Hoa sakura rơi trong nền",
    spectrum_toggle: "Sóng nhạc nhảy theo tiếng",
    animated_bg: "Nền động GIF/MP4 (tắt thì dừng hẳn cho nhẹ máy)",
    toast_toggle: "Thông báo nhỏ khi chuyển preset",
    background: "Nền tự chọn (ảnh / GIF / video MP4)",
    choose_bg: "Chọn ảnh/GIF/video nền",
    clear_bg: "Bỏ nền",
    bg_opacity: "Độ đậm nền",
    bg_note: "Hỗ trợ png/jpg/webp, GIF động và video MP4/M4V/MOV (H.264, trên Windows, lặp lại không tiếng). WebM tuỳ codec máy có sẵn.",
    autostart: "Chạy cùng Windows",
    tray: "Thu nhỏ xuống khay hệ thống khi đóng cửa sổ",
    hotkeys: "Phím tắt: Ctrl+Alt+E bật/tắt, Ctrl+Alt+1–6 chuyển 6 preset đầu",
    update_available: "Có bản mới, bấm để tải",
    check_update: "Kiểm tra bản mới",
    up_to_date: "Đang dùng bản mới nhất (hoặc chưa kiểm tra được)",
    note: "Lưu ý: nếu đang dùng Peace EQ thì tắt EQ bên Peace để tránh chồng hai lớp EQ. Đóng MewSa EQ lại hiệu ứng vẫn chạy; muốn tắt hẳn bấm nút Đang BẬT ở trên.",
};

const EN: Strings = Strings {
    subtitle: "System-wide EQ for games & music — light, low latency",
    on: "ON",
    off: "OFF",
    tab_sound: "Sound",
    tab_preset: "Presets",
    tab_settings: "Settings",
    applied: "Applied",
    turned_off: "Effect off (original sound)",
    not_found: "Equalizer APO not found — install it, then press \"Check again\"",
    install_hint: "Install Equalizer APO (free) once: download the x64 build, tick your speaker/headphones in the Configurator, then restart your PC.",
    download_apo: "Download Equalizer APO (official site)",
    recheck: "Check again",
    config_dir: "Config folder (empty = auto-detect):",
    config_hint: "Empty = auto-detect Equalizer APO",
    open_folder: "Open folder",
    preset: "Preset",
    custom: "Custom",
    eq_bands: "bands (dB)",
    drag_hint: "drag to adjust, applies instantly",
    bass: "Bass",
    treble: "Treble",
    balance: "Left-right balance",
    left: "Left",
    right: "Right",
    spatial: "Headphone 3D sound",
    night: "Night mode",
    night_off: "Off",
    night_on: "On",
    night_auto: "Follow Windows",
    preamp: "Overall volume (preamp)",
    anti_clip: "Auto anti-clip",
    reset_eq: "Reset EQ",
    ab_hold: "Hold for original (A/B)",
    undo: "Undo (Ctrl+Z)",
    clip_warn: "Clip warning: total boost exceeds 0 dB, lower the preamp",
    clip_ok: "Safe level",
    speaker: "Speaker",
    headphone: "Headphones",
    auto_profile: "Auto-detect speaker/headphones",
    device: "Device",
    spectrum: "Music spectrum",
    spectrum_note: "Real spectrum via WASAPI loopback (Windows only); flat elsewhere",
    test_headphone: "Headphone test",
    test_left: "Left tone",
    test_right: "Right tone",
    test_low: "Low 60 Hz",
    test_high: "High 8 kHz",
    my_presets: "My presets",
    preset_name_hint: "New preset name…",
    save_preset: "Save current preset",
    delete: "Delete",
    export_preset: "Export preset",
    import_preset: "Import preset",
    auto_switch: "Auto-switch preset by foreground game/app",
    auto_switch_hint: "One mapping per line: filename.exe=Preset name (e.g. valorant.exe=Valorant/CS2)",
    backup: "Back up settings",
    restore: "Restore settings",
    language: "Language",
    theme: "Theme color",
    custom_color: "Custom main color",
    petals: "Falling sakura petals",
    spectrum_toggle: "Music spectrum animation",
    animated_bg: "Animated GIF/MP4 background (off stops it completely)",
    toast_toggle: "Small notification on preset change",
    background: "Custom background (image / GIF / MP4 video)",
    choose_bg: "Choose background",
    clear_bg: "Remove background",
    bg_opacity: "Background opacity",
    bg_note: "Supports png/jpg/webp, animated GIF and MP4/M4V/MOV video (H.264, on Windows, loops muted). WebM depends on installed codecs.",
    autostart: "Start with Windows",
    tray: "Minimize to system tray on close",
    hotkeys: "Hotkeys: Ctrl+Alt+E toggle, Ctrl+Alt+1-6 first six presets",
    update_available: "New version available, click to download",
    check_update: "Check for updates",
    up_to_date: "You are on the latest version (or check failed)",
    note: "Note: if you use Peace EQ, disable its EQ to avoid stacking two EQs. Closing MewSa EQ keeps the effect running.",
};

// ---------------------------------------------------------------------------
// Theme
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Theme {
    name: &'static str,
    name_en: &'static str,
    bg_top: egui::Color32,
    bg_bottom: egui::Color32,
    accent: egui::Color32,
    accent_deep: egui::Color32,
    secondary: egui::Color32,
}

const THEMES: &[Theme] = &[
    Theme {
        name: "Sakura hồng tím",
        name_en: "Sakura pink-purple",
        bg_top: egui::Color32::from_rgb(42, 23, 61),
        bg_bottom: egui::Color32::from_rgb(22, 13, 32),
        accent: egui::Color32::from_rgb(255, 143, 184),
        accent_deep: egui::Color32::from_rgb(214, 81, 140),
        secondary: egui::Color32::from_rgb(179, 136, 255),
    },
    Theme {
        name: "Bầu trời",
        name_en: "Sky",
        bg_top: egui::Color32::from_rgb(18, 38, 68),
        bg_bottom: egui::Color32::from_rgb(10, 18, 36),
        accent: egui::Color32::from_rgb(120, 200, 255),
        accent_deep: egui::Color32::from_rgb(52, 130, 220),
        secondary: egui::Color32::from_rgb(140, 240, 220),
    },
    Theme {
        name: "Matcha",
        name_en: "Matcha",
        bg_top: egui::Color32::from_rgb(28, 52, 36),
        bg_bottom: egui::Color32::from_rgb(14, 30, 20),
        accent: egui::Color32::from_rgb(168, 230, 150),
        accent_deep: egui::Color32::from_rgb(92, 168, 84),
        secondary: egui::Color32::from_rgb(240, 230, 160),
    },
    Theme {
        name: "Hoàng hôn",
        name_en: "Sunset",
        bg_top: egui::Color32::from_rgb(66, 30, 44),
        bg_bottom: egui::Color32::from_rgb(34, 16, 28),
        accent: egui::Color32::from_rgb(255, 176, 120),
        accent_deep: egui::Color32::from_rgb(226, 102, 80),
        secondary: egui::Color32::from_rgb(255, 140, 170),
    },
    Theme {
        name: "Tím đêm",
        name_en: "Night violet",
        bg_top: egui::Color32::from_rgb(30, 22, 66),
        bg_bottom: egui::Color32::from_rgb(14, 10, 34),
        accent: egui::Color32::from_rgb(190, 160, 255),
        accent_deep: egui::Color32::from_rgb(124, 92, 230),
        secondary: egui::Color32::from_rgb(255, 150, 210),
    },
];

const TEXT: egui::Color32 = egui::Color32::from_rgb(255, 240, 246);
const MUTED: egui::Color32 = egui::Color32::from_rgb(216, 199, 232);
const OK_GREEN: egui::Color32 = egui::Color32::from_rgb(140, 240, 190);
const WARN: egui::Color32 = egui::Color32::from_rgb(255, 205, 130);
const DANGER: egui::Color32 = egui::Color32::from_rgb(255, 110, 110);
// trắng mờ kiểu kính: giá trị đã nhân alpha sẵn vì const không gọi được from_rgba_unmultiplied
const PANEL: egui::Color32 = egui::Color32::from_rgba_premultiplied(14, 14, 14, 14);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Sound,
    Preset,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProfileKind {
    Speaker,
    Headphone,
}

#[derive(Clone)]
struct Profile {
    eq: EqState,
    preset_name: String,
}

#[derive(Clone)]
struct CustomPreset {
    name: String,
    use_15: bool,
    gains10: [f32; 10],
    gains15: [f32; 15],
    preamp: f32,
    bass: f32,
    treble: f32,
}

struct BgImage {
    frames: Vec<(egui::TextureHandle, Duration)>,
    started: Instant,
}

impl BgImage {
    fn current(&self) -> &egui::TextureHandle {
        if self.frames.len() <= 1 {
            return &self.frames[0].0;
        }
        let total: Duration = self.frames.iter().map(|(_, d)| *d).sum();
        let mut t = self.started.elapsed().as_millis() % total.as_millis().max(1);
        for (tex, delay) in &self.frames {
            if t < delay.as_millis() {
                return tex;
            }
            t -= delay.as_millis();
        }
        &self.frames[0].0
    }
}

fn main() -> eframe::Result<()> {
    let icon = sakura_icon();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MewSa EQ")
            .with_inner_size([1060.0, 820.0])
            .with_min_inner_size([920.0, 680.0])
            .with_icon(icon.clone()),
        ..Default::default()
    };
    eframe::run_native(
        "MewSa EQ",
        options,
        Box::new(move |cc| Ok(Box::new(MewSaEq::new(cc, icon)))),
    )
}

/// Icon cửa sổ vẽ bằng code: vòng tròn hồng tím + nhuỵ trắng (không cần file ảnh).
fn sakura_icon() -> egui::IconData {
    let size = 64u32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    let c = size as f32 / 2.0;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let dist = (dx * dx + dy * dy).sqrt();
            let (r, g, b, a) = if dist > c - 1.0 {
                (0, 0, 0, 0)
            } else if dist < 7.0 {
                (255, 255, 255, 255)
            } else {
                let t = (x + y) as f32 / (2.0 * size as f32);
                (
                    (255.0 - 76.0 * t) as u8,
                    (143.0 - 7.0 * t) as u8,
                    (184.0 + 71.0 * t) as u8,
                    255,
                )
            };
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

struct MewSaEq {
    eq: EqState,
    preset_name: String,
    profiles: [Profile; 2],
    profile_kind: ProfileKind,
    auto_profile: bool,
    device_name: String,
    custom_presets: Vec<CustomPreset>,
    new_preset_name: String,
    auto_switch: bool,
    mappings_text: String,
    lang: Lang,
    tab: Tab,
    theme_idx: usize,
    custom_color: Option<[u8; 3]>,
    petals: bool,
    spectrum_enabled: bool,
    animated_bg: bool,
    toast_enabled: bool,
    bg_path: String,
    bg_opacity: f32,
    bg: Option<BgImage>,
    bg_video: Option<video::VideoBg>,
    bg_video_tex: Option<egui::TextureHandle>,
    bg_load_attempted: bool,
    autostart: bool,
    tray_enabled: bool,
    platform: Platform,
    spectrum: Arc<Mutex<Vec<f32>>>,
    spectrum_paused: Arc<std::sync::atomic::AtomicBool>,
    window_hidden: bool,
    undo_stack: Vec<EqState>,
    last_undo_push: Instant,
    ab_active: bool,
    toast: Option<(String, Instant)>,
    update_rx: Option<Receiver<Option<String>>>,
    update_tag: Option<String>,
    update_checked: bool,
    config_dir: Option<PathBuf>,
    manual_dir: String,
    status: String,
    status_ok: bool,
    dirty: bool,
    last_change: Instant,
    last_detect: Instant,
    last_poll: Instant,
    last_foreground: String,
    quit_requested: bool,
}

impl MewSaEq {
    fn new(cc: &eframe::CreationContext<'_>, icon: egui::IconData) -> Self {
        install_font(&cc.egui_ctx);
        let mut app = Self {
            eq: EqState::default(),
            preset_name: "Nhạc Sakura".to_owned(),
            profiles: [
                Profile {
                    eq: EqState::default(),
                    preset_name: "Nhạc Sakura".to_owned(),
                },
                Profile {
                    eq: EqState::default(),
                    preset_name: "Nhạc Sakura".to_owned(),
                },
            ],
            profile_kind: ProfileKind::Speaker,
            auto_profile: true,
            device_name: String::new(),
            custom_presets: Vec::new(),
            new_preset_name: String::new(),
            auto_switch: false,
            mappings_text: String::new(),
            lang: Lang::Vi,
            tab: Tab::Sound,
            theme_idx: 0,
            custom_color: None,
            petals: true,
            spectrum_enabled: true,
            animated_bg: true,
            toast_enabled: true,
            bg_path: String::new(),
            bg_opacity: 0.55,
            bg: None,
            bg_video: None,
            bg_video_tex: None,
            bg_load_attempted: false,
            autostart: platform::autostart_get(),
            tray_enabled: false,
            platform: Platform::new(icon.rgba.clone(), icon.width, icon.height),
            spectrum: Arc::new(Mutex::new(Vec::new())),
            spectrum_paused: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            window_hidden: false,
            undo_stack: Vec::new(),
            last_undo_push: Instant::now() - Duration::from_secs(10),
            ab_active: false,
            toast: None,
            update_rx: None,
            update_tag: None,
            update_checked: false,
            config_dir: None,
            manual_dir: String::new(),
            status: String::new(),
            status_ok: false,
            dirty: false,
            last_change: Instant::now(),
            last_detect: Instant::now() - Duration::from_secs(10),
            last_poll: Instant::now() - Duration::from_secs(10),
            last_foreground: String::new(),
            quit_requested: false,
        };
        let (spectrum, spectrum_paused) = platform::start_spectrum();
        app.spectrum = spectrum;
        app.spectrum_paused = spectrum_paused;
        app.load_settings();
        setup_style(&cc.egui_ctx, &app.theme());
        app.platform
            .set_tray_enabled(app.tray_enabled, "MewSa EQ");
        app.refresh_detection();
        app.resolve_night();
        if app.config_dir.is_some() {
            app.apply_now();
        }
        app.start_update_check();
        app
    }

    fn s(&self) -> &'static Strings {
        match self.lang {
            Lang::Vi => &VI,
            Lang::En => &EN,
        }
    }

    fn theme(&self) -> Theme {
        let mut theme = THEMES[self.theme_idx.min(THEMES.len() - 1)];
        if let Some([r, g, b]) = self.custom_color {
            theme.accent = egui::Color32::from_rgb(r, g, b);
            theme.accent_deep = egui::Color32::from_rgb(
                (r as f32 * 0.72) as u8,
                (g as f32 * 0.72) as u8,
                (b as f32 * 0.78) as u8,
            );
            theme.secondary = egui::Color32::from_rgb(
                (r as f32 + (255 - r) as f32 * 0.35) as u8,
                (g as f32 + (255 - g) as f32 * 0.35) as u8,
                (b as f32 + (255 - b) as f32 * 0.35) as u8,
            );
        }
        theme
    }

    fn resolved_dir(&self) -> Option<PathBuf> {
        let manual = self.manual_dir.trim();
        if !manual.is_empty() {
            let p = PathBuf::from(manual);
            if p.is_dir() {
                return Some(p);
            }
        }
        self.config_dir.clone()
    }

    fn refresh_detection(&mut self) {
        self.config_dir = apo::detect_config_dir();
        self.last_detect = Instant::now();
        if self.config_dir.is_none() && self.resolved_dir().is_none() {
            self.status = self.s().not_found.to_owned();
            self.status_ok = false;
        }
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.last_change = Instant::now();
    }

    /// Lưu trạng thái trước khi sửa vào lịch sử hoàn tác (gộp các lần kéo liên tục).
    fn push_undo(&mut self) {
        if self.last_undo_push.elapsed() > Duration::from_millis(900) {
            self.undo_stack.push(self.eq);
            if self.undo_stack.len() > 60 {
                self.undo_stack.remove(0);
            }
            self.last_undo_push = Instant::now();
        }
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.eq = prev;
            self.preset_name = self.s().custom.to_owned();
            self.mark_dirty();
        }
    }

    fn resolve_night(&mut self) {
        self.eq.night_active = match self.eq.night_mode {
            NightMode::Off => false,
            NightMode::On => true,
            NightMode::AutoWindows => platform::windows_dark_mode().unwrap_or(false),
        };
    }

    fn sync_profile(&mut self) {
        let idx = match self.profile_kind {
            ProfileKind::Speaker => 0,
            ProfileKind::Headphone => 1,
        };
        self.profiles[idx] = Profile {
            eq: self.eq,
            preset_name: self.preset_name.clone(),
        };
    }

    fn switch_profile(&mut self, kind: ProfileKind) {
        if kind == self.profile_kind {
            return;
        }
        self.sync_profile();
        self.profile_kind = kind;
        let idx = match kind {
            ProfileKind::Speaker => 0,
            ProfileKind::Headphone => 1,
        };
        self.eq = self.profiles[idx].eq;
        self.preset_name = self.profiles[idx].preset_name.clone();
        self.resolve_night();
        self.mark_dirty();
    }

    fn apply_preset_by_name(&mut self, name: &str) -> bool {
        if let Some(p) = PRESETS.iter().find(|p| p.name == name) {
            self.push_undo();
            self.preset_name = p.name.to_owned();
            self.eq.apply_preset_gains(p.gains, p.preamp);
            self.mark_dirty();
            return true;
        }
        if let Some(p) = self.custom_presets.iter().find(|p| p.name == name).cloned() {
            self.apply_custom_preset(&p);
            return true;
        }
        false
    }

    fn apply_custom_preset(&mut self, p: &CustomPreset) {
        self.push_undo();
        self.preset_name = p.name.clone();
        self.eq.use_15 = p.use_15;
        self.eq.gains10 = p.gains10;
        self.eq.gains15 = p.gains15;
        self.eq.preamp = p.preamp;
        self.eq.bass = p.bass;
        self.eq.treble = p.treble;
        self.eq.enabled = true;
        self.mark_dirty();
    }

    fn show_toast(&mut self, text: String) {
        if self.toast_enabled {
            self.toast = Some((text, Instant::now()));
        }
    }

    fn apply_now(&mut self) {
        self.resolve_night();
        match self.resolved_dir() {
            Some(dir) => match apo::apply_to_dir(&dir, &self.eq) {
                Ok(()) => {
                    self.status = if self.eq.enabled {
                        format!("{} • {}", self.s().applied, dir.display())
                    } else {
                        self.s().turned_off.to_owned()
                    };
                    self.status_ok = true;
                }
                Err(e) => {
                    self.status = format!(
                        "Không ghi được cấu hình ({e}). Thử chạy app bằng quyền Administrator."
                    );
                    self.status_ok = false;
                }
            },
            None => {
                self.status = self.s().not_found.to_owned();
                self.status_ok = false;
            }
        }
        self.sync_profile();
        self.save_settings();
    }

    /// Áp dụng tạm thời (A/B): ghi bypass hoặc khôi phục mà không lưu settings.
    fn apply_temporary(&self, bypass: bool) {
        if let Some(dir) = self.resolved_dir() {
            let mut state = self.eq;
            if bypass {
                state.enabled = false;
            }
            let _ = apo::apply_to_dir(&dir, &state);
        }
    }

    fn start_update_check(&mut self) {
        let (tx, rx): (Sender<Option<String>>, Receiver<Option<String>>) =
            std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(check_latest_release());
        });
    }

    fn poll_background(&mut self, ctx: &egui::Context) {
        // Kết quả kiểm tra bản mới.
        if let Some(rx) = &self.update_rx {
            if let Ok(tag) = rx.try_recv() {
                self.update_checked = true;
                if let Some(tag) = tag {
                    if version_newer(&tag, VERSION) {
                        self.update_tag = Some(tag);
                    }
                }
                self.update_rx = None;
            }
        }

        // Sự kiện phím tắt / khay hệ thống.
        for event in self.platform.poll_events() {
            match event {
                PlatformEvent::Toggle | PlatformEvent::TrayToggle => {
                    self.eq.enabled = !self.eq.enabled;
                    self.mark_dirty();
                    let text = if self.eq.enabled {
                        self.s().on.to_owned()
                    } else {
                        self.s().off.to_owned()
                    };
                    self.show_toast(format!("MewSa EQ: {text}"));
                    if self.toast_enabled { platform::notify("MewSa EQ", &text); }
                }
                PlatformEvent::Preset(i) => {
                    if let Some(p) = PRESETS.get(i) {
                        let name = p.name.to_owned();
                        self.apply_preset_by_name(&name);
                        self.show_toast(name.clone());
                        if self.toast_enabled { platform::notify("MewSa EQ", &name); }
                    }
                }
                PlatformEvent::TrayOpen => {
                    self.window_hidden = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                PlatformEvent::TrayQuit => {
                    self.quit_requested = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        // Poll định kỳ: chế độ đêm theo Windows, thiết bị, app phía trước.
        if self.last_poll.elapsed() > Duration::from_secs(2) {
            self.last_poll = Instant::now();
            let was_night = self.eq.night_active;
            self.resolve_night();
            if self.eq.night_active != was_night {
                self.mark_dirty();
            }
            if self.auto_profile {
                if let Some(name) = platform::default_device_name() {
                    if name != self.device_name {
                        self.device_name = name.clone();
                        let lower = name.to_lowercase();
                        let is_headphone = lower.contains("headphone")
                            || lower.contains("headset")
                            || lower.contains("tai nghe")
                            || lower.contains("earphone")
                            || lower.contains("airpods");
                        self.switch_profile(if is_headphone {
                            ProfileKind::Headphone
                        } else {
                            ProfileKind::Speaker
                        });
                    }
                }
            }
            if self.auto_switch {
                if let Some(exe) = platform::foreground_exe() {
                    if exe != self.last_foreground {
                        self.last_foreground = exe.clone();
                        for line in self.mappings_text.clone().lines() {
                            if let Some((file, preset)) = line.split_once('=') {
                                if file.trim().to_lowercase() == exe {
                                    let preset = preset.trim().to_owned();
                                    if self.apply_preset_by_name(&preset) {
                                        self.show_toast(preset);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Kiểm tra tag release mới nhất trên GitHub. Lỗi mạng thì trả None (im lặng).
fn check_latest_release() -> Option<String> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut response = ureq::get(
        "https://api.github.com/repos/nguyennsanguwu/mewsa-eq/releases/latest",
    )
    .header("User-Agent", "MewSaEQ")
    .header("Accept", "application/vnd.github+json")
    .call()
    .ok()?;
    let body = response.body_mut().read_to_string().ok()?;
    let marker = "\"tag_name\"";
    let start = body.find(marker)? + marker.len();
    let rest = &body[start..];
    let first_quote = rest.find('"')? + 1;
    let end = rest[first_quote..].find('"')? + first_quote;
    Some(rest[first_quote..end].trim_start_matches('v').to_owned())
}

fn version_newer(candidate: &str, current: &str) -> bool {
    let parse = |v: &str| -> Vec<u32> {
        v.split('.')
            .map(|p| p.trim().parse::<u32>().unwrap_or(0))
            .collect()
    };
    parse(candidate) > parse(current)
}

// ---------------------------------------------------------------------------
// Lưu / nạp cài đặt (tương thích ngược settings.txt cũ)
// ---------------------------------------------------------------------------

fn gains_csv(gains: &[f32]) -> String {
    gains
        .iter()
        .map(|g| format!("{g:.1}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_gains<const N: usize>(text: &str) -> [f32; N] {
    let mut out = [0.0; N];
    for (i, part) in text.split(',').enumerate().take(N) {
        if let Ok(v) = part.trim().parse::<f32>() {
            out[i] = v.clamp(-12.0, 12.0);
        }
    }
    out
}

fn profile_to_line(p: &Profile) -> String {
    let e = &p.eq;
    format!(
        "{}|{}|{:.1}|{:.1}|{:.1}|{:.0}|{:.0}|{}|{}|{}|{}",
        p.preset_name.replace('|', "/"),
        e.use_15,
        e.preamp,
        e.bass,
        e.treble,
        e.balance,
        e.spatial,
        e.night_mode.as_str(),
        e.enabled,
        gains_csv(&e.gains10),
        gains_csv(&e.gains15),
    )
}

fn profile_from_line(text: &str) -> Option<Profile> {
    let parts: Vec<&str> = text.split('|').collect();
    if parts.len() < 11 {
        return None;
    }
    let f = |i: usize| parts[i].trim().parse::<f32>().unwrap_or(0.0);
    let mut eq = EqState {
        use_15: parts[1].trim() == "true",
        preamp: f(2).clamp(-12.0, 0.0),
        bass: f(3).clamp(-12.0, 12.0),
        treble: f(4).clamp(-12.0, 12.0),
        balance: f(5).clamp(-100.0, 100.0),
        spatial: f(6).clamp(0.0, 100.0),
        night_mode: NightMode::from_str(parts[7]),
        enabled: parts[8].trim() == "true",
        gains10: parse_gains(parts[9]),
        gains15: parse_gains(parts[10]),
        night_active: false,
    };
    eq.night_active = eq.night_mode == NightMode::On;
    Some(Profile {
        eq,
        preset_name: parts[0].trim().to_owned(),
    })
}

fn custom_preset_to_line(p: &CustomPreset) -> String {
    format!(
        "{}|{}|{:.1}|{:.1}|{:.1}|{}|{}",
        p.name.replace('|', "/"),
        p.use_15,
        p.preamp,
        p.bass,
        p.treble,
        gains_csv(&p.gains10),
        gains_csv(&p.gains15),
    )
}

fn custom_preset_from_line(text: &str) -> Option<CustomPreset> {
    let parts: Vec<&str> = text.split('|').collect();
    if parts.len() < 7 || parts[0].trim().is_empty() {
        return None;
    }
    let f = |i: usize| parts[i].trim().parse::<f32>().unwrap_or(0.0);
    Some(CustomPreset {
        name: parts[0].trim().to_owned(),
        use_15: parts[1].trim() == "true",
        preamp: f(2).clamp(-12.0, 0.0),
        bass: f(3).clamp(-12.0, 12.0),
        treble: f(4).clamp(-12.0, 12.0),
        gains10: parse_gains(parts[5]),
        gains15: parse_gains(parts[6]),
    })
}

impl MewSaEq {
    fn settings_path() -> Option<PathBuf> {
        #[cfg(windows)]
        let base = std::env::var_os("APPDATA").map(PathBuf::from);
        #[cfg(not(windows))]
        let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"));
        base.map(|b| b.join("MewSaEQ").join("settings.txt"))
    }

    fn settings_text(&self) -> String {
        let mut out = String::new();
        out.push_str("# MewSa EQ settings\n");
        out.push_str(&format!("version={VERSION}\n"));
        out.push_str(&format!(
            "lang={}\n",
            match self.lang {
                Lang::Vi => "vi",
                Lang::En => "en",
            }
        ));
        out.push_str(&format!("theme={}\n", self.theme_idx));
        out.push_str(&format!(
            "custom_color={}\n",
            self.custom_color
                .map(|c| format!("{},{},{}", c[0], c[1], c[2]))
                .unwrap_or_default()
        ));
        out.push_str(&format!("petals={}\n", self.petals));
        out.push_str(&format!("spectrum_enabled={}\n", self.spectrum_enabled));
        out.push_str(&format!("animated_bg={}\n", self.animated_bg));
        out.push_str(&format!("toast_enabled={}\n", self.toast_enabled));
        out.push_str(&format!("bg_path={}\n", self.bg_path));
        out.push_str(&format!("bg_opacity={:.2}\n", self.bg_opacity));
        out.push_str(&format!("tray={}\n", self.tray_enabled));
        out.push_str(&format!("auto_profile={}\n", self.auto_profile));
        out.push_str(&format!("auto_switch={}\n", self.auto_switch));
        out.push_str(&format!(
            "mappings={}\n",
            self.mappings_text.replace('\n', ";;")
        ));
        out.push_str(&format!("manual_dir={}\n", self.manual_dir.trim()));
        out.push_str(&format!(
            "profile={}\n",
            match self.profile_kind {
                ProfileKind::Speaker => "speaker",
                ProfileKind::Headphone => "headphone",
            }
        ));
        // Hồ sơ hiện tại phải phản ánh trạng thái đang chỉnh.
        let mut profiles = self.profiles.clone();
        let idx = match self.profile_kind {
            ProfileKind::Speaker => 0,
            ProfileKind::Headphone => 1,
        };
        profiles[idx] = Profile {
            eq: self.eq,
            preset_name: self.preset_name.clone(),
        };
        out.push_str(&format!(
            "profile_speaker={}\n",
            profile_to_line(&profiles[0])
        ));
        out.push_str(&format!(
            "profile_headphone={}\n",
            profile_to_line(&profiles[1])
        ));
        for p in &self.custom_presets {
            out.push_str(&format!("custom_preset={}\n", custom_preset_to_line(p)));
        }
        // Khóa cũ để bản 0.1 đọc được phần cơ bản.
        out.push_str(&format!("preset={}\n", self.preset_name));
        out.push_str(&format!("preamp={:.1}\n", self.eq.preamp));
        out.push_str(&format!("enabled={}\n", self.eq.enabled));
        out.push_str(&format!("gains={}\n", gains_csv(&self.eq.gains10)));
        out
    }

    fn save_settings(&self) {
        if let Some(path) = Self::settings_path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, self.settings_text());
        }
    }

    fn load_settings(&mut self) {
        if let Some(path) = Self::settings_path() {
            if let Ok(text) = std::fs::read_to_string(path) {
                self.parse_settings_text(&text);
            }
        }
    }

    fn parse_settings_text(&mut self, text: &str) {
        let mut legacy_preset: Option<String> = None;
        let mut legacy_eq = EqState::default();
        let mut has_legacy = false;
        let mut loaded_profiles: [Option<Profile>; 2] = [None, None];
        let mut customs: Vec<CustomPreset> = Vec::new();
        let mut has_customs = false;

        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "lang" => self.lang = if value == "en" { Lang::En } else { Lang::Vi },
                "theme" => {
                    if let Ok(v) = value.parse::<usize>() {
                        self.theme_idx = v.min(THEMES.len() - 1);
                    }
                }
                "custom_color" => {
                    let parts: Vec<u8> = value
                        .split(',')
                        .filter_map(|p| p.trim().parse::<u8>().ok())
                        .collect();
                    self.custom_color = if parts.len() == 3 {
                        Some([parts[0], parts[1], parts[2]])
                    } else {
                        None
                    };
                }
                "petals" => self.petals = value == "true",
                "spectrum_enabled" => self.spectrum_enabled = value == "true",
                "animated_bg" => self.animated_bg = value == "true",
                "toast_enabled" => self.toast_enabled = value == "true",
                "bg_path" => {
                    self.bg_path = value.to_owned();
                    self.bg = None;
                    self.bg_video = None;
                    self.bg_video_tex = None;
                    self.bg_load_attempted = false;
                }
                "bg_opacity" => {
                    if let Ok(v) = value.parse::<f32>() {
                        self.bg_opacity = v.clamp(0.0, 1.0);
                    }
                }
                "tray" => self.tray_enabled = value == "true",
                "auto_profile" => self.auto_profile = value == "true",
                "auto_switch" => self.auto_switch = value == "true",
                "mappings" => self.mappings_text = value.replace(";;", "\n"),
                "manual_dir" => self.manual_dir = value.to_owned(),
                "profile" => {
                    self.profile_kind = if value == "headphone" {
                        ProfileKind::Headphone
                    } else {
                        ProfileKind::Speaker
                    }
                }
                "profile_speaker" => loaded_profiles[0] = profile_from_line(value),
                "profile_headphone" => loaded_profiles[1] = profile_from_line(value),
                "custom_preset" => {
                    has_customs = true;
                    if let Some(p) = custom_preset_from_line(value) {
                        customs.push(p);
                    }
                }
                // Khóa của bản 0.1
                "preset" => {
                    legacy_preset = Some(value.to_owned());
                    has_legacy = true;
                }
                "preamp" => {
                    if let Ok(v) = value.parse::<f32>() {
                        legacy_eq.preamp = v.clamp(-12.0, 0.0);
                        has_legacy = true;
                    }
                }
                "enabled" => {
                    legacy_eq.enabled = value == "true";
                    has_legacy = true;
                }
                "gains" => {
                    legacy_eq.gains10 = parse_gains(value);
                    let g = apo::interpolate_gains(&apo::BANDS10, &legacy_eq.gains10, &apo::BANDS15);
                    legacy_eq.gains15.copy_from_slice(&g);
                    has_legacy = true;
                }
                _ => {}
            }
        }

        if has_customs {
            self.custom_presets = customs;
        }
        if loaded_profiles[0].is_some() || loaded_profiles[1].is_some() {
            if let Some(p) = loaded_profiles[0].take() {
                self.profiles[0] = p;
            }
            if let Some(p) = loaded_profiles[1].take() {
                self.profiles[1] = p;
            }
        } else if has_legacy {
            let profile = Profile {
                eq: legacy_eq,
                preset_name: legacy_preset
                    .clone()
                    .unwrap_or_else(|| "Nhạc Sakura".to_owned()),
            };
            self.profiles = [profile.clone(), profile];
        }
        let idx = match self.profile_kind {
            ProfileKind::Speaker => 0,
            ProfileKind::Headphone => 1,
        };
        self.eq = self.profiles[idx].eq;
        self.preset_name = self.profiles[idx].preset_name.clone();
        self.resolve_night();
    }

    fn export_preset_file(&mut self) {
        let preset = CustomPreset {
            name: if self.new_preset_name.trim().is_empty() {
                self.preset_name.clone()
            } else {
                self.new_preset_name.trim().to_owned()
            },
            use_15: self.eq.use_15,
            gains10: self.eq.gains10,
            gains15: self.eq.gains15,
            preamp: self.eq.preamp,
            bass: self.eq.bass,
            treble: self.eq.treble,
        };
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("MewSa EQ preset", &["txt"])
            .set_file_name(format!("{}.txt", preset.name.replace('/', "-")))
            .save_file()
        {
            let text = format!(
                "# MewSa EQ preset\nname={}\npreset_data={}\n",
                preset.name,
                custom_preset_to_line(&preset)
            );
            if std::fs::write(path, text).is_ok() {
                self.show_toast(preset.name);
            }
        }
    }

    fn import_preset_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("MewSa EQ preset", &["txt"])
            .pick_file()
        {
            if let Ok(text) = std::fs::read_to_string(path) {
                for line in text.lines() {
                    if let Some(value) = line.strip_prefix("preset_data=") {
                        if let Some(p) = custom_preset_from_line(value.trim()) {
                            self.custom_presets.retain(|c| c.name != p.name);
                            self.custom_presets.push(p.clone());
                            self.apply_custom_preset(&p);
                            self.save_settings();
                        }
                    }
                }
            }
        }
    }

    fn backup_settings_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("MewSa EQ settings", &["txt"])
            .set_file_name("mewsa-eq-settings.txt")
            .save_file()
        {
            let _ = std::fs::write(path, self.settings_text());
        }
    }

    fn restore_settings_file(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("MewSa EQ settings", &["txt"])
            .pick_file()
        {
            if let Ok(text) = std::fs::read_to_string(path) {
                self.parse_settings_text(&text);
                setup_style(ctx, &self.theme());
                self.platform
                    .set_tray_enabled(self.tray_enabled, "MewSa EQ");
                self.mark_dirty();
            }
        }
    }

    fn ensure_background(&mut self, ctx: &egui::Context) {
        if self.bg.is_some()
            || self.bg_video.is_some()
            || self.bg_load_attempted
            || self.bg_path.trim().is_empty()
        {
            return;
        }
        self.bg_load_attempted = true;
        if video::is_video_path(&self.bg_path) {
            if self.animated_bg {
                self.bg_video = video::VideoBg::start(&self.bg_path);
            }
        } else {
            self.bg = load_background(ctx, &self.bg_path);
        }
    }

    /// Nhận frame video nền mới nhất và cập nhật texture.
    fn poll_video_background(&mut self, ctx: &egui::Context) {
        if !self.animated_bg {
            return;
        }
        let Some(video_bg) = &self.bg_video else {
            return;
        };
        if let Some(frame) = video_bg.latest_frame() {
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [frame.width, frame.height],
                &frame.rgba,
            );
            match &mut self.bg_video_tex {
                Some(tex) => tex.set(color, egui::TextureOptions::LINEAR),
                None => {
                    self.bg_video_tex = Some(ctx.load_texture(
                        "mewsa-bg-video",
                        color,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
        }
    }
}

/// Nạp ảnh tĩnh hoặc GIF động làm nền (thu nhỏ tối đa 1280px cho nhẹ).
fn load_background(ctx: &egui::Context, path: &str) -> Option<BgImage> {
    use image::AnimationDecoder;
    let lower = path.to_lowercase();
    let mut frames: Vec<(egui::TextureHandle, Duration)> = Vec::new();
    if lower.ends_with(".gif") {
        let file = std::fs::File::open(path).ok()?;
        let decoder = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(file)).ok()?;
        for frame in decoder.into_frames().take(120) {
            let frame = frame.ok()?;
            let (num, den) = frame.delay().numer_denom_ms();
            let delay = if den == 0 {
                Duration::from_millis(100)
            } else {
                Duration::from_millis((num / den).max(20) as u64)
            };
            let img = image::DynamicImage::ImageRgba8(frame.into_buffer())
                .thumbnail(1280, 720)
                .to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
            frames.push((
                ctx.load_texture("mewsa-bg", color, egui::TextureOptions::LINEAR),
                delay,
            ));
        }
    } else {
        let img = image::open(path).ok()?.thumbnail(1280, 720).to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        frames.push((
            ctx.load_texture("mewsa-bg", color, egui::TextureOptions::LINEAR),
            Duration::from_secs(3600),
        ));
    }
    if frames.is_empty() {
        None
    } else {
        Some(BgImage {
            frames,
            started: Instant::now(),
        })
    }
}

// ---------------------------------------------------------------------------
// Giao diện
// ---------------------------------------------------------------------------

impl eframe::App for MewSaEq {
    fn ui(&mut self, root_ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let s = self.s();
        let ctx = root_ui.ctx().clone();
        self.ensure_background(&ctx);
        self.poll_video_background(&ctx);
        self.poll_background(&ctx);

        // Đóng cửa sổ -> ẩn xuống khay nếu bật tuỳ chọn.
        if ctx.input(|i| i.viewport().close_requested())
            && self.tray_enabled
            && !self.quit_requested
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.window_hidden = true;
        }

        // Hoàn tác Ctrl+Z.
        if ctx.input(|i| i.key_pressed(egui::Key::Z) && i.modifiers.ctrl && !i.modifiers.shift) {
            self.undo();
        }

        if self.dirty && self.last_change.elapsed() > Duration::from_millis(250) {
            self.dirty = false;
            self.apply_now();
        }
        if self.config_dir.is_none() && self.last_detect.elapsed() > Duration::from_secs(3) {
            self.refresh_detection();
            if self.config_dir.is_some() {
                self.apply_now();
            }
        }
        // Tối ưu CPU/RAM: chỉ vẽ lại khi có animation thật, tối đa ~30fps;
        // cửa sổ ẩn/thu nhỏ thì dừng vẽ và tạm dừng thread sóng nhạc/video.
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let hidden = self.window_hidden || minimized;
        self.spectrum_paused.store(
            hidden || !self.spectrum_enabled || self.tab != Tab::Sound,
            std::sync::atomic::Ordering::SeqCst,
        );
        if let Some(video_bg) = &self.bg_video {
            video_bg.set_paused(hidden || !self.animated_bg);
        }
        let animating = self.petals
            || (self.animated_bg && self.bg_video.is_some())
            || (self.animated_bg
                && self.bg.as_ref().is_some_and(|bg| bg.frames.len() > 1))
            || (self.spectrum_enabled && self.tab == Tab::Sound)
            || self.toast.is_some();
        let repaint_after = if hidden {
            Duration::from_millis(500)
        } else if self.dirty {
            Duration::from_millis(60)
        } else if animating {
            Duration::from_millis(33)
        } else {
            Duration::from_millis(500)
        };
        ctx.request_repaint_after(repaint_after);

        let theme = self.theme();
        let frame = egui::Frame::new()
            .fill(egui::Color32::TRANSPARENT)
            .inner_margin(egui::Margin::same(18));
        egui::CentralPanel::default().frame(frame).show(root_ui, |ui| {
            paint_background(ui, self, &theme);

            // ---- Tiêu đề + bật/tắt ----
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.heading(egui::RichText::new("MewSa EQ").color(TEXT).strong());
                    ui.label(egui::RichText::new(s.subtitle).color(MUTED));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let label = if self.eq.enabled { s.on } else { s.off };
                    if ui
                        .add_sized(
                            [150.0, 42.0],
                            egui::Button::new(egui::RichText::new(label).strong().color(TEXT))
                                .fill(if self.eq.enabled { theme.accent_deep } else { PANEL })
                                .corner_radius(12.0),
                        )
                        .clicked()
                    {
                        self.eq.enabled = !self.eq.enabled;
                        self.mark_dirty();
                    }
                });
            });

            if let Some(tag) = &self.update_tag {
                if ui
                    .link(
                        egui::RichText::new(format!(
                            "{} (v{tag})",
                            s.update_available
                        ))
                        .color(OK_GREEN),
                    )
                    .clicked()
                {
                    open_url(RELEASES_URL);
                }
            }
            ui.add_space(4.0);

            // ---- Trạng thái ----
            panel(ui, |ui| {
                let found = self.resolved_dir().is_some();
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(if found { "»" } else { "!" })
                            .color(if found { OK_GREEN } else { WARN }),
                    );
                    ui.label(egui::RichText::new(&self.status).color(TEXT));
                });
                if !found {
                    ui.label(egui::RichText::new(s.install_hint).color(MUTED));
                    ui.horizontal(|ui| {
                        if ui.button(s.download_apo).clicked() {
                            open_url(DOWNLOAD_URL);
                        }
                        if ui.button(s.recheck).clicked() {
                            self.refresh_detection();
                            if self.config_dir.is_some() {
                                self.apply_now();
                            }
                        }
                    });
                }
            });
            ui.add_space(4.0);

            // ---- Tab ----
            ui.horizontal(|ui| {
                for (tab, label) in [
                    (Tab::Sound, s.tab_sound),
                    (Tab::Preset, s.tab_preset),
                    (Tab::Settings, s.tab_settings),
                ] {
                    let selected = self.tab == tab;
                    if ui
                        .add_sized(
                            [150.0, 36.0],
                            egui::Button::new(
                                egui::RichText::new(label)
                                    .strong()
                                    .color(if selected { TEXT } else { MUTED }),
                            )
                            .fill(if selected { theme.accent_deep } else { PANEL })
                            .corner_radius(12.0),
                        )
                        .clicked()
                    {
                        self.tab = tab;
                    }
                }
            });
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match self.tab {
                    Tab::Sound => self.ui_sound(ui, &theme),
                    Tab::Preset => self.ui_preset(ui, &theme),
                    Tab::Settings => self.ui_settings(ui, &theme),
                });

            // ---- Toast thông báo nhỏ ----
            if let Some((text, at)) = &self.toast {
                if at.elapsed() < Duration::from_millis(2200) {
                    let rect = ui.max_rect();
                    let toast_rect = egui::Rect::from_center_size(
                        egui::pos2(rect.center().x, rect.top() + 34.0),
                        egui::vec2(320.0, 40.0),
                    );
                    let painter = ui.painter();
                    painter.rect_filled(toast_rect, 12.0, theme.accent_deep);
                    painter.text(
                        toast_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        text,
                        egui::FontId::proportional(16.0),
                        TEXT,
                    );
                } else {
                    self.toast = None;
                }
            }
        });
    }
}

impl MewSaEq {
    fn ui_sound(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let s = self.s();
        // ---- Hồ sơ loa / tai nghe ----
        panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (kind, label) in [
                    (ProfileKind::Speaker, s.speaker),
                    (ProfileKind::Headphone, s.headphone),
                ] {
                    let selected = self.profile_kind == kind;
                    if ui
                        .add_sized(
                            [140.0, 36.0],
                            egui::Button::new(
                                egui::RichText::new(label)
                                    .strong()
                                    .color(if selected { TEXT } else { MUTED }),
                            )
                            .fill(if selected { theme.accent_deep } else { PANEL })
                            .corner_radius(12.0),
                        )
                        .clicked()
                    {
                        self.switch_profile(kind);
                    }
                }
                if ui
                    .checkbox(&mut self.auto_profile, s.auto_profile)
                    .changed()
                {
                    self.save_settings();
                }
                if !self.device_name.is_empty() {
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {}",
                            s.device,
                            self.device_name
                        ))
                        .color(MUTED)
                        .small(),
                    );
                }
            });
        });
        ui.add_space(4.0);

        // ---- Preset nhanh ----
        panel(ui, |ui| {
            ui.label(egui::RichText::new(s.preset).strong().color(theme.accent));
            ui.horizontal_wrapped(|ui| {
                for preset in PRESETS {
                    let selected = self.preset_name == preset.name;
                    let desc = match self.lang {
                        Lang::Vi => preset.desc,
                        Lang::En => preset.desc_en,
                    };
                    if ui
                        .add_sized(
                            [138.0, 38.0],
                            egui::Button::new(
                                egui::RichText::new(preset.name)
                                    .strong()
                                    .color(if selected { TEXT } else { MUTED }),
                            )
                            .fill(if selected { theme.accent_deep } else { PANEL })
                            .corner_radius(12.0),
                        )
                        .on_hover_text(desc)
                        .clicked()
                    {
                        let name = preset.name.to_owned();
                        self.apply_preset_by_name(&name);
                    }
                }
            });
            if let Some(p) = PRESETS.iter().find(|p| p.name == self.preset_name) {
                let desc = match self.lang {
                    Lang::Vi => p.desc,
                    Lang::En => p.desc_en,
                };
                ui.label(egui::RichText::new(desc).color(MUTED).small());
            }
        });
        ui.add_space(4.0);

        // ---- EQ 10/15 dải ----
        panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let bands = if self.eq.use_15 { 15 } else { 10 };
                ui.label(
                    egui::RichText::new(format!("EQ {bands} {}", s.eq_bands))
                        .strong()
                        .color(theme.accent),
                );
                ui.label(egui::RichText::new(s.drag_hint).color(MUTED).small());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (use_15, label) in [(true, "15"), (false, "10")] {
                        let selected = self.eq.use_15 == use_15;
                        if ui
                            .add_sized(
                                [56.0, 30.0],
                                egui::Button::new(
                                    egui::RichText::new(label)
                                        .strong()
                                        .color(if selected { TEXT } else { MUTED }),
                                )
                                .fill(if selected { theme.accent_deep } else { PANEL })
                                .corner_radius(10.0),
                            )
                            .clicked()
                            && !selected
                        {
                            self.push_undo();
                            self.eq.set_use_15(use_15);
                            self.mark_dirty();
                        }
                    }
                });
            });
            draw_curve(ui, &self.eq.active_gains(), theme);
            let n = if self.eq.use_15 { 15 } else { 10 };
            ui.spacing_mut().slider_width = 140.0;
            ui.horizontal(|ui| {
                let spacing = ui.spacing().item_spacing.x;
                let col_w =
                    ((ui.available_width() - spacing * (n as f32 - 1.0)) / n as f32).max(44.0);
                for i in 0..n {
                    let (gain, label) = if self.eq.use_15 {
                        (self.eq.gains15[i], BAND_LABELS15[i])
                    } else {
                        (self.eq.gains10[i], BAND_LABELS10[i])
                    };
                    let mut value = gain;
                    let mut changed = false;
                    ui.allocate_ui_with_layout(
                        egui::vec2(col_w, 196.0),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.label(
                                egui::RichText::new(format!("{value:+.1}"))
                                    .color(if value >= 0.0 {
                                        theme.accent
                                    } else {
                                        theme.secondary
                                    })
                                    .small()
                                    .strong(),
                            );
                            let resp = ui.add_sized(
                                [col_w - 14.0, 140.0],
                                egui::Slider::new(&mut value, -12.0..=12.0)
                                    .vertical()
                                    .show_value(false)
                                    .step_by(0.5),
                            );
                            changed = resp.changed();
                            ui.label(egui::RichText::new(label).color(MUTED).small());
                        },
                    );
                    if changed {
                        self.push_undo();
                        if self.eq.use_15 {
                            self.eq.gains15[i] = value;
                        } else {
                            self.eq.gains10[i] = value;
                        }
                        self.preset_name = s.custom.to_owned();
                        self.mark_dirty();
                    }
                }
            });
            ui.spacing_mut().slider_width = 300.0;
        });
        ui.add_space(4.0);

        // ---- Bass/Treble, balance, 3D, đêm ----
        panel(ui, |ui| {
            let mut changed = false;
            egui::Grid::new("sound-grid")
                .num_columns(2)
                .spacing([14.0, 8.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(s.bass).strong().color(theme.accent));
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.eq.bass, -12.0..=12.0)
                                .suffix(" dB")
                                .step_by(0.5),
                        )
                        .changed();
                    ui.end_row();
                    ui.label(egui::RichText::new(s.treble).strong().color(theme.accent));
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.eq.treble, -12.0..=12.0)
                                .suffix(" dB")
                                .step_by(0.5),
                        )
                        .changed();
                    ui.end_row();
                    ui.label(
                        egui::RichText::new(s.balance)
                            .strong()
                            .color(theme.accent),
                    );
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(s.left).color(MUTED).small());
                        changed |= ui
                            .add(egui::Slider::new(&mut self.eq.balance, -100.0..=100.0).step_by(5.0))
                            .changed();
                        ui.label(egui::RichText::new(s.right).color(MUTED).small());
                    });
                    ui.end_row();
                    ui.label(
                        egui::RichText::new(s.spatial)
                            .strong()
                            .color(theme.accent),
                    );
                    changed |= ui
                        .add(
                            egui::Slider::new(&mut self.eq.spatial, 0.0..=100.0)
                                .suffix(" %")
                                .step_by(5.0),
                        )
                        .changed();
                    ui.end_row();
                    ui.label(egui::RichText::new(s.night).strong().color(theme.accent));
                    ui.horizontal(|ui| {
                        for (mode, label) in [
                            (NightMode::Off, s.night_off),
                            (NightMode::On, s.night_on),
                            (NightMode::AutoWindows, s.night_auto),
                        ] {
                            let selected = self.eq.night_mode == mode;
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(label)
                                            .color(if selected { TEXT } else { MUTED }),
                                    )
                                    .fill(if selected { theme.accent_deep } else { PANEL })
                                    .corner_radius(10.0),
                                )
                                .clicked()
                                && !selected
                            {
                                self.eq.night_mode = mode;
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();
                });
            if changed {
                self.push_undo();
                self.resolve_night();
                self.mark_dirty();
            }
        });
        ui.add_space(4.0);

        // ---- Preamp, chống rè, A/B, hoàn tác, cảnh báo ----
        panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(s.preamp).strong().color(theme.accent));
                if ui
                    .add(
                        egui::Slider::new(&mut self.eq.preamp, -12.0..=0.0)
                            .suffix(" dB")
                            .step_by(0.5),
                    )
                    .changed()
                {
                    self.push_undo();
                    self.mark_dirty();
                }
                if ui.button(s.anti_clip).clicked() {
                    self.push_undo();
                    self.eq.preamp = self.eq.suggested_preamp();
                    self.mark_dirty();
                }
                if ui.button(s.reset_eq).clicked() {
                    self.push_undo();
                    self.eq.gains10 = [0.0; 10];
                    self.eq.gains15 = [0.0; 15];
                    self.eq.preamp = 0.0;
                    self.eq.bass = 0.0;
                    self.eq.treble = 0.0;
                    self.preset_name = "Phẳng".to_owned();
                    self.mark_dirty();
                }
                let ab = ui.add(
                    egui::Button::new(s.ab_hold)
                        .fill(if self.ab_active { theme.accent_deep } else { PANEL })
                        .corner_radius(10.0),
                );
                let held = ab.is_pointer_button_down_on();
                if held && !self.ab_active {
                    self.ab_active = true;
                    self.apply_temporary(true);
                } else if !held && self.ab_active {
                    self.ab_active = false;
                    self.apply_temporary(false);
                }
                if ui.button(s.undo).clicked() {
                    self.undo();
                }
            });

            // Thanh cảnh báo rè.
            let peak = self.eq.peak_estimate();
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 18.0), egui::Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(
                rect,
                8.0,
                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 70),
            );
            let frac = ((peak + 12.0) / 18.0).clamp(0.0, 1.0);
            let fill = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * frac, rect.height()));
            painter.rect_filled(fill, 8.0, if peak > 0.0 { DANGER } else { OK_GREEN });
            let label = if peak > 0.0 {
                format!("{} ({peak:+.1} dB)", s.clip_warn)
            } else {
                format!("{} ({peak:+.1} dB)", s.clip_ok)
            };
            ui.label(
                egui::RichText::new(label)
                    .color(if peak > 0.0 { DANGER } else { MUTED })
                    .small(),
            );
            ui.label(egui::RichText::new(s.note).color(MUTED).small());
        });
        ui.add_space(4.0);

        // ---- Sóng nhạc + kiểm tra tai nghe ----
        panel(ui, |ui| {
            if self.spectrum_enabled {
                ui.label(egui::RichText::new(s.spectrum).strong().color(theme.accent));
                draw_spectrum(ui, &self.spectrum, theme);
                ui.label(egui::RichText::new(s.spectrum_note).color(MUTED).small());
            }
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(s.test_headphone)
                        .strong()
                        .color(theme.accent),
                );
                if ui.button(s.test_left).clicked() {
                    platform::play_tone(440.0, -1.0);
                }
                if ui.button(s.test_right).clicked() {
                    platform::play_tone(440.0, 1.0);
                }
                if ui.button(s.test_low).clicked() {
                    platform::play_tone(60.0, 0.0);
                }
                if ui.button(s.test_high).clicked() {
                    platform::play_tone(8000.0, 0.0);
                }
            });
        });
    }
}

impl MewSaEq {
    fn ui_preset(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let s = self.s();
        panel(ui, |ui| {
            ui.label(egui::RichText::new(s.my_presets).strong().color(theme.accent));
            ui.horizontal(|ui| {
                ui.add_sized(
                    [320.0, 28.0],
                    egui::TextEdit::singleline(&mut self.new_preset_name)
                        .hint_text(s.preset_name_hint),
                );
                if ui.button(s.save_preset).clicked() {
                    let name = self.new_preset_name.trim().to_owned();
                    if !name.is_empty() {
                        let preset = CustomPreset {
                            name: name.clone(),
                            use_15: self.eq.use_15,
                            gains10: self.eq.gains10,
                            gains15: self.eq.gains15,
                            preamp: self.eq.preamp,
                            bass: self.eq.bass,
                            treble: self.eq.treble,
                        };
                        self.custom_presets.retain(|c| c.name != name);
                        self.custom_presets.push(preset);
                        self.preset_name = name;
                        self.new_preset_name.clear();
                        self.save_settings();
                    }
                }
            });
            ui.add_space(2.0);
            let customs = self.custom_presets.clone();
            if customs.is_empty() {
                ui.label(egui::RichText::new("—").color(MUTED));
            }
            for preset in &customs {
                ui.horizontal(|ui| {
                    let selected = self.preset_name == preset.name;
                    if ui
                        .add_sized(
                            [220.0, 36.0],
                            egui::Button::new(
                                egui::RichText::new(&preset.name)
                                    .strong()
                                    .color(if selected { TEXT } else { MUTED }),
                            )
                            .fill(if selected { theme.accent_deep } else { PANEL })
                            .corner_radius(12.0),
                        )
                        .clicked()
                    {
                        self.apply_custom_preset(preset);
                    }
                    if ui.button(s.delete).clicked() {
                        self.custom_presets.retain(|c| c.name != preset.name);
                        self.save_settings();
                    }
                });
            }
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if ui.button(s.export_preset).clicked() {
                    self.export_preset_file();
                }
                if ui.button(s.import_preset).clicked() {
                    self.import_preset_file();
                }
            });
        });
        ui.add_space(4.0);

        panel(ui, |ui| {
            if ui
                .checkbox(&mut self.auto_switch, s.auto_switch)
                .changed()
            {
                self.save_settings();
            }
            ui.label(egui::RichText::new(s.auto_switch_hint).color(MUTED).small());
            let resp = ui.add_sized(
                [ui.available_width(), 110.0],
                egui::TextEdit::multiline(&mut self.mappings_text)
                    .hint_text("valorant.exe=Valorant/CS2\nspotify.exe=Nhạc Sakura"),
            );
            if resp.changed() {
                self.save_settings();
            }
        });
        ui.add_space(4.0);

        panel(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button(s.backup).clicked() {
                    self.backup_settings_file();
                }
                if ui.button(s.restore).clicked() {
                    let ctx = ui.ctx().clone();
                    self.restore_settings_file(&ctx);
                }
            });
        });
    }

    fn ui_settings(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        let s = self.s();
        panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(s.language).strong().color(theme.accent));
                for (lang, label) in [(Lang::Vi, "Tiếng Việt"), (Lang::En, "English")] {
                    let selected = self.lang == lang;
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(label)
                                    .color(if selected { TEXT } else { MUTED }),
                            )
                            .fill(if selected { theme.accent_deep } else { PANEL })
                            .corner_radius(10.0),
                        )
                        .clicked()
                        && !selected
                    {
                        self.lang = lang;
                        self.save_settings();
                    }
                }
            });
            ui.add_space(2.0);
            ui.label(egui::RichText::new(s.theme).strong().color(theme.accent));
            ui.horizontal_wrapped(|ui| {
                for (i, t) in THEMES.iter().enumerate() {
                    let selected = self.theme_idx == i && self.custom_color.is_none();
                    let name = match self.lang {
                        Lang::Vi => t.name,
                        Lang::En => t.name_en,
                    };
                    if ui
                        .add_sized(
                            [150.0, 38.0],
                            egui::Button::new(
                                egui::RichText::new(name)
                                    .strong()
                                    .color(if selected { TEXT } else { MUTED }),
                            )
                            .fill(if selected { t.accent_deep } else { PANEL })
                            .corner_radius(12.0),
                        )
                        .clicked()
                    {
                        self.theme_idx = i;
                        self.custom_color = None;
                        setup_style(ui.ctx(), &self.theme());
                        self.save_settings();
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(s.custom_color).color(MUTED));
                let mut color = self
                    .custom_color
                    .unwrap_or([theme.accent.r(), theme.accent.g(), theme.accent.b()]);
                if egui::color_picker::color_edit_button_srgb(ui, &mut color).changed() {
                    self.custom_color = Some(color);
                    setup_style(ui.ctx(), &self.theme());
                    self.save_settings();
                }
            });
            if ui.checkbox(&mut self.petals, s.petals).changed() {
                self.save_settings();
            }
            if ui
                .checkbox(&mut self.spectrum_enabled, s.spectrum_toggle)
                .changed()
            {
                self.save_settings();
            }
            if ui.checkbox(&mut self.animated_bg, s.animated_bg).changed() {
                if self.animated_bg {
                    // Bật lại: cho phép nạp/chạy nền động trở lại.
                    self.bg_load_attempted = false;
                    self.ensure_background(ui.ctx());
                } else {
                    // Tắt: dừng hẳn thread video, bỏ texture động.
                    self.bg_video = None;
                    self.bg_video_tex = None;
                }
                self.save_settings();
            }
            if ui.checkbox(&mut self.toast_enabled, s.toast_toggle).changed() {
                if !self.toast_enabled {
                    self.toast = None;
                }
                self.save_settings();
            }
        });
        ui.add_space(4.0);

        panel(ui, |ui| {
            ui.label(egui::RichText::new(s.background).strong().color(theme.accent));
            ui.horizontal(|ui| {
                if ui.button(s.choose_bg).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Ảnh / GIF / Video", &["png", "jpg", "jpeg", "webp", "gif", "mp4", "m4v", "mov", "webm"])
                        .pick_file()
                    {
                        self.bg_path = path.display().to_string();
                        self.bg = None;
                        self.bg_video = None;
                        self.bg_video_tex = None;
                        self.bg_load_attempted = false;
                        self.ensure_background(ui.ctx());
                        self.save_settings();
                    }
                }
                if ui.button(s.clear_bg).clicked() {
                    self.bg_path.clear();
                    self.bg = None;
                    self.bg_video = None;
                    self.bg_video_tex = None;
                    self.bg_load_attempted = false;
                    self.save_settings();
                }
                if !self.bg_path.is_empty() {
                    ui.label(egui::RichText::new(&self.bg_path).color(MUTED).small());
                }
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(s.bg_opacity).color(MUTED));
                if ui
                    .add(egui::Slider::new(&mut self.bg_opacity, 0.0..=1.0).step_by(0.05))
                    .changed()
                {
                    self.save_settings();
                }
            });
            ui.label(egui::RichText::new(s.bg_note).color(MUTED).small());
        });
        ui.add_space(4.0);

        panel(ui, |ui| {
            let mut autostart = self.autostart;
            if ui.checkbox(&mut autostart, s.autostart).changed() {
                self.autostart = autostart;
                platform::autostart_set(autostart);
            }
            if ui.checkbox(&mut self.tray_enabled, s.tray).changed() {
                self.platform.set_tray_enabled(self.tray_enabled, "MewSa EQ");
                self.save_settings();
            }
            ui.label(egui::RichText::new(s.hotkeys).color(MUTED));
            ui.horizontal(|ui| {
                if ui.button(s.check_update).clicked() {
                    self.update_checked = false;
                    self.start_update_check();
                }
                if self.update_checked && self.update_tag.is_none() {
                    ui.label(egui::RichText::new(s.up_to_date).color(MUTED).small());
                }
                ui.label(
                    egui::RichText::new(format!("MewSa EQ v{VERSION}"))
                        .color(MUTED)
                        .small(),
                );
            });
        });
        ui.add_space(4.0);

        panel(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(s.config_dir).color(MUTED));
                let resp = ui.add_sized(
                    [420.0, 24.0],
                    egui::TextEdit::singleline(&mut self.manual_dir)
                        .hint_text(s.config_hint),
                );
                if resp.changed() {
                    self.mark_dirty();
                }
                if ui.button(s.open_folder).clicked() {
                    if let Some(dir) = self.resolved_dir() {
                        open_folder(&dir);
                    }
                }
            });
        });
    }
}

fn panel<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let width = ui.available_width();
    egui::Frame::new()
        .fill(PANEL)
        .corner_radius(16.0)
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width((width - 28.0).max(0.0));
            add(ui)
        })
        .inner
}

/// Nền gradient theo theme + ảnh/GIF tự chọn + hoa sakura rơi nhẹ.
fn paint_background(ui: &egui::Ui, app: &MewSaEq, theme: &Theme) {
    let rect = ui.max_rect().expand(18.0);
    let painter = ui.painter();
    let steps = 24;
    for i in 0..steps {
        let t0 = i as f32 / steps as f32;
        let t1 = (i + 1) as f32 / steps as f32;
        let color = lerp_color(theme.bg_top, theme.bg_bottom, t0);
        let band = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top() + rect.height() * t0),
            egui::pos2(rect.right(), rect.top() + rect.height() * t1 + 1.0),
        );
        painter.rect_filled(band, 0.0, color);
    }

    let bg_tex = app
        .bg
        .as_ref()
        .map(|bg| {
            if app.animated_bg {
                bg.current()
            } else {
                &bg.frames[0].0
            }
        })
        .or(if app.animated_bg {
            app.bg_video_tex.as_ref()
        } else {
            None
        });
    if let Some(tex) = bg_tex {
        let tex_size = tex.resolution_vec2();
        // Phủ kín nền theo kiểu "cover".
        let scale = (rect.width() / tex_size.x).max(rect.height() / tex_size.y);
        let draw_size = tex_size * scale;
        let draw_rect = egui::Rect::from_center_size(rect.center(), draw_size);
        let alpha = (app.bg_opacity.clamp(0.0, 1.0) * 255.0) as u8;
        painter.image(
            tex.id(),
            draw_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
        );
        // Lớp phủ tối nhẹ để chữ dễ đọc.
        painter.rect_filled(
            rect,
            0.0,
            egui::Color32::from_rgba_unmultiplied(10, 6, 18, 90),
        );
    }

    if app.petals {
        let time = ui.input(|i| i.time) as f32;
        // Hạt hoa rơi: vị trí suy từ hạt giống cố định + thời gian.
        for i in 0..26 {
            let seed = i as f32 * 37.31;
            let speed = 0.012 + (i % 5) as f32 * 0.004;
            let fy = (seed.fract() + time * speed) % 1.0;
            let fx = ((seed * 1.7).fract() + (time * 0.05 + seed).sin() * 0.012).clamp(0.0, 1.0);
            let r = 3.0 + (i % 4) as f32 * 1.6;
            let pos = egui::pos2(
                rect.left() + rect.width() * fx,
                rect.top() + rect.height() * fy,
            );
            let mut color = theme.accent;
            color = egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 42);
            painter.circle_filled(pos, r, color);
        }
    }
}

fn lerp_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    egui::Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

/// Đường cong EQ xem trước.
fn draw_curve(ui: &mut egui::Ui, gains: &[f32], theme: &Theme) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 62.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(
        rect,
        10.0,
        egui::Color32::from_rgba_unmultiplied(0, 0, 0, 70),
    );
    let mid_y = rect.center().y;
    painter.line_segment(
        [
            egui::pos2(rect.left() + 8.0, mid_y),
            egui::pos2(rect.right() - 8.0, mid_y),
        ],
        egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 60)),
    );
    let n = gains.len().max(2);
    let points: Vec<egui::Pos2> = gains
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let x = rect.left() + 28.0 + (rect.width() - 56.0) * (i as f32 / (n - 1) as f32);
            let y = mid_y - (g / 9.0).clamp(-1.0, 1.0) * (rect.height() / 2.0 - 10.0);
            egui::pos2(x, y)
        })
        .collect();
    painter.add(egui::Shape::line(
        points.clone(),
        egui::Stroke::new(2.5, theme.accent),
    ));
    for p in points {
        painter.circle_filled(p, 3.5, theme.secondary);
    }
}

/// Cột sóng nhạc thật (WASAPI loopback trên Windows). Chưa có dữ liệu thì phẳng.
fn draw_spectrum(ui: &mut egui::Ui, spectrum: &Arc<Mutex<Vec<f32>>>, theme: &Theme) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 74.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(
        rect,
        10.0,
        egui::Color32::from_rgba_unmultiplied(0, 0, 0, 70),
    );
    let mut bars = [0.0f32; platform::SPECTRUM_BARS];
    let mut count = platform::SPECTRUM_BARS;
    if let Ok(guard) = spectrum.lock() {
        if !guard.is_empty() {
            count = guard.len().min(platform::SPECTRUM_BARS);
            bars[..count].copy_from_slice(&guard[..count]);
        }
    }
    let gap = 3.0;
    let bar_w = (rect.width() - 16.0 - gap * (count as f32 - 1.0)) / count as f32;
    for i in 0..count {
        let value = bars[i].clamp(0.0, 1.0);
        let h = 3.0 + value * (rect.height() - 14.0);
        let x = rect.left() + 8.0 + i as f32 * (bar_w + gap);
        let bar_rect = egui::Rect::from_min_max(
            egui::pos2(x, rect.bottom() - 6.0 - h),
            egui::pos2(x + bar_w, rect.bottom() - 6.0),
        );
        let color = lerp_color(theme.accent_deep, theme.accent, value);
        painter.rect_filled(bar_rect, 3.0, color);
    }
}

fn setup_style(ctx: &egui::Context, theme: &Theme) {
    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = egui::Color32::TRANSPARENT;
    visuals.extreme_bg_color = egui::Color32::from_rgb(32, 20, 48);
    visuals.selection.bg_fill = theme.accent_deep;
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22);
    let a = theme.accent;
    visuals.widgets.hovered.bg_fill =
        egui::Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), 70);
    visuals.widgets.active.bg_fill = theme.accent_deep;
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, visuals);

    ctx.style_mut_of(egui::Theme::Dark, |style| {
        use egui::{FontFamily, FontId, TextStyle};
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(27.0, FontFamily::Proportional),
        );
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(15.0, FontFamily::Proportional),
        );
        style
            .text_styles
            .insert(TextStyle::Small, FontId::new(12.5, FontFamily::Proportional));
        style.spacing.item_spacing = egui::vec2(10.0, 10.0);
        style.spacing.slider_width = 300.0;
    });
}

/// Font Patrick Hand (subset Latin + tiếng Việt, giấy phép OFL trong assets/)
/// được nhúng dạng base64 để repo chỉ chứa file text.
fn install_font(ctx: &egui::Context) {
    let Some(bytes) = base64_decode(include_str!("../assets/patrick-hand.b64")) else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "patrick-hand".to_owned(),
        egui::FontData::from_owned(bytes).into(),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "patrick-hand".to_owned());
    ctx.set_fonts(fonts);
}

fn base64_decode(text: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let pad = chunk.iter().filter(|&&c| c == b'=').count();
        let mut acc: u32 = 0;
        for i in 0..4 {
            acc <<= 6;
            if i < chunk.len() && chunk[i] != b'=' {
                acc |= val(chunk[i])?;
            }
        }
        out.push((acc >> 16) as u8);
        if pad < 2 {
            out.push((acc >> 8) as u8);
        }
        if pad < 1 {
            out.push(acc as u8);
        }
    }
    Some(out)
}

fn open_url(url: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

fn open_folder(dir: &PathBuf) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(dir).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}
