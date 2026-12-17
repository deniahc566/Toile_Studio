# Toile so với CLO3D: danh sách để hoàn thiện (2026-12-17)

Nguồn: trang tính năng và hướng dẫn của CLO (support.clo3d.com, clo3d.com/clo/features, bản 2024–2026), đối chiếu với code và các ticket của Toile. Phần nào của CLO mà nguồn tìm được không nói rõ thì ghi "theo hiểu biết chung", cần kiểm lại trong phần mềm.

Ký hiệu: **Có** = Toile đã có · **Đang** = agent đang làm · **Chờ** = đã có ticket, đang xếp hàng · **Thiếu** = chưa có ticket.

## 1. Rập 2D

| Tính năng | CLO | Toile |
|---|---|---|
| Vẽ chi tiết: đoạn thẳng, đường cong, sửa điểm và tay nắm, chèn và xoá điểm, độ dài đoạn | Có | **Có** (03, 05) |
| Đường chừa may, góc đường chừa may theo từng đoạn | Có (nhiều kiểu góc) | **Có** (07); kiểu góc (vuông, vát, gập) **Thiếu** |
| Đường nội vi, dấu bấm, canh sợi | Có | **Có** (08); kiểu dấu bấm (chữ T, V, khía) **Thiếu** |
| Chi tiết đối xứng, đường xếp đôi, sửa đối xứng liên kết | Có (Symmetric Pattern with linked editing) | **Có** một phần: xếp đôi (09, 36). Bản sao đối xứng liên kết giữa hai chi tiết **Thiếu** |
| Huỷ, xoá điểm cuối khi vẽ bằng tay | — | **Đang** (43) |
| Pen, pen gốc, pen chia đoạn, pen có độ bung | Có (Dart, Segment Dart, Dart with Fullness) | **Chờ** (47) |
| Ly (dao, hộp), xếp nếp | Có (Pleats, Fold Pleats) | **Chờ** (47) |
| Nhân bản, xoay, lật, di chuyển chi tiết bằng số | Có | **Thiếu** (chưa có lệnh Duplicate / Rotate / Mirror chi tiết) |
| Trace, offset, cắt/ghép chi tiết (Slice, Merge, Fill, Trim) | Có (Trace 2026: Fill, Trim, Slice) | **Thiếu** |
| Bo góc (fillet), nối đường, kéo dài/cắt (Extend/Trim), căn điểm (Align Points) | Có | **Thiếu** |
| Slash & spread (xoay pen, mở rập) | Có | **Thiếu** |
| Đo trên rập: khoảng cách, độ dài đường cong, đo dọc cạnh | Có | **Thiếu** (chỉ có độ dài đoạn) |
| Nhảy size: bước nhảy theo điểm, bảng size, xem chồng | Có (Grading, 2D Grading Review) | **Chờ** (49) |
| Nhập/xuất DXF-AAMA, DXF-ASTM (kèm file .RUL nhảy size) | Có (khuyên dùng ASTM) | **Chờ** (48) |
| Thư viện rập cơ bản (block), cấu hình mô-đun (Modular) | Có | **Thiếu** |

## 2. May

| Tính năng | CLO | Toile |
|---|---|---|
| May cạnh với cạnh, may M:N, may tự do theo điểm | Có | **Có** (10, 16, 31; M:N, độ dài khác nhau) |
| May hai nửa đối xứng của chi tiết xếp đôi | Có | **Có** (36) |
| Kiểu đường may: góc gập (folding angle), may lật (turned seam) | Có | **Thiếu** |
| Ghim (tack), may điểm, ghim tạm | Có | **Thiếu** |
| Kiểm tra độ dài đường may (chênh lệch) | Có | **Có** (10) |

## 3. Manơcanh

| Tính năng | CLO | Toile |
|---|---|---|
| Manơcanh mẫu, điểm đặt, đặt chi tiết lên điểm | Có (Arrangement points) | **Có** (12, 14) |
| Số đo: chiều cao, ngực, eo, mông | Có (Avatar Editor: Size, Measurements) | **Đang** (44) |
| Số đo chi tiết hơn (vai, tay, đùi, cổ…), bảng size | Có | **Thiếu** (sau 44) |
| Nhiều manơcanh: nam, nữ, trẻ em | Có | **Thiếu** |
| Tư thế, đổi tư thế, lật tư thế | Có (pose, Flip Pose 2025) | **Thiếu** |
| Chuyển động, ghi chuyển động (animation) | Có (Animation, Blend Shape 2026) | **Thiếu** |
| Fitting suit (mặc tự động theo size) | Có | **Thiếu** |
| Nhập manơcanh riêng (OBJ/FBX, file .AVT) | Có | **Thiếu** |

## 4. Mô phỏng vải

| Tính năng | CLO | Toile |
|---|---|---|
| Mô phỏng trên GPU, va chạm với cơ thể, kéo vải bằng tay | Có | **Có** (13, 15, 17, 34) |
| Mô phỏng không cần WebGPU (iPad 17.5) | — | **Có** (40, 41) |
| Vải tự va chạm, va chạm giữa các chi tiết | Có | **Chờ** (46) |
| Thứ tự lớp (layer) | Có | **Chờ** (46) |
| Độ giãn phi tuyến, uốn mềm sau khi gập (buckling) | Có (theo hiểu biết chung) | **Chờ** (27) |
| Đóng băng (freeze), ghim chi tiết (pin), làm cứng (strengthen) | Có | **Thiếu** |
| Co rút vải (shrinkage sợi dọc, sợi ngang) | Có | **Thiếu** |
| Thun bo (elastic), nhún (shirring) | Có | **Thiếu** |
| Keo dựng (fusing / interfacing) | Có | **Thiếu** |
| Độ dày vải khi vẽ (thickness render) | Có | **Thiếu** |
| Chế độ mô phỏng: nhanh và chính xác (fitting) | Có | **Thiếu** (một chế độ) |

## 5. Vải

| Tính năng | CLO | Toile |
|---|---|---|
| Thư viện vải có thông số vật lý | Có | **Có** 5 loại (18); **Đang** thêm nhiều (45) |
| Sửa thông số, đo vải thật, Vải của tôi | Có (Fabric Kit, đo bằng máy) | **Có** (18, 26, 35) |
| Ảnh vải (texture), normal map, độ bóng, mặt trái mặt phải | Có | **Thiếu** (chỉ có màu) |
| Hoạ tiết in, logo, thêu (graphic) | Có | **Thiếu** |
| Phối màu (colorway) | Có (Colorway Editor) | **Thiếu** |
| Nhập vải scan (SBSAR, U3M, ZFAB) | Có | **Thiếu** |

## 6. Phụ liệu

| Tính năng | CLO | Toile |
|---|---|---|
| Nút, khuy (dọc đường bao) | Có | **Thiếu** |
| Khoá kéo, khoá giọt nước, đầu khoá | Có | **Thiếu** |
| Đường diễu (topstitch), nhăn đường may (puckering) | Có | **Thiếu** |
| Viền (piping, binding), dây, ren, băng | Có | **Thiếu** |
| Nhập phụ liệu 3D (OBJ) | Có | **Thiếu** |

## 7. Kiểm tra độ vừa

| Tính năng | CLO | Toile |
|---|---|---|
| Bản đồ độ giãn (strain) | Có | **Có** (33) |
| Bản đồ lực căng (stress), áp lực lên cơ thể (pressure), điểm chạm | Có (theo hiểu biết chung) | **Thiếu** |
| Đo trên vải 3D: vòng ngực áo, khoảng hở với cơ thể | Có | **Thiếu** |

## 8. Trình bày và xuất

| Tính năng | CLO | Toile |
|---|---|---|
| Xuất glTF | Có | **Có** (20) |
| Xuất OBJ, FBX, USD, Alembic (có chuyển động) | Có | **Thiếu** |
| Render ảnh đẹp (ánh sáng, bóng, độ sâu trường ảnh) | Có (CLO Render) | **Thiếu** |
| Chụp ảnh, video xoay 360° | Có | **Thiếu** |
| Phông Salon (tường hoạ tiết) | — | Có trong design system, **Thiếu** trong app |
| Tech pack, BOM (nguyên phụ liệu), POM (điểm đo) | Có (tự sinh tech pack) | **Thiếu** |
| Sơ đồ cắt (marker), ước lượng vải | Có (theo hiểu biết chung) | **Thiếu** |
| Làm việc nhóm, chia sẻ trên web (CLO-SET) | Có | **Thiếu** |

## 9. Nền tảng

| Tính năng | CLO | Toile |
|---|---|---|
| Chạy trên trình duyệt và iPad, cài như app, dùng offline | — (CLO là app desktop) | **Có** (01, 21, 40, 41) |
| Apple Pencil, cử chỉ chạm | — | **Có** (06, 23) |
| Tiếng Việt | Có nhiều ngôn ngữ | **Có** (39) |
| Kiểm tra trên iPad thật | — | **Chờ** người dùng (22) |
| Lưu dự án lên đám mây, đồng bộ nhiều máy | Có (CLO-SET) | **Thiếu** (chỉ lưu trên máy) |
| API, script (Python API) | Có | **Thiếu** |

## Đề xuất thứ tự cho các mục Thiếu (sau hàng chờ 46 → 47 → 48 → 49 → 27)

Đã thành ticket 50–61 (2026-12-17), theo đúng 12 mục dưới đây: 1 → 50, 2 → 51, 3 → 52, 4 → 53, 5 → 54, 6 → 55, 7 → 56, 8 → 57, 9 → 58, 10 → 59, 11 → 60, 12 → 61 (bỏ: người dùng không cần, 2026-12-17). Thứ tự chạy và các phụ thuộc: HANDOFF.md, "Order of work".

1. **Lệnh chi tiết cơ bản:** nhân bản, xoay, lật, di chuyển bằng số; bản sao đối xứng liên kết. Nhỏ, dùng hằng ngày.
2. **Đo trên rập và trên vải 3D.** Thợ rập cần ngay.
3. **Ghim, đóng băng, góc gập đường may, kiểu đường may.** Cần cho cổ áo, nẹp, túi.
4. **Nút, khuy, khoá kéo, đường diễu.**
5. **Thun bo, nhún, keo dựng, co rút vải.**
6. **Ảnh vải, hoạ tiết in, phối màu.**
7. **Công cụ rập nâng cao:** trace, offset, cắt/ghép, bo góc, slash & spread.
8. **Manơcanh:** số đo chi tiết, nam/nữ/trẻ em, tư thế.
9. **Bản đồ lực căng và áp lực.**
10. **Trình bày:** render, ảnh và video 360°, phông Salon, xuất OBJ/FBX.
11. **Tech pack, BOM/POM, sơ đồ cắt.**
12. **Đám mây và làm việc nhóm.**

## Nguồn

- CLO, trang tính năng: https://www.clo3d.com/en/clo/features
- CLO Help Center, Manual: https://support.clo3d.com/hc/en-us/categories/115000064648-Manual
- CLO, 2D Pattern Information: https://support.clo3d.com/hc/en-us/sections/115003578728-2D-Pattern-Information
- CLO, 2D Seam Allowance: https://support.clo3d.com/hc/en-us/articles/115015714428
- CLO, Dart: https://support.clo3d.com/hc/en-us/articles/115012226127-Dart
- CLO, Adjust Avatar Size: https://support.clo3d.com/hc/en-us/articles/33854094900633-Adjust-Avatar-Size
- CLO, New in CLO 2026.0: https://support.clo3d.com/hc/en-us/articles/56360391343257
- CLO, hướng dẫn phụ liệu (Trims guide): https://support.clo3d.com/hc/en-us/articles/360051846314
- CLO community, nhập DXF có nhảy size: https://support.clo3d.com/hc/en-us/community/posts/360031804494-Grading-not-working-properly-when-DXF-exported-from-Optitex-is-loaded-into-CLO3D
