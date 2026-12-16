# 共序岛

共序岛（桌宠「序仔」）是用 Rust 编写的 Windows 桌面应用，包含共序岛时钟、桌宠序仔与 Codex 屏幕助手，适用于 Windows 10/11 x64，采用 [MIT 许可证](LICENSE) 开源。

主岛停靠屏幕边缘，左侧是小狐灵，右侧依次是时钟、农历节气、天气、未读消息入口与蓝牙设备电量；右键可打开设置、屏幕助手、表情与主题切换。

## 快速上手

需要 Rust stable（MSVC 工具链）、Visual Studio C++ Build Tools 和 Windows SDK。

```powershell
cargo test --locked
.\install.ps1
```

安装后在项目根目录双击生成的「共序岛」快捷方式即可启动。每次运行安装脚本都会把最新构建安装到 `%LOCALAPPDATA%\Programs\Gongxudao\gongxudao.exe`，并更新这个快捷方式。若安装版已打开，先在主岛或托盘右键菜单点击「完全退出」，再运行脚本。打包给其他人时运行 `.\package.ps1`，接收者解压生成的 ZIP 后可直接运行程序。

屏幕助手需要另行安装并登录 Codex CLI：用 `codex login status` 检查登录状态，首次登录运行 `codex login`。

## 文档

| 位置 | 内容 |
| --- | --- |
| [docs/product/](docs/product/README.md) | 用户可见的当前行为（单文档，按章节组织） |
| [docs/engineering/](docs/engineering/README.md) | 实现、模块边界、素材管线、构建发布与性能（单文档，按章节组织） |
| [docs/lessons/](docs/lessons/README.md) | 踩坑与复盘（单文档，只保留仍有效的经验） |
| [specs/](specs/README.md) | 造型基准、图标造型约定、确认流程、文件管理、待确认清单与原图清单 |
| [art/](art/) | 共序岛原画（`original/`）与衍生图片（`derived/`），按用途归档 |

## 常用命令

| 命令 | 作用 |
| --- | --- |
| `cargo test --locked` | 编译全部目标并运行测试 |
| `cargo fmt --all -- --check` | 校验格式 |
| `.\scripts\check.ps1` | 一键自检：格式、编译、测试、Python 语法与文档引用 |
| `cargo run --release --example bake_rig` | 更新原画后重建图集 |
| `.\install.ps1` | 构建并安装到当前用户 |
| `.\package.ps1` | 生成便携包 |

运行时开关与需要显式运行的测试见 [docs/engineering/README.md](docs/engineering/README.md) 的「构建与发布」一节。

## 许可与版权

本项目除另有说明外按 [MIT 许可证](LICENSE) 开源，版权人为 NingYuanLee；转载或分发时请保留版权声明。

MIT 许可证针对软件及相关文档，不包含对「共序岛」「序仔」名称、小狐灵角色形象与图标的商标权或品牌标识使用授权，请勿以「共序岛」「序仔」名义发布衍生版本或造成来源混淆。
