# KanVibe 贡献指南

[EN](../CONTRIBUTING.md) | [KO](./CONTRIBUTING.ko.md)

感谢您对 KanVibe 的关注！本指南将帮助您开始贡献。

---

## 开发环境设置

### 前置要求

- Rust stable 及 `rustfmt`、`clippy`（edition 2024）
- [cargo-nextest](https://nexte.st/)
- Herdr、tmux 或 zellij（用于终端功能）
- 仅 Linux：GPUI 与 WebKitGTK 开发包，例如 Ubuntu：
  `pkg-config libfontconfig-dev libfreetype-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev libwebkit2gtk-4.1-dev`

### 开始

```bash
# 克隆仓库
git clone https://github.com/rookedsysc/kanvibe.git
cd kanvibe

# 从源码启动桌面应用（debug 构建，开发数据库）
cargo run -p kanvibe-app
```

源码构建（debug 和 release）使用开发数据目录和 hook 端口 `19736`。参见[运行桌面应用](../CONTRIBUTING.md#running-the-desktop-app)（英文）。

在 macOS 上，`cargo run` 启动的是不在应用包内的二进制文件，因此不会显示桌面通知。要在 debug 构建中看到通知，请运行 `packaging/macos/run-dev-bundle.sh`（应用参数放在 `--` 之后）。它会把 debug 二进制文件放入 bundle ID 为 `com.kanvibe.desktop.dev` 的 `target/debug/KanVibe-Dev.app`，并使用同一个开发数据目录打开。

### 发布构建

```bash
# Linux：在 dist/ 生成 tarball 和 .deb（--verify 解包后启动一次进行确认，
# --allow-missing-agents 跳过本机无法构建的远程 agent 目标）
packaging/linux/build-linux.sh --verify

# macOS：签名并公证的 KanVibe.app 与 dist/KanVibe-${version}.dmg
packaging/macos/build-macos.sh
```

两个脚本都以 `packaged` cargo feature 构建 `kanvibe-app`。只有该二进制使用已安装应用的数据目录和 hook 端口 `9736`；不带该 feature 的 `cargo build --release` 作为源码构建运行（`<appData>/kanvibe-dev`，端口 `19736`）。

版本号取自根目录 `Cargo.toml` 的 `workspace.package.version`。`build-macos.sh` 从环境变量或 `.env.example` 中列出的键读取签名凭据；`--unsigned` 可在没有凭据时进行本地构建检查。

- macOS 输出：`dist/KanVibe-${version}.dmg`
- Homebrew cask：更新 `Casks/kanvibe.rb`

---

## Pull Request 指南

### 提交前检查

1. **所有检查必须通过：**
   ```bash
   cargo fmt --all --check                                  # 格式
   cargo clippy --workspace --all-targets -- -D warnings    # Lint
   cargo nextest run --workspace                            # 测试
   cargo build --workspace --release                        # 发布构建
   ```

2. **附上工作截图或 GIF** 展示您的更改。没有功能运行视觉证据的 PR 将不会被合并。

3. **遵循现有代码风格。** 项目使用：
   - `crates/` 下的 Rust workspace（按层划分的 crate：`kanvibe-domain`、`kanvibe-db`、`kanvibe-services`、`kanvibe-app` 等）
   - 使用语义主题令牌（`crates/kanvibe-app/src/theme.rs`）的 GPUI 视图
   - 所有面向用户的字符串放在 `messages/*.json`
   - 通过 `rusqlite` 访问的内置 SQLite（`kanvibe-db`）

### PR 流程

1. Fork 仓库
2. 从 `main` 创建功能分支
3. 进行更改
4. 运行所有检查（见上文）
5. 使用 [Conventional Commits](https://www.conventionalcommits.org/) 格式提交
6. Push 并创建 Pull Request
7. 附上功能运行的截图/GIF

### 提交消息格式

```
feat(scope): 添加新功能
fix(scope): 修复特定错误
docs: 更新文档
refactor(scope): 代码重构
```

---

## 国际化（i18n）

所有面向用户的字符串都需要翻译。添加或修改 UI 文本时：

1. 在 `messages/ko.json` 中添加键/值
2. 在 `messages/en.json` 和 `messages/zh.json` 中添加翻译
3. 在视图中通过 `kanvibe_domain::i18n`（`Translator::translate` 或 `translate`）读取

---

## 数据库更改

KanVibe 使用内置 SQLite 数据库（`crates/kanvibe-db`）。修改表结构时：

1. 在 `crates/kanvibe-db/src/migrations/mod.rs` 的 `MIGRATIONS` 中添加迁移
2. 更新 `crates/kanvibe-db/src/schema/` 中的幂等 schema 修复，使旧数据库也达到相同的 schema

---

## 文档更新

当进行影响用户体验的更改时，请同时更新相应文档：

| 更改内容 | 需要更新 |
|----------|----------|
| 功能或 UI | `docs-site/content/{en,ko,zh}/*.mdx`。docs-site 首页文案（`docs-site/components/landing/*.mjs`）变化时，运行 `node docs-site/scripts/generate-readme.mjs` 重新生成 `README.md`、`docs/README.ko.md`、`docs/README.zh.md`，不要手动编辑这三个文件 |
| 贡献流程 | `docs/CONTRIBUTING.md`、`docs/CONTRIBUTING.ko.md`、`docs/CONTRIBUTING.zh.md` |
| 环境变量 | `.env.example` + 所有 CONTRIBUTING 文件的开发者参考 |
| Hook API | 所有 CONTRIBUTING 文件的 AI 代理 Hooks 部分 |

三种语言版本（EN、KO、ZH）必须同时更新。

---

## 下一步 & 路线图

### Gemini Hooks / Codex Hooks 支持（开发中）

目前，KanVibe 支持 **Claude Code Hooks** 进行自动状态追踪。**Gemini Hooks** 和 **Codex Hooks** 支持已计划并正在开发中。

如果您对多代理 hook 支持有更好的方向或架构想法，请先开启 [Discussion](https://github.com/rookedsysc/kanvibe/discussions)。我们希望在实现之前共同找到最佳方向。

### 令牌使用量仪表板

下一个主要功能目标是**令牌使用量追踪仪表板** - 监控各任务和会话的 AI 代理令牌消耗。

### 如何提出新功能

对于重大更改或新功能：
1. 在 [Discussion](https://github.com/rookedsysc/kanvibe/discussions) 中分享您的想法
2. 获取社区和维护者的反馈
3. 方向达成一致后，创建 Issue 并提交 PR

---

## 开发者参考

README 改为产品介绍后，以下内容移到了本指南。行为变化时请在本指南中更新。源码运行与数据目录见[英文指南](../CONTRIBUTING.md#running-the-desktop-app)。

### AI 代理 Hooks - 自动状态追踪
KanVibe 与 **Claude Code Hooks**、**Gemini CLI Hooks**、**Codex CLI** 和 **OpenCode** 集成，自动追踪任务状态。任务通过 5 个状态进行管理：

| 状态 | 说明 |
|------|------|
| **TODO** | 任务创建时的初始状态 |
| **PROGRESS** | AI 正在主动处理任务 |
| **PENDING** | AI 提出后续问题，等待用户回复（仅 Claude Code 支持） |
| **REVIEW** | AI 已完成工作，等待审查 |
| **DONE** | 任务完成 — 删除任务前保留分支、worktree 和终端会话 |

#### Claude Code
```
用户发送提示词              → PROGRESS
AI 追问 (AskUser)          → PENDING
用户回答                    → PROGRESS
AI 完成响应                 → REVIEW
```

#### Gemini CLI
```
BeforeAgent（用户提示词）    → PROGRESS
AfterAgent（代理完成）       → REVIEW
```

> Gemini CLI 没有与 Claude Code 的 `AskUserQuestion` 对应的事件，因此不支持 PENDING 状态。

#### Codex CLI
```
UserPromptSubmit              → PROGRESS
PermissionRequest（仅 Bash）  → PENDING
PreToolUse（仅 Bash）         → PROGRESS
Stop                          → REVIEW
```

KanVibe 现在使用 Codex 当前的 lifecycle hooks 方案：`.codex/hooks.json` 加上 `.codex/config.toml` 中的 `[features].hooks = true`：

- https://developers.openai.com/codex/hooks
- https://developers.openai.com/codex/config-reference

Codex 只会在受信任的项目/worktree 路径中加载 project-local `.codex/` hooks。如果任务运行在生成的 worktree 中，需要先在 Codex 中信任该 worktree，local hook 文件才会触发。

> 当前 Codex 的 `PermissionRequest` 和 `PreToolUse` matcher 仍然限定在 Bash 场景，因此这里的 `PENDING` 表示等待审批，而不是所有类型的对话追问。

#### OpenCode
```
用户发送消息 (message.updated, role=user) → PROGRESS
AI 提问等待 (question.asked)              → PENDING
用户回答问题 (question.replied)           → PROGRESS
会话空闲 (session.idle)                   → REVIEW
```

OpenCode 使用自己的[插件系统](https://opencode.ai/docs/plugins/)，而非 shell 脚本 hooks。KanVibe 在 `.opencode/plugins/kanvibe-plugin.ts` 生成 TypeScript 插件，通过 `@opencode-ai/plugin` SDK 订阅 OpenCode 的原生事件 hooks（`message.updated`、`question.asked`、`question.replied` 和 `session.idle`）。状态更新在进程内处理，无需启动外部 shell 命令。

通过 KanVibe 目录扫描注册项目或创建带有 worktree 的任务时，所有代理 Hook 会**自动安装**。也可以在任务详情页面中单独安装。

| 代理 | Hook 目录 | 配置文件 |
|------|----------|---------|
| Claude Code | `.claude/hooks/` | `.claude/settings.json` |
| Gemini CLI | `.gemini/hooks/` | `.gemini/settings.json` |
| Codex CLI | `.codex/hooks/` | `.codex/config.toml`, `.codex/hooks.json` |
| OpenCode | `.opencode/plugins/` | 插件自动发现 |

#### 浏览器通知

AI 代理 Hooks 触发的任务状态变更会发送**浏览器通知**，显示项目名称、分支名称和新状态。**点击通知可直接跳转到对应任务详情页面**。

- **实时通知** — 任务状态变更时立即收到通知
- **后台模式** — KanVibe 不在焦点时也能收到通知
- **智能导航** — 点击通知 → 任务详情页面（保持当前语言）
- **可配置** — 按项目启用/禁用，并可按状态筛选（PROGRESS、PENDING、REVIEW、DONE）

设置：首次访问时请允许浏览器通知权限。在**项目设置** → **通知**中配置筛选条件。

#### Hook API 端点

| 端点 | 方法 | 说明 |
|------|------|------|
| `/api/hooks/status` | POST | 通过 `taskId` + `status` 更新任务状态；如果目标不存在，则只发送浏览器通知并返回 `404`，不会修改状态。需要 `.kanvibe/targets.json` 中的 `Authorization: Bearer <任务令牌>`，否则返回 `401` |

### 技术栈

| 类别 | 技术 |
|------|------|
| 桌面应用 | Rust workspace（`crates/`）+ GPUI（`gpui-kit`） |
| 数据库 | SQLite + rusqlite（`kanvibe-db`） |
| Hook / 移动端服务器 | hyper + rustls，在应用进程内运行（`kanvibe-server`） |
| 终端 | alacritty_terminal + portable-pty（`kanvibe-terminal`） |
| Markdown / Mermaid | 原生渲染器（`kanvibe-markdown`、`kanvibe-diagram`） |
| HTML 预览 | gpui-webview（macOS WKWebView，Linux WebKitGTK） |
| SSH | system ssh binary |
| 国际化 | `messages/*.json`（`kanvibe-domain` i18n） |
| 桌面打包 | `packaging/linux/build-linux.sh`（tarball、.deb）、`packaging/macos/build-macos.sh`（.app、DMG） |
| 移动端 | Flutter + xterm.dart |

---

## 许可证

通过为 KanVibe 做出贡献，您同意您的贡献将根据 [AGPL-3.0 许可证](../LICENSE) 进行许可。
