# ngal-gui

使用 Rust 和 egui 构建的 ngal 视觉小说引擎图形界面（当前版本：0.5.2）。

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

在 GitHub Actions 的 **Android ARM64 APK** 工作流中下载 `ngal-gui-android-arm64` 构建产物，解开产物压缩包后安装 `app-debug.apk`。工作流支持手动运行，并在 `main` 推送、拉取请求和 `ngal-gui-*` 标签推送时运行。APK 为调试签名，要求 Android 8.0 或更新版本以及 ARM64 设备。

推荐把游戏放在 `/storage/emulated/0/ngal/<游戏名>/`，目录里包含 `assets/game.json`。首次使用请在游戏库 **设置 → 授予“所有文件访问”权限**，然后应用会直接扫描这个目录：

- **游戏目录**（含 `assets/game.json`）：直接以该目录为工作目录运行，读取的就是你放在那里的 `assets/`，存档写在同目录的 `save/` 下，设置写在 `save/config.json`。
- **`.ngal` / `.zip` 文件**：直接按真实路径读取，存档写在文件旁边的 `save/` 下。

不授予“所有文件访问”时，也可以通过系统文件选择器打开 `.ngal` 或授权 `ngal/` 目录：这类访问方式只有读取权限，所以游戏会被临时读取或复制到应用私有目录，存档也落在应用内。

游戏库右上角 `⚙` 设置包括：启动时自动扫描、授予存储权限、重新扫描、更改游戏目录路径、查看错误日志、清除应用内游戏副本、关于。打开失败时错误页会显示具体原因（而不是笼统的 “Java exception”），并可一键复制；同样的信息保存在 `设置 → 查看错误日志`。

打包时如果把整个工程文件夹压缩成 `标题.zip`（即 `标题/assets/game.json`），现在也能直接识别，会自动去掉多余的一层目录。游戏卡片会显示 `game.json` 里配置的 logo，缺失时回退到引擎图标。游戏以横屏沉浸模式运行，从屏幕边缘滑动可临时显示系统栏。

Android 首版会提示并跳过 `video:`，剧本中的 `$(...)` 命令也停用。真机上的 rodio 音频、软键盘和文件选择器行为还需要验证。

APK 由 GitHub Actions 构建；仓库根目录运行 `workflow_dispatch`，或推送 `main`、拉取请求、`ngal-gui-*` 标签时触发。下载 `ngal-gui-android-arm64` artifact 解压安装。当前为 debug 签名测试包，不是 Play 商店 release APK。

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

编辑器有三种方式：

- **文本编辑**：直接写 ngal 剧本，带语法检查。
- **模块列表**：把对白、背景、立绘、音乐、选项、标签、跳转、等待、原文做成积木，按住 `⠿` 拖动排序，也可以上下移动、删除。
- **画布**：卡片在画布上自由摆放，保存时按从上到下、从左到右生成剧本。

左下角是独立的素材文件管理：列出 `assets/portraits`、`music`、`voices`、`videos`、`font` 里的文件。把图片或音乐拖进模块列表/画布，会自动生成对应的 `img:`、`music:` 模块；点击文件名可以复制资源路径。Android 上点 **⌨ 系统输入** 可以用手机输入法输入中文。

两种模式用“文本 → 模块”“模块 → 文本”手动转换，`Ctrl+S` 或右上角保存写回 `assets/dialog/`。新建剧情文件、修改游戏标题也可以在这里完成。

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

修改 `assets/game.json` 可设置游戏标题、主剧情入口、菜单背景、默认 BGM 和菜单布局。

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
