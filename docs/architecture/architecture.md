# Fragmenta 桌面架构

## NSH mixed 项目

`nsh.json` 声明本地依赖 `fragmenta-native`，路径指向 `ext/fragmenta-native`。`nsh.lock` 固定模块来源。NSH 读取 Rust 注册信息生成 TypeScript 声明，构建 TSX 并把原生模块链接进 Windows 宿主。生成的 `.nsh/` 留在本机。

| 层 | 文件 | 职责 |
| --- | --- | --- |
| 桌面入口 | `App.tsx`、`src/desktop.ts` | 主窗口、导航、托盘、单实例、热键和退出 |
| 界面 | `src/ui.tsx`、`src/Notebook.tsx`、`src/Tags.tsx` | 主题、可调分栏、虚拟列表、编辑、预览与标签管理 |
| 日程与磁贴 | `src/Planner.tsx`、`src/Tiles.tsx` | 日历、日期与时间选择、今日任务、浮动小窗 |
| 设置 | `src/Preferences.tsx` | 排版、登录启动、数据位置、迁移与导出 |
| 交互状态 | `src/store.ts`、`src/editor.ts` | 调用原生模块、编辑会话、保存、刷新和错误提示 |
| 原生扩展 | `ext/fragmenta-native/src/` | 数据库会话、请求转换、目录和图片边界、Windows 字体与光标适配 |
| 核心库 | `crates/fragmenta-core/` | 领域模型、SQLite 表与查询、图片导入、导出及设置格式 |

## 数据流

`App.tsx` 在显示主窗口前加载设置。打开失败时显示原因，避免在未知位置初始化第二份数据。`src/store.ts` 通过 `Fragmenta.request(route, body)` 调用原生模块。请求和返回值用 JSON 表达，Rust 错误作为异常交回调用处。原生模块共享一个会话，串行访问数据库和设置。修改成功后，TSX 更新信号，相关窗口重新查询。

每个窗口有独立的笔记选择。新草稿的 ID 为 0，非空时首次保存由 SQLite 分配 ID。同一笔记在多个窗口打开时，输入立即同步，最后输入的窗口保留 300 毫秒定时器。切换笔记、关窗和退出时先保存草稿。保存失败会保留原文。标题与正文写入时保留数据库里的标签关系。删除后，引用这篇笔记的窗口都回到空白草稿。

## 文件与设置

编辑器从系统选择器或粘贴事件取得图片字节，交给核心库写入图库，正文保存相对路径。预览只接受当前图库中的受支持图片。打开网络链接需要在预览里点击。导出和迁移前统一提交各窗口的草稿。迁移使用 SQLite 在线备份并复制图库，验证新连接后提交设置，保留原目录。

`singleInstance` 让 NSH 将重复启动转给现有进程。普通启动显示主窗口，`--silent` 只启动后台服务。主窗口由 NSH 恢复位置。磁贴由 `Window.open` 创建，首个磁贴参考鼠标位置，后续窗口按上一个磁贴的位置错开。
