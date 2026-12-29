# Mimi Companion の互換性試験

Mimi Classic 1.0.0 の信頼できるソース一式を用意します。Node.js 20 以降と、旧版の依存パッケージ `ws` が必要です。Rust 版を通常どおりビルドして Cargo の依存関係を取得した後、Rust 版のリポジトリ直下で実行します。

```sh
node tools/companion/check.cjs ../Mimi-Classic --wait-ping
```

引数には `firefox/background.js` と `chrome/background.js` のある旧版のディレクトリを指定してください。この試験は指定先の JavaScript を実行します。`--wait-ping` を省くと20秒間の待機を省略します。

試験専用の一時フォルダーに現行の連携モジュールと Cargo の設定をコピーし、オフラインで試験プログラムをビルドします。接続先は IPv4 ループバックだけです。鍵は一時フォルダーに保管し、ブラウザー側の保存領域と再生タブはメモリ上で模擬します。実サイトへのアクセスはありません。

初回の相互認証、再生・一時停止・シーク・音量・設定変更、タブ解放、切断と本体再起動の後の自動再接続、双方からの解除、一時接続を確認します。試験用の動画 URL は1件に限定しています。実際の URL 判定は `cargo test player::pages` で別途確認できます。
