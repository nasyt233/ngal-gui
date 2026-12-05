# ngal-gui

使用 Rust 和 egui 构建的 ngal 视觉小说引擎图形界面（当前版本：0.5.0）。

## 安装

Linux / macOS 一键安装脚本：

```sh
bash -c "$(curl -L https://raw.gitcode.com/nasyt/ngal-gui/raw/main/install.sh)"
```

Windows（PowerShell）：

```powershell
irm https://raw.githubusercontent.com/nasyt233/ngal-gui/main/install.ps1 | iex
```

也可以直接到 [Releases](https://github.com/nasyt233/ngal-gui/releases) 下载对应平台的单文件程序：

- `ngal-gui-<版本>-win-amd64.exe` / `ngal-gui-<版本>-win-arm64.exe`
- `ngal-gui-<版本>-linux-amd64` / `ngal-gui-<版本>-linux-arm64`
- `ngal-gui-<版本>-macos-amd64` / `ngal-gui-<版本>-macos-arm64`

没有参数时在当前目录运行游戏；也可以传目录或 `.ngal` 打包文件。

## Android（ARM64）

到 [Releases](https://github.com/nasyt233/ngal-gui/releases) 下载 `ngal-gui-<版本>-android-arm64.apk` 安装即可（发布时会自动附带安装包）。也可以在 GitHub Actions 的 **Android ARM64 APK** 工作流里下载 `ngal-gui-android-arm64` 产物。工作流支持手动运行，并在 `main` 推送和拉取请求时运行。

安装包统一用同一把签名，新的版本可以直接覆盖安装升级。应用包名是 `top.nasyt.ngal`，如果你装过更早的 `top.hoha.nasyt.ngalgui` 版本，需要先卸载旧版。要求 Android 8.0 或更新版本以及 ARM64 设备。

推荐把游戏放在 `/storage/emulated/0/ngal/<游戏名>/`，目录里包含 `assets/game.json`。首次使用请在游戏库 **设置 → 授予“所有文件访问”权限**，然后应用会直接扫描这个目录：

- **游戏目录**（含 `assets/game.json`）：直接以该目录为工作目录运行，读取的就是你放在那里的 `assets/`，存档写在同目录的 `save/` 下，设置写在 `save/config.json`。
- **`.ngal` / `.zip` 文件**：直接按真实路径读取，存档写在文件旁边的 `save/` 下。

不授予“所有文件访问”时，也可以通过系统文件选择器打开 `.ngal` 或授权 `ngal/` 目录：这类访问方式只有读取权限，所以游戏会被临时读取或复制到应用私有目录，存档也落在应用内。

游戏卡片右边的「⋯」里有 **游戏设置**（打开编辑器并直接进入设置）和 **分享游戏包**（目录类游戏会先打成 zip 再分享）。

### Tyranor-Next 模块版

除了普通版，还会额外构建一个 **Tyranor-Next 运行时模块** 安装包（包名 `com.tyranor.runtime.ngal`），供 [Tyranor-Next](https://github.com/SIRENA-Core/Tyranor-Next) 识别和启动 ngal 游戏：

- 和普通版是两个独立应用，可以同时安装，互不影响。
- 在 Tyranor-Next 的「引擎模块管理」里启用后，扫描会把含 `assets/game.json` 的目录识别成 ngal 游戏。
- 启动时 Tyranor-Next 把游戏目录交给模块，游戏直接在该目录运行，存档写在同目录 `save/` 下。
- 模块版需要自己授予一次「所有文件访问」权限。
- 构建产物：`ngal-gui-<版本>-tyranor-module.apk`，由单独的 **Tyranor-Next 运行时模块 APK** 工作流构建。

在系统的文件管理器里点 `.ngal` 或 `.zip`，可以选择用 ngal-gui 打开，确认后会导入到游戏目录。

游戏库右上角 `⚙` 设置包括：启动时自动扫描、授予存储权限、重新扫描、更改游戏目录路径、查看错误日志、清除应用内游戏副本、关于。打开失败时错误页会显示具体原因（而不是笼统的 “Java exception”），并可一键复制；同样的信息保存在 `设置 → 查看错误日志`。

打包时如果把整个工程文件夹压缩成 `标题.zip`（即 `标题/assets/game.json`），现在也能直接识别，会自动去掉多余的一层目录。游戏卡片会显示 `game.json` 里配置的 logo，缺失时回退到引擎图标。游戏以横屏沉浸模式运行，从屏幕边缘滑动可临时显示系统栏。

Android 版暂不支持视频：剧情里的 `video:` 会提示并跳过，剧本中的 `$(...)` 命令也停用。中文输入已经统一走系统输入法；真机上的音频播放和文件选择器行为还需要继续验证。

APK 由 GitHub Actions 构建，打 `ngal-gui-*` 标签发布时会和桌面版一起放进 Releases。安卓任务也可以单独手动运行。

[Android 构建记录](https://github.com/nasyt233/ngal-gui/actions/workflows/android.yml)

## 自定义字体

把 `.ttf` / `.otf` / `.ttc` 放进 `assets/font/`，然后在 `assets/game.json` 里写：

```json
"font": "NotoSerifSC.ttf"
```

`font` 可以留空：引擎会使用 `assets/font/` 里找到的第一个字体，再退回系统字体。打包模式下字体也会一起打进 `.ngal`。游戏内 **设置 → 字体** 可以在已放入的字体之间切换，选择会保存在 `save/config.json`；如果系统完全没有中文字体，放入字体文件即可正常显示。

## 内容编辑器

```sh
ngal-gui edit            # 编辑当前目录的项目
ngal-gui edit ./my-game  # 编辑指定项目
```

Android 上在游戏库点 **＋ 创建游戏**（会自动建好目录并进入编辑器），或点外部目录游戏卡片上的 **编辑**。

编辑器有两种方式：

- **文本编辑**：直接写 ngal 剧本，命令、说话人、注释会分色显示，带语法检查和撤销（`Ctrl+Z`）。
- **画布**：模块做成卡片，从上往下排列。按住空白处可以拖动画面，滚轮或双指捏合可以放大缩小，卡片和网格会一起变；工具栏还有 `－`、`＋`、`1:1`。新插入的卡片会自动跟到视野里。

界面布局：顶部是模式切换、保存、帮助和退出；左边上半是模块面板（对白、输入、背景、立绘、头像、音乐、分支、场景标记、加载、等待、视频、命令、结束）和项目按钮，下半是剧情文件和素材；中间是画布或文本区；右边是属性面板，屏幕窄时改成浮窗；底部是状态栏，显示模块数、字数和光标位置。

点卡片或「属性」就能改内容，改动即时生效。右边可以直接选图片、音乐、配音和标签，图片会显示预览，音乐和配音可以试听。左栏的素材也可以拖到画布直接生成模块。左栏、右栏的宽度都能拖动调整。

项目按钮里有 **打包游戏**，可以把 `assets/` 打包成加密的 `.ngal` 或普通 `.zip`，适合直接发给别人。

Android 上所有输入框都用系统输入法，可以正常打中文；文本模式还可以点「⌨ 系统输入法」一次编辑整篇剧情。右上角的「退出」会先保存再关闭。

## 命令行

```sh
ngal-gui                      # 在当前目录运行
ngal-gui ./my-game            # 运行指定项目
ngal-gui ./my-game.ngal       # 直接运行打包好的游戏
ngal-gui new 111              # 创建 111 项目（game.json 标题同步为 111）
ngal-gui status 111           # 检查缺失的图片/音乐/语音/视频/剧情/标签
ngal-gui status 111 --json    # JSON 输出，方便脚本处理
ngal-gui build 111            # 打包为 标题.ngal
ngal-gui build 111 out.ngal   # 指定输出文件
ngal-gui build 111 --plain    # 打包为可直接解压的 zip（不加密）
ngal-gui info out.ngal        # 查看打包信息
ngal-gui edit [目录]          # 打开内容编辑器（文本 / 拖拽模块）
ngal-gui help / version
```

`status` 会遍历 `assets/dialog` 下所有 `.ng`/`.txt`，检查 `bg:`、`img:`、`head:`、`music:`、语音后缀、`video:`、`load:` 引用的文件，以及 `load:` 目标标签是否存在。

## 打包与免解压运行

`ngal-gui build` 把整个 `assets/` 压缩加密成单文件 `xxx.ngal`。运行时资源全部在内存中读取，不会解压出 `assets/`，只会在 `.ngal` 旁边创建存档目录：

```text
xxx.ngal
save/
├── slot_1.json
└── config.json
```

存档和设置都写在 `save/` 里；`config.json` 是游戏设置，可直接备份或删除恢复默认。

加密包以 `NGAL` 魔数开头，无法直接解压；加 `--plain` 打包则输出**标准 zip**，可以直接用解压工具打开查看 `assets/`，同时仍然可以用 `ngal-gui xxx.ngal` 运行。加密仅用于防止普通用户直接解压，不是强安全方案。

## 开始编写剧情

默认示例在 [`assets/dialog/dialogue.ng`](assets/dialog/dialogue.ng)，完整语法和资源说明见根目录 [`剧情编写教程.md`](剧情编写教程.md)。

剧本支持标签跳转、角色台词、变量、玩家输入、分支选项、条件判断、背景与立绘切换、最多 5 个同屏立绘、圆形头像、BGM、语音、等待和视频。

## 资源目录

- `assets/dialog/`：主剧情和其他 `.ng` 剧情文件。
- `assets/portraits/`：背景图、角色立绘、启动图和窗口图标。
- `assets/music/`：BGM。
- `assets/voices/`：逐句语音。
- `assets/videos/`：剧情视频。
- `save/`：自动创建的存档目录。

修改 `assets/game.json` 可设置游戏标题、主剧情入口、菜单背景、默认 BGM 和菜单布局。`index` 既支持 ngal-gui 的 `dialogue.ng`（相对 `assets/dialog/`），也兼容旧版 ngal 终端引擎的 `dialog/dialogue.ng`（相对 `assets/`）。

## 音频与视频

- `music:chapter/theme.mp3` 循环播放 `assets/music/chapter/theme.mp3`；`music:` 停止当前 BGM。
- `角色:台词:chapter/hello.ogg` 播放 `assets/voices/chapter/hello.ogg`。换到下一句时会停止上一句语音。
- 支持 MP3、WAV、Ogg Vorbis、FLAC 音频格式；BGM 和语音音量可在游戏设置中分别调节。
- `video:opening.mp4` 播放 `assets/videos/opening.mp4`。播放完成后自动继续剧情；点击“跳过视频”后还需再次确认。
- 视频画面需要系统安装 FFmpeg（Windows 可把 `ffmpeg.exe` 放在 `ngal-gui.exe` 同目录，或加入 PATH）。Debian/Ubuntu 从源码构建还需 `pkg-config` 与 `libasound2-dev`。

## 画面指令速查

```text
img:characters/a.png:1:90%           # 第 1 个槽位（左 10%）
img:characters/b.png:2:90%:80%       # 第 2 个槽位，80% 不透明度
img:characters/c.png:3:90%:60%:flip  # 中间槽位，60% 不透明度并镜像
img:2                                 # 关闭第 2 个槽位
img:                                  # 关闭全部立绘
head:characters/a_face.png:100%      # 名字牌旁的圆形头像
head:                                 # 关闭头像
```

五个立绘槽位按屏幕宽度均匀排列，相邻中心间隔 20%。完整参数说明见 [`剧情编写教程.md`](剧情编写教程.md)。

## 游戏内操作

游玩时按 `Esc` 进入游戏设置，可继续游戏、存档、读档或确认返回主菜单。右下角对白工具栏提供 Auto、Skip、历史记录、快捷存取、存档、读档和设置。
