# ngal-gui

使用 Rust 和 egui 构建的 ngal 视觉小说引擎图形界面（当前版本：0.3.0）。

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

Windows 版会把程序所在目录作为工作目录，首次运行会在旁边自动创建 `assets/` 与 `save/`。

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
