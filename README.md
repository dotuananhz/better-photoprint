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
- **In** (Ctrl+P): chọn trang cần in (tất cả, trang đang xem, hoặc tự nhập như `1-3, 5`), máy in, số bản, in 2 mặt, mở Thuộc tính máy in để chọn loại giấy hoặc in không viền. App báo trước ảnh có độ phân giải thấp và phần ảnh rơi vào vùng sát mép mà máy in không in được (vùng đỏ trên bản xem trước).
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

`crates/ui` hiện mượn component cơ bản từ [shadcn-egui](https://github.com/oetiker/shadcn-egui) (MIT). App chỉ gọi qua `bpp_ui`, không gọi thẳng `shadcn_egui`, nên sau này thay bằng component tự làm chỉ cần sửa trong `crates/ui`. Dùng `ui-gallery` để so từng component khi thay.

## Chế độ demo (chụp màn hình tự động)

```powershell
$env:BPP_DEMO="C:\anh-mau"; $env:BPP_SCREENSHOT="shot.png"; $env:BPP_SCENE="main"   # main | layout | cell | print | printjob | empty
cargo run -p better-photoprint
```
