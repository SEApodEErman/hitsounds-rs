# hitsounds-rs 界面文本：简体中文（D-150、D-151、D-153）。
#
# 术语表（简体中文 osu! 音效制作）：
#   Base layer           = 基础层
#   Difficulty layer     = 难度层
#   Difficulty           = 难度
#   Mapset               = 谱面集
#   Hitsound(s)          = 音效
#   Hit(s) (on timeline) = 音效点
#   Note(s)              = 音符
#   Moment(s)            = 时刻
#   Channel              = 通道（采样通道 / 乐器通道）
#   Channel rack         = 通道栏
#   Step / Step pad      = 步进格
#   Sample               = 采样（皮肤采样 / 采样库 / 采样文件夹）
#   Sample set           = 采样组（保留 Normal / Soft / Drum）
#   Sample index         = 采样编号
#   Hitsound slot / Slot = 音效槽位 / 槽位
#   Hit volume           = 音效音量（音效音量轨）
#   Drum stem            = 鼓组分轨（鼓组分离）
#   Keysounds            = 键音（键音套件 / 套件）
#   Piano roll           = 钢琴卷帘
#   Velocity             = 力度
#   Bookmark             = 书签
#   Kiai                 = Kiai
#   Greenline            = 绿线
#   Redline              = 红线
#   Playhead             = 播放头
#   Snap / Snap divisor  = 吸附 / 吸附分度（节拍吸附）
#   Waveform             = 波形
#   Mixer                = 混音器（推子 / 监听音量）
#   Browser              = 浏览器
#   Difficulty review    = 难度审查
#   Fallback             = 回退（回退通道）
#   Orphaned             = 孤立音效
#   Empty                = 无音效 / 空物件
#   Override             = 覆盖（单难度覆盖）
#   Lone additions       = 独立附加音
#   Slider head/repeat/end/tick/body = 滑条头 / 折返点 / 滑条尾 / 滑条点 / 滑条体
#   Circle / Spinner     = 圆圈 / 转盘
#   Object / Objects lane = 物件 / 物件轨
#   Guide                = 参考轨 / 参考线
#   保留原样（D-153）：hitnormal, hitwhistle, hitfinish, hitclap, sliderslide,
#   slidertick, sliderwhistle, .osu, osu!, osu!stable, osu!catch, osu!mania,
#   SoundFont, MIDI, HT-Demucs, ONNX Runtime, BPM, ms, WAV, OGG, MP3, FLAC,
#   Mapping Tools, Hitsound Copier, hitsounds-rs, Normal / Soft / Drum。

## 语言选择器，固定在应用设置标签页上方（D-150）

language-label = 语言
language-hint = 界面所用的语言。每种语言都以其自身的名称列出，方便你随时找到自己的语言。
language-system-default = 系统默认（{ $language }）

## 标题栏：窗口按钮与文件、编辑、视图、工具、帮助菜单（D-61）

menu-close = 关闭
menu-restore = 还原
menu-maximize = 最大化
menu-minimize = 最小化
menu-file = 文件
menu-new-project-from-mapset = 从谱面集新建项目…
menu-new-project-from-a-hitsounded = 从已配音效的难度新建项目…
menu-new-pattern = 新建样式…
menu-open-project = 打开项目…
menu-open-recent = 打开最近项目
menu-the-project-file-could-not = 找不到该项目文件
menu-save-project = 保存项目
menu-close-project = 关闭项目
menu-back-to-the-editor = 返回编辑器
menu-export = 导出…
menu-import-midi = 导入 MIDI…
menu-import-hitsounds-from-a-difficulty = 从难度导入音效…
menu-reload-midi = 重新加载 MIDI
menu-linked-midi = 已关联的 MIDI
menu-reload = 重新加载
menu-edit-link-settings = 编辑关联设置…
menu-edit-volume-curve = 编辑所选通道的音量曲线
menu-unlink = 取消关联
menu-project-settings = 项目设置…
menu-change-mapset = 更换谱面集…
menu-app-settings = 应用设置…
menu-exit = 退出
menu-edit = 编辑
menu-undo = 撤销
menu-redo = 重做
menu-select-all-hits = 全选音效点
menu-deselect = 取消选择
menu-delete-selected-hits = 删除所选音效点
menu-cut-selected-hits = 剪切所选音效点
menu-copy-selected-hits = 复制所选音效点
menu-paste-at-the-playhead = 在播放头处粘贴
menu-place-hit-at-the-playhead = 在播放头处放置音效点
menu-group-selected-notes-into-moments = 将所选音符合并为时刻
menu-add-channel = 添加通道
menu-rename-selected-channel = 重命名所选通道
menu-view = 视图
menu-zoom-in = 放大
menu-zoom-out = 缩小
menu-zoom-in-gesture = { $alt }+滚轮向上
menu-zoom-out-gesture = { $alt }+滚轮向下
menu-fit-the-whole-song = 适配整首歌曲
menu-follow-the-playhead = 跟随播放头
menu-keep-the-playhead-in-place = 固定播放头位置
menu-show-the-waveform = 显示波形
menu-show-clips-strip = 显示片段条
menu-layer = 图层
menu-base-all-difficulties = 基础层（所有难度）
menu-interface-scale = 界面缩放
menu-larger = 放大
menu-smaller = 缩小
menu-command-palette = 命令面板…
menu-tools = 工具
menu-snap = 吸附
menu-listen-to = 监听音源
menu-song = 原曲
menu-drum-stem = 鼓组分轨
menu-no-stem-yet-separate-or = 尚无分轨：请在“工具”中分离或导入
menu-mute-music = 静音音乐
menu-mute-all-channels = 静音全部通道
menu-next-issue = 下一个问题
menu-previous-issue = 上一个问题
menu-previous-bookmark = 上一个书签
menu-next-bookmark = 下一个书签
menu-go-to-the-start = 回到开头
menu-refresh-from-the-mapset = 从谱面集刷新
menu-cancel-drum-separation = 取消鼓组分离
menu-separate-drum-stem-from-the = 从原曲分离鼓组分轨
menu-import-drum-stem = 导入鼓组分轨…
menu-help = 帮助
menu-gestures-and-shortcuts = 操作与快捷键
menu-about-hitsounds-rs = 关于 hitsounds-rs
menu-warnings = 警告  { $count }
menu-make-pattern = 用所选内容创建样式
menu-collapse-all-groups = 折叠所有分组
menu-expand-all-groups = 展开所有分组
menu-reset-all-row-heights = 重置所有行高

## 状态栏（D-57）

status-unsaved-changes = 有未保存的更改
status-saved = 已保存
status-no-project-open = 未打开项目
status-show-the-warnings = 显示警告
status-warnings = { $count } 条警告
status-snap = 吸附 1/{ $divisor }
status-selected = 已选 { $count } 项

## 首页：主视觉、初始设置（D-161）与最近项目

home-a-hitsound-workspace-for-osu = 专为 osu!stable 打造的音效工作区
home-new-project-from-mapset = 从谱面集新建项目
home-set-skin-folder = 设置皮肤文件夹
home-open-project = 打开项目…
home-open-project-json = 打开 project.json
home-start-from-hitsounds = 从现有音效开始…
home-start-a-project-from-a = 从已配音效的难度（standard、catch 或 mania 分层难度）创建项目：已混音的采样会被拆分为每个声音一条独立通道
home-base-layer = 基础层
home-difficulty-layer = 难度层
home-ready = 就绪
home-setup-ready = 初始设置 · 就绪
home-collapse = 收起
home-configure = 配置
home-get-set-up = 初始设置
home-choose-your-samples-then-open = 先选择你的采样，再打开或创建项目
home-required = 必需
home-skin-samples = 皮肤采样
home-default-samples-configured = 已配置默认采样
home-for-default-hitsounds-in-preview = 用于预览和导出时的默认音效
home-choose-folder = 选择文件夹…
home-osu-songs-folder = osu! Songs 文件夹
home-mapsets-can-be-picked-by = 可按名称选择谱面集
home-pick-mapsets-by-name-instead = 按名称选择谱面集，无需手动浏览文件夹
home-optional-extras = 可选扩展
home-sample-library = 采样库
home-library-folders-configured = 已配置采样库文件夹
home-optional-folders-for-your-own = 可选：存放你个人采样的文件夹
home-add-folder = 添加文件夹…
home-drum-separation = 鼓组分离
home-drums-model-configured = 已配置鼓组模型
home-the-model-script-made-a = 模型脚本已生成模型
home-separate-drum-stems-in-the = 在应用内分离鼓组分轨
home-use-model = 使用模型
home-make-model = 生成模型…
home-keysounds = 键音
home-kits-in-your-library-and = 已在采样库中找到套件并添加 SoundFont
home-keysound-kits-found-in-your = 已在采样库中找到键音套件
home-soundfonts-added-for-instrument-channels = 已为乐器通道添加 SoundFont
home-kits-or-a-soundfont-for = 用于乐器通道和 MIDI 的键音套件或 SoundFont
home-add-soundfont = 添加 SoundFont…
home-recent-projects = 最近项目
home-projects-you-open-will-appear = 你打开过的项目会显示在这里。
home-pick-up-where-you-left = 继续上次的工作
home-open-a-project-json-to = 打开一个 project.json 以开始。
home-open-a-saved-session = 打开已保存的会话
home-project-file-is-missing = 找不到项目文件
home-remove-from-recent-projects = 从最近项目中移除
home-project-file-missing = 项目文件缺失
home-extras-set-up = 已配置 { $done } / { $total } 项可选扩展

## 对话框：通用标题与按钮、警告与保存确认

dialog-app-settings = 应用设置
dialog-project-settings = 项目设置
dialog-gestures-and-shortcuts = 操作与快捷键
dialog-about-hitsounds-rs = 关于 hitsounds-rs
dialog-warnings = 警告
dialog-save-your-changes = 保存更改？
dialog-command-palette = 命令面板
dialog-choose-a-mapset = 选择谱面集
dialog-close-dialog-esc = 关闭对话框（Esc）
dialog-settings-are-loading = 正在加载设置。
dialog-open-a-project-to-change = 请先打开一个项目以修改其设置。
dialog-this-project = 此项目
dialog-save-and-continue = 保存并继续
dialog-discard-changes = 放弃更改
dialog-cancel = 取消
dialog-add-whole-drive = 添加整个驱动器？
dialog-add-home-folder = 添加整个主文件夹？
dialog-whole-drive-scan = 扫描会列出该驱动器上的所有音频文件（包括系统声音），可能需要几分钟。你可以在浏览器中它所在的行停止扫描。
dialog-home-folder-scan = 扫描会列出主文件夹中的所有音频文件，可能需要几分钟。你可以在浏览器中它所在的行停止扫描。
dialog-add-anyway = 仍然添加
dialog-save-before-leaving = 离开前是否保存对“{ $project }”的更改？
dialog-close-esc = 关闭（Esc）

## 项目设置：谱面集、鼓组分轨（D-70）、回退、独立附加音、滑条音效

project-these-settings-are-saved-in = 这些设置仅保存在当前项目中。
project-project-file = 项目文件
project-mapset = 谱面集
project-the-osu-beatmap-folder-hitsounds = osu! 谱面文件夹。当磁盘上的难度文件发生变化时，hitsounds-rs 会自动重新加载。
project-change-mapset = 更换谱面集…
project-point-this-project-at-another = 将此项目指向另一个文件夹（例如在副本上制作完成后切回正式谱面集）。通道和音效点会保留，撤销即可切回。
project-refresh-now = 立即刷新
project-drum-stem = 鼓组分轨
project-none = 无
project-plays-on-every-object-that = 在没有任何音效点落点的物件上播放。每个难度也可以在“难度”面板中单独指定。
project-slider-sounds = 滑条音效
project-applies-wherever-a-slider-plays = 适用于所有使用自定义采样编号的滑条（编号为 0 的滑条保持皮肤音效）。在“难度审查”›“滑条点”中设置的自定义滑条点会覆盖此项。
project-slider-slide = 滑条滑动
project-slider-whistle = 滑条哨音
project-slider-tick = 滑条点
project-per-sample-set-normal-soft = 按采样组分别设置（Normal / Soft / Drum）
project-normal = Normal
project-soft = Soft
project-drum = Drum
project-same-as-all = 同全局设置
project-skin-default = 皮肤默认
project-silent-blank = 静音（空白）
project-custom-file = 自定义文件
project-play-sample = 试听采样
project-choose = 选择…
project-reset-to-same-as-all = 重置为“同全局设置”
project-clear-to-skin-default = 清除并恢复为“皮肤默认”
project-separated-in-hitsounds-rs = 在 hitsounds-rs 中分离
project-imported-file = 导入的文件
project-this-stem-no-longer-matches = 此分轨与当前歌曲不再匹配，请重新分离。
project-this-stem-could-not-be = 无法读取此分轨
project-no-drum-stem-yet = 尚无鼓组分轨
project-a-drum-only-track-with = 与原曲长度和偏移完全一致的纯鼓音轨。在编辑器中按 T 可切换监听它而非原曲。“从原曲分离”会在本机运行 HT-Demucs 鼓组模型，耗时约为歌曲时长的一半，期间你可以继续编辑。“导入文件”可使用其他途径（如网站）分离好的分轨。
project-separating = 正在分离…
project-separate-again = 重新分离
project-separate-from-song = 从原曲分离
project-onnx-runtime-onnxruntime-dll-is = { $os ->
    [windows] hitsounds-rs 同目录下缺少 ONNX Runtime（onnxruntime.dll），请重新安装以启用分离功能。
    [macos] hitsounds-rs 内缺少 ONNX Runtime（libonnxruntime.dylib），请重新安装以启用分离功能。
   *[other] hitsounds-rs 同目录下缺少 ONNX Runtime（libonnxruntime.so），请重新安装以启用分离功能。
}
project-choose-the-drums-model-in = 请先在“应用设置”中选择鼓组模型
project-replace-with-file = 用文件替换…
project-import-file = 导入文件…
project-remove = 移除
project-separation-needs-the-drums-model = 分离功能需要鼓组模型。
project-set-it-up-in-app = 在应用设置中配置
project-per-sample-set-overridden = 按采样组（已覆盖 { $count } 项）

## 应用设置（D-161）：配置与库、编辑器与音频、快捷键、更新

settings-these-settings-apply-to-every = 这些设置适用于本机上的所有项目。
settings-setup-libraries = 配置与库
settings-skin-songs-and-projects-folders = 皮肤、Songs 与项目文件夹、采样文件夹、SoundFont 及鼓组模型
settings-editor-audio = 编辑器与音频
settings-playback-hit-volume-lane-interface = 回放、音效音量轨、界面缩放与动效
settings-shortcuts = 快捷键
settings-search-and-change-every-keyboard = 搜索并修改所有键盘快捷键
settings-updates = 更新
settings-check-for-and-install-updates = 检查并安装更新
settings-skin-sample-folder = 皮肤采样文件夹
settings-the-folder-with-osu-s = 存放 osu! 默认音效（normal-hitnormal.wav 等）的文件夹。未指定自定义采样的通道在编辑器和导出时都会使用这里的采样。
settings-this-folder-is-not-available = 此文件夹不可用
settings-change-folder = 更换文件夹…
settings-choose-folder = 选择文件夹…
settings-clear = 清除
settings-osu-songs-folder = osu! Songs 文件夹
settings-new-project-and-change-mapset = “新建项目”和“更换谱面集”会像 osu! 选歌界面一样按名称列出此文件夹中的谱面集。列表会在启动间缓存，并在每次打开时检查变更。
settings-found-in-your-osu-install = 已在你的 osu! 安装目录中找到
settings-no-osu-install-was-found = { $os ->
    [macos] 未在“应用程序”中找到 osu! 应用
    [linux] 无法自动找到通过 Wine 运行的 osu!，请选择其 Wine 前缀中的 Songs 文件夹
   *[other] 未在常见路径找到 osu! 安装目录
}
settings-use-the-osu-install = { $os ->
    [linux] 清除
   *[other] 使用 osu! 安装目录
}
settings-forget-this-folder-and-use = { $os ->
    [linux] 清除此文件夹设置
   *[other] 清除此文件夹，改为使用 osu! 安装目录中的 Songs 文件夹（若存在）
}
settings-projects-folder = 项目文件夹
settings-new-projects-are-created-here = 新建项目会自动以谱面集命名并创建在此处，不再每次询问。未设置时，hitsounds-rs 每次都会询问保存位置。项目保存在谱面集外部，因为提交 Rank 前必须清理未使用的文件。
settings-this-folder-is-not-available-2 = 此文件夹不可用，因此新建项目时会询问保存位置
settings-ask-each-time = 每次询问
settings-sample-folders = 采样文件夹
settings-folders-with-your-own-hitsound = 存放你个人音效采样的文件夹，会显示在“浏览器”中。
settings-remove-this-folder-from-the = 从浏览器中移除此文件夹
settings-add-folder = 添加文件夹…
settings-soundfonts = SoundFont
settings-soundfont-sf2-files-whose-presets = 供乐器通道使用的 SoundFont（.sf2）文件。音符会按音高与时长各渲染一次并存入项目。
settings-remove-this-soundfont-from-the = 从列表中移除此 SoundFont
settings-add-soundfont = 添加 SoundFont…
settings-drum-separation-model = 鼓组分离模型
settings-the-ht-demucs-ft-drums = ONNX 格式的 HT-Demucs FT 鼓组模型，供“项目设置”中的“从原曲分离”使用。由于 Demucs 权重的许可证尚不明确，hitsounds-rs 无法直接附带，需要你在本机生成一次。
settings-this-file-is-not-available = 此文件不可用
settings-onnx-runtime-onnxruntime-dll-is = { $os ->
    [windows] hitsounds-rs 同目录下缺少 ONNX Runtime（onnxruntime.dll），因此无法使用分离功能。
    [macos] hitsounds-rs 内缺少 ONNX Runtime（libonnxruntime.dylib），因此无法使用分离功能。
   *[other] hitsounds-rs 同目录下缺少 ONNX Runtime（libonnxruntime.so），因此无法使用分离功能。
}
settings-make-drums-model-ps1-made = { $os ->
    [windows] make-drums-model.ps1 已生成模型：
   *[other] make-drums-model.sh 已生成模型：
}
settings-use-this-model = 使用此模型
settings-hitsounds-rs-loads-the-file = hitsounds-rs 会加载一次该文件以确认它是鼓组模型
settings-1-write-the-script-explorer = { $os ->
    [windows] 1. 生成脚本，资源管理器会自动定位到该文件。
    [macos] 1. 生成脚本，访达会自动定位到该文件。
   *[other] 1. 生成脚本，文件管理器会自动定位到该文件。
}
settings-make-the-model-script = 生成模型脚本…
settings-2-right-click-make-drums = { $os ->
    [windows] 2. 右键点击 make-drums-model.ps1，选择“使用 PowerShell 运行”。
   *[other] 2. 在该文件夹中打开终端并运行 ./make-drums-model.sh。
}
settings-it-downloads-the-official-weights = 脚本会下载官方权重（80 MB）以及转换所需的 Python 工具（约 1 GB），转换完成后自动清理工具。预计需要几分钟。
settings-3-when-it-says-done = 3. 提示完成后，“使用此模型”按钮会出现在这里。
settings-already-have-the-onnx-file = 已经有 .onnx 文件了？直接选择即可。
settings-change-model = 更换模型…
settings-choose-model = 选择模型…
settings-slowed-playback = 减速播放
settings-below-1-00-the-song = 低于 1.00× 时保持原调放慢播放，让轻音和低频部分依然清晰。关闭后将像磁带一样降调减速：音高变低，但每个起音都与原速同样锐利，有时更便于判断节奏。
settings-keep-the-songs-pitch-when = 减速播放时保持歌曲原调
settings-sample-set-merges = 采样组合并
settings-when-channels-of-different-sample = 当不同采样组的通道同时播放同类音效时，排序靠上的通道的采样组胜出，其余通道会混入其中（与 Mapping Tools 一致）。谱面听起来与你制作的一样，但关闭谱面音效的玩家在该处只会听到胜出组的皮肤音效。开启此项可在难度中显示合并标记：合并通道的行头与对应音效点下方会出现琥珀色标记，并在“难度审查”中显示“采样组已合并”问题。
settings-show-where-sample-sets-merge = 显示采样组合并位置
settings-hit-volume-lane = 音效音量轨
settings-adding-a-volume-point-takes = 默认需要 { $ctrl }+点击 才能添加音量点，以防误触改变曲线。开启后单击即可直接添加；误添时按 { $undo } 撤销即可。
settings-add-volume-points-with-a = 单击直接添加音量点
settings-overview-lock-help = 点击或拖动轨道下方的进度条会把播放头移到该处。锁定播放头后，可用进度条浏览歌曲：只移动视图，播放头保持不动。
settings-overview-lock-playhead = 在歌曲总览上锁定播放头
settings-interface-scale = 界面缩放
settings-makes-text-and-controls-larger = 在系统显示缩放的基础上放大或缩小文字与控件。界面缩放快捷键（默认为 { $larger } 和 { $smaller }）可逐级切换。
settings-the-window-would-not-fit = 此缩放比例下窗口会超出当前屏幕
settings-motion = 动效
settings-reduce-motion = 减弱动态效果
settings-follow-the-windows-setting = 跟随系统设置
settings-following-the-windows-animation-setting = 当前跟随系统动画设置。
settings-keyboard-shortcuts = 键盘快捷键
settings-search-shortcuts = 搜索快捷键
settings-clear-the-search = 清除搜索
settings-click-change-and-press-the = 点击“修改”并按下新按键，可搭配 { $ctrl }、{ $shift } 或 { $alt }。若该按键已被其他操作占用，会自动转移过来。Esc、{ $copy }、{ $cut } 和 { $paste } 不可修改。
settings-no-shortcut-matches-that-search = 没有匹配的快捷键。
settings-reset-every-shortcut = 重置所有快捷键
settings-press-a-key-esc-cancels = 请按键（Esc 取消）
settings-no-key = 未绑定
settings-or = 或
settings-change = 修改
settings-remove-the-key = 清除按键
settings-back-to-no-key-as = 恢复默认（未绑定）
settings-hitsounds-rs-asks-github-releases = hitsounds-rs 启动时会向 GitHub Releases 查询新版本，在后台下载并于关闭应用时自动安装。不会发送其他任何信息。
settings-check-for-updates-when-hitsounds = 启动 hitsounds-rs 时检查更新
settings-restart-to-update = 重启以更新
settings-whats-new = 更新日志
settings-check-now = 立即检查
settings-close-hitsounds-rs-asking-to = 关闭 hitsounds-rs（会先提示保存），安装更新并重新启动
settings-presets = { $count } 个预设
settings-key-reserved = 无法使用 { $key }。{ $reason }
settings-key-moved = { $key } 已从“{ $action }”移至此处，原操作现为未绑定。
settings-back-to-default = 恢复默认：{ $keys }
settings-version = 版本 { $version }

## 帮助（F1）：工作原理（D-161）

help-shortcuts-gestures = 快捷键与操作
help-every-key-and-mouse-gesture = 所有键盘与鼠标操作，含你的自定义键位
help-how-it-works = 工作原理
help-the-four-ideas-behind-a = 音效项目的四个核心概念
help-base-vs-difficulty-layers = 基础层与难度层
help-3-4-osu-slots-priority = 3×4 osu! 槽位与优先级
help-osu-has-twelve-sounds-three = osu! 有十二个音效槽位：三行采样组（Normal、Soft、Drum）乘四列音效（Normal、Whistle、Finish、Clap）。需要同时响起的声音应分配到不同列。当多个通道共用同一槽位时，通道栏中排在上面的通道优先，拖动行头即可调整优先级。
help-three-volume-controls = 三种音量控制
help-channel-volume-sets-the-balance = “通道音量”决定各通道间的相对响度，会随谱面导出。“音效音量轨”塑造随时间变化的音量包络，会导出为绿线音量。“混音器”中的“监听音量”仅影响编辑时的试听，绝不会导出。
help-safe-export-backups = 安全导出与备份
help-direct-export-backs-up-every = 直接导出前会自动备份所有被修改的 .osu 与采样文件，随时可在“导出 › 备份”中还原。“仅音效副本”模式则完全不会改动原谱面集。
help-open-the-hitsounds-rs-wiki = 打开 hitsounds-rs Wiki
help-layers-body = 在基础层编排一次音效，所有难度都会从它继承。切换到具体难度标签页即可审查该难度的问题，并做出仅对该难度生效的调整。
help-layers-body-keys = 在基础层编排一次音效，所有难度都会从它继承。切换到具体难度标签页即可审查该难度的问题（按 { $next } / { $previous } 逐个跳转），并做出仅对该难度生效的调整。

## 帮助（F1）：操作与快捷键速查表（D-92）

help-sheet-placing-hits = 放置音效点
help-sheet-place-a-hit = 放置音效点
help-sheet-click-a-step = 点击步进格
help-sheet-delete-a-hit = 删除音效点
help-sheet-right-click-it = 右键点击
help-sheet-move-hits = 移动音效点
help-sheet-drag-across-time-or-channels = 跨时间或跨通道拖动
help-sheet-select-hits = 选择音效点
help-sheet-drag-a-box = 框选
help-sheet-add-to-the-selection = 添加到选区
help-sheet-place-at-the-playhead = 在播放头处放置
help-sheet-place-pattern = 放置样式
help-sheet-delete-the-selection = 删除选区
help-sheet-select-all = 全选
help-sheet-clear-the-selection = 取消选择
help-sheet-copy-cut-the-selection = 复制 / 剪切选区
help-sheet-paste-at-the-playhead = 在播放头处粘贴
help-sheet-tools = 工具
help-sheet-select-box-select-only = 选择：仅框选
help-sheet-select-then-right-click = 选中后右键点击轨道空白处
help-sheet-draw-place-and-move = 绘制：放置与移动
help-sheet-paint-drag-to-fill-every = 涂抹：拖动填充每个吸附步进格
help-sheet-delete-click-or-drag-over = 删除：点击或划过音效点以删除
help-sheet-listening = 监听
help-sheet-play-pause = 播放 / 暂停
help-sheet-go-to-the-start = 回到开头
help-sheet-step-one-snap = 后退 / 前进一格（播放时为一拍）
help-sheet-previous-next-bookmark = 上一个 / 下一个书签
help-sheet-bookmark-keys-on-another-keyboard = 其他键盘布局的书签快捷键
help-sheet-rebind-in-app-settings-shortcuts = 可在“应用设置 › 快捷键”中重新绑定
help-sheet-song-or-drum-stem = 切换原曲 / 鼓组分轨
help-sheet-seek = 跳转播放位置
help-sheet-click-the-ruler-or-waveform = 点击时间标尺或波形
help-sheet-step-by-snap-four-steps = 按吸附步进 / 四步移动
help-sheet-step-four-snaps = 后退 / 前进四格
help-sheet-wheel-shift-wheel = 滚轮 / { $shift }+滚轮
help-sheet-ctrl-click = { $ctrl }+点击
help-sheet-alt-wheel = { $alt }+滚轮
help-sheet-ctrl-wheel = { $ctrl }+滚轮
help-sheet-zoom-at-the-pointer = 以指针为中心缩放
help-sheet-change-the-snap-divisor = 更改吸附分度
help-sheet-channels = 通道
help-sheet-mute-solo = 静音 / 独奏
help-sheet-click-right-click-the-light = 左键 / 右键点击指示灯
help-sheet-volume = 音量
help-sheet-volume-steps = 音量步长
help-sheet-drag-the-knob = 拖动旋钮
help-sheet-nudge-a-mixer-level = 微调混音器电平
help-sheet-wheel-over-a-fader = 在推子上滚动滚轮 / { $shift }+滚轮
help-sheet-rename = 重命名
help-sheet-double-click-the-name = 双击通道名
help-sheet-double-click-its-bottom-edge = 双击行的下边缘
help-sheet-double-click-its-clip = 双击它的一个片段
help-sheet-change-priority = 调整优先级
help-sheet-drag-the-row-handle = 拖动行头手柄
help-sheet-channel-menu = 通道菜单
help-sheet-right-click-the-name = 右键点击通道名
help-sheet-scroll-channels = 滚动通道列表
help-sheet-wheel-over-the-rack = 在通道栏上滚动滚轮
help-sheet-hit-volume = 音效音量
help-sheet-add-a-point = 添加音量点
help-sheet-move-a-point = 移动音量点
help-sheet-move-clip = 移动 / 拉伸片段
help-sheet-drag-it = 拖动音量点
help-sheet-drag-its-bottom-edge = 在通道架中拖动行的下边缘
help-sheet-drag-it-onto-the-header = 拖到分组标题上
help-sheet-drag-it-or-its-end = 拖动它 / 拖动其末端
help-sheet-switch-ramp-and-step = 切换渐变 / 阶跃
help-sheet-click-a-point = 点击音量点
help-sheet-click-its-header = 点击分组标题
help-sheet-delete-a-point = 删除音量点
help-sheet-difficulties = 难度
help-sheet-next-previous-issue = 下一个 / 上一个问题
help-sheet-add-a-hit-on-an = 在物件上添加音效点
help-sheet-right-click-the-objects-lane = 右键点击物件轨
help-sheet-right-click-the-header = 右键点击标题
help-sheet-right-click-the-clips-strip = 右键点击片段条
help-sheet-mute-or-replace-a-channel = 静音或替换通道
help-sheet-right-click-its-name = 右键点击通道名
help-sheet-panels-and-files = 面板与文件
help-sheet-channel-settings = 通道设置
help-sheet-channel-settings-volume-curve = 通道设置 › 音量曲线
help-sheet-difficulty-review = 难度审查
help-sheet-browser = 浏览器
help-sheet-mixer = 混音器
help-sheet-piano-roll = 钢琴卷帘
help-sheet-show-or-hide-the-waveform = 显示或隐藏波形
help-sheet-export = 导出
help-sheet-command-palette = 命令面板
help-sheet-new-open-project = 新建 / 打开项目
help-sheet-new-group = 把通道放入新分组
help-sheet-new-pattern = 新建空样式
help-sheet-save-close-project = 保存 / 关闭项目
help-sheet-undo-redo = 撤销 / 重做
help-sheet-app-settings = 应用设置
help-sheet-interface-scale-larger-smaller = 放大 / 缩小界面
help-sheet-interface-scale-100 = 界面缩放 100%
help-sheet-this-sheet = 本速查表
help-sheet-no-key = 未绑定
help-sheet-change-any-key-in-app = 可在“应用设置 › 键盘快捷键”中更改任意按键。
help-sheet-resize-a-row = 调整行高
help-sheet-reset-a-row = 重置行高
help-sheet-groups = 分组
help-sheet-collapse-expand-group = 折叠或展开分组
help-sheet-join-group = 把通道移入分组
help-sheet-group-menu = 重命名或取消分组
help-sheet-patterns = 样式
help-sheet-make-pattern = 用音效点创建样式
help-sheet-in-the-edit-menu = 编辑菜单或命令面板
help-sheet-edit-pattern = 编辑样式
help-sheet-volume-curve = 通道的音量曲线

## 关于与彩蛋安可（D-56）

about-introducing-hitsounds-rs = 隆重推出 hitsounds-rs
about-engineered-for-an-audience-of = 专为唯一一位观众匠心打造。
about-standing-ovation-from-100-of = 全场 100% 观众起立鼓掌
about-version = 版本 { $version }  ·  一人独享版

## 鼓组分离卡片（D-72）与提示条按钮

toast-cancelling-separation = 正在取消分离…
toast-separating-drums = 正在分离鼓组
toast-stop-the-separation-after-the = 在当前分段完成后停止分离
toast-dismiss-message = 关闭提示
toast-restart-now = 立即重启
toast-whats-new = 更新日志
toast-later = 稍后
toast-reload = 重新加载
toast-apply-what-changed-in-the = 仅应用文件中的变动，你在应用内做过的编辑保持不变
toast-review = 审查
toast-open-the-import-tab-with = 以当前关联设置打开导入标签页，并以虚影预览变动
toast-restore = 恢复
toast-open-the-project-with-the = 打开项目并恢复先前的未保存更改，在手动保存前仍处于未保存状态
toast-discard = 放弃
toast-throw-the-unsaved-changes-away = 丢弃未保存的更改，保留项目的上次保存状态
toast-separate-drum-stem = 分离鼓组分轨
toast-run-drum-separation-on-the = 立即对当前歌曲运行鼓组分离（项目设置中也有相同按钮）
toast-not-now = 暂不

## 键盘快捷键（D-92）：菜单、命令面板与应用设置中的操作名称

keys-action-play-pause = 播放 / 暂停
keys-action-go-to-start = 回到开头
keys-action-toggle-monitor = 切换原曲与鼓组分轨
keys-action-previous-bookmark = 上一个书签
keys-action-next-bookmark = 下一个书签
keys-action-seek-back = 后退一格
keys-action-seek-forward = 前进一格
keys-action-seek-back-far = 后退四格
keys-action-seek-forward-far = 前进四格
keys-action-tool-select = 选择工具
keys-action-tool-draw = 绘制工具
keys-action-tool-paint = 涂抹工具
keys-action-tool-delete = 删除工具
keys-action-place-hit = 在播放头处放置音效点
keys-action-select-all = 全选音效点
keys-action-delete-selection = 删除所选音效点
keys-action-undo = 撤销
keys-action-redo = 重做
keys-action-next-issue = 下一个问题
keys-action-previous-issue = 上一个问题
keys-action-panel-channel = 通道设置
keys-action-panel-review = 难度审查
keys-action-panel-browser = 浏览器
keys-action-panel-mixer = 混音器
keys-action-panel-piano = 钢琴卷帘
keys-action-group-notes = 将所选音符合并为时刻
keys-action-note-up = 将所选音符上移一个半音
keys-action-note-down = 将所选音符下移一个半音
keys-action-octave-up = 将所选音符上移一个八度
keys-action-octave-down = 将所选音符下移一个八度
keys-action-toggle-waveform = 显示或隐藏波形
keys-action-new-project = 新建项目
keys-action-open-project = 打开项目
keys-action-save = 保存项目
keys-action-close-project = 关闭项目
keys-action-export = 审查并导出
keys-action-palette = 命令面板
keys-action-settings = 应用设置
keys-action-help = 操作与快捷键
keys-action-scale-up = 放大界面
keys-action-scale-down = 缩小界面
keys-action-scale-reset = 默认界面大小

keys-group-playback = 播放
keys-group-tools = 工具
keys-group-editing = 编辑
keys-group-piano-roll = 钢琴卷帘
keys-group-view = 视图
keys-group-app = 应用

keys-reserved-clipboard = { $copy }、{ $cut } 和 { $paste } 固定用于复制、剪切和粘贴。
keys-reserved-escape = Esc 始终用于取消和关闭。
keys-reserved-tab = Tab 用于在控件间切换焦点。
keys-reserved-encore = 这个快捷键已经被占用了。
keys-reserved-macos = 此快捷键为 macOS 系统保留。

## 命令面板，Ctrl+K（D-59）。英文搜索也能匹配所有命令（D-153）。

palette-search-hint = 输入命令
palette-no-match = 没有匹配的命令。
palette-language = 语言：{ $language }
palette-scale-larger = 界面缩放：放大（{ $scale }）
palette-scale-smaller = 界面缩放：缩小（{ $scale }）
palette-play = 播放
palette-pause = 暂停
palette-mute-channels = 静音全部通道
palette-unmute-channels = 取消静音全部通道
palette-mute-music = 静音音乐
palette-unmute-music = 取消静音音乐
palette-listen-stem = 监听鼓组分轨
palette-listen-song = 监听原曲
palette-edit-difficulty = 编辑难度：{ $difficulty }
palette-go-to-channel = 跳转到通道：{ $channel }
palette-tool = 工具：{ $tool }
palette-toggle-panel = 显示或隐藏：{ $panel }
palette-zoom-in = 放大
palette-zoom-out = 缩小
palette-fit = 适配整首歌曲
palette-follow = 开关跟随播放头
palette-keep-playhead = 开关固定播放头位置
palette-select-all = 全选音效点
palette-copy = 复制所选音效点
palette-cut = 剪切所选音效点
palette-paste = 在播放头处粘贴音效点
palette-separate = 从原曲分离鼓组分轨
palette-separate-again = 重新分离鼓组分轨
palette-midi-link-settings = 编辑 MIDI 关联设置：{ $name }
palette-unlink-midi = 取消关联 MIDI：{ $name }
palette-app-settings = 应用设置
palette-help = 操作与快捷键
palette-about = 关于 hitsounds-rs
palette-scale-reset = 界面缩放：100%
palette-new-project = 从谱面集新建项目
palette-open-project = 打开项目
palette-new-from-hitsounds = 从已配音效的难度新建项目
palette-new-pattern = 新建样式
palette-choose-skin = 选择皮肤文件夹
palette-add-library = 添加采样库文件夹
palette-rescan-library = 重新扫描采样库文件夹
palette-back-to-editor = 返回编辑器
palette-save = 保存项目
palette-go-to-start = 回到开头
palette-next-issue = 下一个问题
palette-previous-issue = 上一个问题
palette-edit-base-layer = 编辑基础层
palette-edit-volume-curve = 编辑音量曲线：{ $channel }
palette-add-channel = 添加通道
palette-next-bookmark = 下一个书签
palette-previous-bookmark = 上一个书签
palette-export = 审查并导出
palette-undo = 撤销
palette-redo = 重做
palette-group-notes = 将所选音符合并为时刻
palette-toggle-waveform = 显示或隐藏波形
palette-project-settings = 项目设置
palette-refresh = 从谱面集刷新
palette-change-mapset = 更换谱面集
palette-cancel-separation = 取消鼓组分离
palette-import-midi = 导入 MIDI
palette-import-hitsounds = 从难度导入音效
palette-reload-midi = 重新加载 MIDI
palette-import-stem = 导入鼓组分轨
palette-remove-stem = 移除鼓组分轨
palette-warnings = 显示项目警告
palette-close-project = 关闭项目
palette-make-pattern = 用所选内容创建样式
palette-collapse-groups = 折叠所有分组
palette-expand-groups = 展开所有分组
palette-reset-row-heights = 重置所有行高
palette-show-clips-strip = 显示片段条
palette-hide-clips-strip = 隐藏片段条

## 谱面集选择器（D-87）：新建项目、更换谱面集与查找谱面集

mapsets-title-create = 新建项目
mapsets-title-change = 更换谱面集
mapsets-title-relocate = 查找谱面集
mapsets-action-create = 创建项目
mapsets-action-change = 使用此谱面集
mapsets-action-relocate = 使用此谱面集打开
mapsets-action-disabled = 请选择包含 standard 或 catch 难度的谱面集
mapsets-subtitle-create = 选择要制作音效的谱面集。项目将保存在 { $folder }。
mapsets-subtitle-create-ask = 选择要制作音效的谱面集。接下来将选择项目的保存位置。
mapsets-subtitle-change = 通道、音效点与覆盖都会保留，难度设置按文件名沿用。
mapsets-subtitle-relocate = “{ $project }”的谱面集文件夹已不存在（{ $folder }）。请选择它现在的位置；保存项目后会记住新路径。
mapsets-sort-newest = 最新
mapsets-sort-newest-hint = 按最近修改时间降序排列
mapsets-sort-artist = 曲师
mapsets-sort-artist-hint = 按曲师、曲名排序
mapsets-sort-title = 曲名
mapsets-sort-title-hint = 按曲名、曲师排序
mapsets-search-hint = 搜索曲师、曲名、谱师、难度名或谱面集 ID
mapsets-empty-folder = 此文件夹中没有谱面集。请在“应用设置”中设置 Songs 文件夹，或手动浏览选择。
mapsets-no-match = 没有匹配“{ $query }”的谱面集。
mapsets-count = { $shown } 个谱面集
mapsets-count-filtered = { $matching } / { $shown } 个谱面集
mapsets-refresh = 刷新
mapsets-refresh-hint = 重新扫描 Songs 文件夹以发现新增或变动的谱面集
mapsets-refresh-busy = 正在检查 Songs 文件夹的变动
mapsets-unreadable = 已跳过 { $count } 个无法读取的文件夹
mapsets-folder-label = 文件夹：
mapsets-browse = 浏览文件夹…
mapsets-browse-hint = 改用文件对话框选择谱面集文件夹
mapsets-tag-catch = Catch
mapsets-tag-mania = 仅 Mania
mapsets-tag-taiko = 仅 Taiko
mapsets-tag-unusable = 无 standard 或 catch
mapsets-unusable-hint = hitsounds-rs 仅支持 standard 和 catch 难度，而此谱面集均不包含
mapsets-mapped-by = 谱师：{ $creator }
mapsets-other-modes = +{ $count } 个其他模式
mapsets-changed-today = 今天修改
mapsets-changed-yesterday = 昨天修改
mapsets-changed-days = { $count } 天前修改
mapsets-changed-weeks = { $count } 周前修改
mapsets-changed-months = { $count } 个月前修改
mapsets-changed-years = { $count } 年前修改
mapsets-no-songs-title = 设置你的 osu! Songs 文件夹
mapsets-no-songs-body = { $os ->
    [macos] hitsounds-rs 会列出其中的谱面集，方便你按名称直接挑选。由于未在“应用程序”中找到 osu! 应用，请手动指定一次该文件夹；设置会保存在“应用设置”中。如需选择 osu!.app 内的文件夹，请在对话框中按 Cmd+Shift+G 并输入其路径。
    [linux] hitsounds-rs 会列出其中的谱面集，方便你按名称直接挑选。由于无法自动找到通过 Wine 运行的 osu!，请手动指定一次其 Wine 前缀中的 Songs 文件夹；设置会保存在“应用设置”中。
   *[other] hitsounds-rs 会列出其中的谱面集，方便你按名称直接挑选。由于未在常见路径找到 osu! 安装目录，请手动指定一次该文件夹；设置会保存在“应用设置”中。
}
mapsets-choose-songs = 选择 Songs 文件夹…
mapsets-scan-checking = 正在检查变动…
mapsets-scan-checking-progress = 正在检查变动… { $done } / { $total }
mapsets-scan-reading = 正在读取 Songs 文件夹…
mapsets-scan-reading-progress = 正在读取 Songs 文件夹… { $done } / { $total }
mapsets-scan-failed = 无法读取 Songs 文件夹。

## 导出视图（D-52、D-94、D-149、D-160）

export-back = 返回编辑器
export-title = 导出音效
export-error-title = 导出需要注意
export-refresh-preview = 刷新预览
export-preparing = 正在生成预览
export-preparing-detail = 正在检查难度、采样与输出路径。
export-review = 审查
export-difficulties = { $count } 个难度
export-samples = { $count } 个采样
export-base-tag = 基础音效难度
export-blocked = 导出受阻
export-warnings = 警告（{ $count }）
export-empty-edges = 无音效点的物件边缘将恢复为默认音效。发生变动的难度会先自动备份。
export-choose-difficulty = 请在“导出内容”中选择至少一个难度。
export-stats-base = { $edges } 个圆圈（每个基础层时刻一个）  ·  { $greenlines } 条绿线
export-stats-changed = { $objects } 个物件变更  ·  绿线 { $before } → { $after } 条
export-stats-changed-removed = { $objects } 个物件变更  ·  绿线 { $before } → { $after } 条（已移除 { $removed } 条冗余）
export-stats-matching = { $matched } 已匹配  ·  { $fallback } 回退  ·  { $muted } 已静音  ·  { $empty } 无音效  ·  { $orphaned } 孤立音效
export-stats-sliders = { $ticks } 个自定义滑条点  ·  { $bodies } 个滑条体覆盖
export-hide-comparison = 隐藏对比
export-compare = 对比 .osu
export-generated-samples = 生成的采样（{ $count }）
export-skin-samples = 本次导出使用皮肤采样。
export-sample-size = { $content }  ·  { $bytes } 字节
export-issue-too-short = 过短（{ $ms } ms）
export-issue-late-peak = 起音偏晚（{ $ms } ms）
export-issue-silent-not-blank = 静音采样超过 44 字节
export-issue-too-small = 小于 1 KB（{ $bytes } 字节）：osu! 会将其视作静音
export-fix-trimmed = 已裁去开头 { $ms } ms 静音
export-fix-padded = 已补齐至 { $ms } ms
export-stale-files = 移除此前生成的文件（{ $count }）
export-taken-over = 备份现有谱面集采样（{ $count }）

### 导出选项

export-where = 输出方式
export-mode-direct = 直接写入谱面集
export-mode-direct-help = 原地更新所有勾选的难度，每个被改动的文件都会先自动备份。
export-mode-copies = 仅音效副本
export-mode-copies-help = 将独立的 .osu 文件和采样写入项目文件夹，完全不改动原谱面集。
export-base-only = 仅基础音效难度
export-base-only-help-direct = 在谱面集中写入一个独立的纯圆圈基础音效难度，供 Mapping Tools 的 Hitsound Copier 使用。取消勾选下方所有难度即可仅写入该文件。
export-base-only-help-copies = 在导出文件夹中写入一个独立的纯圆圈基础音效难度，供 Mapping Tools 的 Hitsound Copier 使用。取消勾选下方所有难度即可仅写入该文件。
export-what = 导出内容
export-no-difficulties = 此项目尚无任何难度。
export-file-missing = { $difficulty }（文件缺失）
export-what-help = 未勾选的难度不会被改动，保持其原有音效。同一开关也位于各难度的“规则”中。
export-advanced = 高级选项
export-sample-files = 采样文件格式
export-format-single = 单一采样
export-format-mixed = 混音采样
export-format-help = 单一采样：来自单个源文件的采样；“与源文件相同”会在原文件为满音量 WAV 或 OGG 时直接原样复制。混音采样：由多个来源混合而成的采样。静音采样始终使用 44 字节的 WAV。
export-ogg-help = OGG 文件在编码后会进行校验：解码后的音频必须保持原有长度与时间点。
export-format-source = 与源文件相同
export-format-wav16 = WAV 16 位
export-format-wav-float = WAV 32 位浮点
export-format-ogg = OGG Vorbis
export-indices = 采样编号
export-start-at = 起始编号
export-ticks-start-at = 滑条点起始编号
export-indices-help = 普通音效点使用的首个自定义采样编号，以及自定义滑条点使用的首个编号。
export-allow-growth = 按需分配新编号
export-mixing = 混音
export-group-within = 合并窗口
export-group-help = 间隔小于此时间的音效点会被混音为同一个采样。
export-lone-difficulty-set = 难度采样组的皮肤 hitnormal
export-lone-additions-set = 附加音采样组的皮肤 hitnormal
export-lone-skin-soft = 皮肤 soft-hitnormal
export-lone-skin-normal = 皮肤 normal-hitnormal
export-lone-skin-drum = 皮肤 drum-hitnormal
export-lone-silent = 静音
export-checks = 检查与清理
export-auto-fix = 自动修复过短采样与开头静音
export-slider-sounds = 滑条音效
export-slider-sounds-help = 自定义采样编号下默认的滑动、哨音与滑条点音效。
export-remove-greenlines = 移除无实际作用的绿线
export-remove-greenlines-hint = 包括谱师原有的冗余绿线；SV、Kiai 与所有音效保持不变。
export-take-over = 替换现有谱面集采样（会先备份）
export-configure = 配置…
export-configure-hint = 打开项目设置
export-slider-skin-defaults = 皮肤默认
export-slider-skin = 皮肤
export-slider-silent = 静音
export-slider-custom = 自定义
export-slider-slide = 滑动
export-slider-whistle = 哨音
export-slider-tick = 滑条点
export-slider-part = { $sound }：{ $sample }
export-slider-part-per-set = { $sound }：{ $sample }（含分组覆盖）

## 收起“高级选项”时的单行摘要，以“ · ”连接

export-summary-defaults = 使用默认设置
export-summary-start-index = 起始编号 { $index }
export-summary-ticks-from = 滑条点起始 { $index }
export-summary-no-new-indices = 不新增编号
export-summary-group-within = { $ms } ms 内合并
export-summary-slider-sounds = 自定义滑条音效
export-summary-auto-fix-off = 已关自动修复
export-summary-keeps-greenlines = 保留冗余绿线
export-summary-replaces-samples = 替换谱面集采样

## 写入按钮（§5.7）

export-write-direct = 备份并写入 { $count } 个难度
export-write-copies = 写入 { $count } 个仅音效副本
export-write-base-only = 写入基础音效难度
export-write-direct-with-base = 备份并写入 { $count } 个难度及基础音效难度
export-write-copies-with-base = 写入 { $count } 个仅音效副本及基础音效难度

## 变更行对比与导出完成界面

export-changed-lines = 变更行 · { $difficulty }
export-no-changed-lines = 该难度没有任何行发生变更。
export-complete = 导出完成
export-complete-counts = 已写入 { $diffs } 个难度  ·  已写入 { $samples } 个采样  ·  已移除 { $removed } 个文件
export-output-folder = 输出文件夹
export-open-output = 打开输出文件夹
export-backup-folder = 备份文件夹
export-restore-this = 还原此备份…
export-reload-hint = 如果 osu!stable 正在运行，请在选歌界面按 F5 重新加载谱面集。

## 备份（D-149）

export-backups = 备份
export-backups-count = 备份（{ $count }）
export-backups-empty = 直接导出会在写入前自动备份每个变动的文件，你可以随时在此还原。
export-older-backups = 更早的备份（{ $count }）
export-restore = 还原…
export-restore-hint = 将这些备份文件还原回谱面集
export-restore-confirm = 将 { $files } 还原回谱面集，并移除后续导出生成的文件？当前文件会先自动备份。
export-restore-backup = 还原备份
export-backup-more = … 以及其余 { $count } 个文件
export-time-unknown = 未知时间
export-time-just-now = 刚刚
export-time-minutes = { $count } 分钟前
export-time-hours = { $count } 小时前
export-time-days = { $count } 天前

## 更新（D-84、D-128）：应用设置中的状态行及关闭后显示的对话框

update-status-idle = 尚未检查。
update-status-checking = 正在检查更新…
update-status-up-to-date = hitsounds-rs { $version } 已是最新版本。
update-status-downloading = 正在下载 hitsounds-rs { $version }… { $percent }%
update-status-ready = hitsounds-rs { $version } 已下载完成，将在关闭应用时安装。
update-status-available = hitsounds-rs { $version } 已发布，请从发布页面获取。
update-status-failed = 上次检查失败。{ $error }
update-unavailable-source = 从源码构建的版本不支持自动更新。
update-unavailable-folder = hitsounds-rs 无法确定自身所在目录。
update-unavailable-read-only = hitsounds-rs 无法写入自身目录，请前往发布页手动下载新版本。
update-unavailable-download-folder = 没有可用的本地应用数据文件夹用于存放下载。
update-error-start = 无法启动更新检查。
update-error-rate-limited = GitHub 限制了当前网络的请求频率，请稍后再试。
update-error-not-found = 找不到发布页。
update-error-unreachable = 无法连接 GitHub（{ $detail }）。
update-error-other = { $detail }
update-error-not-github = 发布文件不在 GitHub Releases 上。
update-error-too-large = 发布文件体积异常过大。
update-error-unlisted = 签名的校验和列表中未包含该发布文件。
update-error-digest = GitHub 提供的文件校验和与签名列表不一致。
update-error-folder = 无法创建下载文件夹：{ $detail }
update-error-unsigned = 该发布版本未签名，已放弃下载。
update-error-signature = 该发布版本的签名不匹配，已放弃下载。
update-error-key = 无法读取更新公钥。
update-error-download = 下载失败：{ $detail }
update-error-checksum = 已下载文件的校验和不匹配，已将其丢弃。
update-error-open = 无法打开已下载的更新包（{ $detail }）。
update-error-changed = 已下载的更新包在校验后发生了变动，已将其丢弃。
update-error-archive-no-exe = 压缩包中缺少 { $detail }。
update-error-archive-unreadable = 无法读取压缩包（{ $detail }）。
update-error-archive-folders = 压缩包中包含子文件夹，而便携版不应包含子文件夹。
update-error-archive-name = 压缩包中包含不安全的文件名。
update-error-archive-twice = 压缩包中存在重复文件。
update-error-archive-too-large = 压缩包解压后的体积超过正常发布包上限。
update-error-not-put-back = 部分文件无法还原：{ $detail }。请在 hitsounds-rs 文件夹中删除这些文件名末尾的“.old”。
update-exit-title = hitsounds-rs 更新
update-exit-waiting = hitsounds-rs { $version } 将在所有 hitsounds-rs 窗口关闭后安装。
update-exit-failed = 无法安装 hitsounds-rs { $version }：{ $error }
update-exit-retry = hitsounds-rs 将在下次关闭时重试。
update-exit-not-started = hitsounds-rs { $version } 已安装，但无法启动：{ $error }

## 崩溃与启动对话框（D-75）。crash.log 本身保持英文。

crash-title = hitsounds-rs 已崩溃
crash-ending = hitsounds-rs 遇到了一个错误，必须关闭。
crash-ending-dev = hitsounds-rs 遇到了一个错误。此开发版会继续运行，但可能出现异常。
crash-details = 详细信息已写入 { $path }。反馈此问题时请附上该文件。
crash-show-in-explorer = 在文件资源管理器中显示？
crash-no-log = 无法写入崩溃日志。
startup-error-title = hitsounds-rs 无法启动

## 通用列表分隔符

list-separator = {"、"}

## 警告对话框：项目、谱面集与应用设置警告（D-48）。$detail 为系统或解码器原始错误。

notice-skipped-mode = 已跳过 { $file }（仅支持 standard 和 catch 模式）。
notice-diff-unreadable = 无法读取 { $file }：{ $detail }
notice-different-timing = { $difficulty } 的时间轴不同。基础层使用 { $reference } 的红线。
notice-different-audio = { $difficulty } 使用不同的音频文件。监听将播放 { $reference } 的原曲。
notice-audio-output = 没有声音：{ $detail }。重新打开项目即可重试。
notice-no-audio-filename = 参考难度没有可读的 AudioFilename，音效预览仍可单独播放。
notice-song-failed = 原曲：{ $detail }
notice-stem-failed = 分轨：{ $detail }
notice-length-differs = 原曲与分轨长度相差 { $ms } ms，请检查分轨是否对齐。
notice-live-sync = 实时同步不可用：{ $detail }。请使用“从谱面集刷新”手动重新扫描。
notice-stem-song-changed = 自上次分离鼓组分轨以来原曲已变动，请在“项目设置”中重新分离。
notice-stem-drifted = 鼓组分轨与原曲长度不一致：旧版本解码原曲时存在丢帧，导致分轨漂移。请在“项目设置”中重新分离。
notice-missing-diff = { $difficulty } 缺失或无法读取。恢复后刷新，或在其难度面板或导出页面将其从项目中移除。
notice-unavailable-keys = { $channel }：有 { $count } 个音符所需的键位在套件文件夹中已不存在。请从通道菜单重新选择套件。
notice-untrusted-link = { $path } 位于未在 hitsounds-rs 中主动选择的网络位置，因此未打开。如需使用，请重新选择它。
notice-link-missing = 找不到 { $name }。其关联仍被保留；若文件已永久删除，可在“文件”菜单中取消关联。
notice-link-failed = { $detail }。文件变动时会再次尝试。
notice-settings-reset = 应用设置无法读取，已重置为默认：{ $detail }
notice-settings-unreadable = 无法读取应用设置：{ $detail }
notice-schema-not-saved = 导出成功，但采样编号方案尚未保存：{ $detail }

## 导出审查：阻止导出的错误与非阻塞警告（D-48）。

notice-export-project-inside = 项目文件夹必须位于谱面集文件夹之外
notice-export-nothing-enabled = 没有启用任何要导出的难度
notice-export-mapset-unreadable = 无法读取谱面集文件夹 { $dir }：{ $detail }
notice-export-not-a-difficulty = { $file } 不是谱面集中可读的难度文件
notice-export-not-utf8 = { $file }：不是有效的 UTF-8 编码
notice-export-no-header = { $file }：缺少 osu! 文件格式头
notice-export-unsupported-mode = { $file }：仅支持导出 osu!standard 和 osu!catch 难度（D-04）
notice-export-needs-v14 = { $file }：滑条体覆盖需要 v14 谱面格式
notice-export-file-failed = { $file }：{ $detail }
notice-export-base-no-hits = 基础层没有任何音效点，因此没有可写入的基础音效难度
notice-export-base-foreign = 谱面集中已存在非 hitsounds-rs 写入的 { $file }。请先重命名或移除它，再写入基础音效难度
notice-export-no-base-template = 谱面集中没有可读的难度可用作基础音效难度的模板
notice-export-read-back = { $file }：无法重新读回已写入的难度文件
notice-export-slider-interference = { $file }：滑条改动干扰了 { $time } ms 处的音效点
notice-export-verification-failed = { $file }：{ $time } ms 处校验失败：写入的音效点未解析为预期音效
notice-export-more-failures = { $file }：… 以及另外 { $count } 处校验失败
notice-export-timing-conflict = { $file }：{ $time } ms 处相邻的时间点改动发生冲突
notice-export-tick-mismatch = { $file }：{ $time } ms 处的自定义滑条点未解析为指定采样
notice-export-body-mismatch = { $file }：{ $time } ms 处的自定义滑条体未解析为指定采样（{ $reason }）
notice-export-foreign-sample = 谱面集中已存在非 hitsounds-rs 写入的 { $file }
notice-export-manifest-read = 无法读取 { $path }：{ $detail }
notice-export-manifest-invalid = 导出清单 { $path } 无法读取：{ $detail }
notice-export-usage-unknown = 无法读取 { $file } 以确定采样使用情况，已保留现有编号。
notice-export-bodies-need-direct = { $file }：仅音效圆圈只包含滑条端点与滑条点音效；滑条体设置仅在直接导出时生效。
notice-export-take-over = 接管谱面集的采样文件可能会影响未启用导出的难度
notice-export-foreign-hitsounds = 谱面集中有 { $count } 个非 hitsounds-rs 写入的音效文件，已避开它们占用的编号（{ $indices }）。提交 Rank 前必须移除不再被任何难度使用的文件，或开启“替换现有谱面集采样”
notice-export-late-peaks = 有 { $count } 个采样文件的起音峰值晚于 5 ms（RC）：{ $files }
notice-export-silent-keys = { $channel }：有 { $count } 个音符落在套件缺少采样的键位上，不会发声
notice-export-silent-no-kit = { $channel }：有 { $count } 个音符尚未选择套件或 SoundFont，不会发声

## 导出审查采样列表中显示的混音来源说明

notice-source-silence = 静音
notice-source-skin = 皮肤 { $file }
notice-source-gain = { $source } { $gain }%
notice-source-copied = { $content }（原样复制源文件）
notice-pattern-needs-hits = 请先在基础层选中采样通道的音效点
notice-pattern-needs-base = 样式位于基础层，请先切换到基础层

## 编辑器工作区：停靠面板（D-61）与指针工具（D-62、D-86）

panel-browser = 浏览器
panel-channel = 通道设置
panel-review = 难度审查
panel-mixer = 混音器
panel-piano = 钢琴卷帘
panel-short-browser = 浏览器
panel-short-channel = 通道
panel-short-review = 审查
panel-short-mixer = 混音器
panel-short-piano = 钢琴
panel-summary-browser = 浏览器：查找并试听采样，将其拖放到通道上
panel-summary-channel = 通道设置：采样、osu! 音效槽位、音量与颜色
panel-summary-review = 难度审查：单个难度的问题、规则与更改
panel-summary-mixer = 混音器：每个通道的音量推子
panel-summary-piano = 钢琴卷帘：绘制并编辑乐器通道的音符
tool-select = 选择
tool-draw = 绘制
tool-paint = 涂抹
tool-delete = 删除
tool-summary-select = 选择：框选音效点，然后移动、复制或删除
tool-summary-draw = 绘制：点击放置音效点，拖动以移动
tool-summary-paint = 涂抹：拖动并在每个吸附步进格放置音效点
tool-summary-delete = 删除：点击或划过音效点以删除
edge-circle = 圆圈
edge-slider-head = 滑条头
edge-slider-repeat = 折返点
edge-slider-end = 滑条尾
edge-spinner-end = 转盘尾

## 提示栏按键名称

key-click = 点击
key-double-click = 双击
key-right-click = 右键
key-drag = 拖动
key-wheel = 滚轮
key-alt-wheel = { $alt }+滚轮
key-ctrl-wheel = { $ctrl }+滚轮
key-ctrl-click = { $ctrl }+点击
key-shift-drag = { $shift }+拖动
key-alt-click = { $alt }+点击
key-paste = { $paste }
key-find = { $find }
key-click-or-drag = 点击或拖动
key-drag-across = 划过
key-release = 松开
key-drop-sample = 拖放采样
key-delete-tool = 删除工具

## 编辑器工具栏、走带控制、时间码（D-159）与图层栏（D-50）

editor-paste-needs-folder = 请先添加一个采样文件夹，再将文件粘贴进去
editor-paste-pick-folder = 请先在“浏览器”中点击一个文件夹，再粘贴
editor-rescan = 重新扫描采样文件夹
editor-add-folder = 添加采样文件夹
editor-drop-where = 将采样拖放到采样通道、“添加通道”、滑条体或浏览器文件夹上
editor-speed = 速度
editor-speed-hint = 播放速度。放慢速度便于凭听觉放置音效点
editor-snap = 吸附
editor-snap-hint = 节拍吸附分度：每拍细分多少步进格
editor-undo = 撤销
editor-redo = 重做
editor-export = 导出
editor-export-hint = 审查将写入谱面集的内容，然后导出
editor-hide-panel = 隐藏此面板
editor-play = 播放
editor-pause = 暂停
editor-stop = 停止
editor-stop-hint = 停止并回到开头
editor-jump = 跳转到时间
editor-timecode-hint = 歌曲位置（分:秒，后接 小节:拍）
editor-timecode-wheel = 在时间轴上按吸附步进
editor-timecode-click = 跳转到时间戳
editor-jump-placeholder = 01:23.456 或 b34:2
editor-jump-invalid = 不是有效的时间格式。请尝试 01:23.456、00:11:272、11272 或 b34:2
editor-editing = 当前编辑
editor-next-issue = 跳转到下一个问题
editor-previous-issue = 跳转到上一个问题
editor-to-review = 待审查 { $count } 项
editor-nothing-to-review = 无需审查
editor-changes-apply-to = 此处的更改仅适用于 { $difficulty }
editor-base-plays-everywhere = 基础层上的音效点会在所有难度中播放
editor-base = 基础层
editor-base-hint = 基础层：所有难度共用的音效
editor-diff-missing = { $difficulty }：谱面集文件夹中缺少其 .osu 文件
editor-diff-left-out = { $difficulty }：已排除在导出之外
editor-diff-nothing-left = { $difficulty }：已全部审查完毕
editor-diff-still-to-review = { $difficulty }：仍有物件或音效点待审查
editor-diff-not-checked = { $difficulty }：尚未检查
editor-diff-click = 仅审查并编辑此难度

## SoundFont 预设选择器（D-100）：目标说明

presets-for-channel = 用于 { $channel }
presets-for-this-channel = 用于此通道
presets-for-new-channel = 用于新建乐器通道
presets-for-midi-track = 用于此 MIDI 轨道

## 时间轴（D-61）：提示栏操作说明

canvas-do-add-point = 添加音量点
canvas-do-add-sound = 添加音效点或滑条音效
canvas-do-add-to-selection = 添加到选区
canvas-do-body-sound = 滑条体音效
canvas-do-change-snap = 更改吸附
canvas-do-choose-slide-or-whistle = 选择滑动或哨音
canvas-do-delete = 删除
canvas-do-delete-hits = 删除音效点
canvas-do-delete-moments = 删除时刻
canvas-do-delete-point = 删除音量点
canvas-do-move = 移动
canvas-do-move-point = 移动音量点
canvas-do-move-view = 移动视图
canvas-do-multi-select = 多选
canvas-do-open-piano = 打开钢琴卷帘
canvas-do-paint = 在每个吸附步进格涂抹音效点
canvas-do-place-hit = 放置音效点
canvas-do-ramp-or-step = 渐变或阶跃
canvas-do-seek = 跳转
canvas-do-select = 选择
canvas-do-select-and-seek = 选择并跳转
canvas-do-select-bodies = 选择滑条体
canvas-do-select-body = 选择滑条体
canvas-do-select-hits = 选择音效点
canvas-do-select-moments = 选择时刻
canvas-do-slide-or-whistle = 滑动或哨音
canvas-do-step-by-snap = 按吸附步进
canvas-do-type-value = 输入数值
canvas-do-zoom = 缩放
canvas-do-expand-group = 展开分组

## 时间轴读数、提示与滑条体拖放选择（D-147）

canvas-song-overview = 歌曲总览
canvas-guide-hint = 参考轨：另一个难度的物件（只读）
canvas-below-last-channel = 位于最后一个通道下方
canvas-notes-in-piano-roll = { $hover }  ·  音符请在钢琴卷帘中绘制
canvas-volume-at = { $time } 处音量 { $volume }%
canvas-bookmark-at = { $time } 处的书签  ·  点击跳转
canvas-guide-object = { $time }  ·  来自 { $difficulty } 的{ $object }  ·  点击跳转
canvas-object-at = { $time } 处的{ $object }
edge-slider-tick = 滑条点
canvas-body-skin = 皮肤
canvas-body-silent = 静音
canvas-body-file = 文件
canvas-body-default = 默认
canvas-body-file-gain = { $file } { $volume }%
canvas-body-slide = { $set } 滑动：{ $slide }
canvas-body-slide-whistle = { $set } 滑动：{ $slide }，哨音：{ $whistle }
canvas-slider-body = { $time } 处的滑条体（{ $duration } ms）
canvas-slider-body-sounds = { $time } 处的滑条体（{ $duration } ms）  ·  { $sounds }
canvas-hit-at = { $time } 处的 { $channel }
canvas-hit-at-merged = { $time } 处的 { $channel }  ·  { $merge }
canvas-stacked-mix = 已混入 { $channel }
canvas-stacked-drop = 在 { $channel } 下跳过
canvas-no-bookmarks = 此谱面没有书签
canvas-hits-copied = hitsounds-rs：已复制 { $count } 个音效点
canvas-editing-timeline = 编辑时间轴
canvas-place-hit-here = 在此处放置音效点
canvas-make-pattern = 用所选内容创建样式
canvas-make-pattern-hint = 把所选音效点变成可重复使用的样式片段。编辑样式会更新所有副本。
canvas-sample = 采样
canvas-drop-on-body = 将 { $file } 拖放到 { $time } 处的滑条体
canvas-drop-audio-on-body = 将音频拖放到 { $time } 处的滑条体
canvas-drop-audio-kinds = 请将 WAV、OGG、MP3 或 FLAC 文件拖放到滑条体上
canvas-set-file-as =
    { $count ->
        [1] 将 { $file } 设为该滑条的：
       *[other] 将 { $file } 设为这 { $count } 条滑条的：
    }
canvas-slide = 滑动
canvas-whistle = 哨音
canvas-cancel = 取消

## 空时间轴引导卡片（D-155）

canvas-start-title = 开始制作音效
canvas-start-detail = 入门通道默认使用你的皮肤采样，直到你把自己的采样拖放到通道上。
canvas-add-starter-kit = 添加入门鼓组
canvas-add-starter-kit-hint = 一键添加四个通道：Kick、Snare、Hat 和 Finish
canvas-add-blank-channel = 添加空白通道
canvas-add-blank-channel-hint = 添加一个空的采样通道
canvas-import-hitsounds = 导入音效…
canvas-import-hitsounds-hint = 将现有难度的音效拆分为独立通道
canvas-import-midi = 导入 MIDI…
canvas-import-midi-hint = 将 MIDI 文件转换为通道与音效点

## 难度审查问题类型（D-99、D-125、D-134）

issue-empty = 无音效
issue-fallback = 回退
issue-orphaned = 孤立音效
issue-tick = 自定义滑条点
issue-missing-key = 此键位无采样
issue-cut-short = 音符截断
issue-sets-merged = 采样组已合并
issue-a-channel = 某个通道
issue-merge-note = 在此处以 { $set } 组播放，归属 { $channel }
issue-merged-channel = { $channel }（{ $file }）
issue-merge-detail =
    { $channels } 被混入了 { $set } 采样组，因为 { $winner } 是此处播放{ $kind ->
        [additions] 附加音
       *[hitnormals] hitnormal
    }的最高优先级通道。关闭谱面音效的玩家会听到 { $set } 的皮肤音效。

## 右侧停靠栏标签页（D-61）

inspector-tab-channel = 通道
inspector-tab-difficulty = 难度
inspector-tab-midi = MIDI 导入
inspector-tab-midi-hint = MIDI 导入：对齐原曲、映射音色，然后导入
inspector-tab-import = 导入
inspector-tab-import-hint = 音效导入：检查每个声音的槽位与顺序，然后导入
inspector-no-channel = 未选择通道
inspector-no-channel-detail = 一个通道代表一种声音：即一个采样及其对应的 osu! 音效槽位。添加一个通道，然后点击其所在行的步进格即可放置音效点。
inspector-add-channel = 添加通道

## 难度审查（D-158）

review-included = 包含在导出中
review-left-out = 已排除在导出外
review-osu-missing = 此难度的 .osu 文件缺失。请先恢复文件，再使用“工具 › 从谱面集刷新”。
review-how-base-lands = 基础层在此难度的落点情况
review-matched = 已匹配
review-matched-hint = 有基础层或当前难度音效点落点的物件
review-empty = 无音效
review-empty-hint = 没有任何音效点的物件，将播放默认 hitnormal
review-fallback = 回退
review-fallback-hint = 没有音效点、由回退通道填充的物件
review-orphaned = 孤立音效
review-orphaned-hint = 在此难度下没有对应物件的音效点，不会被导出
review-muted-ends = 已静音滑条尾
review-muted-ends-hint = 由下方滑条尾规则静音的滑条尾
review-custom-ticks = 自定义滑条点
review-custom-ticks-hint = 分配了独立采样的滑条点
review-filter-to = 仅筛选{ $kind }问题
review-stat-none = { $what }。此类问题数量为 0
review-stat-filter = { $what }。点击以筛选下方问题列表
review-stat-clear = { $what }。点击以筛选下方问题列表（再次点击清除筛选）
review-issues = 问题  { $count }
review-nothing-left = 此难度已没有待审查的问题。
review-issues-help = 仍需确认的物件与音效点，点击即可跳转。
review-previous = 上一个
review-next = 下一个
review-all-kinds = 全部类型
review-no-issues-of-kind = 没有此类问题。
review-selected-object = 已选物件
review-selected-object-help = 在物件轨中右键点击它即可在此处添加音效点。
review-rules = 此难度的规则
review-changes = 相对基础层的更改  { $count }
review-no-changes = 暂无更改。打开此难度时放置、移动或删除的音效点会列在这里。
review-jump-to-change = 跳转到此更改
review-undo-change = 撤销此难度的这项更改
review-on-base = 当前位于基础层
review-on-base-detail = 基础层上的音效点会在所有难度中有物件的位置播放。切换到具体难度可查看落点、补全遗漏，并做出仅针对该难度的调整。
review-no-difficulties = 此谱面集尚无任何难度。
review-badge-missing = 缺失
review-remove-difficulty = 从项目中移除，其规则和设置也会一并移除；撤销可恢复。
review-remove-this-difficulty = 从项目中移除
review-badge-clear = 无问题
review-badge-issues = { $count } 个问题
review-badge-not-checked = 未检查

## 通道设置（D-61、D-99、D-100、D-107、D-112）

channel-hitsound-in-osu = osu! 中的音效槽位
channel-exports-as = 导出为 { $file }。行为采样组，列为音效类型。
channel-when-stacked = 共用音效点时
channel-stacked-keep = 保留
channel-stacked-drop = 舍弃
channel-stacked-mix = 混入
channel-stacked-keep-hint = 保留：作为自己的音效播放，使用同类中最上方通道的采样组
channel-stacked-drop-hint = 舍弃：上方的行同时发声时跳过此通道
channel-stacked-mix-hint = 混入：并入最上方通道的采样（不额外加 whistle 或 clap）
channel-stacked-keep-help = 在上方通道也发声处，此通道仍加上自己的音效，使用同类中最上方通道的采样组。单独时播放 { $file }。
channel-stacked-drop-help = 在上方通道也发声处，此通道被省略。单独时播放 { $file }。
channel-stacked-mix-help = 在上方通道也发声处，其声音并入最上方通道的自定义采样，不设置自己的音效，因此关闭谱面音效的玩家不会听到皮肤里多出的 whistle 或 clap。可能会增加自定义索引。单独时播放 { $file }。
channel-stacked-top = 最上方的通道之上没有其他通道，因此它始终播放自己的音效槽。把它下移才能设置规则。
channel-level = 电平
channel-volume = 音量
channel-level-curve-add = 音量曲线
channel-level-curve-edit = 编辑音量曲线
channel-level-curve-hide = 完成
channel-level-curve-hint = 在音效音量轨上显示此通道的音量曲线：它在每个混音中的占比，以其音量的百分比表示
channel-level-curve-remove = 删除音量曲线，让通道始终以其音量播放
channel-level-curve-help = 像在音效音量上一样在轨道上添加点。曲线会改变此通道在混音中的占比，每个新的混音都可能需要再占用一个自定义索引。绿线音量仍跟随音效音量。
channel-listening = 监听
channel-mute = 静音
channel-solo = 独奏
channel-listening-help = 静音与独奏仅影响编辑时的试听，静音的通道仍会正常导出。
channel-appearance = 外观
channel-name = 名称
channel-colour = 颜色
channel-delete = 删除通道
channel-delete-hint = 删除此通道及其所有音效点，撤销可恢复
channel-sample = 采样
channel-plays = 播放
channel-skin-sample-hint = 来自你的皮肤文件夹的采样
channel-preview = 试听
channel-preview-hint = 试听一次此通道的采样
channel-choose-file = 选择文件…
channel-choose-file-hint = 选择音频文件。你也可以从浏览器拖放采样到通道上
channel-use-skin = 使用皮肤采样
channel-use-skin-hint = 移除自定义文件，改为播放下方槽位对应的皮肤采样
channel-sound = 音色
channel-no-sound = 尚未设置音色。请选择一个键音套件、从浏览器拖放套件到此通道，或选择一个 SoundFont 预设。
channel-missing-keys = 有 { $count } 个音符落在当前音色缺少采样的键位上，不会发声。
channel-change-kit = 更换套件
channel-kit = 套件
channel-soundfont-preset = SoundFont 预设
channel-keys = 键位
channel-keys-count = { $count } 个键
channel-keys-lengths = { $count } 个键 · { $lengths } 种时长
channel-middle-c = 中央 C
channel-play-middle-c = 使用此套件试听中央 C（MIDI 60）
channel-play-nearest-c = 此套件在此设置下没有中央 C，试听最接近的 { $note }（MIDI { $key }）
channel-no-keys = 此套件在当前设置下没有可用键位
channel-middle-c-help = 该套件文件命名中中央 C 的音名。A1–C9 共 88 键为 C5（FL Studio），A0–C8 为 C4。更改此项会按八度平移套件文件，你的音符会保持在原键位上。
channel-midi-numbered = 文件以 MIDI 编号命名，无需设置中央 C。
channel-by-note-length = 按音符时长
channel-variant = { $variant }（{ $length } ms）
channel-length = 时长
channel-by-note-length-help = “按音符时长”会选用不少于音符长度的最短变体，若超出则选用最长变体。
channel-cut-at-end = 在音符结束处截断
channel-cut-at-end-on = 每个音符按其时长向上取整至 125、250、500、1000、2000 或 4000 ms 并带短淡出停止。按住时间更长或超过采样本身长度的音符会完整播放采样。
channel-cut-at-end-off = 无论音符多长，都像 osu! 播放普通音效一样完整播放采样直到结束。
channel-soundfont = SoundFont
channel-preset = 预设
channel-preset-hint = 选择此 SoundFont 的其他预设
channel-soundfont-not-listed = 请在“应用设置”中添加此 SoundFont，以选择其其他预设。
channel-render-velocity = 渲染力度
channel-render-velocity-help = 所有音符均以此力度渲染。音符自身的力度用于控制音效音量，避免重复衰减。
channel-pick-colour = 选择任意颜色
channel-index-cost =
    { $change ->
        [more] 自定义索引 +{ $count }（{ $from } → { $to }）
        [fewer] 自定义索引 −{ $count }（{ $from } → { $to }）
       *[same] 不增加自定义索引（{ $to }）
    }

## 难度审查：单难度规则

rules-export = 导出
rules-include = 包含此难度
rules-match-within = 匹配容差
rules-match-within-help = 音效点与物件的最大允许时间差，在此范围内视为落在该物件上。
rules-empty-objects = 空物件
rules-project-fallback = 项目回退通道
rules-empty-objects-help = 填充无音效点落点的物件所用的通道。项目回退通道在“文件 › 项目设置”中设置。
rules-slider-ticks = 滑条点
rules-ticks-leave = 忽略
rules-ticks-leave-hint = 此难度会忽略落在滑条点上的音效点
rules-ticks-custom = 自定义音效
rules-ticks-custom-hint = 落在滑条点上的音效点将导出为自定义 slidertick 采样
rules-slider-ends = 滑条尾
rules-mute-ends = 静音无音效点的滑条尾
rules-mute-ends-help = 当滑条尾没有音效点且落在所选吸附分度上时将其静音。
rules-shortest-slider = 最短滑条
rules-beats-suffix = {" 拍"}
rules-spinners = 转盘
rules-mute-spinners = 同时静音转盘尾
rules-snaps-to-test = 检测的吸附分度
rules-snaps-invalid = 请输入以逗号分隔的吸附分度，例如 1, 2, 4。
rules-snaps-help = 按尝试顺序列出吸附分度，以滑条尾命中的第一个分度为准。
rules-mute-on = 静音于
rules-muted-set = 静音采样组
rules-muted-index = 静音采样编号
rules-set-index = 指定
rules-muted-volume = 静音音量
rules-ends-muted-now = 当前已静音 { $count } 个滑条尾

## 难度审查：已选滑条体（D-144、D-147、D-148）

body-mixed = 混合
body-project-default = 项目默认
body-skin-default = 皮肤默认
body-silent-blank = 静音（空白）
body-custom-file = 自定义文件
body-from-override = 覆盖
body-from-project-default = 项目默认
body-from-mapset = 谱面集
body-silent-from = 静音（{ $from }）
body-file-from = { $file }（{ $from }）
body-file-gain-from = { $file } { $volume }%（{ $from }）
body-selected-one = 已选滑条体 · { $time }
body-selected-many = 已选滑条体（{ $count }）
body-play-slide = 试听滑动采样
body-play-whistle = 试听哨音采样
body-set-sample = { $set } · { $sample }
body-whistle-sample = 哨音 · { $sample }
body-count-custom = { $count } 自定义
body-count-silent = { $count } 静音
body-count-whistle = { $count } 哨音
body-auto-set = 自动（{ $set }）
body-sample-set = 采样组
body-whistle = 哨音
body-play-whistle-check = 播放 sliderwhistle
body-play-whistle-mixed = 播放 sliderwhistle（混合）
body-play-whistle-in-osu = 播放 sliderwhistle（.osu 中已开启）
body-slide-sample = 滑动采样
body-whistle-sample-row = 哨音采样
body-play-sample = 试听采样
body-choose = 选择…
body-currently = 当前：{ $sample }
body-clear-override = 清除覆盖

## 难度审查：相对基础层的更改列表

change-removed-channel = 已删除的通道
change-whole-difficulty = 整个难度
change-span = { $start }–{ $end }
change-added = 在 { $time } 处添加了 { $channel }
change-removed = 在 { $time } 处移除了 { $channel }
change-muted = 静音了 { $channel }（{ $span }）
change-replaced = { $channel } 替换为 { $other }（{ $span }）
change-body-whistle-file = 哨音：{ $file }
change-slider-body =
    { $time } 处的滑条体 { $set } { $sounds ->
        [slide-whistle] 滑动 + 哨音
       *[slide] 滑动
    }
change-slider-body-files =
    { $time } 处的滑条体 { $set } { $sounds ->
        [slide-whistle] 滑动 + 哨音
       *[slide] 滑动
    }（{ $files }）

## 通道栏（D-61、D-115、D-124）：拖放、添加通道与轨道标题

rail-instrument-no-sample = 乐器通道播放键音套件或 SoundFont 预设。请将采样拖放到采样通道或“添加通道”上
rail-drop-into = 松开以将采样载入 { $channel }
rail-drop-samples-where = 将采样拖放到采样通道或“添加通道”上
rail-kit-on-add-channel = 将套件拖放到“添加通道”上以创建乐器通道
rail-add-channel = 添加通道
rail-add-instrument-hint = 从套件或 SoundFont 添加乐器通道
rail-drop-channel-each = 松开以为每个采样创建一个通道
rail-add-channel-hint = 添加通道。将采样或键音套件拖放到此处可直接创建；右键可添加乐器通道
rail-new = 新建
rail-channels = 通道
rail-priority-hint = 行顺序即优先级：当多个通道在同一时间点重叠时，上方通道决定采样组。拖动行头可重新排序
rail-fit = 适配整首歌曲
rail-zoom-in = 放大
rail-zoom-out = 缩小
rail-follow = 播放时跟随播放头
rail-show-waveform = 显示歌曲波形
rail-listen-to = 监听音源
rail-stem-waveform = 鼓组分轨波形
rail-song-waveform = 原曲波形
rail-song = 原曲
rail-song-hint = 在音效背后播放完整原曲
rail-stem = 分轨
rail-stem-hint = 在音效背后仅播放鼓组分轨
rail-no-stem-hint = 尚无鼓组分轨。点击可从原曲分离鼓组或导入分轨
rail-drum-stem = 鼓组分轨
rail-separating = 正在分离鼓组…
rail-cancel = 取消
rail-separate = 从原曲分离鼓组
rail-no-runtime = { $os ->
    [windows] hitsounds-rs 同目录下缺少 ONNX Runtime（onnxruntime.dll）。
    [macos] hitsounds-rs 内缺少 ONNX Runtime（libonnxruntime.dylib）。
   *[other] hitsounds-rs 同目录下缺少 ONNX Runtime（libonnxruntime.so）。
}
rail-set-up-model = 配置鼓组模型…
rail-set-up-model-hint = 打开“应用设置 › 配置与库”以生成鼓组模型
rail-import-stem = 导入鼓组分轨…
rail-hit-volume = 音效音量
rail-level-title = { $channel } 音量曲线
rail-level-note = 混音占比 · 可能增加自定义索引
rail-level-done = 完成
rail-level-done-hint = 重新显示音效音量
rail-own-curve = 此难度的独立曲线
rail-shared-curve = 所有难度共用曲线
rail-use-shared = 共用曲线
rail-use-shared-hint = 放弃此难度的独立音量曲线，重新跟随共用曲线
rail-guide = 参考轨
rail-guide-off = 关闭
rail-guide-hint = 参考轨：在编辑基础层时以只读方式显示另一个难度的物件时间点
rail-clips = 片段
clips-strip = 片段
clips-strip-hint = 样式片段在时间轴上重复一段鼓样式。编辑样式会更新它的所有片段。
clips-do-place = 在此放置样式
clips-clip-hint = { $pattern } 的片段
clips-clip-overlap-hint = { $pattern } 的片段。它与另一个片段重叠，因此那里的音效点会混在一起
clips-do-move = 移动它，或拖动末端拉长
clips-do-edit = 编辑样式
clips-edit-pattern = 编辑样式…
clips-edit-named = 编辑 { $pattern }…
clips-duplicate = 紧接着复制一份
clips-make-unique = 独立
clips-copy-name = { $pattern }（副本）
clips-unlink = 转换为音效点
clips-unlink-hint = 移除片段，但把它的音效点保留为普通音效点
clips-delete = 删除片段
clips-place = 放置样式
clips-unused = 尚未放置
clips-delete-named = 删除 { $pattern }
pattern-default-name = 样式 { $number }
pattern-title = 样式
pattern-name = 名称
pattern-length = 长度
pattern-beats = { $count } 拍
pattern-snap = 吸附
pattern-no-channels = 样式只包含采样通道的音效点，请先添加一个通道。
pattern-used-by =
    { $count ->
        [0] 还没有片段使用它。右键点击片段条来放置。
       *[other] 有 { $count } 个片段在使用。这里的更改会改变所有片段。
    }
pattern-delete = 删除样式及其所有片段
pattern-cell = { $channel }，第 { $beat } 拍，第 { $step } 步
pattern-hidden-steps =
    { $count ->
       *[other] 有 { $count } 个步位于比 { $snap } 更细的吸附上，已隐藏。选择更细的吸附即可看到。
    }
rail-objects = 物件
rail-legend-tick = 带自定义音效的滑条点
rail-legend-empty = 无音效：没有音效点落在此处
rail-legend-muted = 已静音的滑条尾
rail-legend-fallback = 回退：由回退通道填充
rail-legend-matched = 已匹配：有音效点落在此物件上

## 通道栏行控件：拖动手柄、静音灯、独奏、音量旋钮、槽位标签、名称牌

rail-reorder = 调整 { $channel } 顺序
rail-reorder-hint = 拖动以调整优先级，同一时间点重叠时上方通道优先
rail-row-height = 行高
rail-row-height-value = 行高：{ $height } pt
rail-do-resize = 调整行高
rail-do-reset-height = 恢复默认行高
rail-group-fold = 折叠 { $group }
rail-group-unfold = 展开 { $group }
rail-group-hint = 分组只隐藏行：音频、优先级和导出都不变
rail-group-reorder-hint = 拖动以移动整个分组，同一时间点重叠时上方通道优先
rail-drop-into-group = 松开以将通道移入 { $group }
rail-drop-to-join = 松开以加入 { $group }
rail-drop-to-leave = 松开以移出 { $group }
rail-do-fold = 折叠或展开
rail-fold = 折叠
rail-unfold = 展开
rail-ungroup = 取消分组
rail-new-group = 放入新分组
rail-new-group-name = 分组 { $number }
rail-remove-from-group = 移出分组
rail-move-to-group = 移入分组
rail-mute-channel = 静音 { $channel }
rail-muted-hint = 监听时静音，不影响导出
rail-audible = 正常发声
rail-do-mute = 静音
rail-do-solo = 独奏
rail-solo-channel = 独奏 { $channel }
rail-solo-letter = S
rail-solo-hint = 独奏：仅监听此通道
rail-volume-of = { $channel } 的音量
rail-channel-volume = 通道音量 { $volume }%
rail-do-change = 调整
rail-do-fine = 微调
rail-do-reset = 重置
rail-slot-of = { $channel } 的音效槽位
rail-plays-as = 在 osu! 中播放为 { $file }
rail-do-choose-slot = 选择采样组与音效类型
rail-do-select = 选择
rail-do-rename = 重命名
rail-do-menu = 菜单
rail-merged-label = { $channel } 有 { $count } 个音效点被合并到了其他采样组
rail-merged-hint = 采样组已合并：{ $channel } 有 { $count } 个音效点在更高优先级通道的采样组中播放
rail-do-next = 跳到下一个
rail-no-instrument = 尚未选择套件或 SoundFont
rail-kit-named = 套件 { $kit }
rail-skin-sample = 皮肤采样
rail-sample = 采样
rail-slot-shared = { $file } · 同时被以下通道使用：{ $channels }
rail-slot-help = 行为采样组，列为音效类型。此通道将导出到该槽位。

## 添加通道菜单（D-115、D-155）、套件与 SoundFont 菜单、通道右键菜单

rail-sample-channel = 采样通道
rail-instrument-from-kit = 从套件新建乐器通道
rail-instrument-from-soundfont = 从 SoundFont 新建乐器通道
rail-no-kits = 采样库文件夹中未找到套件
rail-choose-folder = 选择文件夹…
kit-keys = { $count } 个键
kit-keys-range = { $count } 个键 · { $low }–{ $high }
kit-lengths = { $keys } · { $count } 种时长
rail-no-soundfonts = 尚无 SoundFont
rail-presets = { $count } 个预设
rail-add-soundfont = 添加 SoundFont…
rail-preview-sample = 试听采样
rail-choose-sample = 选择采样文件…
rail-choose-sample-whole = 不裁剪重新选择…
rail-choose-sample-whole-hint = 保留静音载入采样，适合开头轻柔或尾音重要的声音
rail-use-skin-sample = 使用皮肤采样
rail-rename = 重命名
rail-open-piano = 打开钢琴卷帘
rail-move-up = 上移（提高优先级）
rail-move-down = 下移（降低优先级）
rail-this-difficulty = 当前难度
rail-mute-in = 在 { $difficulty } 中静音
rail-replace-in = 在 { $difficulty } 中替换为…
rail-whole-difficulty = 整个难度
rail-selected-range = 已选时间范围  { $start } – { $end }
rail-add-here = 在此处添加 { $channel }
rail-add-another-here = 在此处添加其他通道
rail-slider-body-sound = 滑条体音效
rail-slider-body-at = { $time } 处的滑条体
rail-selected-slider-bodies = 已选 { $count } 个滑条体
rail-slide = 滑动
rail-slide-and-whistle = 滑动与哨音
rail-custom-slide = 自定义滑动采样…
rail-custom-whistle = 自定义哨音采样…
rail-silent-slide = 静音滑动
rail-audio-only = 此处仅支持拖放音频文件（WAV、OGG、MP3、FLAC）
rail-one-sample = 每个通道只能播放一个采样，因此 { $channel } 载入了第一个文件。将多个文件拖放到“添加通道”可为每个文件单独创建通道
rail-reset-row-height = 重置行高
rail-state-drop = 共用音效点时：舍弃
rail-state-mix = 共用音效点时：混入
rail-state-curve = 有音量曲线

## 浏览器面板（D-61、D-99、D-114、D-124）

browser-add-folder-first = 请先添加一个采样文件夹，再将文件拖放进去复制
browser-no-folders = 尚无采样文件夹
browser-no-folders-help = 添加存放个人音效采样的文件夹，即可在此试听并将其拖放到通道上。
browser-add-folder = 添加文件夹…
browser-search = 搜索采样
browser-help = 点击采样即可试听
browser-preview-selected = 试听所选采样
browser-load-into = 载入到 { $channel }
browser-load-into-hint = 用此文件替换所选通道的采样
browser-new-channel = 新建通道
browser-new-channel-hint = 创建一个播放此采样的新通道
browser-drop-on-folder = 将文件拖放到文件夹上以复制进去
browser-reading = 正在读取文件夹…
browser-no-match = 没有匹配的采样。
browser-drop-into = 松开以将文件复制到 { $folder }
browser-kit-hint = 键音套件  ·  { $summary }
browser-do-select-open = 选择并展开
browser-do-select = 选择
browser-do-use-kit = 使用此套件
browser-do-drop-kit = 拖放到“添加通道”或乐器通道上
browser-do-preview = 试听
browser-do-load = 载入到所选通道
browser-do-drop-sample = 拖放到通道上
browser-matches = { $count } 个匹配
browser-scanning = 正在扫描… { $count } 个文件
browser-checking = 正在检查…
browser-stopped = 已停止，共 { $count } 个文件
browser-stop = 停止扫描
browser-resume = 重新扫描
browser-recent = 最近使用
browser-favourites = 收藏
browser-show-all = 显示全部 ({ $count })
browser-add-favourite = 添加到收藏
browser-remove-favourite = 从收藏中移除
browser-remove-recent = 从最近使用中移除
browser-clear-recent = 清空最近使用
browser-search-in = 在此文件夹中搜索
# The search box's chip while a search is kept to one folder.
browser-scope = 在 { $folder } 中
browser-clear-scope = 搜索整个采样库
browser-show-in-folder = 在文件夹中显示
browser-reveal = { $os ->
    [windows] 在文件资源管理器中显示
    [macos] 在访达中显示
   *[other] 在文件管理器中显示
}
browser-rescan-folder = 重新扫描此文件夹
browser-remove-folder = 从采样库中移除
browser-collapse-all = 折叠所有文件夹
browser-folder = 文件夹
browser-folder-files = { $count } 个音频文件
browser-do-open = 展开或折叠
browser-do-subtree = 展开或折叠其中的全部内容
browser-do-menu = 更多操作
browser-do-paste = 将复制的文件粘贴到此处
browser-preview-kit = 试听此套件：播放中央 C 附近的几个音符
browser-use-on = 应用到 { $channel }
browser-use-on-hint = 使用此套件演奏所选乐器通道的音符
browser-new-instrument = 新建乐器通道
browser-new-instrument-hint = 创建一个演奏此套件的乐器通道

## 混音器（D-61）与监听音量（D-77）

mixer-empty = 添加通道后即可在此查看其混音条。
mixer-fader-of = { $channel } 的推子
mixer-channel-volume = { $channel } 音量 { $volume }%
mixer-mute-letter = M
mixer-mute-hint = 监听时静音，不影响导出
mixer-listening = 监听
mixer-all-muted = 全部通道已静音
mixer-not-exported = 不导出
mixer-listening-hint = 监听音量（同 osu! 中的音量选项），仅影响编辑时的试听
mixer-master = 主音量
mixer-music = 音乐
mixer-effects = 音效
mixer-level-volume = { $level }音量
mixer-level-value = { $level }音量数值
mixer-level-at = { $level }音量 { $volume }%
mixer-master-hint = 主音量 { $volume }%：影响所有听到的声音
mixer-music-hint = 音乐音量 { $volume }%：原曲或鼓组分轨
mixer-effects-hint = 音效音量 { $volume }%：音效点与采样试听
mixer-do-type = 输入数值
mixer-mute-music = 静音音乐
mixer-mute-music-hint = 监听时静音音乐
mixer-mute-all = 静音全部通道
mixer-mute-all-hint = 监听时静音所有通道，各通道原有的静音与独奏状态保持不变
mixer-at-playhead = 播放头处
mixer-hit-volume-hint = 播放头处的音效音量曲线值，可在时间轴的音效音量轨上绘制

## 时间轴轨道绘制提示（D-44、D-154）

lane-waveform-hidden = 波形已隐藏
lane-no-hits = 尚无音效点。点击步进格放置，或先按空格键试听。
lane-no-waveform = 无可用波形
lane-volume-empty-click = 所有音效点均为满音量。点击此处添加音量点
lane-volume-empty-ctrl-click = 所有音效点均为满音量。{ $ctrl }+点击此处添加音量点
lane-guide-off = 参考轨已关闭

## SoundFont 预设选择器（D-116）

presets-title = 选择预设
presets-help = { $soundfont } · { $target }。预设的音符会在首次需要时自动渲染。
presets-search = 按名称或编号搜索，例如 piano 或 48
presets-not-listed = 此 SoundFont 已不在应用设置中。
presets-no-match = 没有匹配的预设。
presets-track-program = { $preset }  （该轨道的音色编号）

## 钢琴卷帘（D-97、D-106、D-117）

piano-no-sound = 尚未设置音色
piano-keysound-kit = 键音套件
piano-named-kit = { $kit } 套件
piano-soundfont-preset = SoundFont { $soundfont } · { $preset }
piano-fold = 折叠
piano-fold-hint = 折叠：仅显示此通道用到的琴键
piano-remove-only = { $difficulty }：仅可移除时刻
piano-not-heard = 此处无声
piano-hollow-hint = 空心音符表示在所选难度下该位置没有物件，因此在该难度中不会发声
piano-objects-none = 无
piano-check-against = 对照难度
piano-check-against-hint = 对照难度：将其物件显示为参考线。音符只需编写一次即可用于所有难度，但仅在有物件落点处发声
piano-key = { $note }（MIDI { $key }）
piano-key-no-sample = { $note }（MIDI { $key }）：此键位无采样
piano-do-play = 试听
piano-do-scroll-keys = 滚动琴键
piano-group = 将所选音符合并为时刻
piano-delete-selected = 删除所选音符
piano-cut-selected = 剪切所选音符
piano-copy-selected = 复制所选音符
piano-paste-at-playhead = 在播放头处粘贴音符
piano-place-at-playhead = 在播放头处放置音符
piano-remove-moments = 在此难度移除对应时刻
piano-select-all = 全选音符
piano-velocity = 力度
piano-velocity-value = 力度 { $velocity }%
piano-note-velocity = { $time } 处的 { $note }：{ $velocity }%
piano-note = { $time } 处的 { $note }，{ $length } ms，{ $velocity }%
piano-key-at = { $time } 处的 { $note }
piano-key-at-no-sample = { $time } 处的 { $note }：此键位无采样
piano-this-difficulty = 此难度
piano-edited-on-base = { $difficulty }：音符在基础层编辑
piano-do-remove-moment = 移除时刻
piano-do-set-velocity = 设置力度
piano-do-draw-line = 绘制直线
piano-do-delete-notes = 删除音符
piano-do-paint = 在每个吸附步进格涂抹音符
piano-do-resize = 调整长度
piano-do-place-note = 放置音符
piano-do-select-notes = 选择音符
piano-notes-copied = hitsounds-rs：{ $count } 个音符
piano-group-needs-two = 请选择两个或更多音符以合并
piano-nothing-to-group = 没有可合并的音符
piano-grouped = 已将 { $notes } 个音符合并为 { $count } 个时刻
piano-no-instruments = 尚无乐器通道
piano-no-instruments-help = 乐器通道使用键音套件或 SoundFont 预设演奏音符。你可以新建一个，或导入 MIDI 文件：
piano-new-from-kit = 从套件新建乐器通道
piano-new-from-soundfont = 从 SoundFont 新建乐器通道
piano-drag-kit-help = 你也可以从浏览器将套件拖放到“添加通道”上。
piano-pick-instrument = 当前选中的是采样通道，请选择一个乐器通道以编辑音符：
piano-no-notes = 尚无音符。使用绘制工具点击即可放置。
piano-no-notes-diff = 此通道尚无音符。音符请在基础层绘制。
piano-diff-strip = 音符在基础层编辑。在 { $difficulty } 中仅可移除时刻。

## MIDI 导入标签页（design.md §12.9 至 §12.11，D-118）

midi-advanced = 吸附、合并与力度
midi-snap-to-grid = 吸附到节拍网格
midi-snap-to-grid-hint = 将每个音符或和弦对齐到容差范围内最近的 1/1 至 1/16 节拍刻度
midi-tolerance = 容差
midi-grouping = 合并
midi-leniency = 宽容度
midi-grouping-help = 间隔在此范围内的音符会合并为同一时刻，时间取最高优先级通道的音符（与导出一致）。这样相差几毫秒弹奏的和弦会在每个难度都落到同一个物件上。设为 0 则关闭。
midi-scale-velocity = 缩放力度使最响音符为 100%
midi-velocity-help = 音符力度决定其音效音量；鼓组音效点保持其通道音量。
midi-see-summary = { $count } 条警告：详见底部的“摘要”
midi-totals = { $channels } 个新通道 · { $hits } 个音效点 · { $notes } 个音符
midi-file = 文件
midi-editing-link = 正在编辑此关联文件的设置。点击“应用”后会按新设置重新加载：仅应用变动部分，你在应用内的编辑保持不变。
midi-ticks-per-beat = 每拍 { $count } 刻度
midi-smpte = SMPTE { $fps } fps × { $per-frame }
midi-file-info = 格式 { $format } · { $tracks } 条轨道 · { $notes } 个音符 · 时长 { $length }
midi-file-timing = { $tempos } 处速度变化 · { $signatures } 处拍号变化 · { $division }
midi-timing = 对齐方式
midi-absolute = 绝对时间
midi-absolute-hint = 绝对时间：直接使用 MIDI 自身的速度映射，适合已与原曲对齐的 DAW 工程
midi-map-timing = 谱面时间轴
midi-map-timing-hint = 谱面时间轴：从锚点开始，将 MIDI 的节拍映射到谱面的红线上
midi-map-timing-smpte = 谱面时间轴需要基于节拍的计时，但此文件使用 SMPTE 帧计时
midi-offset = 偏移
midi-offset-help = 播放歌曲并微调偏移，直到音符对齐。输入框获得焦点时，方向键微调 1 ms，按住 { $shift } 微调 10 ms。
midi-align-first-note = 将首个音符对齐到播放头
midi-anchor = 锚点
midi-bar = 小节
midi-beat = 拍
midi-on-map-time = 对应谱面时间
midi-set-to-playhead = 设为播放头位置
midi-anchor-help = MIDI 的该小节该拍将落在此谱面时间点上，之后的每个四分音符对应谱面红线的一拍。
midi-mapping = 音色映射
midi-mapping-help = 每种鼓音色和每种乐器各占一行。将浏览器的采样拖放到鼓行，或在乐器行选择/拖放套件，即可让新建通道播放对应音色。
midi-saved-mapping = 已保存的映射
midi-saved-map-none = 无
midi-save-as = 另存为
midi-name-mapping = 为此映射命名
midi-skip = 跳过
midi-deleted-channel = 已删除的通道
midi-new-sample-channel = 新建采样通道
midi-notes = { $count } 个音符
midi-row-info-key = 轨道 { $track } · 通道 { $channel } · 键位 { $low } · 力度 { $vlow }–{ $vhigh }
midi-row-info-keys = 轨道 { $track } · 通道 { $channel } · 键位 { $low }–{ $high } · 力度 { $vlow }–{ $vhigh }
midi-instrument-locked = 音符将导入到基础层。在难度层中仅导入鼓组作为该难度的音效点。
midi-no-sound = 尚未设置音色：请选择套件或 SoundFont
midi-as-drums = 将此轨道视为鼓组
midi-as-drums-hint = 像通道 10 一样，将此轨道按每个键位拆分为独立行
midi-as-instruments = 将此轨道视为乐器
midi-drop-sample-drum = 将采样拖放到鼓行上
midi-drop-kit-instrument = 将套件拖放到乐器行上
midi-summary = 摘要
midi-skipped = 已忽略 { $count } 个来自跳过音色的音符
midi-chords-grouped = 已合并 { $count } 个和弦，最大跨度 { $widest } ms
midi-off-grid = 有 { $count } 个音符不在网格上，已保持原位
midi-outside-song = 有 { $count } 个音符超出歌曲范围，已忽略
midi-duplicates-merged = 已合并 { $count } 个重复项
midi-out-of-range = 有 { $count } 个音符落在套件缺少采样的键位上
midi-on-no-object = 在 { $difficulty } 中有 { $count } 个时刻没有对应物件，因此不会发声
midi-custom-indices = 自定义采样编号：当前 { $before } 个，导入后 { $after } 个
midi-red-line-off-beat = { $time } 处的红线不在整拍上
midi-keep-linked = 保持关联
midi-link-one-off = 导入到单个难度属于一次性导入：仅基础层导入支持保持关联。
midi-link-reload = 当文件发生变化时，会提示重新加载并仅应用变动部分。
midi-apply = 应用
midi-import = 导入

## 音效导入标签页（design.md §13，D-138）

hsimport-reason-wrong-set = { $expected } { $sound } 被重建为 { $got } 组
hsimport-reason-missing = 此处缺少一个声音
hsimport-reason-extra = 此处多出了一个声音
hsimport-reason-unmuted = 空白 hitnormal 重建为皮肤 hitnormal
hsimport-mixes-title = 混音拆分（{ $count }）
hsimport-rebuild-exactly = { $matched } / { $total } 个音效点可完全还原
hsimport-new-channels = { $count } 个新通道
hsimport-reused = 复用 { $count } 个
hsimport-hits = { $count } 个音效点
hsimport-overrides = { $count } 项覆盖
hsimport-slider-bodies = { $count } 个滑条体
hsimport-source = 来源
hsimport-choose-osu = 选择 .osu…
hsimport-mania-layers = { $mode } 分层
hsimport-source-help = 已混音的采样会被拆解：每个参与混音的声音成为占据独立槽位的一条通道；导出时会重新混音，并与你新增的键音一并输出。
hsimport-override-diffs = 其他难度的覆盖
hsimport-override-diffs-count = 其他难度的覆盖（{ $count }）
hsimport-override-diffs-help = 勾选已配好音效且与基础难度存在差异的难度，将其差异导入为单难度覆盖。未配音效的难度请保持取消勾选。
hsimport-added = +{ $count } 新增
hsimport-removed = −{ $count } 移除
hsimport-custom-volume = 自定义音量
hsimport-matches-base = 与基础层一致
hsimport-diff-only-channels = 已添加 { $count } 个仅限单难度的通道（基础层无音效点，仅作为覆盖）
hsimport-home-alone = 单独在 { $slot } 出现 { $count } 次
hsimport-home-moved = 移至 { $set } 组 { $count } 次
hsimport-home-guessed = 推测：从未单独出现，在 { $set } 组混音中出现 { $count } 次
hsimport-home-skin = 皮肤默认音效
hsimport-home-chosen = 手动指定
hsimport-sounds = 声音列表
hsimport-sounds-help = 每个声音占一行，按通道栏顺序排列：采样组合并时上方通道优先。你可以更改归属槽位、调整顺序，或将同一种声音的两行合并。
hsimport-merged-into = { $from } 已合并入 { $into }
hsimport-play-sound = 试听此声音
hsimport-lower = 降低优先级
hsimport-higher = 提高优先级
hsimport-keep-place = 除非开启“重排现有通道”，否则现有通道保持原位置不变
hsimport-channel-volume = 通道音量
hsimport-in-mixes = { $home } · 出现在 { $count } 个混音中
hsimport-unresolved = 未拆解：此文件包含从未单独出现过的声音，因此保持原样
hsimport-off-volume = 有 { $count } 个在混音中音量不同的音效点将以 { $volume }% 还原
hsimport-skin-own-set = 皮肤音效属于其自身采样组
hsimport-reused-own-slot = 复用的通道保持其原有槽位
hsimport-add-to = 添加到 { $channel }
hsimport-add-to-slot = 添加到 { $channel }（{ $slot }）
hsimport-merge-into = 合并到…
hsimport-mixes-help = 列出每个混音文件及其拆解出的成分。对比试听“原文件”和“重建”以确认拆解效果。
hsimport-rebuilt = 重建
hsimport-rebuilt-hint = 试听拆解成分重新混合后的声音
hsimport-original = 原文件
hsimport-original-hint = 试听原始混音文件
hsimport-mix-parts = = { $parts } · 残留 { $left }%
hsimport-channel-order = 通道顺序
hsimport-reorder = 重排现有通道以匹配导入的优先级
hsimport-reorder-help = 某个复用通道当前的位置不符合导入所需的合并顺序。开启此项可将复用通道与新通道排到计划优先级，其余通道保持不动。
hsimport-replace-volume = 用该难度的绿线替换音效音量曲线
hsimport-no-curve = 所有音效点均为 100%，没有可导入的曲线。
hsimport-no-curve-clears = 所有音效点均为 100%：替换会清空当前项目的音量曲线。
hsimport-volume-points = 绿线共生成 { $count } 个音量点。
hsimport-volume-points-replace = 绿线共生成 { $count } 个音量点。当前项目已有音量曲线。
hsimport-slider-bodies-title = 滑条体
hsimport-import-bodies = 导入自定义滑条体与滑条点音效
hsimport-bodies-detail = { $count } 个滑条体（{ $files } 个自定义文件）将导入为单难度滑条体覆盖。
hsimport-tick-file-detail = 统一的自定义滑条点文件将导入到“项目设置 › 滑条音效”。
hsimport-thresholds = 拆解阈值
hsimport-same-sound = 相同声音判定
hsimport-most-left-over = 最大残留比例
hsimport-faintest-part = 最弱成分阈值
hsimport-thresholds-help = 两个文件的相关性达到此值即视为同一种声音；仅当拆解成分后的剩余能量不超过此上限时才拆解混音。更改这些参数会重新分析文件并重置上方选择。
hsimport-guessed = 有 { $count } 个声音从未单独出现，其采样组为推测结果
hsimport-kept-whole = 有 { $count } 个混音保持完整：其中包含从未单独出现过的声音
hsimport-off-volume-summary = 有 { $count } 个在混音中音量不同的音效点将以各自通道音量还原
hsimport-broken = { $above } 无法在所有位置都排在 { $below } 上方：共 { $count } 处时刻
hsimport-and-more = 以及其余 { $count } 项
hsimport-mute-slides = 所有滑条编号上的 sliderslide 均为空白，因此导出时将静音滑条滑动
hsimport-mute-ticks = 所有滑条编号上的 slidertick 均为空白，因此导出时将静音滑条点
hsimport-bodies-will-import = { $count } 个滑条体（{ $files } 个自定义文件）将导入为单难度覆盖
hsimport-ticks-not-imported = 未导入 { $count } 个滑条点音效（各滑条点采样不统一）
hsimport-unreadable = 无法读取 { $files }，将不会发声
hsimport-copy-failed = 无法复制 { $files }。请重新导入，或跳过对应的音效
hsimport-silent-normals = 有 { $count } 个音效点使用了空白 hitnormal 文件，将重建为皮肤 hitnormal
hsimport-close = 有 { $count } 个音效点包含不同音量的声音
hsimport-different = 以下音效点的重建结果存在差异。悬停查看原因，点击跳转到对应位置：
hsimport-mania-no-check = mania 音符不是其他难度会演奏的物件，因此没有可对照的检查对象。

## 后台任务状态（D-57）

busy-loading-settings = 正在加载设置
busy-creating-project = 正在创建项目
busy-reading-hitsounds = 正在读取音效
busy-splitting-hitsounds = 正在拆解混音音效
busy-updating-hitsound-import = 正在更新音效导入
busy-auditioning = 正在试听采样
busy-importing-hitsounds = 正在导入音效
busy-changing-mapset = 正在更换谱面集
busy-opening-project = 正在打开项目
busy-closing-project = 正在关闭项目
busy-restoring-recovery = 正在恢复未保存的更改
busy-discarding-recovery = 正在放弃未保存的更改
busy-closing-app = 正在关闭 hitsounds-rs
busy-saving-project = 正在保存项目
busy-refreshing-mapset = 正在刷新谱面集
busy-updating-skin-folder = 正在更新皮肤文件夹
busy-updating-songs-folder = 正在更新 Songs 文件夹
busy-updating-projects-folder = 正在更新项目文件夹
busy-updating-library-folders = 正在更新采样库文件夹
busy-saving-settings = 正在保存设置
busy-updating-stem = 正在更新鼓组分轨
busy-checking-model = 正在检查鼓组模型
busy-copying-to-library = 正在复制到采样库
busy-adding-channels = 正在添加通道
busy-writing-model-script = 正在生成模型脚本
busy-preparing-separation = 正在准备鼓组分离
busy-updating-fallback = 正在更新默认回退通道
busy-undoing = 正在撤销更改
busy-redoing = 正在重做更改
busy-switching-monitor = 正在切换监听音源
busy-switching-layer = 正在切换图层
busy-updating-timeline = 正在更新时间轴
busy-adding-channel = 正在添加通道
busy-loading-sample = 正在加载采样
busy-loading-kit = 正在加载套件
busy-rendering-sound-font = 正在渲染 SoundFont 音符
busy-updating-kit = 正在更新套件
busy-updating-sound-fonts = 正在更新 SoundFont
busy-reading-midi = 正在读取 MIDI 文件
busy-updating-midi-import = 正在更新 MIDI 导入
busy-saving-midi-map = 正在保存 MIDI 映射
busy-checking-midi-links = 正在检查关联的 MIDI 文件
busy-reloading-midi = 正在重新加载 MIDI
busy-unlinking-midi = 正在取消关联 MIDI
busy-importing-midi = 正在导入 MIDI
busy-building-export-preview = 正在生成导出预览
busy-comparing-osu-lines = 正在对比 .osu 文件行
busy-writing-export = 正在写入导出文件
busy-restoring-backup = 正在还原备份

## 项目后台任务：提示、错误、文件对话框及过滤器

worker-reload-done = { $name }：+{ $added } −{ $removed }
worker-reload-offered = { $name } 已变动：+{ $added } −{ $removed }
worker-reload-changed = { $count } 项变更
worker-reload-kept = 保留了你编辑过的 { $count } 个音符
worker-reload-missing = 已跳过已删除通道上的 { $count } 项
worker-reload-new-sources = 有 { $count } 个新声音需要分配通道
worker-map-problems = 映射“{ $name }”未能全部应用：{ $problems }
worker-part = 成分 { $number }
worker-playback-busy = 项目正忙，暂时无法播放。
worker-new-project = 新建项目
worker-dialog-create-project = 请在谱面集文件夹之外创建项目
worker-filter-project = hitsounds-rs 项目
worker-mapset-moved = 谱面集已移动，项目现使用 { $folder }。保存项目即可记住新路径。
worker-project-created = 项目已创建：{ $folder }
worker-dialog-mapset = 选择 osu! 谱面集文件夹
worker-dialog-hitsounded-diff = 选择作为起点的已配音效难度
worker-filter-osu = osu! 难度文件
worker-dialog-mapset-for-hitsounds = 同目录下没有 standard 或 catch 难度，请选择这些音效对应的谱面集
worker-read-hitsounds = 已读取 { $difficulty } 的音效。请在“导入”标签页检查声音，然后点击“导入”。
worker-dialog-change-mapset = 为此项目选择谱面集文件夹
worker-mapset-changed = 谱面集已更换
worker-dialog-open-project = 打开 hitsounds-rs 项目
worker-filter-project-file = 项目文件
worker-project-opened = 项目已打开
worker-dialog-relocate = 选择此项目谱面集现在的位置
worker-opened-relocated = 已在新谱面集位置打开项目，保存即可记住该路径
worker-project-closed = 项目已关闭
worker-recovery-restored = 已恢复未保存的更改，保存即可保留
worker-recovery-discarded = 已放弃未保存的更改
worker-project-saved = 项目已保存
worker-mapset-refreshed = 谱面集已刷新
worker-skin-set = 皮肤文件夹已设置
worker-skin-cleared = 皮肤文件夹已清除
worker-songs-set = Songs 文件夹已设置
worker-songs-detected = 正在使用 osu! 安装目录中的 Songs 文件夹
worker-songs-cleared = Songs 文件夹已清除
worker-projects-set = 项目文件夹已设置
worker-projects-cleared = 新建项目时将询问保存位置
worker-library-added = 采样库文件夹已添加
worker-library-removed = 采样库文件夹已移除
worker-recent-removed = 已从最近项目中移除
worker-stem-imported = 鼓组分轨已导入
worker-stem-cleared = 鼓组分轨已清除
worker-model-ready = 鼓组模型已就绪
worker-model-script = { $os ->
    [windows] 请右键点击 make-drums-model.ps1，选择“使用 PowerShell 运行”
   *[other] 请在该文件夹中打开终端并运行 ./make-drums-model.sh
}
worker-model-cleared = 鼓组模型已清除
worker-soundfont-added = SoundFont 已添加
worker-soundfont-removed = SoundFont 已移除
worker-dialog-skin = 选择 osu! 皮肤采样文件夹
worker-dialog-songs = 选择 osu! Songs 文件夹
worker-dialog-projects = 选择新建项目的保存位置
worker-projects-in-songs = 请在 Songs 文件夹之外选择项目文件夹，以免项目文件混入谱面集。
worker-dialog-library = 添加采样库文件夹
worker-filter-audio = 音频文件
worker-dialog-stem = 选择已对齐的鼓组分轨
worker-dialog-model = 选择鼓组模型（.onnx）
worker-filter-onnx = ONNX 模型
worker-no-app-data = hitsounds-rs 找不到本地应用数据文件夹
worker-model-script-failed = 无法生成模型脚本：{ $detail }
worker-model-missing = 请先在“应用设置”中选择鼓组模型。可通过 tools/demucs-export 生成。
worker-stem-separated = 鼓组分轨已分离
worker-stem-reused = 已从此歌曲先前的分离结果恢复鼓组分轨
worker-stem-separated-quieter = 鼓组分轨已分离。已降低 { $db } dB 以防削波
worker-stem-reused-quieter = 已从此歌曲先前的分离结果恢复鼓组分轨。已降低 { $db } dB 以防削波
worker-channel-name = 通道 { $id }
worker-dialog-channel-sample = 选择通道采样
worker-dialog-channel-sample-whole = 选择要完整载入的采样
worker-channel-gone = 此通道已不存在。
worker-dialog-kit = 选择键音套件文件夹
worker-kit-loaded = 从 { $kit } 载入了 { $count } 个键
worker-kit-loaded-variants = 从 { $kit } 载入了 { $count } 个键（{ $variants } 种时长变体）
worker-kit-duplicates = { $loaded }。有 { $count } 个文件的键名与其他文件重复
worker-kit-untrimmed =
    { $count ->
       *[other] { $loaded } 有 { $count } 个键是 MP3 或 FLAC，开头的静音会保留。
    }
worker-dialog-midi = 导入 MIDI 文件
worker-map-needs-name = 请为映射输入名称。
worker-no-midi-import = 当前没有打开的 MIDI 导入。
worker-map-saved = 已保存映射“{ $name }”
worker-pick-preset-row = 请为乐器行选择一个 SoundFont 预设。
worker-no-link-changed = 关联的 MIDI 文件均未变动。
worker-unlinked = 已取消关联 { $name }，其音效点会保留。
worker-dialog-hitsound-import = 从难度导入音效
worker-dialog-soundfont = 添加 SoundFont
worker-not-in-library = 该文件夹不在采样库中。
worker-choose-audio = 请选择 WAV、OGG、MP3 或 FLAC 文件。
worker-dialog-slider-sample = 选择滑条采样
worker-dialog-slider-body-sample = 选择滑条体采样
worker-diff-gone = 此难度已不存在。
worker-diff-not-in-preview = 此难度不在导出预览中。
worker-copied-one = 已将 { $file } 复制到 { $folder }
worker-copied-many = 已将 { $count } 个采样复制到 { $folder }
worker-present-one = 已存在：{ $file }
worker-present-many = 已存在：{ $count } 个采样
worker-skipped-not-audio = 已跳过 { $count } 个非音频文件
worker-nothing-to-copy = 没有可复制的文件
worker-no-project = 请先打开或创建一个项目。
worker-folder-unreadable = 无法读取文件夹 { $folder }。{ $detail }
worker-sample-trimmed = 已载入 { $file }（裁掉开头 { $start } ms、结尾 { $end } ms）
worker-samples-trimmed =
    { $count ->
       *[other] 已裁掉 { $count } 个采样的静音
    }

## 应用外壳：启动文案（D-56）、提示条、崩溃恢复（D-131）、鼓组分离卡片（D-72）

app-startup-stage = 正在为唯一一位观众搭台。
app-startup-front-row = 正在检查前排座位。
app-startup-audience = 正在清点全场一位观众。
app-settings-unavailable = 设置不可用，请重启 hitsounds-rs 后重试。
app-separation-failed = 无法启动分离：{ $detail }
app-drop-samples-no-project = 请先打开项目，再将采样拖放到通道或浏览器中。
app-separation-cancelled = 已取消分离
app-separation-preparing = 正在读取原曲并加载模型
app-separation-segment = 第 { $segment } / { $total } 段
app-separation-segment-soon = 第 { $segment } / { $total } 段 · 剩余不足 1 分钟
app-separation-segment-minutes = 第 { $segment } / { $total } 段 · 预计剩余 { $minutes } 分钟
app-separation-starting = 正在启动
app-separation-writing = 正在写入并校验 stems/drums.ogg
app-worker-lost = 项目后台进程已停止。请重启 hitsounds-rs 以打开或保存项目。
app-update-ready = hitsounds-rs { $version } 已就绪，将在关闭应用时安装。
app-recovery-offer = hitsounds-rs 上次关闭时“{ $project }”有未保存的更改，是否恢复？
app-crash-notice = hitsounds-rs 上次意外关闭。详细信息已写入 { $path }。反馈此问题时请附上该文件。
app-export-written = 导出已写入
app-folder-gone = 该文件夹已不存在。
app-file-gone = 该文件已不存在。
app-separation-running = 鼓组分离已在运行中。
app-separation-wait = 请先等待鼓组分离完成或将其取消。
app-wait-busy = 请等待当前操作完成。
app-drop-midi-no-project = 请先打开项目，再将 MIDI 文件拖放进来。
app-restore-matches = 谱面集已与此备份一致
app-restored = { $diffs ->
        [0] { $samples ->
            [0] 已还原备份
           *[other] 已从备份还原 { $samples } 个采样
        }
       *[other] 已从备份还原 { $diffs } 个难度{ $samples ->
            [0] {""}
           *[other] 和 { $samples } 个采样
        }
    }{ $removed ->
        [0] {""}
       *[other] （已移除 { $removed } 个生成文件）
    }

## Keysound folding in hitsound import & multi-audio mapset chooser

hsimport-group-keysounds = 将检测到的键音合并为钢琴卷帘 ({ $count })
hsimport-group-keysounds-help = 将同一槽位上带音高的键音合并为乐器通道，而不是为每个音高单独创建采样通道。
hsimport-play-instrument = 试听该乐器的键音
hsimport-include-channel = 导入时包含此通道
hsimport-instrument-meta = { $keys } 个音高 · { $range } · { $notes } 个音符
hsimport-instruments-count = { $count } 个钢琴卷帘
hsimport-overflow-keysounds = 有 { $count } 个带音高的声音保留为采样行（音高冲突或数量不足）。
hsimport-unfold-instrument = 展开
hsimport-unfold-instrument-hint = 将此钢琴卷帘拆回独立的采样行
hsimport-override-keysounds-note = 合并的键音钢琴卷帘仅导入基础层。若需捕获各难度的键音覆盖，请先展开。
worker-hs-imported-both = 已导入 { $instruments } 个钢琴卷帘和 { $channels } 个通道。双击乐器轨道即可打开钢琴卷帘。
worker-hs-imported-instruments = 已导入 { $instruments } 个钢琴卷帘。双击乐器轨道即可打开钢琴卷帘。
worker-project-creation-cancelled = 已取消创建项目。

dialog-choose-song-audio = 选择歌曲音频
audio-choice-warning = 此谱面集包含多个歌曲音频文件（例如变速或练习难度）。请选择此项目应使用的歌曲音频和基准时间轴。
audio-choice-from-imported = 来自导入难度
audio-choice-most-diffs = 最多难度使用
audio-choice-used-by = 由 { $count } 个难度使用：{ $diffs }
audio-choice-continue = 继续
audio-choice-create = 创建项目
audio-choice-combo-item = { $file }（{ $count } 个难度）
project-song-audio = 歌曲音频
project-song-audio-help = 此谱面集使用了多个歌曲音频文件。请选择基础层使用的歌曲音频和基准时间轴；切换到其他难度时仍会播放其各自的音频。
project-stem-inactive-on-diff = 当前难度未启用（鼓声分轨对应 { $ref }，当前难度播放 { $diff }）。
rail-stem-other-audio-hint = 鼓声分轨对应 { $ref }；当前难度播放 { $diff }

# --- v1.5.0 Default hitnormal & Sample shaping ---
project-fallback = 回退
project-default-hitnormal = 默认 hitnormal
project-dh-sound = 声音
project-dh-custom = 自定义采样…
project-dh-preview = 播放默认 hitnormal
project-dh-set = 采样组
project-dh-set-auto-hint = 使用难度为该物件指定的采样组
project-dh-volume = 音量
project-dh-volume-match = 跟随音效点
project-dh-volume-match-hint = 与它所垫的音效点一样响
project-dh-volume-fixed = 固定
project-dh-volume-fixed-hint = 始终使用此音量
project-dh-layer = 也叠加在其他 hitnormal 下
project-dh-layer-hint = 在已有 hitnormal 通道的音效点下也混入它
project-dh-help = osu! 始终会播放一个 hitnormal。没有 hitnormal 通道的 whistle、finish 和 clap 下会播放它；选为回退时，空物件上也会播放。
export-default-hitnormal = 默认 hitnormal
export-default-hitnormal-help = 在没有 hitnormal 通道的附加音下播放；选为回退时，也在空物件上播放。
export-dh-match-hit = 跟随音效点
export-dh-layered = 也叠加在 hitnormal 下
export-summary-default-hitnormal = 已改默认 hitnormal
worker-dialog-default-hitnormal = 选择默认 hitnormal
channel-fx-file-only = 增益、裁剪和速度适用于自定义采样文件。
channel-fx-wave = 处理后的采样
channel-fx-wave-hint = 点击试听。拖动两端可裁剪，拖动顶部角标可设置淡出。
channel-fx-start-handle = 裁剪起点
channel-fx-end-handle = 裁剪终点
channel-fx-fade-handle = 淡出长度
channel-fx-expand = 打开更宽的波形
channel-fx-window = 采样波形 · { $name }
channel-fx-peak = 峰值 { $db } dB
channel-fx-clip = 削波 +{ $db } dB
channel-fx-soft = 软削 +{ $db } dB
channel-fx-length = { $ms } ms
channel-fx-late-peak = 峰值过晚 (> 5 ms)
channel-fx-late-peak-hint = 起音晚于 5 ms，会被上架标准标出。请裁剪起点。
channel-fx-short = < 25 ms
channel-fx-short-hint = 短于 25 ms，会被上架标准标出。开启自动修复时，导出会用静音补足。
channel-fx-gain = 增益
channel-fx-normalize = 标准化
channel-fx-normalize-hint = 设置增益，使裁剪后采样的峰值达到 0 dB
channel-fx-soft-clip = 软削波
channel-fx-soft-clip-hint = 将超过 0 dB 的峰值圆滑处理，而不是直接削平
channel-fx-reset = 重置
channel-fx-reset-hint = 撤销此采样的全部处理
channel-fx-trim-speed = 裁剪与速度
channel-fx-start = 起点
channel-fx-end = 终点
channel-fx-fade = 淡出
channel-fx-anti-click = 2 ms 淡入
channel-fx-anti-click-hint = 开头的极短淡入，防止爆音
channel-fx-speed = 速度
channel-fx-semitones = { $st } 半音
channel-fx-keep-pitch = 保持音高
channel-fx-keep-pitch-hint = 只改变长度，不改变音高。起音保持不变。
channel-fx-rendered = 已处理，因此导出会重新渲染此采样，而不是原样复制文件。

# --- v1.5.0 Edge auto-scroll & Precise volume ---
key-click-percent = 点击 %
mixer-channel-value = { $channel } 音量值
canvas-bubble-type = 双击：输入
rail-set-volume = 设置音量…
rail-volume-value-of = { $channel } 音量值

# --- v1.5.0 FL-style patterns ---
notice-in-place-locked = 只能编辑高亮的范围。按 Esc 结束原位编辑
notice-pick-a-pattern = 请先在浏览器的样式列表中选择一个样式
notice-clips-paste-base = 片段位于 Base 层。切换到 Base 再粘贴
canvas-from-pattern = 来自样式“{ $pattern }”
clips-do-toggle = 加入或移出选择
clips-do-clone = 复制到那里
clips-do-stamp = 放置当前样式
clips-do-paint = 用当前样式绘制
clips-do-box = 选择片段
clips-copied = hitsounds-rs：已复制 { $count } 个片段
clips-active-pattern = 当前样式：{ $pattern }
clips-active-pattern-hint = 在片段条上单击或绘制时放置的样式
clips-in-place-banner = 正在编辑“{ $pattern }”（{ $count } 个片段使用）
clips-in-place-grid = 步进网格
clips-in-place-done = 完成（{ $key }）
clips-edit-in-place = 原位编辑
clips-paste-here = 在此粘贴片段
pattern-switch = 样式
pattern-loop = 循环
pattern-stop-loop = 停止
pattern-loop-hint = 以播放头处的速度循环播放样式。按空格停止
pattern-in-place-hint = 在时间线轨道上编辑此样式的一个片段
pattern-double = ×2
pattern-double-hint = 长度加倍；步进在新的后半段重复
pattern-clear = 清空
pattern-clear-hint = 移除所有步进
pattern-mute = 静音 { $channel }
pattern-solo = 独奏 { $channel }
browser-tab-samples = 采样
browser-tab-patterns = 样式
browser-tab-samples-hint = 采样库
browser-tab-patterns-hint = 项目的样式
browser-new-pattern = 新建样式
browser-patterns-base-only = 样式放置在 Base 层。
browser-no-patterns = 还没有样式。
browser-loop = 循环 { $pattern }
browser-stop-loop = 停止循环 { $pattern }
browser-rename-pattern = 重命名
browser-duplicate-pattern = 复制样式
keys-action-duplicate-clip = 复制选中的片段
palette-duplicate-clip = 复制选中的片段
palette-loop-pattern = 循环当前样式
palette-stop-pattern-loop = 停止样式循环
menu-duplicate-clip = 复制片段
help-sheet-stamp-pattern = 放置当前样式
help-sheet-click-or-paint-the-clips-strip = 单击或绘制片段条
help-sheet-clone-clip = 复制一个片段
help-sheet-duplicate-clip = 紧接着复制片段
help-sheet-trim-clip = 修剪片段开头
help-sheet-drag-its-left-edge = 拖动其左边缘

menu-delete-clips = 删除选中的片段
menu-copy-clips = 复制选中的片段
menu-cut-clips = 剪切选中的片段
help-sheet-volume-entry = 点击推子下方的 % 或右键点击通道旋钮
help-sheet-fine-volume = { $shift }+拖动微调 · { $shift }+滚轮大幅调整
help-sheet-expand-wave = 点击角落的箭头
help-sheet-gain = 拖动或输入 10–400%
help-sheet-trim-speed = 展开后可设置时间、速度和保持音高
help-sheet-pattern-picker = 选择样式
help-sheet-picker-location = 浏览器 › 样式，或片段下拉菜单
help-sheet-clip-select = { $ctrl }+点击切换选中状态，或用选择工具框选
help-sheet-clip-clipboard = 在 Base 上复制 / 剪切 / 粘贴片段
help-sheet-in-place = 右键点击片段后编辑高亮区域，按 Esc 完成

## Hitsound templates (D-216)

browser-tab-templates = 模板
browser-tab-templates-hint = 可在任何项目中重复使用的通道配置
template-starter-kit = 入门鼓组
template-built-in = 内置
template-none = 还没有保存的模板。
template-help = 双击模板即可添加其通道。
template-search = 搜索模板
template-no-match = 没有匹配的模板。
template-channels = { $count } 个通道
template-samples = { $count } 个采样
template-save-setup = 保存当前配置
template-save-as = 将当前配置保存为模板
template-save-disabled-import = 请先完成或取消导入
template-save-disabled-empty = 请先添加一个采样通道
template-save-disabled-instruments = 模板仅保存采样通道
template-open-folder = 打开模板文件夹
template-rescan = 重新扫描模板
template-expand = 显示 { $template } 的通道
template-collapse = 隐藏 { $template } 的通道
template-add = 添加到项目
template-add-hint = 将其通道添加到现有通道下方，可一步撤销
template-add-layout = 添加但不含采样
template-without-samples = 不含采样
template-add-layout-hint = 仅添加通道与分组，使用皮肤采样
# One channel of an open template, from its own menu.
template-add-channel = 将通道添加到项目
template-add-channel-layout = 添加但不含采样
# What dragging a template or its channel does, then what letting go of it does.
template-do-drop = 拖放到时间轴上
template-drop = 松开以将这些通道添加到现有通道下方
template-drop-channel = 松开以将此通道添加到现有通道下方
template-update = 用当前配置更新…
template-update-ask = 要用当前项目的 { $new } 个通道替换 { $template }（{ $old }）吗？
template-update-yes = 替换
template-delete = 删除…
template-delete-ask = 要删除 { $template } 及其采样吗？
template-delete-yes = 删除
template-default-hitnormal-hint = 当项目使用默认 hitnormal 时，含采样添加会应用此项
template-fallback-hint = 当项目尚未设置回退通道时应用
template-slider-sounds-hint = 当项目使用默认滑条音效时，含采样添加会应用此项
template-from = 从模板添加
template-use = 使用模板
rail-save-group-template = 将分组保存为模板
palette-add-template = 添加模板：{ $template }
palette-save-template = 将配置保存为模板
palette-rescan-templates = 重新扫描模板
busy-adding-template = 正在添加模板
busy-saving-template = 正在保存模板
busy-updating-templates = 正在更新模板
worker-no-templates-folder = 此电脑没有可存放模板的应用数据文件夹。
worker-template-added = 已添加 { $template }（{ $count } 个通道）
worker-template-added-layout = 已添加 { $template }（{ $count } 个通道，不含采样）
worker-template-channel-added = 已从 { $template } 添加 { $channel }
worker-template-channel-added-layout = 已从 { $template } 添加 { $channel }（不含采样）
worker-template-channel-gone = 该通道已不在模板中。
worker-template-hitnormal = 已设置默认 hitnormal
worker-template-fallback = 已设置回退通道
worker-template-sliders = 已设置滑条音效
worker-template-saved = 已保存 { $template }
worker-template-updated = 已更新 { $template }
worker-template-left-out = 未包含 { $count } 个乐器通道
worker-template-deleted = 已删除 { $template }
worker-templates-found = 已保存的模板：{ $count } 个
worker-templates-skipped = 已跳过 { $count } 个无法读取的模板（{ $names }）
help-sheet-template-save = 浏览器 › 模板，或编辑菜单
help-sheet-template-add = 双击，或拖到时间轴上
help-sheet-template-add-channel = 只添加模板中的一个通道
help-sheet-template-open-and-add = 展开模板，然后双击或拖动通道
help-sheet-template-hear = 试听模板中的通道
help-sheet-template-open-and-click = 展开模板并点击通道
help-sheet-template-change = 重命名、更新或删除模板
