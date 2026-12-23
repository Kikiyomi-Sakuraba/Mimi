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
