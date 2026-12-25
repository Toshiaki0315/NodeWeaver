//! 名前空間 URI とモデル表（`<NamespaceUris>`・`<Models>`）の編集

use std::collections::HashSet;

use super::editor::EditError;
use super::new_nodeset::normalize_namespace_uri;
use super::{ModelTableEntry, NodeSet};

/// 名前空間 URI とモデル表を置き換える。
///
/// 名前空間は位置（ns=1, 2, ...）ごとの URI の書き換えと、末尾への追加・末尾からの削除だけができる。
/// 途中の削除・並べ替えは NodeId をすべて書き換えることになるので受け付けない。
/// 削除する名前空間が NodeId・BrowseName などでまだ使われていれば拒否する
pub(super) fn update_model_info(
    set: &mut NodeSet,
    namespace_uris: Vec<String>,
    models: Vec<ModelTableEntry>,
) -> Result<(), EditError> {
    let namespace_uris = normalize_namespace_uris(namespace_uris)?;
    for (position, uri) in set
        .namespace_uris
        .iter()
        .enumerate()
        .skip(namespace_uris.len())
    {
        let index = u16::try_from(position + 1).unwrap_or(u16::MAX);
        if namespace_in_use(set, index) {
            return Err(EditError::NamespaceInUse {
                index,
                uri: uri.clone(),
            });
        }
    }
    let models = normalize_models(models, &namespace_uris)?;
    set.namespace_uris = namespace_uris;
    set.models = models;
    Ok(())
}

fn normalize_namespace_uris(namespace_uris: Vec<String>) -> Result<Vec<String>, EditError> {
    let mut seen = HashSet::new();
    namespace_uris
        .iter()
        .map(|raw| {
            let uri = normalize_namespace_uri(raw).map_err(EditError::InvalidNamespaceUri)?;
            if !seen.insert(uri) {
                return Err(EditError::DuplicateNamespaceUri(uri.to_string()));
            }
            Ok(uri.to_string())
        })
        .collect()
}

/// 名前空間 `index` がノード・Alias のどこかに現れるか。NodeId の `ns=<index>;` と、
/// BrowseName などの QualifiedName の `<index>:` を JSON にした内容から探す。
/// Value の XML なども含めて調べるため、表示名などの偶然の一致でも「使われている」とみなす（削除を拒むだけで安全）
fn namespace_in_use(set: &NodeSet, index: u16) -> bool {
    let content = serde_json::to_string(&(&set.nodes, &set.aliases)).unwrap_or_default();
    content.contains(&format!("ns={index};")) || content.contains(&format!("\"{index}:"))
}

fn normalize_models(
    models: Vec<ModelTableEntry>,
    namespace_uris: &[String],
) -> Result<Vec<ModelTableEntry>, EditError> {
    let models = normalize_entries(models)?;
    if let Some(model) = models
        .iter()
        .find(|m| !namespace_uris.contains(&m.model_uri))
    {
        return Err(EditError::UnknownModelUri(model.model_uri.clone()));
    }
    models
        .into_iter()
        .map(|mut model| {
            model.required_models = normalize_entries(model.required_models)?;
            Ok(model)
        })
        .collect()
}

/// モデル表の行（Model または RequiredModel）の URI・Version・PublicationDate を整え、URI の重複を拒む。
/// 空の Version・PublicationDate は省く
fn normalize_entries(entries: Vec<ModelTableEntry>) -> Result<Vec<ModelTableEntry>, EditError> {
    let mut seen = HashSet::new();
    entries
        .into_iter()
        .map(|mut entry| {
            entry.model_uri = entry.model_uri.trim().to_string();
            if entry.model_uri.is_empty() {
                return Err(EditError::EmptyModelUri);
            }
            if !seen.insert(entry.model_uri.clone()) {
                return Err(EditError::DuplicateModelUri(entry.model_uri));
            }
            entry.version = non_blank(entry.version);
            entry.publication_date = non_blank(entry.publication_date);
            if let Some(date) = entry
                .publication_date
                .as_deref()
                .filter(|d| !is_date_time(d))
            {
                return Err(EditError::InvalidPublicationDate(date.to_string()));
            }
            Ok(entry)
        })
        .collect()
}

fn non_blank(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

/// xs:dateTime（`2026-07-30T00:00:00Z` など）か。時刻・タイムゾーンを省いた日付だけも認める
fn is_date_time(text: &str) -> bool {
    // 10 バイト目が文字の途中なら、ASCII の日付ではない
    let Some((date, rest)) = text.split_at_checked(text.len().min(10)) else {
        return false;
    };
    if !is_date(date) {
        return false;
    }
    if rest.is_empty() {
        return true;
    }
    let Some(rest) = rest.strip_prefix('T') else {
        return false;
    };
    let (time, zone) = rest.split_at(rest.find(['Z', '+', '-']).unwrap_or(rest.len()));
    is_time(time) && is_time_zone(zone)
}

fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    matches!(parts.as_slice(), [year, month, day]
        if digits(year, 4).is_some()
            && digits(month, 2).is_some_and(|m| (1..=12).contains(&m))
            && digits(day, 2).is_some_and(|d| (1..=31).contains(&d)))
}

/// `hh:mm:ss` と小数秒（`24:00:00` は 1 日の終わりとして認める）
fn is_time(text: &str) -> bool {
    let (clock, fraction) = text.split_once('.').unwrap_or((text, "0"));
    let parts: Vec<&str> = clock.split(':').collect();
    let [hour, minute, second] = parts.as_slice() else {
        return false;
    };
    let (Some(hour), Some(minute), Some(second)) =
        (digits(hour, 2), digits(minute, 2), digits(second, 2))
    else {
        return false;
    };
    let valid_fraction = !fraction.is_empty() && fraction.bytes().all(|b| b.is_ascii_digit());
    let end_of_day =
        hour == 24 && minute == 0 && second == 0 && fraction.bytes().all(|b| b == b'0');
    valid_fraction && minute < 60 && second < 60 && (hour < 24 || end_of_day)
}

/// 空・`Z`・`+hh:mm`・`-hh:mm`
fn is_time_zone(text: &str) -> bool {
    match text.strip_prefix(['+', '-']) {
        Some(offset) => matches!(offset.split_once(':'), Some((hour, minute))
            if digits(hour, 2).is_some_and(|h| h <= 14)
                && digits(minute, 2).is_some_and(|m| m < 60)),
        None => text.is_empty() || text == "Z",
    }
}

/// ちょうど `len` 桁の数字ならその値
fn digits(text: &str, len: usize) -> Option<u32> {
    (text.len() == len && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{new_nodeset, NewNodeSetError, OPC_UA_NAMESPACE_URI};

    const BOILER: &str = "http://example.com/UA/Boiler/";
    const DI: &str = "http://opcfoundation.org/UA/DI/";

    const XML: &str = r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris>
    <Uri>http://example.com/UA/Boiler/</Uri>
    <Uri>http://opcfoundation.org/UA/DI/</Uri>
    <Uri>http://example.com/UA/Unused/</Uri>
  </NamespaceUris>
  <Models>
    <Model ModelUri="http://example.com/UA/Boiler/" Version="1.0.0" XmlSchemaUri="urn:schema" AccessRestrictions="1">
      <RequiredModel ModelUri="http://opcfoundation.org/UA/" Version="1.05.07" PublicationDate="2026-07-30T00:00:00Z"/>
    </Model>
  </Models>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:Boiler"><DisplayName>Boiler</DisplayName>
    <References><Reference ReferenceType="HasTypeDefinition">ns=2;i=1002</Reference></References>
  </UAObject>
</UANodeSet>"#;

    fn set() -> NodeSet {
        crate::xml::read_nodeset(XML).unwrap()
    }

    fn uris(values: &[&str]) -> Vec<String> {
        values.iter().map(|uri| uri.to_string()).collect()
    }

    fn model(uri: &str, version: Option<&str>, date: Option<&str>) -> ModelTableEntry {
        let mut model = ModelTableEntry::new(uri);
        model.version = version.map(Into::into);
        model.publication_date = date.map(Into::into);
        model
    }

    #[test]
    fn renames_and_adds_namespaces_and_replaces_the_models() {
        let mut set = set();
        let mut boiler = set.models[0].clone();
        boiler.model_uri = " http://example.com/UA/Steam/ ".into();
        boiler.version = Some(" 1.1.0 ".into());
        boiler.publication_date = Some("2026-12-01T09:30:00+09:00".into());
        boiler.required_models.push(model(
            " http://opcfoundation.org/UA/DI/ ",
            Some(""),
            Some(" "),
        ));

        update_model_info(
            &mut set,
            uris(&[
                " http://example.com/UA/Steam/ ",
                DI,
                "http://example.com/UA/Unused/",
                "urn:new",
            ]),
            vec![boiler.clone()],
        )
        .unwrap();

        assert_eq!(
            set.namespace_uris,
            uris(&[
                "http://example.com/UA/Steam/",
                DI,
                "http://example.com/UA/Unused/",
                "urn:new"
            ])
        );
        let mut expected = boiler;
        expected.model_uri = "http://example.com/UA/Steam/".into();
        expected.version = Some("1.1.0".into());
        expected.required_models[1] = model(DI, None, None);
        assert_eq!(set.models, vec![expected]);
        // モデル表で編集しない属性はそのまま
        assert_eq!(set.models[0].xml_schema_uri.as_deref(), Some("urn:schema"));
        assert!(!set.models[0].extras.is_empty());
    }

    #[test]
    fn removes_trailing_namespaces_only_when_they_are_unused() {
        let mut set = set();
        let models = set.models.clone();
        assert_eq!(
            update_model_info(&mut set, uris(&[BOILER]), models.clone()),
            Err(EditError::NamespaceInUse {
                index: 2,
                uri: DI.into()
            })
        );
        update_model_info(&mut set, uris(&[BOILER, DI]), models).unwrap();
        assert_eq!(set.namespace_uris, uris(&[BOILER, DI]));
    }

    #[test]
    fn finds_namespaces_used_by_browse_names_values_and_aliases() {
        let base = new_nodeset(BOILER).unwrap();
        let used = [
            r#"<UAObject NodeId="ns=1;i=1" BrowseName="2:Motor"><DisplayName>Motor</DisplayName></UAObject>"#,
            r#"<UAVariable NodeId="ns=1;i=1" BrowseName="1:V" DataType="ns=2;i=3003"><DisplayName>V</DisplayName></UAVariable>"#,
            r#"<UAVariable NodeId="ns=1;i=1" BrowseName="1:V"><DisplayName>V</DisplayName><Value><uax:NodeId xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd"><uax:Identifier>ns=2;i=9</uax:Identifier></uax:NodeId></Value></UAVariable>"#,
        ];
        for node in used {
            let xml = format!(
                r#"<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <NamespaceUris><Uri>{BOILER}</Uri><Uri>{DI}</Uri></NamespaceUris>
  {node}
</UANodeSet>"#
            );
            let mut set = crate::xml::read_nodeset(&xml).unwrap();
            assert!(
                matches!(
                    update_model_info(&mut set, uris(&[BOILER]), vec![]),
                    Err(EditError::NamespaceInUse { index: 2, .. })
                ),
                "{node}"
            );
        }

        let mut with_alias = base.clone();
        with_alias.namespace_uris.push(DI.into());
        with_alias.aliases.push(crate::domain::Alias {
            alias: "DeviceType".into(),
            node_id: "ns=2;i=1002".parse().unwrap(),
        });
        assert!(matches!(
            update_model_info(&mut with_alias, uris(&[BOILER]), vec![]),
            Err(EditError::NamespaceInUse { index: 2, .. })
        ));
    }

    #[test]
    fn rejects_invalid_namespace_uris() {
        let cases = [
            (
                vec![" "],
                EditError::InvalidNamespaceUri(NewNodeSetError::EmptyNamespaceUri),
            ),
            (
                vec![OPC_UA_NAMESPACE_URI],
                EditError::InvalidNamespaceUri(NewNodeSetError::ReservedNamespaceUri),
            ),
            (
                vec![BOILER, DI, " http://opcfoundation.org/UA/DI/"],
                EditError::DuplicateNamespaceUri(DI.into()),
            ),
        ];
        for (namespace_uris, error) in cases {
            let mut set = set();
            let before = set.clone();
            assert_eq!(
                update_model_info(&mut set, uris(&namespace_uris), vec![]),
                Err(error)
            );
            assert_eq!(set, before);
        }
    }

    #[test]
    fn rejects_invalid_models() {
        let namespaces = uris(&[BOILER, DI, "http://example.com/UA/Unused/"]);
        let with_required = |required: ModelTableEntry| {
            let mut boiler = model(BOILER, None, None);
            boiler.required_models = vec![model(OPC_UA_NAMESPACE_URI, None, None), required];
            boiler
        };
        let cases = [
            (vec![model(" ", None, None)], EditError::EmptyModelUri),
            (
                vec![model("urn:elsewhere", None, None)],
                EditError::UnknownModelUri("urn:elsewhere".into()),
            ),
            (
                vec![
                    model(BOILER, None, None),
                    model(&format!(" {BOILER}"), None, None),
                ],
                EditError::DuplicateModelUri(BOILER.into()),
            ),
            (
                vec![model(BOILER, None, Some("2026-13-01T00:00:00Z"))],
                EditError::InvalidPublicationDate("2026-13-01T00:00:00Z".into()),
            ),
            (
                vec![with_required(model("", None, None))],
                EditError::EmptyModelUri,
            ),
            (
                vec![with_required(model(OPC_UA_NAMESPACE_URI, None, None))],
                EditError::DuplicateModelUri(OPC_UA_NAMESPACE_URI.into()),
            ),
            (
                vec![with_required(model(DI, None, Some("yesterday")))],
                EditError::InvalidPublicationDate("yesterday".into()),
            ),
        ];
        for (models, error) in cases {
            let mut set = set();
            let before = set.clone();
            assert_eq!(
                update_model_info(&mut set, namespaces.clone(), models),
                Err(error)
            );
            assert_eq!(set, before);
        }
    }

    #[test]
    fn accepts_the_forms_of_xs_date_time() {
        for date in [
            "2026-07-30",
            "2026-07-30T00:00:00",
            "2026-07-30T23:59:59.123Z",
            "2026-02-28T12:00:00-05:30",
        ] {
            let mut set = set();
            let result = update_model_info(
                &mut set,
                uris(&[BOILER]),
                vec![model(BOILER, None, Some(date))],
            );
            // ns=2 は使われているので、日付が正しければ名前空間の削除で失敗する
            assert!(
                matches!(result, Err(EditError::NamespaceInUse { .. })),
                "{date}: {result:?}"
            );
        }
        for date in [
            "2026-7-30",
            "2026-07-32T00:00:00Z",
            "2026-07-30T24:00:01Z",
            "2026-07-30T00:00Z",
            "2026-07-30T00:00:00+9",
        ] {
            let mut set = set();
            assert_eq!(
                update_model_info(
                    &mut set,
                    uris(&[BOILER, DI]),
                    vec![model(BOILER, None, Some(date))],
                ),
                Err(EditError::InvalidPublicationDate(date.into())),
                "{date}"
            );
        }
    }

    #[test]
    fn refuses_dates_with_multi_byte_characters() {
        for text in ["2026年7月30日", "二〇二六年七月", "2026-07-3０"] {
            assert!(!is_date_time(text), "{text}");
        }
    }
}
