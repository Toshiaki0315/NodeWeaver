//! NodeSet2.xml → ドメインモデル（`NodeSet`）の読み込み

use std::collections::BTreeSet;
use std::str::FromStr;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::domain::{
    defaults, Alias, DataTypeDefinition, DataTypeField, LocalizedText, ModelTableEntry, NodeBase,
    NodeClass, NodeId, NodeSet, QualifiedName, Reference, ReleaseStatus, RolePermission,
    UADataType, UAMethod, UANode, UAObject, UAObjectType, UAReferenceType, UAVariable,
    UAVariableType,
};

use super::prefixes::declare_on_elements;
use super::{validate_non_empty_xml, XmlError, ROOT_ATTRIBUTES};

/// 読み込み時に NodeWeaver のモデルへ取り込めず捨てた内容の一覧。
///
/// 対応していない要素・属性も多くは XML のまま [`XmlExtras`] に保持して書き戻すため、
/// ここに載るのは保持できない内容（テキスト要素中の子要素、
/// `NamespaceUris` / `Aliases` / `References` / `RolePermissions` 内の未知の要素、
/// ルート要素やノードの直前にないコメント）のみ。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReadReport {
    /// 捨てた要素名（例: `b`）。コメントは [`DROPPED_COMMENT`]。重複なし・辞書順
    pub dropped: Vec<String>,
}

/// 捨てたコメントを [`ReadReport::dropped`] に載せるときの表記
const DROPPED_COMMENT: &str = "<!-- -->";

/// NodeSet2.xml を読み込み、取り込めなかった内容のレポートも返す
pub fn read_nodeset_with_report(xml: &str) -> Result<(NodeSet, ReadReport), XmlError> {
    // quick-xml は BOM を位置に数えずに読み飛ばすので、残すと生の XML を切り出す位置がずれる
    let xml = xml.strip_prefix('\u{feff}').unwrap_or(xml);
    validate_non_empty_xml(xml)?;
    let mut parser = Parser {
        xml,
        reader: Reader::from_str(xml),
        set: NodeSet::default(),
        comments: Vec::new(),
        dropped: BTreeSet::new(),
    };
    parser.read_document()?;
    let report = ReadReport {
        dropped: parser.dropped.into_iter().collect(),
    };
    Ok((parser.set, report))
}

pub fn read_nodeset(xml: &str) -> Result<NodeSet, XmlError> {
    read_nodeset_with_report(xml).map(|(set, _)| set)
}

/// 全ノードクラス共通で NodeWeaver が取り込む属性
const COMMON_ATTRIBUTES: [&str; 7] = [
    "NodeId",
    "BrowseName",
    "SymbolicName",
    "ReleaseStatus",
    "WriteMask",
    "UserWriteMask",
    "AccessRestrictions",
];

/// ノードクラスごとに NodeWeaver が取り込む属性（[`COMMON_ATTRIBUTES`] 以外）
fn supported_attributes(class: NodeClass) -> &'static [&'static str] {
    match class {
        NodeClass::Object => &["ParentNodeId", "EventNotifier"],
        NodeClass::Variable => &[
            "ParentNodeId",
            "DataType",
            "ValueRank",
            "ArrayDimensions",
            "AccessLevel",
            "UserAccessLevel",
            "Historizing",
            "MinimumSamplingInterval",
        ],
        NodeClass::Method => &["ParentNodeId", "Executable", "MethodDeclarationId"],
        NodeClass::ObjectType | NodeClass::DataType => &["IsAbstract"],
        NodeClass::VariableType => &["DataType", "ValueRank", "ArrayDimensions", "IsAbstract"],
        NodeClass::ReferenceType => &["IsAbstract", "Symmetric"],
    }
}

const MODEL_ATTRIBUTES: [&str; 5] = [
    "ModelUri",
    "XmlSchemaUri",
    "Version",
    "PublicationDate",
    "ModelVersion",
];
const DEFINITION_ATTRIBUTES: [&str; 4] = ["Name", "SymbolicName", "IsUnion", "IsOptionSet"];
const FIELD_ATTRIBUTES: [&str; 9] = [
    "Name",
    "SymbolicName",
    "DataType",
    "ValueRank",
    "ArrayDimensions",
    "MaxStringLength",
    "Value",
    "IsOptional",
    "AllowSubTypes",
];

fn malformed(err: impl std::fmt::Display) -> XmlError {
    XmlError::Malformed(err.to_string())
}

fn unexpected_eof() -> XmlError {
    XmlError::Malformed("unexpected end of document".into())
}

/// 開始タグ（または空要素タグ）の名前と属性
struct Element {
    /// 名前空間接頭辞を除いた要素名
    name: String,
    /// 接頭辞付きの属性名と値（名前空間宣言を含む）。出現順
    attributes: Vec<(String, String)>,
    is_empty: bool,
    /// 文書中で開始タグの `<` が始まる位置（バイト）
    start: usize,
}

impl Element {
    fn from_start(start: &BytesStart, is_empty: bool, position: usize) -> Result<Self, XmlError> {
        let name = String::from_utf8_lossy(start.local_name().as_ref()).into_owned();
        let mut attributes = Vec::new();
        for attr in start.attributes() {
            let attr = attr.map_err(malformed)?;
            let key = String::from_utf8_lossy(attr.key.as_ref()).into_owned();
            let value = attr.unescape_value().map_err(malformed)?.into_owned();
            attributes.push((key, value));
        }
        Ok(Self {
            name,
            attributes,
            is_empty,
            start: position,
        })
    }

    fn optional(&self, attribute: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == attribute)
            .map(|(_, value)| value.as_str())
    }

    fn optional_string(&self, attribute: &str) -> Option<String> {
        self.optional(attribute).map(String::from)
    }

    fn required(&self, attribute: &str) -> Result<&str, XmlError> {
        self.optional(attribute)
            .ok_or_else(|| XmlError::MissingAttribute {
                element: self.name.clone(),
                attribute: attribute.into(),
            })
    }

    fn invalid(&self, attribute: &str, value: &str) -> XmlError {
        XmlError::InvalidAttribute {
            element: self.name.clone(),
            attribute: attribute.into(),
            value: value.into(),
        }
    }

    /// 値を変換する。失敗したら、どの要素のどの属性の値かが分かるエラーにする
    fn convert<T, E>(
        &self,
        attribute: &str,
        raw: &str,
        parse: impl FnOnce(&str) -> Result<T, E>,
    ) -> Result<T, XmlError> {
        parse(raw).map_err(|_| self.invalid(attribute, raw))
    }

    fn parsed<T: FromStr>(&self, attribute: &str, default: T) -> Result<T, XmlError> {
        Ok(self.parsed_optional(attribute)?.unwrap_or(default))
    }

    fn parsed_optional<T: FromStr>(&self, attribute: &str) -> Result<Option<T>, XmlError> {
        self.optional(attribute)
            .map(|raw| raw.trim().parse().map_err(|_| self.invalid(attribute, raw)))
            .transpose()
    }

    /// xs:boolean（`true` / `false` / `1` / `0`）
    fn boolean(&self, attribute: &str, default: bool) -> Result<bool, XmlError> {
        match self.optional(attribute).map(str::trim) {
            None => Ok(default),
            Some("true" | "1") => Ok(true),
            Some("false" | "0") => Ok(false),
            Some(raw) => Err(self.invalid(attribute, raw)),
        }
    }

    fn string_or(&self, attribute: &str, default: &str) -> String {
        self.optional(attribute).unwrap_or(default).to_string()
    }

    fn release_status(&self) -> Result<ReleaseStatus, XmlError> {
        match self.optional("ReleaseStatus") {
            None => Ok(ReleaseStatus::default()),
            Some(raw) => {
                ReleaseStatus::parse(raw).ok_or_else(|| self.invalid("ReleaseStatus", raw))
            }
        }
    }

    /// `known` 以外の属性（出現順）
    fn unknown_attributes(&self, known: &[&str]) -> Vec<(String, String)> {
        self.attributes
            .iter()
            .filter(|(key, _)| !known.contains(&key.as_str()))
            .cloned()
            .collect()
    }
}

struct Parser<'a> {
    xml: &'a str,
    reader: Reader<&'a [u8]>,
    set: NodeSet,
    /// 次の子要素の前に読んだコメント。ノードなら引き取って保持し、残れば捨てたものとして記録する
    comments: Vec<String>,
    dropped: BTreeSet<String>,
}

impl Parser<'_> {
    fn position(&self) -> usize {
        // 入力は &str なので位置は usize に収まる
        self.reader.buffer_position() as usize
    }

    fn next_event(&mut self) -> Result<Event<'_>, XmlError> {
        self.reader.read_event().map_err(malformed)
    }

    fn read_document(&mut self) -> Result<(), XmlError> {
        self.read_root()?;
        // ルート要素の後ろは読めなくてもよい（コメントだけ記録する）
        loop {
            match self.next_event() {
                Ok(Event::Comment(_)) => self.drop_comment(),
                Ok(Event::Eof) | Err(_) => return Ok(()),
                Ok(_) => {}
            }
        }
    }

    fn read_root(&mut self) -> Result<(), XmlError> {
        let root = loop {
            let position = self.position();
            match self.next_event()? {
                Event::Start(e) => break Element::from_start(&e, false, position)?,
                Event::Empty(e) => break Element::from_start(&e, true, position)?,
                Event::Eof => return Err(XmlError::UnexpectedRoot("(none)".into())),
                Event::Comment(_) | Event::PI(_) => {
                    let raw = self.raw_since(position);
                    self.set.comments.push(raw);
                }
                _ => {}
            }
        };
        if root.name != "UANodeSet" {
            return Err(XmlError::UnexpectedRoot(root.name));
        }
        // 書き出し時に必ず付ける名前空間宣言と同じものは保持しない
        self.set.extras.attributes = root
            .attributes
            .iter()
            .filter(|(key, value)| !ROOT_ATTRIBUTES.contains(&(key.as_str(), value.as_str())))
            .cloned()
            .collect();
        if root.is_empty {
            return Ok(());
        }
        self.for_each_child(|p, child| match child.name.as_str() {
            "NamespaceUris" => p.read_namespace_uris(&child),
            "Models" => p.read_models(&child),
            "Aliases" => p.read_aliases(&child),
            name => match NodeClass::from_element_name(name) {
                Some(class) => {
                    let comments = std::mem::take(&mut p.comments);
                    let mut node = p.read_node(class, &child)?;
                    node.base_mut().comments = comments;
                    p.set.nodes.push(node);
                    Ok(())
                }
                None => {
                    let raw = p.read_raw(&child)?;
                    p.set.extras.elements.push(raw);
                    Ok(())
                }
            },
        })
    }

    /// 現在の要素の子要素ごとに `f` を呼ぶ。`f` は子要素の内容を読み切る責任を持つ。
    fn for_each_child<F>(&mut self, mut f: F) -> Result<(), XmlError>
    where
        F: FnMut(&mut Self, Element) -> Result<(), XmlError>,
    {
        loop {
            let position = self.position();
            let child = match self.next_event()? {
                Event::Start(e) => Element::from_start(&e, false, position)?,
                Event::Empty(e) => Element::from_start(&e, true, position)?,
                Event::Comment(_) => {
                    let raw = self.raw_since(position);
                    self.comments.push(raw);
                    continue;
                }
                Event::End(_) => {
                    self.drop_pending_comments();
                    return Ok(());
                }
                Event::Eof => return Err(unexpected_eof()),
                _ => continue,
            };
            f(self, child)?;
            self.drop_pending_comments();
        }
    }

    /// `start` から現在位置までの XML 文字列
    fn raw_since(&self, start: usize) -> String {
        self.xml[start..self.position()].to_string()
    }

    fn drop_comment(&mut self) {
        self.dropped.insert(DROPPED_COMMENT.to_string());
    }

    /// 引き取られなかったコメントを捨てたものとして記録する
    fn drop_pending_comments(&mut self) {
        if !self.comments.is_empty() {
            self.comments.clear();
            self.drop_comment();
        }
    }

    /// 取り込まない要素を記録して読み飛ばす
    fn drop_element(&mut self, element: &Element) -> Result<(), XmlError> {
        self.dropped.insert(element.name.clone());
        self.skip(element).map(|_| ())
    }

    /// 要素の内容を読み飛ばし、終了タグの `<` の位置を返す（空要素タグなら現在位置）
    fn skip(&mut self, element: &Element) -> Result<usize, XmlError> {
        if element.is_empty {
            return Ok(self.position());
        }
        let mut depth = 0usize;
        loop {
            let position = self.position();
            match self.next_event()? {
                Event::Start(_) => depth += 1,
                Event::End(_) if depth == 0 => return Ok(position),
                Event::End(_) => depth -= 1,
                Event::Eof => return Err(unexpected_eof()),
                _ => {}
            }
        }
    }

    /// 要素全体（開始タグから終了タグまで）を XML 文字列のまま返す
    fn read_raw(&mut self, element: &Element) -> Result<String, XmlError> {
        self.skip(element)?;
        Ok(self.raw_since(element.start))
    }

    /// 要素の内容（開始タグと終了タグの間）を前後の空白を除いた XML 文字列のまま返す
    fn read_inner_raw(&mut self, element: &Element) -> Result<String, XmlError> {
        let inner_start = self.position();
        let inner_end = self.skip(element)?;
        let inner = if element.is_empty {
            ""
        } else {
            &self.xml[inner_start..inner_end]
        };
        Ok(inner.trim().to_string())
    }

    /// `Value` 要素の内容。`Value` 自身にある名前空間の宣言は、内容だけで意味が決まるように中の要素へ移す
    fn read_value(&mut self, element: &Element) -> Result<String, XmlError> {
        let declarations: Vec<(String, String)> = element
            .attributes
            .iter()
            .filter(|(name, _)| name == "xmlns" || name.starts_with("xmlns:"))
            .cloned()
            .collect();
        let raw = self.read_inner_raw(element)?;
        Ok(if declarations.is_empty() {
            raw
        } else {
            declare_on_elements(&raw, &declarations)
        })
    }

    /// 要素直下のテキスト（CDATA 含む）を前後の空白を除いて返す。子要素は読み飛ばす。
    fn read_text(&mut self, element: &Element) -> Result<String, XmlError> {
        let mut text = String::new();
        if element.is_empty {
            return Ok(text);
        }
        loop {
            let position = self.position();
            match self.next_event()? {
                Event::Text(t) => text.push_str(&t.unescape().map_err(malformed)?),
                Event::CData(c) => {
                    text.push_str(std::str::from_utf8(&c.into_inner()).map_err(malformed)?)
                }
                Event::Start(e) => {
                    let nested = Element::from_start(&e, false, position)?;
                    self.drop_element(&nested)?;
                }
                Event::Comment(_) => self.drop_comment(),
                Event::End(_) => return Ok(text.trim().to_string()),
                Event::Eof => return Err(unexpected_eof()),
                _ => {}
            }
        }
    }

    fn read_localized_text(&mut self, element: &Element) -> Result<LocalizedText, XmlError> {
        let locale = element
            .optional("Locale")
            .filter(|l| !l.is_empty())
            .map(String::from);
        let text = self.read_text(element)?;
        Ok(LocalizedText { locale, text })
    }

    /// 最初のロケールを `first` に、2 つ目以降を `additional` に読み込む
    fn read_localized_into(
        &mut self,
        element: &Element,
        first: &mut Option<LocalizedText>,
        additional: &mut Vec<LocalizedText>,
    ) -> Result<(), XmlError> {
        let text = self.read_localized_text(element)?;
        if first.is_some() {
            additional.push(text);
        } else {
            *first = Some(text);
        }
        Ok(())
    }

    fn read_namespace_uris(&mut self, element: &Element) -> Result<(), XmlError> {
        if element.is_empty {
            return Ok(());
        }
        self.for_each_child(|p, child| {
            if child.name == "Uri" {
                let uri = p.read_text(&child)?;
                p.set.namespace_uris.push(uri);
                Ok(())
            } else {
                p.drop_element(&child)
            }
        })
    }

    fn read_models(&mut self, element: &Element) -> Result<(), XmlError> {
        if element.is_empty {
            return Ok(());
        }
        self.for_each_child(|p, child| {
            if child.name == "Model" {
                let model = p.read_model(&child)?;
                p.set.models.push(model);
                Ok(())
            } else {
                p.drop_element(&child)
            }
        })
    }

    /// `Model` / `RequiredModel` 要素
    fn read_model(&mut self, element: &Element) -> Result<ModelTableEntry, XmlError> {
        let mut model = ModelTableEntry::new(element.required("ModelUri")?);
        model.xml_schema_uri = element.optional_string("XmlSchemaUri");
        model.version = element.optional_string("Version");
        model.publication_date = element.optional_string("PublicationDate");
        model.model_version = element.optional_string("ModelVersion");
        model.extras.attributes = element.unknown_attributes(&MODEL_ATTRIBUTES);
        if !element.is_empty {
            self.for_each_child(|p, child| {
                match child.name.as_str() {
                    "RolePermissions" => {
                        p.read_role_permissions(&child, &mut model.role_permissions)?
                    }
                    "RequiredModel" => {
                        let required = p.read_model(&child)?;
                        model.required_models.push(required);
                    }
                    _ => model.extras.elements.push(p.read_raw(&child)?),
                }
                Ok(())
            })?;
        }
        Ok(model)
    }

    fn read_aliases(&mut self, element: &Element) -> Result<(), XmlError> {
        if element.is_empty {
            return Ok(());
        }
        self.for_each_child(|p, child| {
            if child.name != "Alias" {
                return p.drop_element(&child);
            }
            let alias = child.required("Alias")?.to_string();
            let node_id = NodeId::parse(&p.read_text(&child)?)?;
            p.set.aliases.push(Alias { alias, node_id });
            Ok(())
        })
    }

    fn read_references(
        &mut self,
        element: &Element,
        references: &mut Vec<Reference>,
    ) -> Result<(), XmlError> {
        if element.is_empty {
            return Ok(());
        }
        self.for_each_child(|p, child| {
            if child.name != "Reference" {
                return p.drop_element(&child);
            }
            let reference_type = child.required("ReferenceType")?.to_string();
            let is_forward = child.boolean("IsForward", defaults::IS_FORWARD)?;
            let raw_target = p.read_text(&child)?;
            let target = child.convert("target", &raw_target, |raw| p.set.resolve_node_id(raw))?;
            references.push(Reference {
                reference_type,
                is_forward,
                target,
            });
            Ok(())
        })
    }

    fn read_role_permissions(
        &mut self,
        element: &Element,
        role_permissions: &mut Vec<RolePermission>,
    ) -> Result<(), XmlError> {
        if element.is_empty {
            return Ok(());
        }
        self.for_each_child(|p, child| {
            if child.name != "RolePermission" {
                return p.drop_element(&child);
            }
            let permissions = child.parsed("Permissions", 0u32)?;
            let role_id = p.read_text(&child)?;
            role_permissions.push(RolePermission {
                role_id,
                permissions,
            });
            Ok(())
        })
    }

    /// `Definition` 要素
    fn read_definition(&mut self, element: &Element) -> Result<DataTypeDefinition, XmlError> {
        let mut definition = DataTypeDefinition::new(element.required("Name")?);
        definition.symbolic_name = element.optional_string("SymbolicName");
        definition.is_union = element.boolean("IsUnion", false)?;
        definition.is_option_set = element.boolean("IsOptionSet", false)?;
        definition.extras.attributes = element.unknown_attributes(&DEFINITION_ATTRIBUTES);
        if !element.is_empty {
            self.for_each_child(|p, child| {
                if child.name == "Field" {
                    let field = p.read_field(&child)?;
                    definition.fields.push(field);
                } else {
                    definition.extras.elements.push(p.read_raw(&child)?);
                }
                Ok(())
            })?;
        }
        Ok(definition)
    }

    /// `Definition` 内の `Field` 要素
    fn read_field(&mut self, element: &Element) -> Result<DataTypeField, XmlError> {
        let e = element;
        let mut field = DataTypeField::new(e.required("Name")?);
        field.symbolic_name = e.optional_string("SymbolicName");
        field.data_type = e.string_or("DataType", defaults::DATA_TYPE);
        field.value_rank = e.parsed("ValueRank", defaults::VALUE_RANK)?;
        field.array_dimensions = e.optional_string("ArrayDimensions");
        field.max_string_length = e.parsed("MaxStringLength", 0)?;
        field.value = e.parsed_optional("Value")?;
        field.is_optional = e.boolean("IsOptional", false)?;
        field.allow_sub_types = e.boolean("AllowSubTypes", false)?;
        field.extras.attributes = e.unknown_attributes(&FIELD_ATTRIBUTES);
        if !e.is_empty {
            self.for_each_child(|p, child| {
                match child.name.as_str() {
                    "DisplayName" => field.display_names.push(p.read_localized_text(&child)?),
                    "Description" => field.descriptions.push(p.read_localized_text(&child)?),
                    _ => field.extras.elements.push(p.read_raw(&child)?),
                }
                Ok(())
            })?;
        }
        Ok(field)
    }

    /// 空文字列を省略と同じに扱う NodeId 属性（Alias 名も解決する）。
    /// UA-Nodeset の一部（AML など）は親のないノードに `ParentNodeId=""` を書いている
    fn optional_node_id(
        &self,
        element: &Element,
        attribute: &str,
    ) -> Result<Option<NodeId>, XmlError> {
        element
            .optional(attribute)
            .filter(|raw| !raw.trim().is_empty())
            .map(|raw| element.convert(attribute, raw, |raw| self.set.resolve_node_id(raw)))
            .transpose()
    }

    fn read_node(&mut self, class: NodeClass, element: &Element) -> Result<UANode, XmlError> {
        let node_id = element.convert("NodeId", element.required("NodeId")?, NodeId::parse)?;
        let browse_name = element.convert(
            "BrowseName",
            element.required("BrowseName")?,
            QualifiedName::parse,
        )?;
        // 空の ParentNodeId は「親なし」とみなす
        let parent_node_id = self.optional_node_id(element, "ParentNodeId")?;

        let mut base = NodeBase::new(node_id, browse_name);
        base.symbolic_name = element.optional_string("SymbolicName");
        base.release_status = element.release_status()?;
        base.write_mask = element.parsed("WriteMask", 0)?;
        base.user_write_mask = element.parsed("UserWriteMask", 0)?;
        base.access_restrictions = element.parsed_optional("AccessRestrictions")?;
        let mut display_name = None;
        let mut inverse_name = None;
        let mut additional_inverse_names = Vec::new();
        let mut value = None;
        let mut definition = None;
        if !element.is_empty {
            self.for_each_child(|p, child| {
                match (child.name.as_str(), class) {
                    // 複数ロケールの DisplayName 等は先頭を主、残りを翻訳として保持する
                    ("DisplayName", _) => p.read_localized_into(
                        &child,
                        &mut display_name,
                        &mut base.additional_display_names,
                    )?,
                    ("Description", _) => p.read_localized_into(
                        &child,
                        &mut base.description,
                        &mut base.additional_descriptions,
                    )?,
                    ("InverseName", NodeClass::ReferenceType) => p.read_localized_into(
                        &child,
                        &mut inverse_name,
                        &mut additional_inverse_names,
                    )?,
                    ("Category", _) => base.categories.push(p.read_text(&child)?),
                    ("Documentation", _) if base.documentation.is_none() => {
                        base.documentation = Some(p.read_text(&child)?)
                    }
                    ("References", _) => p.read_references(&child, &mut base.references)?,
                    ("RolePermissions", _) => {
                        p.read_role_permissions(&child, &mut base.role_permissions)?
                    }
                    ("Value", NodeClass::Variable | NodeClass::VariableType) if value.is_none() => {
                        value = Some(p.read_value(&child)?)
                    }
                    ("Definition", NodeClass::DataType) if definition.is_none() => {
                        definition = Some(p.read_definition(&child)?)
                    }
                    // Extensions などは XML のまま保持する
                    _ => base.extras.elements.push(p.read_raw(&child)?),
                }
                Ok(())
            })?;
        }
        if let Some(text) = display_name {
            base.display_name = text;
        }
        let supported = supported_attributes(class);
        base.extras.attributes = element
            .attributes
            .iter()
            .filter(|(key, _)| {
                !COMMON_ATTRIBUTES.contains(&key.as_str()) && !supported.contains(&key.as_str())
            })
            .cloned()
            .collect();

        let e = element;
        Ok(match class {
            NodeClass::Object => UANode::Object(UAObject {
                base,
                parent_node_id,
                event_notifier: e.parsed("EventNotifier", defaults::EVENT_NOTIFIER)?,
            }),
            NodeClass::Variable => UANode::Variable(UAVariable {
                base,
                parent_node_id,
                data_type: e.string_or("DataType", defaults::DATA_TYPE),
                value_rank: e.parsed("ValueRank", defaults::VALUE_RANK)?,
                array_dimensions: e.optional_string("ArrayDimensions"),
                access_level: e.parsed("AccessLevel", defaults::ACCESS_LEVEL)?,
                user_access_level: e.parsed("UserAccessLevel", defaults::ACCESS_LEVEL)?,
                historizing: e.boolean("Historizing", defaults::HISTORIZING)?,
                minimum_sampling_interval: e.optional_string("MinimumSamplingInterval"),
                value,
            }),
            NodeClass::Method => UANode::Method(UAMethod {
                base,
                parent_node_id,
                executable: e.boolean("Executable", defaults::EXECUTABLE)?,
                method_declaration_id: self.optional_node_id(e, "MethodDeclarationId")?,
            }),
            NodeClass::ObjectType => UANode::ObjectType(UAObjectType {
                base,
                is_abstract: e.boolean("IsAbstract", defaults::IS_ABSTRACT)?,
            }),
            NodeClass::VariableType => UANode::VariableType(UAVariableType {
                base,
                data_type: e.string_or("DataType", defaults::DATA_TYPE),
                value_rank: e.parsed("ValueRank", defaults::VALUE_RANK)?,
                array_dimensions: e.optional_string("ArrayDimensions"),
                is_abstract: e.boolean("IsAbstract", defaults::IS_ABSTRACT)?,
                value,
            }),
            NodeClass::DataType => UANode::DataType(UADataType {
                base,
                is_abstract: e.boolean("IsAbstract", defaults::IS_ABSTRACT)?,
                definition,
            }),
            NodeClass::ReferenceType => UANode::ReferenceType(UAReferenceType {
                base,
                is_abstract: e.boolean("IsAbstract", defaults::IS_ABSTRACT)?,
                symmetric: e.boolean("Symmetric", defaults::SYMMETRIC)?,
                inverse_name,
                additional_inverse_names,
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        DataTypeDefinition, DataTypeField, ModelTableEntry, ReleaseStatus, RolePermission,
    };

    const MINIMAL: &str = include_str!("../../tests/fixtures/minimal_nodeset2.xml");

    fn wrap(body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<UANodeSet xmlns="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">{body}</UANodeSet>"#
        )
    }

    fn reference(reference_type: &str, is_forward: bool, target: &str) -> Reference {
        Reference {
            reference_type: reference_type.into(),
            is_forward,
            target: NodeId::parse(target).unwrap(),
        }
    }

    #[test]
    fn reads_minimal_fixture() {
        let set = read_nodeset(MINIMAL).unwrap();
        assert_eq!(
            set.namespace_uris,
            vec!["http://example.com/NodeWeaver/Sample".to_string()]
        );
        assert!(set.aliases.is_empty());
        assert_eq!(set.nodes.len(), 2);

        let UANode::Object(obj) = &set.nodes[0] else {
            panic!("expected UAObject, got {:?}", set.nodes[0]);
        };
        assert_eq!(obj.base.node_id, NodeId::numeric(1, 1001));
        assert_eq!(obj.base.browse_name, QualifiedName::new(1, "SampleDevice"));
        assert_eq!(obj.base.display_name, LocalizedText::new("SampleDevice"));
        assert_eq!(obj.event_notifier, 0);
        assert_eq!(
            obj.base.references,
            vec![
                reference("Organizes", false, "i=85"),
                reference("HasTypeDefinition", true, "i=58"),
            ]
        );

        let UANode::Variable(var) = &set.nodes[1] else {
            panic!("expected UAVariable, got {:?}", set.nodes[1]);
        };
        assert_eq!(var.base.node_id, NodeId::numeric(1, 1002));
        assert_eq!(var.data_type, "Double");
        assert_eq!(var.value_rank, -1);
        assert_eq!(var.access_level, 1);
        assert_eq!(var.array_dimensions, None);
        assert_eq!(var.parent_node_id, None);
        assert_eq!(
            var.base.references[0],
            reference("HasComponent", false, "ns=1;i=1001")
        );
    }

    const RICH: &str = include_str!("../../tests/fixtures/rich_nodeset2.xml");

    fn localized(locale: &str, text: &str) -> LocalizedText {
        LocalizedText {
            locale: Some(locale.into()),
            text: text.into(),
        }
    }

    fn role(role_id: &str, permissions: u32) -> RolePermission {
        RolePermission {
            role_id: role_id.into(),
            permissions,
        }
    }

    fn attr(name: &str, value: &str) -> (String, String) {
        (name.into(), value.into())
    }

    fn rich_node(set: &NodeSet, id: u32) -> &UANode {
        set.find_node(&NodeId::numeric(1, id)).unwrap()
    }

    #[test]
    fn reads_rich_fixture_without_dropping_anything() {
        let (_, report) = read_nodeset_with_report(RICH).unwrap();
        assert_eq!(report, ReadReport::default());
    }

    #[test]
    fn reads_root_attributes_and_top_level_unknown_elements_as_extras() {
        let set = read_nodeset(RICH).unwrap();
        assert_eq!(
            set.extras.attributes,
            vec![
                attr("xmlns:uax", "http://opcfoundation.org/UA/2008/02/Types.xsd"),
                attr("LastModified", "2025-01-01T00:00:00Z"),
            ]
        );
        assert_eq!(set.extras.elements.len(), 3);
        assert_eq!(
            set.extras.elements[0],
            "<ServerUris>\n    <Uri>urn:server</Uri>\n  </ServerUris>"
        );
        assert!(set.extras.elements[1].starts_with("<Extensions>\n    <Extension>"));
        assert!(set.extras.elements[1].ends_with("</Extension>\n  </Extensions>"));
        assert!(set.extras.elements[2].starts_with(r#"<UAView NodeId="ns=1;i=6001""#));
        assert!(set.extras.elements[2].ends_with("</UAView>"));
        // UAView は NodeWeaver のノードとしては扱わない
        assert!(set.find_node(&NodeId::numeric(1, 6001)).is_none());
    }

    #[test]
    fn reads_models_and_required_models() {
        let set = read_nodeset(RICH).unwrap();
        let mut required = ModelTableEntry::new("http://opcfoundation.org/UA/");
        required.version = Some("1.05.04".into());
        required.publication_date = Some("2025-01-08T00:00:00Z".into());
        let mut model = ModelTableEntry::new("http://example.com/NodeWeaver/Rich/");
        model.xml_schema_uri = Some("http://example.com/NodeWeaver/Rich/Types.xsd".into());
        model.version = Some("1.0.0".into());
        model.publication_date = Some("2025-01-01T00:00:00Z".into());
        model.model_version = Some("1.0.0".into());
        model.role_permissions = vec![role("i=15656", 1)];
        model.required_models = vec![required];
        model.extras.attributes = vec![attr("AccessRestrictions", "1")];
        assert_eq!(set.models, vec![model]);
    }

    #[test]
    fn reads_common_node_metadata() {
        let set = read_nodeset(RICH).unwrap();
        let pump_type = rich_node(&set, 1001).base();
        assert_eq!(pump_type.display_name, localized("en", "PumpType"));
        assert_eq!(
            pump_type.additional_display_names,
            vec![localized("de", "Pumpentyp")]
        );
        assert_eq!(pump_type.description, Some(localized("en", "A pump.")));
        assert_eq!(
            pump_type.additional_descriptions,
            vec![localized("de", "Eine Pumpe.")]
        );
        assert_eq!(pump_type.categories, ["Pump Base", "Pump Extended"]);
        assert_eq!(
            pump_type.role_permissions,
            vec![role("i=15656", 3), role("i=15668", 1)]
        );
        assert_eq!(pump_type.write_mask, 4);
        assert_eq!(pump_type.user_write_mask, 0);
        assert_eq!(pump_type.access_restrictions, None);
        assert!(pump_type.extras.attributes.is_empty());
        assert_eq!(
            pump_type.extras.elements,
            vec![
                "<Extensions>\n      <Extension>\n        <Vendor xmlns=\"urn:vendor\">Pump &lt;Data&gt;</Vendor>\n      </Extension>\n    </Extensions>".to_string()
            ]
        );

        let pump_mode = rich_node(&set, 3001).base();
        assert_eq!(pump_mode.symbolic_name.as_deref(), Some("PumpModeEnum"));
        assert_eq!(
            pump_mode.documentation.as_deref(),
            Some("https://reference.opcfoundation.org/")
        );
        assert_eq!(pump_mode.extras.attributes, vec![attr("Purpose", "Normal")]);

        assert_eq!(
            rich_node(&set, 3002).base().release_status,
            ReleaseStatus::Draft
        );
        let pump = rich_node(&set, 5001).base();
        assert_eq!(pump.release_status, ReleaseStatus::Deprecated);
        assert_eq!(pump.symbolic_name.as_deref(), Some("Pump_1"));
        assert_eq!(pump.extras.attributes, vec![attr("DesignToolOnly", "true")]);
        assert_eq!(pump.release_status, ReleaseStatus::Deprecated);

        let UANode::ReferenceType(drives) = rich_node(&set, 1003) else {
            unreachable!()
        };
        assert_eq!(drives.inverse_name, Some(localized("en", "DrivenBy")));
        assert_eq!(
            drives.additional_inverse_names,
            vec![localized("de", "AngetriebenVon")]
        );
    }

    #[test]
    fn reads_variable_values_and_class_specific_attributes() {
        let set = read_nodeset(RICH).unwrap();
        let UANode::Variable(speed) = rich_node(&set, 5002) else {
            unreachable!()
        };
        assert_eq!(speed.user_access_level, 3);
        assert!(speed.historizing);
        assert_eq!(
            speed.value.as_deref(),
            Some("<uax:ListOfDouble>\n        <uax:Double>1.5</uax:Double>\n        <uax:Double>2.5</uax:Double>\n      </uax:ListOfDouble>")
        );
        assert_eq!(speed.minimum_sampling_interval.as_deref(), Some("100"));
        assert_eq!(speed.base.access_restrictions, Some(2));
        assert!(speed.base.extras.attributes.is_empty());

        let UANode::Variable(settings) = rich_node(&set, 5003) else {
            unreachable!()
        };
        assert_eq!(settings.user_access_level, 1);
        assert!(!settings.historizing);
        let value = settings.value.as_deref().unwrap();
        assert!(value.starts_with(
            r#"<ExtensionObject xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd">"#
        ));
        assert!(value.contains("<Label>main &amp; backup</Label>"));
        assert!(value.ends_with("</ExtensionObject>"));

        let UANode::VariableType(range) = rich_node(&set, 1002) else {
            unreachable!()
        };
        assert_eq!(range.value.as_deref(), Some("<uax:Double>0.5</uax:Double>"));
        assert_eq!(range.base.symbolic_name.as_deref(), Some("Range_Type"));

        let UANode::Method(start) = rich_node(&set, 5004) else {
            unreachable!()
        };
        assert_eq!(start.method_declaration_id, Some(NodeId::numeric(1, 7001)));
        assert_eq!(
            start.base.extras.attributes,
            vec![attr("UserExecutable", "false")]
        );
    }

    #[test]
    fn reads_data_type_definitions() {
        let set = read_nodeset(RICH).unwrap();
        let UANode::DataType(mode) = rich_node(&set, 3001) else {
            unreachable!()
        };
        let mut off = DataTypeField::new("Off");
        off.value = Some(0);
        off.display_names = vec![localized("en", "Off"), localized("ja", "停止")];
        off.descriptions = vec![LocalizedText::new("The pump is off & idle.")];
        let mut on = DataTypeField::new("On");
        on.value = Some(1);
        on.symbolic_name = Some("On_".into());
        let mut expected = DataTypeDefinition::new("1:PumpMode");
        expected.fields = vec![off, on];
        expected.extras.attributes = vec![attr("BaseType", "Enumeration")];
        assert_eq!(mode.definition, Some(expected));

        let UANode::DataType(settings) = rich_node(&set, 3002) else {
            unreachable!()
        };
        let mut speed = DataTypeField::new("Speed");
        speed.data_type = "Double".into();
        speed.value_rank = 1;
        speed.array_dimensions = Some("3".into());
        speed.is_optional = true;
        let mut label = DataTypeField::new("Label");
        label.data_type = "String".into();
        label.max_string_length = 32;
        label.allow_sub_types = true;
        let mut mode_field = DataTypeField::new("Mode");
        mode_field.data_type = "ns=1;i=3001".into();
        let mut expected = DataTypeDefinition::new("1:PumpSettings");
        expected.symbolic_name = Some("Settings".into());
        expected.is_union = true;
        expected.fields = vec![speed, label, mode_field];
        assert_eq!(settings.definition, Some(expected));
    }

    #[test]
    fn keeps_unknown_content_inside_definitions_and_models() {
        let xml = wrap(
            r#"
  <Models><Model ModelUri="urn:m" Extra="1"><Note>n</Note></Model></Models>
  <UADataType NodeId="ns=1;i=1" BrowseName="1:DT">
    <Definition Name="1:DT" IsOptionSet="1" Flag="x"><Note/><Field Name="a" Tag="t"><Documentation>d</Documentation></Field></Definition>
  </UADataType>
  <UAMethod NodeId="ns=1;i=2" BrowseName="1:M" MethodDeclarationId="" xmlns:v="urn:v" v:Hint="h"/>
"#,
        );
        let (set, report) = read_nodeset_with_report(&xml).unwrap();
        assert_eq!(report, ReadReport::default());
        assert_eq!(set.models[0].extras.attributes, vec![attr("Extra", "1")]);
        assert_eq!(set.models[0].extras.elements, ["<Note>n</Note>"]);
        let UANode::DataType(dt) = &set.nodes[0] else {
            unreachable!()
        };
        let definition = dt.definition.as_ref().unwrap();
        assert!(definition.is_option_set);
        assert_eq!(definition.extras.attributes, vec![attr("Flag", "x")]);
        assert_eq!(definition.extras.elements, ["<Note/>"]);
        assert_eq!(
            definition.fields[0].extras.attributes,
            vec![attr("Tag", "t")]
        );
        assert_eq!(
            definition.fields[0].extras.elements,
            ["<Documentation>d</Documentation>"]
        );
        let UANode::Method(m) = &set.nodes[1] else {
            unreachable!()
        };
        // 空の MethodDeclarationId は省略と同じ
        assert_eq!(m.method_declaration_id, None);
        assert_eq!(
            m.base.extras.attributes,
            vec![attr("xmlns:v", "urn:v"), attr("v:Hint", "h")]
        );
    }

    #[test]
    fn handles_empty_and_misplaced_new_elements() {
        let xml = wrap(
            r#"
  <Models/>
  <Models><Model ModelUri="urn:a"/><Note/></Models>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:O">
    <Documentation>first</Documentation>
    <Documentation>second</Documentation>
    <RolePermissions/>
    <RolePermissions><Note/><RolePermission>i=1</RolePermission></RolePermissions>
    <Value><Int32>1</Int32></Value>
    <Definition Name="x"/>
    <InverseName>y</InverseName>
  </UAObject>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:V"><Value/><Value>2</Value></UAVariable>
  <UADataType NodeId="ns=1;i=3" BrowseName="1:D"><Definition Name="1:D"/><Definition Name="1:E"/></UADataType>
"#,
        );
        let (set, report) = read_nodeset_with_report(&xml).unwrap();
        assert_eq!(report.dropped, ["Note"]);
        assert_eq!(set.models, vec![ModelTableEntry::new("urn:a")]);

        let object = set.nodes[0].base();
        assert_eq!(object.documentation.as_deref(), Some("first"));
        assert_eq!(object.role_permissions, vec![role("i=1", 0)]);
        // 仕様上そのノードクラスに属さない要素は XML のまま保持する
        assert_eq!(
            object.extras.elements,
            [
                "<Documentation>second</Documentation>",
                "<Value><Int32>1</Int32></Value>",
                r#"<Definition Name="x"/>"#,
                "<InverseName>y</InverseName>",
            ]
        );

        let UANode::Variable(var) = &set.nodes[1] else {
            unreachable!()
        };
        assert_eq!(var.value.as_deref(), Some(""));
        assert_eq!(var.base.extras.elements, ["<Value>2</Value>"]);

        let UANode::DataType(dt) = &set.nodes[2] else {
            unreachable!()
        };
        assert_eq!(dt.definition, Some(DataTypeDefinition::new("1:D")));
        assert_eq!(dt.base.extras.elements, [r#"<Definition Name="1:E"/>"#]);
    }

    #[test]
    fn reads_every_node_class_with_optional_attributes() {
        let xml = wrap(
            r#"
  <Models><Model ModelUri="urn:x"/></Models>
  <UAObjectType NodeId="ns=1;i=1" BrowseName="1:PumpType" IsAbstract="true">
    <DisplayName Locale="en">Pump Type</DisplayName>
    <DisplayName Locale="ja">ポンプ型</DisplayName>
    <Description Locale="en">A pump &amp; motor</Description>
  </UAObjectType>
  <UAVariableType NodeId="ns=1;i=2" BrowseName="1:VT" DataType="i=11" ValueRank="1" ArrayDimensions="3" IsAbstract="1"/>
  <UADataType NodeId="ns=1;i=3" BrowseName="1:DT"><Definition Name="DT"><Field Name="a"/></Definition></UADataType>
  <UAReferenceType NodeId="ns=1;i=4" BrowseName="1:Drives" Symmetric="true">
    <InverseName>DrivenBy</InverseName>
  </UAReferenceType>
  <UAObject NodeId="ns=1;i=5" BrowseName="1:P&amp;1" EventNotifier="5" ParentNodeId="ns=1;i=9"/>
  <UAVariable NodeId="ns=1;i=6" BrowseName="1:Speed" ParentNodeId="ns=1;i=5" ValueRank="-2" AccessLevel="3">
    <Value><Double xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd">1.5</Double></Value>
  </UAVariable>
  <UAMethod NodeId="ns=1;i=7" BrowseName="1:Start" Executable="false"/>
  <UAView NodeId="ns=1;i=8" BrowseName="1:View"><DisplayName>View</DisplayName></UAView>
  <Extensions><Extension><Foo/></Extension></Extensions>
"#,
        );
        let set = read_nodeset(&xml).unwrap();
        let classes: Vec<_> = set.nodes.iter().map(UANode::node_class).collect();
        assert_eq!(
            classes,
            [
                NodeClass::ObjectType,
                NodeClass::VariableType,
                NodeClass::DataType,
                NodeClass::ReferenceType,
                NodeClass::Object,
                NodeClass::Variable,
                NodeClass::Method,
            ]
        );

        let UANode::ObjectType(ot) = &set.nodes[0] else {
            unreachable!()
        };
        assert!(ot.is_abstract);
        assert_eq!(
            ot.base.display_name,
            LocalizedText {
                locale: Some("en".into()),
                text: "Pump Type".into()
            }
        );
        assert_eq!(
            ot.base.description,
            Some(LocalizedText {
                locale: Some("en".into()),
                text: "A pump & motor".into()
            })
        );

        let UANode::VariableType(vt) = &set.nodes[1] else {
            unreachable!()
        };
        assert_eq!(vt.data_type, "i=11");
        assert_eq!(vt.value_rank, 1);
        assert_eq!(vt.array_dimensions.as_deref(), Some("3"));
        assert!(vt.is_abstract);

        let UANode::DataType(dt) = &set.nodes[2] else {
            unreachable!()
        };
        assert!(!dt.is_abstract);
        assert_eq!(dt.base.display_name.text, "DT");

        let UANode::ReferenceType(rt) = &set.nodes[3] else {
            unreachable!()
        };
        assert!(rt.symmetric);
        assert!(!rt.is_abstract);
        assert_eq!(rt.inverse_name, Some(LocalizedText::new("DrivenBy")));

        let UANode::Object(obj) = &set.nodes[4] else {
            unreachable!()
        };
        assert_eq!(obj.base.browse_name, QualifiedName::new(1, "P&1"));
        assert_eq!(obj.event_notifier, 5);
        assert_eq!(obj.parent_node_id, Some(NodeId::numeric(1, 9)));

        let UANode::Variable(var) = &set.nodes[5] else {
            unreachable!()
        };
        assert_eq!(var.data_type, "i=24");
        assert_eq!(var.value_rank, -2);
        assert_eq!(var.access_level, 3);
        assert_eq!(var.parent_node_id, Some(NodeId::numeric(1, 5)));

        let UANode::Method(m) = &set.nodes[6] else {
            unreachable!()
        };
        assert!(!m.executable);
    }

    #[test]
    fn resolves_aliases_in_reference_targets_and_parent_ids() {
        let xml = wrap(
            r#"
  <Aliases>
    <Alias Alias="HasComponent">i=47</Alias>
    <Alias Alias="Root">i=84</Alias>
  </Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:A" ParentNodeId="Root">
    <References>
      <Reference ReferenceType="HasComponent" IsForward="false">Root</Reference>
      <Reference ReferenceType="i=40" IsForward="true"> ns=1;i=2 </Reference>
    </References>
  </UAObject>
"#,
        );
        let set = read_nodeset(&xml).unwrap();
        assert_eq!(set.aliases.len(), 2);
        assert_eq!(set.aliases[0].alias, "HasComponent");
        assert_eq!(set.aliases[0].node_id, NodeId::numeric(0, 47));

        let UANode::Object(obj) = &set.nodes[0] else {
            unreachable!()
        };
        assert_eq!(obj.parent_node_id, Some(NodeId::numeric(0, 84)));
        assert_eq!(
            obj.base.references,
            vec![
                reference("HasComponent", false, "i=84"),
                reference("i=40", true, "ns=1;i=2"),
            ]
        );
    }

    #[test]
    fn accepts_namespace_prefixed_elements_and_cdata() {
        let xml = r#"<ua:UANodeSet xmlns:ua="http://opcfoundation.org/UA/2011/03/UANodeSet.xsd">
  <ua:NamespaceUris><ua:Uri><![CDATA[urn:cdata]]></ua:Uri></ua:NamespaceUris>
  <ua:UAObject NodeId="ns=1;i=1" BrowseName="1:A"><!-- comment --><ua:DisplayName>Alpha</ua:DisplayName></ua:UAObject>
</ua:UANodeSet>"#;
        let set = read_nodeset(xml).unwrap();
        assert_eq!(set.namespace_uris, vec!["urn:cdata".to_string()]);
        assert_eq!(set.nodes[0].base().display_name.text, "Alpha");
    }

    #[test]
    fn tolerates_empty_containers_and_unknown_children() {
        let xml = wrap(
            r#"
  <NamespaceUris><Note>ignored</Note><Uri>urn:a</Uri></NamespaceUris>
  <NamespaceUris/>
  <Aliases/>
  <Aliases><Note/><Alias Alias="Obj">i=58</Alias></Aliases>
  <UAObject NodeId="ns=1;i=1" BrowseName="1:A">
    <DisplayName>Al<?pi data?><b>ignored</b>pha</DisplayName>
    <References/>
  </UAObject>
  <UAObject NodeId="ns=1;i=2" BrowseName="1:B">
    <DisplayName/>
    <References><Note/><Reference ReferenceType="HasTypeDefinition">Obj</Reference></References>
  </UAObject>
"#,
        );
        let set = read_nodeset(&xml).unwrap();
        assert_eq!(set.namespace_uris, vec!["urn:a".to_string()]);
        assert_eq!(set.aliases.len(), 1);
        assert_eq!(set.nodes[0].base().display_name.text, "Alpha");
        assert!(set.nodes[0].base().references.is_empty());
        assert_eq!(set.nodes[1].base().display_name.text, "");
        assert_eq!(
            set.nodes[1].base().references,
            vec![reference("HasTypeDefinition", true, "i=58")]
        );
    }

    #[test]
    fn reports_content_that_is_not_preserved() {
        let xml = wrap(
            r#"
  <Models><Model ModelUri="urn:x"/></Models>
  <NamespaceUris><Uri>urn:a</Uri><Note/></NamespaceUris>
  <Aliases><Alias Alias="A">i=1</Alias><Comment/></Aliases>
  <UAObjectType NodeId="ns=1;i=1" BrowseName="1:T" SymbolicName="T" IsAbstract="true">
    <DisplayName Locale="en">T</DisplayName>
    <DisplayName Locale="ja">型</DisplayName>
    <Description>a</Description>
    <Description Locale="ja">b</Description>
    <Documentation>docs</Documentation>
  </UAObjectType>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:V" Historizing="true" AccessLevel="3" UserAccessLevel="1">
    <DisplayName>V<b>bold</b></DisplayName>
    <References><Reference ReferenceType="HasComponent" IsForward="false">ns=1;i=1</Reference><Extra/></References>
    <Value><Double>1</Double></Value>
  </UAVariable>
  <UAReferenceType NodeId="ns=1;i=3" BrowseName="1:R">
    <InverseName>X</InverseName><InverseName Locale="ja">Y</InverseName>
  </UAReferenceType>
  <UAView NodeId="ns=1;i=4" BrowseName="1:View"/>
  <Extensions/>
"#,
        );
        let (set, report) = read_nodeset_with_report(&xml).unwrap();
        assert_eq!(set, read_nodeset(&xml).unwrap());
        // 要素・属性は保持されるため、テキスト中の子要素とコンテナ内の未知の要素のみが失われる
        assert_eq!(report.dropped, ["Comment", "Extra", "Note", "b"]);
    }

    #[test]
    fn reports_nothing_for_fully_supported_files() {
        let (_, report) = read_nodeset_with_report(MINIMAL).unwrap();
        assert_eq!(report, ReadReport::default());

        // ルート要素の属性（名前空間宣言・LastModified など）は対象外
        let xml = r#"<UANodeSet xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" LastModified="2024-01-01T00:00:00Z"/>"#;
        assert!(read_nodeset_with_report(xml).unwrap().1.dropped.is_empty());
        assert_eq!(read_nodeset_with_report(" "), Err(XmlError::EmptyContent));
    }

    #[test]
    fn reads_empty_nodeset() {
        let set = read_nodeset("<UANodeSet/>").unwrap();
        assert_eq!(set, NodeSet::default());
    }

    fn missing(element: &str, attribute: &str) -> XmlError {
        XmlError::MissingAttribute {
            element: element.into(),
            attribute: attribute.into(),
        }
    }

    fn invalid(element: &str, attribute: &str, value: &str) -> XmlError {
        XmlError::InvalidAttribute {
            element: element.into(),
            attribute: attribute.into(),
            value: value.into(),
        }
    }

    #[test]
    fn reports_errors() {
        let cases: Vec<(String, XmlError)> = vec![
            ("  ".into(), XmlError::EmptyContent),
            ("<Foo/>".into(), XmlError::UnexpectedRoot("Foo".into())),
            (
                "<?xml version=\"1.0\"?><!-- only -->".into(),
                XmlError::UnexpectedRoot("(none)".into()),
            ),
            (
                wrap(r#"<UAObject BrowseName="1:A"/>"#),
                missing("UAObject", "NodeId"),
            ),
            (
                wrap(r#"<UAObject NodeId="ns=1;i=1"/>"#),
                missing("UAObject", "BrowseName"),
            ),
            (
                wrap(r#"<UAObject NodeId="bad" BrowseName="1:A"/>"#),
                invalid("UAObject", "NodeId", "bad"),
            ),
            (
                wrap(r#"<UAObject NodeId="i=1" BrowseName="1:"/>"#),
                invalid("UAObject", "BrowseName", "1:"),
            ),
            (
                wrap(r#"<UAMethod NodeId="i=1" BrowseName="A" ParentNodeId="bad"/>"#),
                invalid("UAMethod", "ParentNodeId", "bad"),
            ),
            (
                wrap(r#"<UAVariable NodeId="i=1" BrowseName="A" ValueRank="abc"/>"#),
                invalid("UAVariable", "ValueRank", "abc"),
            ),
            (
                wrap(r#"<UAObjectType NodeId="i=1" BrowseName="A" IsAbstract="yes"/>"#),
                invalid("UAObjectType", "IsAbstract", "yes"),
            ),
            (
                wrap(
                    r#"<UAObject NodeId="i=1" BrowseName="A"><References><Reference IsForward="true">i=2</Reference></References></UAObject>"#,
                ),
                missing("Reference", "ReferenceType"),
            ),
            (
                wrap(
                    r#"<UAObject NodeId="i=1" BrowseName="A"><References><Reference ReferenceType="Organizes">NoSuchAlias</Reference></References></UAObject>"#,
                ),
                invalid("Reference", "target", "NoSuchAlias"),
            ),
            (
                wrap(r#"<Aliases><Alias>i=1</Alias></Aliases>"#),
                missing("Alias", "Alias"),
            ),
            (
                wrap(r#"<UAObject NodeId="i=1" BrowseName="A" ReleaseStatus="Beta"/>"#),
                invalid("UAObject", "ReleaseStatus", "Beta"),
            ),
            (
                wrap(r#"<UAVariable NodeId="i=1" BrowseName="A" UserAccessLevel="x"/>"#),
                invalid("UAVariable", "UserAccessLevel", "x"),
            ),
            (
                wrap(r#"<UAVariable NodeId="i=1" BrowseName="A" Historizing="maybe"/>"#),
                invalid("UAVariable", "Historizing", "maybe"),
            ),
            (
                wrap(r#"<UAMethod NodeId="i=1" BrowseName="A" MethodDeclarationId="Nope"/>"#),
                invalid("UAMethod", "MethodDeclarationId", "Nope"),
            ),
            (
                wrap(r#"<Models><Model Version="1"/></Models>"#),
                missing("Model", "ModelUri"),
            ),
            (
                wrap(r#"<Models><Model ModelUri="a"><RequiredModel/></Model></Models>"#),
                missing("RequiredModel", "ModelUri"),
            ),
            (
                wrap(
                    r#"<UAObject NodeId="i=1" BrowseName="A"><RolePermissions><RolePermission Permissions="-1">i=1</RolePermission></RolePermissions></UAObject>"#,
                ),
                invalid("RolePermission", "Permissions", "-1"),
            ),
            (
                wrap(r#"<UADataType NodeId="i=1" BrowseName="A"><Definition/></UADataType>"#),
                missing("Definition", "Name"),
            ),
            (
                wrap(
                    r#"<UADataType NodeId="i=1" BrowseName="A"><Definition Name="A" IsUnion="2"/></UADataType>"#,
                ),
                invalid("Definition", "IsUnion", "2"),
            ),
            (
                wrap(
                    r#"<UADataType NodeId="i=1" BrowseName="A"><Definition Name="A"><Field/></Definition></UADataType>"#,
                ),
                missing("Field", "Name"),
            ),
            (
                wrap(
                    r#"<UADataType NodeId="i=1" BrowseName="A"><Definition Name="A"><Field Name="f" Value="one"/></Definition></UADataType>"#,
                ),
                invalid("Field", "Value", "one"),
            ),
            (
                wrap(
                    r#"<UADataType NodeId="i=1" BrowseName="A"><Definition Name="A"><Field Name="f" MaxStringLength="-1"/></Definition></UADataType>"#,
                ),
                invalid("Field", "MaxStringLength", "-1"),
            ),
        ];
        for (xml, expected) in cases {
            assert_eq!(read_nodeset(&xml), Err(expected), "xml: {xml}");
        }
    }

    #[test]
    fn treats_an_empty_parent_node_id_as_no_parent() {
        // UA-Nodeset の一部（AML など）は親のないノードに ParentNodeId="" を書いている
        let xml = wrap(
            r#"<UAObject NodeId="ns=1;i=1" BrowseName="1:A" ParentNodeId=""/>
  <UAVariable NodeId="ns=1;i=2" BrowseName="1:B" ParentNodeId="  "/>"#,
        );
        let (set, report) = read_nodeset_with_report(&xml).unwrap();
        let parents: Vec<_> = set
            .nodes
            .iter()
            .map(|node| match node {
                UANode::Object(object) => object.parent_node_id.clone(),
                UANode::Variable(variable) => variable.parent_node_id.clone(),
                other => panic!("unexpected node {other:?}"),
            })
            .collect();
        assert_eq!(parents, vec![None, None]);
        assert!(report.dropped.is_empty(), "{:?}", report.dropped);
    }

    #[test]
    fn invalid_values_name_the_element_and_attribute() {
        let err = read_nodeset(&wrap(
            r#"<UAObject NodeId="ns=1;i=1" BrowseName="1:A" ParentNodeId="ns=x;i=1"/>"#,
        ))
        .unwrap_err();
        assert_eq!(
            err.to_string(),
            "<UAObject> has invalid ParentNodeId: ns=x;i=1"
        );
    }

    #[test]
    fn reports_malformed_xml() {
        for xml in [
            "<UANodeSet><UAObject NodeId=\"i=1\" BrowseName=\"A\"></UANodeSet>",
            "<UANodeSet><UAObject NodeId=\"i=1\" BrowseName=\"A\">",
            "<UANodeSet><NamespaceUris><Uri>x",
            "<UANodeSet><Models><Model ModelUri=\"urn:x\">",
            "<UANodeSet><Extensions><Extension>",
            "<UANodeSet><UAVariable NodeId=\"i=1\" BrowseName=\"A\"><Value><x>",
            "<UANodeSet><UAObject NodeId=\"i=1\" BrowseName=\"A\" NodeId=\"i=2\"/></UANodeSet>",
            "<UANodeSet><NamespaceUris><Uri>&bogus;</Uri></NamespaceUris></UANodeSet>",
        ] {
            assert!(
                matches!(read_nodeset(xml), Err(XmlError::Malformed(_))),
                "xml: {xml} => {:?}",
                read_nodeset(xml)
            );
        }
    }

    #[test]
    fn keeps_raw_values_of_a_file_with_a_byte_order_mark() {
        let xml = wrap(
            r#"<UAVariable NodeId="i=1" BrowseName="A"><Value><String>hello</String></Value></UAVariable><Extensions/>"#,
        );
        let set = read_nodeset(&format!("\u{feff}{xml}")).unwrap();
        assert_eq!(set, read_nodeset(&xml).unwrap());
        let UANode::Variable(var) = &set.nodes[0] else {
            panic!("not a variable");
        };
        assert_eq!(var.value.as_deref(), Some("<String>hello</String>"));
    }

    #[test]
    fn reads_access_levels_with_extended_bits() {
        // AccessLevel は xs:unsignedInt（1025 = CurrentRead + WriteFullArrayOnly）
        let xml = wrap(
            r#"<UAVariable NodeId="i=1" BrowseName="A" AccessLevel="1025" UserAccessLevel="4294967295"/>"#,
        );
        let set = read_nodeset(&xml).unwrap();
        let UANode::Variable(var) = &set.nodes[0] else {
            panic!("not a variable");
        };
        assert_eq!(var.access_level, 1025);
        assert_eq!(var.user_access_level, u32::MAX);
        let written = crate::xml::write_nodeset(&set);
        assert_eq!(read_nodeset(&written).unwrap(), set);
    }

    #[test]
    fn reports_comments_it_cannot_keep() {
        const NODE: &str = r#"<UAObject NodeId="ns=1;i=1" BrowseName="1:A"/>"#;
        for body in [
            "<!-- a --><Aliases/>".to_string(),
            "<!-- a --><Extensions/>".into(),
            "<Aliases><!-- a --></Aliases>".into(),
            format!("{NODE}<!-- a -->"),
            NODE.replace("/>", "><!-- a --><DisplayName>A</DisplayName></UAObject>"),
            NODE.replace("/>", "><DisplayName>A<!-- a --></DisplayName></UAObject>"),
        ] {
            let (_, report) = read_nodeset_with_report(&wrap(&body)).unwrap();
            assert_eq!(report.dropped, ["<!-- -->"], "{body}");
        }
        for xml in [
            wrap(NODE) + "\n<!-- a -->",
            "<UANodeSet/><!-- a -->".to_string(),
        ] {
            let (_, report) = read_nodeset_with_report(&xml).unwrap();
            assert_eq!(report.dropped, ["<!-- -->"], "{xml}");
        }
        // XML のまま保持する要素の中のコメントは残る
        let body = "<Extensions><!-- a --></Extensions>";
        let (set, report) = read_nodeset_with_report(&wrap(body)).unwrap();
        assert_eq!(set.extras.elements, [body]);
        assert!(report.dropped.is_empty());
    }
}
