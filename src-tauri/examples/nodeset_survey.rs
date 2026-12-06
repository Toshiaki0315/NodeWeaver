//! UA-Nodeset などのディレクトリ配下にある NodeSet2.xml をすべて読み込み、
//! 保存時に失われる内容（`ReadReport.dropped`）をファイル数で集計する。
//!
//! 使い方: `cargo run --example nodeset_survey -- <dir> [<out-dir>]`
//! `<out-dir>` を指定すると、書き出し直した XML を元の相対パスで保存する。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use nodeweaver_lib::xml::{read_nodeset, read_nodeset_with_report, write_nodeset};

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("xml"))
        {
            out.push(path);
        }
    }
}

fn main() {
    let dir = std::env::args()
        .nth(1)
        .expect("usage: nodeset_survey <dir> [<out-dir>]");
    let out_dir = std::env::args().nth(2).map(PathBuf::from);
    let mut files = Vec::new();
    collect(Path::new(&dir), &mut files);
    files.sort();

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let (mut total, mut lossless, mut unstable) = (0, 0, 0);
    let mut errors = Vec::new();
    for path in &files {
        let Ok(xml) = std::fs::read_to_string(path) else {
            continue;
        };
        if !xml.contains("<UANodeSet") {
            continue;
        }
        total += 1;
        match read_nodeset_with_report(&xml) {
            Ok((set, report)) => {
                if report.dropped.is_empty() {
                    lossless += 1;
                }
                for item in report.dropped {
                    *counts.entry(item).or_default() += 1;
                }
                // read → write → read で同じモデルになるか
                let rewritten = write_nodeset(&set);
                if let Some(out_dir) = &out_dir {
                    let relative = path.strip_prefix(&dir).unwrap_or(path);
                    let target = out_dir.join(relative);
                    if let Some(parent) = target.parent() {
                        std::fs::create_dir_all(parent).expect("create output directory");
                    }
                    std::fs::write(&target, &rewritten).expect("write rewritten NodeSet");
                }
                if read_nodeset(&rewritten).as_ref() != Ok(&set) {
                    unstable += 1;
                    eprintln!("round trip mismatch: {}", path.display());
                }
            }
            Err(err) => errors.push(format!("{}: {err}", path.display())),
        }
    }

    println!("NodeSet files: {total}");
    println!("files with nothing dropped: {lossless}");
    println!("files failing to open: {}", errors.len());
    println!("files failing round trip: {unstable}");
    let mut sorted: Vec<_> = counts.into_iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    println!("dropped items (files affected):");
    for (item, count) in sorted {
        println!("  {count:4}  {item}");
    }
    for err in errors {
        println!("error: {err}");
    }
}
