//! アプリに同梱するサンプルの NodeSet（ヘルプメニューから開く）

/// サンプルの NodeSet のファイル名（保存するときの既定の名前にも使う）
pub const SAMPLE_FILE_NAME: &str = "BoilerPlant.NodeSet2.xml";

/// サンプルの NodeSet2.xml の内容
pub const SAMPLE_NODESET: &str = include_str!("../samples/BoilerPlant.NodeSet2.xml");
