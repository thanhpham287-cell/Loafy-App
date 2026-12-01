# Loafy

**Loafy** là ứng dụng quản lý học tập, tập trung và ôn luyện dành cho macOS, Windows và Linux, được viết lại hoàn toàn bằng **100% Pure Rust** (`edition = "2021"`, tương thích từ `rustc 1.81.0+`). Ứng dụng thay thế kiến trúc Electron/WebView nặng nề bằng giao diện đồ họa gốc siêu nhẹ (`eframe` + `glow`), khởi động tức thì, tiêu thụ cực ít RAM/CPU và giữ nguyên **100% tương thích ngược** với thư mục dữ liệu `CorgiStudy/` hiện có.

---

## 1. Chiến lược tối ưu RAM, CPU & Dung lượng Binary

Loafy được thiết kế xoay quanh kỷ luật tiết kiệm tài nguyên nghiêm ngặt:

- **Backend đồ họa `glow` siêu gọn**: Sử dụng `eframe 0.29` với `default-features = false, features = ["glow"]` (OpenGL gốc trên macOS), loại bỏ hoàn toàn các thư viện cồng kềnh như `wgpu`, `resvg`/`usvg`, `font-kit` hay `syntect`.
- **Font Subsetting nhúng trực tiếp (~160 KB tổng cộng)**: Tắt `default_fonts` của `egui` và chỉ nhúng 3 bộ font đã cắt gọn bằng `hb-subset` trong `assets/fonts/`:
  - `Inter-Vietnamese.ttf` (~53 KB) — đầy đủ toàn bộ dấu tiếng Việt tổ hợp (`U+1EA0–U+1EF9`, `Đ/đ`, `Ă/ă`, `Ơ/ơ`, `Ư/ư`).
  - `JetBrainsMono-Vietnamese.ttf` (~84 KB) — hiển thị code & công thức sắc nét.
  - `corgi-icons.ttf` (~22 KB) — bộ icon vector tối giản, sắc nét ở mọi độ phân giải Retina.
- **Streaming Audio & Procedural Ambient (`corgi-audio`, crate nền)**:
  - Giải mã luồng âm thanh (`rodio` + `symphonia`), bộ đệm stream LRU trong `Cache/audio/` và 4 kênh âm thanh nền tổng hợp thủ tục (*Mưa, Quán cà phê, Lò sưởi, Rừng cây*). Hiện crate này nằm ở tầng thư viện và chưa gắn vào giao diện 9 màn hình phát hành hiện tại.
- **Event-driven 1Hz Repaint (0% CPU khi nhàn rỗi)**: Giao diện chỉ vẽ lại khi có tương tác chuột/bàn phím; chỉ gọi `request_repaint_after(1s)` khi đồng hồ Pomodoro đang đếm hoặc nhạc đang phát.
- **Zero-Clone UI Caching & Lazy Markdown**:
  - Bộ đếm phiên bản `WorkspaceRevisions` giúp các màn hình Eisenhower, Flashcards, Bảng điểm và Ghi chú chỉ tính toán lại chỉ mục khi dữ liệu thực sự thay đổi (không clone danh sách mỗi frame).
  - Nội dung `.md` chỉ được nạp khi mở ghi chú và tự động giải phóng bộ đệm (`clear` + `shrink_to_fit`) khi chuyển tab hoặc đóng file.
- **Cấu hình biên dịch `[profile.release]` tối đa hóa thu gọn binary**:
  ```toml
  [profile.release]
  opt-level = "z"
  lto = "fat"
  codegen-units = 1
  panic = "abort"
  strip = "symbols"
  ```

---

## 2. Tính năng trên giao diện (9 màn hình)

- **Tổng quan (Dashboard) & Thêm việc nhanh (`Cmd+K`)**: Lời chào theo khung giờ Việt Nam, thẻ thống kê KPI trong ngày, danh sách việc ưu tiên kèm nút bắt đầu phiên tập trung `▶`, thẻ nhắc ôn tập đến hạn, bảng **Giấy nhớ nhanh** có thể thu gọn và nút **Ẩn/Hiện thanh bên**.
- **Việc ưu tiên (Ma trận Eisenhower) & Tập trung (Pomodoro)**:
  - Phân loại công việc trực quan vào 4 nhóm **Làm ngay (Q1) · Lên lịch (Q2) · Nhờ hỗ trợ (Q3) · Để sau (Q4)** bằng kéo-thả tay nắm, menu chuột hoặc phím tắt `1..4`.
  - **Tự động phát hiện khẩn cấp (Auto-Urgency)**: Cảnh báo các công việc Q2 sắp đến hạn trong vòng 48 giờ hoặc quá hạn để đẩy lên Q1 chỉ với 1 cú nhấp.
  - Gắn trực tiếp phiên tập trung 25/5/15 phút với từng đầu việc, hiển thị trạng thái phiên rõ ràng và thống kê biểu đồ 7 ngày tập trung.
- **Ghi chú (Nhật ký & Ghi chú theo môn)**:
  - Lịch mini đánh dấu ngày có ghi chú, danh sách ảo hóa (`show_rows`), tự động lưu bản nháp an toàn khi gõ hoặc đóng ứng dụng.
  - Ba chế độ **Soạn / Chia đôi / Xem trước Markdown** (`pulldown-cmark`), lưu nguyên tử (`Cmd+S`), gập/mở cột lịch.
  - Tính năng **"Tạo thẻ từ ghi chú"** ngay từ đoạn văn bản đang chọn trong trình soạn thảo.
- **Ôn thẻ Lặp lại Ngắt quãng (SM-2 & FSRS)**:
  - Hỗ trợ chuyển đổi giữa **SM-2** và **FSRS** trong phần Chi tiết, lọc theo Môn học / Bộ thẻ, và Kho thẻ ảo hóa với các thao tác Sửa / Đặt lại / Xóa.
  - Hiển thị ngày ôn lại kế tiếp cho 4 mức đánh giá `Quên / Khó / Tốt / Dễ` (hỗ trợ phím `Space` để lật thẻ và `1..4` để chấm mức độ nhớ).
- **Quản lý Môn học & Thư viện Tài liệu (Subjects & Files)**:
  - Khi tạo môn học mới, hệ thống tự động sinh slug tiếng Việt chuẩn và khởi tạo **7 thư mục con tiêu chuẩn** trong `Library/<slug>/`.
  - Hỗ trợ kéo-thả hoặc nhập đường dẫn tệp vào thư viện (sao chép vào `Library/` hoặc giữ liên kết ngoài), lọc theo trạng thái đọc, mở trực tiếp hoặc hiện trong Finder, và chuyển an toàn vào `Trash/`.
- **Trang trường (School Portal)**: Lưu trữ, kiểm tra hợp lệ và mở nhanh các liên kết cổng sinh viên, lịch học, xem điểm, hệ thống học trực tuyến trên trình duyệt mặc định.
- **Cài đặt & Sao lưu/Khôi phục**: Đổi giao diện Sáng / Tối / Giao diện tự đổi (18:00 – 06:00), chỉnh cỡ chữ, thời lượng tập trung, đổi thư mục dữ liệu bền vững và sao lưu/khôi phục `.zip` an toàn (staging + rollback).

> **Lưu ý về phạm vi**: Các mô-đun *Thời khóa biểu*, *Bảng điểm/GPA* (trong `corgi-core`) và *Trình phát Lo-fi* (`corgi-audio`) hiện tồn tại ở tầng thư viện lõi để tương thích dữ liệu `CorgiStudy/`, chưa được bật thành màn hình trên giao diện phát hành hiện tại.

---

## 3. Cấu trúc lưu trữ một thư mục duy nhất (`/Users/thanhpc/CorgiStudy/`)

Mọi dữ liệu người dùng nằm gọn trong một thư mục gốc duy nhất (mặc định `~/CorgiStudy` tức `/Users/thanhpc/CorgiStudy/`, có thể đổi trong phần Cài đặt):

```text
/Users/thanhpc/CorgiStudy/
├── AppData/
│   ├── subjects.json       # Danh sách môn học & học kỳ
│   ├── tasks.json          # Công việc Eisenhower Q1–Q4 & tiến độ Pomodoro
│   ├── notes-index.json    # Chỉ mục metadata ghi chú (nội dung .md nạp lười)
│   ├── sticky-notes.json   # Ghi chú dán nhanh trên Dashboard
│   ├── files.json          # Chỉ mục tài liệu học tập & trạng thái đọc
│   ├── flashcards.json     # Thẻ ghi nhớ (hỗ trợ cả SM-2 & trạng thái FSRS)
│   ├── grades.json         # Bảng điểm theo học kỳ & cấu hình tín chỉ
│   ├── timetable.json      # Thời khóa biểu trong tuần
│   ├── pomodoro.json       # Lịch sử & tổng số phút tập trung Pomodoro
│   └── settings.json       # Giao diện, cỡ chữ, thuật toán SRS, preset âm thanh
├── Notes/
│   ├── Daily/              # Ghi chú hàng ngày (YYYY-MM-DD.md)
│   └── Subject_Notes/      # Ghi chú chuyên sâu theo từng môn học (*.md)
├── Library/
│   └── <subject-slug>/     # 7 thư mục con tự động tạo cho mỗi môn:
│       ├── 01_Tai_lieu/
│       ├── 02_Bai_tap/
│       ├── 03_De_thi/
│       ├── 04_Hinh_anh/
│       ├── 05_Media/
│       ├── 06_Ghi_chu/
│       └── 99_Khac/
├── Trash/                  # Thùng rác nội bộ an toàn khi xóa ghi chú / tài liệu
├── Backups/                # Các bản sao lưu nén Deflate (CorgiBackup_*.zip)
└── Cache/
    └── audio/              # Bộ đệm nhạc stream giới hạn LRU (không đưa vào file backup)
```

- **An toàn dữ liệu tuyệt đối**: Mọi thao tác lưu JSON và Markdown đều ghi qua tệp tạm cùng thư mục rồi `rename` nguyên tử (atomic write), đồng thời bảo toàn 100% các trường JSON mở rộng/tương lai nhờ `#[serde(flatten)]`.

---

## 4. Kiến trúc Workspace

Dự án được chia thành 4 crate độc lập trong `crates/`:

| Crate | Vai trò |
| :--- | :--- |
| `crates/corgi-core` | Mô hình dữ liệu `serde`, quản lý `Workspace` nguyên tử, logic Eisenhower, thuật toán SM-2 & FSRS, tính GPA và sao lưu/khôi phục `.zip` (chống ZipSlip). |
| `crates/corgi-ui` | Hệ thống thiết kế `egui` tùy biến (Warm Paper & Matcha / Midnight Café), bộ font tiếng Việt subset nhúng sẵn và các widget tái sử dụng. |
| `crates/corgi-audio` | Crate nền phát nhạc & âm thanh môi trường 4 kênh (`rodio`/`symphonia`), LRU audio cache (đã tách khỏi workspace build qua `exclude` trong `Cargo.toml` để giảm dung lượng & thời gian biên dịch; bật lại bằng cách đưa vào `members`). |
| `crates/corgi-app` | Ứng dụng desktop `eframe` (`glow`) kết nối toàn bộ trạng thái, thanh công cụ Topbar, Sidebar, Thêm việc và 9 màn hình chức năng. |

---

## 5. Hướng dẫn chạy & phát triển cục bộ (Local Development)

Yêu cầu: **macOS** và **Rust `1.81.0` trở lên** (`cargo`, `rustc`, `clippy`).

```bash
# Di chuyển vào thư mục dự án Rust
cd "/Users/thanhpc/app học tập/corgi-study-rust"

# 1. Chạy toàn bộ bộ kiểm thử đơn vị & kiểm thử tích hợp E2E
cargo test --workspace

# 2. Kiểm tra chất lượng mã nguồn với Clippy (không cho phép bất kỳ cảnh báo nào)
cargo clippy --workspace --all-targets -- -D warnings

# 3. Chạy trực tiếp ứng dụng ở chế độ tối ưu hóa Release
cargo run --release -p corgi-app
```

> **Lưu ý**: Trong quá trình phát triển cục bộ, chỉ chạy trực tiếp bằng `cargo run --release -p corgi-app` (hoặc binary `target/release/corgi-app`), **không** đóng gói `.app` thủ công trong workspace để giữ thư mục mã nguồn luôn gọn sạch.

### Giữ thư mục build gọn

- Workspace đã cấu hình `[profile.dev]` với `debug = "line-tables-only"` và `[profile.dev.package."*"] debug = false` trong `Cargo.toml` để hạn chế phình `target/debug/` khi chạy test/clippy.
- Sau khi phát triển hoặc chạy test xong, có thể xóa riêng artifact debug mà vẫn giữ lại bản chạy `target/release/corgi-app` bằng lệnh:
  ```bash
  cargo clean --profile dev
  ```

---

## 6. Đóng gói đa nền tảng (macOS, Linux, Windows) qua GitHub Actions

Việc biên dịch và đóng gói bộ cài đặt cho cả 3 hệ điều hành được tự động hóa hoàn toàn trên **GitHub Actions** tại [`.github/workflows/release.yml`](.github/workflows/release.yml):

1. **Tự động kiểm thử CI (`ci` job)**: Kích hoạt trên mọi `push` vào nhánh `main` và mọi `pull_request`, thực thi `cargo test --workspace` và `cargo clippy --workspace --all-targets -- -D warnings`.
2. **Đóng gói & Phát hành đa nền tảng (`build-macos`, `build-linux`, `build-windows` → `publish-release`)**:
   - **macOS (Apple Silicon và Intel)**: `Loafy-macOS-universal.dmg` (bộ cài kéo-thả vào `/Applications`, ký ad-hoc) và `Loafy-macOS-universal.zip` kèm `.sha256`.
   - **Linux (`ubuntu-latest`)**: `Loafy_<version>_amd64.deb` (`/usr/bin/corgistudy` + `.desktop` launcher) và `Loafy-Linux-x86_64.tar.gz` kèm `.sha256`.
   - **Windows (`windows-latest`)**: `Loafy-Windows-x86_64-Setup.exe` (bộ cài Inno Setup chuẩn GUI không cần quyền Admin) và `Loafy-Windows-x86_64.zip` kèm `.sha256`.
   - **Phát hành theo phiên bản (Tag)**: cập nhật phiên bản trong `crates/corgi-app/Cargo.toml` rồi tạo tag tương ứng.
     ```bash
     git tag v1.1.1
     git push origin v1.1.1
     ```
   - **Chạy thủ công (`workflow_dispatch`)**: Mở tab **Actions → CI & Multi-Platform Release → Run workflow** trên GitHub để tải trực tiếp gói cài đặt từ mục **Artifacts**.
