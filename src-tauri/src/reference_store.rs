//! 参照用に読み込んだ NodeSet のパスを覚えておくファイル（JSON）。次の起動時に読み込み直すのに使う

use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    paths: Vec<String>,
}

/// 覚えておいたパス。ファイルが無い・読めない・壊れているときは空
pub fn read(file: &Path) -> Vec<String> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<Stored>(&text).ok())
        .unwrap_or_default()
        .paths
}

/// パスを覚えておく（ファイルのあるディレクトリが無ければ作る）
pub fn write(file: &Path, paths: &[String]) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let stored = Stored {
        paths: paths.to_vec(),
    };
    let json = serde_json::to_string_pretty(&stored).map_err(std::io::Error::other)?;
    std::fs::write(file, json)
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
