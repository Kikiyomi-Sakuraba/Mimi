# Mimi Classic

Electron で開発した初期の Mimi を、このブランチに残しています。Classic は重大な問題の修正に限って保守します。新機能は [main](https://github.com/Kikiyomi-Sakuraba/Mimi) で Rust 版に追加します。

[現在の Mimi を入手](https://kikiyomi-sakuraba.github.io/Mimi/) · [Mimi Classic 1.0.0 を入手](https://github.com/Kikiyomi-Sakuraba/Mimi/releases/tag/v1.0.0)

以下は当時のガイドです。配布済みの Classic のアプリ内では「Mimi」と表示されます。

[English](README.md) · [導入ガイドとFAQ](https://kikiyomi-sakuraba.github.io/Mimi/) · [Windows版の配布](https://github.com/Kikiyomi-Sakuraba/Mimi/releases/tag/v1.0.0) · [操作ガイド](README.txt) · [ブラウザー連携](BROWSER.txt)

ASMRや音声作品を聴くためのWindows用プレーヤーです。声に雨音を重ねたり、片耳ずつ違う作品を流したりできます。最大3ペインでキュー、音量、パン、左右反転、モノラル、EQを個別に調整し、組み合わせをセットに保存できます。

![デモ音源を2ペインで再生](docs/player.png)

**Mimi-1.0.0-Windows-x64.zip** を展開し、**Mimi.exe** を起動します。周囲のファイルも必要です。実行ファイルは未署名です。音声ファイルや動画ファイルをペインにドロップすると、音声を再生できます。更新時はDataフォルダーを引き継いでください。

月のボタンでスリープタイマー、隣の時計で1回限りの目覚ましを開きます。候補のダブルクリックでキーボードやスライダーから編集できます。目覚ましは時刻・経過時間から選べます。初期設定では60秒かけて音量が上がり、秒数の変更とオフもできます。Mimiを起動したままにしてください。PCのスリープ中に時刻を過ぎた場合は復帰時に鳴ります。

音源を移動した場合は「設定」→「データ」から参照先をまとめて修復できます。修正するファイルを確認し、必要に応じて保存済みのプレイリストやセットにも反映できます。

キューで選択した曲を右クリックすると、まとめて移動・コピー・削除できます。上部の **？** または **F1** でヘルプを開けます。**Ctrl＋O** で最後に操作したペインにファイルを追加、**Ctrl＋,** で設定、**Ctrl＋M** でミニ表示を切り替えます。

YouTube・ニコニコ動画・Bilibiliを使う場合は、同じPCのChromeまたはFirefoxにMimi Companionを導入します。「設定」→「ブラウザー」で接続コードを発行し、拡張機能に入力してください。動画はブラウザーで再生され、各サイトの視聴条件とブラウザーの自動再生設定が適用されます。

[Firefox 版を入手](https://addons.mozilla.org/firefox/addon/mimi-companion/) · [Chrome 版の掲載を確認](https://chromewebstore.google.com/detail/mimi-companion/mmhfmoblkiahndlcaedelicofjcpdlbn)。ストアに表示されない場合は、[連携ガイド](BROWSER.txt)に別配布の **Mimi-Companion-0.6.1-Chrome.zip** の導入手順があります。

### 保存先と更新

通常は `%APPDATA%\Mimi\Data` に保存します。ポータブルモードで使う場合は終了して `Mimi.exe` の隣に空の `portable.ini` を置きます。同じ場所の `Data` を使うようになります。「設定」→「データ」で保存先を確認できます。移行は手動です。ブラウザーのペアリング情報とキャッシュはPCに残ります。

「設定」→「ⓘ Mimi」で更新を確認できます。終了してDataをバックアップし、0.9.7からは更新版の中身を既存フォルダーに上書きします。新規版は空の場所に展開します。手動導入したChrome拡張機能のフォルダーは使用中のまま移動しないでください。

[ビルド手順](BUILD.md) · [設計](DESIGN.md) · [ライセンス](LICENSE)

本体と拡張機能のソースにはMPL 2.0を適用します。第三者のライブラリ等にはそれぞれのライセンスが適用されます。
