//! 参照用に読み込んだ NodeSet のパスや設定を覚えておくファイル（JSON）。次の起動時に読み込み直すのに使う

use std::path::Path;

use crate::atomic_file::write_atomically;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    paths: Vec<String>,
}

/// 覚えておいたパス。ファイルが無い・読めない・壊れているときは空
pub fn read(file: &Path) -> Vec<String> {
    read_json::<Stored>(file).unwrap_or_default().paths
}

/// パスを覚えておく（ファイルのあるディレクトリが無ければ作る）
pub fn write(file: &Path, paths: &[String]) -> std::io::Result<()> {
    write_json(
        file,
        &Stored {
            paths: paths.to_vec(),
        },
    )
}

/// 覚えておいた値。ファイルが無い・読めない・壊れているときは None
pub fn read_json<T: DeserializeOwned>(file: &Path) -> Option<T> {
    let text = std::fs::read_to_string(file).ok()?;
    serde_json::from_str(&text).ok()
}

/// 値を覚えておく（ファイルのあるディレクトリが無ければ作る）
pub fn write_json<T: Serialize>(file: &Path, value: &T) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string_pretty(value).map_err(std::io::Error::other)?;
    write_atomically(file, json)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "nodeweaver-store-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn written_paths_are_read_back() {
        let dir = scratch_dir("round-trip");
        let file = dir.join("config").join("reference-nodesets.json");
        let paths = vec![
            "/models/Opc.Ua.Di.NodeSet2.xml".to_string(),
            "/models/b.xml".into(),
        ];
        write(&file, &paths).unwrap();
        assert_eq!(read(&file), paths);
        write(&file, &[]).unwrap();
        assert!(read(&file).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn replaces_the_file_instead_of_writing_over_it() {
        use std::io::Read as _;
        let dir = scratch_dir("replace");
        let file = dir.join("recent-files.json");
        write(&file, &["/models/a.xml".to_string()]).unwrap();
        let before = std::fs::read_to_string(&file).unwrap();
        // 保存の前に開いていた読み手は、途中まで書き換わったファイルではなく元の内容を最後まで読める
        let mut reader = std::fs::File::open(&file).unwrap();
        write(&file, &["/models/b.xml".to_string()]).unwrap();
        let mut seen = String::new();
        reader.read_to_string(&mut seen).unwrap();
        assert_eq!(seen, before);
        assert_eq!(read(&file), ["/models/b.xml"]);
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["recent-files.json"], "no temp files are left");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_or_broken_files_give_no_paths() {
        let dir = scratch_dir("broken");
        let file = dir.join("reference-nodesets.json");
        assert!(read(&file).is_empty());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, "{ not json").unwrap();
        assert!(read(&file).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn writing_fails_when_the_directory_cannot_be_made() {
        let dir = scratch_dir("blocked");
        std::fs::create_dir_all(&dir).unwrap();
        let blocker = dir.join("file");
        std::fs::write(&blocker, "").unwrap();
        assert!(write(&blocker.join("reference-nodesets.json"), &[]).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
