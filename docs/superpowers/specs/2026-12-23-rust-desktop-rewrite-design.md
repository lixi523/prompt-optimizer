# Rust Desktop Rewrite Design

- **状态**：已批准设计基线
- **日期**：2026-12-23
- **目标产品**：仅 Windows 桌面端
- **技术目标**：纯 Rust 原生 GUI（Iced）、Core 全量 Rust 化、独立 CLI 骨架
- **首要验收标准**：功能与数据兼容优先

## 1. 背景与评估基线

本设计基于 2026-12-23 对仓库执行的 `rust-anything analyze --whole-app` 静态分析，以及项目现状核对。

评估基线：

- 8 个 workspace 包、741 个源文件、558 个测试文件、152,036 行代码、160 个迁移单元。
- `ready` 67 个、`caution` 43 个、`blocked` 2 个、`keep` 48 个。
- `@prompt-optimizer/core` 约 45,637 行，42 个 ready、28 个 caution。
- `@prompt-optimizer/ui` 约 91,586 行，43 个单元被标记为 `keep`，且当前 UI 包含 196 个 Vue 组件。
- 桌面主进程当前使用 Electron、Node 服务、SQLite 和大量 IPC；renderer 的图片资产使用 IndexedDB。
- 2 个 blocked 单元均为 `scripts/` 相关脚本，原因是动态代码；不属于桌面运行时迁移范围。

本设计取代此前“保留 Vue 前端、仅局部 Rust 化”的备选方案。最终版本不再包含 Vue、Electron、Web、Chrome 扩展、Docker、Vercel 或 MCP 运行时。

## 2. 目标

1. 在 Windows 上交付纯 Rust 原生桌面应用，不依赖 Electron、Chromium、Node.js 或 WebView。
2. 将现有 TypeScript Core 的业务能力全量迁移到 Rust，最终不保留 TypeScript Core 运行时。
3. 保留独立的 `po-cli` 骨架；首期只提供二进制入口、帮助和版本信息，不实现业务命令集。
4. 保持现有结构化数据、导入导出格式、主要工作区行为和用户操作路径的兼容。
5. 移除自动更新、代理设置、ChatGPT 订阅登录、MCP 和交互式 HTML 预览等已确认不再需要的范围。

## 3. 非目标与明确移除项

以下能力从最终产品中移除，不作为兼容目标：

- Vue UI、Electron 主进程/preload、Web 应用、Chrome 扩展、Docker 和 Vercel 部署。
- MCP Server、MCP 协议工具、浏览器 MCP 桥接、WebSocket 会话、MCP 资源传输。
- 自动更新器及更新提示、更新配置。
- 系统代理、手动代理及相关网络设置。
- ChatGPT 订阅 OAuth 登录和 `chatgpt-subscription` 模型提供商。
- Markdown 结果中的交互式 HTML/JavaScript 预览。
- macOS、Linux 和 Windows ARM64 交付；本轮仅以 Windows x64 为验收目标。
- 完整的 CLI 业务命令集；CLI 目前仅为骨架。

## 4. 已确认决策

| 决策项 | 决策 |
| --- | --- |
| 交付形态 | 仅 Windows Desktop |
| GUI 技术 | 纯 Rust 原生 GUI，Iced 为选定目标 |
| Core | 最终全量 Rust 化，不保留 TS Core 运行时 |
| CLI | 保留独立 `po-cli` 骨架，业务命令后续再定义 |
| 数据策略 | 功能与数据兼容优先 |
| Markdown | 静态 Markdown，不执行 HTML/JS |
| MCP | 完全移除 |
| 桌面能力 | 保留文件对话框与剪贴板；移除自动更新、代理、ChatGPT 订阅 |
| 旧版本角色 | 旧 Electron 应用仅作为行为对照和一次性迁移工具 |

## 5. 架构

### 5.1 独立 Rust workspace

工作区位于仓库根目录的 `rust/`，与现有 pnpm workspace 隔离。

```text
rust/
├── Cargo.toml
├── .gitignore
└── crates/
    ├── po-core/
    ├── po-storage/
    ├── po-providers/
    ├── po-desktop/
    └── po-cli/
```

### 5.2 Crate 职责

- `po-core`
  - 领域模型、错误类型、配置和校验。
  - 模板、提示词优化/迭代/测试、变量、上下文、历史、收藏、评估、Arena、图像/视频领域规则。
  - 定义存储和 provider 的 trait；不得依赖 UI、文件系统、网络或具体数据库。
- `po-storage`
  - SQLite 兼容存储、逻辑存储键读写、事务、迁移标记。
  - 图片/文件资产目录、资产索引、完整备份导入导出。
  - 旧版 SQLite/资源包校验；不依赖 UI。
- `po-providers`
  - LLM、图像、视频提供商 HTTP 适配。
  - 流式响应、工具调用、多模态输入、取消和错误映射。
  - 直接连接提供商；不实现代理和 ChatGPT 订阅登录。
- `po-desktop`
  - Iced 应用入口、窗口、工作区状态、主题、i18n、快捷键。
  - 原生文件对话框、文本/图片剪贴板、Windows 打包集成。
  - 组合 `po-core`、`po-storage`、`po-providers`。
- `po-cli`
  - 独立二进制骨架，复用 Core/Storage/Providers 的 crate 依赖。
  - 当前只接受 `--help`/`-h` 和 `--version`/`-V`；无业务子命令；未知命令以退出码 2 失败。

### 5.3 依赖规则

1. 依赖方向保持单向：`po-desktop`/`po-cli` → `po-providers`、`po-storage` → `po-core`。
2. `po-core` 不依赖任何具体存储、网络、UI 或平台库。
3. `po-storage` 通过 `po-core` 的仓储接口实现持久化；不要反向依赖 `po-desktop`。
4. `po-providers` 只通过 Core 定义的类型和接口交换数据。
5. 不在 `po-desktop` 中堆积可直接迁移到 Core 的业务逻辑。
6. Workspace 默认 `unsafe_code = "deny"`；确需平台调用时使用安全封装并保留审查记录。

### 5.4 运行时模型

- Iced 使用 Elm 式状态流：`State → Message → update → view`。
- 工作区状态与全局状态分离；每个工作区定义自己的 `Message` 和更新逻辑。
- 长耗时任务使用异步任务/订阅执行；流式输出通过通道回传消息。
- 取消操作使用明确的取消信号；窗口关闭时停止活跃请求并保存必要的会话草稿。
- SQLite 访问在专用工作线程或受控阻塞任务中执行，避免阻塞 UI 事件循环。

## 6. Core 全量 Rust 化范围

### 6.1 需要迁移的领域

以下领域从 `packages/core/src/services/` 盘点后迁移到 `po-core`/`po-storage`/`po-providers`：

- 模型管理：`model`、`image-model`、`video-model`。
- 提示词：`prompt`、`template`、`prompt-model`、`context`。
- 测试与评估：`evaluation`、`arena`、`compare`、`text-comparison`。
- 数据资产：`favorite`、`history`、`data`、`preference`。
- 媒体：`image`、`image-understanding`、`video`。
- 变量：`variable-extraction`、`variable-value-generation`。
- 公共能力：`shared`、`utils`、`constants`、`types`。
- 存储：`storage` 中的 SQLite、文件/资产能力和兼容迁移逻辑。

每个领域迁移时保留原有输入校验、错误分类、取消语义和持久化副作用，不把多个领域合并成一个巨型模块。

### 6.2 不迁移的模块

以下 MCP/桥接专用模块随 MCP 移除，不进入 `po-core`：

- `mcp-business`、`desktop-runs`、`asset-reader`。
- `browser-bridge`、`bridge-protocol`、`desktop-comparison`（若依赖盘点确认仅服务于 MCP 比较协议）。
- MCP 相关 Electron proxy、浏览器 bridge UI 和协议 DTO。

### 6.3 Provider 迁移边界

- 保留现有基于 API Key 的文本、图像、视频提供商，以及 OpenAI 兼容/本地服务配置。
- 保留现有自定义模型环境变量语义；Rust 桌面端需要明确环境变量加载顺序和自定义模型参数解析。
- 移除 `chatgpt-subscription` 登录、OAuth storage、订阅模型同步；移除 Chrome 内置模型 provider。
- 首期 PoC 以 OpenAI 兼容的流式文本请求验证边界。迁移清单以现有 `packages/core/src/services/model/defaults.ts` 和 adapter 目录中基于 API Key 的 provider 为准，排除 `chatgpt-subscription` 与 `chrome-built-in`；M0/M1 只确定迁移批次顺序。
- 所有 provider 都需要录制/回放或本地 mock 契约测试；真实 API 测试必须由环境变量显式开启，不能默认访问付费服务。

### 6.4 行为兼容原则

- `PromptRecord`、收藏、模板、偏好、上下文、`prompt-model/v1` 等持久化字段保持可读可写。
- 历史链版本规则、收藏分类/标签规则、模板内置/自定义优先级、变量替换规则保持行为一致。
- 删除和批量写操作保持原子性；失败时不得留下半写入状态。
- TypeScript 实现作为迁移期 oracle；每个模块完成后使用现有测试向量、VCR fixture 和 `rust-anything record/diff/fuzz/gate` 验证，再切换调用方。
- 迁移期允许旧 TS 测试继续存在用于对照；最终发布前移除旧运行时和相关依赖。

## 7. 存储与数据迁移

### 7.1 现状

- 桌面结构化数据位于 `prompt-optimizer-data.sqlite`。
- 表结构为 `storage_kv(key, value)` 和 `storage_metadata(key, value)`；业务数据以 JSON 文档保存在逻辑键下。
- 核心逻辑键包括：`models`、`image-models`、`user-templates`、`prompt_history`、`favorites`、`favorite_categories`、`favorite_tags`、`ctx:store`、`pref:*`。
- 旧桌面图片资产位于 Electron renderer 的 IndexedDB：`PromptOptimizerImageDB`、`PromptOptimizerFavoriteImageDB`。
- 旧版 JSON 存储文件名为 `prompt-optimizer-data.json`，已有迁移逻辑。

### 7.2 目标存储

- 结构化数据第一阶段继续使用相同 SQLite 表结构、逻辑键和 JSON 字段，不主动改变 schema。
- 新应用使用独立 profile 目录，不与旧 Electron 的 userData 目录混用；Windows 基线目录为 `%APPDATA%\PromptOptimizerRust\`。
- 新应用的图片/文件资产存放在 profile 下 `assets/` 目录；内容按 SHA-256 命名并建立索引，保留旧收藏/提示词资产引用的稳定 ID。
- 完整备份导入导出继续兼容现有资源包格式；新资产目录和 SQLite 数据共同进入迁移校验。
- 迁移元数据单独记录，不能覆盖旧应用的迁移标记；只有新应用自己的校验通过后才写入新标记。

### 7.3 迁移流程

1. 要求旧 Electron 应用退出；新应用首次启动进入迁移向导。
2. 只读定位旧 profile；通过 SQLite 一致性备份或复制数据库及其 WAL 文件获得快照，复制到新 profile。
3. 用户通过旧 Electron 的完整导出功能生成资源包；新应用导入资源包，恢复图片/文件资产并映射资产 ID。
4. 校验历史、收藏、模板、模型配置、偏好、图片数量和内容哈希。
5. 校验通过后写入新 profile 的迁移完成标记，后续启动直接使用新 profile。
6. 旧 profile 保持原样，提供回滚；迁移失败不得删除或覆盖旧数据。

### 7.4 迁移约束

- 不直接解析 Electron IndexedDB/LevelDB；只通过旧应用导出的资源包迁移图片。
- 迁移向导必须可重复执行且幂等；重复导入同一资源包不能产生重复记录。
- 旧应用迁移工具至少保留到 Rust 版本通过完整验收并发布一个稳定版本。
- 迁移相关的 fixture 覆盖：正常 profile、WAL 数据库、旧 JSON profile、空 profile、损坏数据库、缺失图片资源包和不完整资源包。

## 8. 桌面 UI 设计

### 8.1 工作区范围

Iced 界面需要覆盖现有桌面主要工作区：

- 基础模式：system/user。
- 高级模式：多消息、变量模板。
- 上下文模式：上下文消息、变量、工具调用配置。
- 图像模式：文生图、图生图、多图。
- 视频模式：提示词创建、参考视频/媒体展示。
- Arena：多模型并排比较。
- 收藏与模板管理、模型管理、数据管理、设置/主题/语言。

各工作区独立维护状态和消息；共享组件包括输入框、模型选择器、结果面板、差异视图、弹窗、列表和文件选择器。

### 8.2 编辑器与结果展示

- 长文本编辑、变量标记、语法高亮、流式追加、滚动跟随和中文输入法必须在 M0 验证。
- 静态 Markdown 使用 CommonMark/GFM 兼容解析器（PoC 评估 `pulldown-cmark`/`comrak`），支持标题、列表、表格、链接、图片和代码块。
- 原始 HTML 以文本转义显示，不执行脚本、事件属性、iframe 或远程内容中的代码。
- 代码块提供静态语法高亮；不能依赖浏览器 DOM 或 JavaScript 运行时。
- 图片预览使用原生解码和渲染；视频预览在 M3 前单独确定 Windows 媒体后端，若无法满足要求必须变更产品范围，不能静默移除。

### 8.3 文件与剪贴板

- 文件对话框：打开、保存、批量导入导出、选择图片/视频/备份文件。
- 剪贴板：文本复制/粘贴和图片复制/粘贴；剪贴板内容与文件资产导入的边界需在 M0 验证。
- 不保留系统代理设置、自动更新入口、ChatGPT 订阅账户入口和 MCP 连接入口。

### 8.4 主题与国际化

- 复用现有主题 token 的结构，映射到 Iced 样式主题；首期保证浅色/深色和主要强调色可用。
- 保留现有语言资源的中、英、繁中主要文案；资源文件随 Rust 代码管理，避免与已删除的 Vue i18n 运行时耦合。
- 优先保证快捷键、窗口状态、错误提示和成功提示的现有行为。

## 9. CLI 骨架

`po-cli` 当前只包含：

- `po-cli --help`/`-h`。
- `po-cli --version`/`-V`。
- 未知命令或缺失命令返回退出码 2。

不实现模型调用、优化、导入导出等业务命令。后续只有在 Core 和存储行为稳定后，才为明确的使用场景增加命令；CLI 命令不得依赖 Iced 或桌面窗口状态。

## 10. M0 PoC

### 10.1 交付内容

- `cargo check --workspace` 通过，Windows x64 可构建 `po-desktop` 和 `po-cli`。
- Iced 窗口启动并展示基本布局。
- 只读打开旧 SQLite 并加载模型配置列表。
- 配置一个 OpenAI 兼容模型（写入新 profile），发送一次流式优化请求并显示 token。
- 保存一次历史记录并重新读取。
- 静态 Markdown 渲染。
- 中文输入法输入、文件对话框、文本/图片剪贴板验证。

### 10.2 退出标准

- 不发生旧 profile 写入；数据校验通过。
- 流式输出可显示、可取消，错误不导致进程崩溃。
- 中文输入法、长文本编辑和静态 Markdown 满足基本可用性。
- 记录 Windows x64 启动时间、内存占用和二进制/资源体积，作为后续基准。
- 若 Iced 在编辑器、IME、剪贴板或静态 Markdown 上无法满足要求，先做架构评审，不自动切换框架。

## 11. 实施里程碑

1. **M0 PoC**：Iced 窗口、SQLite 只读、模型配置、单模型流式优化、历史、静态 Markdown、IME、文件/剪贴板。
2. **M1 Core 基础**：领域模型、SQLite 兼容存储、迁移校验、基础模式与基础 provider。
3. **M2 功能对齐**：模板、上下文/变量、收藏、评估、Arena、完整 provider 行为对照。
4. **M3 媒体与迁移**：图片/视频工作区、资源资产、完整导入导出、迁移向导。
5. **M4 交付收尾**：Windows 安装器/zip 分发、CLI 骨架、移除旧 Vue/Electron/MCP 运行时和过期文档。
6. **M5 清理**：在稳定版本发布并完成迁移窗口后，移除旧 TypeScript Core 及其依赖、脚本和测试中不再需要的部分。

## 12. 测试与验证

- **Core 行为**：将现有 TypeScript 测试用例和 fixture 转成 Rust 单元/契约测试；对关键服务使用 `rust-anything record → diff → fuzz → gate`。
- **Provider**：每个保留提供商至少覆盖请求构造、流式响应、错误映射、取消、工具调用/多模态边界；真实 API 测试通过显式环境变量开启。
- **存储**：SQLite fixture 测试、原子写/并发写测试、旧 schema 读取测试、导入导出 round-trip、损坏数据处理测试。
- **迁移**：旧 SQLite/WAL/JSON profile、资源包、缺失资产和重复迁移测试。
- **UI**：Iced 状态更新单元测试、关键组件交互测试、Windows 手工验收清单；中文输入法、剪贴板、文件对话框和长文本必须人工验证。
- **构建**：Windows x64 上验证 `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --workspace` 和发布构建。当前工作区骨架创建阶段只要求元数据和 `cargo check` 通过。

## 13. 验收标准

Rust 版本发布前必须满足：

1. Windows x64 安装包/zip 可运行，不依赖 Node、Electron、Vue、WebView 或 MCP。
2. Core 全量 Rust 实现；最终发布不包含 TypeScript Core 运行时。
3. 现有 SQLite 结构化数据可通过迁移向导保留；历史、收藏、模板、模型配置、偏好和资产数量/内容校验通过。
4. 明确保留的功能与现有桌面行为对齐；明确移除的功能不再出现在 UI、菜单、配置或文档中。
5. 文件对话框、文本/图片剪贴板、静态 Markdown、中文输入法和主要工作区通过验收。
6. CLI 骨架可独立启动并正确返回帮助、版本和未知命令退出码。
7. 旧 Electron profile 未被修改，迁移失败可回滚。
8. 旧运行时移除后，仓库构建、测试和文档不再依赖 Vue/Electron/MCP 作为桌面运行路径。

## 14. 风险与待决策事项

- **视频预览**：纯原生 Iced 没有浏览器 `<video>`；M3 前必须确定 Windows 原生媒体后端（Media Foundation、FFmpeg 绑定或其他方案）。无法满足时需提出明确产品变更。
- **编辑器能力**：现有 CodeMirror 的语法高亮、变量插值、自动补全和多行编辑需要原生重建；M0 的体验结果是继续投资 Iced 的决策依据。
- **Markdown 兼容**：`markdown-it` 与 Rust 解析器的方言/HTML 细节不同，需用现有文档 fixture 锁定输出差异。
- **Provider 兼容**：`openai`、`@google/genai`、`@anthropic-ai/sdk` 等没有自动 Rust 映射；需逐提供商验证流式、工具调用、多模态和错误语义。
- **Windows x64/ARM64**：本轮基线为 Windows x64；ARM64 不承诺。若需要 ARM64，应新增平台设计并扩展 CI。
- **安装与分发**：移除自动更新后，继续评估 NSIS 安装器和 zip 分发；签名、卸载残留和升级手工流程需要在 M4 验证。
- **许可合规**：项目使用 AGPL-3.0-only；Iced 及所有选定 Rust 依赖需要补充许可证清单检查，特别是可选 UI/媒体/网络库。

## 15. 旧运行时清理与过渡

- M0-M3 期间保留旧 Electron/TypeScript 代码作为行为对照和迁移工具，不改变旧应用发布通道。
- 新 Rust 桌面应用完成验收并发布一个稳定版本后，再移除 Vue、Electron、Web、扩展、Docker、MCP 相关源码、CI workflow、依赖和文档入口。
- 旧 Electron 迁移工具在弃用窗口内继续可获取，但不再获得新功能或自动更新。
- 清理前需要确认没有脚本、文档或 CI 仍引用已移除的 npm 命令和包路径；清理后更新根 README、docs 索引和发布说明。

## 16. Workspace 约定

- Rust 源码只放在 `rust/` 独立 workspace；不要混入 pnpm workspace。
- 默认启用 `cargo fmt` 和 Clippy 检查；workspace 级 `unsafe_code = "deny"`。
- 新依赖必须说明用途、许可证和平台边界；不为了“未来可能需要”预引入 UI/媒体依赖。
- 业务模块只在对应里程碑中迁移；每个模块的完成定义包含行为测试、错误/取消语义和与旧实现的差异结果。
- 本设计文档是实施计划的上游基线；实施中若发现需要改变范围、平台或已移除能力，先更新本设计并重新评审。
