//! Nền video MP4/M4V/MOV (H.264) trên Windows qua Media Foundation.
//!
//! Thread nền dùng IMFSourceReader đọc stream video đầu tiên, ép output
//! RGB32 (BGRA trong bộ nhớ), chuyển sang RGBA rồi gửi qua channel cho UI
//! vẽ texture egui. Không phát tiếng, hết video thì seek về 0 lặp lại,
//! nhịp hiển thị tối đa ~30 fps, frame lớn thu nhỏ tối đa 1280px chiều ngang.
//! Trên Linux module này là stub: không hỗ trợ MP4, app không crash.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Duration;

/// Một frame RGBA sẵn sàng vẽ.
pub struct VideoFrame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Đuôi file được coi là video nền.
pub fn is_video_path(path: &str) -> bool {
    let lower = path.to_lowercase();
    [".mp4", ".m4v", ".mov", ".webm"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// Kích thước đích khi thu nhỏ: chiều ngang tối đa `max_w`, giữ tỉ lệ,
/// làm tròn về số chẵn (codec/MF thích số chẵn).
pub fn downscale_size(width: u32, height: u32, max_w: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (width, height);
    }
    if width <= max_w {
        return (width, height);
    }
    let h = ((height as u64 * max_w as u64) / width as u64) as u32;
    (max_w & !1, (h.max(2)) & !1)
}

/// Chuyển buffer BGRA (stride có thể âm = ảnh lật dọc, bottom-up) sang RGBA
/// đóng gói chặt. Trả None nếu buffer quá ngắn.
pub fn bgra_to_rgba(data: &[u8], stride: i32, width: usize, height: usize) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || stride == 0 {
        return None;
    }
    let row_bytes = width.checked_mul(4)?;
    let abs_stride = stride.unsigned_abs() as usize;
    if abs_stride < row_bytes {
        return None;
    }
    let needed = abs_stride
        .checked_mul(height - 1)?
        .checked_add(row_bytes)?;
    if data.len() < needed {
        return None;
    }
    let mut out = vec![0u8; row_bytes * height];
    for y in 0..height {
        let src_y = if stride < 0 { height - 1 - y } else { y };
        let src = &data[src_y * abs_stride..src_y * abs_stride + row_bytes];
        let dst = &mut out[y * row_bytes..(y + 1) * row_bytes];
        for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = 255;
        }
    }
    Some(out)
}

/// Thời gian chờ trước khi hiện frame có timestamp `ts_100ns` (đơn vị
/// 100 nanosecond của Media Foundation), tính từ frame đầu tiên.
/// `elapsed` là thời gian thực đã trôi qua kể từ lúc bắt đầu phát.
/// Trả None nếu đã trễ quá 500ms (nên reset mốc thời gian thay vì chờ).
pub fn frame_wait(ts_100ns: i64, first_ts_100ns: i64, elapsed: Duration) -> Option<Duration> {
    let rel_ms = (ts_100ns - first_ts_100ns).max(0) / 10_000;
    let target = Duration::from_millis(rel_ms as u64);
    if elapsed > target + Duration::from_millis(500) {
        return None;
    }
    Some(target.saturating_sub(elapsed))
}

/// Tay cầm video nền đang chạy. Drop = dừng thread sạch.
pub struct VideoBg {
    rx: Receiver<VideoFrame>,
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl VideoBg {
    /// Bắt đầu đọc video ở thread nền. Trả None trên nền tảng không hỗ trợ.
    pub fn start(path: &str) -> Option<Self> {
        #[cfg(windows)]
        {
            let (tx, rx) = std::sync::mpsc::sync_channel::<VideoFrame>(2);
            let stop = Arc::new(AtomicBool::new(false));
            let paused = Arc::new(AtomicBool::new(false));
            let stop_thread = Arc::clone(&stop);
            let paused_thread = Arc::clone(&paused);
            let path = path.to_owned();
            let handle = std::thread::spawn(move || {
                windows_impl::run(&path, tx, stop_thread, paused_thread);
            });
            Some(Self {
                rx,
                stop,
                paused,
                handle: Some(handle),
            })
        }
        #[cfg(not(windows))]
        {
            let _ = path;
            None
        }
    }

    /// Tạm dừng đọc video khi cửa sổ ẩn/thu nhỏ để tiết kiệm CPU.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
    }

    /// Lấy frame mới nhất đang chờ (bỏ frame cũ nếu UI vẽ chậm).
    pub fn latest_frame(&self) -> Option<VideoFrame> {
        let mut latest = None;
        while let Ok(frame) = self.rx.try_recv() {
            latest = Some(frame);
        }
        latest
    }
}

impl Drop for VideoBg {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(windows)]
mod windows_impl {
    use super::{bgra_to_rgba, downscale_size, frame_wait, VideoFrame};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::SyncSender;
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use windows::core::PCWSTR;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    use windows::Win32::System::Variant::VT_I8;

    const MAX_WIDTH: u32 = 1280;
    const MIN_FRAME_INTERVAL: Duration = Duration::from_millis(33);

    pub fn run(path: &str, tx: SyncSender<VideoFrame>, stop: Arc<AtomicBool>, paused: Arc<AtomicBool>) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            if MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET).is_ok() {
                let _ = play(path, &tx, &stop, &paused);
                let _ = MFShutdown();
            }
            CoUninitialize();
        }
    }

    unsafe fn play(
        path: &str,
        tx: &SyncSender<VideoFrame>,
        stop: &AtomicBool,
        paused: &AtomicBool,
    ) -> windows::core::Result<()> {
        // Bật video processing để MF tự chuyển màu/resize sang RGB32,
        // tắt DXVA cho ổn định khi lock buffer CPU.
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 2)?;
        let attrs = attrs.expect("MFCreateAttributes trả attributes");
        attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
        attrs.SetUINT32(&MF_SOURCE_READER_DISABLE_DXVA, 1)?;

        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let reader = MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()), &attrs)?;

        let first_video = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        reader.SetStreamSelection(first_video, true)?;

        // Kích thước gốc -> kích thước đích thu nhỏ.
        let native = reader.GetNativeMediaType(first_video, 0)?;
        let packed = native.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
        let (src_w, src_h) = ((packed >> 32) as u32, (packed & 0xffff_ffff) as u32);
        let (mut width, mut height) = downscale_size(src_w, src_h, MAX_WIDTH);
        if width == 0 || height == 0 {
            return Ok(());
        }

        let media_type = MFCreateMediaType()?;
        media_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        media_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
        media_type.SetUINT64(
            &MF_MT_FRAME_SIZE,
            ((width as u64) << 32) | height as u64,
        )?;
        reader.SetCurrentMediaType(first_video, None, &media_type)?;

        let mut stride = read_stride(&reader, first_video, width);
        let mut first_ts: Option<i64> = None;
        let mut start = Instant::now();
        let mut last_sent = Instant::now() - MIN_FRAME_INTERVAL;

        while !stop.load(Ordering::SeqCst) {
            if paused.load(Ordering::SeqCst) {
                // Cửa sổ ẩn: ngủ, không đọc/giải mã; resume thì reset nhịp.
                std::thread::sleep(Duration::from_millis(150));
                first_ts = None;
                start = Instant::now();
                continue;
            }
            let mut flags: u32 = 0;
            let mut timestamp: i64 = 0;
            let mut sample: Option<IMFSample> = None;
            reader.ReadSample(
                first_video,
                0,
                None,
                Some(&mut flags),
                Some(&mut timestamp),
                Some(&mut sample),
            )?;

            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                if let Ok(current) = reader.GetCurrentMediaType(first_video) {
                    let packed = current.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
                    let (w, h) = ((packed >> 32) as u32, (packed & 0xffff_ffff) as u32);
                    if w > 0 && h > 0 {
                        width = w;
                        height = h;
                    }
                }
                stride = read_stride(&reader, first_video, width);
            }

            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                // Hết video: seek về 0 lặp lại.
                let mut pos = PROPVARIANT::default();
                (*pos.Anonymous.Anonymous).vt = VT_I8;
                (*pos.Anonymous.Anonymous).Anonymous.hVal = 0;
                reader.SetCurrentPosition(std::ptr::null(), &pos)?;
                first_ts = None;
                start = Instant::now();
                continue;
            }

            let Some(sample) = sample else {
                continue;
            };

            // Nhịp phát theo timestamp gốc, tối đa ~30 fps.
            let first = *first_ts.get_or_insert(timestamp);
            match frame_wait(timestamp, first, start.elapsed()) {
                Some(wait) => {
                    if !sleep_interruptible(wait, stop) {
                        break;
                    }
                }
                None => {
                    // Trễ quá xa: reset mốc, phát tiếp từ frame này.
                    first_ts = Some(timestamp);
                    start = Instant::now();
                }
            }
            if last_sent.elapsed() < MIN_FRAME_INTERVAL {
                continue;
            }

            let buffer = sample.ConvertToContiguousBuffer()?;
            let mut ptr: *mut u8 = std::ptr::null_mut();
            let mut len: u32 = 0;
            buffer.Lock(&mut ptr, None, Some(&mut len))?;
            let data = std::slice::from_raw_parts(ptr, len as usize);
            let rgba = bgra_to_rgba(data, stride, width as usize, height as usize);
            let _ = buffer.Unlock();

            if let Some(rgba) = rgba {
                let frame = VideoFrame {
                    width: width as usize,
                    height: height as usize,
                    rgba,
                };
                // UI vẽ chậm thì bỏ frame, không chặn thread đọc.
                let _ = tx.try_send(frame);
                last_sent = Instant::now();
            }
        }
        Ok(())
    }

    unsafe fn read_stride(reader: &IMFSourceReader, stream: u32, width: u32) -> i32 {
        if let Ok(current) = reader.GetCurrentMediaType(stream) {
            if let Ok(s) = current.GetUINT32(&MF_MT_DEFAULT_STRIDE) {
                let s = s as i32;
                if s != 0 {
                    return s;
                }
            }
        }
        (width * 4) as i32
    }

    /// Ngủ theo lát 5ms để phản ứng nhanh khi bị dừng. False = đã bị dừng.
    fn sleep_interruptible(total: Duration, stop: &AtomicBool) -> bool {
        let deadline = Instant::now() + total;
        loop {
            if stop.load(Ordering::SeqCst) {
                return false;
            }
            let now = Instant::now();
            if now >= deadline {
                return true;
            }
            std::thread::sleep((deadline - now).min(Duration::from_millis(5)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bgra_to_rgba_stride_duong() {
        // 2x2, stride 12 (thừa 4 byte padding mỗi hàng)
        let data: Vec<u8> = vec![
            10, 20, 30, 0, 40, 50, 60, 0, 99, 99, 99, 99, // hàng 0
            70, 80, 90, 0, 100, 110, 120, 0, 99, 99, 99, 99, // hàng 1
        ];
        let out = bgra_to_rgba(&data, 12, 2, 2).unwrap();
        assert_eq!(
            out,
            vec![30, 20, 10, 255, 60, 50, 40, 255, 90, 80, 70, 255, 120, 110, 100, 255]
        );
    }

    #[test]
    fn bgra_to_rgba_stride_am_lat_doc() {
        // stride âm: hàng đầu trong buffer là hàng dưới của ảnh
        let data: Vec<u8> = vec![1, 2, 3, 0, 4, 5, 6, 0];
        let out = bgra_to_rgba(&data, -4, 1, 2).unwrap();
        assert_eq!(out, vec![6, 5, 4, 255, 3, 2, 1, 255]);
    }

    #[test]
    fn bgra_to_rgba_buffer_ngan() {
        assert!(bgra_to_rgba(&[0u8; 4], 8, 2, 2).is_none());
        assert!(bgra_to_rgba(&[0u8; 64], 4, 2, 2).is_none());
    }

    #[test]
    fn downscale_giu_ti_le_so_chan() {
        assert_eq!(downscale_size(1920, 1080, 1280), (1280, 720));
        assert_eq!(downscale_size(800, 600, 1280), (800, 600));
        assert_eq!(downscale_size(2560, 1079, 1280), (1280, 538));
        assert_eq!(downscale_size(0, 0, 1280), (0, 0));
    }

    #[test]
    fn frame_wait_theo_timestamp() {
        // frame ở 1 giây, đã trôi 0.9 giây -> chờ 100ms
        assert_eq!(
            frame_wait(10_000_000, 0, Duration::from_millis(900)),
            Some(Duration::from_millis(100))
        );
        // đã qua mốc -> không chờ
        assert_eq!(
            frame_wait(10_000_000, 0, Duration::from_millis(1100)),
            Some(Duration::ZERO)
        );
        // trễ quá 500ms -> reset mốc
        assert_eq!(frame_wait(10_000_000, 0, Duration::from_millis(2000)), None);
        // timestamp đầu không phải 0
        assert_eq!(
            frame_wait(15_000_000, 5_000_000, Duration::ZERO),
            Some(Duration::from_millis(1000))
        );
    }

    #[test]
    fn nhan_dien_duoi_video() {
        assert!(is_video_path("C:\\video\\nen.MP4"));
        assert!(is_video_path("nen.mov"));
        assert!(!is_video_path("nen.gif"));
        assert!(!is_video_path("nen.png"));
    }
}
