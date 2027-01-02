# Pattern Grid

SolidCraft 的 Rust 命令插件，入口为 `apply`，接口为 `craft:plugin@0.2.0`。支持 18 种基础图案与 75+ 内置变体风格：正多边形（默认六边形，3–16 边）、方形（Classic 经典/2–8 根编织条纹、Pinwheel、Lattice、Tumbled、Deco、Fretwork、Tic-Tac-Toe、Sudoku、Mosaic、Kite、Bowtie）、菱形（Classic 0° 滚花、Interlaced、Plaid、Pinwheel、Chevron、Bracketed、Weave、Twill）、三角形（Classic、Pinwheel、Hex Split、Aperture、Swirl）、圆形（方格/六角排布可选星形/圆形间隙孔 Gap holes）、同心圆（Classic、Spider Web、Wormhole、Twisted）、槽孔（圆端/方端砖纹、Weave、Lattice 及圆角）、条纹（Classic、Chevron、Wave、Wave Opposed，适用于瓶盖防滑棱与百叶格栅）、四叶草（Clover，支持 Classic、Lattice、Petal、Blossom、Moroccan、Rosette 精确圆弧）、青海波（Seigaiha，Classic 2–6 圈同心扇弧、Flame、Fountain、Plume）、七宝纹（Shippo，Classic、Double、Interlocking、Jali、Swirl 精确圆弧）、组子（Kumiko，Classic、Crystal）、笼目（Kagome，Classic、Aperture、Pinwheel、Star、Shutter）、等轴立方体（Isometric Cube，支持 Classic 每面 1–8 根平行条纹、Shaded 三阶光影、Hollow 镂空嵌套、Beveled 倒角切面、Stepped 阶梯叠层）、Y 形人字纹（Y-Chevron，Classic、Pinwheel、Star、Arrow）、冰裂纹（Ice Ray，Classic 经典斜格支持 2–8 根平行条纹与加粗主筋、Orthogonal 正交 L 形窗格、Mondrian 递归矩形格）、Voronoi（Classic、CVT、Manhattan L1、Weighted Power）与叶脉（Leaf Vein，Classic、Foliage、Palm）。其中正多边形/圆形/槽孔/四叶草的 **Layout** 支持六角、方形、斐波那契螺旋（Fibonacci）与渐变（Gradient），圆形/正多边形还支持有机紧排（Packed）。图案可用于切除、凸起或独立实体，支持多选面、贴合或直投、无缝跨折弯、整体保留或精确圆弧边缘裁剪。

## 同心圆

在 **Cell shape** 中选择 **Concentric**。图案以草图范围的中心为圆心，根据可用空间自动排入整圈开口。选择 **Cut** 并将深度设为略大于板厚，即可切出带辐条的圆形格栅。

- **Spokes** 是从中心向外的直线支撑数量，可选 1–32 根，默认 8 根。
- **Ring spacing** 是相邻圈之间的径向节距，默认 6 mm。开口径向宽度为节距减去 **Web**，至少为 0.2 mm。
- **Hub diameter** 是切除后中心保留的实心直径，默认 6 mm。支撑在中心交汇时也会保留材料。
- **Web** 同时设置圆环和直线支撑的宽度，**Margin** 控制距选面边缘的留量。打开 **Advanced** 后可用 **Grid angle** 旋转辐条。

在球面切除同心圆、组子、笼目、斐波那契螺旋、冰裂纹或 Voronoi 时，**Depth** 是沿球面法线测量的深度，凹槽底面跟随偏移后的球面。凸球面的切除深度须小于球半径，可用的开口范围由偏移球面决定。预览与 **Run** 使用同一条内联 DXF 路径，保证所见即所得。

在完整球面上使用 **Conformal wrap** 时，同心圆沿三个轴的正负方向排成六组。Voronoi 使用整球共用的种子，圆形配合 **Layout = Fibonacci** 沿整球黄金角螺旋均匀排布圆孔，冰裂纹在同一张球面网格上分裂出 T 形接点，组子和笼目沿闭合的三角网生成（笼目取各边中点构成三角形与六/五边形交替网格）。相邻区域共用骨架，开口可以跨过投影分区的边界。向球心加工时，插件会在开口可能侵入相邻区域的地方收窄轮廓，以保留深处的肋条。**Max cells** 达到上限时会降低整球密度，保留连续的分布。

在平面上，**Seigaiha**、**Kumiko**、**Kagome** 以及 **Layout = Fibonacci** 按选面外轮廓的范围居中，边缘吸附也以该中心为基准。Kumiko 和 Kagome 方向与矩形边缘对齐时，左右和上下分别对称。

## 修改、抑制与重建图案

每次执行 **Pattern Grid** 生成图案时，插件默认将本次所有目标面产生的草图与特征收纳为一个单一时间轴分组 **PG**，并把原始参数、区域/对齐引用、开孔率与目标面几何指纹自动保存在当前 `.sc` 设计文件中（不主动弹出侧边面板打扰建模）。表单顶部直接放目标面选择，下方分为四个可折叠分区（`Pattern`、`Depth & Edge`、默认折叠的 `Region & Alignment (Optional)` 与 `Advanced`），支持 2D 多边形 **Corner radius**（精确 DXF 圆弧）、**Depth mode**（`Distance` / `To Next` / `Through All`）、**Taper angle**（±45° 拔模斜度）、草图 **Region / Keep-out profiles** 以及 **Origin anchor / Align edge**。

后续需要修改、重建、抑制或删除已有图案时：

1. 点击功能区或菜单中的 **Manage Patterns**，调出 **Pattern Grid** 停靠面板（展示两位小数的 `Size` / `Depth`、整数 `Open %` 开孔率与实时状态，上游尺寸变化后自动标为 `Outdated`）。
2. 在列表中选中对应图案（或双击该行）：
   - **Edit**（或双击行）：弹出预填好旧参数与选面的编辑表单，修改参数后点击 **Update Pattern**（支持开启 **Preview** 预览）；如需换面可在 **Target faces** 调整选面，留空则沿用原目标面。插件会自动回滚到该 **PG** 分组之前原地重建，再恢复后续时间轴特征，全程为单步 Undo。
   - **Rebuild**：上游基体尺寸修改后，一键按当前几何原地重新生成该图案。
   - **Suppress**：一键切换该图案全部时间轴特征的抑制/恢复状态（单步 Undo），方便在高密度图案存在时先临时屏蔽以加速后续建模。
   - **Delete**：删除该图案对应的时间轴分组及特征并移除记录。

## 构建和发布

Windows 下双击仓库根目录的 `build.cmd` 即可构建并生成 `pattern-grid.zip`。脚本会在构建结束后保留窗口，便于查看结果。命令行执行时可跳过暂停。

```powershell
.\build.cmd --no-pause
.\build.cmd --dev --no-pause
```

脚本使用 PATH 中的 Cargo，并在有 rustup 时准备 `wasm32-unknown-unknown` 目标。构建成功后，脚本用 Windows 自带的 `tar.exe` 在项目根目录生成 `pattern-grid.zip`。`--dev` 选项使用 `wasm-dev` 配置（`opt-level = 1`、关闭 LTO、开启增量编译）以加速本地迭代；默认构建仍使用完整 `release` + fat LTO 配置。以下命令可以手动构建插件文件。仓库的 `Cargo.lock` 固定了依赖版本。

```sh
rustup target add wasm32-unknown-unknown
cargo run --release --locked -p xtask
cargo run --release --locked -p xtask -- --dev
```

`xtask` 和插件 WASM 都使用 `release` 配置构建。`xtask` 按 `wit/plugin.wit` 将优化后的核心模块封装为 WebAssembly 组件并校验，再更新根目录的 `pattern-grid.wasm` 和 `target/pattern-grid` 下的插件文件。在 SolidCraft 中可选择根目录的 `pattern-grid.zip` 安装。ZIP 内部结构如下。

```text
├── pattern-grid.wasm
├── plugin.json
├── README.md
└── icons/
    └── pattern-grid.svg
```

SolidCraft 不链接 WASI。单独执行 `cargo build --target wasm32-unknown-unknown` 只生成核心模块，仍须封装为组件。预览与正式执行都通过 `sketch.insert_dxf` 提交内存中的内联 DXF 文本（SolidCraft nightly 已免 `file` 命令组权限），插件无需申请任何文件或命令组权限。

## 验证

```sh
cargo fmt --all --check
cargo test --locked
cargo clippy --locked --workspace --all-targets -- -D warnings
```

构建发布包后，用 PowerShell 7 和本机 SolidCraft CLI 验证建模结果。若 CLI 已在 PATH 中，可以省略 `-Cli`。

```powershell
./tests/solidcraft.ps1 -Cli "C:\path\to\solidcraft-cli.exe"
```

脚本在 `target/smoke` 中建立独立的临时插件目录和测试实体，通过 `plugin test` 在真实宿主上运行十一种平面图案、圆柱包覆、球面同心圆切深和双面直投凸起。基准文件 `tests/reference.json` 记录 TypeScript 迁移测试和 Kumiko 居中布局的结果，比较单元数、处理面数、实体数、体积、面数和边数。同心圆贯穿测试单独检查开口数量、体积和面数，球面切深测试检查凹槽底面的半径。切换几何内核版本时，拓扑划分可能发生变化，更新基准前应检查模型。

### 自由曲面和高密度对照

使用 Python 3.9 以上版本的标准库和 SolidCraft CLI。先运行上面的构建命令，再从项目根目录执行。第二条命令可单独复测指定样例。

```powershell
python tests/compare.py --cli "C:\path\to\solidcraft-cli.exe"
python tests/compare.py --cli "C:\path\to\solidcraft-cli.exe" --cases bend_dense cap
```

脚本在 `target/compare-*/` 下保存基础模型、命令、CLI 原始输出和 `results.json`。每个版本都从同一个未加工的 `.sc` 文件开始，分别安装到独立目录。若旧版冰裂纹耗尽默认 fuel，脚本保留报错并仅在临时 TS 副本上将上限调至 150 亿以测量完整模型。发布包仍使用 50 亿上限。测试结果与两个已知行为差异见[实机对照报告](tests/COMPARISON.md)。

## 运行流程

- `src/params.rs` 负责参数校验、默认值和选面种子混合。每次调用都创建新的宿主状态，预览与确认共享确定性的几何计算。
- `src/host.rs` 封装命令、错误、进度、取消和调用计数。每次点分类最多 256 点。宿主对命令、进度和日志计数，常规建模预算为 248 次，余量留给收尾与提示。
- `src/surface/` 分析原始拓扑并规划草图。平面和圆柱使用裁剪与点分类。圆锥、球和环面使用自适应排环。自由曲面依次尝试旋转轮廓、管状放样、拉伸侧壁和通用分带。多面共用拓扑及截面缓存。
- `src/math.rs`、`src/cells/` 与 `src/cells.rs` 提供几何、格点、Voronoi 及裁剪。`src/ice_ray/` 负责带标记的 Voronoi、T 形连接优化、直线拟合和周期拼接。
- `src/sketch.rs` 负责内联 DXF 编码与分块发送：预览和正式执行共用同一条路径，按实体边界拆分为每批最多 500,000 字节的文本块，首块直接带 `plane` 创建草图并用 `LWPOLYLINE` bulge 保持圆弧精确。
- `src/apply.rs` 在所有选面完成分析后按任务流式发送草图并执行压印、拉伸和圆周阵列，按面分组并一次隐藏草图。返回值中的 `faces_processed`、`rings` 和 `total_cells` 反映实际完成量。宿主返回建模错误时向上报告，避免把失败特征计入成功结果。

原版实现、构建文件、接口及迁移前的组件保留在 `old_ts/`。需要重新构建对照组件时可在该目录执行 `npm ci` 和 `npm run build`。Rust 构建不依赖 Node.js。

## 迁移基准

以下数据来自 SolidCraft CLI 0.68.0 的本地独立测试，参数与上面的回归脚本一致。表中 fuel 为宿主报告的 `usage.fuel_consumed`，调用次数为 `usage.host_calls`。两者分别反映客体指令消耗和宿主调用预算，不能直接推算几何内核耗时。

| 样例 | 单元数 | TypeScript fuel | Rust fuel | 宿主调用次数（旧版 → Rust） |
| --- | ---: | ---: | ---: | ---: |
| 平面圆孔 | 22 | 51,249,713 | 1,323,648 | 16 → 13 |
| 圆柱圆孔 | 22 | 47,732,973 | 1,623,027 | 19 → 15 |
| 平面冰裂纹 | 20 | 387,798,432 | 6,133,508 | 16 → 13 |
| 双面方形凸起 | 50 | 101,782,121 | 2,744,972 | 28 → 19 |

正式执行仍受宿主的 64 MiB 内存、50 亿 fuel 和 256 次调用限制。高密度模型的候选单元会在最终裁剪和数量限制之前生成，极端输入仍有可能耗尽预算。多面或多环操作接近调用上限时会发出警告并停止继续绘制，请检查返回的完成数量。
