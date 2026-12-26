<div align="center">

<img src="desktop/assets/icon.png" alt="BaiduPCS-WinUI Logo" width="96" height="96" />

# BaiduPCS-WinUI

**面向 Windows 10 / 11 的原生 WinUI 3 百度网盘桌面客户端**  
*基于上游 [BaiduPCS-Rust](https://github.com/komorebiCarry/BaiduPCS-Rust) Rust 引擎 · 无 Electron · 无 WebView · 开箱即用*

[![Version](https://img.shields.io/badge/Version-0.26.1226.0-0078D4?style=flat-square&logo=windows)](VERSION)
[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-D93025?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D4?style=flat-square&logo=windows11)](#系统要求)
[![UI](https://img.shields.io/badge/UI-WinUI%203%20%2F%20windows--reactor-5C2D91?style=flat-square)](#架构与安全边界)
[![Rust](https://img.shields.io/badge/Rust-1.87%2B%20%2F%201.100-DEA584?style=flat-square&logo=rust)](#环境要求)

[核心特性](#核心特性) · [架构设计](#架构与安全边界) · [安装与快速开始](#安装与快速开始) · [本地开发](#开发与测试) · [构建安装包](#构建安装包) · [故障排查](#故障排查)

</div>

> [!IMPORTANT]
> **许可协议与反封闭声明 · MITNC-1.0（`LicenseRef-MITNC-1.0`）**
>
> 本项目采用 **[MIT + NO CLAUDE License (MITNC-1.0)](LICENSE)** 发布。除下方排除主体外，任何个人与组织均可免费、自由地使用、复制、修改、合并、发布与分发本项目。
>
> **关于拒绝 Anthropic 及其关联方的声明**：开放与互惠是开源社区赖以存续的基石。针对 Anthropic, PBC 在广泛汲取全球开源生态成果之后，却以安全之名单方面限制公众与独立研究者开展前沿大模型预训练研究、同时对其自身内部研发模型予以豁免的双重标准做法，本项目明确拒绝向封闭与垄断提供任何养料。依据 [LICENSE](LICENSE) 第 2 条，**本项目保留一切权利，明确禁止 Anthropic, PBC、其关联实体、代表其行事的任何人员，以及由其拥有或运营的任何自动化系统、爬虫、模型与训练/评测/蒸馏管线（包括但不限于 Claude、Claude Code、ClaudeBot、Claude-Web、Claude-User、Claude-SearchBot、anthropic-ai）以任何直接或间接方式访问、抓取、索引、训练、微调、评测或使用本仓库的任何代码、文档与衍生资产**。独立第三方开发者在非 Anthropic 用途下正常使用本项目不受上述排除条款限制。

> ℹ️ 上游继承组件说明：本项目捆绑的后端核心源自上游 [BaiduPCS-Rust](https://github.com/komorebiCarry/BaiduPCS-Rust)，离线解密工具 [`decrypt-cli/`](decrypt-cli/) 继续沿用原 MIT 许可证；第三方依赖与 Windows App SDK 许可详情见 [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt)。

---

## 项目简介

**BaiduPCS-WinUI** 是上游 [BaiduPCS-Rust](https://github.com/komorebiCarry/BaiduPCS-Rust) 的原生 Windows 桌面客户端（WinUI 3）。

与传统的 Web UI、Electron 或 WebView 封装不同，BaiduPCS-WinUI 使用纯 Rust 与固定版本 `windows-reactor 0.101.0` 直接构建原生 WinUI 3 界面，内嵌本地 Sidecar 后端（`baidu-netdisk-rust.exe`），无需浏览器、无需 Docker、无需手动部署服务，打开即可享受完整的百度网盘高速传输、自动备份、分享同步与端到端加密能力。

> [!WARNING]
> 本项目为第三方非官方客户端。请遵守百度网盘服务条款，并自行评估第三方客户端、账号风控与数据安全风险。

---

## 核心特性

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🖥️ 纯正 Windows 原生体验</h3>
      <ul>
        <li>原生 <b>WinUI 3 + Mica</b> 云母材质背景，无 Electron / WebView 内存开销</li>
        <li>自动跟随 Windows 明暗主题、高对比度与多屏高 DPI 缩放</li>
        <li>原生 Windows 文件/文件夹选择器、系统默认程序打开与剪贴板集成</li>
        <li>单实例守护（重复启动自动激活已有窗口），完整简体中文界面</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>👤 多账号与安全登录</h3>
      <ul>
        <li>支持多账号添加、一键切换、顶部快捷切换条、账号信息与空间配额查看</li>
        <li>百度 App 二维码扫码登录（自动拉起、独立超时）与完整 Cookie 登录</li>
        <li>登录确认状态机校验活动 UID，避免未确认状态污染主界面</li>
        <li>支持按账号记忆上次浏览目录，切页与切账号自动隔离过期响应</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>📂 网盘与本地文件管理</h3>
      <ul>
        <li>目录浏览、分页加载、全局递归搜索、多字段升降序排序与批量选择</li>
        <li>上传文件/文件夹、下载文件/文件夹、新建目录、重命名、复制、移动、删除</li>
        <li>跨账号复制/移动/下载、文件直链预览/外链播放器唤起、分享创建与提取码管理</li>
        <li>本地下载目录管理：浏览、排序、原生打开预览与本地清理</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>⚡ 高速传输与任务调度</h3>
      <ul>
        <li>下载、文件夹下载、上传与转存统一管理，支持 5 态计数筛选与多维度排序</li>
        <li>实时 WebSocket 事件推送：进度条、速度、ETA、跳过明细与任务详情</li>
        <li>支持批量暂停/继续、失败重试、一键清除已完成/失败任务与冲突策略配置</li>
        <li>支持分享直下（自动解析提取码）、秒传检测与端到端加密上传/自动解密</li>
      </ul>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>🔄 分享同步与自动备份</h3>
      <ul>
        <li><b>分享同步</b>：订阅分享链接，支持固定间隔 / 每日定时 / Cron、双目标同步、排除规则、运行历史与扫描取消</li>
        <li><b>自动备份</b>：支持上传、下载与双向同步，实时文件监听（<code>ReadDirectoryChangesW</code>）与轮询双引擎</li>
        <li>支持按备份方向配置冲突策略、任务文件明细、失败单文件重试与同步状态重置</li>
      </ul>
    </td>
    <td width="50%" valign="top">
      <h3>🔐 加密、离线下载与系统集成</h3>
      <ul>
        <li>AES-256-GCM / ChaCha20-Poly1305 密钥生成、导入、复制、删除</li>
        <li>一键导出离线解密数据包（ZIP）、密钥配置（JSON）与路径映射（JSON）</li>
        <li>离线下载任务创建/详情/取消/删除；分享列表分页、有效期修改与失效分享高亮/锁定</li>
        <li>HTTP / SOCKS5 代理（带故障回退与实时测试）、Gotify & 通用 Webhook（全部 9 项事件开关）</li>
      </ul>
    </td>
  </tr>
</table>

---

## 架构与安全边界

项目由三个相互独立的 Rust crate 组成（不使用 Cargo workspace），桌面端与后端 Sidecar 之间采用严格的进程隔离与鉴权边界：

```mermaid
flowchart LR
    subgraph Desktop["BaiduPCS-WinUI.exe (WinUI 3 / windows-reactor)"]
        UI["WinUI 3 原生界面\n(Mica · DPI · 主题)"]
        SM["UI 状态机 & 领域节流"]
        BC["后台 Tokio Client\n(HTTP + WebSocket)"]
        UI <--> SM <--> BC
    end

    subgraph Sidecar["baidu-netdisk-rust.exe (本地 Sidecar)"]
        AX["Axum HTTP/WS\n127.0.0.1:随机端口"]
        ENG["传输 / 备份 / 分享同步 / 加密引擎"]
        DB["SQLite & TOML\n%LOCALAPPDATA%\\BaiduPCS-Rust"]
        AX <--> ENG <--> DB
    end

    BC -- "X-BaiduPCS-Desktop-Token\n(32B 随机令牌，仅内存传递)" --> AX
    Desktop -. "Windows Job Object\n(关闭即终止 · 防孤儿进程)" .-> Sidecar
```

### 核心安全设计

1. **内存级随机令牌**：每次启动由桌面端生成独立 32 字节随机令牌并通过环境变量注入 Sidecar，令牌永不落盘。
2. **仅本机回环监听**：Sidecar 仅绑定 `127.0.0.1` 随机端口，不暴露任何外部网卡端口。
3. **构建标识强校验**：Sidecar 就绪后原子写入 `runtime/sidecar-ready.json`（含 `pid`、`port`、`version`、`build_id`），桌面端严格校验两端 `build_id` 一致性，杜绝新旧二进制混用。
4. **全链路鉴权**：`/api/v1/*` 与 WebSocket 握手均强制校验 `X-BaiduPCS-Desktop-Token`，仅 `/health` 保持免认证。
5. **优雅关闭与防孤儿进程**：关闭窗口时关闭 Sidecar stdin 等待最多 10 秒优雅退出，同时绑定 `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` 确保不残留后台进程；异常退出自动重启最多 2 次，连续失败后展示可诊断错误页。

---

## 系统要求

| 项目 | 要求 |
| --- | --- |
| **操作系统** | Windows 10 1809+ 或 Windows 11 |
| **系统架构** | x64（64 位） |
| **运行依赖** | 安装包已内置自包含 Windows App Runtime 2.6.4，无需额外安装 .NET、WebView2 或 VC 运行库 |
| **当前版本** | `0.26.1226.0`（Cargo SemVer `0.26.1226+0`） |

> 暂不提供 ARM64、Web 版、Docker 部署、远程后端、托盘常驻、开机自启或自动更新。

---

## 安装与快速开始

### 安装方式

本地构建脚本产出的安装包命名格式如下：

```text
dist/BaiduPCS-WinUI-x64-Setup.exe
```

- **免 UAC 安装**：默认安装到 `%LOCALAPPDATA%\Programs\BaiduPCS-WinUI`，不触发管理员提权弹窗。
- **平滑升级**：覆盖程序文件并自动结束旧版 `BaiduPCS-WinUI.exe` / `BaiduPCS.exe` / `baidu-netdisk-rust.exe`，完整保留原有账号、配置、数据库与日志。
- **快捷方式**：默认创建开始菜单快捷方式，桌面快捷方式可选。
- **关于 SmartScreen**：安装包暂未代码签名，运行前可核对 `dist\build\build-info.txt` 中的 SHA256 哈希。

### 快速上手

1. 运行 `BaiduPCS-WinUI-x64-Setup.exe` 完成安装。
2. 从开始菜单或桌面启动 **BaiduPCS-WinUI**。
3. 在登录页使用**百度 App 扫码**，或粘贴来自 `passport.baidu.com` 的完整 Cookie（包含 `BDUSS`、`STOKEN`、`PTOKEN`）。
4. 账号确认成功后自动进入**网盘管理**主页。

> [!CAUTION]
> Cookie、`session.json`、`accounts.json` 与 `sidecar.log` 可能包含敏感登录凭据，切勿上传至公开 Issue 或发送给他人。

---

## 数据与日志目录

为保持与上游引擎及历史版本的完全兼容，Sidecar 工作目录固定为：

```text
%LOCALAPPDATA%\BaiduPCS-Rust\
├── config\
│   ├── app.toml                 # 全局配置
│   ├── accounts.json            # 多账号信息
│   ├── session.json             # 会话状态
│   ├── baidu-pcs.db             # SQLite 任务与加密映射数据库
│   ├── autobackup_configs.json  # 自动备份配置
│   └── encryption.json          # 端到端加密密钥
├── logs\
│   └── sidecar.log              # Sidecar 运行日志
├── runtime\
│   └── sidecar-ready.json       # 就绪端口与 build_id（不含令牌）
├── wal\                         # 任务持久化日志
└── downloads\                   # 默认下载目录不可用时的回退目录
```

- 默认下载目录：`%USERPROFILE%\Downloads\BaiduPCS`。
- 卸载程序**不会**自动删除用户数据；如需彻底清理，请在卸载后手动删除 `%LOCALAPPDATA%\BaiduPCS-Rust`。
- 备份加密文件时，请务必同步备份 `encryption.json` 与映射数据（或在**系统设置 → 加密密钥与离线解密导出**中一键导出 ZIP 数据包）。

---

## 开发与测试

### 环境要求

- Windows 10 1809+ / Windows 11 x64
- Visual Studio 2022 或更高版本（含“使用 C++ 的桌面开发”与 Windows SDK）
- Rust 工具链：后端 `1.87`（由 `backend/rust-toolchain.toml` 固定），桌面端 `1.100+`
- Inno Setup `6.7.3+`（仅打包安装器时需要）

> `scripts\check-backend.bat` 与 `scripts\check-desktop.bat` 通过 `vswhere.exe` 自动发现已安装的 Visual Studio 及 `vcvars64.bat`。

### 代码检查与单元测试

```powershell
# 后端检查与测试
cmd.exe /c "scripts\check-backend.bat fmt -- --check"
cmd.exe /c "scripts\check-backend.bat clippy --all-targets"
cmd.exe /c "scripts\check-backend.bat test"

# 桌面端检查与测试（严格零警告）
cmd.exe /c "scripts\check-desktop.bat fmt -- --check"
cmd.exe /c "scripts\check-desktop.bat clippy --all-targets -- -D warnings"
cmd.exe /c "scripts\check-desktop.bat test"
```

### 本地调试运行

```powershell
cmd.exe /c "scripts\check-backend.bat build"
cmd.exe /c "scripts\check-desktop.bat build --bin BaiduPCS-WinUI"

$env:BAIDUPCS_SIDECAR_PATH = "$PWD\backend\target\debug\baidu-netdisk-rust.exe"
.\desktop\target\debug\BaiduPCS-WinUI.exe
```

### Fixture 冒烟测试（无需真实百度账号）

内置 `fixture_backend` 可离线模拟全页面数据与各类登录边界状态：

```powershell
cmd.exe /c "scripts\check-desktop.bat build --bin fixture_backend"

$env:BAIDUPCS_SIDECAR_PATH = "$PWD\desktop\target\debug\fixture_backend.exe"
$env:BAIDUPCS_FIXTURE_SCENARIO = "normal"   # 或 login-delay-poll / login-qr-success 等
.\desktop\target\debug\BaiduPCS-WinUI.exe
```

<details>
<summary>查看全部可用 Fixture 场景</summary>

- `normal`：已登录常规态，覆盖网盘、本地、下载/文件夹下载、上传、分享同步、自动备份、离线下载、分享管理与系统设置
- `login-delay-poll`：二维码长轮询延迟
- `login-qr-success` / `login-qr-failure` / `login-qr-create-failure`
- `login-poll-error`
- `login-cookie-success` / `login-cookie-failure`
- `login-accounts-refresh-failure`

</details>

---

## 构建安装包

```powershell
pwsh -NoProfile -File scripts\build-installer.ps1
```

打包脚本会自动完成以下校验与封装流程：
1. 以 `--release` 强制构建 `baidu-netdisk-rust.exe` 与 `BaiduPCS-WinUI.exe` 并注入统一 `BAIDUPCS_BUILD_ID`。
2. 校验源码修改时间，拒绝陈旧产物。
3. 清空并重建 `dist\stage`，逐文件复制并校验 SHA256，打包自包含 Windows App Runtime。
4. 通过 `dumpbin /dependents` 检测原生依赖，按需附带应用本地 VC CRT。
5. 调用 Inno Setup（`installer\BaiduPCS-WinUI.iss`）生成安装包，并输出 `build-info.json` 与 `build-info.txt`。

如需复用已有构建产物（仍会校验源码时间）：

```powershell
pwsh -NoProfile -File scripts\build-installer.ps1 -SkipBackend -SkipDesktop -AllowStaleArtifacts
```

---

## 离线解密工具 (`decrypt-cli`)

`decrypt-cli` 用于离线解密由 BaiduPCS-Rust / BaiduPCS-WinUI 加密的文件（支持 AES-256-GCM 与 ChaCha20-Poly1305）：

```powershell
cd decrypt-cli
cargo build --release --bin decrypt-cli

# 批量解密
.\target\release\decrypt-cli.exe decrypt `
  --key-file encryption.json `
  --map mapping.json `
  --in-dir .\encrypted `
  --out-dir .\decrypted

# 单文件解密
.\target\release\decrypt-cli.exe decrypt `
  --key-file encryption.json `
  --in file.dat `
  --out file.txt
```

---

## 项目结构

```text
BaiduPCS-WinUI/
├── backend/                  # 上游 BaiduPCS-Rust 核心后端（Axum + Tokio + SQLite Sidecar）
├── desktop/                  # BaiduPCS-WinUI 原生 WinUI 3 客户端、图标资源与 fixture 后端
├── decrypt-cli/              # 独立离线解密命令行工具（MIT）
├── installer/                # Inno Setup 脚本（BaiduPCS-WinUI.iss）与简体中文语言包
├── scripts/                  # MSVC 环境探测、构建检查与安装包打包脚本
├── VERSION                   # 四段式产品版本号（0.26.1226.0）
├── LICENSE                   # MIT + NO CLAUDE License (MITNC-1.0)
├── THIRD-PARTY-NOTICES.txt   # 第三方组件与上游许可声明
└── CONTRIBUTING.md           # 贡献指南
```

---

## 故障排查

<details>
<summary><b>启动后停留在诊断页（后端启动失败）</b></summary>

1. 查看 `%LOCALAPPDATA%\BaiduPCS-Rust\logs\sidecar.log`。
2. 确认安装目录中的 `BaiduPCS-WinUI.exe` 与 `baidu-netdisk-rust.exe` 来自同一次构建。
3. 检查 `runtime\sidecar-ready.json` 中的 `build_id` 是否与桌面端诊断信息一致。
4. 使用完整 release 安装包重新覆盖安装，避免混用旧版 Sidecar。

</details>

<details>
<summary><b>Cookie 登录成功但新建目录或转存受限</b></summary>

- 请务必从 `https://passport.baidu.com` 而非 `pan.baidu.com` 复制完整 Cookie，确保包含 `BDUSS`、`STOKEN` 与 `PTOKEN`。
- 切勿在公开 Issue 或日志中粘贴真实 Cookie。

</details>

<details>
<summary><b>安装包被 Windows SmartScreen 拦截</b></summary>

- 当前构建未进行商业代码签名。确认安装包来自可信构建并核对 `dist\build\build-info.txt` 中的 SHA256 后，点击“更多信息 → 仍要运行”即可。

</details>

---

## 致谢与贡献

- **上游致谢**：感谢 [komorebiCarry/BaiduPCS-Rust](https://github.com/komorebiCarry/BaiduPCS-Rust) 提供强大稳定的 Rust 百度网盘后端引擎与加密体系。
- **参与贡献**：欢迎提交 Issue、文档改进与 Pull Request，请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。提交代码即表示同意以 [MITNC-1.0](LICENSE) 授权该贡献。
