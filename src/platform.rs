//! Tính năng riêng của Windows: phím tắt toàn cục, khay hệ thống, chạy cùng
//! Windows, nhận diện app/thiết bị, thông báo, tiếng kiểm tra tai nghe và
//! sóng nhạc thật qua WASAPI loopback. Trên Linux các hàm này là stub an toàn
//! (app vẫn chạy để xem giao diện, sóng nhạc để phẳng chứ không bịa).

use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // các biến thể chỉ được tạo trên Windows
pub enum PlatformEvent {
    Toggle,
    Preset(usize),
    TrayToggle,
    TrayOpen,
    TrayQuit,
}

pub struct Platform {
    #[cfg(windows)]
    hotkey_manager: Option<global_hotkey::GlobalHotKeyManager>,
    #[cfg(windows)]
    hotkey_ids: Vec<(u32, PlatformEvent)>,
    #[cfg(windows)]
    tray: Option<tray_icon::TrayIcon>,
    #[cfg(windows)]
    icon_rgba: (Vec<u8>, u32, u32),
}

impl Platform {
    pub fn new(icon_rgba: Vec<u8>, icon_w: u32, icon_h: u32) -> Self {
        #[cfg(windows)]
        {
            let mut hotkey_ids = Vec::new();
            let manager = global_hotkey::GlobalHotKeyManager::new().ok();
            if let Some(manager) = &manager {
                use global_hotkey::hotkey::{Code, HotKey, Modifiers};
                let mods = Some(Modifiers::CONTROL | Modifiers::ALT);
                let mut register = |code: Code, event: PlatformEvent| {
                    let hotkey = HotKey::new(mods, code);
                    if manager.register(hotkey).is_ok() {
                        hotkey_ids.push((hotkey.id(), event));
                    }
                };
                register(Code::KeyE, PlatformEvent::Toggle);
                for (i, code) in [
                    Code::Digit1,
                    Code::Digit2,
                    Code::Digit3,
                    Code::Digit4,
                    Code::Digit5,
                    Code::Digit6,
                ]
                .into_iter()
                .enumerate()
                {
                    register(code, PlatformEvent::Preset(i));
                }
            }
            Self {
                hotkey_manager: manager,
                hotkey_ids,
                tray: None,
                icon_rgba: (icon_rgba, icon_w, icon_h),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (icon_rgba, icon_w, icon_h);
            Self {}
        }
    }

    /// Bật/tắt icon khay hệ thống (chỉ Windows).
    pub fn set_tray_enabled(&mut self, enabled: bool, tooltip: &str) {
        #[cfg(windows)]
        {
            if enabled && self.tray.is_none() {
                use tray_icon::menu::{Menu, MenuItem};
                let menu = Menu::new();
                let toggle = MenuItem::with_id("toggle", "Bật/Tắt EQ", true, None);
                let open = MenuItem::with_id("open", "Mở MewSa EQ", true, None);
                let quit = MenuItem::with_id("quit", "Thoát", true, None);
                let _ = menu.append_items(&[&toggle, &open, &quit]);
                let (rgba, w, h) = &self.icon_rgba;
                if let Ok(icon) = tray_icon::Icon::from_rgba(rgba.clone(), *w, *h) {
                    self.tray = tray_icon::TrayIconBuilder::new()
                        .with_menu(Box::new(menu))
                        .with_tooltip(tooltip)
                        .with_icon(icon)
                        .build()
                        .ok();
                }
            } else if !enabled {
                self.tray = None;
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (enabled, tooltip);
        }
    }

    pub fn poll_events(&mut self) -> Vec<PlatformEvent> {
        #[allow(unused_mut)]
        let mut events = Vec::new();
        #[cfg(windows)]
        {
            while let Ok(event) = global_hotkey::GlobalHotKeyEvent::receiver().try_recv() {
                if event.state == global_hotkey::HotKeyState::Pressed {
                    if let Some((_, mapped)) =
                        self.hotkey_ids.iter().find(|(id, _)| *id == event.id)
                    {
                        events.push(*mapped);
                    }
                }
            }
            while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                match event.id.as_ref() {
                    "toggle" => events.push(PlatformEvent::TrayToggle),
                    "open" => events.push(PlatformEvent::TrayOpen),
                    "quit" => events.push(PlatformEvent::TrayQuit),
                    _ => {}
                }
            }
            while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
                if let tray_icon::TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                } = event
                {
                    events.push(PlatformEvent::TrayOpen);
                }
            }
        }
        events
    }
}

/// Windows đang ở chế độ tối? None nếu không đọc được / không phải Windows.
pub fn windows_dark_mode() -> Option<bool> {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .ok()?;
        let light: u32 = key.get_value("AppsUseLightTheme").ok()?;
        Some(light == 0)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// App có đang chạy cùng Windows không (registry Run).
pub fn autostart_get() -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run") {
            return key.get_value::<String, _>("MewSaEQ").is_ok();
        }
        false
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn autostart_set(enabled: bool) {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            KEY_SET_VALUE,
        ) {
            if enabled {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = key.set_value("MewSaEQ", &format!("\"{}\"", exe.display()));
                }
            } else {
                let _ = key.delete_value("MewSaEQ");
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
    }
}

/// Tên file exe của cửa sổ đang ở phía trước (Windows), vd "valorant.exe".
pub fn foreground_exe() -> Option<String> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return None;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                return None;
            }
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            let result = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
            );
            let _ = CloseHandle(handle);
            result.ok()?;
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            let name = path.rsplit(['\\', '/']).next()?.to_lowercase();
            Some(name)
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Tên thiết bị phát mặc định (Windows, qua WASAPI).
pub fn default_device_name() -> Option<String> {
    #[cfg(windows)]
    {
        let _ = wasapi::initialize_mta();
        let enumerator = wasapi::DeviceEnumerator::new().ok()?;
        let device = enumerator.get_default_device(wasapi::Direction::Render).ok()?;
        device.get_friendlyname().ok()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Thông báo hệ thống nhỏ (Windows). Lỗi thì im lặng.
pub fn notify(title: &str, body: &str) {
    #[cfg(windows)]
    {
        let title = title.to_owned();
        let body = body.to_owned();
        std::thread::spawn(move || {
            let _ = notify_rust::Notification::new()
                .summary(&title)
                .body(&body)
                .show();
        });
    }
    #[cfg(not(windows))]
    {
        let _ = (title, body);
    }
}

/// Phát tiếng sine ngắn để kiểm tra tai nghe. pan: -1 trái, 0 giữa, 1 phải.
pub fn play_tone(freq_hz: f32, pan: f32) {
    #[cfg(windows)]
    {
        std::thread::spawn(move || {
            let sample_rate = 44100u32;
            let secs = 0.9f32;
            let frames = (sample_rate as f32 * secs) as usize;
            let left_gain = if pan > 0.0 { 1.0 - pan } else { 1.0 };
            let right_gain = if pan < 0.0 { 1.0 + pan } else { 1.0 };
            let mut samples = Vec::with_capacity(frames * 2);
            for i in 0..frames {
                let t = i as f32 / sample_rate as f32;
                // Envelope mượt đầu/cuối để không kêu "tách".
                let env = ((t / 0.03).min(1.0) * ((secs - t) / 0.08).min(1.0)).clamp(0.0, 1.0);
                let s = (2.0 * std::f32::consts::PI * freq_hz * t).sin() * 0.22 * env;
                samples.push(s * left_gain);
                samples.push(s * right_gain);
            }
            if let Ok(handle) = rodio::DeviceSinkBuilder::open_default_sink() {
                let player = rodio::Player::connect_new(&handle.mixer());
                let channels = rodio::ChannelCount::new(2).unwrap();
                let rate = rodio::SampleRate::new(sample_rate).unwrap();
                player.append(rodio::buffer::SamplesBuffer::new(channels, rate, samples));
                player.sleep_until_end();
            }
        });
    }
    #[cfg(not(windows))]
    {
        // Linux: ghi WAV tạm và thử aplay/paplay nếu có; không có thì im lặng.
        let _ = std::thread::spawn(move || {
            let sample_rate = 44100u32;
            let secs = 0.9f32;
            let frames = (sample_rate as f32 * secs) as usize;
            let left_gain = if pan > 0.0 { 1.0 - pan } else { 1.0 };
            let right_gain = if pan < 0.0 { 1.0 + pan } else { 1.0 };
            let mut data: Vec<u8> = Vec::new();
            let byte_rate = sample_rate * 2 * 2;
            data.extend_from_slice(b"RIFF");
            data.extend_from_slice(&(36 + frames as u32 * 4).to_le_bytes());
            data.extend_from_slice(b"WAVEfmt ");
            data.extend_from_slice(&16u32.to_le_bytes());
            data.extend_from_slice(&1u16.to_le_bytes());
            data.extend_from_slice(&2u16.to_le_bytes());
            data.extend_from_slice(&sample_rate.to_le_bytes());
            data.extend_from_slice(&byte_rate.to_le_bytes());
            data.extend_from_slice(&4u16.to_le_bytes());
            data.extend_from_slice(&16u16.to_le_bytes());
            data.extend_from_slice(b"data");
            data.extend_from_slice(&(frames as u32 * 4).to_le_bytes());
            for i in 0..frames {
                let t = i as f32 / sample_rate as f32;
                let env = ((t / 0.03).min(1.0) * ((secs - t) / 0.08).min(1.0)).clamp(0.0, 1.0);
                let s = (2.0 * std::f32::consts::PI * freq_hz * t).sin() * 0.22 * env;
                for g in [left_gain, right_gain] {
                    data.extend_from_slice(&((s * g * i16::MAX as f32) as i16).to_le_bytes());
                }
            }
            let path = std::env::temp_dir().join("mewsa-eq-tone.wav");
            if std::fs::write(&path, data).is_ok() {
                for player in ["aplay", "paplay"] {
                    if std::process::Command::new(player)
                        .arg(&path)
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false)
                    {
                        break;
                    }
                }
            }
        });
    }
}

pub const SPECTRUM_BARS: usize = 28;

/// Bắt đầu luồng sóng nhạc thật (WASAPI loopback + FFT) trên Windows.
/// Trả về vector độ cao cột 0..=1 dùng chung; Linux/lỗi thì vector rỗng
/// (giao diện vẽ cột phẳng + ghi chú, không bịa sóng giả).
pub fn start_spectrum() -> (Arc<Mutex<Vec<f32>>>, Arc<std::sync::atomic::AtomicBool>) {
    let shared = Arc::new(Mutex::new(Vec::new()));
    let paused = Arc::new(std::sync::atomic::AtomicBool::new(false));
    #[cfg(windows)]
    {
        let shared_thread = shared.clone();
        let paused_thread = paused.clone();
        std::thread::spawn(move || {
            let _ = spectrum_loop(shared_thread, paused_thread);
        });
    }
    (shared, paused)
}

#[cfg(windows)]
fn spectrum_loop(shared: Arc<Mutex<Vec<f32>>>, paused: Arc<std::sync::atomic::AtomicBool>) -> Result<(), Box<dyn std::error::Error>> {
    use rustfft::{num_complex::Complex, FftPlanner};
    use std::collections::VecDeque;

    let _ = wasapi::initialize_mta();
    let enumerator = wasapi::DeviceEnumerator::new()?;
    // Loopback: lấy thiết bị Render mặc định nhưng mở luồng Capture.
    let device = enumerator.get_default_device(wasapi::Direction::Render)?;
    let mut audio_client = device.get_iaudioclient()?;
    let format = wasapi::WaveFormat::new(32, 32, wasapi::SampleType::Float, 44100, 2, None);
    let mode = wasapi::StreamMode::PollingShared {
        autoconvert: true,
        buffer_duration_hns: 200_000, // 20 ms
    };
    audio_client.initialize_client(&format, wasapi::Direction::Capture, mode, None)?;
    let capture_client = audio_client.get_audiocaptureclient()?;
    audio_client.start_stream()?;

    let fft_size = 1024usize;
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(fft_size);
    let mut byte_queue: VecDeque<u8> = VecDeque::new();
    let mut mono: VecDeque<f32> = VecDeque::with_capacity(fft_size * 2);
    // Buffer tái dùng, không cấp phát mỗi vòng.
    let mut buffer: Vec<Complex<f32>> = vec![Complex::new(0.0, 0.0); fft_size];
    let mut bars = vec![0.0f32; SPECTRUM_BARS];
    let hann: Vec<f32> = (0..fft_size)
        .map(|i| {
            0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (fft_size - 1) as f32).cos()
        })
        .collect();
    let bin_ranges: Vec<(usize, usize)> = (0..SPECTRUM_BARS)
        .map(|i| {
            let f0 = 40.0 * (16000.0f32 / 40.0).powf(i as f32 / SPECTRUM_BARS as f32);
            let f1 = 40.0 * (16000.0f32 / 40.0).powf((i + 1) as f32 / SPECTRUM_BARS as f32);
            let bin0 = ((f0 / 44100.0) * fft_size as f32) as usize;
            let bin1 = (((f1 / 44100.0) * fft_size as f32) as usize)
                .max(bin0 + 1)
                .min(fft_size / 2);
            (bin0, bin1)
        })
        .collect();
    let mut last_fft = std::time::Instant::now();

    loop {
        if paused.load(std::sync::atomic::Ordering::SeqCst) {
            // App ẩn/không ở tab Âm thanh: ngủ, bỏ dữ liệu tồn.
            byte_queue.clear();
            mono.clear();
            std::thread::sleep(std::time::Duration::from_millis(200));
            continue;
        }
        capture_client.read_from_device_to_deque(&mut byte_queue)?;
        // Mỗi frame = 2 kênh float32 = 8 byte.
        while byte_queue.len() >= 8 {
            let mut frame = [0u8; 8];
            for b in frame.iter_mut() {
                *b = byte_queue.pop_front().unwrap();
            }
            let l = f32::from_le_bytes(frame[0..4].try_into().unwrap());
            let r = f32::from_le_bytes(frame[4..8].try_into().unwrap());
            mono.push_back((l + r) * 0.5);
            if mono.len() > fft_size {
                mono.pop_front();
            }
        }
        // FFT tối đa ~20 lần/giây là đủ mượt cho cột sóng.
        if mono.len() == fft_size && last_fft.elapsed() >= std::time::Duration::from_millis(50) {
            last_fft = std::time::Instant::now();
            for (i, s) in mono.iter().enumerate() {
                buffer[i] = Complex::new(s * hann[i], 0.0);
            }
            fft.process(&mut buffer);
            for (i, bar) in bars.iter_mut().enumerate() {
                let (bin0, bin1) = bin_ranges[i];
                let mut peak = 0.0f32;
                for bin in bin0..bin1 {
                    peak = peak.max(buffer[bin].norm() / (fft_size as f32 / 2.0));
                }
                // Thang dB -60..0 -> 0..1.
                let db = 20.0 * (peak + 1e-9).log10();
                *bar = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
            }
            if let Ok(mut guard) = shared.lock() {
                guard.clone_from(&bars);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(33));
    }
}
