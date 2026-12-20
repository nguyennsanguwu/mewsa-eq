//! Logic lõi của MewSa EQ: preset, sinh file cấu hình Equalizer APO,
//! dò thư mục config và áp dụng an toàn (không ghi đè cấu hình cũ của người dùng).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// 10 dải tần số (Hz) của EQ.
pub const BANDS10: [u32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
/// 15 dải tần số (Hz) của EQ.
pub const BANDS15: [u32; 15] = [
    25, 40, 63, 100, 160, 250, 400, 630, 1000, 1600, 2500, 4000, 6300, 10000, 16000,
];

pub const BAND_LABELS10: [&str; 10] = [
    "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];
pub const BAND_LABELS15: [&str; 15] = [
    "25", "40", "63", "100", "160", "250", "400", "630", "1k", "1.6k", "2.5k", "4k", "6.3k",
    "10k", "16k",
];

/// Tên file cấu hình riêng của MewSa EQ trong thư mục config của Equalizer APO.
pub const OUR_FILE: &str = "mewsa-eq.txt";
/// Dòng Include được thêm vào config.txt (chỉ thêm đúng một lần).
pub const INCLUDE_LINE: &str = "Include: mewsa-eq.txt";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NightMode {
    Off,
    On,
    /// Tự bật khi Windows đang ở chế độ tối (AppsUseLightTheme = 0).
    AutoWindows,
}

impl NightMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            NightMode::Off => "off",
            NightMode::On => "on",
            NightMode::AutoWindows => "auto",
        }
    }
    pub fn from_str(s: &str) -> Self {
        match s.trim() {
            "on" => NightMode::On,
            "auto" => NightMode::AutoWindows,
            _ => NightMode::Off,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqState {
    pub gains10: [f32; 10],
    pub gains15: [f32; 15],
    /// true = đang dùng EQ 15 dải, false = 10 dải.
    pub use_15: bool,
    pub preamp: f32,
    pub enabled: bool,
    /// Nút Bass riêng (low shelf 100 Hz), -12..=+12 dB.
    pub bass: f32,
    /// Nút Treble riêng (high shelf 8 kHz), -12..=+12 dB.
    pub treble: f32,
    /// Cân bằng trái-phải: -100 (trái) .. 0 .. +100 (phải).
    pub balance: f32,
    /// Âm thanh 3D tai nghe (mở rộng stereo mid-side), 0..=100%.
    pub spatial: f32,
    pub night_mode: NightMode,
    /// Trạng thái chế độ đêm đã phân giải (AutoWindows được app cập nhật theo registry).
    pub night_active: bool,
}

impl Default for EqState {
    fn default() -> Self {
        Self {
            gains10: [0.0; 10],
            gains15: [0.0; 15],
            use_15: false,
            preamp: 0.0,
            enabled: true,
            bass: 0.0,
            treble: 0.0,
            balance: 0.0,
            spatial: 0.0,
            night_mode: NightMode::Off,
            night_active: false,
        }
    }
}

/// Nội suy gains từ một bộ dải sang bộ dải khác theo thang log tần số.
pub fn interpolate_gains(from_bands: &[u32], from_gains: &[f32], to_bands: &[u32]) -> Vec<f32> {
    to_bands
        .iter()
        .map(|&f| {
            let lf = (f as f32).ln();
            if f <= from_bands[0] {
                return from_gains[0];
            }
            if f >= *from_bands.last().unwrap() {
                return *from_gains.last().unwrap();
            }
            for i in 0..from_bands.len() - 1 {
                let (f0, f1) = (from_bands[i] as f32, from_bands[i + 1] as f32);
                if f as f32 >= f0 && f as f32 <= f1 {
                    let t = (lf - f0.ln()) / (f1.ln() - f0.ln());
                    return from_gains[i] + (from_gains[i + 1] - from_gains[i]) * t;
                }
            }
            0.0
        })
        .collect()
}

impl EqState {
    /// Gains của chế độ đang dùng.
    pub fn active_gains(&self) -> Vec<f32> {
        if self.use_15 {
            self.gains15.to_vec()
        } else {
            self.gains10.to_vec()
        }
    }

    pub fn max_gain(&self) -> f32 {
        self.active_gains()
            .into_iter()
            .fold(f32::MIN, f32::max)
            .max(0.0)
    }

    /// Hệ số mở rộng stereo k (tối đa ~0.35 ở 100%).
    pub fn spatial_k(&self) -> f32 {
        0.35 * (self.spatial.clamp(0.0, 100.0) / 100.0)
    }

    /// Preamp bù cho 3D + chế độ đêm (dB, luôn <= 0).
    pub fn compensation_db(&self) -> f32 {
        let spatial_comp = -20.0 * (1.0 + self.spatial_k()).log10();
        let night_comp = if self.night_active { -3.0 } else { 0.0 };
        spatial_comp + night_comp
    }

    /// Ước lượng đỉnh tăng tối đa: preamp + gain cao nhất + bass/treble dương.
    /// > 0 nghĩa là có nguy cơ rè/vỡ tiếng (clipping).
    pub fn peak_estimate(&self) -> f32 {
        self.preamp + self.max_gain() + self.bass.max(0.0) + self.treble.max(0.0)
    }

    /// Preamp gợi ý để tránh rè: hạ đúng bằng tổng tăng tối đa.
    pub fn suggested_preamp(&self) -> f32 {
        (-(self.max_gain() + self.bass.max(0.0) + self.treble.max(0.0))).clamp(-12.0, 0.0)
    }

    /// Chuyển chế độ 10 <-> 15 dải, nội suy gains sang bộ dải mới.
    pub fn set_use_15(&mut self, use_15: bool) {
        if use_15 == self.use_15 {
            return;
        }
        if use_15 {
            let g = interpolate_gains(&BANDS10, &self.gains10, &BANDS15);
            self.gains15.copy_from_slice(&g);
        } else {
            let g = interpolate_gains(&BANDS15, &self.gains15, &BANDS10);
            self.gains10.copy_from_slice(&g);
        }
        self.use_15 = use_15;
    }

    /// Áp preset (gains chuẩn 10 dải) vào cả hai bộ dải.
    pub fn apply_preset_gains(&mut self, gains10: [f32; 10], preamp: f32) {
        self.gains10 = gains10;
        let g = interpolate_gains(&BANDS10, &gains10, &BANDS15);
        self.gains15.copy_from_slice(&g);
        self.preamp = preamp;
        self.enabled = true;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Preset {
    pub name: &'static str,
    pub desc: &'static str,
    pub desc_en: &'static str,
    pub gains: [f32; 10],
    pub preamp: f32,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        name: "Game FPS",
        desc: "Giảm ù bass, đẩy dải giữa/cao để nghe bước chân, tiếng súng rõ hơn",
        desc_en: "Less bass rumble, boosted mids/highs for footsteps and gunfire",
        gains: [-4.0, -3.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 3.0, 2.0],
        preamp: -4.0,
    },
    Preset {
        name: "Nhạc Sakura",
        desc: "Chữ V nhẹ: bass ấm, treble sáng, nghe nhạc pop/anime rất cuốn",
        desc_en: "Gentle V shape: warm bass, bright treble for pop/anime",
        gains: [4.0, 3.5, 2.0, 0.5, -0.5, 0.0, 1.0, 2.5, 3.0, 2.5],
        preamp: -4.5,
    },
    Preset {
        name: "Phim",
        desc: "Lời thoại rõ ở dải giữa, bass vừa đủ cho cảnh hành động",
        desc_en: "Clear dialogue in the mids, enough bass for action scenes",
        gains: [3.0, 2.5, 1.0, 0.0, 1.0, 2.5, 2.0, 1.0, 0.5, 0.0],
        preamp: -3.5,
    },
    Preset {
        name: "Bass mạnh",
        desc: "Bass sâu và lực cho EDM, hip-hop (tai nghe/loa chịu được bass hãy dùng)",
        desc_en: "Deep, punchy bass for EDM and hip-hop",
        gains: [6.0, 5.5, 4.0, 2.0, 0.0, -0.5, 0.0, 1.0, 1.5, 1.0],
        preamp: -6.5,
    },
    Preset {
        name: "Giọng hát",
        desc: "Đẩy vocal lên trước, hợp ballad, acoustic, podcast",
        desc_en: "Vocals up front, great for ballads and podcasts",
        gains: [-2.0, -1.0, 0.0, 1.0, 2.5, 3.0, 2.5, 1.5, 0.5, 0.0],
        preamp: -3.5,
    },
    Preset {
        name: "Phẳng",
        desc: "Tắt mọi tăng/giảm, âm thanh gốc của Windows",
        desc_en: "No boost or cut, original Windows sound",
        gains: [0.0; 10],
        preamp: 0.0,
    },
    Preset {
        name: "Valorant/CS2",
        desc: "Cắt bass ù, đẩy mạnh 2–8 kHz nghe bước chân và tiếng nạp đạn",
        desc_en: "Cut rumble, strong 2-8 kHz boost for footsteps and reloads",
        gains: [-6.0, -5.0, -3.0, -1.0, 0.5, 1.5, 3.5, 5.0, 4.0, 2.5],
        preamp: -5.0,
    },
    Preset {
        name: "EDM",
        desc: "Bass lực, treble sáng cho nhạc điện tử và remix",
        desc_en: "Punchy bass and bright treble for electronic music",
        gains: [5.5, 5.0, 3.5, 1.5, 0.0, -0.5, 0.5, 2.0, 3.5, 3.0],
        preamp: -6.0,
    },
    Preset {
        name: "Acoustic",
        desc: "Ấm và tự nhiên cho guitar, piano, nhạc mộc",
        desc_en: "Warm and natural for guitar, piano and unplugged music",
        gains: [2.0, 2.0, 1.5, 1.0, 0.5, 0.5, 1.0, 1.5, 1.0, 0.5],
        preamp: -2.5,
    },
    Preset {
        name: "Podcast",
        desc: "Cắt trầm ù, đẩy dải giọng nói nghe lâu không mệt",
        desc_en: "Cut low rumble, boost speech range for long listening",
        gains: [-5.0, -4.0, -2.0, 0.0, 1.5, 3.0, 3.0, 2.0, 0.5, -1.0],
        preamp: -3.5,
    },
];

/// Sinh nội dung file mewsa-eq.txt theo đúng định dạng Equalizer APO.
pub fn render_config(state: &EqState) -> String {
    let mut out = String::new();
    out.push_str("# MewSa EQ - file nay duoc tao tu dong, dung sua tay\n");
    out.push_str("# Chinh bang app MewSa EQ (https://github.com/nguyennsanguwu/mewsa-eq)\n");
    if !state.enabled {
        out.push_str("# Hieu ung dang TAT (bypass)\n");
        return out;
    }

    let total_preamp = state.preamp + state.compensation_db();
    out.push_str(&format!(
        "Preamp: {:.1} dB\n",
        total_preamp.clamp(-24.0, 12.0)
    ));

    // GraphicEQ theo chế độ 10/15 dải.
    out.push_str("GraphicEQ:");
    if state.use_15 {
        for (i, (freq, gain)) in BANDS15.iter().zip(state.gains15.iter()).enumerate() {
            if i > 0 {
                out.push(';');
            }
            out.push_str(&format!(" {} {:.1}", freq, gain.clamp(-24.0, 24.0)));
        }
    } else {
        for (i, (freq, gain)) in BANDS10.iter().zip(state.gains10.iter()).enumerate() {
            if i > 0 {
                out.push(';');
            }
            out.push_str(&format!(" {} {:.1}", freq, gain.clamp(-24.0, 24.0)));
        }
    }
    out.push('\n');

    // Nút Bass/Treble riêng (shelf filter).
    if state.bass.abs() > 0.01 {
        out.push_str(&format!(
            "Filter: ON LSC Fc 100 Hz Gain {:.1} dB\n",
            state.bass.clamp(-12.0, 12.0)
        ));
    }
    if state.treble.abs() > 0.01 {
        out.push_str(&format!(
            "Filter: ON HSC Fc 8000 Hz Gain {:.1} dB\n",
            state.treble.clamp(-12.0, 12.0)
        ));
    }

    // Chế độ đêm: đường cong loudness (nâng trầm/cao nhẹ khi nghe nhỏ).
    // Đây KHÔNG phải compressor thật — Equalizer APO không có nén động học sẵn.
    if state.night_active {
        out.push_str("# Che do dem (loudness, khong phai compressor)\n");
        out.push_str("Filter: ON LSC Fc 120 Hz Gain 4.0 dB\n");
        out.push_str("Filter: ON HSC Fc 6000 Hz Gain 3.0 dB\n");
    }

    // Âm thanh 3D tai nghe: mở rộng stereo mid-side.
    let k = state.spatial_k();
    if k > 0.001 {
        out.push_str(&format!(
            "Copy: L={:.3}*L{:+.3}*R R={:+.3}*L{:.3}*R\n",
            1.0 + k,
            -k,
            -k,
            1.0 + k
        ));
    }

    // Cân bằng trái-phải: hạ kênh yếu hơn.
    let balance = state.balance.clamp(-100.0, 100.0);
    if balance.abs() > 0.5 {
        let atten = -0.24 * balance.abs(); // tối đa -24 dB ở cực
        if balance > 0.0 {
            // Nghiêng phải -> hạ kênh trái.
            out.push_str("Channel: L\n");
            out.push_str(&format!("Preamp: {atten:.1} dB\n"));
        } else {
            out.push_str("Channel: R\n");
            out.push_str(&format!("Preamp: {atten:.1} dB\n"));
        }
        out.push_str("Channel: all\n");
    }

    out
}

/// Dò thư mục config của Equalizer APO.
///
/// Thứ tự: biến môi trường MEWSA_EQ_CONFIG_DIR (để test / chỉ định tay)
/// -> registry Windows -> các đường dẫn cài đặt mặc định.
pub fn detect_config_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("MEWSA_EQ_CONFIG_DIR") {
        let p = PathBuf::from(dir);
        if p.is_dir() {
            return Some(p);
        }
    }

    #[cfg(windows)]
    {
        if let Some(p) = config_dir_from_registry() {
            return Some(p);
        }
        for base in [
            r"C:\Program Files\EqualizerAPO\config",
            r"C:\Program Files (x86)\EqualizerAPO\config",
        ] {
            let p = PathBuf::from(base);
            if p.is_dir() {
                return Some(p);
            }
        }
    }

    None
}

#[cfg(windows)]
fn config_dir_from_registry() -> Option<PathBuf> {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm.open_subkey(r"SOFTWARE\EqualizerAPO").ok()?;
    if let Ok(config_path) = key.get_value::<String, _>("ConfigPath") {
        let p = PathBuf::from(config_path);
        if p.is_dir() {
            return Some(p);
        }
    }
    if let Ok(install_path) = key.get_value::<String, _>("InstallPath") {
        let p = PathBuf::from(install_path).join("config");
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}

/// Áp dụng trạng thái EQ vào thư mục config của Equalizer APO.
///
/// - Ghi file riêng `mewsa-eq.txt` (ghi tạm rồi đổi tên để không hỏng file giữa chừng).
/// - Đảm bảo `config.txt` có dòng `Include: mewsa-eq.txt` đúng một lần;
///   lần đầu sửa config.txt sẽ sao lưu thành `config.txt.mewsa-backup`.
/// - Không xoá/ghi đè bất kỳ cấu hình nào khác của người dùng.
pub fn apply_to_dir(dir: &Path, state: &EqState) -> io::Result<()> {
    fs::create_dir_all(dir)?;

    // 1) Ghi file của mình (atomic-ish: tmp + rename).
    let our_path = dir.join(OUR_FILE);
    let tmp_path = dir.join("mewsa-eq.txt.tmp");
    fs::write(&tmp_path, render_config(state))?;
    if our_path.exists() {
        let _ = fs::remove_file(&our_path);
    }
    fs::rename(&tmp_path, &our_path)?;

    // 2) Đảm bảo config.txt include file của mình.
    let config_path = dir.join("config.txt");
    if config_path.exists() {
        let content = fs::read_to_string(&config_path)?;
        let already = content
            .lines()
            .any(|l| l.trim().eq_ignore_ascii_case(INCLUDE_LINE));
        if !already {
            let backup = dir.join("config.txt.mewsa-backup");
            if !backup.exists() {
                fs::copy(&config_path, &backup)?;
            }
            let mut new_content = content;
            if !new_content.ends_with('\n') {
                new_content.push('\n');
            }
            new_content.push_str("\n# MewSa EQ\n");
            new_content.push_str(INCLUDE_LINE);
            new_content.push('\n');
            fs::write(&config_path, new_content)?;
        }
    } else {
        fs::write(&config_path, format!("# MewSa EQ\n{INCLUDE_LINE}\n"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mewsa-eq-test-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn render_enabled_has_preamp_and_graphiceq() {
        let mut state = EqState::default();
        state.apply_preset_gains(PRESETS[1].gains, PRESETS[1].preamp);
        let text = render_config(&state);
        assert!(text.contains("Preamp: -4.5 dB"), "{text}");
        assert!(text.contains("GraphicEQ: 31 4.0; 62 3.5"), "{text}");
        assert!(text.contains("16000 2.5"), "{text}");
    }

    #[test]
    fn render_disabled_is_bypass() {
        let state = EqState {
            enabled: false,
            ..Default::default()
        };
        let text = render_config(&state);
        assert!(!text.contains("GraphicEQ"), "{text}");
        assert!(!text.contains("Preamp:"), "{text}");
    }

    #[test]
    fn render_15_bands() {
        let mut state = EqState::default();
        state.apply_preset_gains(PRESETS[1].gains, PRESETS[1].preamp);
        state.set_use_15(true);
        let text = render_config(&state);
        assert!(text.contains("GraphicEQ: 25 "), "{text}");
        assert!(text.contains("630 "), "{text}");
        assert!(text.contains("16000 2.5"), "{text}");
        assert_eq!(text.matches(';').count(), 14, "{text}");
    }

    #[test]
    fn render_bass_treble_balance_spatial_night() {
        let state = EqState {
            bass: 5.0,
            treble: -2.0,
            balance: 50.0,
            spatial: 100.0,
            night_mode: NightMode::On,
            night_active: true,
            ..Default::default()
        };
        let text = render_config(&state);
        assert!(text.contains("Filter: ON LSC Fc 100 Hz Gain 5.0 dB"), "{text}");
        assert!(text.contains("Filter: ON HSC Fc 8000 Hz Gain -2.0 dB"), "{text}");
        assert!(text.contains("Copy: L=1.350*L-0.350*R R=-0.350*L1.350*R"), "{text}");
        assert!(text.contains("Channel: L\nPreamp: -12.0 dB"), "{text}");
        assert!(text.contains("Channel: all"), "{text}");
        assert!(text.contains("LSC Fc 120 Hz Gain 4.0"), "{text}");
        // Preamp tổng = 0 - 20log10(1.35) - 3 ≈ -5.6
        assert!(text.contains("Preamp: -5.6 dB"), "{text}");
    }

    #[test]
    fn interpolate_log_frequency() {
        // Gains tăng tuyến tính theo log tần số thì nội suy phải khớp tại mọi điểm.
        let from_gains: Vec<f32> = BANDS10.iter().map(|f| (*f as f32).ln()).collect();
        let out = interpolate_gains(&BANDS10, &from_gains, &BANDS15);
        for (f, g) in BANDS15.iter().zip(out.iter()) {
            if *f >= 31 {
                assert!((g - (*f as f32).ln()).abs() < 0.01, "{f} {g}");
            }
        }
        // Ngoài khoảng thì kẹp đầu mút.
        assert_eq!(out[0], from_gains[0]);
    }

    #[test]
    fn switch_bands_roundtrip_keeps_shape() {
        let mut state = EqState::default();
        state.apply_preset_gains(PRESETS[0].gains, PRESETS[0].preamp);
        state.set_use_15(true);
        assert!(state.use_15);
        // 1000 Hz có ở cả hai bộ dải nên gain phải giữ nguyên.
        assert!((state.gains15[8] - PRESETS[0].gains[5]).abs() < 0.01);
        state.set_use_15(false);
        assert!((state.gains10[5] - PRESETS[0].gains[5]).abs() < 0.01);
    }

    #[test]
    fn peak_estimate_and_suggested_preamp() {
        let mut state = EqState::default();
        state.apply_preset_gains(PRESETS[3].gains, PRESETS[3].preamp); // Bass mạnh max +6, preamp -6.5
        assert!((state.peak_estimate() - (-0.5)).abs() < 0.01);
        state.bass = 3.0;
        assert!(state.peak_estimate() > 0.0, "phải cảnh báo rè");
        assert_eq!(state.suggested_preamp(), -9.0);
    }

    #[test]
    fn apply_creates_files_and_includes_once() {
        let dir = temp_dir("apply");
        fs::write(dir.join("config.txt"), "Include: example.txt\n").unwrap();

        let state = EqState::default();
        apply_to_dir(&dir, &state).unwrap();
        apply_to_dir(&dir, &state).unwrap();

        let config = fs::read_to_string(dir.join("config.txt")).unwrap();
        assert_eq!(config.matches(INCLUDE_LINE).count(), 1, "{config}");
        assert!(config.contains("Include: example.txt"), "giữ cấu hình cũ");
        assert!(dir.join("config.txt.mewsa-backup").exists(), "có bản sao lưu");
        assert!(dir.join(OUR_FILE).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_without_existing_config() {
        let dir = temp_dir("fresh");
        apply_to_dir(&dir, &EqState::default()).unwrap();
        let config = fs::read_to_string(dir.join("config.txt")).unwrap();
        assert!(config.contains(INCLUDE_LINE));
        let _ = fs::remove_dir_all(&dir);
    }
}
