//! UA Cloud Library（OPC Foundation の NodeSet の公開ライブラリ）の REST API の URL と応答。
//! 通信そのものは `crate::cloud` が行い、ここでは URL の組み立てと応答の読み取りだけを扱う

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// OPC Foundation の UA Cloud Library
pub const DEFAULT_CLOUD_LIBRARY_URL: &str = "https://uacloudlibrary.opcfoundation.org";
/// API キーを送るヘッダー
pub const API_KEY_HEADER: &str = "X-API-Key";
/// 1 回の検索で受け取る件数
pub const PAGE_SIZE: u32 = 50;

/// 検索で見つかった NodeSet
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudNodeSet {
    /// ダウンロードに使う番号
    pub identifier: i64,
    pub title: String,
    pub namespace_uri: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// 公開日（`YYYY-MM-DD`）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publication_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// ダウンロードした NodeSet
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadedNodeSet {
    pub identifier: i64,
    pub title: String,
    pub xml: String,
}

/// UA Cloud Library を使えなかった理由
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CloudLibraryError {
    #[error("Set the API key of the UA Cloud Library first")]
    NoApiKey,
    #[error("The UA Cloud Library did not accept the API key")]
    Unauthorized,
    #[error("The UA Cloud Library has no NodeSet {0}")]
    NotFound(i64),
    #[error("The UA Cloud Library answered with HTTP status {0}")]
    Status(u16),
    #[error("Could not connect to the UA Cloud Library: {0}")]
    Connection(String),
    #[error("The UA Cloud Library sent an answer that could not be read: {0}")]
    InvalidResponse(String),
    #[error("The UA Cloud Library sent no NodeSet XML for {0}")]
    NoNodeSetXml(i64),
    #[error("Could not use the API key store: {0}")]
    KeyStore(String),
}

/// `query` の語を含む NodeSet を探す URL（語が無ければすべて）
pub fn find_url(base: &str, query: &str, offset: u32) -> String {
    let words: Vec<&str> = query.split_whitespace().collect();
    let words = if words.is_empty() { vec!["*"] } else { words };
    let keywords: String = words
        .iter()
        .map(|word| format!("keywords={}&", encode(word)))
        .collect();
    format!(
        "{}/infomodel/find2?{keywords}offset={offset}&limit={PAGE_SIZE}",
        base.trim_end_matches('/')
    )
}

/// NodeSet（メタデータと NodeSet XML）をダウンロードする URL
pub fn download_url(base: &str, identifier: i64) -> String {
    format!(
        "{}/infomodel/download/{identifier}",
        base.trim_end_matches('/')
    )
}

/// HTTP の状態コードが成功でなければ、その理由
pub fn status_error(status: u16, identifier: Option<i64>) -> Option<CloudLibraryError> {
    match (status, identifier) {
        (200..=299, _) => None,
        (401 | 403, _) => Some(CloudLibraryError::Unauthorized),
        (404, Some(identifier)) => Some(CloudLibraryError::NotFound(identifier)),
        _ => Some(CloudLibraryError::Status(status)),
    }
}

/// 応答の UANameSpace（必要な項目だけ）
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NameSpace {
    title: Option<String>,
    description: Option<String>,
    nodeset: NodesetInfo,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NodesetInfo {
    identifier: i64,
    namespace_uri: Option<String>,
    version: Option<String>,
    publication_date: Option<String>,
    nodeset_xml: Option<String>,
}

fn invalid(err: serde_json::Error) -> CloudLibraryError {
    CloudLibraryError::InvalidResponse(err.to_string())
}

/// 検索結果を読む
pub fn parse_find(json: &str) -> Result<Vec<CloudNodeSet>, CloudLibraryError> {
    let found: Vec<NameSpace> = serde_json::from_str(json).map_err(invalid)?;
    Ok(found
        .into_iter()
        .map(|item| {
            let namespace_uri = item.nodeset.namespace_uri.unwrap_or_default();
            CloudNodeSet {
                identifier: item.nodeset.identifier,
                title: item
                    .title
                    .filter(|title| !title.trim().is_empty())
                    .unwrap_or_else(|| namespace_uri.clone()),
                namespace_uri,
                version: item.nodeset.version.filter(|v| !v.is_empty()),
                publication_date: item
                    .nodeset
                    .publication_date
                    .map(|date| date.chars().take(10).collect()),
                description: item.description.filter(|d| !d.trim().is_empty()),
            }
        })
        .collect())
}

/// ダウンロードした NodeSet を読む
pub fn parse_download(json: &str) -> Result<DownloadedNodeSet, CloudLibraryError> {
    let item: NameSpace = serde_json::from_str(json).map_err(invalid)?;
    let identifier = item.nodeset.identifier;
    let xml = item
        .nodeset
        .nodeset_xml
        .filter(|xml| !xml.trim().is_empty())
        .ok_or(CloudLibraryError::NoNodeSetXml(identifier))?;
    Ok(DownloadedNodeSet {
        identifier,
        title: item.title.unwrap_or_default(),
        xml,
    })
}

/// ダウンロードした NodeSet を置くファイルの名前（タイトルの記号は `_` にする）
pub fn file_name(downloaded: &DownloadedNodeSet) -> String {
    let title: String = downloaded
        .title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let title = title.trim_matches(['_', '.']);
    let title = if title.is_empty() { "NodeSet" } else { title };
    format!("{title}.{}.NodeSet2.xml", downloaded.identifier)
}

/// URL のクエリに入れる値を、予約されていない文字以外 `%XX` にする
fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_the_urls_of_the_rest_api() {
        assert_eq!(
            find_url("https://cloud.example/", "  machine tool  ", 50),
            "https://cloud.example/infomodel/find2?keywords=machine&keywords=tool&offset=50&limit=50"
        );
        assert_eq!(
            find_url(DEFAULT_CLOUD_LIBRARY_URL, "", 0),
            "https://uacloudlibrary.opcfoundation.org/infomodel/find2?keywords=%2A&offset=0&limit=50"
        );
        assert_eq!(
            find_url("https://cloud.example", "Ö&=", 0),
            "https://cloud.example/infomodel/find2?keywords=%C3%96%26%3D&offset=0&limit=50"
        );
        assert_eq!(
            download_url("https://cloud.example/", 1234),
            "https://cloud.example/infomodel/download/1234"
        );
    }

    #[test]
    fn tells_why_a_request_failed() {
        assert_eq!(status_error(200, None), None);
        assert_eq!(
            status_error(401, None),
            Some(CloudLibraryError::Unauthorized)
        );
        assert_eq!(
            status_error(403, Some(1)),
            Some(CloudLibraryError::Unauthorized)
        );
        assert_eq!(
            status_error(404, Some(7)),
            Some(CloudLibraryError::NotFound(7))
        );
        assert_eq!(
            status_error(404, None),
            Some(CloudLibraryError::Status(404))
        );
        assert_eq!(
            status_error(500, None),
            Some(CloudLibraryError::Status(500))
        );
    }

    #[test]
    fn reads_the_found_nodesets() {
        let json = r#"[
          {
            "title": "Machine Tools",
            "description": "Companion specification",
            "keywords": ["machine"],
            "nodeset": {
              "identifier": 1234,
              "namespaceUri": "http://opcfoundation.org/UA/MachineTool/",
              "version": "1.01.0",
              "publicationDate": "2022-04-12T00:00:00Z",
              "nodesetXml": null
            }
          },
          {
            "title": " ",
            "description": "",
            "nodeset": { "identifier": 99, "namespaceUri": "urn:x", "version": "" }
          }
        ]"#;
        assert_eq!(
            parse_find(json).unwrap(),
            [
                CloudNodeSet {
                    identifier: 1234,
                    title: "Machine Tools".into(),
                    namespace_uri: "http://opcfoundation.org/UA/MachineTool/".into(),
                    version: Some("1.01.0".into()),
                    publication_date: Some("2022-04-12".into()),
                    description: Some("Companion specification".into()),
                },
                // タイトルの無いものは名前空間 URI で示す
                CloudNodeSet {
                    identifier: 99,
                    title: "urn:x".into(),
                    namespace_uri: "urn:x".into(),
                    version: None,
                    publication_date: None,
                    description: None,
                },
            ]
        );
        assert!(matches!(
            parse_find("{\"error\": 1}"),
            Err(CloudLibraryError::InvalidResponse(_))
        ));
    }

    #[test]
    fn reads_the_downloaded_nodeset() {
        let json = r#"{
          "title": "Machine Tools / MT",
          "nodeset": { "identifier": 1234, "nodesetXml": "<UANodeSet/>" }
        }"#;
        let downloaded = parse_download(json).unwrap();
        assert_eq!(
            downloaded,
            DownloadedNodeSet {
                identifier: 1234,
                title: "Machine Tools / MT".into(),
                xml: "<UANodeSet/>".into(),
            }
        );
        assert_eq!(
            file_name(&downloaded),
            "Machine_Tools___MT.1234.NodeSet2.xml"
        );
        assert_eq!(
            file_name(&DownloadedNodeSet {
                title: "../".into(),
                ..downloaded
            }),
            "NodeSet.1234.NodeSet2.xml"
        );
        assert_eq!(
            parse_download(r#"{ "nodeset": { "identifier": 5, "nodesetXml": "" } }"#),
            Err(CloudLibraryError::NoNodeSetXml(5))
        );
        assert!(matches!(
            parse_download("[]"),
            Err(CloudLibraryError::InvalidResponse(_))
        ));
    }
}
