# Mimi 1.0.0

## Windows x64

- 最大3つのペインで手元の音声・動画ファイルの音を重ねられます。音量、パン、左右反転、モノラル、EQを個別に調整し、キューと組み合わせてセットに保存できます。
- Mimi Companion を使うと、YouTube、ニコニコ動画、Bilibili の対応URLもキューに追加できます。動画はブラウザーで再生します。
- 初めての方は ZIP を展開して Mimi.exe を起動し、全体音量を下げて「一括再生」でデモをお試しください。「？」または F1 で操作ガイドを開けます。

### 0.9.7 からの変更

- Mimi.exe の隣に空の portable.ini がある場合、その場所の Data を使います。「設定」→「データ」に現在のモードと保存先を表示します。従来のデータは自動移動しません。
- 前回のキューを復元する際のデモ生成を省き、デモ再生時の波形処理を軽くしました。再利用する波形には件数上限を設けました。
- 新規版を軽量化し、拡張機能を別配布にしました。Firefox はアドオンページから導入できます。Chrome の手動導入は BROWSER.txt をご覧ください。上書き更新で以前の拡張機能を削除することはありません。

### English

Mix up to three queues on Windows. Use local recordings, audio from video files or supported video links with the optional Mimi Companion extension. Press F1 for controls and support.

Mimi 1.0 adds portable settings, avoids generating demo tracks during session restore and bounds the waveform cache. To opt in to portable storage, quit Mimi and place an empty portable.ini beside Mimi.exe. Copy existing Data separately. The Windows ZIP is smaller and browser extensions are distributed separately.

# Mimi 0.9.7 · Preview

- 目覚ましの時刻と経過時間に各5つの候補を用意しました。スリープタイマーと同じくダブルクリック、鉛筆、F2から入力やスライダーで編集できます。
- 目覚ましのフェードインを初期値60秒にしました。1～300秒に変更したり、オフにしたりできます。
- 上部の「？」と F1 からヘルプを開けます。Windows版は Ctrl＋O でファイル追加、Ctrl＋, で設定、Ctrl＋M でミニ表示を切り替えます。
- ヘルプと「Mimiについて」に GitHub、配布先、ライセンスとストアのリンクをまとめました。「設定」→「ブラウザー」で拡張機能の導入、接続、自動再生の手順を確認できます。

Edit alarm presets like sleep timers, adjust the one-minute fade and open Help from the toolbar. The desktop app adds shortcuts for adding files, opening Settings and switching to the mini player. Browser settings now guide you through installation and pairing.

# Mimi 0.9.6 · Preview

- 「設定」→「データ」で音源の参照切れを確認し、移転したフォルダーをまとめて指定できます。保存済みプレイリスト・セットと曲別EQへの反映は任意です。適用前にデータをバックアップします。
- スリープタイマーの時間ボタンをダブルクリック、F2、鉛筆から編集できます。入力とスライダーに対応し、1分から12時間まで保存できます。
- 月の隣に時計を追加しました。指定時刻や指定した分数の後に目覚ましを鳴らせます。独立した音量、試聴、5分後の再通知、音源が再生できないときの内蔵音に対応しました。

Repair missing files in Settings → Data, edit sleep presets with a double-click and set a one-time alarm using the clock button. Keep Mimi open. An alarm due during PC sleep will sound on wake.

# Mimi 0.9.5 · Preview

- 全ペイン共通のスリープタイマーを追加。終了時刻の確認、フェードアウト、10分延長、解除に対応しました。
- キューを右クリックすると、複数項目の移動・コピーや、ファイルの場所の表示、動画URLのコピーができます。
- F1 またはバージョン情報から、5言語対応の操作ガイドをオフラインで開けます。

Use the moon button to pause all panes on a timer, with an optional fade. Right-click queue items for editing and file or video actions. Press F1 for the offline shortcut guide.

# Mimi 0.9.0 · Preview

キューの複数選択、移動・コピー、削除の取り消し、動画リンクの重複防止と開始位置設定に対応。設定整理と最小化からの復元修正を含みます。

# Mimi 0.8.0 · Preview

エクスプローラーからのファイル再生と、追加先・キュー操作・候補登録の設定を追加しました。

# Mimi 0.7.0 · Preview

設定の右下からバージョン情報、更新確認、操作ガイド、ライセンスを開けます。
環境情報のコピーにはファイル名や再生履歴を含めません。自動更新確認は初期オフです。

Open Settings and click the version to check for updates, view licenses or copy system information. Automatic checks are off by default. Downloads and installation are manual.

## 0.6.2

Windows player with up to three panes, saved sets, and optional Mimi Companion integration.
