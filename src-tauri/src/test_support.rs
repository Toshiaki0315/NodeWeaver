//! テストで使う共通の道具

use std::path::PathBuf;

/// テスト用の空のディレクトリ（前の実行の残りは消す）。`name` はテストごとに変える
pub(crate) fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nodeweaver-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
