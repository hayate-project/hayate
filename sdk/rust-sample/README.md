# Rust で Hayate のアドオンを書く

このフォルダーだけで作れます。Hayate のソースも、ほかの crate も要りません。

## 作り方

1. <https://rustup.rs> から、64 ビット版の Rust を入れる
2. ひな形を用意する。「プラグイン > 新しいプラグインを作る」で「Rust」を選ぶ。または、このフォルダーを写して、`Cargo.toml`、`plugin.json`、`build.cmd` の `rust-sample` と `rust_sample` を自分の名前に変える
3. `src\lib.rs` を書き換えて、`build.cmd` を実行する。`plugin.json` の隣に DLL ができる
4. Hayate の「プラグイン > 再読み込み」を選ぶ

人に渡すのは `plugin.json` と DLL (と、使っていれば `main.js`) です。受け取った人は、フォルダーごと `%APPDATA%\HayateRs\plugins\<名前>` に置きます。

## ファイル

| ファイル | 中身 |
|---|---|
| `src\hayate.rs` | Hayate とつなぐ部品。書き換えずにそのまま使う |
| `src\lib.rs` | アドオン本体。コマンド、機能、部品、出来事の例 |
| `src\win.rs` | 自分で描く部品の例。要らなければ、`lib.rs` の `mod win;` と `create` `part` と一緒に消す |

`AddOn` の関数のうち、使うものだけを書きます。使うものは `start` の中で `host().define(...)` に登録します。

| すること | 書く所 | 登録 |
|---|---|---|
| コマンド | `command` (メニューの項目は `plugin.json` の `commands`) | `Kind::Command` |
| スクリプトから呼ぶ機能 | `op` | `Kind::Op` (名前は「自分の名前.機能」) |
| 本体の出来事 (`open` `save` など) | `event` | `Kind::Event` |
| 窓に置く部品 | `create` と `part` | `Kind::Part` |

本体の機能は `host().call("名前", obj([("引数", 値.into())]))` で使います。名前と引数は、`main.js` から使う API と同じです。

## 知っておくこと

- DLL は Hayate とは別のプロセスで動きます。落ちても Hayate と編集中の文書は残り、次に使うときに読み込み直されます。1 分に 3 回落ちると、再読み込みするまで止まります
- `panic!` や範囲外の添え字は、理由の付いた失敗として呼んだ側に届きます。`Cargo.toml` に `panic = "abort"` を書くと、これが効かず、プロセスごと落ちます
- `command` と `op` が 5 秒答えないと、止めるかどうかを利用者に尋ねます。重い処理は、`main.js` の `hayate.dll.job` か、自分のスレッドで行ってください
- `op` は、裏のスレッドから同時に呼ばれることがあります
- `cargo test` は、`hayate.rs` の JSON の試験も一緒に行います
