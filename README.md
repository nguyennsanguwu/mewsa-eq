# 🌸 MewSa EQ

Giao diện **Rust** nhẹ, phong cách sakura hồng tím, để chỉnh **EQ toàn hệ thống trên Windows** cho game và nghe nhạc — lấy cảm hứng từ FxSound nhưng đi đường nhẹ hơn: app chỉ ghi cấu hình cho [Equalizer APO](https://sourceforge.net/projects/equalizerapo/), còn phần xử lý âm thanh nằm trong đường ống âm thanh của Windows nên **độ trễ rất thấp, tốn ít CPU**, chơi game không sợ trễ tiếng.

> Đóng MewSa EQ lại hiệu ứng vẫn chạy. Không driver ảo, không đổi thiết bị phát mặc định, không sợ tắt app là mất tiếng.

## Tính năng (v0.2.1)

### Âm thanh
- 🎮 **10 preset sẵn:** Game FPS, Nhạc Sakura, Phim, Bass mạnh, Giọng hát, Phẳng, Valorant/CS2, EDM, Acoustic, Podcast
- 🎚️ **EQ chuyển qua lại 10 dải / 15 dải** (15 dải: 25 Hz – 16 kHz), chuyển chế độ tự nội suy gains theo thang log tần số, kéo là áp dụng ngay, có đường cong xem trước
- 🔊 **Nút Bass/Treble riêng** (±12 dB), **cân bằng trái-phải**, **âm thanh 3D tai nghe** (mở rộng stereo mid-side, có bù preamp)
- 🌙 **Chế độ đêm** tắt / bật tay / tự theo chế độ tối của Windows — là đường cong loudness (nâng trầm/cao nhẹ + hạ preamp) để nghe nhỏ vẫn rõ; đây **không phải compressor thật** vì Equalizer APO không có nén động học sẵn
- 🎧 **Hồ sơ riêng cho loa và tai nghe**, chuyển tay hoặc tự nhận diện theo tên thiết bị mặc định của Windows
- ⚠️ **Cảnh báo rè** khi tổng tăng vượt 0 dB, nút **Tự chống rè**, nghe thử **A/B** (giữ nút nghe tiếng gốc), **hoàn tác Ctrl+Z**
- 📊 **Sóng nhạc thật** qua WASAPI loopback + FFT (chỉ Windows; hệ khác cột để phẳng, không vẽ sóng giả)
- 🔔 **Kiểm tra tai nghe:** tiếng trái / phải / trầm 60 Hz / cao 8 kHz

### Tiện ích
- 💾 **Preset riêng của bạn:** lưu, xoá, **xuất/nhập file preset** để chia sẻ
- ⌨️ **Phím tắt toàn cục:** `Ctrl+Alt+E` bật/tắt, `Ctrl+Alt+1–6` chuyển 6 preset đầu, có thông báo nhỏ khi chuyển
- 🚀 **Chạy cùng Windows**, thu nhỏ xuống **khay hệ thống** khi đóng cửa sổ
- 🎯 **Tự chuyển preset theo game/app** đang mở (gán dạng `valorant.exe=Valorant/CS2`, mặc định tắt)
- 🌐 **Tiếng Việt + English**, báo khi có **bản mới** trên GitHub
- 🗂️ **Sao lưu / khôi phục** toàn bộ cài đặt ra/vào một file text

### Giao diện
- 🎨 **5 theme màu sẵn** (Sakura hồng tím, Bầu trời, Matcha, Hoàng hôn, Tím đêm) + **tự chọn màu chính**
- 🌸 **Hoa sakura rơi nhẹ** trong nền
- ⚡ **Nhẹ máy:** sóng nhạc, hoa rơi, nền động GIF/MP4 và thông báo nhỏ đều **bật/tắt được** trong tab Cài đặt — tắt là dừng hẳn thread/vẽ lại của tính năng đó; cửa sổ ẩn xuống khay/thu nhỏ app tự tạm dừng animation
- 🖼️ **Nền tự chọn:** ảnh tĩnh png/jpg/webp, **GIF động** và **video MP4/M4V/MOV (H.264)** qua Media Foundation của Windows — lặp lại, không tiếng, tối đa ~30 fps, kéo chỉnh độ đậm nền. WebM đọc được tuỳ codec máy có sẵn
- 🛡️ **An toàn với cấu hình cũ:** app ghi file riêng `mewsa-eq.txt`, chỉ thêm một dòng `Include:` vào `config.txt` và sao lưu bản gốc thành `config.txt.mewsa-backup` trước khi sửa

## Cài đặt

1. Cài **Equalizer APO** (miễn phí) từ [trang chính thức trên SourceForge](https://sourceforge.net/projects/equalizerapo/):
   - Tải bản **x64** cho Windows 64-bit
   - Khi cài, **tick đúng loa/tai nghe** bạn đang dùng trong cửa sổ Configurator
   - **Khởi động lại máy** một lần
2. Tải `MewSaEQ-windows.zip` ở mục **Releases** (hoặc bản build mới nhất ở tab **Actions**), giải nén và chạy `mewsa-eq.exe`.
   - Windows SmartScreen có thể hỏi vì app chưa ký số: bấm **More info → Run anyway** (mã nguồn mở ngay tại repo này, bạn tự build lại được nếu muốn).
3. Chọn preset Game/Nhạc hoặc tự kéo EQ. Xong!

### Lưu ý

- Nếu đang dùng **Peace EQ**, hãy tắt EQ bên Peace để tránh chồng hai lớp EQ lên nhau.
- Cắm tai nghe/loa mới: mở **Equalizer APO Configurator**, tick thêm thiết bị đó rồi khởi động lại máy.
- App dùng WASAPI/ASIO **exclusive mode** sẽ bỏ qua hiệu ứng (đây là giới hạn của cơ chế APO, game và trình duyệt/Spotify thông thường không bị ảnh hưởng).
- Tự nhận diện loa/tai nghe dựa vào tên thiết bị mặc định (chứa headphone/headset/tai nghe…); tên lạ thì chuyển tay bằng nút Loa/Tai nghe.
- Muốn gỡ hiệu ứng hẳn: bấm nút **Đang BẬT** trong app để tắt, hoặc xoá dòng `Include: mewsa-eq.txt` trong `config.txt` của Equalizer APO.

## Tự build từ mã nguồn

Cần [Rust](https://rustup.rs/) bản stable:

```powershell
git clone https://github.com/nguyennsanguwu/mewsa-eq.git
cd mewsa-eq
cargo test
cargo build --release
# file chạy: target\release\mewsa-eq.exe
```

## Cách hoạt động

```
Game / Spotify / trình duyệt
        │  (âm thanh Windows bình thường)
        ▼
Equalizer APO  ←──  mewsa-eq.txt  ←──  MewSa EQ (Rust + egui)
        │
        ▼
Loa / tai nghe của bạn
```

MewSa EQ tự dò thư mục config của Equalizer APO qua registry Windows, ghi `Preamp:`, `GraphicEQ:`, `Filter:` (bass/treble/đêm), `Copy:` (3D) và `Channel:` (cân bằng trái-phải) vào file riêng của nó. Equalizer APO tự nạp lại cấu hình ngay khi file thay đổi, không cần khởi động lại app hay máy.

## Giấy phép

Font Patrick Hand (subset Latin + tiếng Việt) thuộc giấy phép SIL Open Font License 1.1, xem `assets/PatrickHand-OFL.txt`.

- Mã nguồn MewSa EQ: [MIT](LICENSE) — dùng, sửa, chia sẻ thoải mái.
- Equalizer APO là dự án riêng (GPLv2), không đóng gói kèm trong repo này; bạn tải từ trang chính thức của họ.
- FxSound là thương hiệu của chủ sở hữu tương ứng; dự án này không liên kết với FxSound, chỉ lấy cảm hứng về trải nghiệm preset/EQ.

Làm bởi **TINA (MewSa)** 🌸 — chúc bạn nghe nhạc cuốn, game thắng giòn!
