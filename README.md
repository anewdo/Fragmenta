<p align="center">
  <img src="assets/readme/app.png" width="104" alt="Fragmenta 图标">
</p>

<h1 align="center">Fragmenta</h1>

Fragmenta 是 Windows 上的本地笔记和待办应用。按 `Ctrl+Alt+N` 随时打开快捷便笺，在主窗口里检索笔记、按标签归类、预览 Markdown 和安排每日任务。

本分支使用 [Native Shell](https://github.com/longbridge/nsh) 的 [mixed 模板](https://github.com/longbridge/nsh/blob/main/website/docs/nshm.md)。窗口、页面和交互由 TSX 实现，`ext/fragmenta-native` 把它们连接到现有的 Rust 库 `crates/fragmenta-core`。核心库继续负责 SQLite、领域模型、图片、设置和 Markdown 导出。详见[架构说明](docs/architecture/architecture.md)。

![Markdown 编辑与预览](assets/readme/mixed-notes.png)

<details>
<summary>查看待办日历和快捷便笺截图</summary>

![待办日历](assets/readme/mixed-planner.png)

<img src="assets/readme/mixed-tile.png" width="300" alt="快捷便笺">
</details>

## 使用

1. 完整解压 Windows x64 的 ZIP 包到可写目录，运行其中的 `Fragmenta.exe`。保留随包分发的资源文件。
2. 在笔记页输入标题或正文，停止输入 300 毫秒后自动保存。用 `Ctrl+S` 立即保存、`Ctrl+N` 新建。点击「预览」对照 Markdown 源码和渲染效果。
3. 通过「图片」选择文件，或粘贴剪贴板里的图片。在标签页创建标签，在编辑器中挂载。选择多个筛选标签时，列表只显示同时满足它们的笔记。
4. 在待办页点选日期，创建全天或指定时段的任务。快捷便笺也能查看、添加和完成当天的待办。
5. 关闭主窗口后，默认可通过托盘重新打开。要完全退出，请在托盘菜单里选「退出」，或在设置中启用关窗退出。可在设置里修改全局快捷键、主题、字体、字号和行距。

## 便携数据与升级

- `settings.json` 与程序放在一起，记录数据位置和偏好。默认数据目录为程序旁的 `data/`，其中包括 `fragmenta.db` 和 `imgs/`。
- 从旧版升级前，退出旧程序，备份设置和整个数据目录。保留原来的设置和数据，在原程序目录更新完整程序包。旧版若启用了开机自启，请先关闭旧启动项，再在新版按需启用。NSH 的登录启动会显示主窗口，手动传入 `--silent` 可以静默启动。
- 迁移时在设置中选择一个空目录。成功后原目录保留为迁移时的快照。恢复默认位置前，如原位置已有数据，请先备份并移走旧快照。运行期间不要手动移动数据库或图库。
- 需要可单独阅读的副本时，在设置中「导出全部笔记为 Markdown」。若目标目录非空，程序会在其中新建子目录存放笔记和引用的图片。

## 从源码运行

需要 Windows 10 或 11 x64、MSVC 和 Windows SDK、Rust stable（edition 2024）以及 [NSH CLI v0.11.1](https://github.com/longbridge/nsh/releases/tag/v0.11.1)。在仓库根目录执行以下 PowerShell 命令。首次运行会下载构建依赖并生成 `.nsh/types/`。

```powershell
nsh check
nsh run
```

开发宿主默认使用独立的开发数据目录。可通过 `FRAGMENTA_HOME` 指定其他目录，程序会在该目录中查找或建立 `settings.json`。运行集成测试时请使用一个新的临时目录，测试会实际写入 SQLite 和设置。

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
$env:FRAGMENTA_HOME = Join-Path $env:TEMP ([guid]::NewGuid().ToString())
nsh test
Remove-Item Env:FRAGMENTA_HOME
nsh build
nsh package --target windows
```

`nsh build` 生成界面包。发布使用 `nsh package --target windows`，默认输出到 `.nsh/out/`。请分发其中完整的 ZIP 文件。
