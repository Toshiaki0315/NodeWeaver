//! UA Cloud Library との通信と、API キーの保管（macOS のキーチェーン）。
//! URL の組み立てと応答の読み取りは `domain::cloud_library` が行う

use std::path::PathBuf;
use std::sync::OnceLock;
#[cfg(test)]
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use crate::domain::cloud_library::{
    download_url, file_name, find_url, parse_download, parse_find, status_error, CloudLibraryError,
    CloudNodeSet, API_KEY_HEADER, DEFAULT_CLOUD_LIBRARY_URL,
};

use super::CommandError;
use crate::atomic_file::write_atomically;

/// HTTP の GET（状態コードと本文を返す）
pub trait Transport: Send + Sync {
    fn get(&self, url: &str, api_key: &str) -> Result<(u16, String), String>;
}

/// API キーの保管場所
pub trait KeyStore: Send + Sync {
    fn get(&self) -> Result<Option<String>, String>;
    fn set(&self, key: &str) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
}

/// UA Cloud Library を使うための状態
pub struct CloudState {
    base_url: String,
    transport: Box<dyn Transport>,
    keys: Box<dyn KeyStore>,
    /// ダウンロードした NodeSet を置くディレクトリ
    download_dir: OnceLock<PathBuf>,
}

impl Default for CloudState {
    /// OPC Foundation の UA Cloud Library に、キーチェーンの API キーで接続する
    fn default() -> Self {
        Self::new(
            DEFAULT_CLOUD_LIBRARY_URL,
            Box::new(UreqTransport),
            Box::new(KeychainStore),
        )
    }
}

impl CloudState {
    pub fn new(base_url: &str, transport: Box<dyn Transport>, keys: Box<dyn KeyStore>) -> Self {
        Self {
            base_url: base_url.to_string(),
            transport,
            keys,
            download_dir: OnceLock::new(),
        }
    }

    /// ダウンロードした NodeSet を置くディレクトリを決める（最初の 1 回だけ有効）
    pub fn set_download_dir(&self, dir: PathBuf) {
        let _ = self.download_dir.set(dir);
    }

    /// API キーを設定してあるか
    pub fn has_api_key(&self) -> Result<bool, CommandError> {
        Ok(self.api_key()?.is_some())
    }

    /// API キーを覚える（空なら忘れる）
    pub fn set_api_key(&self, key: &str) -> Result<(), CommandError> {
        let key = key.trim();
        let result = if key.is_empty() {
            self.keys.delete()
        } else {
            self.keys.set(key)
        };
        result.map_err(|err| CloudLibraryError::KeyStore(err).into())
    }

    /// `query` の語を含む NodeSet を探す（`offset` 件目から）
    pub fn search(&self, query: &str, offset: u32) -> Result<Vec<CloudNodeSet>, CommandError> {
        let body = self.get(&find_url(&self.base_url, query, offset), None)?;
        Ok(parse_find(&body)?)
    }

    /// NodeSet をダウンロードしてファイルに置き、そのパスを返す
    pub fn download(&self, identifier: i64) -> Result<String, CommandError> {
        let body = self.get(&download_url(&self.base_url, identifier), Some(identifier))?;
        let downloaded = parse_download(&body)?;
        let dir = self
            .download_dir
            .get()
            .cloned()
            .unwrap_or_else(std::env::temp_dir);
        let path = dir.join(file_name(&downloaded));
        let path_text = path.to_string_lossy().into_owned();
        std::fs::create_dir_all(&dir)
            .and_then(|()| write_atomically(&path, downloaded.xml))
            .map_err(|source| CommandError::Write {
                path: path_text.clone(),
                source,
            })?;
        Ok(path_text)
    }

    fn api_key(&self) -> Result<Option<String>, CloudLibraryError> {
        self.keys.get().map_err(CloudLibraryError::KeyStore)
    }

    fn get(&self, url: &str, identifier: Option<i64>) -> Result<String, CloudLibraryError> {
        let key = self.api_key()?.ok_or(CloudLibraryError::NoApiKey)?;
        let (status, body) = self
            .transport
            .get(url, &key)
            .map_err(CloudLibraryError::Connection)?;
        match status_error(status, identifier) {
            Some(err) => Err(err),
            None => Ok(body),
        }
    }
}

/// ureq による HTTPS の GET
pub struct UreqTransport;

/// 受け取る本文の上限（大きな NodeSet XML も受け取れるように）
const MAX_BODY_BYTES: u64 = 200 * 1024 * 1024;

impl Transport for UreqTransport {
    fn get(&self, url: &str, api_key: &str) -> Result<(u16, String), String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            // ureq は転送先にも X-API-Key を付けて送るので、リダイレクトは追わずに状態コードとして返す
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(120)))
            .build()
            .into();
        let mut response = agent
            .get(url)
            .header(API_KEY_HEADER, api_key)
            .header("Accept", "application/json")
            .call()
            .map_err(|err| err.to_string())?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .with_config()
            .limit(MAX_BODY_BYTES)
            .read_to_string()
            .map_err(|err| err.to_string())?;
        Ok((status, body))
    }
}

/// macOS のキーチェーンに API キーを置く
pub struct KeychainStore;

const KEYCHAIN_SERVICE: &str = "com.toshiaki0315.nodeweaver";
const KEYCHAIN_ACCOUNT: &str = "ua-cloud-library-api-key";

impl KeychainStore {
    fn entry() -> Result<keyring::Entry, String> {
        keyring::Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT).map_err(|err| err.to_string())
    }
}

impl KeyStore for KeychainStore {
    fn get(&self) -> Result<Option<String>, String> {
        match Self::entry()?.get_password() {
            Ok(key) => Ok(Some(key)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(err.to_string()),
        }
    }

    fn set(&self, key: &str) -> Result<(), String> {
        Self::entry()?
            .set_password(key)
            .map_err(|err| err.to_string())
    }

    fn delete(&self) -> Result<(), String> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(err.to_string()),
        }
    }
}

/// 試験用に、メモリーに API キーを置く
#[cfg(test)]
#[derive(Default)]
pub struct MemoryKeyStore {
    key: Mutex<Option<String>>,
    /// 保管場所を使えないふりをする
    pub broken: bool,
}

#[cfg(test)]
impl KeyStore for MemoryKeyStore {
    fn get(&self) -> Result<Option<String>, String> {
        if self.broken {
            return Err("locked".into());
        }
        Ok(self
            .key
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone())
    }

    fn set(&self, key: &str) -> Result<(), String> {
        if self.broken {
            return Err("locked".into());
        }
        *self.key.lock().unwrap_or_else(PoisonError::into_inner) = Some(key.to_string());
        Ok(())
    }

    fn delete(&self) -> Result<(), String> {
        *self.key.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::scratch_dir;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::Arc;

    /// 受け取った URL と API キー
    type Requests = Arc<Mutex<Vec<(String, String)>>>;

    /// 決まった応答を返し、受け取った URL と API キーを覚える
    struct FakeTransport {
        answer: Result<(u16, String), String>,
        requests: Requests,
    }

    impl Transport for FakeTransport {
        fn get(&self, url: &str, api_key: &str) -> Result<(u16, String), String> {
            self.requests
                .lock()
                .unwrap()
                .push((url.to_string(), api_key.to_string()));
            self.answer.clone()
        }
    }

    fn cloud(
        answer: Result<(u16, String), String>,
        keys: MemoryKeyStore,
    ) -> (CloudState, Requests) {
        let requests = Arc::new(Mutex::new(Vec::new()));
        let transport = FakeTransport {
            answer,
            requests: requests.clone(),
        };
        (
            CloudState::new("https://cloud.example", Box::new(transport), Box::new(keys)),
            requests,
        )
    }

    fn with_key() -> MemoryKeyStore {
        let keys = MemoryKeyStore::default();
        keys.set("CL-secret").unwrap();
        keys
    }

    const FOUND: &str = r#"[{"title":"DI","nodeset":{"identifier":7,"namespaceUri":"http://opcfoundation.org/UA/DI/"}}]"#;

    #[test]
    fn remembers_and_forgets_the_api_key() {
        let (state, _) = cloud(Ok((200, String::new())), MemoryKeyStore::default());
        assert!(!state.has_api_key().unwrap());
        state.set_api_key("  CL-secret \n").unwrap();
        assert!(state.has_api_key().unwrap());
        state.set_api_key(" ").unwrap();
        assert!(!state.has_api_key().unwrap());

        let broken = MemoryKeyStore {
            broken: true,
            ..Default::default()
        };
        let (state, _) = cloud(Ok((200, String::new())), broken);
        assert!(matches!(
            state.has_api_key(),
            Err(CommandError::CloudLibrary(CloudLibraryError::KeyStore(_)))
        ));
        assert!(matches!(
            state.set_api_key("x"),
            Err(CommandError::CloudLibrary(CloudLibraryError::KeyStore(_)))
        ));
    }

    #[test]
    fn searches_with_the_api_key() {
        let (state, requests) = cloud(Ok((200, FOUND.into())), with_key());
        let found = state.search("DI", 0).unwrap();
        assert_eq!(found[0].identifier, 7);
        assert_eq!(
            requests.lock().unwrap()[0],
            (
                "https://cloud.example/infomodel/find2?keywords=DI&offset=0&limit=50".into(),
                "CL-secret".into()
            )
        );
    }

    #[test]
    fn needs_an_api_key_and_reports_failures() {
        let (state, requests) = cloud(Ok((200, FOUND.into())), MemoryKeyStore::default());
        assert!(matches!(
            state.search("DI", 0),
            Err(CommandError::CloudLibrary(CloudLibraryError::NoApiKey))
        ));
        assert!(
            requests.lock().unwrap().is_empty(),
            "nothing is sent without a key"
        );

        let (state, _) = cloud(Ok((401, String::new())), with_key());
        assert!(matches!(
            state.search("DI", 0),
            Err(CommandError::CloudLibrary(CloudLibraryError::Unauthorized))
        ));
        let (state, _) = cloud(Err("offline".into()), with_key());
        assert!(matches!(
            state.search("DI", 0),
            Err(CommandError::CloudLibrary(CloudLibraryError::Connection(reason))) if reason == "offline"
        ));
        let (state, _) = cloud(Ok((404, String::new())), with_key());
        assert!(matches!(
            state.download(9),
            Err(CommandError::CloudLibrary(CloudLibraryError::NotFound(9)))
        ));
    }

    #[test]
    fn downloads_nodesets_into_the_download_directory() {
        let body = r#"{"title":"DI","nodeset":{"identifier":7,"nodesetXml":"<UANodeSet/>"}}"#;
        let (state, requests) = cloud(Ok((200, body.into())), with_key());
        let dir = scratch_dir("download");
        state.set_download_dir(dir.join("cloud-library"));
        let path = state.download(7).unwrap();
        assert_eq!(
            path,
            dir.join("cloud-library")
                .join("DI.7.NodeSet2.xml")
                .to_string_lossy()
        );
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "<UANodeSet/>");
        assert_eq!(
            requests.lock().unwrap()[0].0,
            "https://cloud.example/infomodel/download/7"
        );

        // 置けなければ書き込みのエラー
        std::fs::write(dir.join("file"), "").unwrap();
        let (state, _) = cloud(Ok((200, body.into())), with_key());
        state.set_download_dir(dir.join("file"));
        assert!(matches!(state.download(7), Err(CommandError::Write { .. })));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn replaces_a_nodeset_downloaded_before() {
        use std::io::Read as _;
        let dir = scratch_dir("download-again");
        let first = r#"{"title":"DI","nodeset":{"identifier":7,"nodesetXml":"<UANodeSet/>"}}"#;
        let (state, _) = cloud(Ok((200, first.into())), with_key());
        state.set_download_dir(dir.clone());
        let path = state.download(7).unwrap();
        // ダウンロードし直す前に開いていた読み手は、元の内容を最後まで読める
        let mut reader = std::fs::File::open(&path).unwrap();
        let second = r#"{"title":"DI","nodeset":{"identifier":7,"nodesetXml":"<UANodeSet LastModified=\"2026-01-01\"/>"}}"#;
        let (state, _) = cloud(Ok((200, second.into())), with_key());
        state.set_download_dir(dir.clone());
        assert_eq!(state.download(7).unwrap(), path);
        let mut seen = String::new();
        reader.read_to_string(&mut seen).unwrap();
        assert_eq!(seen, "<UANodeSet/>");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            r#"<UANodeSet LastModified="2026-01-01"/>"#
        );
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["DI.7.NodeSet2.xml"], "no temp files are left");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// 1 回だけ要求を受け、`response` を返して、受けた要求の行（小文字）を返すサーバー
    fn serve_once(listener: TcpListener, response: String) -> std::thread::JoinHandle<Vec<String>> {
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut headers = Vec::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                headers.push(line.trim().to_ascii_lowercase());
            }
            stream.write_all(response.as_bytes()).unwrap();
            headers
        })
    }

    #[test]
    fn sends_the_api_key_over_http() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let body = "[]";
        let server = serve_once(
            listener,
            format!(
                "HTTP/1.1 401 Unauthorized\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            ),
        );
        let answer = UreqTransport
            .get(&format!("http://{address}/infomodel/find2"), "CL-secret")
            .unwrap();
        assert_eq!(answer, (401, "[]".to_string()));
        let headers = server.join().unwrap();
        assert!(headers[0].starts_with("get /infomodel/find2 "));
        assert!(headers.contains(&"x-api-key: cl-secret".to_string()));

        // つながらなければ理由を返す
        assert!(UreqTransport
            .get(&format!("http://{address}/"), "k")
            .is_err());
    }

    #[test]
    fn does_not_follow_redirects_with_the_api_key() {
        let elsewhere = TcpListener::bind("127.0.0.1:0").unwrap();
        elsewhere.set_nonblocking(true).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = serve_once(
            listener,
            format!(
                "HTTP/1.1 302 Found\r\nLocation: http://{}/stolen\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                elsewhere.local_addr().unwrap()
            ),
        );
        let (status, _) = UreqTransport
            .get(&format!("http://{address}/infomodel/find2"), "CL-secret")
            .unwrap();
        server.join().unwrap();
        assert_eq!(status, 302);
        // リダイレクト先には API キーを送らない（つなぎにも行かない）
        assert_eq!(
            elsewhere.accept().map(|_| ()).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}
