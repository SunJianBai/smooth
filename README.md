# Smooth-S

**Windows 11 上的悬浮任务栏与磁贴开始菜单**　·　[下载最新版](https://github.com/SunJianBai/smooth-S/releases/latest)　·　[中文使用指南](docs/zh-CN.md)　·　[English notes](docs/en.md)　·　[更新日志](CHANGELOG.md)

Smooth-S 是独立维护的个人分支，基于 [Smooth U](https://github.com/Walifun/Smooth-U) v0.7.2（其上游为 [fursonek/smooth](https://github.com/fursonek/smooth)）。它保留 Smooth 和 Smooth U 的悬浮任务栏、液态玻璃、灵动动画、精简状态栏与中文适配，并把重心放在**原生 Win10 风格磁贴开始菜单**和**任务栏岛布局**上。



![Smooth-S 磁贴开始菜单（深色）](docs/images/smooth-s-tiles-dark.png)

> 展示图由程序自带的 
>
> `--render start-tiles`
>
>  演示数据渲染（标准示例应用、虚拟用户名），不包含任何个人开始菜单或本机数据。

## 与 Smooth 和 Smooth U 的区别



|         | [Smooth](https://github.com/fursonek/smooth) | [Smooth U](https://github.com/Walifun/Smooth-U) | **Smooth-S**                                                        |
| ------- | -------------------------------------------- | ----------------------------------------------- | ------------------------------------------------------------------- |
| 定位      | 上游原版                                         | 在 Smooth 上加入液态玻璃、中文和增强功能的独立分支                   | 基于 Smooth U v0.7.2 的个人独立分支                                          |
| 开始菜单    | 标准悬浮开始菜单                                     | 标准开始菜单增强（尺寸、栏目、拖动收纳等）                           | 额外提供**原生磁贴开始菜单**，不依赖 Start11                                        |
| 磁贴 / 群组 | 无                                            | 无                                               | 支持 Win10 风格磁贴墙、多群组、标签页、文件夹、大 / 中 / 宽磁贴、自由摆放、边缘拖拽调整大小                |
| 磁贴外观    | 无                                            | 无                                               | 每个群组可单独设置背景颜色、透明度、宽度、行数、图标文字与反色；群组标签与主体连体填充                         |
| 开始菜单交互  | 常规悬浮开始菜单                                     | 常规悬浮开始菜单                                        | 修复任务栏图标非悬停也缩放、所有应用滚动条无法点击拖拽、应用首字母归类不准确等问题                           |
| 任务栏展开避让 | 按自身设计展开                                      | 部分面板展开时挤压邻岛                                     | 非浮动开始菜单展开会挤压 / 让位其他岛，优先保留时间岛和托盘图标岛，不再直接压盖                           |
| 托盘面板    | 基础功能                                         | 展开 / 固定托盘图标                                     | 展开后仍显示全部已固定托盘图标，修复部分岛消失和竖向错位问题                                      |
| 自动更新    | 官方 Releases                                  | 自建仓库 + 签名备用源                                    | **只检查本仓库&#x20;**`SunJianBai/smooth-S`**&#x20;的 Releases**，不再回退第三方镜像 |
| 配置与名称   | `Smooth`                                     | `Smooth U`                                      | 全面更名为 `Smooth-S`，首次启动自动迁移 `Smooth U` 的配置、数据与自启项                     |

### 原生磁贴开始菜单



* **不再兼容 Start11**：旧的 Start11 兼容代码已全部移除，Smooth-S 独立运行，关闭或卸载 Start11 不影响使用。

* **群组与标签**：支持多个磁贴群组、标签页式群组、新建 / 删除 / 移动群组；每个群组独立保存颜色、透明度、宽度、行数、是否自动排列等设置。

* **磁贴编辑**：磁贴可在群组内自由摆放或跨群组拖动，也可直接把 “所有应用” 里的应用拖进磁贴墙；支持文件夹收纳、图标文字隐藏、磁贴右键菜单和群组右键菜单。

* **还原 Win10 菜单细节**：群组标签与下方群组主体使用同一填充，选中标签与内容连成一体；子菜单入口保留右侧展开箭头并支持多级联展开；界面文案已做中文适配。

* **外观风格**：背景只做纯色与透明度，不引入模糊色块或纹理图片；圆角、阴影和交互保持 Smooth 原有组件风格。

### 任务栏与悬浮岛



* **非浮动开始菜单避让**：开始按钮所在岛展开时，其他岛按可用空间收缩大小来让位，而不是压在上面；空间不足时优先保留时间岛与托盘图标岛。

* **时间岛与托盘岛**：修复时间岛被挤到上方、托盘面板展开后已固定图标消失等问题，展开面板显示完整托盘图标。

* **显示与交互**：保留并同步 Smooth U 的液态玻璃、灵动动画、精简状态栏、持续通知、中文通知增强、音乐识别、高优先级登录启动等能力。

### 独立维护与更新



* 仓库、程序名、安装目录、数据目录、计划任务、开始菜单快捷方式统一使用 **Smooth-S** 名称。

* 设置与个人数据保存在 `%LOCALAPPDATA%\Smooth-S`。从 Smooth U 升级时，首次启动会自动把 `%LOCALAPPDATA%\Smooth U` 迁移过来，并把标准启动项 / 高优先级计划任务迁移到新名称。

* 应用内更新只请求 `SunJianBai/smooth-S` 的 GitHub Releases；上游 Smooth 和 Smooth U 的更新只作为手动关注来源，不会被本程序自动拉取或覆盖本地改动。



![Smooth-S 磁贴开始菜单（浅色）](docs/images/smooth-s-tiles-light.png)

## 功能界面展示

以下界面沿用 Smooth 与 Smooth U 的文档截图，用于展示 Smooth-S 所继承和保留的能力；截图使用演示数据，不含个人隐私。

### 悬浮任务栏与精简状态栏



![Smooth 风格悬浮任务栏：系统监控、时钟、输入法、媒体胶囊和窗口按钮](docs/images/u-bar.png)



| 精简状态栏                                             | 输入法与键盘布局                                                |
| ------------------------------------------------- | ------------------------------------------------------- |
| ![精简栏显示时间、电量、输入法和网络音量](docs/images/u-compact.png) | ![选择 Windows 键盘布局与输入法](docs/images/u-menu-language.png) |

### 托盘、快捷设置与音量混合器



| 托盘图标固定与展开                                       | 快捷设置与应用音量混合器                                     |
| ----------------------------------------------- | ------------------------------------------------ |
| ![在悬浮栏显示并展开已固定的托盘图标](docs/images/tray-pins.png) | ![快捷设置、Wi-Fi、蓝牙、电源和分应用音量](docs/images/mixer.png) |

### 标准开始菜单（继承自 Smooth U）

Smooth-S 保留原有的标准悬浮开始菜单，并新增可并列切换的原生磁贴开始菜单。



| 标准开始菜单：栏目折叠                                                | 文件夹收纳                                                 |
| ---------------------------------------------------------- | ----------------------------------------------------- |
| ![标准开始菜单：固定区、最近使用和所有应用可折叠](docs/images/u-start-folded.png) | ![标准开始菜单：文件夹收纳与解散文件夹](docs/images/u-start-folder.png) |

### 外观与常规设置



| 外观设置                                                         | 常规与登录启动设置                                                     |
| ------------------------------------------------------------ | ------------------------------------------------------------- |
| ![外观设置：液态玻璃、主题、背景、着色与悬浮栏阴影](docs/images/u-settings-look.png) | ![常规设置、语言与随 Windows 启动选项](docs/images/u-settings-general.png) |

## 下载与运行



1. 在 [Smooth-S Releases](https://github.com/SunJianBai/smooth-S/releases/latest) 下载 **Smooth-S-x64.zip** 并解压到长期使用的位置；也可以直接下载单文件 **Smooth-S.exe**（ARM64 设备使用 **Smooth-S-arm64.exe**）。

2. 如果正在运行 Smooth U、Smooth 或 Start11，请先退出，避免多份任务栏替代程序同时运行。

3. 双击 **Smooth-S.exe**，按首次设置页面选择是否替代系统任务栏与接管 Win 键。

4. 再次运行同一程序可打开设置；语言可在 **设置 → 通用 → 语言 → 简体中文** 切换。

退出时右键时钟选择 “退出”。若程序异常结束后 Windows 任务栏没有恢复，可在程序所在目录打开 PowerShell 执行：



```
& '.\Smooth-S.exe' --restore
```

## 从 Smooth U 迁移

无需手动复制文件：退出 Smooth U 后直接启动 Smooth-S，程序会自动完成：



* 将 `%LOCALAPPDATA%\Smooth U` 迁移为 `%LOCALAPPDATA%\Smooth-S`；

* 将高优先级计划任务或标准 Run 自启项迁移到 `Smooth-S` 名称；

* 保留原有 `config.toml` 中的磁贴、群组、外观和任务栏设置。

如果曾用过原版 Smooth，也可手动把它的 `config.toml` 复制到 `%LOCALAPPDATA%\Smooth-S`，不要复制 `taskbar.txt` 和 `update.json`。

## 构建

需要 Windows 11、Rust 1.90 或更新版本，以及 Visual Studio C++ 构建工具：



```
cargo build --release -p smooth-shell
# 可执行文件：target\release\smooth.exe（发布时重命名为 Smooth-S.exe）
```

发布包由 `scripts/package.ps1` 生成 `Smooth-S.exe`、`Smooth-S-arm64.exe` 与 `Smooth-S-<arch>.zip`；打 `v*` 标签后 GitHub Actions 会校验版本号、运行测试、构建、生成校验和并发布到本仓库 Releases。

## 文档



* [中文使用指南](docs/zh-CN.md)

* [English notes](docs/en.md)

* [液态玻璃参数说明](docs/liquid-glass.md)

* [更新日志](CHANGELOG.md)

* [参与开发与构建](CONTRIBUTING.md)

## 致谢与许可

Smooth-S 基于 [fursonek/smooth](https://github.com/fursonek/smooth) 与 [Walifun/Smooth-U](https://github.com/Walifun/Smooth-U)，并参考了 [basarersek/smooth](https://github.com/basarersek/smooth)、[ShouHe158/Smooth-U](https://github.com/ShouHe158/Smooth-U) 的部分实现。感谢原作者及所有贡献者。

项目沿用 **GPL-3.0** 许可证（`motion`、`shapes`、`compose` 仍按 MIT 或 Apache-2.0）。Smooth-S 是非官方衍生项目，与原作者及 Microsoft 均无隶属关系。