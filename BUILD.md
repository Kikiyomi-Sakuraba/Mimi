# Mimi 開発メモ

最初に [操作ガイド](README.txt) と [設計書](DESIGN.md) を参照。

## ビルド

Node.js 24、npm、Python 3.11以降を使用。パッケージのインストールは開発時だけ必要です。アプリは起動時にCDNへ接続しません。

```sh
npm ci
npm run build
npm test
```

- `dist/Mimi.html` が配布用の単体HTML。ChromeまたはEdgeで開きます。`dist/index.html` はデスクトップ版用なので直接開かないでください。
- Electronで動かす場合は、ビルド後に `npx electron@45.8.2 .` を実行します。PATHにelectronがある場合は `npm run dev` でも起動できます。
- Windows x64版は `npm run win` で作成します。OSを問わず `python` がPython 3.11以降を指す必要があります。通常のリリース用Electronの公式ZIPをダウンロードしてSHA-256を検証し、実行ファイルとアプリ、ガイドをまとめます。すでにある場合は、環境変数 `MIMI_ARCHIVES` に `electron-v45.8.2-win32-x64.zip` が入っているディレクトリを指定できます。署名・インストーラーや自動更新は含みません。
- 画面と音声処理の修正は `src/`、Windows固有の処理は `desktop/` に加えてください。ビルド済みのHTMLを直接編集すると次回ビルドで消えます。
- Mediabunny 1.66.8（MPL-2.0）の配布条件とソース参照先はビルド時に `dist/NOTICE.txt` と単体HTMLの末尾へ含めます。ElectronのライセンスはWindows版のルートにあります。

## 追加テスト

下記はLinuxで実行したテストの再現手順です。システムのChromium、FFmpeg、Python用Playwright、Electronが必要です。テスト用の一時プロファイルと合成音声を利用します。音声フィクスチャは `/tmp/mimi-fixtures` に生成するので、空のテスト環境で実行してください。

```sh
sh test/fixtures.sh
sh test/movies.sh
python test/audio.py
python test/browser.py
MIMI_FIXTURES=/tmp/mimi-fixtures electron --ozone-platform=headless --disable-gpu test/native.cjs
```

ブラウザー試験ではPlaywrightがテスト用URLに対してビルドした単体HTMLの内容を直接返します。Electron試験ではファイル選択ダイアログの戻り値を置き換え、さらにドラッグイベントを経由した受け渡しも確認します。合成音の再生位置、実際に処理したサンプル値、波形、設定復元を検査します。Windows固有のウィンドウ表示やオーディオドライバーの試験とは分けて扱ってください。

## 1.0.0 の配布と確認

npm run win は dist に Windows x64 新規版・上書き更新版・Chrome 手動導入用の3つの ZIP を作成します。chrome 配下のマニフェストが Chrome 版のバージョンを決めます。手動導入用 ZIP は展開後に chrome フォルダーを読み込む構成です。ストア提出用ではありません。

Windows 新規版は Electron の言語パックのうち en-US、en-GB、ja、ko、zh-CN、zh-TW を含みます。Mimi が未対応の言語では英語にフォールバックします。ソース、拡張機能フォルダー、portable.ini と利用者の Data は同梱しません。更新版は同じ Electron 45.8.2 を使う 0.9.7 に対して検証します。更新版で既存の不要ファイルを消す処理はありません。

以下の Electron テストも一時プロファイルを使います。session.cjs は同じ一時ディレクトリを環境変数 MIMI_TEST_PROFILE に指定して2回実行すると再起動を確認できます。テスト用音源は「追加テスト」の手順で準備してください。

```sh
export MIMI_FIXTURES=/tmp/mimi-fixtures
for test in first portable wave setup about media; do
  electron --lang=ja --ozone-platform=headless --disable-gpu test/$test.cjs || exit 1
done
python test/packages.py dist
```

第2引数に旧版のフルZIPを追加すると、新規版すべてのファイルが旧版＋更新ZIPと一致することも検査します。提出前は Windows で実際に起動し、出力機器の切り替えと、インストール済みの拡張機能との接続も確認してください。

## 0.9.7 の操作テスト

ビルド後に日本語環境で実行します。ショートカットの対象ペインと入力中の抑止、ヘルプ、リンク先、拡張機能の導入案内、目覚ましの候補と音量変化を確認します。リンク先はテスト内で照合し、外部サイトを開きません。

```sh
for test in shortcuts help about setup alarm; do
  electron --lang=ja --ozone-platform=headless --disable-gpu test/$test.cjs || exit 1
done
```

## 0.9.6 の操作テスト

ビルド後に以下を実行します。目覚ましは一時ファイルと模擬時計を使い、試聴、音量上限、参照切れ時の内蔵音、再通知、再起動を確認します。修復は一時フォルダーだけを使います。

```sh
electron --ozone-platform=headless --disable-gpu test/alarm.cjs
electron --ozone-platform=headless --disable-gpu test/repair.cjs
```

## 0.9.5 の操作テスト

ビルド後、以下の各テストを個別に実行します。タイマーの試験では模擬時計と復帰通知を使い、終了と再開を確認します。

```sh
electron --ozone-platform=headless --disable-gpu test/sleep.cjs
electron --ozone-platform=headless --disable-gpu test/queue-menu.cjs
electron --ozone-platform=headless --disable-gpu test/help.cjs
```

## 0.3.2 の配布と追加試験

`windows.py` は実行環境を含むフル版と、旧版の実行ファイルの隣に上書きする更新版を出力します。更新版だけを作る場合は `MIMI_UPDATE_ONLY=1 python windows.py` を使えます。Electron用の `dist/ws.cjs` はビルド時にws 8.23.4をまとめたものです。MITライセンスは `dist/NOTICE.txt` に含まれます。

次のLinux用テストは独立した一時プロファイルを使います。通常のサンドボックスを利用できる環境で、Electron 45.8.2とChromiumを使ってください。テスト信号の出力先には仮想または無音のデバイスを推奨します。

```sh
python test/upgrade.py
python test/personal.py
MIMI_BACKGROUND=/tmp/mimi-sample31.png electron --ozone-platform=headless --screen-info='{1440x960}' --disable-gpu test/customize.cjs
export MIMI_FIXTURES=/tmp/mimi-fixtures
electron --ozone-platform=headless --screen-info='{1440x960}' --disable-gpu test/media.cjs
export MIMI_TEST_PROFILE="$(mktemp -d)"
electron --ozone-platform=headless --screen-info='{1440x960}' --disable-gpu test/session.cjs
electron --ozone-platform=headless --screen-info='{1440x960}' --disable-gpu test/session.cjs
```

1回目のsession試験は旧データを用意して名前を変更し、ミニ画面から終了します。同じプロファイルで2回目を起動し、元ファイルを保ったまま再生位置と設定が戻ることを確認します。

## 0.5.0

npm run build で Firefox 版と共通のコードから chrome.mjs が Chrome MV3 版を生成します。npm test はビルド後に実行してください。test/queue.cjs は模擬連携で再生を確認します。

## 0.6.0

翻訳は desktop/locales.json の日本語キーに対して英語、中国語簡体字、中国語繁体字、韓国語の順で保持します。拡張機能は src/popup.js を編集し、npm run build で両ブラウザー用の表示文と _locales も生成します。desktop/site.cjs の URL 判定と firefox/background.js の同名関数の一致をビルド時に確認します。

ビルド後に npm test と python test/languages.py を実行してください。Electronで test/language.cjs を実行すると、保存済みの表示言語とミニプレーヤーを確認できます。従来の日本語表示を前提とする Electron テストは --lang=ja を指定します。test/queue.cjs は MIMI_DROP_TEST=1 で日本語版Bilibiliのリンクをドロップする操作を含みます。

## 0.6.2

brand.mjs は resedit で Windows 用実行ファイルのアイコンと製品名を設定し、書き出した8サイズのアイコンを読み戻して照合します。元のElectron ZIPの検証は変更前に行います。生成物は未署名です。MIMI_UPDATE_ONLY=1 でも実行ファイルが必要です。desktop/mimi.ico は desktop/mimi.png から ImageMagick で作成しました。

    convert desktop/mimi.png -depth 8 -define icon:auto-resize=256,128,96,64,48,32,24,16 desktop/mimi.ico

test/first.cjs は初期設定とミニプレーヤーの下端を検証します。
