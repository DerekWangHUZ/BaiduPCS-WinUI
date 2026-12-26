# 贡献指南

感谢你参与 BaiduPCS-WinUI。本项目是上游 BaiduPCS-Rust 后端加原生 WinUI 3 的 Windows 桌面客户端，不包含 Web 前端、Docker 部署或远程后端模式。

## 报告问题

提交 Issue 时请提供：

- 复现步骤、预期行为和实际行为。
- Windows 版本、系统架构，以及程序属性页中显示的产品版本。
- `%LOCALAPPDATA%\BaiduPCS-Rust\logs\sidecar.log` 中与问题相关的片段。
- 诊断页或错误提示的截图。

请先删除 Cookie、`BDUSS`、`STOKEN`、访问令牌、账号 UID、文件路径和其他个人信息。不要在公开 Issue、截图或日志附件中分享可直接登录账号的凭据。

## 开发环境

- Windows 10 1809+ 或 Windows 11 x64。
- Visual Studio 2022，安装“使用 C++ 的桌面开发”和 Windows SDK。
- 后端 Rust `1.87`。
- 桌面端 Rust `1.100.1`。
- Inno Setup `6.7.3`，仅在构建安装包时需要。

仓库提供两个批处理入口，会自动通过 `vswhere.exe` 定位 Visual Studio 的 `vcvars64.bat`：

```powershell
cmd.exe /c "scripts\check-backend.bat <cargo 参数>"
cmd.exe /c "scripts\check-desktop.bat <cargo 参数>"
```

如果使用其他 Visual Studio 版本或安装位置，请先进入对应的 Developer PowerShell，再直接调用 Cargo，或调整批处理文件中的路径。

## 本地运行

```powershell
cmd.exe /c "scripts\check-backend.bat build"
cmd.exe /c "scripts\check-desktop.bat build --bin BaiduPCS-WinUI"

$env:BAIDUPCS_SIDECAR_PATH="$PWD\backend\target\debug\baidu-netdisk-rust.exe"
.\desktop\target\debug\BaiduPCS-WinUI.exe
```

客户端为单实例应用。再次运行前请关闭已有的 `BaiduPCS-WinUI.exe` 和 Sidecar。

无需真实百度账号时，可使用 fixture 后端：

```powershell
cmd.exe /c "scripts\check-desktop.bat build --bin fixture_backend"

$env:BAIDUPCS_SIDECAR_PATH="$PWD\desktop\target\debug\fixture_backend.exe"
$env:BAIDUPCS_FIXTURE_SCENARIO="login-delay-poll"
.\desktop\target\debug\BaiduPCS-WinUI.exe
```

登录相关场景见 [README.md](README.md#fixture-冒烟测试)。

## 提交前检查

```powershell
# 后端
cmd.exe /c "scripts\check-backend.bat fmt -- --check"
cmd.exe /c "scripts\check-backend.bat clippy --all-targets"
cmd.exe /c "scripts\check-backend.bat test"

# 桌面端
cmd.exe /c "scripts\check-desktop.bat fmt -- --check"
cmd.exe /c "scripts\check-desktop.bat clippy --all-targets -- -D warnings"
cmd.exe /c "scripts\check-desktop.bat test"
```

涉及登录、Sidecar 生命周期、持久化或数据目录的改动，还应补充单元测试或 fixture 场景，并同时验证桌面端与后端。

## 代码约定

- 使用 `cargo fmt`，不要手工调整格式后再跳过格式检查。
- 桌面端检查使用 `clippy -- -D warnings`；新增代码不得引入警告。
- 保持现有 HTTP/WebSocket 契约稳定。确需变更时，应在同一提交中更新桌面端、fixture 和测试。
- 不要在日志、错误信息、测试数据或提交内容中写入真实 Cookie、令牌或账号凭据。
- 不要提交 `target/`、`dist/`、日志、数据库、会话文件或本机配置。
- 修改版本时，同步更新根目录 `VERSION`（四段式 `A.B.C.D`）与 `desktop/Cargo.toml`、`backend/Cargo.toml` 的 SemVer 版本（`A.B.C+D`）。
- 修改图标后，确认 `BaiduPCS-WinUI.exe` 的资源图标、运行中窗口图标、快捷方式和安装器图标均正常。

## 提交信息

提交信息遵循 Conventional Commits，并通过 `.commitlintrc.json`：

```text
feat(login): 支持延迟二维码轮询
fix(sidecar): 拒绝构建标识不一致的子进程
docs: 更新安装与故障排查说明
```

标题应简洁明确，一个提交只处理一个主题。

## Pull Request

创建 PR 前请确认：

1. 改动范围与问题描述一致，没有混入无关格式化或重构。
2. 后端和桌面端相关检查、测试均通过。
3. 登录和认证改动不包含真实凭据，并有失败路径测试。
4. 文档、fixture 和行为变更保持同步。
5. 安装包相关改动已检查源码时间、stage 哈希和安装器版本。

## 许可证

提交代码即表示你同意以仓库现有的 [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE) 授权该贡献。新增第三方代码或资源时，请同步更新 [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt)。
