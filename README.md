# soft
开发一些自用方便的小工具小玩意

## 工作流隔离规矩（2026-12-18 定，以后新项目照此办）
- 每个项目一个目录、自己的工作流；工作流名字中文带项目名，一眼看清管哪个（如 邮箱编译-Flectar Mail Lite、看门狗-Nezha）。
- 自动触发必须加 paths 过滤，只在自己项目目录变化时跑；手动 workflow_dispatch 保留。定时 schedule 的看门狗类不加 push 触发。
- 改别项目代码不许触发本项目工作流，不乱发失败邮件。改工作流文件本身默认不触发自动发布（paths 只写项目目录，不写 .github/workflows/），确需自触发的在汇报里说明。
- 新项目照此：建目录 → 工作流 name 中文-项目名 → push paths 只写该目录 → 发布只留自己最新版（有存档例外要在文档写明）。
- 当前对应：flectar-mail-lite/→邮箱编译/发布-Flectar Mail Lite；dj56/→编译/发布-dj56；djdriver/→驱动备份-djdriver；dj-notepad/→自动发布-dj-notepad；fnos/→编译-fnos飞牛；gsoft/→清理工具-github-repo-cleaner；northflank 看门狗→看门狗-Nezha/看门狗-全部（定时+手动）。
