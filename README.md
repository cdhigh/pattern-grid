# Pattern Grid

SolidCraft 的 Rust 命令插件，入口为 `apply`，接口为 `craft:plugin@0.2.0`。支持六边形、方形、三角形、圆形、正多边形、槽孔、四叶形、组子、冰裂纹和 Voronoi。图案可用于切除或凸起，支持多选面、贴合或直投、整体保留或边缘裁剪。

## 构建和发布

使用带有 Cargo 的稳定版 Rust，首次构建前安装 Wasm 目标。仓库的 `Cargo.lock` 固定了依赖版本。

```sh
rustup target add wasm32-unknown-unknown
cargo run --locked -p xtask
```

`xtask` 构建优化版核心模块，按 `wit/command.wit` 封装并校验 WebAssembly 组件，再更新根目录的 `pattern-grid.wasm`。安装时选择 `target/pattern-grid` 文件夹，保留下列结构。

```text
pattern-grid/
├── pattern-grid.wasm
├── plugin.json
└── icons/
    └── pattern-grid.svg
```

SolidCraft 不链接 WASI。单独执行 `cargo build --target wasm32-unknown-unknown` 只生成核心模块，仍须封装为组件。正式执行需要清单里的 `file` 命令组权限，以便通过 `sketch.insert_dxf` 提交内存中的 DXF 文本。插件不需要授予本地文件夹访问权。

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

脚本在 `target/smoke` 中建立独立的临时插件目录和测试实体，通过 `plugin test` 在真实宿主上运行十种平面图案、圆柱包覆和双面直投凸起。基准文件 `tests/reference.json` 来自原 TypeScript 组件，比较单元数、处理面数、实体数、体积、面数和边数。切换几何内核版本时，拓扑划分可能发生变化，更新基准前应检查模型。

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
- `src/sketch/` 和 `src/sketch.rs` 只规划一次绘制操作。正式执行按实体边界拆分 DXF，每批原文最多 500,000 字节。预览用矩形阵列，每次最多 500 个实例。预算紧张时预览会抽样。
- `src/apply.rs` 在所有选面完成分析后创建草图、压印、拉伸和圆周阵列，按面分组并一次隐藏草图。返回值中的 `faces_processed`、`rings` 和 `total_cells` 反映实际完成量。宿主返回建模错误时向上报告，避免把失败特征计入成功结果。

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
