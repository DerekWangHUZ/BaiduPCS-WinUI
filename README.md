# BaiduPCS-Rust

BaiduPCS-Rust 是一个面向 Windows 的百度网盘第三方客户端。项目由 Rust 后端和原生 WinUI 3 桌面界面组成，不依赖浏览器，也不需要单独部署 Web 服务或 Docker。

| 项目 | 说明 |
| --- | --- |
| 当前版本 | `0.26.1219.0` |
| 支持平台 | Windows 10 1809+ / Windows 11，x64 |
| 桌面界面 | Rust + WinUI 3，基于固定版本 `windows-reactor 0.101.0` |
| 后端 | Rust 1.87+，基于 Axum、Tokio 和 SQLite |
| 数据位置 | `%LOCALAPPDATA%\BaiduPCS-Rust` |
| 许可证 | Apache-2.0 |

> 本项目是非官方客户端。请遵守百度网盘服务条款，并自行评估第三方客户端、网盘风控和数据安全风险。

## 功能

### 账号与登录

- 多账号添加、切换和删除。
- 百度 App 二维码扫码登录，也支持粘贴 Cookie 登录。
- 登录页进入后自动获取二维码；二维码轮询与 Cookie 登录相互独立。
- 登录成功后等待账号列表确认目标 UID，再进入文件页。
- 展示账号会员信息、空间容量和使用情况。

### 文件管理

- 浏览、搜索、排序和刷新网盘文件。
- 上传文件或文件夹、下载文件或文件夹、新建目录、重命名、复制、移动和删除。
- 多选、批量操作、文件分享和分享链接管理。
- 跨账号复制、移动和下载。
- 本地文件浏览、原生文件/文件夹选择器和磁盘文件操作。

### 传输与任务

- 下载、上传、转存和文件夹下载任务管理。
- 显示进度、速度、ETA 和任务状态。
- 暂停、继续、删除、批量清理失败任务和冲突策略选择。
- 加密上传、下载后解密、扫描取消和任务持久化。
- WebSocket 实时事件与快照同步。

### 分享同步与自动备份

- 分享链接订阅、包含/排除规则和固定间隔、每日或 Cron 调度。
- 双目标同步、运行历史和失败重试。
- 自动备份的上传、下载和同步任务。
- 文件监听或轮询检测、同步状态重置和历史清理。

### 其他能力

- 离线下载、分享管理、通知、代理配置和加密密钥管理。
- 简体中文界面，跟随 Windows 明暗主题和高对比度设置。
- 支持高 DPI、键盘操作和单实例启动。

## 系统要求

- Windows 10 1809 或更高版本，或 Windows 11。
- x64 处理器和操作系统。
- 安装版已包含自包含 Windows App Runtime；通常无需额外安装 .NET、WebView2 或 VC 运行库。

当前不提供 ARM64、Web 版、Docker 部署、远程后端、托盘常驻、开机自启或自动更新。

## 安装

安装包由本地构建脚本产出，文件名格式为：

```text
dist/BaiduPCS-Rust-Setup-0.26.1219.0-<git-sha>-<timestamp>-x64.exe
```

安装行为：

- 按当前用户安装到 `%LOCALAPPDATA%\Programs\BaiduPCS-Rust`，不触发 UAC。
- 默认创建开始菜单快捷方式，桌面快捷方式为可选项。
- 升级时覆盖程序文件，但保留账号、配置、日志和数据库。
- 安装前会关闭正在运行的客户端和 Sidecar。
- 安装包暂未代码签名，Windows SmartScreen 可能显示未知发布者提示。

卸载程序不会自动删除用户数据。如需彻底清理，请在卸载后手动删除：

```text
%LOCALAPPDATA%\BaiduPCS-Rust
```

## 快速开始

1. 关闭正在运行的旧版本。
2. 运行与当前架构匹配的安装包。
3. 从开始菜单或桌面快捷方式启动 BaiduPCS-Rust。
4. 在登录页使用百度 App 扫码，或粘贴有效 Cookie。
5. 账号确认成功后进入网盘文件页。

登录页会自动获取二维码，不需要先等待账号列表加载。若二维码加载失败，可点击重试；若 Cookie 登录失败，请检查 Cookie 是否完整、是否过期，以及网络能否访问百度网盘。

> Cookie、`session.json`、`accounts.json` 和日志可能包含敏感信息。不要上传到公开 Issue，也不要发送给他人。

## 架构与安全边界

项目由三个独立的 Rust crate 组成，不使用 Cargo workspace：

- `backend/`：Axum + Tokio 后端，也是桌面端的本地 Sidecar。
- `desktop/`：`windows-reactor 0.101.0` + WinUI 3 原生桌面客户端。
- `decrypt-cli/`：离线解密工具。

桌面端启动 Sidecar 时采用以下边界：

1. 桌面端为每次启动生成独立的 32 字节随机令牌。
2. Sidecar 只绑定 `127.0.0.1` 的随机端口，不监听外部网卡。
3. Sidecar 就绪后将 `{pid, port, version, build_id}` 原子写入 `runtime/sidecar-ready.json`，令牌不落盘。
4. 桌面端校验 Sidecar 的编译期 `build_id`，两端不一致时显示诊断错误，避免混用旧二进制。
5. `/api/v1` 请求和 WebSocket 握手携带 `X-BaiduPCS-Desktop-Token`，`/health` 保持免认证。
6. 关闭窗口时关闭 Sidecar stdin，最多等待 10 秒后终止进程。
7. Windows Job Object 设置为关闭即杀死，防止留下孤儿进程。
8. Sidecar 异常退出时最多自动重启 2 次，连续失败后显示可诊断的错误页。

桌面端将 HTTP/WebSocket 请求放在后台 Tokio runtime 中执行，通过消息通道更新 UI。WebSocket 快照用于初始化状态，后续事件按领域归并并节流刷新；切页、切账号或重新登录后产生的过期响应会被丢弃。

内部 HTTP 接口仅服务于当前桌面端 Sidecar，不是稳定的公共 API。升级版本时应优先使用同一次构建产出的桌面端和 Sidecar。

## 数据与日志

Sidecar 的工作目录固定为：

```text
%LOCALAPPDATA%\BaiduPCS-Rust
```

首次启动后会创建以下常见目录和文件：

```text
%LOCALAPPDATA%\BaiduPCS-Rust\
  config\
    app.toml
    accounts.json
    session.json
    baidu-pcs.db
    autobackup_configs.json
    encryption.json
  logs\
    sidecar.log
  runtime\
    sidecar-ready.json
  wal\
  data\
  downloads\                 # 仅在默认下载目录不可用时回退使用
```

默认下载目录为 `%USERPROFILE%\Downloads\BaiduPCS`。若该目录无法创建，程序会回退到用户数据目录下的 `downloads`。

`config\encryption.json` 和 `config\baidu-pcs.db` 与加密文件的密钥或映射有关。备份加密文件时，应同时保留相关配置，或在客户端中导出密钥和映射。

应用关闭时会优雅停止 Sidecar。未完成的持久化任务会在下次启动时按后端既有机制恢复，不应把窗口关闭当作让任务继续后台运行的开关。

## 开发

### 环境要求

- Windows 10 1809+ 或 Windows 11 x64。
- Visual Studio 2022，安装“使用 C++ 的桌面开发”和 Windows SDK。
- 后端 Rust `1.87`，桌面端 Rust `1.100.1`。
- Inno Setup `6.7.3`，仅在生成安装包时需要。

`scripts\check-backend.bat` 和 `scripts\check-desktop.bat` 默认调用 Community 版 Visual Studio 的 `vcvars64.bat`。如果安装的是其他版本，请在对应批处理文件中调整路径，或先进入 Visual Studio Developer PowerShell 再直接运行 Cargo。

### 代码检查

```powershell
# 后端
cmd.exe /c "scripts\check-backend.bat fmt -- --check"
cmd.exe /c "scripts\check-backend.bat clippy --all-targets"
cmd.exe /c "scripts\check-backend.bat test"

# 桌面端
cmd.exe /c "scripts\check-desktop.bat fmt -- --check"
cmd.exe /c "scripts\check-desktop.bat clippy --all-targets"
cmd.exe /c "scripts\check-desktop.bat test"
```

桌面端当前以 `clippy -- -D warnings` 作为严格检查项。提交前建议同时执行两端格式化、Clippy 和测试。

### 本地运行

```powershell
cmd.exe /c "scripts\check-backend.bat build"
cmd.exe /c "scripts\check-desktop.bat build --bin BaiduPCS"

$env:BAIDUPCS_SIDECAR_PATH="$PWD\backend\target\debug\baidu-netdisk-rust.exe"
.\desktop\target\debug\BaiduPCS.exe
```

桌面端为单实例应用。启动新实例前，请先关闭已有的 `BaiduPCS.exe` 和 Sidecar。

### Fixture 冒烟测试

Fixture 后端不连接百度账号，用于检查页面状态、错误提示和登录状态机：

```powershell
cmd.exe /c "scripts\check-desktop.bat build --bin fixture_backend"

$env:BAIDUPCS_SIDECAR_PATH="$PWD\desktop\target\debug\fixture_backend.exe"
$env:BAIDUPCS_FIXTURE_SCENARIO="login-delay-poll"
.\desktop\target\debug\BaiduPCS.exe
```

可用场景包括：

- `normal`
- `login-delay-poll`
- `login-qr-success`
- `login-qr-failure`
- `login-qr-create-failure`
- `login-poll-error`
- `login-cookie-success`
- `login-cookie-failure`
- `login-accounts-refresh-failure`

Fixture 可验证二维码长轮询、扫码成功/失败、Cookie 成功/失败、账号刷新失败和构建标识校验。真实百度账号的登录仍需使用测试账号人工验收。

## 构建安装包

默认方式会重新构建后端和桌面端，然后生成经过校验的安装包：

```powershell
pwsh -NoProfile -File scripts\build-installer.ps1
```

脚本执行以下步骤：

1. 使用 release 模式强制构建后端 Sidecar 和桌面客户端。
2. 检查源码时间，拒绝源码比 release 二进制更新的陈旧产物。
3. 清空并重建 `dist\stage`，逐文件复制并校验 SHA256。
4. 复制 `windows-reactor-setup` 提供的自包含 Windows App Runtime。
5. 使用 `dumpbin /dependents` 检查原生依赖。
6. 仅在依赖检测要求时复制应用本地 VC CRT，不安装全局运行库。
7. 使用 Inno Setup 生成带版本、Git SHA 和时间戳的安装包。
8. 写入 `dist\stage\build-info.json` 和 `dist\build\build-info.txt`，记录构建时间和两端哈希。

显式复用已有二进制时，必须同时同意跳过构建并允许已有产物：

```powershell
pwsh -NoProfile -File scripts\build-installer.ps1 -SkipBackend -SkipDesktop -AllowStaleArtifacts
```

即使使用跳过参数，脚本仍会拒绝比源码更旧的二进制。不要通过修改文件时间或手动复制旧 EXE 绕过检查。

版本约定：

- Cargo 包版本为 SemVer `0.26.1219`。
- Windows 可执行文件、安装包和安装器资源版本为四段式 `0.26.1219.0`。

## 解密工具

`decrypt-cli` 可离线解密 BaiduPCS-Rust 加密文件，支持 AES-256-GCM、ChaCha20-Poly1305、批量解密和单文件解密。

```powershell
cd decrypt-cli
cargo build --release --bin decrypt-cli
```

批量解密：

```powershell
.\target\release\decrypt-cli.exe decrypt `
  --key-file encryption.json `
  --map mapping.json `
  --in-dir .\encrypted `
  --out-dir .\decrypted
```

单文件解密：

```powershell
.\target\release\decrypt-cli.exe decrypt `
  --key-file encryption.json `
  --in file.dat `
  --out file.txt
```

使用 `decrypt-cli.exe --help` 查看完整参数。`decrypt-cli` 使用 MIT 许可证。

## 项目结构

```text
backend/                 Axum 后端、Sidecar 模式与持久化
desktop/                 WinUI 3 桌面客户端、图标资源与 fixture 后端
decrypt-cli/             独立解密命令行工具
installer/               Inno Setup 脚本和简体中文语言文件
scripts/                 MSVC 环境检查、测试与安装包构建脚本
dist/                    本地构建产物，不提交到 Git
```

## 已知限制

- 安装包未签名，当前不提供自动更新。
- 仅支持 Windows x64，不支持 ARM64。
- 不提供 Web 界面、远程连接、Docker 部署、托盘常驻或开机自启。
- 关闭窗口会停止后端和活动任务；未完成任务在下次启动时恢复。
- `windows-reactor` 仍属于快速演进的预览技术并固定版本 `0.101.0`。升级依赖前必须重新执行 UI、登录、打包和干净环境验收。
- 百度接口和风控策略可能变化；真实账号的扫码和 Cookie 登录需要在目标网络环境人工验证。

## 故障排查

### 启动后一直停在诊断页

1. 查看 `%LOCALAPPDATA%\BaiduPCS-Rust\logs\sidecar.log`。
2. 确认安装目录中的 `BaiduPCS.exe` 与 `baidu-netdisk-rust.exe` 来自同一次构建。
3. 检查 `runtime\sidecar-ready.json` 中的 `build_id` 是否与桌面端诊断信息一致。
4. 用完整的 release 安装包覆盖安装，不要混用旧版 Sidecar。

### 二维码或账号列表加载失败

- 确认网络能够访问百度网盘。
- 等待二维码加载完成后重试；短暂网络失败会自动重试，持续失败会显示错误。
- 不要在二维码轮询未结束时反复启动多个客户端实例。
- 账号列表刷新失败时会停留登录页，避免把未确认的登录状态写入主界面。

### Cookie 登录失败

- 确认 Cookie 是完整、未过期且来自当前账号。
- 不要只粘贴页面中的单个字段；应使用浏览器或百度网盘提供的完整 Cookie 字符串。
- 不要把 Cookie 粘贴到公开 Issue 或日志收集工具中。
- Cookie 登录失败不会影响正在进行的二维码轮询。

### 安装包被 SmartScreen 拦截

当前构建未做代码签名。确认安装包来自可信的本机构建，并核对 `dist\build\build-info.txt` 中的 SHA256 后再决定是否运行。

## 贡献

欢迎提交问题、文档改进和代码贡献。请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)，提交信息遵循仓库中的 Conventional Commits 配置。涉及登录、认证、持久化和数据目录的改动必须补充单元测试或 fixture 覆盖，并同时验证后端与桌面端构建。

## 许可证与第三方组件

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](LICENSE)

本项目自有代码使用 [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE)。`decrypt-cli` 继续使用 MIT 许可证。Rust 依赖、Windows App SDK、Windows App Runtime、`windows-rs`/`windows-reactor` 和构建工具的许可说明见 [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt)。
