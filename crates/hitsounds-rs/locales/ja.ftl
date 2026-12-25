# hitsounds-rs インターフェーステキスト: 日本語 (D-150, D-151)
#
# 用語集 (Glossary - D-153):
# - Base layer = ベースレイヤー
# - Difficulty layer = 難易度レイヤー
# - Mapset = マップセット
# - Channel = チャンネル / Sample channel = サンプルチャンネル / Instrument channel = インストゥルメントチャンネル
# - Channel rack = チャンネルラック
# - Step pad / Step = ステップパッド / ステップ
# - Sample set = サンプルセット (Normal / Soft / Drum)
# - Hitsound = ヒットサウンド / Slot = スロット
# - Hit volume = ヒット音量
# - Drum stem = ドラムステム / Drum separation = ドラム分離
# - Keysounds = キーサウンド / Keysound kit = キーサウンドキット
# - Piano roll = ピアノロール
# - Bookmark = ブックマーク
# - Kiai = Kiai / Greenline = グリーンライン / Redline = レッドライン
# - Fallback = フォールバック / Orphaned = 孤立ヒット / Override = オーバーライド
# - Playhead = 再生ヘッド / Snap = スナップ / Moment = モーメント
# - Browser = ブラウザー / Mixer = ミキサー / Channel settings = チャンネル設定 / Difficulty review = 難易度レビュー

## Language picker, pinned above the App settings tabs (D-150)

language-label = 言語
language-hint = インターフェースの表示言語です。各言語はその言語自身の名前で表示されるため、いつでも自分の言語を見つけられます。
language-system-default = システム設定 ({ $language })

## Title bar: window buttons and the File, Edit, View, Tools and Help menus (D-61)

menu-close = 閉じる
menu-restore = 元に戻す
menu-maximize = 最大化
menu-minimize = 最小化
menu-file = ファイル
menu-new-project-from-mapset = マップセットから新規プロジェクト…
menu-new-project-from-a-hitsounded = ヒットサウンド付き難易度から新規プロジェクト…
menu-new-pattern = 新しいパターン…
menu-open-project = プロジェクトを開く…
menu-open-recent = 最近開いたプロジェクト
menu-the-project-file-could-not = プロジェクトファイルが見つかりませんでした
menu-save-project = プロジェクトを保存
menu-close-project = プロジェクトを閉じる
menu-back-to-the-editor = エディターに戻る
menu-export = エクスポート…
menu-import-midi = MIDI をインポート…
menu-import-hitsounds-from-a-difficulty = 難易度からヒットサウンドをインポート…
menu-reload-midi = MIDI を再読み込み
menu-linked-midi = リンク済み MIDI
menu-reload = 再読み込み
menu-edit-link-settings = リンク設定を編集…
menu-edit-volume-curve = 選択中のチャンネルの音量カーブを編集
menu-unlink = リンクを解除
menu-project-settings = プロジェクト設定…
menu-change-mapset = マップセットを変更…
menu-app-settings = アプリ設定…
menu-exit = 終了
menu-edit = 編集
menu-undo = 元に戻す
menu-redo = やり直し
menu-select-all-hits = すべてのヒットを選択
menu-deselect = 選択を解除
menu-delete-selected-hits = 選択したヒットを削除
menu-cut-selected-hits = 選択したヒットを切り取り
menu-copy-selected-hits = 選択したヒットをコピー
menu-paste-at-the-playhead = 再生ヘッドの位置に貼り付け
menu-place-hit-at-the-playhead = 再生ヘッドの位置にヒットを配置
menu-group-selected-notes-into-moments = 選択したノートをモーメントにグループ化
menu-add-channel = チャンネルを追加
menu-rename-selected-channel = 選択中のチャンネル名を変更
menu-view = 表示
menu-zoom-in = 拡大
menu-zoom-out = 縮小
menu-zoom-in-gesture = { $alt }+ホイール上
menu-zoom-out-gesture = { $alt }+ホイール下
menu-fit-the-whole-song = 曲全体を表示
menu-follow-the-playhead = 再生ヘッドを追従
menu-keep-the-playhead-in-place = 再生ヘッドを固定
menu-show-the-waveform = 波形を表示
menu-show-clips-strip = クリップ欄を表示
menu-layer = レイヤー
menu-base-all-difficulties = ベース (すべての難易度)
menu-interface-scale = インターフェース倍率
menu-larger = 拡大
menu-smaller = 縮小
menu-command-palette = コマンドパレット…
menu-tools = ツール
menu-snap = スナップ
menu-listen-to = 再生ソース
menu-song = 楽曲
menu-drum-stem = ドラムステム
menu-no-stem-yet-separate-or = ステムがありません。「ツール」から分離またはインポートしてください
menu-mute-music = 音楽をミュート
menu-mute-all-channels = 全チャンネルをミュート
menu-next-issue = 次の問題
menu-previous-issue = 前の問題
menu-previous-bookmark = 前のブックマーク
menu-next-bookmark = 次のブックマーク
menu-go-to-the-start = 先頭へ移動
menu-refresh-from-the-mapset = マップセットから再読み込み
menu-cancel-drum-separation = ドラム分離をキャンセル
menu-separate-drum-stem-from-the = 楽曲からドラムステムを分離
menu-import-drum-stem = ドラムステムをインポート…
menu-help = ヘルプ
menu-gestures-and-shortcuts = 操作とショートカット
menu-about-hitsounds-rs = hitsounds-rs について
menu-warnings = 警告  { $count }
menu-make-pattern = 選択からパターンを作成
menu-collapse-all-groups = すべてのグループを折りたたむ
menu-expand-all-groups = すべてのグループを展開
menu-reset-all-row-heights = すべての行の高さをリセット

## Status bar (D-57)

status-unsaved-changes = 未保存の変更
status-saved = 保存済み
status-no-project-open = プロジェクト未選択
status-show-the-warnings = 警告を表示
status-warnings = 警告 { $count } 件
status-snap = スナップ 1/{ $divisor }
status-selected = { $count } 件選択

## Home page: hero, Get set up (D-161) and Recent projects

home-a-hitsound-workspace-for-osu = osu!stable 向けヒットサウンド制作ワークスペース
home-new-project-from-mapset = マップセットから新規プロジェクト
home-set-skin-folder = スキンフォルダーを設定
home-open-project = プロジェクトを開く…
home-open-project-json = project.json を開く
home-start-from-hitsounds = ヒットサウンドから開始…
home-start-a-project-from-a = ヒットサウンド付きの難易度 (standard、catch、または mania レイヤー難易度) からプロジェクトを開始します。合成済みサンプルは音ごとにチャンネルへ分解されます
home-base-layer = ベースレイヤー
home-difficulty-layer = 難易度レイヤー
home-ready = 準備完了
home-setup-ready = セットアップ · 準備完了
home-collapse = 折りたたむ
home-configure = 設定
home-get-set-up = 初期設定
home-choose-your-samples-then-open = サンプルを設定してから、プロジェクトを開くか作成してください
home-required = 必須
home-skin-samples = スキンサンプル
home-default-samples-configured = デフォルトサンプルを設定済み
home-for-default-hitsounds-in-preview = プレビューとエクスポートで使うデフォルトのヒットサウンド用
home-choose-folder = フォルダーを選択…
home-osu-songs-folder = osu! Songs フォルダー
home-mapsets-can-be-picked-by = マップセットを名前で選択可能
home-pick-mapsets-by-name-instead = フォルダーを参照せず、マップセットを名前で選択できます
home-optional-extras = オプション機能
home-sample-library = サンプルライブラリー
home-library-folders-configured = ライブラリーフォルダーを設定済み
home-optional-folders-for-your-own = 自作サンプルを置いておく任意フォルダー
home-add-folder = フォルダーを追加…
home-drum-separation = ドラム分離
home-drums-model-configured = ドラムモデルを設定済み
home-the-model-script-made-a = モデル作成スクリプトでモデルが生成されました
home-separate-drum-stems-in-the = アプリ内でドラムステムを分離します
home-use-model = モデルを使用
home-make-model = モデルを作成…
home-keysounds = キーサウンド
home-kits-in-your-library-and = ライブラリーのキットと SoundFont を追加済み
home-keysound-kits-found-in-your = ライブラリー内にキーサウンドキットを検出
home-soundfonts-added-for-instrument-channels = インストゥルメントチャンネル用の SoundFont を追加済み
home-kits-or-a-soundfont-for = 楽器チャンネルや MIDI 用のキットまたは SoundFont
home-add-soundfont = SoundFont を追加…
home-recent-projects = 最近のプロジェクト
home-projects-you-open-will-appear = 開いたプロジェクトがここに表示されます。
home-pick-up-where-you-left = 前回の続きから再開
home-open-a-project-json-to = project.json を開いて始めましょう。
home-open-a-saved-session = 保存済みのセッションを開く
home-project-file-is-missing = プロジェクトファイルが見つかりません
home-remove-from-recent-projects = 最近のプロジェクトから削除
home-project-file-missing = プロジェクトファイル不明
home-extras-set-up = オプション機能 { $done }/{ $total } 設定済み

## Dialogs: shared titles and buttons, Warnings and Save your changes?

dialog-app-settings = アプリ設定
dialog-project-settings = プロジェクト設定
dialog-gestures-and-shortcuts = 操作とショートカット
dialog-about-hitsounds-rs = hitsounds-rs について
dialog-warnings = 警告
dialog-save-your-changes = 変更を保存しますか？
dialog-command-palette = コマンドパレット
dialog-choose-a-mapset = マップセットを選択
dialog-close-dialog-esc = ダイアログを閉じる (Esc)
dialog-settings-are-loading = 設定を読み込んでいます。
dialog-open-a-project-to-change = プロジェクトを開くと設定を変更できます。
dialog-this-project = このプロジェクト
dialog-save-and-continue = 保存して続行
dialog-discard-changes = 変更を破棄
dialog-cancel = キャンセル
dialog-add-whole-drive = ドライブ全体を追加しますか？
dialog-add-home-folder = ホームフォルダー全体を追加しますか？
dialog-whole-drive-scan = スキャンするとシステムサウンドを含むドライブ上のすべてのオーディオファイルが一覧に入り、数分かかることがあります。スキャンはブラウザーのその行から停止できます。
dialog-home-folder-scan = スキャンするとホームフォルダー内のすべてのオーディオファイルが一覧に入り、数分かかることがあります。スキャンはブラウザーのその行から停止できます。
dialog-add-anyway = 追加する
dialog-save-before-leaving = 閉じる前に「{ $project }」への変更を保存しますか？
dialog-close-esc = 閉じる (Esc)

## Project settings: mapset, drum stem (D-70), fallback, lone additions, slider sounds

project-these-settings-are-saved-in = これらの設定はこのプロジェクトのみに保存されます。
project-project-file = プロジェクトファイル
project-mapset = マップセット
project-the-osu-beatmap-folder-hitsounds = osu! のビートマップフォルダーです。ディスク上で難易度が変更されると hitsounds-rs が自動で再読み込みします。
project-change-mapset = マップセットを変更…
project-point-this-project-at-another = 作業用コピーから本番のマップセットへ切り替える場合など、参照先フォルダーを変更します。チャンネルとヒットは保持され、元に戻すで復帰できます。
project-refresh-now = 今すぐ再読み込み
project-drum-stem = ドラムステム
project-none = なし
project-plays-on-every-object-that = どのヒットも配置されていないすべてのオブジェクトで鳴ります。難易度ごとに難易度パネルで個別設定できます。
project-slider-sounds = スライダーサウンド
project-applies-wherever-a-slider-plays = カスタムインデックスで再生されるスライダーに適用されます (インデックス 0 のスライダーはスキンの音を維持します)。難易度レビューのカスタムスライダーティックはこちらより優先されます。
project-slider-slide = スライダースライド
project-slider-whistle = スライダーホイッスル
project-slider-tick = スライダーティック
project-per-sample-set-normal-soft = サンプルセット別 (Normal / Soft / Drum)
project-normal = Normal
project-soft = Soft
project-drum = Drum
project-same-as-all = 全体と同じ
project-skin-default = スキン既定
project-silent-blank = 無音 (ブランク)
project-custom-file = カスタムファイル
project-play-sample = サンプルを再生
project-choose = 選択…
project-reset-to-same-as-all = 「全体と同じ」にリセット
project-clear-to-skin-default = 「スキン既定」に戻す
project-separated-in-hitsounds-rs = hitsounds-rs で分離済み
project-imported-file = インポート済みファイル
project-this-stem-no-longer-matches = このステムは現在の楽曲と一致していません。再度分離してください。
project-this-stem-could-not-be = このステムを読み込めませんでした
project-no-drum-stem-yet = ドラムステムがありません
project-a-drum-only-track-with = 楽曲と同じ長さ・オフセットのドラム専用トラックです。エディターで T キーを押すと楽曲の代わりに聴けます。「分離」はこの PC 上で HT-Demucs ドラムモデルを実行し、曲の長さの約半分ほどで完了します (処理中も編集を続けられます)。「インポート」は外部サイトなどで作成したステムを読み込みます。
project-separating = 分離中…
project-separate-again = 再度分離
project-separate-from-song = 楽曲から分離
project-onnx-runtime-onnxruntime-dll-is = { $os ->
    [windows] hitsounds-rs と同じ場所に ONNX Runtime (onnxruntime.dll) が見つかりません。分離機能を使うには再インストールしてください。
    [macos] hitsounds-rs 内に ONNX Runtime (libonnxruntime.dylib) が見つかりません。分離機能を使うには再インストールしてください。
   *[other] hitsounds-rs と同じ場所に ONNX Runtime (libonnxruntime.so) が見つかりません。分離機能を使うには再インストールしてください。
}
project-choose-the-drums-model-in = 先にアプリ設定でドラムモデルを選択してください
project-replace-with-file = ファイルで置換…
project-import-file = ファイルをインポート…
project-remove = 削除
project-separation-needs-the-drums-model = 分離にはドラムモデルが必要です。
project-set-it-up-in-app = アプリ設定でセットアップ
project-per-sample-set-overridden = サンプルセット別 ({ $count } 件上書き)

## App settings (D-161): Setup & Libraries, Editor & Audio, Shortcuts, Updates

settings-these-settings-apply-to-every = これらの設定はこの PC 上のすべてのプロジェクトに適用されます。
settings-setup-libraries = 設定・ライブラリー
settings-skin-songs-and-projects-folders = スキン・Songs・プロジェクトフォルダー、サンプルフォルダー、SoundFont、ドラムモデル
settings-editor-audio = エディター・音声
settings-playback-hit-volume-lane-interface = 再生、ヒット音量レーン、インターフェース倍率、アニメーション
settings-shortcuts = ショートカット
settings-search-and-change-every-keyboard = すべてのキーボードショートカットを検索・変更
settings-updates = アップデート
settings-check-for-and-install-updates = アップデートの確認とインストール
settings-skin-sample-folder = スキンサンプルフォルダー
settings-the-folder-with-osu-s = osu! のデフォルトヒットサウンド (normal-hitnormal.wav など) が入っているフォルダーです。独自サンプルを持たないチャンネルは、エディターとエクスポートの両方でここから再生されます。
settings-this-folder-is-not-available = このフォルダーは利用できません
settings-change-folder = フォルダーを変更…
settings-choose-folder = フォルダーを選択…
settings-clear = クリア
settings-osu-songs-folder = osu! Songs フォルダー
settings-new-project-and-change-mapset = 「新規プロジェクト」や「マップセットを変更」で、osu! の選曲画面のようにマップセットを名前で一覧表示します。一覧は起動間で保持され、開くたびに変更を確認します。
settings-found-in-your-osu-install = osu! のインストール先から検出
settings-no-osu-install-was-found = { $os ->
    [macos] アプリケーションフォルダーに osu! アプリが見つかりませんでした
    [linux] Wine 上の osu! は自動検出されません。Wine プレフィックス内の Songs フォルダーを選択してください
   *[other] 通常の場所に osu! のインストールが見つかりませんでした
}
settings-use-the-osu-install = { $os ->
    [linux] クリア
   *[other] osu! のインストール先を使用
}
settings-forget-this-folder-and-use = { $os ->
    [linux] このフォルダーの設定を解除します
   *[other] この設定を解除し、検出できれば osu! の Songs フォルダーを使用します
}
settings-projects-folder = プロジェクトフォルダー
settings-new-projects-are-created-here = 新規プロジェクトをマップセット名でここに自動作成します。未設定の場合は作成時に保存先を毎回尋ねます。ランク審査前に未使用ファイルを消す必要があるため、プロジェクトはマップセット外に置きます。
settings-this-folder-is-not-available-2 = このフォルダーは利用できないため、新規プロジェクト作成時に保存先を尋ねます
settings-ask-each-time = 毎回確認する
settings-sample-folders = サンプルフォルダー
settings-folders-with-your-own-hitsound = 自作のヒットサウンドサンプルを入れたフォルダーです。ブラウザーに表示されます。
settings-remove-this-folder-from-the = このフォルダーをブラウザーから削除
settings-add-folder = フォルダーを追加…
settings-soundfonts = SoundFont
settings-soundfont-sf2-files-whose-presets = インストゥルメントチャンネルでプリセットを鳴らせる SoundFont (.sf2) ファイルです。ノートはキーと長さごとに一度だけプロジェクト内へレンダリングされます。
settings-remove-this-soundfont-from-the = この SoundFont を一覧から削除
settings-add-soundfont = SoundFont を追加…
settings-drum-separation-model = ドラム分離モデル
settings-the-ht-demucs-ft-drums = プロジェクト設定の「楽曲から分離」で使う ONNX 形式の HT-Demucs FT ドラムモデルです。Demucs の重みデータのライセンスが不明確なため hitsounds-rs には同梱できず、この PC 上で一度作成する必要があります。
settings-this-file-is-not-available = このファイルは利用できません
settings-onnx-runtime-onnxruntime-dll-is = { $os ->
    [windows] hitsounds-rs と同じ場所に ONNX Runtime (onnxruntime.dll) が見つからないため、分離機能を利用できません。
    [macos] hitsounds-rs 内に ONNX Runtime (libonnxruntime.dylib) が見つからないため、分離機能を利用できません。
   *[other] hitsounds-rs と同じ場所に ONNX Runtime (libonnxruntime.so) が見つからないため、分離機能を利用できません。
}
settings-make-drums-model-ps1-made = { $os ->
    [windows] make-drums-model.ps1 がモデルを作成しました:
   *[other] make-drums-model.sh がモデルを作成しました:
}
settings-use-this-model = このモデルを使用
settings-hitsounds-rs-loads-the-file = ドラムモデルであることを確認するため、一度だけファイルを読み込みます
settings-1-write-the-script-explorer = { $os ->
    [windows] 1. スクリプトを書き出します (エクスプローラーで開きます)。
    [macos] 1. スクリプトを書き出します (Finder で開きます)。
   *[other] 1. スクリプトを書き出します (ファイルマネージャーで開きます)。
}
settings-make-the-model-script = モデル作成スクリプトを出力…
settings-2-right-click-make-drums = { $os ->
    [windows] 2. make-drums-model.ps1 を右クリックし、「PowerShell で実行」を選択します。
   *[other] 2. そのフォルダーでターミナルを開き、./make-drums-model.sh を実行します。
}
settings-it-downloads-the-official-weights = 公式の重みデータ (80 MB) と変換用 Python ツール (約 1 GB) をダウンロードして変換し、完了後にツールを削除します。数分かかります。
settings-3-when-it-says-done = 3. 完了 (Done) と表示されると、ここに「このモデルを使用」が表示されます。
settings-already-have-the-onnx-file = すでに .onnx ファイルをお持ちの場合は、直接選択してください。
settings-change-model = モデルを変更…
settings-choose-model = モデルを選択…
settings-slowed-playback = 低速再生
settings-below-1-00-the-song = 1.00× 未満で再生するとき、音程を保ったまま遅くするため小さな音や低音も聴き取りやすくなります。オフにするとテープのように音程も下がりますが、アタックの鋭さが等速のまま保たれるためタイミングを判断しやすくなります。
settings-keep-the-songs-pitch-when = 低速再生時に楽曲の音程を保つ
settings-sample-set-merges = サンプルセットの統合
settings-when-channels-of-different-sample = 異なるサンプルセットのチャンネルが同じ種類の音を同時に鳴らすと、Mapping Tools と同様に上位チャンネルのセットが優先され、他方はそこへミックスされます。作成した通りの音になりますが、ビートマップのヒットサウンドを無効にしたプレイヤーには優先されたセットのスキン音だけが聞こえます。オンにすると難易度上で確認できます (統合されたチャンネル行とヒット下に琥珀色の印、難易度レビューに「セット統合」の問題を表示)。
settings-show-where-sample-sets-merge = サンプルセットが統合される箇所を表示
settings-hit-volume-lane = ヒット音量レーン
settings-adding-a-volume-point-takes = 誤クリックでカーブが変わらないよう、音量ポイントの追加には { $ctrl }+クリックが必要です。オンにすると通常クリックで追加できます (誤って追加した場合は { $undo } で元に戻せます)。
settings-add-volume-points-with-a = 通常クリックで音量ポイントを追加
settings-overview-lock-help = レーン下のバーをクリックまたはドラッグすると、再生ヘッドがその位置へ移動します。再生ヘッドを固定すると、バーで曲全体を見て回れます (表示だけが動き、再生ヘッドはそのままです)。
settings-overview-lock-playhead = 楽曲オーバービューで再生ヘッドを固定
settings-interface-scale = インターフェース倍率
settings-makes-text-and-controls-larger = システムの表示倍率に加えて、テキストやコントロールの大きさを調整します。拡大・縮小キー (既定では { $larger } と { $smaller }) で段階的に切り替えられます。
settings-the-window-would-not-fit = この倍率ではウィンドウが画面に収まりません
settings-motion = モーション
settings-reduce-motion = 視覚効果を減らす
settings-follow-the-windows-setting = システムの設定に従う
settings-following-the-windows-animation-setting = システムのアニメーション設定に従っています。
settings-keyboard-shortcuts = キーボードショートカット
settings-search-shortcuts = ショートカットを検索
settings-clear-the-search = 検索をクリア
settings-click-change-and-press-the = 「変更」をクリックして新しいキーを押してください ({ $ctrl }・{ $shift }・{ $alt } の併用可)。他の操作に割り当て済みのキーは新しい操作へ移動します。Esc、{ $copy }、{ $cut }、{ $paste } は変更できません。
settings-no-shortcut-matches-that-search = 一致するショートカットはありません。
settings-reset-every-shortcut = すべてのショートカットをリセット
settings-press-a-key-esc-cancels = キーを入力 (Esc でキャンセル)
settings-no-key = 未割り当て
settings-or = または
settings-change = 変更
settings-remove-the-key = キーを解除
settings-back-to-no-key-as = 初期状態 (未割り当て) に戻す
settings-hitsounds-rs-asks-github-releases = 起動時に GitHub Releases で新しいバージョンを確認し、バックグラウンドでダウンロードして終了時にインストールします。それ以外の情報は送信されません。
settings-check-for-updates-when-hitsounds = hitsounds-rs の起動時にアップデートを確認
settings-restart-to-update = 再起動してアップデート
settings-whats-new = 更新内容
settings-check-now = 今すぐ確認
settings-close-hitsounds-rs-asking-to = hitsounds-rs を終了し (未保存の変更があれば確認)、アップデートをインストールして再起動します
settings-presets = プリセット { $count } 件
settings-key-reserved = { $key } は使用できません。{ $reason }
settings-key-moved = { $key } を「{ $action }」から移動しました (移動元は未割り当てになりました)。
settings-back-to-default = 既定に戻す: { $keys }
settings-version = バージョン { $version }

## Help (F1): How it works (D-161)

help-shortcuts-gestures = ショートカットと操作
help-every-key-and-mouse-gesture = 現在の割り当てを含むすべてのキーとマウス操作
help-how-it-works = 仕組み
help-the-four-ideas-behind-a = ヒットサウンドプロジェクトを支える 4 つの考え方
help-base-vs-difficulty-layers = ベースレイヤーと難易度レイヤー
help-3-4-osu-slots-priority = 3×4 の osu! スロットと優先度
help-osu-has-twelve-sounds-three = osu! には 12 種類の音があります。行が 3 つのサンプルセット (Normal、Soft、Drum)、列が 4 つの音種 (Normal、Whistle、Finish、Clap) です。同時に鳴らす音は別の列に割り当ててください。複数のチャンネルが同じスロットを共有する場合、ラックの上にあるチャンネルが優先されます。行をドラッグして優先度を変更できます。
help-three-volume-controls = 3 つの音量コントロール
help-channel-volume-sets-the-balance = チャンネル音量はチャンネル間のバランスを決め、エクスポートに反映されます。ヒット音量レーンは時間経過に伴う音量を形作り、グリーンライン音量としてエクスポートされます。ミキサーの「リスニング」音量は編集中の聞こえ方だけを変え、エクスポートには一切影響しません。
help-safe-export-backups = 安全なエクスポートとバックアップ
help-direct-export-backs-up-every = 直接エクスポートでは、変更するすべての .osu ファイルとサンプルファイルを事前にバックアップし、「エクスポート › バックアップ」から復元できます。ヒットサウンド専用コピーはマップセットに一切触れません。
help-open-the-hitsounds-rs-wiki = hitsounds-rs Wiki を開く
help-layers-body = ベースレイヤーでアレンジを一度組めば、すべての難易度がそこから始まります。難易度タブに切り替えて問題を確認し、その譜面だけの調整を行えます。
help-layers-body-keys = ベースレイヤーでアレンジを一度組めば、すべての難易度がそこから始まります。難易度タブに切り替えて問題を確認 ({ $next } / { $previous } で移動) し、その譜面だけの調整を行えます。

## Help (F1): Shortcuts & gestures sheet (D-92)

help-sheet-placing-hits = ヒットの配置
help-sheet-place-a-hit = ヒットを配置
help-sheet-click-a-step = ステップをクリック
help-sheet-delete-a-hit = ヒットを削除
help-sheet-right-click-it = ヒットを右クリック
help-sheet-move-hits = ヒットを移動
help-sheet-drag-across-time-or-channels = 時間方向または別チャンネルへドラッグ
help-sheet-select-hits = ヒットを選択
help-sheet-drag-a-box = 範囲をドラッグ
help-sheet-add-to-the-selection = 選択に追加
help-sheet-place-at-the-playhead = 再生ヘッドに配置
help-sheet-place-pattern = パターンを配置
help-sheet-delete-the-selection = 選択範囲を削除
help-sheet-select-all = すべて選択
help-sheet-clear-the-selection = 選択を解除
help-sheet-copy-cut-the-selection = 選択範囲をコピー / 切り取り
help-sheet-paste-at-the-playhead = 再生ヘッドに貼り付け
help-sheet-tools = ツール
help-sheet-select-box-select-only = 選択: 範囲選択のみ
help-sheet-select-then-right-click = 選択してレーンの空き部分を右クリック
help-sheet-draw-place-and-move = 描画: 配置と移動
help-sheet-paint-drag-to-fill-every = ペイント: ドラッグで各スナップを連続配置
help-sheet-delete-click-or-drag-over = 削除: クリックまたはドラッグで削除
help-sheet-listening = 再生・ナビゲーション
help-sheet-play-pause = 再生 / 一時停止
help-sheet-go-to-the-start = 先頭へ移動
help-sheet-step-one-snap = 1 スナップ戻る / 進む（再生中は 1 拍）
help-sheet-previous-next-bookmark = 前 / 次のブックマーク
help-sheet-bookmark-keys-on-another-keyboard = 別のキーボード配列でのブックマークキー
help-sheet-rebind-in-app-settings-shortcuts = 「アプリ設定 › ショートカット」で再設定
help-sheet-song-or-drum-stem = 楽曲 / ドラムステムを切り替え
help-sheet-seek = シーク
help-sheet-click-the-ruler-or-waveform = ルーラーまたは波形をクリック
help-sheet-step-by-snap-four-steps = 1 スナップ / 4 スナップずつ移動
help-sheet-step-four-snaps = 4 スナップ戻る / 進む
help-sheet-wheel-shift-wheel = ホイール / { $shift }+ホイール
help-sheet-ctrl-click = { $ctrl }+クリック
help-sheet-alt-wheel = { $alt }+ホイール
help-sheet-ctrl-wheel = { $ctrl }+ホイール
help-sheet-zoom-at-the-pointer = ポインター位置を中心に拡大縮小
help-sheet-change-the-snap-divisor = スナップ分割数を変更
help-sheet-channels = チャンネル
help-sheet-mute-solo = ミュート / ソロ
help-sheet-click-right-click-the-light = ランプをクリック / 右クリック
help-sheet-volume = 音量
help-sheet-volume-steps = 音量の調整幅
help-sheet-drag-the-knob = ノブをドラッグ
help-sheet-nudge-a-mixer-level = ミキサーのレベルを微調整
help-sheet-wheel-over-a-fader = フェーダー上でホイール / { $shift }+ホイール
help-sheet-rename = 名前を変更
help-sheet-double-click-the-name = 名前をダブルクリック
help-sheet-double-click-its-bottom-edge = 行の下端をダブルクリック
help-sheet-double-click-its-clip = そのクリップをダブルクリック
help-sheet-change-priority = 優先度を変更
help-sheet-drag-the-row-handle = 行のハンドルをドラッグ
help-sheet-channel-menu = チャンネルメニュー
help-sheet-right-click-the-name = 名前を右クリック
help-sheet-scroll-channels = チャンネルをスクロール
help-sheet-wheel-over-the-rack = ラック上でホイール
help-sheet-hit-volume = ヒット音量
help-sheet-add-a-point = ポイントを追加
help-sheet-move-a-point = ポイントを移動
help-sheet-move-clip = クリップを移動／伸縮
help-sheet-drag-it = ドラッグ
help-sheet-drag-its-bottom-edge = ラックで行の下端をドラッグ
help-sheet-drag-it-onto-the-header = グループの見出しへドラッグ
help-sheet-drag-it-or-its-end = ドラッグ／右端をドラッグ
help-sheet-switch-ramp-and-step = ランプとステップを切り替え
help-sheet-click-a-point = ポイントをクリック
help-sheet-click-its-header = 見出しをクリック
help-sheet-delete-a-point = ポイントを削除
help-sheet-difficulties = 難易度
help-sheet-next-previous-issue = 次 / 前の問題
help-sheet-add-a-hit-on-an = オブジェクトにヒットを追加
help-sheet-right-click-the-objects-lane = オブジェクトレーンを右クリック
help-sheet-right-click-the-header = 見出しを右クリック
help-sheet-right-click-the-clips-strip = クリップ欄を右クリック
help-sheet-mute-or-replace-a-channel = チャンネルをミュートまたは置換
help-sheet-right-click-its-name = チャンネル名を右クリック
help-sheet-panels-and-files = パネルとファイル
help-sheet-channel-settings = チャンネル設定
help-sheet-channel-settings-volume-curve = チャンネル設定 › 音量カーブ
help-sheet-difficulty-review = 難易度レビュー
help-sheet-browser = ブラウザー
help-sheet-mixer = ミキサー
help-sheet-piano-roll = ピアノロール
help-sheet-show-or-hide-the-waveform = 波形の表示 / 非表示
help-sheet-export = エクスポート
help-sheet-command-palette = コマンドパレット
help-sheet-new-open-project = 新規 / プロジェクトを開く
help-sheet-new-group = チャンネルを新しいグループに入れる
help-sheet-new-pattern = 空のパターンを作成
help-sheet-save-close-project = 保存 / プロジェクトを閉じる
help-sheet-undo-redo = 元に戻す / やり直し
help-sheet-app-settings = アプリ設定
help-sheet-interface-scale-larger-smaller = インターフェース倍率を拡大 / 縮小
help-sheet-interface-scale-100 = インターフェース倍率を 100% に戻す
help-sheet-this-sheet = この一覧
help-sheet-no-key = 未割り当て
help-sheet-change-any-key-in-app = キー割り当ては「アプリ設定 › ショートカット」からいつでも変更できます。
help-sheet-resize-a-row = 行の高さを変える
help-sheet-reset-a-row = 行の高さをリセット
help-sheet-groups = グループ
help-sheet-collapse-expand-group = グループを折りたたむ／展開
help-sheet-join-group = チャンネルをグループに移す
help-sheet-group-menu = 名前の変更・グループ解除
help-sheet-patterns = パターン
help-sheet-make-pattern = ヒットからパターンを作成
help-sheet-in-the-edit-menu = 編集メニューかコマンドパレット
help-sheet-edit-pattern = パターンを編集
help-sheet-volume-curve = チャンネルの音量カーブ

## About and its encore (D-56)

about-introducing-hitsounds-rs = 新登場、hitsounds-rs
about-engineered-for-an-audience-of = たった 1 人の観客のために、極限まで設計。
about-standing-ovation-from-100-of = 観客 100% によるスタンディングオベーション
about-version = バージョン { $version }  ·  市場規模 1 名

## Drum separation card (D-72) and toast buttons

toast-cancelling-separation = 分離をキャンセル中…
toast-separating-drums = ドラムを分離中
toast-stop-the-separation-after-the = 現在のセグメント終了後に分離を停止します
toast-dismiss-message = メッセージを閉じる
toast-restart-now = 今すぐ再起動
toast-whats-new = 更新内容
toast-later = 後で
toast-reload = 再読み込み
toast-apply-what-changed-in-the = ファイルの変更点のみを適用します。アプリ内で編集した内容はそのまま維持されます
toast-review = 確認
toast-open-the-import-tab-with = リンク設定のままインポートタブを開き、変更点をゴースト表示で確認します
toast-restore = 復元
toast-open-the-project-with-the = 変更が残った状態でプロジェクトを開きます。保存するまで未保存のままです
toast-discard = 破棄
toast-throw-the-unsaved-changes-away = 未保存の変更を破棄し、前回の保存状態に戻します
toast-separate-drum-stem = ドラムステムを分離
toast-run-drum-separation-on-the = 今すぐ楽曲のドラム分離を実行します (プロジェクト設定にも同じボタンがあります)
toast-not-now = 後にする

## Keyboard shortcuts (D-92): action names in menus, the palette and App settings

keys-action-play-pause = 再生 / 一時停止
keys-action-go-to-start = 先頭へ移動
keys-action-toggle-monitor = 楽曲とドラムステムを切り替え
keys-action-previous-bookmark = 前のブックマーク
keys-action-next-bookmark = 次のブックマーク
keys-action-seek-back = 1 スナップ戻る
keys-action-seek-forward = 1 スナップ進む
keys-action-seek-back-far = 4 スナップ戻る
keys-action-seek-forward-far = 4 スナップ進む
keys-action-tool-select = 選択ツール
keys-action-tool-draw = 描画ツール
keys-action-tool-paint = ペイントツール
keys-action-tool-delete = 削除ツール
keys-action-place-hit = 再生ヘッドにヒットを配置
keys-action-select-all = すべてのヒットを選択
keys-action-delete-selection = 選択したヒットを削除
keys-action-undo = 元に戻す
keys-action-redo = やり直し
keys-action-next-issue = 次の問題
keys-action-previous-issue = 前の問題
keys-action-panel-channel = チャンネル設定
keys-action-panel-review = 難易度レビュー
keys-action-panel-browser = ブラウザー
keys-action-panel-mixer = ミキサー
keys-action-panel-piano = ピアノロール
keys-action-group-notes = 選択したノートをモーメントにグループ化
keys-action-note-up = 選択したノートを半音上げる
keys-action-note-down = 選択したノートを半音下げる
keys-action-octave-up = 選択したノートを 1 オクターブ上げる
keys-action-octave-down = 選択したノートを 1 オクターブ下げる
keys-action-toggle-waveform = 波形の表示 / 非表示
keys-action-new-project = 新規プロジェクト
keys-action-open-project = プロジェクトを開く
keys-action-save = プロジェクトを保存
keys-action-close-project = プロジェクトを閉じる
keys-action-export = 確認とエクスポート
keys-action-palette = コマンドパレット
keys-action-settings = アプリ設定
keys-action-help = 操作とショートカット
keys-action-scale-up = インターフェースを拡大
keys-action-scale-down = インターフェースを縮小
keys-action-scale-reset = インターフェース倍率を既定に戻す

keys-group-playback = 再生
keys-group-tools = ツール
keys-group-editing = 編集
keys-group-piano-roll = ピアノロール
keys-group-view = 表示
keys-group-app = アプリ

keys-reserved-clipboard = { $copy }、{ $cut }、{ $paste } はコピー・切り取り・貼り付けに固定されています。
keys-reserved-escape = Esc は常にキャンセルと閉じるに固定されています。
keys-reserved-tab = Tab はコントロール間の移動に使われます。
keys-reserved-encore = そのキーは予約済みです。
keys-reserved-macos = このショートカットは macOS で予約されています。

## Command palette, Ctrl+K (D-59). English searches find every command (D-153).

palette-search-hint = コマンドを入力
palette-no-match = 一致するコマンドがありません。
palette-language = 言語: { $language }
palette-scale-larger = インターフェース倍率: 拡大 ({ $scale })
palette-scale-smaller = インターフェース倍率: 縮小 ({ $scale })
palette-play = 再生
palette-pause = 一時停止
palette-mute-channels = 全チャンネルをミュート
palette-unmute-channels = 全チャンネルのミュートを解除
palette-mute-music = 音楽をミュート
palette-unmute-music = 音楽のミュートを解除
palette-listen-stem = ドラムステムを聴く
palette-listen-song = 楽曲を聴く
palette-edit-difficulty = 難易度を編集: { $difficulty }
palette-go-to-channel = チャンネルへ移動: { $channel }
palette-tool = ツール: { $tool }
palette-toggle-panel = 表示 / 非表示: { $panel }
palette-zoom-in = 拡大
palette-zoom-out = 縮小
palette-fit = 曲全体を表示
palette-follow = 再生ヘッドの追従を切り替え
palette-keep-playhead = 再生ヘッドの固定を切り替え
palette-select-all = すべてのヒットを選択
palette-copy = 選択したヒットをコピー
palette-cut = 選択したヒットを切り取り
palette-paste = 再生ヘッドの位置に貼り付け
palette-separate = 楽曲からドラムステムを分離
palette-separate-again = ドラムステムを再度分離
palette-midi-link-settings = MIDI リンク設定を編集: { $name }
palette-unlink-midi = MIDI のリンクを解除: { $name }
palette-app-settings = アプリ設定
palette-help = 操作とショートカット
palette-about = hitsounds-rs について
palette-scale-reset = インターフェース倍率: 100%
palette-new-project = マップセットから新規プロジェクト
palette-open-project = プロジェクトを開く
palette-new-from-hitsounds = ヒットサウンド付き難易度から新規プロジェクト
palette-new-pattern = 新しいパターン
palette-choose-skin = スキンフォルダーを選択
palette-add-library = サンプルライブラリーフォルダーを追加
palette-rescan-library = サンプルライブラリーフォルダーを再スキャン
palette-back-to-editor = エディターに戻る
palette-save = プロジェクトを保存
palette-go-to-start = 先頭へ移動
palette-next-issue = 次の問題
palette-previous-issue = 前の問題
palette-edit-base-layer = ベースレイヤーを編集
palette-edit-volume-curve = 音量カーブを編集: { $channel }
palette-add-channel = チャンネルを追加
palette-next-bookmark = 次のブックマーク
palette-previous-bookmark = 前のブックマーク
palette-export = 確認とエクスポート
palette-undo = 元に戻す
palette-redo = やり直し
palette-group-notes = 選択したノートをモーメントにグループ化
palette-toggle-waveform = 波形の表示 / 非表示
palette-project-settings = プロジェクト設定
palette-refresh = マップセットから再読み込み
palette-change-mapset = マップセットを変更
palette-cancel-separation = ドラム分離をキャンセル
palette-import-midi = MIDI をインポート
palette-import-hitsounds = 難易度からヒットサウンドをインポート
palette-reload-midi = MIDI を再読み込み
palette-import-stem = ドラムステムをインポート
palette-remove-stem = ドラムステムを削除
palette-warnings = プロジェクトの警告を表示
palette-close-project = プロジェクトを閉じる
palette-make-pattern = 選択からパターンを作成
palette-collapse-groups = すべてのグループを折りたたむ
palette-expand-groups = すべてのグループを展開
palette-reset-row-heights = すべての行の高さをリセット
palette-show-clips-strip = クリップ欄を表示
palette-hide-clips-strip = クリップ欄を隠す

## Mapset picker (D-87): New project, Change mapset and Find the mapset

mapsets-title-create = 新規プロジェクト
mapsets-title-change = マップセットを変更
mapsets-title-relocate = マップセットを探す
mapsets-action-create = プロジェクトを作成
mapsets-action-change = このマップセットを使用
mapsets-action-relocate = このマップセットで開く
mapsets-action-disabled = standard または catch の難易度を含むマップセットを選択してください
mapsets-subtitle-create = ヒットサウンドを制作するマップセットを選択してください。プロジェクトは { $folder } に作成されます。
mapsets-subtitle-create-ask = ヒットサウンドを制作するマップセットを選択してください。次にプロジェクトの保存先を選びます。
mapsets-subtitle-change = チャンネル・ヒット・オーバーライドは維持されます。難易度の設定はファイル名で引き継がれます。
mapsets-subtitle-relocate = 「{ $project }」のマップセットフォルダーが見つかりません ({ $folder })。現在の場所を選択してください。保存すると新しいフォルダーが記録されます。
mapsets-sort-newest = 新着順
mapsets-sort-newest-hint = 更新日時が新しい順
mapsets-sort-artist = アーティスト順
mapsets-sort-artist-hint = アーティスト名、次に曲名順
mapsets-sort-title = 曲名順
mapsets-sort-title-hint = 曲名、次にアーティスト名順
mapsets-search-hint = アーティスト、曲名、マッパー、難易度、セット ID で検索
mapsets-empty-folder = このフォルダーにマップセットがありません。アプリ設定で Songs フォルダーを指定するか、フォルダーを直接参照してください。
mapsets-no-match = 「{ $query }」に一致するマップセットがありません。
mapsets-count = { $shown } 件のマップセット
mapsets-count-filtered = { $shown } 件中 { $matching } 件のマップセット
mapsets-refresh = 更新
mapsets-refresh-hint = Songs フォルダーを再スキャンして新規・更新されたマップセットを読み込みます
mapsets-refresh-busy = Songs フォルダーの変更を確認中
mapsets-unreadable = 読み込めないフォルダー { $count } 件をスキップしました
mapsets-folder-label = フォルダー:
mapsets-browse = フォルダーを参照…
mapsets-browse-hint = ファイルダイアログからマップセットフォルダーを選択します
mapsets-tag-catch = Catch
mapsets-tag-mania = Mania のみ
mapsets-tag-taiko = Taiko のみ
mapsets-tag-unusable = standard / catch なし
mapsets-unusable-hint = hitsounds-rs は standard と catch の難易度に対応していますが、このマップセットにはどちらも含まれていません
mapsets-mapped-by = マッパー: { $creator }
mapsets-other-modes = 他モード +{ $count }
mapsets-changed-today = 今日更新
mapsets-changed-yesterday = 昨日更新
mapsets-changed-days = { $count } 日前に更新
mapsets-changed-weeks = { $count } 週間前に更新
mapsets-changed-months = { $count } か月前に更新
mapsets-changed-years = { $count } 年前に更新
mapsets-no-songs-title = osu! Songs フォルダーを設定
mapsets-no-songs-body = { $os ->
    [macos] マップセットを名前で選べるように一覧表示します。アプリケーションフォルダーに osu! アプリが見つからなかったため、フォルダーを一度選択してください (アプリ設定に保存されます)。osu!.app 内のフォルダーは、ダイアログで Cmd+Shift+G を押してパスを入力すると選べます。
    [linux] マップセットを名前で選べるように一覧表示します。Wine 上の osu! は自動検出されないため、Wine プレフィックス内の Songs フォルダーを一度選択してください (アプリ設定に保存されます)。
   *[other] マップセットを名前で選べるように一覧表示します。通常の場所に osu! のインストールが見つからなかったため、フォルダーを一度選択してください (アプリ設定に保存されます)。
}
mapsets-choose-songs = Songs フォルダーを選択…
mapsets-scan-checking = 変更を確認中…
mapsets-scan-checking-progress = 変更を確認中… { $done } / { $total }
mapsets-scan-reading = Songs フォルダーを読み込み中…
mapsets-scan-reading-progress = Songs フォルダーを読み込み中… { $done } / { $total }
mapsets-scan-failed = Songs フォルダーを読み込めませんでした。

## Export view (D-52, D-94, D-149, D-160)

export-back = エディターに戻る
export-title = ヒットサウンドをエクスポート
export-error-title = エクスポートに確認が必要です
export-refresh-preview = プレビューを更新
export-preparing = プレビューを準備中
export-preparing-detail = 難易度、サンプル、出力先パスを確認しています。
export-review = レビュー
export-difficulties = 難易度 { $count } 件
export-samples = サンプル { $count } 件
export-base-tag = ベースヒットサウンド難易度
export-blocked = エクスポートできません
export-warnings = 警告 ({ $count })
export-empty-edges = 空のタイミングはデフォルトのヒットサウンドに戻ります。変更された難易度はバックアップされます。
export-choose-difficulty = 「エクスポート対象」から難易度を選択してください。
export-stats-base = ベースレイヤーの各モーメントにサークル { $edges } 個  ·  グリーンライン { $greenlines } 本
export-stats-changed = オブジェクト { $objects } 個変更  ·  グリーンライン { $before } → { $after } 本
export-stats-changed-removed = オブジェクト { $objects } 個変更  ·  グリーンライン { $before } → { $after } 本 (冗長 { $removed } 本を削除)
export-stats-matching = 一致 { $matched }  ·  フォールバック { $fallback }  ·  ミュート { $muted }  ·  空 { $empty }  ·  孤立 { $orphaned }
export-stats-sliders = カスタムティック { $ticks } 個  ·  スライダーボディ上書き { $bodies } 個
export-hide-comparison = 差分を隠す
export-compare = .osu を比較
export-generated-samples = 生成されるサンプル ({ $count })
export-skin-samples = このエクスポートではスキンサンプルを使用します。
export-sample-size = { $content }  ·  { $bytes } バイト
export-issue-too-short = 短すぎます ({ $ms } ms)
export-issue-late-peak = アタックが遅すぎます ({ $ms } ms)
export-issue-silent-not-blank = 無音サンプルが 44 バイトを超えています
export-issue-too-small = 1 KB 未満 ({ $bytes } バイト): osu! では無音として再生されます
export-fix-trimmed = 先頭の無音 { $ms } ms をトリミング済み
export-fix-padded = { $ms } ms までパディング済み
export-stale-files = 前回生成したファイルを削除 ({ $count })
export-taken-over = 既存のマップセットサンプルをバックアップ ({ $count })

### Export options

export-where = 出力先
export-mode-direct = マップセットへ直接書き込み
export-mode-direct-help = 対象の各難易度を直接更新します。変更するファイルはすべて事前にバックアップされます。
export-mode-copies = ヒットサウンド専用コピー
export-mode-copies-help = プロジェクトフォルダー内に別の .osu ファイルとサンプルを書き出します。マップセットには一切触れません。
export-base-only = ベースヒットサウンドのみ
export-base-only-help-direct = Mapping Tools の Hitsound Copier 用に、サークルのみのベースヒットサウンド難易度をマップセットに書き出します。下の難易度をすべてオフにするとこれだけを書き出します。
export-base-only-help-copies = Mapping Tools の Hitsound Copier 用に、サークルのみのベースヒットサウンド難易度を出力フォルダーに書き出します。下の難易度をすべてオフにするとこれだけを書き出します。
export-what = エクスポート対象
export-no-difficulties = このプロジェクトにはまだ難易度がありません。
export-file-missing = { $difficulty } (ファイル不明)
export-what-help = 除外した難易度は変更されず、元のヒットサウンドを保持します。同じ切り替えは各難易度のルールにもあります。
export-advanced = 詳細オプション
export-sample-files = サンプルファイル
export-format-single = 単体
export-format-mixed = ミックス
export-format-help = 単体: 1 つのソースから作るサンプル。「ソースのまま」は音量 100% の WAV または OGG をそのままコピーします。ミックス: 複数ソースを合成するサンプル。無音サンプルは常に 44 バイトの WAV になります。
export-ogg-help = OGG ファイルはエンコード後に検証され、デコード後の長さとタイミングが維持されているか確認します。
export-format-source = ソースのまま
export-format-wav16 = WAV 16-bit
export-format-wav-float = WAV 32-bit float
export-format-ogg = OGG Vorbis
export-indices = サンプルインデックス
export-start-at = 開始番号
export-ticks-start-at = ティック開始番号
export-indices-help = ヒット用カスタムサンプルインデックスの開始番号と、カスタムスライダーティック用の開始番号です。
export-allow-growth = 必要に応じて新しいインデックスを許可
export-mixing = ミキシング
export-group-within = グループ化範囲
export-group-help = この時間より近いヒット同士は 1 つのサンプルにミックスされます。
export-lone-difficulty-set = 難易度のセットのスキン hitnormal
export-lone-additions-set = アディションのセットのスキン hitnormal
export-lone-skin-soft = スキンの soft-hitnormal
export-lone-skin-normal = スキンの normal-hitnormal
export-lone-skin-drum = スキンの drum-hitnormal
export-lone-silent = 無音
export-checks = チェックとクリーンアップ
export-auto-fix = 短いサンプルと先頭の無音を自動修正
export-slider-sounds = スライダーサウンド
export-slider-sounds-help = カスタムインデックスでの既定の slide・whistle・tick サウンドです。
export-remove-greenlines = 何も変えないグリーンラインを削除
export-remove-greenlines-hint = マッパーが置いたものも含みます。SV・Kiai・すべてのサウンドは変わりません。
export-take-over = 既存のマップセットサンプルを置換 (バックアップあり)
export-configure = 設定…
export-configure-hint = プロジェクト設定を開く
export-slider-skin-defaults = スキン既定
export-slider-skin = スキン
export-slider-silent = 無音
export-slider-custom = カスタム
export-slider-slide = Slide
export-slider-whistle = Whistle
export-slider-tick = Tick
export-slider-part = { $sound }: { $sample }
export-slider-part-per-set = { $sound }: { $sample } (+セット別)

## The one-line summary under the closed Advanced options header, joined with " · "

export-summary-defaults = デフォルト設定
export-summary-start-index = 開始インデックス { $index }
export-summary-ticks-from = ティック開始 { $index }
export-summary-no-new-indices = 新規インデックス不可
export-summary-group-within = { $ms } ms 以内をグループ化
export-summary-slider-sounds = カスタムスライダー音あり
export-summary-auto-fix-off = 自動修正オフ
export-summary-keeps-greenlines = 冗長なグリーンラインを保持
export-summary-replaces-samples = マップセットサンプルを置換

## The write button (§5.7)

export-write-direct = バックアップして { $count } 件の難易度を書き出す
export-write-copies = ヒットサウンド専用コピーを { $count } 件書き出す
export-write-base-only = ベースヒットサウンド難易度を書き出す
export-write-direct-with-base = バックアップして { $count } 件の難易度とベースヒットサウンド難易度を書き出す
export-write-copies-with-base = { $count } 件のヒットサウンド専用コピーとベースヒットサウンド難易度を書き出す

## Changed lines and the finished export

export-changed-lines = 変更行 · { $difficulty }
export-no-changed-lines = この難易度に変更行はありません。
export-complete = エクスポート完了
export-complete-counts = 難易度 { $diffs } 件書き出し  ·  サンプル { $samples } 件書き出し  ·  { $removed } 件削除
export-output-folder = 出力フォルダー
export-open-output = 出力フォルダーを開く
export-backup-folder = バックアップフォルダー
export-restore-this = このバックアップを復元…
export-reload-hint = osu!stable を起動している場合は、選曲画面で F5 キーを押してマップセットを再読み込みしてください。

## Backups (D-149)

export-backups = バックアップ
export-backups-count = バックアップ ({ $count })
export-backups-empty = 直接エクスポートでは書き込み前に変更対象をすべてバックアップするため、ここからいつでも復元できます。
export-older-backups = 過去のバックアップ ({ $count })
export-restore = 復元…
export-restore-hint = バックアップ済みのファイルをマップセットへ復元します
export-restore-confirm = { $files } をマップセットへ復元し、それ以降のエクスポートで生成されたファイルを削除しますか？現在のファイルも事前にバックアップされます。
export-restore-backup = バックアップを復元
export-backup-more = …ほか { $count } 件
export-time-unknown = 時刻不明
export-time-just-now = たった今
export-time-minutes = { $count } 分前
export-time-hours = { $count } 時間前
export-time-days = { $count } 日前

## Updates (D-84, D-128): App settings status line and the dialog shown after closing

update-status-idle = まだ確認していません。
update-status-checking = アップデートを確認中…
update-status-up-to-date = hitsounds-rs { $version } は最新バージョンです。
update-status-downloading = hitsounds-rs { $version } をダウンロード中… { $percent }%
update-status-ready = hitsounds-rs { $version } のダウンロードが完了しました。アプリ終了時にインストールされます。
update-status-available = hitsounds-rs { $version } が公開されています。リリースページから入手してください。
update-status-failed = 前回の確認に失敗しました。{ $error }
update-unavailable-source = ソースからビルドした版では自動アップデートは行われません。
update-unavailable-folder = hitsounds-rs のインストールフォルダーを特定できませんでした。
update-unavailable-read-only = hitsounds-rs のフォルダーに書き込めないため、リリースページから新版を入手してください。
update-unavailable-download-folder = ダウンロード用のローカルアプリデータフォルダーが利用できません。
update-error-start = アップデート確認を開始できませんでした。
update-error-rate-limited = このネットワークからの GitHub リクエストが制限されています。しばらくしてから再試行してください。
update-error-not-found = リリースページが見つかりませんでした。
update-error-unreachable = GitHub に接続できませんでした ({ $detail })。
update-error-other = { $detail }
update-error-not-github = リリースファイルが GitHub Releases 上にありません。
update-error-too-large = リリースファイルが想定外に大きすぎます。
update-error-unlisted = リリースの署名済みチェックサム一覧にファイル名が載っていません。
update-error-digest = リリースファイルの GitHub チェックサムが署名済みチェックサムと一致しません。
update-error-folder = ダウンロードフォルダーを作成できませんでした: { $detail }
update-error-unsigned = リリースに署名がないため、ダウンロードを中止しました。
update-error-signature = リリースの署名が一致しないため、ダウンロードを中止しました。
update-error-key = アップデート用の鍵を読み込めませんでした。
update-error-download = ダウンロードに失敗しました: { $detail }
update-error-checksum = ダウンロードしたファイルがチェックサムと一致しなかったため破棄しました。
update-error-open = ダウンロードしたアップデートを開けませんでした ({ $detail })。
update-error-changed = 検証後にダウンロードファイルが変更されたため破棄しました。
update-error-archive-no-exe = アーカイブ内に { $detail } が含まれていません。
update-error-archive-unreadable = アーカイブを読み込めません ({ $detail })。
update-error-archive-folders = ポータブル版には存在しないはずのフォルダーがアーカイブに含まれています。
update-error-archive-name = 安全でないファイル名がアーカイブに含まれています。
update-error-archive-twice = アーカイブ内に同じファイルが重複しています。
update-error-archive-too-large = アーカイブの展開サイズが通常の上限を超えています。
update-error-not-put-back = 一部のファイルを元に戻せませんでした: { $detail }。hitsounds-rs フォルダーで、ファイル名の末尾の「.old」を削除してください。
update-exit-title = hitsounds-rs アップデート
update-exit-waiting = すべての hitsounds-rs ウィンドウを閉じると、hitsounds-rs { $version } がインストールされます。
update-exit-failed = hitsounds-rs { $version } をインストールできませんでした: { $error }
update-exit-retry = 次回の終了時に再度試行します。
update-exit-not-started = hitsounds-rs { $version } はインストールされましたが、起動できませんでした: { $error }

## Crash and startup dialogs (D-75). crash.log itself stays in English.

crash-title = hitsounds-rs がクラッシュしました
crash-ending = hitsounds-rs で不具合が発生したため終了する必要があります。
crash-ending-dev = hitsounds-rs で不具合が発生しました。開発ビルドのため動作を継続しますが、不安定になる場合があります。
crash-details = 詳細は { $path } に記録されています。報告時はこのファイルを添付してください。
crash-show-in-explorer = エクスプローラーで表示しますか？
crash-no-log = クラッシュログを書き込めませんでした。
startup-error-title = hitsounds-rs を起動できませんでした

## Shared list formatting

list-separator = {"、"}

## Warnings dialog: project, mapset and App settings warnings (D-48). $detail is an
## operating system or decoder error and stays as it is.

notice-skipped-mode = { $file } をスキップしました (standard と catch のみ対応)。
notice-diff-unreadable = { $file } を読み込めませんでした: { $detail }
notice-different-timing = { $difficulty } はタイミングが異なります。ベースレイヤーは { $reference } のレッドラインを使用します。
notice-different-audio = { $difficulty } は別の音声ファイルを使用しています。モニター再生には { $reference } の楽曲を使用します。
notice-audio-output = 音が出ません: { $detail }。プロジェクトを開き直すと再試行します。
notice-no-audio-filename = 基準難易度に読み取り可能な AudioFilename がありません。ヒットサウンドのプレビューのみ再生できます。
notice-song-failed = 楽曲: { $detail }
notice-stem-failed = ステム: { $detail }
notice-length-differs = 楽曲とステムの長さが { $ms } ms 異なります。ステムの位置が合っているか確認してください。
notice-live-sync = ライブ同期を利用できません: { $detail }。「マップセットから再読み込み」で再スキャンしてください。
notice-stem-song-changed = ドラムステムを分離した後に楽曲が変更されました。プロジェクト設定から再度分離してください。
notice-stem-drifted = ドラムステムの長さが楽曲と一致しません。以前のビルドでフレーム欠落した楽曲から分離されたためズレが生じています。プロジェクト設定から再度分離してください。
notice-missing-diff = { $difficulty } が見つからないか読み込めません。復元してから再読み込みするか、難易度パネルかエクスポート画面でプロジェクトから削除してください。
notice-unavailable-keys = { $channel }: キットフォルダーから失われたキーを参照するノートが { $count } 個あります。チャンネルメニューからキットを選び直してください。
notice-untrusted-link = { $path } は hitsounds-rs で明示的に選択していないネットワーク上の場所にあるため開きませんでした。使用するには再度選択してください。
notice-link-missing = { $name } が見つかりません。リンクは維持されています。不要になった場合は「ファイル」メニューからリンクを解除してください。
notice-link-failed = { $detail }。ファイルが更新されたときに再試行されます。
notice-settings-reset = アプリ設定を読み込めなかったためリセットしました: { $detail }
notice-settings-unreadable = アプリ設定を読み込めませんでした: { $detail }
notice-schema-not-saved = エクスポートは完了しましたが、インデックススキーマの保存に失敗しました: { $detail }

## Export review: problems that block an export and warnings that don't (D-48).

notice-export-project-inside = プロジェクトフォルダーはマップセットの外に配置する必要があります
notice-export-nothing-enabled = エクスポート対象の難易度が選択されていません
notice-export-mapset-unreadable = マップセットフォルダー { $dir } を読み込めません: { $detail }
notice-export-not-a-difficulty = { $file } はマップセット内の読み込み可能な難易度ではありません
notice-export-not-utf8 = { $file }: 有効な UTF-8 ではありません
notice-export-no-header = { $file }: osu! ファイル形式のヘッダーがありません
notice-export-unsupported-mode = { $file }: osu!standard と catch の難易度のみエクスポートできます (D-04)
notice-export-needs-v14 = { $file }: スライダーボディのオーバーライドには v14 ビートマップ形式が必要です
notice-export-file-failed = { $file }: { $detail }
notice-export-base-no-hits = ベースレイヤーにヒットがないため、書き出すヒットサウンド難易度がありません
notice-export-base-foreign = { $file } はすでにマップセットに存在し、hitsounds-rs が作成したものではありません。ベースヒットサウンド難易度を書き出すには名前を変更するか削除してください
notice-export-no-base-template = ベースヒットサウンド難易度の元となる読み込み可能な難易度がマップセットにありません
notice-export-read-back = { $file }: 書き出した難易度の再読み込みに失敗しました
notice-export-slider-interference = { $file }: スライダーの変更が { $time } ms のヒットと干渉しています
notice-export-verification-failed = { $file }: { $time } ms の検証に失敗しました。書き出したヒットが意図したサウンドになりません
notice-export-more-failures = { $file }: …ほか { $count } 件の検証エラー
notice-export-timing-conflict = { $file }: { $time } ms で隣接するタイミング変更が競合しています
notice-export-tick-mismatch = { $file }: { $time } ms のカスタムティックが割り当てたサンプルになりませんでした
notice-export-body-mismatch = { $file }: { $time } ms のカスタムスライダーボディが割り当てたサンプルになりませんでした ({ $reason })
notice-export-foreign-sample = { $file } はすでにマップセットに存在し、hitsounds-rs が作成したものではありません
notice-export-manifest-read = { $path } を読み込めませんでした: { $detail }
notice-export-manifest-invalid = エクスポートマニフェスト { $path } を読み込めません: { $detail }
notice-export-usage-unknown = サンプル使用状況を調べるため { $file } を読み込めませんでした。既存のインデックスは保持されます。
notice-export-bodies-need-direct = { $file }: ヒットサウンド専用サークルはエッジとティックのヒットサウンドを保持します。スライダーボディ設定は直接エクスポートに適用されます。
notice-export-take-over = 既存のマップセットサンプルを置換すると、エクスポート対象外の難易度にも影響する場合があります
notice-export-foreign-hitsounds = マップセットに hitsounds-rs 以外が作成したヒットサウンドファイルが { $count } 件あります (使用中のインデックス { $indices } は回避されます)。どの難易度も使わないファイルはランク審査前に削除するか、「既存のマップセットサンプルを置換」をオンにしてください
notice-export-late-peaks = { $count } 件のサンプルファイルでアタックのピークが 5 ms より遅れています (RC): { $files }
notice-export-silent-keys = { $channel }: キットにサンプルがないキー上のノート { $count } 個は無音になります
notice-export-silent-no-kit = { $channel }: キットも SoundFont も未選択のため、ノート { $count } 個は無音になります

## What a rendered sample file is a mix of, in the export review's sample list

notice-source-silence = 無音
notice-source-skin = スキン { $file }
notice-source-gain = { $source } { $gain }%
notice-source-copied = { $content } (ソースをそのままコピー)
notice-pattern-needs-hits = 先にベースレイヤーでサンプルチャンネルのヒットを選択してください
notice-pattern-needs-base = パターンはベースレイヤーにあります。先にベースに切り替えてください

## Editor workspace: docked panels (D-61) and pointer tools (D-62, D-86)

panel-browser = ブラウザー
panel-channel = チャンネル設定
panel-review = 難易度レビュー
panel-mixer = ミキサー
panel-piano = ピアノロール
panel-short-browser = ブラウザー
panel-short-channel = チャンネル
panel-short-review = レビュー
panel-short-mixer = ミキサー
panel-short-piano = ピアノ
panel-summary-browser = ブラウザー: サンプルを検索・試聴してチャンネルへドラッグ
panel-summary-channel = チャンネル設定: サンプル、osu! ヒットサウンド、音量、色
panel-summary-review = 難易度レビュー: 各難易度の問題・ルール・変更点
panel-summary-mixer = ミキサー: 全チャンネルの音量フェーダー
panel-summary-piano = ピアノロール: インストゥルメントチャンネルのノートを描画・編集
tool-select = 選択
tool-draw = 描画
tool-paint = ペイント
tool-delete = 削除
tool-summary-select = 選択: ヒットを範囲選択して移動・コピー・削除
tool-summary-draw = 描画: クリックでヒットを配置、ドラッグで移動
tool-summary-paint = ペイント: ドラッグして各スナップに連続配置
tool-summary-delete = 削除: クリックまたはドラッグでヒットを削除
edge-circle = サークル
edge-slider-head = スライダー始点
edge-slider-repeat = スライダーリピート
edge-slider-end = スライダー終端
edge-spinner-end = スピナー終端

## Key names in the hint bar. Each pairs a gesture with what it does.

key-click = クリック
key-double-click = ダブルクリック
key-right-click = 右クリック
key-drag = ドラッグ
key-wheel = ホイール
key-alt-wheel = { $alt }+ホイール
key-ctrl-wheel = { $ctrl }+ホイール
key-ctrl-click = { $ctrl }+クリック
key-shift-drag = { $shift }+ドラッグ
key-alt-click = { $alt }+クリック
key-paste = { $paste }
key-find = { $find }
key-click-or-drag = クリックまたはドラッグ
key-drag-across = ドラッグでなぞる
key-release = 離す
key-drop-sample = サンプルをドロップ
key-delete-tool = 削除ツール

## Editor toolbar, transport, timecode (D-159) and layer strip (D-50)

editor-paste-needs-folder = 先にサンプルフォルダーを追加してからファイルを貼り付けてください
editor-paste-pick-folder = 先にブラウザーでフォルダーをクリックしてから貼り付けてください
editor-rescan = サンプルフォルダーを再スキャン
editor-add-folder = サンプルフォルダーを追加
editor-drop-where = サンプルチャンネル、「チャンネルを追加」、スライダーボディ、またはブラウザーのフォルダーにドロップしてください
editor-speed = 速度
editor-speed-hint = 再生速度。遅くすると耳で聴きながらヒットを配置しやすくなります
editor-snap = スナップ
editor-snap-hint = ビートスナップ分割数: 1 拍をいくつに分割するか
editor-undo = 元に戻す
editor-redo = やり直し
editor-export = エクスポート
editor-export-hint = マップセットへの書き込み内容を確認してからエクスポート
editor-hide-panel = このパネルを隠す
editor-play = 再生
editor-pause = 一時停止
editor-stop = 停止
editor-stop-hint = 停止して先頭へ戻る
editor-jump = 指定時刻へ移動
editor-timecode-hint = 楽曲の位置 (分:秒、続いて 小節:拍)
editor-timecode-wheel = タイムラインをスナップ単位で移動
editor-timecode-click = タイムスタンプへ移動
editor-jump-placeholder = 01:23.456 または b34:2
editor-jump-invalid = 時刻として認識できません。01:23.456、00:11:272、11272、または b34:2 の形式で入力してください
editor-editing = 編集中
editor-next-issue = 次の問題へ移動
editor-previous-issue = 前の問題へ移動
editor-to-review = 要確認 { $count } 件
editor-nothing-to-review = 確認事項なし
editor-changes-apply-to = ここでの変更は「{ $difficulty }」のみに適用されます
editor-base-plays-everywhere = ベースレイヤーのヒットはすべての難易度で再生されます
editor-base = ベース
editor-base-hint = ベースレイヤー: すべての難易度で共有されるヒットサウンド
editor-diff-missing = { $difficulty }: マップセットフォルダーに .osu ファイルがありません
editor-diff-left-out = { $difficulty }: エクスポート対象外
editor-diff-nothing-left = { $difficulty }: 確認事項なし
editor-diff-still-to-review = { $difficulty }: 要確認のオブジェクトまたはヒットあり
editor-diff-not-checked = { $difficulty }: 未確認
editor-diff-click = この難易度のみを確認・編集

## SoundFont preset picker (D-100): what the chosen preset is for

presets-for-channel = { $channel } 用
presets-for-this-channel = このチャンネル用
presets-for-new-channel = 新規インストゥルメントチャンネル用
presets-for-midi-track = この MIDI トラック用

## Timeline (D-61): hint bar actions. Each follows a gesture such as Click or Drag.

canvas-do-add-point = ポイントを追加
canvas-do-add-sound = ヒットまたはスライダー音を追加
canvas-do-add-to-selection = 選択に追加
canvas-do-body-sound = スライダーボディ音
canvas-do-change-snap = スナップを変更
canvas-do-choose-slide-or-whistle = Slide または Whistle を選択
canvas-do-delete = 削除
canvas-do-delete-hits = ヒットを削除
canvas-do-delete-moments = モーメントを削除
canvas-do-delete-point = ポイントを削除
canvas-do-move = 移動
canvas-do-move-point = ポイントを移動
canvas-do-move-view = 表示を移動
canvas-do-multi-select = 複数選択
canvas-do-open-piano = ピアノロールを開く
canvas-do-paint = 各スナップに連続配置
canvas-do-place-hit = ヒットを配置
canvas-do-ramp-or-step = ランプ / ステップ切替
canvas-do-seek = シーク
canvas-do-select = 選択
canvas-do-select-and-seek = 選択してシーク
canvas-do-select-bodies = スライダーボディを選択
canvas-do-select-body = スライダーボディを選択
canvas-do-select-hits = ヒットを選択
canvas-do-select-moments = モーメントを選択
canvas-do-slide-or-whistle = Slide / Whistle
canvas-do-step-by-snap = スナップ移動
canvas-do-type-value = 値を入力
canvas-do-zoom = 拡大縮小
canvas-do-expand-group = グループを展開

## Timeline readouts, notices and the slider body drop choice (D-147)

canvas-song-overview = 楽曲オーバービュー
canvas-guide-hint = ガイド: 別難易度のオブジェクト (読み取り専用)
canvas-below-last-channel = 最後のチャンネルの下
canvas-notes-in-piano-roll = { $hover }  ·  ノートはピアノロールで描画します
canvas-volume-at = { $time } の音量 { $volume }%
canvas-bookmark-at = { $time } のブックマーク  ·  クリックで移動
canvas-guide-object = { $time }  ·  { $difficulty } の{ $object }  ·  クリックで移動
canvas-object-at = { $time } の { $object }
edge-slider-tick = スライダーティック
canvas-body-skin = スキン
canvas-body-silent = 無音
canvas-body-file = ファイル
canvas-body-default = 既定
canvas-body-file-gain = { $file } { $volume }%
canvas-body-slide = { $set } slide: { $slide }
canvas-body-slide-whistle = { $set } slide: { $slide }、whistle: { $whistle }
canvas-slider-body = { $time } のスライダーボディ ({ $duration } ms)
canvas-slider-body-sounds = { $time } のスライダーボディ ({ $duration } ms)  ·  { $sounds }
canvas-hit-at = { $time } の { $channel }
canvas-hit-at-merged = { $time } の { $channel }  ·  { $merge }
canvas-stacked-mix = { $channel } にミックス
canvas-stacked-drop = { $channel } の下で省略
canvas-no-bookmarks = この譜面にはブックマークがありません
canvas-hits-copied = hitsounds-rs: ヒット { $count } 件をコピー
canvas-editing-timeline = 編集タイムライン
canvas-place-hit-here = ここにヒットを配置
canvas-make-pattern = 選択からパターンを作成
canvas-make-pattern-hint = 選択したヒットを再利用できるパターンクリップにします。パターンを編集するとすべてのコピーが更新されます。
canvas-sample = サンプル
canvas-drop-on-body = { $time } のスライダーボディに { $file } をドロップ
canvas-drop-audio-on-body = { $time } のスライダーボディに音声をドロップ
canvas-drop-audio-kinds = スライダーボディには WAV・OGG・MP3・FLAC ファイルをドロップできます
canvas-set-file-as = { $count ->
        [1] スライダーに { $file } を設定:
       *[other] { $count } 個のスライダーに { $file } を設定:
    }
canvas-slide = Slide
canvas-whistle = Whistle
canvas-cancel = キャンセル

## Empty timeline card (D-155)

canvas-start-title = ヒットサウンド制作を始めましょう
canvas-start-detail = スターターチャンネルは、自作サンプルをドロップするまでスキンサンプルを使用します。
canvas-add-starter-kit = スタータードラムキットを追加
canvas-add-starter-kit-hint = Kick・Snare・Hat・Finish の 4 チャンネルをまとめて追加します
canvas-add-blank-channel = 空のチャンネルを追加
canvas-add-blank-channel-hint = 空のサンプルチャンネルを 1 つ追加します
canvas-import-hitsounds = ヒットサウンドをインポート…
canvas-import-hitsounds-hint = 既存難易度のヒットサウンドをチャンネルへ分解して取り込みます
canvas-import-midi = MIDI をインポート…
canvas-import-midi-hint = MIDI ファイルをチャンネルとヒットに変換します

## Difficulty review issue kinds (D-99, D-125, D-134)

issue-empty = 空
issue-fallback = フォールバック
issue-orphaned = 孤立ヒット
issue-tick = カスタムティック
issue-missing-key = キーのサンプルなし
issue-cut-short = 途中で途切れ
issue-sets-merged = セット統合
issue-a-channel = あるチャンネル
issue-merge-note = ここでは { $channel } の配下として { $set } セットで再生
issue-merged-channel = { $channel } ({ $file })
issue-merge-detail = { $winner } がこの位置で { $kind ->
        [additions] アディション
       *[hitnormals] hitnormal
    } を鳴らす最上位チャンネルのため、{ $channels } は { $set } セットへミックスされます。ビートマップのヒットサウンドを無効にしたプレイヤーには { $set } のスキン音が聞こえます。

## Right dock tabs (D-61)

inspector-tab-channel = チャンネル
inspector-tab-difficulty = 難易度
inspector-tab-midi = MIDI インポート
inspector-tab-midi-hint = MIDI インポート: 楽曲とタイミングを合わせ、音を割り当ててインポート
inspector-tab-import = インポート
inspector-tab-import-hint = ヒットサウンドインポート: 各音のスロットと優先順位を確認してインポート
inspector-no-channel = チャンネル未選択
inspector-no-channel-detail = チャンネルは 1 つの音 (サンプルと出力先の osu! ヒットサウンド) を表します。チャンネルを追加し、行上のステップをクリックしてヒットを配置しましょう。
inspector-add-channel = チャンネルを追加

## Difficulty review (D-158)

review-included = エクスポート対象
review-left-out = エクスポート対象外
review-osu-missing = この難易度の .osu ファイルが見つかりません。復元してから「ツール › マップセットから再読み込み」を実行してください。
review-how-base-lands = ベースレイヤーの適用状況
review-matched = 一致
review-matched-hint = ベースレイヤーまたはこの難易度のヒットが配置されているオブジェクト
review-empty = 空
review-empty-hint = ヒットサウンドが配置されていないオブジェクト (既定の hitnormal が鳴ります)
review-fallback = フォールバック
review-fallback-hint = ヒットがなく、フォールバックチャンネルで補完されるオブジェクト
review-orphaned = 孤立ヒット
review-orphaned-hint = この難易度では下にオブジェクトがないヒット (エクスポートされません)
review-muted-ends = ミュート終端
review-muted-ends-hint = 下のスライダー終端ルールにより無音化されたスライダー終端
review-custom-ticks = カスタムティック
review-custom-ticks-hint = 独自のサンプルが割り当てられたスライダーティック
review-filter-to = 「{ $kind }」の問題のみ表示
review-stat-none = { $what }。この種類の問題はありません
review-stat-filter = { $what }。クリックで下の問題一覧を絞り込み
review-stat-clear = { $what }。クリックで下の問題一覧を絞り込み (もう一度クリックで解除)
review-issues = 問題  { $count }
review-nothing-left = この難易度に確認が必要な項目はありません。
review-issues-help = 確認や調整が必要なオブジェクトとヒットです。クリックするとその位置へ移動します。
review-previous = 前へ
review-next = 次へ
review-all-kinds = すべて
review-no-issues-of-kind = この種類の問題はありません。
review-selected-object = 選択中のオブジェクト
review-selected-object-help = オブジェクトレーンを右クリックすると、そこにヒットを追加できます。
review-rules = この難易度のルール
review-changes = ベースレイヤーからの変更  { $count }
review-no-changes = まだ変更はありません。この難易度を開いた状態でヒットを配置・移動・削除するとここに表示されます。
review-jump-to-change = この変更箇所へ移動
review-undo-change = この難易度の変更を取り消す
review-on-base = ベースレイヤーを表示中
review-on-base-detail = ベースレイヤーのヒットは、オブジェクトがあるすべての難易度で再生されます。各難易度タブを開くと適用状況の確認や不足の補完、難易度ごとの個別調整が行えます。
review-no-difficulties = このマップセットにはまだ難易度がありません。
review-badge-missing = 不明
review-remove-difficulty = プロジェクトから削除します。ルールと設定も削除されます。元に戻すで復元できます。
review-remove-this-difficulty = プロジェクトから削除
review-badge-clear = 問題なし
review-badge-issues = 問題 { $count } 件
review-badge-not-checked = 未確認

## Channel settings (D-61, D-99, D-100, D-107, D-112)

channel-hitsound-in-osu = osu! でのヒットサウンド
channel-exports-as = { $file } としてエクスポートされます。行がサンプルセット、列が音種です。
channel-when-stacked = 同時に鳴るヒット
channel-stacked-keep = 残す
channel-stacked-drop = 鳴らさない
channel-stacked-mix = ミックス
channel-stacked-keep-hint = 残す：同じ種類で最上位のチャンネルのセットで、独自のヒットサウンドとして鳴らします
channel-stacked-drop-hint = 鳴らさない：上の行が同時に鳴るときはこのチャンネルを省きます
channel-stacked-mix-hint = ミックス：最上位チャンネルのサンプルに焼き込みます（whistle や clap を追加しません）
channel-stacked-keep-help = 上位のチャンネルも鳴る所では、同じ種類で最上位のチャンネルのセットで独自のヒットサウンドを加えます。単独では { $file } を鳴らします。
channel-stacked-drop-help = 上位のチャンネルも鳴る所では、このチャンネルは省かれます。単独では { $file } を鳴らします。
channel-stacked-mix-help = 上位のチャンネルも鳴る所では、音が最上位チャンネルのカスタムサンプルに焼き込まれ、自分のヒットサウンドを付けません。そのため、ビートマップのヒットサウンドを無効にしたプレイヤーに、スキンの whistle や clap が紛れて聞こえることはありません。カスタムインデックスが増えることがあります。単独では { $file } を鳴らします。
channel-stacked-top = 最上位のチャンネルの上には何もないため、常に自分のスロットで鳴ります。ルールを付けるには下へ移動してください。
channel-level = レベル
channel-volume = 音量
channel-level-curve-add = 音量カーブ
channel-level-curve-edit = 音量カーブを編集
channel-level-curve-hide = 完了
channel-level-curve-hint = このチャンネルの音量カーブをヒット音量レーンに表示します。各ミックスでの比率を、音量に対するパーセントで表します
channel-level-curve-remove = 音量カーブを削除し、チャンネルを常に設定した音量で鳴らします
channel-level-curve-help = ヒット音量と同じようにレーンにポイントを追加します。カーブはミックス内でのこのチャンネルの比率を変え、新しいミックスごとにカスタムインデックスが増えることがあります。グリーンラインの音量は引き続きヒット音量に従います。
channel-listening = リスニング
channel-mute = ミュート
channel-solo = ソロ
channel-listening-help = ミュートとソロは編集中の聞こえ方だけを変えます。ミュート中のチャンネルもエクスポートされます。
channel-appearance = 外観
channel-name = 名前
channel-colour = 色
channel-delete = チャンネルを削除
channel-delete-hint = このチャンネルとすべてのヒットを削除します (元に戻すで復帰可能)
channel-sample = サンプル
channel-plays = 再生音
channel-skin-sample-hint = スキンフォルダーのサンプル
channel-preview = 試聴
channel-preview-hint = このチャンネルのサンプルを 1 回再生
channel-choose-file = ファイルを選択…
channel-choose-file-hint = 音声ファイルを選択します。ブラウザーからチャンネルへドラッグすることもできます
channel-use-skin = スキンサンプルを使用
channel-use-skin-hint = カスタムファイルを解除し、下のスロットのスキンサンプルを再生します
channel-sound = サウンド
channel-no-sound = サウンド未設定です。キーサウンドキットを選択するか、ブラウザーからドラッグ、または SoundFont プリセットを選択してください。
channel-missing-keys = このサウンドにサンプルがないキー上のノートが { $count } 個あります (無音になります)。
channel-change-kit = キットを変更
channel-kit = キット
channel-soundfont-preset = SoundFont プリセット
channel-keys = キー数
channel-keys-count = { $count } キー
channel-keys-lengths = { $count } キー · { $lengths } 種類の長さ
channel-middle-c = 中央 C
channel-play-middle-c = このキットで中央 C (MIDI 60) を再生
channel-play-nearest-c = このキットには中央 C がありません。最も近い { $note } (MIDI { $key }) を再生
channel-no-keys = この設定では有効なキーがありません
channel-middle-c-help = このキットのファイル名で中央 C を表す音名です。A1〜C9 の 88 鍵は C5 (FL Studio)、A0〜C8 は C4 です。変更するとキットのファイルがオクターブ単位で移動し、ノート位置は維持されます。
channel-midi-numbered = ファイルが MIDI 番号で命名されているため、中央 C の設定は不要です。
channel-by-note-length = ノートの長さに合わせる
channel-variant = { $variant } ({ $length } ms)
channel-length = 長さ
channel-by-note-length-help = 各ノートの長さ以上のうち最も短いバリエーション (なければ最長) を再生します。
channel-cut-at-end = ノート終端でカット
channel-cut-at-end-on = 各ノートは 125・250・500・1000・2000・4000 ms に切り上げた長さで短いフェードとともに停止します。それ以上長いノートやサンプルより長いノートは最後まで再生されます。
channel-cut-at-end-off = osu! の通常のヒットサウンドと同様に、ノートの長さに関係なくサンプルを最後まで再生します。
channel-soundfont = SoundFont
channel-preset = プリセット
channel-preset-hint = この SoundFont の別のプリセットを選択
channel-soundfont-not-listed = 別のプリセットを選ぶには、アプリ設定にこの SoundFont を追加してください。
channel-render-velocity = 出力ベロシティ
channel-render-velocity-help = すべてのノートをこのベロシティでレンダリングします。各ノートのベロシティはヒット音量として反映されるため、二重に掛かることはありません。
channel-pick-colour = 任意の色を選択
channel-index-cost =
    { $change ->
        [more] カスタムインデックス +{ $count }（{ $from } → { $to }）
        [fewer] カスタムインデックス −{ $count }（{ $from } → { $to }）
       *[same] カスタムインデックスは増えません（{ $to }）
    }

## Difficulty review: rules for one difficulty

rules-export = エクスポート
rules-include = この難易度をエクスポートに含める
rules-match-within = 一致許容範囲
rules-match-within-help = オブジェクトからこの時間以内にあるヒットを、そのオブジェクトに重なったものとみなします。
rules-empty-objects = 空オブジェクト
rules-project-fallback = プロジェクトのフォールバック
rules-empty-objects-help = ヒットが配置されていないオブジェクトを補完するチャンネルです。プロジェクト全体のフォールバックは「ファイル › プロジェクト設定」で設定します。
rules-slider-ticks = スライダーティック
rules-ticks-leave = 変更しない
rules-ticks-leave-hint = この難易度ではスライダーティック上のヒットを無視します
rules-ticks-custom = カスタムサウンド
rules-ticks-custom-hint = スライダーティック上のヒットをカスタム slidertick サンプルにします
rules-slider-ends = スライダー終端
rules-mute-ends = ヒットがない終端をミュート
rules-mute-ends-help = ヒットがなく、選択したスナップ上にあるスライダー終端を無音化します。
rules-shortest-slider = 最短スライダー長
rules-beats-suffix = {" 拍"}
rules-spinners = スピナー
rules-mute-spinners = スピナー終端もミュート
rules-snaps-to-test = 判定するスナップ
rules-snaps-invalid = 1, 2, 4 のようにスナップ分割数をカンマ区切りで入力してください。
rules-snaps-help = 判定する順序でスナップ分割数を指定します。最初に一致したスナップで決まります。
rules-mute-on = ミュート間隔
rules-muted-set = ミュート用セット
rules-muted-index = ミュート番号
rules-set-index = 指定
rules-muted-volume = ミュート音量
rules-ends-muted-now = 現在 { $count } 個の終端をミュート中

## Difficulty review: Selected slider body (D-144, D-147, D-148)

body-mixed = 混在
body-project-default = プロジェクト既定
body-skin-default = スキン既定
body-silent-blank = 無音 (ブランク)
body-custom-file = カスタムファイル
body-from-override = 上書き
body-from-project-default = プロジェクト既定
body-from-mapset = マップセット
body-silent-from = 無音 ({ $from })
body-file-from = { $file } ({ $from })
body-file-gain-from = { $file } { $volume }% ({ $from })
body-selected-one = 選択中のスライダーボディ · { $time }
body-selected-many = 選択中のスライダーボディ ({ $count })
body-play-slide = スライドサンプルを再生
body-play-whistle = ホイッスルサンプルを再生
body-set-sample = { $set } · { $sample }
body-whistle-sample = Whistle · { $sample }
body-count-custom = カスタム { $count }
body-count-silent = 無音 { $count }
body-count-whistle = Whistle { $count }
body-auto-set = 自動 ({ $set })
body-sample-set = サンプルセット
body-whistle = Whistle
body-play-whistle-check = sliderwhistle を再生
body-play-whistle-mixed = sliderwhistle を再生 (混在)
body-play-whistle-in-osu = sliderwhistle を再生 (.osu でオン)
body-slide-sample = スライドサンプル
body-whistle-sample-row = ホイッスルサンプル
body-play-sample = サンプルを再生
body-choose = 選択…
body-currently = 現在: { $sample }
body-clear-override = 上書きを解除

## Difficulty review: the list of changes from the base layer

change-removed-channel = 削除されたチャンネル
change-whole-difficulty = 難易度全体
change-span = { $start }–{ $end }
change-added = { $time } に { $channel } を追加
change-removed = { $time } の { $channel } を削除
change-muted = { $channel } をミュート ({ $span })
change-replaced = { $channel } を { $other } で置換 ({ $span })
change-body-whistle-file = whistle: { $file }
change-slider-body = { $time } のスライダーボディ ({ $set } { $sounds ->
        [slide-whistle] slide + whistle
       *[slide] slide
    })
change-slider-body-files = { $time } のスライダーボディ ({ $set } { $sounds ->
        [slide-whistle] slide + whistle
       *[slide] slide
    } · { $files })

## Channel rack (D-61, D-115, D-124): drops, Add channel, and the lane headers

rail-instrument-no-sample = インストゥルメントチャンネルはキットまたは SoundFont プリセットを再生します。サンプルはサンプルチャンネルか「チャンネルを追加」にドロップしてください
rail-drop-into = ドロップして { $channel } にサンプルを読み込む
rail-drop-samples-where = サンプルチャンネルまたは「チャンネルを追加」にサンプルをドロップしてください
rail-kit-on-add-channel = キットを「チャンネルを追加」にドロップするとインストゥルメントチャンネルを作成します
rail-add-channel = チャンネルを追加
rail-add-instrument-hint = キットまたは SoundFont からインストゥルメントチャンネルを追加
rail-drop-channel-each = ドロップしてサンプルごとにチャンネルを作成
rail-add-channel-hint = チャンネルを追加します。サンプルやキーサウンドキットをドロップして作成できます。右クリックでインストゥルメントを追加
rail-new = 新規
rail-channels = チャンネル
rail-priority-hint = 行の順序が優先度です。同じヒットでチャンネルが重なると、上の行のサンプルセットが優先されます。ドラッグして並び替え
rail-fit = 曲全体を表示
rail-zoom-in = 拡大
rail-zoom-out = 縮小
rail-follow = 再生中に再生ヘッドを追従
rail-show-waveform = 楽曲の波形を表示
rail-listen-to = 再生ソース
rail-stem-waveform = ドラムステム波形
rail-song-waveform = 楽曲波形
rail-song = 楽曲
rail-song-hint = ヒットサウンドの背景で楽曲全体を再生
rail-stem = ステム
rail-stem-hint = ヒットサウンドの背景でドラムステムのみを再生
rail-no-stem-hint = ドラムステムがありません。クリックして楽曲から分離するか、ステムをインポートします
rail-drum-stem = ドラムステム
rail-separating = ドラムを分離中…
rail-cancel = キャンセル
rail-separate = 楽曲からドラムを分離
rail-no-runtime = { $os ->
    [windows] hitsounds-rs と同じ場所に ONNX Runtime (onnxruntime.dll) が見つかりません。
    [macos] hitsounds-rs 内に ONNX Runtime (libonnxruntime.dylib) が見つかりません。
   *[other] hitsounds-rs と同じ場所に ONNX Runtime (libonnxruntime.so) が見つかりません。
}
rail-set-up-model = ドラムモデルをセットアップ…
rail-set-up-model-hint = アプリ設定の「セットアップ・ライブラリー」を開いてドラムモデルを作成
rail-import-stem = ドラムステムをインポート…
rail-hit-volume = ヒット音量
rail-level-title = { $channel } の音量カーブ
rail-level-note = ミックス内の比率・インデックスが増えることがあります
rail-level-done = 完了
rail-level-done-hint = ヒット音量の表示に戻ります
rail-own-curve = この難易度固有のカーブ
rail-shared-curve = すべての難易度で共通のカーブ
rail-use-shared = 共通を使用
rail-use-shared-hint = この難易度固有の音量カーブを破棄し、再び共通カーブに従います
rail-guide = ガイド
rail-guide-off = オフ
rail-guide-hint = ガイド: ベースレイヤーの編集時に、別難易度のオブジェクト位置を読み取り専用で表示します
rail-clips = クリップ
clips-strip = クリップ
clips-strip-hint = パターンクリップはドラムパターンをタイムライン上で繰り返します。パターンを編集すると、そのクリップがすべて更新されます。
clips-do-place = ここにパターンを配置
clips-clip-hint = { $pattern } のクリップ
clips-clip-overlap-hint = { $pattern } のクリップ。別のクリップと重なっているため、そこではヒットが混ざります
clips-do-move = 移動します。端をドラッグすると伸ばせます
clips-do-edit = パターンを編集
clips-edit-pattern = パターンを編集…
clips-edit-named = { $pattern } を編集…
clips-duplicate = すぐ後ろに複製
clips-make-unique = 独立させる
clips-copy-name = { $pattern }（コピー）
clips-unlink = ヒットに変換
clips-unlink-hint = クリップを削除し、ヒットは通常のヒットとして残します
clips-delete = クリップを削除
clips-place = パターンを配置
clips-unused = 未配置
clips-delete-named = { $pattern } を削除
pattern-default-name = パターン { $number }
pattern-title = パターン
pattern-name = 名前
pattern-length = 長さ
pattern-beats = { $count } 拍
pattern-snap = スナップ
pattern-no-channels = パターンにはサンプルチャンネルのヒットが入ります。先にチャンネルを追加してください。
pattern-used-by =
    { $count ->
        [0] まだどのクリップも使っていません。クリップ欄を右クリックして配置します。
       *[other] { $count } 個のクリップが使用中です。ここでの変更はすべてに反映されます。
    }
pattern-delete = パターンとそのクリップをすべて削除
pattern-cell = { $channel }、{ $beat } 拍目、{ $step } ステップ目
pattern-hidden-steps =
    { $count ->
       *[other] { $count } 個のステップが { $snap } より細かいスナップにあり、表示されていません。細かいスナップを選ぶと表示されます。
    }
rail-objects = オブジェクト
rail-legend-tick = カスタムサウンド付きスライダーティック
rail-legend-empty = 空: ヒットサウンドが配置されていません
rail-legend-muted = ミュートされたスライダー終端
rail-legend-fallback = フォールバック: フォールバックチャンネルで補完
rail-legend-matched = 一致: ヒットが配置されています

## Channel rack rows: drag handle, mute light, solo, volume knob, slot chip, name plate

rail-reorder = { $channel } を並び替え
rail-reorder-hint = ドラッグして優先度を変更します。同じヒットで重なると上の行が優先されます
rail-row-height = 行の高さ
rail-row-height-value = 行の高さ: { $height } pt
rail-do-resize = 行の高さを変更
rail-do-reset-height = 既定の高さに戻す
rail-group-fold = { $group } を折りたたむ
rail-group-unfold = { $group } を展開
rail-group-hint = グループは行を隠すだけです。音、優先度、エクスポートは変わりません
rail-group-reorder-hint = ドラッグしてグループ全体を移動します。同じヒットで重なると上の行が優先されます
rail-drop-into-group = ドロップしてチャンネルを { $group } に移動
rail-drop-to-join = ドロップで { $group } に入れる
rail-drop-to-leave = ドロップで { $group } から出す
rail-do-fold = 折りたたむ／展開
rail-fold = 折りたたむ
rail-unfold = 展開
rail-ungroup = グループ解除
rail-new-group = 新しいグループに入れる
rail-new-group-name = グループ { $number }
rail-remove-from-group = グループから外す
rail-move-to-group = グループへ移動
rail-mute-channel = { $channel } をミュート
rail-muted-hint = リスニング時にミュート中 (エクスポートには影響しません)
rail-audible = 再生中
rail-do-mute = ミュート
rail-do-solo = ソロ
rail-solo-channel = { $channel } をソロ
rail-solo-letter = S
rail-solo-hint = ソロ: このチャンネルだけを聴く
rail-volume-of = { $channel } の音量
rail-channel-volume = チャンネル音量 { $volume }%
rail-do-change = 変更
rail-do-fine = 微調整
rail-do-reset = リセット
rail-slot-of = { $channel } のヒットサウンドスロット
rail-plays-as = osu! では { $file } として再生
rail-do-choose-slot = サンプルセットと音種を選択
rail-do-select = 選択
rail-do-rename = 名前を変更
rail-do-menu = メニュー
rail-merged-label = { $channel } の { $count } 件のヒットが別サンプルセットへ統合されました
rail-merged-hint = セット統合: { $channel } の { $count } 件のヒットが上位チャンネルのサンプルセットで再生されます
rail-do-next = 次へ移動
rail-no-instrument = キット・SoundFont 未設定
rail-kit-named = キット { $kit }
rail-skin-sample = スキンサンプル
rail-sample = サンプル
rail-slot-shared = { $file } · 他の使用チャンネル: { $channels }
rail-slot-help = 行がサンプルセット、列が音種です。このスロットへエクスポートされます。

## Add channel menu (D-115, D-155), kit and SoundFont menus, channel context menu

rail-sample-channel = サンプルチャンネル
rail-instrument-from-kit = キットからインストゥルメント
rail-instrument-from-soundfont = SoundFont からインストゥルメント
rail-no-kits = ライブラリーフォルダーにキットがありません
rail-choose-folder = フォルダーを選択…
kit-keys = { $count } キー
kit-keys-range = { $count } キー · { $low }–{ $high }
kit-lengths = { $keys } · { $count } 種類の長さ
rail-no-soundfonts = SoundFont がまだありません
rail-presets = プリセット { $count } 件
rail-add-soundfont = SoundFont を追加…
rail-preview-sample = サンプルを試聴
rail-choose-sample = サンプルファイルを選択…
rail-choose-sample-whole = カットせずに選び直す…
rail-choose-sample-whole-hint = 無音を残したままサンプルを読み込みます。静かな頭や余韻が大事な音に
rail-use-skin-sample = スキンのサンプルを使用
rail-rename = 名前を変更
rail-open-piano = ピアノロールを開く
rail-move-up = 上へ移動 (優先度を上げる)
rail-move-down = 下へ移動 (優先度を下げる)
rail-this-difficulty = この難易度
rail-mute-in = { $difficulty } でミュート
rail-replace-in = { $difficulty } で置換…
rail-whole-difficulty = 難易度全体
rail-selected-range = 選択中の時間範囲  { $start } – { $end }
rail-add-here = ここに { $channel } を追加
rail-add-another-here = ここに別のチャンネルを追加
rail-slider-body-sound = スライダーボディ音
rail-slider-body-at = { $time } のスライダーボディ
rail-selected-slider-bodies = 選択中のスライダーボディ ({ $count } 個)
rail-slide = Slide
rail-slide-and-whistle = Slide と Whistle
rail-custom-slide = カスタム slide サンプル…
rail-custom-whistle = カスタム whistle サンプル…
rail-silent-slide = 無音 slide
rail-audio-only = ここにドロップできるのは音声ファイル (WAV・OGG・MP3・FLAC) のみです
rail-one-sample = 1 チャンネルに読み込めるサンプルは 1 つだけのため、最初のファイルを { $channel } に読み込みました。複数をまとめて作成するには「チャンネルを追加」にドロップしてください
rail-reset-row-height = 行の高さをリセット
rail-state-drop = 同時に鳴るヒット: 鳴らさない
rail-state-mix = 同時に鳴るヒット: ミックス
rail-state-curve = 音量カーブあり

## Browser dock (D-61, D-99, D-114, D-124)

browser-add-folder-first = 先にサンプルフォルダーを追加してから、ファイルをドロップしてコピーしてください
browser-no-folders = サンプルフォルダーがまだありません
browser-no-folders-help = ヒットサウンドサンプルを保存しているフォルダーを追加すると、ここで試聴してチャンネルへドラッグできます。
browser-add-folder = フォルダーを追加…
browser-search = サンプルを検索
browser-help = サンプルをクリックで試聴
browser-preview-selected = 選択中のサンプルを試聴
browser-load-into = { $channel } に読み込む
browser-load-into-hint = 選択中のチャンネルのサンプルをこのファイルに置き換えます
browser-new-channel = 新規チャンネル
browser-new-channel-hint = このサンプルを再生する新しいチャンネルを作成します
browser-drop-on-folder = フォルダーにドロップしてファイルをコピー
browser-reading = フォルダーを読み込み中…
browser-no-match = 一致するサンプルがありません。
browser-drop-into = ドロップして { $folder } にコピー
browser-kit-hint = キーサウンドキット  ·  { $summary }
browser-do-select-open = 選択して開く
browser-do-select = 選択
browser-do-use-kit = このキットを使う
browser-do-drop-kit = 「チャンネルを追加」またはインストゥルメントチャンネルにドロップ
browser-do-preview = 試聴
browser-do-load = 選択中のチャンネルに読み込む
browser-do-drop-sample = チャンネルにドロップ
browser-matches = { $count } 件一致
browser-scanning = スキャン中… { $count } ファイル
browser-checking = 確認中…
browser-stopped = { $count } ファイルで停止
browser-stop = スキャンを停止
browser-resume = 再スキャン
browser-recent = 最近使用
browser-favourites = お気に入り
browser-show-all = すべて表示 ({ $count })
browser-add-favourite = お気に入りに追加
browser-remove-favourite = お気に入りから削除
browser-remove-recent = 最近使用から削除
browser-clear-recent = 最近使用をクリア
browser-search-in = このフォルダー内を検索
# The search box's chip while a search is kept to one folder.
browser-scope = { $folder } 内
browser-clear-scope = ライブラリー全体を検索
browser-show-in-folder = フォルダー内で表示
browser-reveal = { $os ->
    [windows] エクスプローラーで表示
    [macos] Finder で表示
   *[other] ファイルマネージャーで表示
}
browser-rescan-folder = このフォルダーを再スキャン
browser-remove-folder = ライブラリーから削除
browser-collapse-all = すべてのフォルダーを閉じる
browser-folder = フォルダー
browser-folder-files = オーディオファイル { $count } 個
browser-do-open = 開く・閉じる
browser-do-subtree = 中身をすべて開く・閉じる
browser-do-menu = その他の操作
browser-do-paste = コピーしたファイルをここに貼り付け
browser-preview-kit = このキットを試聴 (中央 C 付近の数音)
browser-use-on = { $channel } で使用
browser-use-on-hint = 選択中のインストゥルメントチャンネルのノートをこのキットで再生します
browser-new-instrument = 新規インストゥルメントチャンネル
browser-new-instrument-hint = このキットを再生するインストゥルメントチャンネルを作成します

## Mixer (D-61) and listening levels (D-77)

mixer-empty = チャンネルを追加するとミキサーストリップが表示されます。
mixer-fader-of = { $channel } のフェーダー
mixer-channel-volume = { $channel } 音量 { $volume }%
mixer-mute-letter = M
mixer-mute-hint = リスニング時にミュート (エクスポートには影響しません)
mixer-listening = リスニング
mixer-all-muted = 全チャンネルをミュート中
mixer-not-exported = エクスポート対象外
mixer-listening-hint = osu! の音量設定に相当するリスニング音量です。ここでの聞こえ方のみが変わります
mixer-master = マスター
mixer-music = 音楽
mixer-effects = 効果音
mixer-level-volume = { $level }音量
mixer-level-value = { $level }音量値
mixer-level-at = { $level }音量 { $volume }%
mixer-master-hint = マスター音量 { $volume }%: 再生されるすべての音
mixer-music-hint = 音楽音量 { $volume }%: 楽曲またはドラムステム
mixer-effects-hint = 効果音音量 { $volume }%: ヒットサウンドとサンプル試聴
mixer-do-type = 値を入力
mixer-mute-music = 音楽をミュート
mixer-mute-music-hint = リスニング時に音楽をミュート
mixer-mute-all = 全チャンネルをミュート
mixer-mute-all-hint = リスニング時に全チャンネルをミュート (各チャンネルのミュート・ソロ設定は維持されます)
mixer-at-playhead = 再生ヘッド位置
mixer-hit-volume-hint = 再生ヘッド位置のヒット音量カーブ値です。タイムラインのヒット音量レーンで描画できます

## Timeline lanes, painted (D-44, D-154)

lane-waveform-hidden = 波形を非表示中
lane-no-hits = ヒットがまだありません。ステップをクリックして配置するか、Space キーでまず試聴しましょう。
lane-no-waveform = 波形を利用できません
lane-volume-empty-click = すべてのヒットが最大音量です。クリックして音量ポイントを追加
lane-volume-empty-ctrl-click = すべてのヒットが最大音量です。{ $ctrl }+クリックして音量ポイントを追加
lane-guide-off = ガイドオフ

## SoundFont preset picker (D-116)

presets-title = プリセットを選択
presets-help = { $soundfont } · { $target }。プリセットの各ノートは初めて必要になったときにレンダリングされます。
presets-search = 名前または番号で検索 (例: piano、48)
presets-not-listed = この SoundFont はアプリ設定から削除されています。
presets-no-match = 一致するプリセットがありません。
presets-track-program = { $preset }  (トラックのプログラム)

## Piano roll (D-97, D-106, D-117)

piano-no-sound = サウンド未設定
piano-keysound-kit = キーサウンドキット
piano-named-kit = { $kit } キット
piano-soundfont-preset = SoundFont { $soundfont } · { $preset }
piano-fold = 折りたたみ
piano-fold-hint = 折りたたみ: このチャンネルで使用中のキーのみを表示
piano-remove-only = { $difficulty }: モーメントの削除のみ可能
piano-not-heard = ここでは鳴りません
piano-hollow-hint = 中抜きのノートは選択した難易度にオブジェクトがないため、そこでは再生されません
piano-objects-none = なし
piano-check-against = 参照難易度
piano-check-against-hint = 参照難易度: オブジェクトをガイド線として表示する難易度です。ノートはすべての難易度共通で 1 度だけ作成しますが、実際に鳴るのはオブジェクトが重なる位置のみです
piano-key = { $note } (MIDI { $key })
piano-key-no-sample = { $note } (MIDI { $key }): このキーのサンプルがありません
piano-do-play = 再生
piano-do-scroll-keys = 鍵盤をスクロール
piano-group = 選択したノートをモーメントにグループ化
piano-delete-selected = 選択したノートを削除
piano-cut-selected = 選択したノートを切り取り
piano-copy-selected = 選択したノートをコピー
piano-paste-at-playhead = 再生ヘッドの位置にノートを貼り付け
piano-place-at-playhead = 再生ヘッドの位置にノートを配置
piano-remove-moments = ここでのモーメントを削除
piano-select-all = すべてのノートを選択
piano-velocity = ベロシティ
piano-velocity-value = ベロシティ { $velocity }%
piano-note-velocity = { $time } の { $note }: { $velocity }%
piano-note = { $time } の { $note }、{ $length } ms、{ $velocity }%
piano-key-at = { $time } の { $note }
piano-key-at-no-sample = { $time } の { $note }: このキーのサンプルがありません
piano-this-difficulty = この難易度
piano-edited-on-base = { $difficulty }: ノートはベースレイヤーで編集します
piano-do-remove-moment = モーメントを削除
piano-do-set-velocity = ベロシティを設定
piano-do-draw-line = 直線を描画
piano-do-delete-notes = ノートを削除
piano-do-paint = 各スナップにノートを連続配置
piano-do-resize = 長さを変更
piano-do-place-note = ノートを配置
piano-do-select-notes = ノートを選択
piano-notes-copied = hitsounds-rs: ノート { $count } 個
piano-group-needs-two = グループ化するには 2 つ以上のノートを選択してください
piano-nothing-to-group = グループ化できるノートがありません
piano-grouped = { $notes } 個のノートを { $count } 個のモーメントにグループ化しました
piano-no-instruments = インストゥルメントチャンネルがまだありません
piano-no-instruments-help = インストゥルメントチャンネルはキーサウンドキットまたは SoundFont プリセットでノートを演奏します。新規作成するか MIDI ファイルをインポートしてください:
piano-new-from-kit = キットから新規インストゥルメント
piano-new-from-soundfont = SoundFont から新規インストゥルメント
piano-drag-kit-help = ブラウザーから「チャンネルを追加」へキットをドラッグしても作成できます。
piano-pick-instrument = 選択中のチャンネルはサンプルチャンネルです。ノートを編集するインストゥルメントチャンネルを選択してください:
piano-no-notes = ノートがまだありません。描画ツールでクリックして配置してください。
piano-no-notes-diff = このチャンネルにノートはありません。ノートはベースレイヤーで描画します。
piano-diff-strip = ノートはベースレイヤーで編集します。「{ $difficulty }」ではモーメントの削除のみ行えます。

## MIDI import tab (design.md §12.9 to §12.11, D-118)

midi-advanced = スナップ・グループ化・ベロシティ
midi-snap-to-grid = ビートグリッドにスナップ
midi-snap-to-grid-hint = 許容範囲内にある各ノート・和音を最も近い 1/1〜1/16 ティックに吸着します
midi-tolerance = 許容範囲
midi-grouping = グループ化
midi-leniency = 許容幅
midi-grouping-help = この範囲内にあるノート同士を、エクスポート時と同じく最上位チャンネルのノート時刻で 1 つのモーメントにまとめます。数 ms ずれた和音もすべての難易度で同じオブジェクトに乗ります。0 でオフ。
midi-scale-velocity = 最大のノートが 100% になるようスケーリング
midi-velocity-help = ノートのベロシティはヒット音量に反映されます。ドラムヒットはチャンネル音量を維持します。
midi-see-summary = 警告 { $count } 件: 末尾の「サマリー」を確認してください
midi-totals = 新規チャンネル { $channels } 件 · ヒット { $hits } 件 · ノート { $notes } 個
midi-file = ファイル
midi-editing-link = リンク済みファイルの設定を編集中です。「適用」すると変更点のみが再読み込みされ、アプリ内での編集は維持されます。
midi-ticks-per-beat = { $count } ティック/拍
midi-smpte = SMPTE { $fps } fps × { $per-frame }
midi-file-info = フォーマット { $format } · { $tracks } トラック · ノート { $notes } 個 · 長さ { $length }
midi-file-timing = テンポ変更 { $tempos } 回 · 拍子 { $signatures } 件 · { $division }
midi-timing = タイミング
midi-absolute = 絶対時刻
midi-absolute-hint = 絶対時刻: MIDI 自身のテンポマップを使用 (楽曲と同期済みの DAW プロジェクト向け)
midi-map-timing = マップのタイミング
midi-map-timing-hint = マップのタイミング: アンカーを基準に MIDI の拍をマップのレッドラインへ当てはめます
midi-map-timing-smpte = マップのタイミングには拍情報が必要ですが、このファイルは SMPTE フレーム基準です
midi-offset = オフセット
midi-offset-help = 楽曲を再生しながらノートが合うまで微調整してください。入力欄にフォーカス中は矢印キーで 1 ms、{ $shift } 併用で 10 ms 動かせます。
midi-align-first-note = 最初のノートを再生ヘッドに合わせる
midi-anchor = アンカー
midi-bar = 小節
midi-beat = 拍
midi-on-map-time = マップ時刻
midi-set-to-playhead = 再生ヘッドに設定
midi-anchor-help = MIDI のその小節・拍がこのマップ時刻に配置され、以降の四分音符はマップのレッドラインの 1 拍として進みます。
midi-mapping = マッピング
midi-mapping-help = ドラム音および楽器ごとに 1 行表示されます。ドラム行にブラウザーのサンプルをドロップするか、楽器行にキットを選択・ドロップすると、新規チャンネルでその音が鳴ります。
midi-saved-mapping = 保存済みマッピング
midi-saved-map-none = なし
midi-save-as = 名前を付けて保存
midi-name-mapping = マッピング名を入力
midi-skip = スキップ
midi-deleted-channel = 削除されたチャンネル
midi-new-sample-channel = 新規サンプルチャンネル
midi-notes = ノート { $count } 個
midi-row-info-key = トラック { $track } · チャンネル { $channel } · キー { $low } · ベロシティ { $vlow }–{ $vhigh }
midi-row-info-keys = トラック { $track } · チャンネル { $channel } · キー { $low }–{ $high } · ベロシティ { $vlow }–{ $vhigh }
midi-instrument-locked = ノートはベースレイヤーにインポートされます。難易度タブではドラムのみがその難易度のヒットとしてインポートされます。
midi-no-sound = サウンド未設定: キットまたは SoundFont を選択
midi-as-drums = このトラックをドラムとして扱う
midi-as-drums-hint = チャンネル 10 のようにキーごとに 1 行へ分割します
midi-as-instruments = このトラックを楽器として扱う
midi-drop-sample-drum = サンプルをドラム行にドロップ
midi-drop-kit-instrument = キットを楽器行にドロップ
midi-summary = サマリー
midi-skipped = スキップした音のノート { $count } 個を除外
midi-chords-grouped = { $count } 個の和音をグループ化 (最大幅 { $widest } ms)
midi-off-grid = グリッド外のノート { $count } 個を元の位置のまま保持
midi-outside-song = 楽曲範囲外のノート { $count } 個を除外
midi-duplicates-merged = 重複 { $count } 件を統合
midi-out-of-range = キットにサンプルがないキーのノート { $count } 個
midi-on-no-object = { $difficulty } でオブジェクトがなく再生されないモーメント { $count } 件
midi-custom-indices = カスタムインデックス: 現在 { $before } 件 → インポート後 { $after } 件
midi-red-line-off-beat = { $time } のレッドラインが拍上にありません
midi-keep-linked = リンクを維持
midi-link-one-off = 難易度へのインポートは 1 回限りです。リンクを維持できるのはベースレイヤーへのインポートのみです。
midi-link-reload = ファイルが更新されると、変更点のみを反映する再読み込みが提案されます。
midi-apply = 適用
midi-import = インポート

## Hitsound import tab (design.md §13, D-138)

hsimport-reason-wrong-set = { $expected } の { $sound } が { $got } で再構築されます
hsimport-reason-missing = ここで音が 1 つ不足しています
hsimport-reason-extra = ここで余分な音が鳴ります
hsimport-reason-unmuted = 無音の hitnormal がスキン hitnormal として再構築されます
hsimport-mixes-title = ミックス ({ $count })
hsimport-rebuild-exactly = { $total } 件中 { $matched } 件のヒットが完全に再現されます
hsimport-new-channels = 新規チャンネル { $count } 件
hsimport-reused = 再利用 { $count } 件
hsimport-hits = ヒット { $count } 件
hsimport-overrides = オーバーライド { $count } 件
hsimport-slider-bodies = スライダーボディ { $count } 個
hsimport-source = ソース
hsimport-choose-osu = .osu を選択…
hsimport-mania-layers = { $mode } レイヤー
hsimport-source-help = 合成済みサンプルは分解されます。ミックスに含まれていた各音が独自スロットのチャンネルになり、エクスポート時に追加したキーサウンドと合わせて再び合成されます。
hsimport-override-diffs = 他難易度からのオーバーライド
hsimport-override-diffs-count = 他難易度からのオーバーライド ({ $count })
hsimport-override-diffs-help = ベース難易度との差分を難易度別オーバーライドとして取り込むヒットサウンド済み難易度にチェックを入れてください。未ヒットサウンド難易度は外したままにします。
hsimport-added = +{ $count } 追加
hsimport-removed = −{ $count } 削除
hsimport-custom-volume = 個別音量
hsimport-matches-base = ベースと一致
hsimport-diff-only-channels = ベースヒットを持たない難易度専用チャンネルを { $count } 件追加 (オーバーライド専用)
hsimport-home-alone = { $slot } で単独 { $count } 回
hsimport-home-moved = { $set } へ移動 { $count } 回
hsimport-home-guessed = 推定: 単独再生なし、{ $set } ミックス内で { $count } 回
hsimport-home-skin = スキンの音
hsimport-home-chosen = 手動設定
hsimport-sounds = サウンド
hsimport-sounds-help = 音ごとに 1 行、ラック順に表示されます。サンプルセット統合時は上の行が優先されます。ホームスロットや順序の変更、同一音の統合を行えます。
hsimport-merged-into = { $from } を { $into } に統合済み
hsimport-play-sound = この音を再生
hsimport-lower = 優先度を下げる
hsimport-higher = 優先度を上げる
hsimport-keep-place = 「既存チャンネルを並び替える」がオンでない限り、既存チャンネルの位置は維持されます
hsimport-channel-volume = チャンネル音量
hsimport-in-mixes = { $home } · ミックス { $count } 件で使用
hsimport-unresolved = 未分解: 単独で鳴ったことのない音を含むため、そのまま保持されます
hsimport-off-volume = ミックス内で別音量だったヒット { $count } 件は { $volume }% で再現されます
hsimport-skin-own-set = スキン音は自身のセットに固定されます
hsimport-reused-own-slot = 再利用チャンネルは自身のスロットを維持します
hsimport-add-to = { $channel } に追加
hsimport-add-to-slot = { $channel } ({ $slot }) に追加
hsimport-merge-into = 統合先…
hsimport-mixes-help = 各ミックスファイルと分解後の構成音です。元ファイルと再構築音を聴き比べて分解結果を確認できます。
hsimport-rebuilt = 再構築
hsimport-rebuilt-hint = 分解したパーツを再ミックスして再生
hsimport-original = オリジナル
hsimport-original-hint = 元のファイルをそのまま再生
hsimport-mix-parts = = { $parts } · 残留 { $left }%
hsimport-channel-order = チャンネル順
hsimport-reorder = インポートの優先度に合わせて既存チャンネルを並び替える
hsimport-reorder-help = 再利用チャンネルの現在位置がインポートの統合順と合いません。オンにすると、他のチャンネルを残したまま再利用・新規チャンネルを計画通りの優先度順へ並べます。
hsimport-replace-volume = ヒット音量カーブを難易度のグリーンラインで置き換える
hsimport-no-curve = すべてのヒットが 100% のため、取り込むカーブはありません。
hsimport-no-curve-clears = すべてのヒットが 100% です。置き換えるとプロジェクトのカーブがクリアされます。
hsimport-volume-points = グリーンラインから音量ポイント { $count } 個を作成します。
hsimport-volume-points-replace = グリーンラインから音量ポイント { $count } 個を作成します (プロジェクトにはすでにカーブがあります)。
hsimport-slider-bodies-title = スライダーボディ
hsimport-import-bodies = カスタムスライダーボディとティック音をインポート
hsimport-bodies-detail = スライダーボディ { $count } 個 (カスタムファイル { $files } 件) を難易度別スライダーボディ上書きとしてインポートします。
hsimport-tick-file-detail = 統一されたカスタムスライダーティックファイルは「プロジェクト設定 › スライダーサウンド」へインポートされます。
hsimport-thresholds = 分解しきい値
hsimport-same-sound = 同一音判定
hsimport-most-left-over = 最大残留率
hsimport-faintest-part = 最小成分比
hsimport-thresholds-help = この相関係数以上の 2 ファイルを同一の音とみなします。ミックスは残留エネルギーがこの値以下の場合のみ分解されます。変更すると再解析され、上の選択がリセットされます。
hsimport-guessed = 単独再生のない音 { $count } 件のサンプルセットを推定しました
hsimport-kept-whole = 単独再生のない音を含むため、ミックス { $count } 件を分解せず保持しました
hsimport-off-volume-summary = ミックス内で別音量だったヒット { $count } 件はチャンネル音量で再現されます
hsimport-broken = { $above } を常に { $below } より上位にできません ({ $count } 箇所)
hsimport-and-more = ほか { $count } 件
hsimport-mute-slides = すべてのスライダーインデックスで slide が無音のため、エクスポート時も無音化されます
hsimport-mute-ticks = すべてのスライダーインデックスで tick が無音のため、エクスポート時も無音化されます
hsimport-bodies-will-import = スライダーボディ { $count } 個 (カスタムファイル { $files } 件) が難易度別上書きとしてインポートされます
hsimport-ticks-not-imported = スライダーティック音 { $count } 件はインポートされません (ティックごとに異なるサンプルのため)
hsimport-unreadable = { $files } を読み込めませんでした ({ $count } 件・無音になります)
hsimport-copy-failed = { $files } をコピーできませんでした ({ $count } 件)。もう一度インポートするか、その音をスキップしてください
hsimport-silent-normals = 無音 hitnormal ファイルを使用していたヒット { $count } 件がスキン hitnormal として再構築されます
hsimport-close = 別音量の音を含むヒット { $count } 件
hsimport-different = 以下のヒットは再現結果が異なります。ホバーで理由を表示、クリックで移動できます:
hsimport-mania-no-check = mania のノートは難易度オブジェクトではないため、照合対象がありません。

## Busy status: what the project worker is doing (D-57)

busy-loading-settings = 設定を読み込み中
busy-creating-project = プロジェクトを作成中
busy-reading-hitsounds = ヒットサウンドを読み込み中
busy-splitting-hitsounds = 合成済みヒットサウンドを分解中
busy-updating-hitsound-import = ヒットサウンドインポートを更新中
busy-auditioning = サンプルを試聴中
busy-importing-hitsounds = ヒットサウンドをインポート中
busy-changing-mapset = マップセットを変更中
busy-opening-project = プロジェクトを開いています
busy-closing-project = プロジェクトを閉じています
busy-restoring-recovery = 未保存の変更を復元中
busy-discarding-recovery = 未保存の変更を破棄中
busy-closing-app = hitsounds-rs を終了中
busy-saving-project = プロジェクトを保存中
busy-refreshing-mapset = マップセットを再読み込み中
busy-updating-skin-folder = スキンフォルダーを更新中
busy-updating-songs-folder = Songs フォルダーを更新中
busy-updating-projects-folder = プロジェクトフォルダーを更新中
busy-updating-library-folders = ライブラリーフォルダーを更新中
busy-saving-settings = 設定を保存中
busy-updating-stem = ドラムステムを更新中
busy-checking-model = ドラムモデルを確認中
busy-copying-to-library = ライブラリーにコピー中
busy-adding-channels = チャンネルを追加中
busy-writing-model-script = モデル作成スクリプトを出力中
busy-preparing-separation = ドラム分離を準備中
busy-updating-fallback = 既定のフォールバックを更新中
busy-undoing = 変更を元に戻しています
busy-redoing = 変更をやり直しています
busy-switching-monitor = モニターソースを切り替え中
busy-switching-layer = レイヤーを切り替え中
busy-updating-timeline = タイムラインを更新中
busy-adding-channel = チャンネルを追加中
busy-loading-sample = サンプルを読み込み中
busy-loading-kit = キットを読み込み中
busy-rendering-sound-font = SoundFont ノートをレンダリング中
busy-updating-kit = キットを更新中
busy-updating-sound-fonts = SoundFont を更新中
busy-reading-midi = MIDI ファイルを読み込み中
busy-updating-midi-import = MIDI インポートを更新中
busy-saving-midi-map = MIDI マッピングを保存中
busy-checking-midi-links = リンク済み MIDI ファイルを確認中
busy-reloading-midi = MIDI を再読み込み中
busy-unlinking-midi = MIDI のリンクを解除中
busy-importing-midi = MIDI をインポート中
busy-building-export-preview = エクスポートプレビューを作成中
busy-comparing-osu-lines = .osu の差分を比較中
busy-writing-export = エクスポートを書き込み中
busy-restoring-backup = バックアップを復元中

## Project worker: notices, errors, file dialogs and their filters.

worker-reload-done = { $name }: +{ $added } −{ $removed }
worker-reload-offered = { $name } が更新されました: +{ $added } −{ $removed }
worker-reload-changed = { $count } 件変更
worker-reload-kept = 編集済みのノート { $count } 個を保持
worker-reload-missing = 削除済みチャンネル上の { $count } 件をスキップ
worker-reload-new-sources = 新しい音 { $count } 件にチャンネルが必要です
worker-map-problems = マッピング「{ $name }」の一部を適用できませんでした: { $problems }
worker-part = パート { $number }
worker-playback-busy = プロジェクトの処理中は再生できません。
worker-new-project = 新規プロジェクト
worker-dialog-create-project = マップセットフォルダーの外にプロジェクトを作成
worker-filter-project = hitsounds-rs プロジェクト
worker-mapset-moved = マップセットが移動していたため { $folder } を使用しています。保存すると記録されます。
worker-project-created = プロジェクトを作成しました: { $folder }
worker-dialog-mapset = osu! マップセットフォルダーを選択
worker-dialog-hitsounded-diff = 元にするヒットサウンド付き難易度を選択
worker-filter-osu = osu! 難易度
worker-dialog-mapset-for-hitsounds = 同じフォルダーに standard / catch の難易度がありません。適用先のマップセットを選択してください
worker-read-hitsounds = { $difficulty } のヒットサウンドを読み込みました。「インポート」タブで内容を確認してからインポートしてください。
worker-dialog-change-mapset = このプロジェクトのマップセットフォルダーを選択
worker-mapset-changed = マップセットを変更しました
worker-dialog-open-project = hitsounds-rs プロジェクトを開く
worker-filter-project-file = プロジェクトファイル
worker-project-opened = プロジェクトを開きました
worker-dialog-relocate = このプロジェクトの現在のマップセット場所を選択
worker-opened-relocated = 新しいマップセットフォルダーでプロジェクトを開きました。保存すると記録されます
worker-project-closed = プロジェクトを閉じました
worker-recovery-restored = 未保存の変更を復元しました。保持するには保存してください
worker-recovery-discarded = 未保存の変更を破棄しました
worker-project-saved = プロジェクトを保存しました
worker-mapset-refreshed = マップセットを再読み込みしました
worker-skin-set = スキンフォルダーを設定しました
worker-skin-cleared = スキンフォルダーをクリアしました
worker-songs-set = Songs フォルダーを設定しました
worker-songs-detected = osu! のインストール先の Songs フォルダーを使用しています
worker-songs-cleared = Songs フォルダーをクリアしました
worker-projects-set = プロジェクトフォルダーを設定しました
worker-projects-cleared = 新規プロジェクトの作成時に保存先を尋ねます
worker-library-added = ライブラリーフォルダーを追加しました
worker-library-removed = ライブラリーフォルダーを削除しました
worker-recent-removed = 最近のプロジェクトから削除しました
worker-stem-imported = ドラムステムをインポートしました
worker-stem-cleared = ドラムステムを削除しました
worker-model-ready = ドラムモデルの準備ができました
worker-model-script = { $os ->
    [windows] make-drums-model.ps1 を右クリックし、「PowerShell で実行」を選択してください
   *[other] そのフォルダーでターミナルを開き、./make-drums-model.sh を実行してください
}
worker-model-cleared = ドラムモデルをクリアしました
worker-soundfont-added = SoundFont を追加しました
worker-soundfont-removed = SoundFont を削除しました
worker-dialog-skin = osu! スキンサンプルフォルダーを選択
worker-dialog-songs = osu! Songs フォルダーを選択
worker-dialog-projects = 新規プロジェクトの保存先フォルダーを選択
worker-projects-in-songs = プロジェクトファイルがマップセットに混入しないよう、Songs フォルダー外のフォルダーを選択してください。
worker-dialog-library = サンプルライブラリーフォルダーを追加
worker-filter-audio = オーディオ
worker-dialog-stem = 同期済みのドラムステムを選択
worker-dialog-model = ドラムモデル (.onnx) を選択
worker-filter-onnx = ONNX モデル
worker-no-app-data = ローカルアプリデータフォルダーが見つかりませんでした
worker-model-script-failed = モデル作成スクリプトを書き込めませんでした: { $detail }
worker-model-missing = 先にアプリ設定でドラムモデルを選択してください (tools/demucs-export で作成できます)。
worker-stem-separated = ドラムステムを分離しました
worker-stem-reused = この楽曲の以前の分離結果からドラムステムを復元しました
worker-stem-separated-quieter = ドラムステムを分離しました (クリップ防止のため { $db } dB 下げました)
worker-stem-reused-quieter = 以前の分離結果からドラムステムを復元しました (クリップ防止のため { $db } dB 下げました)
worker-channel-name = チャンネル { $id }
worker-dialog-channel-sample = チャンネルのサンプルを選択
worker-dialog-channel-sample-whole = カットせずに読み込むサンプルを選択
worker-channel-gone = このチャンネルはすでに存在しません。
worker-dialog-kit = キーサウンドキットフォルダーを選択
worker-kit-loaded = { $kit } から { $count } キーを読み込みました
worker-kit-loaded-variants = { $kit } から { $count } キー ({ $variants } 種類の長さ) を読み込みました
worker-kit-duplicates = { $loaded } (重複キーのファイル { $count } 件あり)
worker-kit-untrimmed =
    { $count ->
       *[other] { $loaded } { $count } 個のキーは MP3 か FLAC のため、先頭の無音がそのまま残ります。
    }
worker-dialog-midi = MIDI ファイルをインポート
worker-map-needs-name = マッピングに名前を付けてください。
worker-no-midi-import = 開いている MIDI インポートがありません。
worker-map-saved = マッピング「{ $name }」を保存しました
worker-pick-preset-row = 楽器行の SoundFont プリセットを選択してください。
worker-no-link-changed = 変更されたリンク済み MIDI ファイルはありません。
worker-unlinked = { $name } のリンクを解除しました (ヒットは維持されます)。
worker-dialog-hitsound-import = 難易度からヒットサウンドをインポート
worker-dialog-soundfont = SoundFont を追加
worker-not-in-library = そのフォルダーはサンプルライブラリーに登録されていません。
worker-choose-audio = WAV・OGG・MP3・FLAC ファイルを選択してください。
worker-dialog-slider-sample = スライダーサンプルを選択
worker-dialog-slider-body-sample = スライダーボディサンプルを選択
worker-diff-gone = この難易度はすでに存在しません。
worker-diff-not-in-preview = この難易度はエクスポートプレビューの対象外です。
worker-copied-one = { $file } を { $folder } にコピーしました
worker-copied-many = サンプル { $count } 件を { $folder } にコピーしました
worker-present-one = すでに存在します: { $file }
worker-present-many = すでに存在します: { $count } 件のサンプル
worker-skipped-not-audio = 音声ファイルではない { $count } 件をスキップしました
worker-nothing-to-copy = コピーするファイルがありません
worker-no-project = 先にプロジェクトを開くか作成してください。
worker-folder-unreadable = フォルダー { $folder } を読み込めませんでした。{ $detail }
worker-sample-trimmed = { $file } を読み込みました（先頭 { $start } ms、末尾 { $end } ms をカット）
worker-samples-trimmed =
    { $count ->
       *[other] { $count } 個のサンプルの無音をカットしました
    }

## App shell: startup lines (D-56), toasts, recovery (D-131), drum separation card (D-72)

app-startup-stage = 1 人分のステージを準備中。
app-startup-front-row = 最前列の座席を確認中。
app-startup-audience = 観客のカウントイン中。
app-settings-unavailable = 設定を利用できません。hitsounds-rs を再起動して再試行してください。
app-separation-failed = 分離を開始できませんでした: { $detail }
app-drop-samples-no-project = 先にプロジェクトを開いてから、チャンネルまたはブラウザーにサンプルをドロップしてください。
app-separation-cancelled = 分離をキャンセルしました
app-separation-preparing = 楽曲を読み込み、モデルをロード中
app-separation-segment = セグメント { $segment } / { $total }
app-separation-segment-soon = セグメント { $segment } / { $total } · 残り 1 分未満
app-separation-segment-minutes = セグメント { $segment } / { $total } · 残り約 { $minutes } 分
app-separation-starting = 開始中
app-separation-writing = stems/drums.ogg を書き出して検証中
app-worker-lost = プロジェクトワーカーが停止しました。プロジェクトを開閉・保存するには hitsounds-rs を再起動してください。
app-update-ready = hitsounds-rs { $version } の準備ができました。アプリ終了時にインストールされます。
app-recovery-offer = 「{ $project }」に未保存の変更を残したまま hitsounds-rs が終了しました。復元しますか？
app-crash-notice = 前回、hitsounds-rs が予期せず終了しました。詳細は { $path } に記録されています。報告時はこのファイルを添付してください。
app-export-written = エクスポートを書き込みました
app-folder-gone = そのフォルダーはすでに存在しません。
app-file-gone = そのファイルはすでに存在しません。
app-separation-running = ドラム分離はすでに実行中です。
app-separation-wait = ドラム分離の完了を待つか、先にキャンセルしてください。
app-wait-busy = 現在の処理が完了するまでお待ちください。
app-drop-midi-no-project = 先にプロジェクトを開いてから MIDI ファイルをドロップしてください。
app-restore-matches = マップセットはこのバックアップとすでに一致しています
app-restored = { $diffs ->
        [0] { $samples ->
            [0] バックアップを復元しました
           *[other] バックアップからサンプル { $samples } 件を復元しました
        }
       *[other] バックアップから難易度 { $diffs } 件{ $samples ->
            [0] {""}
           *[other] とサンプル { $samples } 件
        }を復元しました
    }{ $removed ->
        [0] {""}
       *[other] {" "}(生成ファイル { $removed } 件を削除)
    }

## Keysound folding in hitsound import & multi-audio mapset chooser

hsimport-group-keysounds = 検出されたキーサウンドをピアノロールにまとめる ({ $count })
hsimport-group-keysounds-help = 同じスロットの音程付きキーサウンドを、キーごとにチャンネルを増やさずインストゥルメントチャンネルにまとめます。
hsimport-play-instrument = このインストゥルメントのキーをプレビュー
hsimport-include-channel = このチャンネルをインポートに含める
hsimport-instrument-meta = { $keys }キー · { $range } · { $notes }ノート
hsimport-instruments-count = ピアノロール { $count } 件
hsimport-overflow-keysounds = 音程付きサウンド { $count } 件はサンプル行のまま残りました（音程の重複または小規模グループ）。
hsimport-unfold-instrument = 展開
hsimport-unfold-instrument-hint = このピアノロールを個別のサンプル行に戻す
hsimport-override-keysounds-note = まとめられたキーサウンドのピアノロールはベースにのみインポートされます。難易度別の上書きを取り込むには展開してください。
worker-hs-imported-both = ピアノロール { $instruments } 件とチャンネル { $channels } 件をインポートしました。インストゥルメントレーンをダブルクリックするとピアノロールが開きます。
worker-hs-imported-instruments = ピアノロール { $instruments } 件をインポートしました。インストゥルメントレーンをダブルクリックするとピアノロールが開きます。
worker-project-creation-cancelled = プロジェクトの作成をキャンセルしました。

dialog-choose-song-audio = 楽曲オーディオを選択
audio-choice-warning = このマップセットには複数の楽曲オーディオファイルが含まれています（BPM変更・練習用難易度など）。このプロジェクトで使用する楽曲オーディオと基準タイミングを選んでください。
audio-choice-from-imported = インポート元の難易度
audio-choice-most-diffs = 最多の難易度で使用
audio-choice-used-by = { $count } 個の難易度で使用: { $diffs }
audio-choice-continue = 続行
audio-choice-create = プロジェクトを作成
audio-choice-combo-item = { $file } ({ $count } 難易度)
project-song-audio = 楽曲オーディオ
project-song-audio-help = このマップセットには複数の楽曲オーディオファイルが使われています。ベースレイヤーで使用する楽曲と基準タイミングを選びます（他の難易度へ切り替えると、その難易度自身のオーディオが再生されます）。
project-stem-inactive-on-diff = この難易度では無効です（ステムは { $ref } 用で、この難易度は { $diff } を再生します）。
rail-stem-other-audio-hint = ドラムステムは { $ref } 用です（この難易度は { $diff } を再生します）

# --- v1.5.0 Default hitnormal & Sample shaping ---
project-fallback = フォールバック
project-default-hitnormal = デフォルト hitnormal
project-dh-sound = サウンド
project-dh-custom = カスタムサンプル…
project-dh-preview = デフォルト hitnormal を再生
project-dh-set = サンプルセット
project-dh-set-auto-hint = 難易度がオブジェクトに割り当てるセットで鳴らします
project-dh-volume = 音量
project-dh-volume-match = ヒットに合わせる
project-dh-volume-match-hint = 重なるヒットと同じ音量
project-dh-volume-fixed = 固定
project-dh-volume-fixed-hint = 常にこの音量
project-dh-layer = 他の hitnormal の下にも重ねる
project-dh-layer-hint = hitnormal チャンネルがあるヒットの下にもミックスします
project-dh-help = osu! は常に hitnormal を再生します。hitnormal チャンネルのない whistle・finish・clap の下と、フォールバックに選んだときの空のオブジェクトでこの音が鳴ります。
export-default-hitnormal = デフォルト hitnormal
export-default-hitnormal-help = hitnormal チャンネルのないアディションの下と、フォールバックに選んだときの空のオブジェクトで鳴ります。
export-dh-match-hit = ヒットに合わせる
export-dh-layered = 他の hitnormal にも重ねる
export-summary-default-hitnormal = デフォルト hitnormal 変更あり
worker-dialog-default-hitnormal = デフォルト hitnormal を選択
channel-fx-file-only = ゲイン・トリム・速度はカスタムサンプルファイルで使えます。
channel-fx-wave = 加工後のサンプル
channel-fx-wave-hint = クリックで再生。端をドラッグでトリム、上の角でフェードアウト。
channel-fx-start-handle = トリム開始
channel-fx-end-handle = トリム終了
channel-fx-fade-handle = フェードアウトの長さ
channel-fx-expand = 波形を大きく表示
channel-fx-window = サンプル波形 · { $name }
channel-fx-peak = ピーク { $db } dB
channel-fx-clip = クリップ +{ $db } dB
channel-fx-soft = ソフト +{ $db } dB
channel-fx-length = { $ms } ms
channel-fx-late-peak = ピークが遅い (> 5 ms)
channel-fx-late-peak-hint = アタックが 5 ms より後にあり、ランク基準で指摘されます。開始位置をトリムしてください。
channel-fx-short = < 25 ms
channel-fx-short-hint = 25 ms 未満で、ランク基準で指摘されます。自動修正が有効ならエクスポート時に無音で延長されます。
channel-fx-gain = ゲイン
channel-fx-normalize = ノーマライズ
channel-fx-normalize-hint = トリム後のピークが 0 dB になるようにゲインを設定
channel-fx-soft-clip = ソフトクリップ
channel-fx-soft-clip-hint = 0 dB を超えるピークを平らに切らず、丸めます
channel-fx-reset = リセット
channel-fx-reset-hint = このサンプルの加工をすべて取り消す
channel-fx-trim-speed = トリムと速度
channel-fx-start = 開始
channel-fx-end = 終了
channel-fx-fade = フェードアウト
channel-fx-anti-click = 2 ms フェードイン
channel-fx-anti-click-hint = クリックノイズ防止の短いフェード
channel-fx-speed = 速度
channel-fx-semitones = { $st } 半音
channel-fx-keep-pitch = ピッチを維持
channel-fx-keep-pitch-hint = ピッチを変えずに長さだけを変えます。アタックはそのままです。
channel-fx-rendered = 加工済みのため、エクスポートではファイルをそのままコピーせずにレンダリングします。

# --- v1.5.0 Edge auto-scroll & Precise volume ---
key-click-percent = % をクリック
mixer-channel-value = { $channel }の音量値
canvas-bubble-type = ダブルクリック: 入力
rail-set-volume = 音量を設定…
rail-volume-value-of = { $channel }の音量値

# --- v1.5.0 FL-style patterns ---
notice-in-place-locked = 編集できるのは強調された範囲だけです。Esc でその場編集を終了します
notice-pick-a-pattern = 先にブラウザーの「パターン」一覧でパターンを選んでください
notice-clips-paste-base = クリップは Base レイヤーにあります。貼り付けるには Base に切り替えてください
canvas-from-pattern = パターン「{ $pattern }」から
clips-do-toggle = 選択に追加・選択から外す
clips-do-clone = そこへコピー
clips-do-stamp = アクティブなパターンを配置
clips-do-paint = アクティブなパターンを塗る
clips-do-box = クリップを選択
clips-copied = hitsounds-rs: クリップ { $count } 件をコピー
clips-active-pattern = アクティブなパターン: { $pattern }
clips-active-pattern-hint = クリップ帯のクリックや塗りで配置されるパターン
clips-in-place-banner = 「{ $pattern }」を編集中（{ $count } 個のクリップで使用）
clips-in-place-grid = ステップグリッド
clips-in-place-done = 完了（{ $key }）
clips-edit-in-place = その場で編集
clips-paste-here = ここにクリップを貼り付け
pattern-switch = パターン
pattern-loop = ループ
pattern-stop-loop = 停止
pattern-loop-hint = 再生位置のテンポでパターンをループ再生します。Space で停止
pattern-in-place-hint = このパターンのクリップをタイムラインのレーン上で編集します
pattern-double = ×2
pattern-double-hint = 長さを倍にし、後半にステップを繰り返します
pattern-clear = クリア
pattern-clear-hint = すべてのステップを消す
pattern-mute = { $channel } をミュート
pattern-solo = { $channel } をソロ
browser-tab-samples = サンプル
browser-tab-patterns = パターン
browser-tab-samples-hint = サンプルライブラリ
browser-tab-patterns-hint = プロジェクトのパターン
browser-new-pattern = 新しいパターン
browser-patterns-base-only = パターンは Base レイヤーに配置します。
browser-no-patterns = パターンはまだありません。
browser-loop = { $pattern } をループ
browser-stop-loop = { $pattern } のループを停止
browser-rename-pattern = 名前を変更
browser-duplicate-pattern = パターンを複製
keys-action-duplicate-clip = 選択したクリップを複製
palette-duplicate-clip = 選択したクリップを複製
palette-loop-pattern = アクティブなパターンをループ
palette-stop-pattern-loop = パターンのループを停止
menu-duplicate-clip = クリップを複製
help-sheet-stamp-pattern = アクティブなパターンを配置
help-sheet-click-or-paint-the-clips-strip = クリップ帯をクリックまたは塗る
help-sheet-clone-clip = クリップをコピー
help-sheet-duplicate-clip = クリップをすぐ後ろに複製
help-sheet-trim-clip = クリップの先頭を切り詰める
help-sheet-drag-its-left-edge = 左端をドラッグ

menu-delete-clips = 選択したクリップを削除
menu-copy-clips = 選択したクリップをコピー
menu-cut-clips = 選択したクリップを切り取り
help-sheet-volume-entry = フェーダー下の % をクリック、またはラックのノブを右クリック
help-sheet-fine-volume = { $shift }+ドラッグで微調整 · { $shift }+ホイールで大きく調整
help-sheet-expand-wave = 隅の矢印をクリック
help-sheet-gain = ドラッグまたは数値入力（10～400%）
help-sheet-trim-speed = 開いて時間・速度・音程維持を設定
help-sheet-pattern-picker = パターンを選ぶ
help-sheet-picker-location = ブラウザーの「パターン」またはクリップのメニュー
help-sheet-clip-select = { $ctrl }+クリックで選択切替、または選択ツールで範囲をドラッグ
help-sheet-clip-clipboard = Base でクリップをコピー／切り取り／貼り付け
help-sheet-in-place = クリップを右クリックし、明るい範囲を編集。Esc で終了

## Hitsound templates (D-216)

browser-tab-templates = テンプレート
browser-tab-templates-hint = どのプロジェクトでも使えるチャンネル構成
template-starter-kit = スタータードラムキット
template-built-in = 組み込み
template-none = 保存したテンプレートはまだありません。
template-help = テンプレートをダブルクリックでチャンネルを追加
template-search = テンプレートを検索
template-no-match = 一致するテンプレートがありません。
template-channels = チャンネル { $count } 個
template-samples = サンプル { $count } 個
template-save-setup = 現在の構成を保存
template-save-as = 現在の構成をテンプレートとして保存
template-save-disabled-import = 先にインポートを完了またはキャンセルしてください
template-save-disabled-empty = 先にサンプルチャンネルを追加してください
template-save-disabled-instruments = テンプレートはサンプルチャンネルのみ保存できます
template-open-folder = テンプレートフォルダーを開く
template-rescan = テンプレートを再スキャン
template-expand = { $template } のチャンネルを表示
template-collapse = { $template } のチャンネルを隠す
template-add = プロジェクトに追加
template-add-hint = 今あるチャンネルの下に追加します。1 回で元に戻せます
template-add-layout = サンプルなしで追加
template-without-samples = サンプルなし
template-add-layout-hint = チャンネルとグループだけを追加し、スキンサンプルを使います
# One channel of an open template, from its own menu.
template-add-channel = チャンネルをプロジェクトに追加
template-add-channel-layout = サンプルなしで追加
# What dragging a template or its channel does, then what letting go of it does.
template-do-drop = タイムラインにドロップ
template-drop = ドロップして今あるチャンネルの下に追加
template-drop-channel = ドロップしてこのチャンネルを一番下に追加
template-update = 現在の構成で更新…
template-update-ask = { $template }（{ $old }）をこのプロジェクトの { $new } チャンネルで置き換えますか？
template-update-yes = 置き換える
template-delete = 削除…
template-delete-ask = { $template } とそのサンプルを削除しますか？
template-delete-yes = 削除
template-default-hitnormal-hint = プロジェクトが既定の hitnormal を使っているとき、サンプル付きで適用されます
template-fallback-hint = プロジェクトにフォールバックが未設定のときに適用されます
template-slider-sounds-hint = プロジェクトが既定のスライダーサウンドを使っているとき、サンプル付きで適用されます
template-from = テンプレートから
template-use = テンプレートを使用
rail-save-group-template = グループをテンプレートとして保存
palette-add-template = テンプレートを追加: { $template }
palette-save-template = 構成をテンプレートとして保存
palette-rescan-templates = テンプレートを再スキャン
busy-adding-template = テンプレートを追加中
busy-saving-template = テンプレートを保存中
busy-updating-templates = テンプレートを更新中
worker-no-templates-folder = テンプレートを保存するアプリデータフォルダーがこのコンピューターにありません。
worker-template-added = { $template } を追加しました (チャンネル { $count } 個)
worker-template-added-layout = { $template } を追加しました (チャンネル { $count } 個、サンプルなし)
worker-template-channel-added = { $template } の { $channel } を追加しました
worker-template-channel-added-layout = { $template } の { $channel } を追加しました (サンプルなし)
worker-template-channel-gone = このチャンネルはもうテンプレートにありません。
worker-template-hitnormal = デフォルト hitnormal を設定しました
worker-template-fallback = フォールバックを設定しました
worker-template-sliders = スライダーサウンドを設定しました
worker-template-saved = { $template } を保存しました
worker-template-updated = { $template } を更新しました
worker-template-left-out = インストゥルメントチャンネル { $count } 個は含まれません
worker-template-deleted = { $template } を削除しました
worker-templates-found = 保存したテンプレート { $count } 個
worker-templates-skipped = 読み込めない { $count } 個をスキップしました ({ $names })
help-sheet-template-save = ブラウザーの「テンプレート」または編集メニュー
help-sheet-template-add = ダブルクリック、またはタイムラインへドラッグ
help-sheet-template-add-channel = テンプレートのチャンネルを 1 つだけ追加
help-sheet-template-open-and-add = テンプレートを開いてチャンネルをダブルクリックまたはドラッグ
help-sheet-template-hear = テンプレートのチャンネルを試聴
help-sheet-template-open-and-click = テンプレートを開いてチャンネルをクリック
help-sheet-template-change = テンプレートの名前変更・更新・削除
