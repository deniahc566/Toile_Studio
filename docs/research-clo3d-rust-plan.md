# Nghiên cứu CLO3D và kế hoạch làm phần mềm tương tự bằng Rust

*Ngày: 15/12/2026. Không truy cập trực tiếp được clo3d.com từ môi trường làm việc. Thông tin lấy từ kết quả tìm kiếm (newsroom và help center của CLO, CG Channel, các bài báo khoa học) cộng kiến thức chuyên môn. Những chỗ ghi "(cần kiểm)" nên đối chiếu lại trên trang chính thức.*

---

## 1. Tóm tắt

- **CLO** (CLO Virtual Fashion, Seoul) là phần mềm thiết kế thời trang 3D. Người dùng vẽ rập 2D, may các mảnh rập lại, mặc lên avatar 3D, rồi mô phỏng vải theo thông số vật lý thật và render. Cùng hãng còn có Marvelous Designer (bản cho game và phim, chung lõi mô phỏng), CLO-SET (cloud để cộng tác), CONNECT (chợ tài sản 3D) và zFab Kit (phần cứng kèm AI để số hóa vải).
- **Nhịp phát hành:** 3 bản mỗi năm. Bản mới nhất là **2026.2**, ra tháng 12/2026.
- **Phần khó nhất để làm lại** không nằm ở giao diện. Có bốn phần khó: (1) **bộ giải mô phỏng vải** vừa nhanh vừa ổn định, xử lý được va chạm nhiều lớp, (2) **đồng bộ 2D↔3D theo thời gian thực** (sửa rập thì 3D cập nhật ngay), (3) **ánh xạ thông số vải thật sang thông số solver**, (4) **render chất liệu vải**.
- **Đề xuất (đã cập nhật: chạy trên trình duyệt và iPad):** một codebase duy nhất. Lõi Rust biên dịch ra **WebAssembly**. Đồ họa và mô phỏng chạy trên **WebGPU** qua `wgpu`. Giao diện viết bằng **web (TypeScript)**. App chạy trên Chrome/Edge/Safari/Firefox và **Safari trên iPad (iPadOS 26+)**, cài lên màn hình chính như PWA. **Mô phỏng làm GPU-first** (VBD hoặc XPBD bằng compute shader), giữ thêm bản CPU tham chiếu để test. Chưa cần app native iPad ở giai đoạn đầu. Chi tiết ở **mục 8**.

---

## 2. Bộ sản phẩm của CLO Virtual Fashion

| Sản phẩm | Vai trò |
|---|---|
| **CLO** (Standard / Enterprise) | Phát triển sản phẩm may mặc: rập, nhảy size, mặc thử, tech pack, render |
| **Marvelous Designer** | Cùng lõi, hướng tới game/VFX: retopology, UV, animation, glTF. Bản 2026.0 có 3D Pencil, Lacing, Toon Shader. Bản 2026.1 có fold painting, Seamline Rip, blendshape |
| **CLO-SET** | Cloud: chia sẻ và duyệt mẫu trên web, thư viện công ty, **AI Visualizer** (beta, ảnh chụp thật từ model 3D), **AI QC Bot** (beta), **CLOFAB** (tính thông số vật lý từ thành phần sợi, định lượng và độ dày) |
| **CONNECT** | Chợ mua bán asset 3D (rập, vải, trims, avatar) |
| **Fabric Kit / zFab Kit** | Đo thông số vải. Fabric Kit thủ công nhập qua *Emulator mode* (bản Enterprise). zFab Kit gồm Cutter, Scanner, Draper và AI, chỉ cần một mẫu vải tròn |

---

## 3. Bản đồ tính năng của CLO (chia theo module)

### A. CAD rập 2D (2D Pattern Window)
- Vẽ mảnh rập: polygon, rectangle, circle, đường cong Bézier, chỉnh điểm và điểm cong, thêm điểm, chia đoạn.
- **Internal line / internal polygon**: đường nội bộ dùng để gấp, may chi tiết và đặt đồ họa.
- **Dart** (pen), **pleat** (ly), **fold line** có góc gấp (fold angle), **seam allowance** (đường may chừa), **notch** (dấu bấm), **grain line** (canh sợi).
- Rập đối xứng (symmetric/unfold), trace, offset, đo đạc.
- **Thư viện block** (rập khối dựng sẵn), tạo rập từ block.
- **Sketch on Avatar** (2026.0): vẽ phác lên avatar 3D bằng 3D Pencil, có chế độ đối xứng, rồi chuyển thành rập 2D.

### B. Nhảy size (Grading)
- Size group, bảng quy tắc nhảy size (grading rule) theo từng điểm.
- 2025.0: ô nhập grading riêng, tô sáng những vùng nhảy size bị lỗi.
- 2025.2: **notch grading** (dấu bấm theo từng size).
- 2026.1: **2D Grading Review**, so rập và vị trí đồ họa của mọi size trong một cửa sổ.

### C. May (Sewing)
- **Segment sewing** (may đoạn–đoạn), **Free sewing** (M:N, nhiều đoạn với nhiều đoạn), **Auto Sewing**.
- Đảo chiều đường may, kiểu đường may (turned seam…), **Tack** (đính điểm).
- Marvelous 2026.1 có **Seamline Rip** (tháo đường may).

### D. Đặt rập lên người và mô phỏng 3D
- **Arrangement points / bounding volumes**: các điểm dựng sẵn quanh avatar để đặt mảnh rập ở trước ngực, sau lưng, quanh tay…
- **Simulate** có nhiều mức chính xác. Có tùy chọn *Complete Nonlinear* cho kết quả cuối.
- **Particle distance** là kích thước cạnh tam giác của lưới (mm). Mặc định **20 mm**. CLO khuyên hạ xuống khoảng 5 mm khi đã dựng xong áo. Giá trị dưới 5 bắt đầu làm vải "mềm" hơn, tức là thông số phụ thuộc độ phân giải lưới.
- Layer (thứ tự lớp), pin, freeze, harden, **shrinkage** (co rút weft/warp), strengthen, puckering (nhăn đường may).
- 2025.1: **Seamless blocking**, **hiệu ứng wet wash cho denim**.
- 2025.2: **softbody tăng tốc bằng GPU**.
- 2026.1: **GPU simulation cho trim và softbody**, **mô phỏng native trên Apple Silicon**, **Garment Auto Folding** (gấp áo tự động).
- 2026.2: **ripping/tearing + Fray tool** (xé rách, tưa mép vải), thêm preset gấp tự động cho áo và quần.

### E. Vải và chất liệu
- **Thông số vật lý**: Stretch weft / warp, Shear, Bending weft / warp, **Buckling** (ratio/stiffness, quyết định hình dạng nếp nhăn), Internal damping, **Density** (khối lượng trên diện tích), Friction, Thickness. Theo CLO, vải trong thư viện đo bằng Fabric Kit chính xác khoảng 90%. Một nghiên cứu năm 2022 so với Kawabata cho rằng Fabric Kit "đơn giản, không cho kết quả chính xác", và bending cùng shear tương quan mạnh nhất với độ rủ.
- **Thông số render**: PBR (base color, normal, displacement, roughness, metalness, opacity) và các loại chất liệu như nhung, lụa, da…
- **Knit Swatch Editor** (2025.2), thêm các mũi đan Tuck, Transfer, Cable (2026.1).

### F. Phụ liệu và chi tiết (Trims)
- Nút và khuyết, **dây kéo** (2026.2 có animation kéo khóa tương tác), **nút bấm và băng gai dính hoạt động được** (2026.2).
- Topstitch (chỉ diễu), piping (viền), **số hóa thun bản** (2026.2).
- Graphic (in, logo, thêu), trim 3D nhập từ OBJ. Marvelous 2026.0 có lacing (dây buộc).

### G. Avatar
- Thư viện avatar nam, nữ, trẻ em. **Avatar Editor** chỉnh dáng theo số đo. Đo trên avatar.
- **AI Pose Generator** (2025.0): tạo dáng từ từ khóa hoặc ảnh. Lật pose.
- **Keyframe animation** cho avatar (2025.0), nhập motion, **Blend Shape Animation** (2026.1).
- Giày làm phụ kiện, chỉnh tóc/da/mắt/môi cho avatar trẻ em, quy trình MetaHuman qua USD.

### H. Đánh giá độ vừa (Fit analysis)
- **Strain map** (độ giãn), **Stress map**, **Pressure map** (áp lực lên da, cải tiến ở 2025.0), fit map, điểm tiếp xúc.
- Đo trên áo 3D. 2026.2 làm công cụ đo chính xác hơn.

### I. Render và trình bày
- Render tương tác và render chân thực. Bản cũ dùng V-Ray, có renderer riêng. **Tối đa 8K** (2025.0), GPU render trên macOS.
- Turntable, video, 3D snapshot.
- **Colorway Editor** (phối màu, gồm cả mặt trái vải và trims).
- **Schematic Render** (bản vẽ kỹ thuật dạng nét). 2026.2 cho đặt độ hiển thị nét theo từng mặt.

### J. Nhập/Xuất
| Loại | Định dạng |
|---|---|
| Rập 2D | DXF (**Standard / AAMA / ASTM**), AI/PDF |
| Mesh 3D | OBJ, FBX (gồm mesh, material, joint, animation, camera), **glTF/GLB**, **Alembic** (cache animation), COLLADA (chỉ nhập), **USD** (từ 2024.0), Omniverse connector (2025.0) |
| Định dạng riêng | `.zprj` (project), `.zpac`, `.avt` (avatar), `.zfab` (vải)… Đây là định dạng đóng |

### K. Cộng tác, cloud và AI
- Tích hợp CLO-SET và CONNECT ngay trong app (2025.1).
- AI Visualizer, AI QC Bot (beta trên CLO-SET).
- API/plugin cho PLM ở bản Enterprise (cần kiểm phạm vi hiện tại).
- 2026.1: tìm menu, tùy biến toolbar.

---

## 4. Vì sao làm lại CLO rất khó: các bài toán kỹ thuật cốt lõi

### 4.1 Mô phỏng vải (≈ 50% độ khó)
Bộ giải cần đáp ứng đồng thời:
- **Vật liệu dị hướng**: weft, warp và shear có độ cứng khác nhau, theo hướng canh sợi của từng mảnh.
- **Uốn phi tuyến có buckling**: vải chống uốn ít đi sau khi đã gập. Đây là thứ tạo ra nếp nhăn "đúng chất vải".
- **Bước thời gian lớn mà vẫn ổn định**: vải gần như không giãn, nên hệ rất *stiff*. Tích phân explicit sẽ nổ.
- **Va chạm vải–người và vải–vải** (tự va chạm, nhiều lớp áo), không bị xuyên. Cần CCD (continuous collision detection).
- **Ràng buộc may**: kéo hai mép vải lại với nhau, sau đó giữ chúng dính.
- **Tương tác** ở 30–60 fps với 20k–200k tam giác. Bản "final" thì chậm hơn nhưng chính xác.

### 4.2 Đồng bộ 2D ↔ 3D
- Sửa một điểm trên rập 2D thì mảnh đó phải được **chia lưới lại** và **chuyển trạng thái 3D cũ sang lưới mới** (nội suy barycentric trong không gian 2D nghỉ). Mô phỏng chạy tiếp mà không "giật".
- Lưới hai bên đường may phải khớp nhau (cùng số đỉnh trên đoạn may), hoặc nối bằng ràng buộc điểm–cạnh.

### 4.3 Chia lưới (meshing)
- Constrained Delaunay triangulation của polygon rập, gồm internal line, dart và lỗ, với chiều dài cạnh mục tiêu bằng particle distance.
- Có thể chia lưới thích nghi: mịn ở chỗ nhăn, thô ở chỗ phẳng (tham khảo ARCSim).

### 4.4 Thông số vải
- Cần một thang đơn vị vật lý (N/m, N·m, g/m²) và cách **hiệu chỉnh**: mô phỏng lại các phép thử chuẩn (kéo, uốn công-xôn ASTM D1388, drape test Cusick) để khớp với số đo thật.
- Bẫy: hành vi thay đổi theo độ phân giải lưới. CLO cũng bị vấn đề này (particle distance < 5 mm làm vải mềm đi).

### 4.5 Render vải
- BRDF có sheen (Charlie/Ashikhmin), map vải lặp (tiling), normal hoặc displacement cho dệt kim.
- Chỉ diễu render bằng hình học instanced dọc theo đường may.
- Toạ độ 2D của rập **chính là UV**, rất tiện cho in và logo. Hướng canh sợi quyết định hướng texture.

---

## 5. Kiến trúc đề xuất bằng Rust

### 5.1 Chọn công nghệ

| Lớp | Đề xuất | Ghi chú |
|---|---|---|
| UI | **Web: TypeScript + Svelte hoặc SolidJS** (Vite, PWA) | Panel, toolbar, inspector bằng HTML. Chạy tốt với bàn phím ảo, gõ tiếng Việt (IME) và cảm ứng trên iPad. Rust/WASM vẽ hai canvas: rập 2D và 3D |
| Đồ họa 3D | **wgpu** (tự viết renderer PBR) | Trên web chạy WebGPU, native chạy Metal/Vulkan/DX12. Mô phỏng GPU viết bằng compute shader (WGSL) |
| Không chọn | egui (chỉ dùng cho công cụ debug nội bộ), Bevy | egui vẽ mọi thứ lên canvas nên trên iPad khó dùng bàn phím ảo, IME và accessibility. Bevy nặng và khó kiểm soát vòng mô phỏng |
| Toán | **glam** (vec3/mat, SIMD), **nalgebra** khi cần | |
| Đại số tuyến tính thưa | **faer** (sparse Cholesky/LU) hoặc tự viết PCG | Cho bộ giải implicit |
| Song song CPU | **rayon** (native, test), **wasm-bindgen-rayon** (web, chỉ bật khi đo thấy cần) | Đa luồng WASM cần header COOP/COEP |
| Cầu nối web | **wasm-bindgen**, **web-sys**, **serde-wasm-bindgen** | |
| Hình học 2D | **kurbo** (Bézier, offset), **i_overlay** (boolean polygon), **spade** (constrained Delaunay), **lyon** (tessellate để vẽ) | |
| Va chạm / BVH | **parry3d** hoặc tự viết BVH + SDF | Tự viết thì dễ đưa lên GPU hơn |
| I/O | **dxf**, **gltf** (đọc), tự viết exporter glTF, **tobj** (OBJ), **image** | FBX qua `ufbx` (binding C). Alembic/USD để sau và cần FFI (cần kiểm crate hiện có) |
| Lưu dự án | **serde** + MessagePack/JSON, đóng gói zip | Định dạng mở do mình tự định nghĩa |
| Undo/redo | Command pattern | Hoặc dữ liệu bất biến (persistent) với `im` |

### 5.2 Cấu trúc workspace

```
garment/                       (tên tạm, KHÔNG dùng tên CLO)
├── crates/                    # thuần Rust, không phụ thuộc nền tảng
│   ├── pattern/     # mô hình rập: Piece, Segment, Point, InternalLine, Notch, Seam, Grading
│   ├── geom2d/      # Bézier, offset seam allowance, boolean, đo chiều dài
│   ├── mesher/      # rập → lưới tam giác (CDT + refine), khớp đỉnh trên đường may
│   ├── fabric/      # thông số vật lý + render, thư viện vải, hiệu chỉnh
│   ├── sim/         # solver: bản GPU (WGSL compute) + bản CPU tham chiếu để test
│   ├── avatar/      # nạp avatar glTF có skin, SDF, pose, số đo
│   ├── render/      # renderer wgpu: PBR, sheen, topstitch, strain map
│   ├── io/          # DXF-AAMA/ASTM, glTF, OBJ, FBX (sau)
│   ├── doc/         # Project, lưu/mở, undo/redo
│   ├── engine/      # API duy nhất cho mọi frontend: nhận Command, trả Event/Snapshot
│   ├── web/         # wasm-bindgen: đưa engine ra JS, gắn 2 canvas WebGPU
│   └── (ios/)       # để sau: C-ABI/uniffi nếu làm app native iPad
├── web-ui/          # TypeScript + Svelte/SolidJS, Vite, PWA (manifest + service worker)
└── assets/          # avatar mẫu, vải mẫu (KTX2 + meshopt)
```

### 5.3 Mô hình dữ liệu cốt lõi (phác thảo)

```rust
pub struct Project {
    pub pieces:  SlotMap<PieceId, Piece>,
    pub seams:   Vec<Seam>,
    pub fabrics: SlotMap<FabricId, Fabric>,
    pub avatar:  AvatarRef,
    pub sizes:   SizeTable,               // grading
}

pub struct Piece {
    pub outline: Vec<Segment>,             // khép kín
    pub internal: Vec<InternalLine>,       // fold angle, đường may nội bộ
    pub grain: Vec2,                       // canh sợi → hướng weft/warp + UV
    pub fabric: FabricId,
    pub placement: Placement,              // arrangement point + offset trên avatar
    pub mesh_edge_mm: f32,                 // tương đương "particle distance"
    pub layer: i8,
}

pub enum Segment {
    Line  { a: PointId, b: PointId },
    Cubic { a: PointId, c1: Vec2, c2: Vec2, b: PointId },
}

/// Một đường may nối đoạn [t0,t1] của cạnh A với đoạn của cạnh B (M:N = nhiều Seam)
pub struct Seam { pub a: EdgeSpan, pub b: EdgeSpan, pub flipped: bool }

pub struct Fabric {
    // đơn vị vật lý, không dùng thang 0–99 của CLO
    pub stretch_weft: f32, pub stretch_warp: f32,  // N/m
    pub shear: f32,                                // N/m
    pub bend_weft: f32,   pub bend_warp: f32,      // N·m
    pub buckling_ratio: f32,                       // giảm độ cứng uốn sau khi gập
    pub density_gsm: f32, pub thickness_mm: f32, pub friction: f32,
    pub render: PbrMaterial,
}
```

### 5.4 Chọn thuật toán mô phỏng

| Phương pháp | Ưu | Nhược | Dùng khi |
|---|---|---|---|
| Mass-spring + explicit | Rất dễ | Không ổn định, không đúng vật lý | Chỉ để demo |
| **XPBD** (Macklin 2016) | Đơn giản, ổn định, dễ đưa lên GPU, tương tác tốt | Độ cứng phụ thuộc số vòng lặp và lưới, khó khớp thông số vật lý thật | **MVP** (phương án dự phòng) |
| **VBD**: Vertex Block Descent (Chen et al., SIGGRAPH 2024) | Giải implicit Euler theo từng đỉnh (Gauss-Seidel theo màu đồ thị), ổn định vô điều kiện, có thể cắt số vòng lặp theo ngân sách khung hình, rất hợp GPU | Mới hơn, ít tài liệu triển khai hơn XPBD | **MVP trên web/iPad** (ưu tiên) |
| Projective Dynamics | Nhanh (ma trận phân rã sẵn) | Ma trận đổi mỗi khi chia lưới lại hoặc may; va chạm khó | Không ưu tiên |
| **Implicit Euler + Newton/PCG** (Baraff–Witkin 1998; membrane FEM dị hướng + discrete shells bending) | Chuẩn công nghiệp, đúng vật lý, bước thời gian lớn | Viết khó, nặng | **Giai đoạn 2** |
| **C-IPC** (Li et al. 2021) | Bảo đảm không xuyên, rất chính xác | Chậm (offline) | Chế độ "final drape" |

**Lộ trình solver (GPU-first vì chạy trên web/iPad):**
1. **VBD (hoặc XPBD) bằng compute shader WGSL** ngay từ đầu: StVK membrane dị hướng cho tam giác, bending dihedral, ràng buộc may, va chạm avatar bằng SDF (texture 3D). Song song viết **bản CPU tham chiếu** của cùng solver, chạy bằng `cargo test` native để so kết quả với bản GPU.
2. Tự va chạm trên GPU: spatial hash dựng bằng counting sort + prefix sum mỗi bước, cộng CCD điểm–tam giác và cạnh–cạnh.
3. Chế độ "final drape" chính xác hơn: lưới mịn hơn, nhiều vòng lặp hơn, uốn phi tuyến (buckling). Cân nhắc implicit Newton/PCG chạy offline.
4. Không làm mô phỏng trên CPU cho bản web. WASM chậm hơn native, đa luồng trong trình duyệt phức tạp, còn GPU Apple trên iPad mạnh hơn nhiều.

**Một bước mô phỏng XPBD (khung):**
```rust
for _ in 0..substeps {
    // 1. dự đoán
    for i in 0..n { v[i] += dt * g; p[i] = x[i] + dt * v[i]; }
    // 2. giải ràng buộc (song song theo màu đồ thị)
    for color in &graph_colors {
        color.par_iter().for_each(|c| c.solve(&mut p, inv_mass, alpha / (dt*dt)));
    }
    // 3. va chạm
    avatar_sdf.project(&mut p, thickness, friction);
    self_collision.resolve(&mut p, &x);
    // 4. cập nhật vận tốc
    for i in 0..n { v[i] = (p[i] - x[i]) / dt; x[i] = p[i]; }
}
```

### 5.5 Luồng "may áo" giống CLO
1. Người dùng vẽ rập 2D và chọn cặp cạnh may.
2. Mỗi mảnh được đặt vào một **arrangement point** quanh avatar và uốn theo hình trụ bao quanh bộ phận cơ thể.
3. Ràng buộc may là lò xo độ dài 0 có độ cứng tăng dần. Mô phỏng sẽ kéo các mép lại.
4. Khi các mép đã chạm nhau thì giữ bằng ràng buộc cứng, hoặc hàn (weld) đỉnh.
5. Sau đó người dùng sửa rập 2D. Mảnh đó được chia lưới lại, trạng thái 3D được chuyển sang lưới mới, mô phỏng chạy tiếp.

### 5.6 Kiến trúc luồng (trên trình duyệt)
- **Main thread:** UI web cùng engine WASM. Engine chỉ *gửi* việc cho GPU (submit bất đồng bộ), nên main thread không bị nghẽn. Mỗi khung hình (`requestAnimationFrame`): xử lý lệnh, chạy N bước mô phỏng trên GPU, vẽ hai canvas.
- **Web Worker:** các việc CPU nặng như chia lưới lại, đọc DXF, xuất glTF/PDF. Worker gửi kết quả về qua `postMessage` (Transferable ArrayBuffer).
- **Không đọc ngược GPU→CPU mỗi khung hình.** Readback trên web là bất đồng bộ. Strain map tính luôn trên GPU. Chỉ đọc vị trí đỉnh khi lưu file, đo đạc hoặc xuất.
- Chỉ bật đa luồng WASM (`wasm-bindgen-rayon`) khi đo thấy cần. Khi bật phải phục vụ trang với header `Cross-Origin-Opener-Policy: same-origin` + `Cross-Origin-Embedder-Policy: require-corp` (Safari không hỗ trợ `credentialless`).

---

## 6. Lộ trình (1–3 kỹ sư, thời gian ước lượng)

| Mốc | Nội dung | Thời gian |
|---|---|---|
| **M0: Khung web** | Rust → WASM, canvas WebGPU trong Chrome và **Safari trên iPad thật**, camera xoay/zoom bằng cử chỉ chạm, nạp avatar glTF, UI web khung (Vite + PWA), deploy lên hosting tĩnh. **Kiểm trên iPad từ tuần đầu tiên** | 2–4 tuần |
| **M1: CAD rập 2D** | Vẽ và sửa mảnh rập bằng **Apple Pencil**, chuột và ngón tay (line/Bézier), internal line, đối xứng, seam allowance, undo/redo, tự lưu vào OPFS. Mesher CDT | 1–2 tháng |
| **M2: Mô phỏng cơ bản** | Solver GPU (VBD/XPBD) + bản CPU tham chiếu, trọng lực, va chạm avatar (SDF), may, arrangement, kéo vải trong 3D bằng tay, đồng bộ 2D→3D | 2–3 tháng |
| **🎯 MVP** | **Trên iPad: vẽ rập áo thun → may → mặc lên avatar → đổi vải → xuất glTF** | ~6 tháng |
| **M3: Vải thật** | Dị hướng, buckling, tự va chạm, nhiều lớp, pin/tack, fold line, strain/stress map, thư viện vải | 2–3 tháng |
| **M4: Hình ảnh** | PBR + sheen, in/logo theo UV rập, topstitch, nút, dây kéo đơn giản, colorway | 2–3 tháng |
| **M5: Sản xuất** | Nhập/xuất DXF-AAMA/ASTM, grading, avatar theo số đo, tech pack PDF | 2–3 tháng |
| **M6+** | Solver implicit, GPU, animation, path tracer, bản web, cộng tác cloud | liên tục |

Để so sánh: CLO đã phát triển hơn 15 năm với đội ngũ lớn. Riêng việc đạt chất lượng solver tương đương có thể mất nhiều năm. Nên **chọn một ngách** thay vì làm lại toàn bộ.

### Gợi ý ngách
1. **Trình thiết kế rập 3D trên web** (Rust → WASM + WebGPU). Không cần cài đặt, chia sẻ bằng link. CLO-SET mới chỉ là viewer, chưa phải editor.
2. **Xưởng may và gia công (ví dụ Việt Nam)**: nhập DXF-AAMA từ Gerber/Lectra, dựng mẫu 3D nhanh để khách hàng (buyer) duyệt, giảm số lần may mẫu thật.
3. **Mã nguồn mở**: hiện chưa có phần mềm "CLO mã nguồn mở" đủ dùng, nên dễ thu hút cộng đồng.

---

## 7. Rủi ro pháp lý và giấy phép

- **Thương hiệu và giao diện**: không dùng tên, logo hay biểu tượng của CLO, không sao chép giao diện. Chức năng tương tự thì được phép.
- **Định dạng `.zprj`**: là định dạng đóng. EULA thường cấm dịch ngược (cần đọc EULA cụ thể). Nên liên thông qua định dạng mở: DXF-AAMA/ASTM, glTF, OBJ, FBX.
- **Bằng sáng chế**: CLO Virtual Fashion có patent tại Mỹ và Hàn Quốc, ví dụ **US 12,376,638 B2** (nhân bản mảnh rập trong 3D và tự đặt đường may) và đơn đang chờ duyệt về *automatic sewing simulation* (US 18/732,647). Browzwear và Style3D cũng có patent. **Trước khi thương mại hóa, nên làm phân tích freedom-to-operate với luật sư sở hữu trí tuệ.**
- **Avatar**: SMPL/SMPL-X **cấm dùng thương mại**. Dùng tài sản MakeHuman (CC0) hoặc tự scan, tự dựng mô hình cơ thể.
- **Code tham khảo**: Seamly2D và Valentina dùng **GPLv3**, chép code sẽ buộc toàn bộ sản phẩm phải theo GPL. GarmentCode (MIT) và FreeSewing (MIT) thoải mái hơn.

---

## 8. Chạy trên trình duyệt và iPad

### 8.1 Kết luận
- **Một codebase:** lõi Rust biên dịch ra WASM, đồ họa và mô phỏng chạy WebGPU, giao diện viết bằng web. Cùng một bản chạy được trên máy tính và iPad.
- **Trên iPad:** dùng Safari (iPadOS 26+), rồi "Thêm vào Màn hình chính" để chạy như app (PWA), không cần App Store.
- **App native iPad** để sau, xem 8.7. Nhờ crate `engine` làm ranh giới, chuyển sang native không phải sửa lõi.

### 8.2 Hỗ trợ WebGPU (tính đến cuối 2026)
| Nền tảng | Trạng thái |
|---|---|
| Chrome / Edge máy tính | Có (từ bản 113) |
| Chrome Android | Có từ bản 121, cần Android 12+ và GPU Qualcomm/ARM |
| **Safari macOS / iOS / iPadOS** | **Có từ Safari 26** (macOS Tahoe 26, iOS 26, iPadOS 26), bật mặc định |
| WKWebView (app bọc web) | Kỹ sư Apple trên forum cho biết bật mặc định trên iOS 26 (cần kiểm) |
| Firefox | Windows từ 141, macOS ARM từ 145. Linux/Android dự kiến 2026 |

**Quyết định:** bắt buộc có WebGPU. Máy không có WebGPU sẽ thấy thông báo không hỗ trợ (sau này có thể thêm chế độ chỉ xem bằng WebGL2). Không mô phỏng trên WebGL2 vì không có compute shader.

### 8.3 Ràng buộc kỹ thuật của WebGPU cần thiết kế quanh
- Chỉ có **f32** (không có f64). Atomics chỉ có i32/u32. Vì vậy solver viết theo kiểu **mỗi đỉnh tự gom (gather)** lực của mình, không viết kiểu cộng dồn (scatter) vào đỉnh khác. VBD/XPBD tô màu đồ thị làm được như vậy.
- Giữ trong **giới hạn mặc định** để chạy được trên mọi thiết bị: khoảng 8 storage buffer mỗi shader stage, buffer tối đa 256 MB, 16 KB bộ nhớ workgroup. Không dựa vào feature tùy chọn.
- **SDF avatar** lưu dạng texture 3D `r16float` (được lọc mặc định), hoặc `r32float` rồi tự nội suy trilinear bằng `textureLoad`. Không dùng `float32-filterable` vì đó là feature tùy chọn.
- Đọc dữ liệu GPU→CPU là bất đồng bộ. Xem mục 5.6.

### 8.4 Nhập liệu trên iPad (thiết kế cho cảm ứng trước)
- **Apple Pencil:** đọc qua Pointer Events (`pointerType === "pen"`, `pressure`, `tiltX/Y`), dùng để vẽ rập và kéo điểm chính xác. Khi bút đang hoạt động thì bỏ qua chạm của lòng bàn tay.
- **Cử chỉ:** ở cửa sổ 2D, chụm để zoom và hai ngón để kéo màn hình. Ở cửa sổ 3D, một ngón để xoay, hai ngón để kéo và zoom. **Chạm giữ** thay cho chuột phải (mở menu ngữ cảnh). Không thao tác nào phụ thuộc vào hover.
- Vùng chạm tối thiểu khoảng 44 pt. Toolbar đặt ở cạnh màn hình để tay cầm bút không che.
- **Bố cục:** màn hình ngang đặt 2D và 3D cạnh nhau, màn hình dọc chuyển bằng tab. Hỗ trợ Split View/Stage Manager, tức là cửa sổ có thể đổi kích thước bất kỳ lúc nào.
- Có Magic Keyboard/trackpad thì hỗ trợ phím tắt (Cmd+Z…).
- Trên canvas cần tắt các hành vi mặc định của Safari: `touch-action: none` (chặn nhấn đúp để zoom), `overscroll-behavior: none`, `-webkit-user-select: none`, `-webkit-touch-callout: none` (chặn kính lúp và menu khi nhấn giữ).

### 8.5 Lưu trữ và file
- Dự án lưu trong **OPFS** (Origin Private File System) và **tự lưu liên tục**.
- Safari **không hỗ trợ** File System Access API (`showSaveFilePicker`):
  - **Mở file** (DXF, glTF, ảnh vải) bằng `<input type="file">`. Cách này mở được app Tệp và iCloud Drive.
  - **Lưu/xuất** bằng tải xuống hoặc Web Share API. Web Share mở share sheet, từ đó lưu vào Tệp hoặc gửi AirDrop.
- Safari có thể xóa dữ liệu mà website tự ghi nếu người dùng không mở trang trong một thời gian. Web app đã thêm vào Màn hình chính thường được miễn (cần kiểm với bản Safari hiện tại). Vì vậy cần hướng dẫn người dùng cài PWA, và **sớm có đồng bộ cloud** để không mất dữ liệu.

### 8.6 Ngân sách hiệu năng (mục tiêu ban đầu, phải đo trên máy thật)
| Hạng mục | Mục tiêu |
|---|---|
| Thiết bị | iPad chip M1 trở lên (Air/Pro), iPadOS 26+ |
| Mô phỏng tương tác | 20–50k đỉnh ở 30 fps trên iPad M1. Chế độ "final" dùng lưới mịn hơn và chạy lâu hơn |
| Bộ nhớ | Dưới khoảng 1 GB (tab Safari dùng quá nhiều sẽ bị đóng; wasm32 tối đa 4 GB) |
| Tải lần đầu | WASM sau `wasm-opt` + brotli dưới khoảng 5–8 MB. Texture dùng **KTX2/Basis**, lưới dùng **meshopt**, tải theo nhu cầu |
| Pin và nhiệt | **Dừng mô phỏng khi vải đã đứng yên** (động năng dưới ngưỡng) và khi tab bị ẩn (`visibilitychange`), để iPad không nóng và tụt xung |

### 8.7 Khi nào mới làm app native iPad
Chỉ làm khi cần một trong các điều sau: lên App Store, dùng Apple Pencil nâng cao (hover, squeeze, độ trễ thấp hơn), truy cập file hệ thống sâu hơn, hoặc gọi Metal trực tiếp. Có hai cách:
1. **Bọc web app trong WKWebView** bằng Tauri 2 (có hỗ trợ iOS) hoặc Capacitor. Cách này rẻ nhất vì dùng chung code. Lưu ý App Store có thể từ chối app chỉ bọc web mà không thêm giá trị native (guideline 4.2).
2. **Native thật:** SwiftUI làm giao diện, lõi Rust (`aarch64-apple-ios`) vẽ bằng wgpu/Metal vào `CAMetalLayer`, nối qua C-ABI hoặc `uniffi`. Tốn công nhất nhưng hiệu năng tốt nhất.

### 8.8 Triển khai và debug
- Hosting tĩnh (Cloudflare Pages, Netlify, nginx…). Nếu bật đa luồng WASM thì hosting phải cho đặt header COOP/COEP. GitHub Pages không đặt được header tùy chỉnh.
- Debug Safari trên iPad cần **máy Mac** (Safari Web Inspector qua cáp hoặc Wi-Fi). Nên có một iPad thật để test từ tuần đầu tiên, vì hành vi cảm ứng và giới hạn bộ nhớ không giả lập được chính xác.

---

## 9. Tài liệu tham khảo kỹ thuật

**Bài báo:**
- Baraff & Witkin 1998, *Large Steps in Cloth Simulation* (implicit integration).
- Bridson, Fedkiw, Anderson 2002, *Robust Treatment of Collisions, Contact and Friction for Cloth Animation*.
- Grinspun et al. 2003, *Discrete Shells* (bending).
- Macklin, Müller, Chentanez 2016, *XPBD*.
- Narain et al. 2012, *ARCSim: Adaptive Anisotropic Remeshing for Cloth* (có mã nguồn C++).
- Li, Kaufman, Jiang 2021, *Codimensional Incremental Potential Contact (C-IPC)*: https://arxiv.org/abs/2012.04457
- Mil2 (2024), cloth trên GPU, tương tác với khoảng 1 triệu DOF: https://arxiv.org/abs/2403.19272
- Korosteleva & Sorkine-Hornung 2023, *GarmentCode* (lập trình rập tham số, MIT): https://arxiv.org/abs/2306.03642

**Mã nguồn mở liên quan:**
- GarmentCode / pygarment (Python, mô phỏng bằng NVIDIA Warp)
- Seamly2D / Valentina (CAD rập 2D, C++/Qt, GPLv3)
- FreeSewing (rập tham số, JS, MIT)
- Rust: `bevy_silk` (Verlet, CPU), `xpbdrs` (XPBD). Cả hai đều ở mức demo, nên vẫn phải tự viết solver.

**Nguồn về CLO:**
- Newsroom và What's New: https://clo3d.com/en/resources/notices/1442 , https://www.clo3d.com/en/product/features , https://clo3d.com/en/resources/notices/1374
- Help center, định dạng file: https://support.clo3d.com/hc/en-us/articles/115002000227
- Particle distance: https://support.clo3d.com/hc/ko/community/posts/360002664467-6-Things-to-Know-About-Particle-Distance
- Fabric Kit: https://support.clo3d.com/hc/en-us/articles/360041074334-Fabric-Kit-Manual
- CLOFAB: https://style.clo-set.com/ja/resources/article/3de990f60a4142f89d89c71343351c6d
- Marvelous 2026.0/2026.1: https://www.cgchannel.com/2026/04/clo-virtual-fashion-releases-marvelous-designer-2026-0/ , https://www.cgchannel.com/2026/08/clo-virtual-fashion-releases-marvelous-designer-2026-1/
- Patent: https://patentsgazette.uspto.gov/week31/OG/html/1537-1/US12376638-20250805.html , https://patents.justia.com/assignee/clo-virtual-fashion

**Nguồn về web/iPad:**
- WebGPU trên các trình duyệt chính: https://web.dev/blog/webgpu-supported-major-browsers , https://github.com/gpuweb/gpuweb/wiki/Implementation-Status
- WebKit trong Safari 26 (WebGPU trên iPadOS 26): https://webkit.org/?p=16993
- WebGPU trong WKWebView (forum Apple): https://developer.apple.com/forums/thread/770862
- Vertex Block Descent: https://arxiv.org/abs/2403.06321 , https://graphics.cs.utah.edu/research/projects/vbd/
- wasm-bindgen-rayon: https://github.com/RReverser/wasm-bindgen-rayon
- Hướng dẫn bật cross-origin isolation: https://web.dev/articles/cross-origin-isolation-guide
