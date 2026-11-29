# Better PhotoPrint

App Windows viết bằng Rust để xếp nhiều ảnh lên một tờ giấy (ví dụ 2 ảnh A5 trên một tờ A4) và in đúng kích thước thật, việc mà hộp thoại in ảnh của Windows 11 không làm được.

## Chạy thử

Cần Rust bản ổn định (1.95 trở lên) và bộ build MSVC (Visual Studio Build Tools, mục "Desktop development with C++").

```powershell
cargo run --release -p better-photoprint   # app chính
cargo run -p ui-gallery                    # trưng bày các component giao diện
cargo test --workspace                     # test
```

File chạy nằm ở `target\release\better-photoprint.exe`, không cần cài thêm gì.

## Cách dùng

- Mở app là có sẵn tờ A4 dọc chia 2 hàng (2 ảnh A5). Đổi khổ giấy, Dọc/Ngang, lề và khoảng cách trên thanh công cụ.
- **Chia ô** mở bảng bố cục (1 ô, 2 cột, 2 hàng, 1+2, 2×2, 3×3…) hoặc tự nhập số hàng × cột.
- Kéo ảnh (hoặc cả thư mục) từ Explorer thả vào bất kỳ đâu trong app, hoặc bấm **Thêm ảnh** (Ctrl+O). Bấm đúp một ảnh để đặt vào ô trống kế tiếp. Kéo ảnh từ cột phải vào ô; kéo ô này sang ô khác để đổi chỗ.
- Bấm vào một ô để hiện thanh công cụ của ô: Xoay trái/phải (Shift+R / R), Vừa ô, Lấp đầy, Kéo giãn, Thu nhỏ/Phóng to (hoặc cuộn chuột), Bỏ ảnh. Ở chế độ Lấp đầy, kéo trong ô để chọn phần ảnh hiện ra. Delete để bỏ ảnh khỏi ô.
- **In** (Ctrl+P): chọn trang cần in (tất cả, trang đang xem, hoặc tự nhập như `1-3, 5`), máy in, số bản, in màu hoặc đen trắng, in 2 mặt, và nút Cài đặt khác (thuộc tính máy in) để chọn loại giấy hoặc in không viền. App báo trước ảnh có độ phân giải thấp và phần ảnh rơi vào vùng sát mép mà máy in không in được (vùng đỏ trên bản xem trước).
- Bấm vào ảnh trong danh sách để chọn (Shift+bấm để chọn một dãy), rồi bấm **Xoá** hoặc phím Delete để xoá nhiều ảnh cùng lúc.
- Ctrl+Z / Ctrl+Y để hoàn tác / làm lại.
- Nếu app bị đứng, file `%TEMP%\better-photoprint\treo.log` ghi lại app đang kẹt ở bước nào.

## Cấu trúc

| Thư mục | Nội dung |
| --- | --- |
| `crates/core` | Khổ giấy, bố cục ô, cách đặt ảnh vào ô (xoay, Fit/Fill, căn, phóng), tài liệu nhiều trang. Mọi số đo tính bằng mm, dùng chung cho xem trước và in. |
| `crates/imaging` | Đọc ảnh (JPEG, PNG, WebP, BMP, TIFF, GIF), xoay theo EXIF, tạo thumbnail, cắt và dựng ảnh ở độ phân giải máy in. |
| `crates/print-win` | In qua Win32 GDI: liệt kê máy in, DEVMODE, vùng in được, StretchDIBits. Trên Linux/macOS là máy in giả lập ghi ra PNG để thử. |
| `crates/ui` | Bộ giao diện riêng của app (theme, nút, icon, thẻ ảnh, ô bố cục…). |
| `apps/photoprint` | App chính. |
| `apps/ui-gallery` | App trưng bày component của `crates/ui`. |

## Về bộ giao diện

Toàn bộ giao diện nằm trong `crates/ui`, tự viết trên egui, không dùng thư viện component của ai khác (cách tổ chức giống SolidCraft):

- `theme.rs`: bảng màu sáng/tối, bo góc, cỡ chữ, áp vào egui. Component nào cũng lấy màu từ đây.
- `fonts.rs`: font Inter (đủ dấu tiếng Việt).
- `icons/`: icon là file SVG nhúng vào chương trình, đọc bằng bộ đọc SVG tự viết và vẽ bằng tiny-skia đúng kích thước điểm ảnh, mỗi icon chỉ vẽ một lần. Muốn thêm icon: chép file SVG vào `crates/ui/assets/icons/` và thêm một dòng trong `icons/mod.rs`.
- `button.rs`, `controls.rs` (Switch, Slider, Separator, Badge, Card, tooltip), `overlays.rs` (Select, Popover, Dialog), `tabs.rs`, `widgets.rs` (thẻ ảnh, ô bố cục, nút cửa sổ…).

`cargo run -p ui-gallery` mở trang trưng bày mọi component.

Tài nguyên bên ngoài (chỉ là dữ liệu, không phải mã): icon [Lucide](https://lucide.dev) (giấy phép ISC, `crates/ui/assets/icons/LICENSE-LUCIDE.txt`) và font [Inter](https://rsms.me/inter/) (SIL OFL 1.1, `crates/ui/assets/fonts/LICENSE-INTER.txt`).

## Phát hành

Đẩy code lên `main` thì GitHub Actions chạy test và clippy trên Windows (`.github/workflows/ci.yml`).

Để ra bản mới, tạo tag rồi đẩy lên:

```powershell
git tag v0.2.0
git push origin v0.2.0
```

Workflow `release.yml` build bản Windows với phiên bản lấy từ tag, nén thành `BetterPhotoPrint-v0.2.0-windows-x64.zip` và tạo GitHub Release. Nút ⓘ ở góc trái dưới app mở thông tin ứng dụng và kiểm tra bản mới trên trang Releases.

## Bản quyền

© Kahald Team. Người duy trì: Do Tuan Anh.

Mã nguồn mở theo giấy phép [PolyForm Noncommercial 1.0.0](LICENSE.md): ai cũng được xem, dùng, sửa và chia sẻ lại miễn phí cho mục đích **phi thương mại** (cá nhân, học tập, nghiên cứu, tổ chức từ thiện, trường học, cơ quan nhà nước…). **Không được** dùng phần mềm hay mã nguồn này để kinh doanh hoặc kiếm lợi nhuận. Muốn dùng thương mại, hãy liên hệ người duy trì.

## Chế độ demo (chụp màn hình tự động)

```powershell
$env:BPP_DEMO="C:\anh-mau"; $env:BPP_SCREENSHOT="shot.png"; $env:BPP_SCENE="main"   # main | layout | cell | print | printjob | select | about | toast | stress | empty
cargo run -p better-photoprint
```
