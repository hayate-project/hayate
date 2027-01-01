# Hayate プラグイン開発キット

[Hayate](https://hayate-project.github.io/hayate/) のプラグインを、C#、C++、Rust で作るための見本と部品です。
JavaScript で作るときは要りません。手順と使える機能の一覧は、[プラグインの作り方](https://hayate-project.github.io/hayate/plugins.html)にあります。

| ファイル | 中身 |
|---|---|
| `cs-sample` | C# の見本。よく使われている語を数えて、窓に出す |
| `cpp-sample` | C++ の見本。文字数を数える。自分で描く部品もある |
| `rust-sample` | Rust の見本とひな形 |
| `Hayate.dll`、`Hayate.xml` | C# の組み立てで参照するもの。名前と形だけで、中身はない。配る必要はない |
| `hayate_addon.h` | C++ で読み込むヘッダー |
| `build.cmd` | 見本をまとめて組み立てる |

## 見本を動かす

1. `build.cmd` を実行する。このフォルダーの隣の `bin\sdk` に、できたものが入る。C# は Windows に入っているコンパイラーで組み立てる。C++ は g++、Rust は cargo がなければ飛ばす
2. Hayate の「プラグイン > プラグインのフォルダーを開く」を選び、`bin\sdk` の中の `cs-sample` などをフォルダーごと入れる
3. 「プラグイン > 再読み込み」を選ぶ

## 決まり

[LICENSE.txt](LICENSE.txt) をご覧ください。見本とひな形は、有償のプラグインにも自由に使えます。Hayate 本体のソースは含みません。
