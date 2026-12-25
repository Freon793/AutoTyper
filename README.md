<div align="center">

# AutoTyper

**Windows 逐字符输入助手 · 文本片段 · Markdown 转纯文本**

[![Rust 1.88+](https://img.shields.io/badge/rust-1.88+-dea584.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Platform: Windows](https://img.shields.io/badge/platform-Windows-lightgrey.svg)](https://www.microsoft.com/windows)
[![CI](https://github.com/Freon793/AutoTyper/actions/workflows/ci.yml/badge.svg)](https://github.com/Freon793/AutoTyper/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Freon793/AutoTyper)](https://github.com/Freon793/AutoTyper/releases/latest)

[English](docs/README_EN.md) · [中文](README.md) · [使用手册](docs/USAGE.md) · [需求规格](docs/SPEC.md) · [更新日志](CHANGELOG.md)

</div>

---

## 项目简介

AutoTyper 将文本、文件或常用片段逐字符发送到 Windows 输入框。你可以在倒计时期间切换到目标窗口，独立设置每个字符和每行之间的延迟。发送过程不使用剪贴板。

**当前源码版本 [v2.1.1](CHANGELOG.md)** 修复了首行缩进丢失、末尾多出回车和部分生僻字、Emoji 乱码的问题。投递失败时，程序会停止并显示已发送字符数。GUI 会自动保存四项输入设置。

v2.0 起使用 **Rust** 构建单文件 EXE。原 Python 实现归档于 [`legacy-python/`](legacy-python/)。

## 快速开始

### 方式一：下载 EXE（推荐）

从 [GitHub Releases](https://github.com/Freon793/AutoTyper/releases) 下载最新版 `AutoTyper-vX.Y.Z-win64.exe`，双击即可运行。

发行版由 GitHub Actions 根据版本标签构建。请核对下载文件的版本号，如需使用尚未发布的源码版本，可按下方步骤构建。

### 方式二：源码构建

环境要求：

- Windows 10 / 11
- [Rust](https://rustup.rs/) 1.88 或更高版本（Windows x64 MSVC，按锁定依赖要求，实测 1.98.1）

```bash
git clone https://github.com/Freon793/AutoTyper.git
cd AutoTyper
cargo build --release --locked
# 产物：target\release\AutoTyper.exe
```

### 使用方式

GUI 模式（推荐）：

```bash
AutoTyper.exe
```

CLI 模式：

```bash
# 直接输入文本
AutoTyper.exe --cli --text "Hello, World!"

# 从文件读取
AutoTyper.exe --cli --file answer.py

# 自定义参数
AutoTyper.exe --cli --file answer.py --interval 0.02 --countdown 3

# 输入 AI 输出的 Markdown 文件，先转为纯文本
AutoTyper.exe --cli --file answer.md --strip-markdown

# 使用已保存的文本片段
AutoTyper.exe --cli --snippet "常用代码段"
AutoTyper.exe --cli --list-snippets
```

开发调试可直接用 `cargo run`（GUI）或 `cargo run -- --cli --text "..."`（CLI）。

完整参数说明见[使用手册](docs/USAGE.md)。

## 功能特性

| 功能 | 说明 |
|------|------|
| 字符级注入 | `PostMessageW(WM_CHAR)` 逐字符输入，按 UTF-16 发送，支持生僻字和 Emoji |
| 速度可调 | 字符间隔 5–100ms，行间延迟独立配置 |
| 倒计时启动 | 可配置倒计时，预留切换目标窗口的时间 |
| 紧急停止 | GUI 点击「停止」，CLI 按 `Ctrl+C`。也可启用鼠标移至主屏幕四角停止 |
| 双模式 | 图形界面（egui）与命令行 |
| 文本片段管理 | GUI 保存、导入和导出片段，CLI 列出或按名称使用片段 |
| Markdown 转纯文本 | 一键去掉 AI 输出内容里的 Markdown 记号（表格按显示宽度对齐、LaTeX 白名单转换），用于不支持 Markdown 的输入框 |
| 配置持久化 | GUI 调整的参数自动保存在 `config.json` |
| 原生 Win32 FFI | 手写 FFI 声明，不依赖 windows crate，二进制体积小 |

## 项目结构

```
AutoTyper/
├── .github/
│   ├── ISSUE_TEMPLATE/        # Issue 模板（Bug 报告 / 功能建议）
│   └── workflows/
│       ├── ci.yml             # 持续集成：push / PR 时运行 cargo fmt --check 与 cargo test
│       └── release.yml        # 发行：推送版本标签时构建 EXE 并发布到 GitHub Releases
├── src/
│   ├── main.rs                # 统一入口（--cli 开关，release 为 windows 子系统）
│   ├── lib.rs                 # 库根（Windows 平台门禁、版本号）
│   ├── win32.rs               # Win32 FFI 声明（PostMessageW / 控制台 / 紧急停止检测）
│   ├── engine.rs              # 输入引擎（WM_CHAR / VK_RETURN / VK_TAB 注入循环）
│   ├── cli.rs                 # CLI 参数解析与运行流程
│   ├── gui.rs                 # GUI 界面（egui/eframe）
│   ├── markdown.rs            # Markdown 转纯文本（零依赖手写转换器）
│   └── config.rs              # 配置文件管理（serde + 顺序保持）
├── tests/
│   └── window_injection.rs    # 端到端测试：真实隐藏窗口探针验证消息序列
├── legacy-python/             # v1.x Python 实现归档（tkinter + pytest）
├── docs/
│   ├── README_EN.md           # 英文 README
│   ├── USAGE.md               # 使用手册
│   └── SPEC.md                # 需求规格
├── Cargo.toml                 # Rust 项目清单（版本号的唯一来源）
├── config.example.json        # 配置模板（运行时自动生成 config.json）
├── CHANGELOG.md               # 版本更新日志
└── LICENSE                    # MIT 许可证
```

## 配置说明

首次运行时会在当前工作目录自动生成 `config.json`（默认值同 `config.example.json`）。该文件保存用户本地数据，不纳入版本控制。

```json
{
  "interval": 0.01,
  "line_delay": 0.05,
  "countdown": 5,
  "failsafe": true,
  "snippets": {}
}
```

| 参数 | 类型 | 默认值 | 说明 |
|------|------|--------|------|
| `interval` | float | `0.01` | 字符间隔（秒） |
| `line_delay` | float | `0.05` | 行间延迟（秒） |
| `countdown` | int | `5` | 启动前倒计时（秒） |
| `failsafe` | bool | `true` | 启用鼠标紧急停止 |
| `snippets` | object | `{}` | 已保存的文本片段，格式 `{名称: 内容}` |

升级时可沿用原有 `config.json`。GUI 会保存字符间隔、行间延迟、倒计时和紧急停止开关。配置写入时先生成临时文件，再替换原件。遇到无法解析的配置时，程序使用默认值并保留原文件。

## 工作原理

```
用户启动 → 倒计时并切换窗口 → 确定目标 → engine.rs
                                           │
                                           ▼
                               user32::PostMessageW(
                                   hwnd,    // 目标窗口句柄
                                   WM_CHAR, // 0x0102
                                   char,    // UTF-16 码元
                                   1        // lParam
                               )
```

倒计时结束时，若前台窗口中获得焦点的是原生 EDIT 子控件，则向它发送文本。原生 EDIT 直接接收回车与制表符，其他目标继续使用成对的 `WM_KEYDOWN` 和 `WM_KEYUP` 消息。

进度按归一化换行后的 Unicode 标量值计数。投递失败会停止并报告已发送数量，CLI 返回 `4`。投递成功后仍应核对目标程序中的实际内容，目标可能有长度限制或忽略消息。

## 发行版构建

仓库中不包含任何二进制产物。EXE 由 GitHub Actions 自动构建并发布：

1. 确认版本号一致（`Cargo.toml` 中的 `version`）
2. 推送版本标签：

   ```bash
   git tag v2.1.1
   git push origin v2.1.1
   ```

3. `release.yml` 工作流在 windows-latest 上先运行 `cargo test`，再执行 `cargo build --release`，产物 `AutoTyper-v2.1.1-win64.exe` 自动发布到 GitHub Releases

本地手动构建：

```bash
cargo build --release
```

产物位于 `target\release\AutoTyper.exe`（`target/` 已被 `.gitignore` 排除）。release 构建启用 LTO 与符号剥离，且为 windows 子系统（GUI 模式无控制台窗口；CLI 模式自动接回父终端输出）。

## 运行测试

```bash
cargo test
```

v2.1.1 共 112 项测试，含 101 项单元测试和 11 项 Windows 集成测试。

- 引擎、配置与 Markdown 转换的单元测试（`src/` 内嵌，仅使用隔离的隐藏测试窗口）
- CLI 解析与输出的单元测试（互斥组、退出码、片段列表、进度条渲染）
- 端到端注入测试（`tests/window_injection.rs`：创建真实隐藏窗口作为探针，验证 `WM_CHAR` / `WM_KEYDOWN` / `WM_KEYUP` 的完整消息序列、UTF-16 码元和原生多行编辑框中的最终文本）

CI 状态由 GitHub Actions 在 Windows 环境自动验证（见 `.github/workflows/ci.yml`）。

## 注意事项

- 仅支持 Windows 系统（依赖 `user32.dll`）
- 输入前请确保目标窗口已获取焦点
- 建议字符间隔不低于 10ms，避免丢字
- 本工具仅供学习和合法用途

## 贡献指南

欢迎提交 Issue 和 Pull Request：

1. Fork 本仓库
2. 创建特性分支（`git checkout -b feature/amazing-feature`）
3. 提交更改（`git commit -m 'feat: add amazing feature'`）
4. 推送分支（`git push origin feature/amazing-feature`）
5. 提交 Pull Request

提交前请确保 `cargo fmt --check` 与 `cargo test` 通过。

## 许可证

本项目基于 [MIT](LICENSE) 许可证开源。

---

<div align="center">

如果这个项目对你有帮助，欢迎点一个 Star 支持。

</div>
