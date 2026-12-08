//! ファイルを途中で切れた状態にしないための保存。同じディレクトリの一時ファイルに書いてから置き換える

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// 同じディレクトリの一時ファイルへ書いてから置き換え、途中で失敗しても既存のファイルを壊さない。
/// 一時ファイルは保存ごとに新しく作るので、同じ出力先への保存が重なっても互いの一時ファイルに触れない
pub fn write_atomically(path: &Path, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
    let (temp, mut file) = create_temp_file(path)?;
    let result = (|| {
        file.write_all(contents.as_ref())?;
        file.sync_all()?;
        if let Ok(metadata) = std::fs::metadata(path) {
            std::fs::set_permissions(&temp, metadata.permissions())?;
        }
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// `path` と同じディレクトリに、まだ無い名前（プロセス ID と通し番号付き）の一時ファイルを作る
fn create_temp_file(path: &Path) -> std::io::Result<(PathBuf, std::fs::File)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    loop {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = path.with_file_name(format!(
            ".{file_name}.{}-{number}.nodeweaver-tmp",
            std::process::id()
        ));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
        {
            Ok(file) => return Ok((temp, file)),
            // 前に終了したプロセスが残した同じ名前のファイルには触れず、次の番号にする
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "nodeweaver-atomic-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn saves_through_a_temp_file_of_its_own() {
        let dir = scratch_dir("temp-files");
        let path = dir.join("Model.xml");
        // 同じ出力先へ別の保存が書いている途中の一時ファイル（以前の固定の名前）
        let other = dir.join(".Model.xml.nodeweaver-tmp");
        std::fs::write(&other, "another save").unwrap();
        write_atomically(&path, "mine").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine");
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "another save");
        // 書き込めなければ自分の一時ファイルだけを消す
        std::fs::create_dir(dir.join("Folder.xml")).unwrap();
        assert!(write_atomically(&dir.join("Folder.xml"), "x").is_err());
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [".Model.xml.nodeweaver-tmp", "Folder.xml", "Model.xml"]
        );
    }

    #[test]
    fn saves_to_the_same_path_at_the_same_time() {
        let dir = scratch_dir("same-path");
        let path = dir.join("network.png");
        let writers: Vec<_> = (0..8)
            .map(|writer| {
                let path = path.clone();
                std::thread::spawn(move || {
                    (0..25)
                        .map(|round| write_atomically(&path, format!("{writer}-{round}")))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for writer in writers {
            for result in writer.join().unwrap() {
                result.unwrap();
            }
        }
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.ends_with("-24"), "{written}");
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["network.png"], "no temp files are left");
    }
}
