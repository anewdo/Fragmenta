<p align="center"><img src="assets/readme/app.png" width="86" alt="Fragmenta"></p>

# Fragmenta · Native Shell

`rewrite/nsh` 是 Fragmenta 的 Windows 桌面重写分支。主窗口、快捷便笺、托盘、全局热键和单实例启动使用 [Native Shell](https://github.com/longbridge/nsh) 的纯 Rust 接口。SQLite 数据库、图片和设置沿用原项目的格式。

## 开始使用

把此分支生成的 `fragmenta.exe` 放到可写目录，双击启动。上游仓库的历史发行版使用不同的界面框架。

| 操作 | 入口 |
| --- | --- |
| 记一条笔记 | 在笔记页按 `Ctrl+N` 或点「新建笔记」，输入停止 300 毫秒后自动保存 |
| 查看 Markdown | 在「源码」「预览」「分屏」之间切换，拖动分隔线调整宽度 |
| 插入图片 | 点击「图片」选择本地文件，或在正文中粘贴剪贴板图片 |
| 查找笔记 | 搜索标题或正文，按多个标签取交集，点击排序按钮切换顺序 |
| 管理日程 | 在「待办」选择日期，添加全天事项或当天的时间段 |
| 打开快捷便笺 | 按 `Ctrl+Alt+N`，也可使用侧栏或托盘菜单。允许同时打开多个小窗 |
| 手动保存 | 在主窗口按 `Ctrl+S` |
| 完全退出 | 使用托盘菜单「退出」，或在设置中启用「关闭主窗口时退出应用」 |

![笔记与 Markdown 分屏](assets/readme/MarkdownPreview.png)

![按日管理待办](assets/readme/Todo.png)

![快捷便笺](assets/readme/StickyNote1.png)

## 数据和升级

- 默认在程序旁保存 `settings.json`，数据目录内有 `fragmenta.db` 和按需创建的 `imgs/`。设置中的 `data_dir` 可以指向其他位置。
- 试用前请先退出旧版本并备份设置和数据目录。若希望单独试用，把新 exe 放在另一个空目录。复制旧设置文件后，请留意其保存的绝对路径可能仍指向原库。
- 「设置 → 更改存储路径」要求选择空目录。迁移成功后，旧目录保留切换时的副本，后续修改只写入新目录。恢复默认位置也需要空目录。
- 「导出全部笔记为 Markdown」为每条笔记生成一个文件，并将引用的图库图片汇集到 `assets/`。目标目录非空时会创建新的子目录。待办与应用设置请通过完整备份保存。

## 构建与验证

在 Windows x64 上准备稳定版 Rust（MSVC 工具链）、Visual Studio C++ 桌面开发工具和 Windows SDK。此分支锁定 NSH 0.11.1，已用 Rust 1.101.0 构建。进入本分支的仓库根目录后执行以下命令。

```powershell
cargo run --locked
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

默认产物为 `target/release/fragmenta.exe`。构建通过 Cargo 完成，无需安装 Node.js 或 NSH CLI。参见[架构与验证说明](docs/architecture/architecture.md)。
