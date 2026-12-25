<p align="center">
  <img src="assets/icon.png" width="112" alt="puwdesk 图标">
</p>

<h1 align="center">puwdesk</h1>

<p align="center"><b>Windows 动态壁纸，内置一座空中花园和一座垂钓小岛。</b></p>

<p align="center">
  可以使用“空中花园”或“垂钓小岛”主题，也可以把自己的视频和图片设为壁纸。<br>
  使用 Rust 编写。玩游戏或使用全屏窗口时会自动暂停。
</p>

<p align="center"><a href="readme.vi.md">Tiếng Việt</a> · <a href="README.md">English</a> · <b>简体中文</b> · <a href="readme.kr.md">한국어</a> · <a href="readme.jp.md">日本語</a> · <a href="readme.th.md">ไทย</a> · <a href="https://github.com/erikpuw/puwdesk/releases/latest"><img src="https://img.shields.io/github/v/release/erikpuw/puwdesk?label=%E6%9C%80%E6%96%B0%E7%89%88%E6%9C%AC" alt="最新版本" valign="middle"></a></p>

> **请只从作者处下载。** puwdesk 仅在 [github.com/erikpuw/puwdesk](https://github.com/erikpuw/puwdesk) 发布。其他来源的副本可能已被改动。

<table>
  <tr>
    <td width="50%"><img src="docs/images/floating-garden.jpg" alt="云海之上的浮岛，岛上有一棵树和一个小池塘"></td>
    <td width="50%"><img src="docs/images/fishing-island.jpg" alt="老爷爷在栈桥上钓鱼，身后是他的房子、菜园和池塘"></td>
  </tr>
  <tr>
    <td align="center">正午的空中花园</td>
    <td align="center">垂钓小岛，鱼儿刚好咬钩</td>
  </tr>
</table>

## 功能

| 功能 | 说明 |
|---|---|
| **空中花园** | 云端之上的花园，昼夜跟随电脑时间，天气也会变化。点一下小鸟、戳一下蜜蜂或摇一摇树，它们都会有反应。 |
| **垂钓小岛** | 老爷爷在海边钓鱼、种菜、养鱼。点击岛上的东西，他就会走过去干活。左侧是开阔的海面，给桌面图标留出了位置。 |
| **视频** | 循环播放 MP4 或 MKV 文件，没有声音。 |
| **图片** | 支持 JPG 和 PNG 文件，有四种显示方式：填充、适应、拉伸和居中。首次打开 puwdesk 时，列表中已有一幅西贡的画。 |
| **列表** | 可以添加单个文件或整个文件夹，并显示预览。内容相同的文件会自动跳过。 |
| **自动暂停** | 有最大化或全屏窗口、玩游戏、锁屏或关闭显示器时，动态壁纸会定格为静态图片并释放内存。 |
| **六种语言** | 越南语、英语、简体中文、韩语、日语和泰语，可在设置中切换。 |

## 安装

从 [Releases](https://github.com/erikpuw/puwdesk/releases/latest) 下载安装程序并打开。需要 64 位的 Windows 10 或 11。

安装程序没有代码签名，因此 Windows SmartScreen 可能会发出警告。如需卸载，请前往“设置 → 应用”；您的偏好设置会保留。

## 使用

右键点击系统托盘中的 puwdesk 图标，可以打开设置或退出。

进入“视频”或“图片”，添加文件或点击“添加文件夹...”，然后点击预览图即可更换壁纸。“空中花园”和“垂钓小岛”在“主题”中。“语言”和“随 Windows 启动”在“常规”中。

<p align="center"><img src="docs/images/settings-en.png" width="560" alt="puwdesk 设置窗口（英文界面）的图片页，列表中有西贡的画"></p>

使用须知：

- puwdesk 只记住文件的位置。如果移动了文件，请重新添加。
- “添加文件夹...”不会搜索子文件夹。
- “从列表中移除”不会删除原文件。
- 如果视频无法播放，请尝试 H.264 版本。Windows N 还需要安装 Media Feature Pack。

## 空中花园

白天有小鸟、蝴蝶和蜜蜂，夜晚有萤火虫和流星。天气会在晴朗、有风、下雨和暴风雨之间变化。一切都在您的电脑上运行，无需联网。

摇树时可能会掉下 100 种物品中的一种，可以拖动或抛掷，其中有几件是成人向的搞笑物品。如果觉得画面动得太多，请在“主题”中打开“空中花园”旁边的“减少动态效果”。

如果想固定在某个时段或某种天气，请在“主题”中“空中花园”旁边的“时间”和“天气”列表里选择。

“音乐”和“音效”默认关闭，可以在同一处打开。音效会随天气和您点击的东西变化：风声、雨声、雷声，白天有鸟鸣，夜晚有蟋蟀声。全屏应用或游戏遮住桌面时，声音会停止。

## 垂钓小岛

白天，老爷爷会自己打理小岛。他采收菜地再重新播种，从树上摇下成熟的果子，照料池塘，然后回去钓鱼。点击栈桥、菜地、果树或池塘，他会先去做那件事。如果只想让他钓鱼，请在“主题”中关闭“老爷爷自己干活”。沙滩上的两个小摊分别打开“鱼类图鉴”和“收成一览”，puwdesk 会记住他钓到和采收的东西。

岛上有五种果树：芒果、橙子、莲雾、柚子和星苹果。屋后长着竹子，鸡在草地上刨食，鸭子在池塘里游水。到了夜晚或暴风雨时，它们会安静下来休息。

一只狗和一只猫在院子里闲逛。天黑或开始下雨时，它们会跑到门廊下，等到天亮雨停才出来。螃蟹从海里爬上来，在沙滩上跑一阵又回到海里。老爷爷经过时，鸡、狗和猫都会让到一旁。

小岛跟随您的电脑时间。傍晚他回家做饭，烟囱里会冒出炊烟。夜里他会睡觉，点击也叫不醒他。下雨时他照常干活，暴风雨时则待在屋里。

“垂钓小岛”旁边的“时间”和“天气”列表可以固定某个时段或某种天气。植物仍按真实时间生长。

“垂钓小岛”有自己的“音乐”和“音效”，同样默认关闭。打开后可以听到海浪和风雨声、他的脚步声、开关门声、抛竿声，以及钓鱼和采收的声音。

为了减轻电脑负担，它以每秒 30 帧运行。它也有单独的“减少动态效果”选项，就在“主题”中它的旁边。

## 构建

需要 Rust (MSVC) 和 Microsoft C++ Build Tools。

```powershell
cargo test --locked
cargo build --release --locked
```

主题的美术素材不在此仓库中，因此自行构建的版本只能显示视频和图片。另请参阅[哪些内容会放到 GitHub](docs/github-content.md)（越南语）。

## 许可证

源代码采用 [MIT](LICENSE) 许可证。随附库的许可证见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
