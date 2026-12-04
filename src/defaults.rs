//! 新项目默认配置与示例剧情。

pub const DEFAULT_TITLE: &str = "Ngal 视觉小说引擎";

const GAME_JSON_TEMPLATE: &str = r#"{
  "title": "%TITLE%",
  "logo": "logo.png",
  "background": "bg.png",
  "bgm": "bg.mp3",
  "index": "dialogue.ng",
  "menu_layout": 1,
  "splash_screens": [
    "logo.png"
  ],
  "font": ""
}"#;

const STORY_TEMPLATE: &str = r#"# ngal-gui 0.5.0 默认示例剧情
# 命令行: ngal-gui new <目录> / status / build
# 画面指令: img:文件:槽位1-5:比例:不透明度:flip
#           img:1~img:5 关闭单个槽位，img: 关闭全部
#           head:头像文件:比例 在名字牌旁显示圆形头像
# 完整语法见 剧情编写教程.md

[welcome]
第一章
load:index

[index]
name = 嘉豪
bg:bg.png
music:bg.mp3
img:logo.png:3:50%
head:logo.png:80%
系统:欢迎来到 %TITLE%！
系统:按回车键，等待2秒
sleep:2
系统:2秒等待结束。
系统:你好用户:hello.mp3
系统:当前时间 $(date)
系统:当前用户 $(whoami)\n当前目录 $(pwd)
img:logo2.png
img:
系统:当前默认名字：{name}
input:请输入你的名字:name
{name}：我的名字是：{name}！
变量运算
a = 13
系统:a的值为{a}
b = 78
系统:b的值为{b}
c = a + b
系统:相加计算结果为 {c}
系统:下面是选项选择
score = 10
系统:当前分数为{score}
choose:接受冒险(分数+8):accept|拒绝冒险(分数-5):refuse

[accept]
系统:你接受了冒险！
score = score + 8
系统:当前分数 {score}
load:jx

[refuse]
系统:你拒绝了冒险！
score = score - 5
系统:当前分数 {score}
load:jx

[jx]
system:if判断功能
if score >= 10: good_end
load:bad_end

[good_end]
系统:当前分数大于或等于10
系统:🤓 完美结局！得分 {score}
load:exit

[bad_end]
系统:分数小于10
系统:😭 遗憾结局。得分 {score}
load:exit

[exit]
系统:游戏结束
bg:
music:
end
"#;

pub fn default_game_json(title: &str) -> String {
    GAME_JSON_TEMPLATE.replace("%TITLE%", title)
}

pub fn default_story(title: &str) -> String {
    STORY_TEMPLATE.replace("%TITLE%", title)
}
