//! Rust で書くアドオンの見本。コマンド「count」、機能「rust.count」、部品「bars」、保存の知らせの 4 つを持つ。
//! 自分のアドオンでは、hayate.rs をそのまま使い、このファイルを書き換える。部品が要らなければ win.rs は消してよい。
mod hayate;
mod win;
use hayate::*;

struct Sample;

fn count(s: &str) -> Json {
    let chars = s.chars().filter(|c| !matches!(c, '\r' | '\n')).count();
    obj([("chars", chars.into()), ("lines", (s.matches('\n').count() + 1).into()), ("words", s.split(|c: char| c <= ' ').filter(|w| !w.is_empty()).count().into())])
}

impl AddOn for Sample {
    fn start(&self) -> Result<(), String> {
        let h = host();
        h.define(Kind::Command, "count")?;
        h.define(Kind::Op, "rust.count")?;
        h.define(Kind::Part, "bars")?;
        h.define(Kind::Event, "save")
    }
    fn command(&self, _name: &str) -> Result<(), String> {
        let r = count(&host().text()?);
        host().new_file("文字数", &format!("文字 {} / 単語 {} / 行 {}\n", r["chars"], r["words"], r["lines"]))
    }
    fn op(&self, _name: &str, args: &Json) -> Result<Json, String> {
        Ok(count(args["text"].str().ok_or("text を指定してください")?))
    }
    fn event(&self, _name: &str, _args: &Json) -> Result<(), String> {
        host().status("Rust の見本: 保存しました")
    }
    fn create(&self, _kind: &str, parent: isize, part: i32, _args: &Json) -> Result<isize, String> { win::create(parent, part) }
    fn part(&self, part: i32, _kind: &str, name: &str, v: &Json) -> Result<Json, String> {
        match name {
            "set" => win::set(part, v.items().iter().filter_map(|x| x.num()).collect()).map(|_| Json::Null),
            "get" => win::get(part).map(Json::from),
            _ => Err(format!("使えない操作: {name}")),
        }
    }
}

addon!(Sample);
