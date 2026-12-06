//! InputArguments / OutputArguments プロパティの値（`ListOfExtensionObject` に入った `Argument`）の読み書き

use quick_xml::events::Event;
use quick_xml::Reader;

use super::variant::{escape, TYPES_NAMESPACE};
use crate::domain::{Argument, LocalizedText};

/// `Argument` の XML エンコーディングの NodeId（`TypeId` に書く）
const ARGUMENT_ENCODING_ID: &str = "i=297";

/// 値の XML から引数の一覧を読む。読めない内容（未知の要素・型）を含むなら `None`
pub fn arguments_from_value(raw: &str) -> Option<Vec<Argument>> {
    if raw.trim().is_empty() {
        return Some(Vec::new());
    }
    let list = parse_element(raw)?;
    if list.name != "ListOfExtensionObject" || !list.text.is_empty() {
        return None;
    }
    list.children
        .iter()
        .map(argument_from_extension_object)
        .collect()
}

fn argument_from_extension_object(object: &XmlElement) -> Option<Argument> {
    if object.name != "ExtensionObject" {
        return None;
    }
    let mut body = None;
    for child in &object.children {
        match child.name.as_str() {
            "TypeId" => {}
            "Body" if body.is_none() => body = Some(child),
            _ => return None,
        }
    }
    match body?.children.as_slice() {
        [argument] if argument.name == "Argument" => argument_from_element(argument),
        _ => None,
    }
}

fn argument_from_element(element: &XmlElement) -> Option<Argument> {
    let mut argument = Argument::new("", "");
    let mut data_type = None;
    for child in &element.children {
        match child.name.as_str() {
            "Name" => argument.name = child.text.clone(),
            "DataType" => data_type = Some(child.child_text("Identifier")?),
            "ValueRank" => argument.value_rank = child.text.parse().ok()?,
            "ArrayDimensions" => {
                let lengths: Option<Vec<String>> = child
                    .children
                    .iter()
                    .map(|length| {
                        (length.name == "UInt32")
                            .then(|| length.text.parse::<u32>().ok())
                            .flatten()
                            .map(|n| n.to_string())
                    })
                    .collect();
                let lengths = lengths?;
                argument.array_dimensions = (!lengths.is_empty()).then(|| lengths.join(","));
            }
            "Description" => argument.description = localized_text(child)?,
            _ => return None,
        }
    }
    argument.data_type = data_type?;
    Some(argument)
}

/// `LocalizedText` 要素。テキストが空なら `Some(None)`、未知の要素があれば `None`
fn localized_text(element: &XmlElement) -> Option<Option<LocalizedText>> {
    let mut text = LocalizedText::default();
    for child in &element.children {
        match child.name.as_str() {
            "Locale" => text.locale = Some(child.text.clone()).filter(|l| !l.is_empty()),
            "Text" => text.text = child.text.clone(),
            _ => return None,
        }
    }
    Some((!text.text.is_empty()).then_some(text))
}

/// 引数の一覧を値の XML にする。`data_type` は NodeId 文字列であること
pub fn arguments_value_xml(arguments: &[Argument]) -> String {
    let open = format!("<ListOfExtensionObject xmlns=\"{TYPES_NAMESPACE}\"");
    if arguments.is_empty() {
        return format!("{open}/>");
    }
    let items: String = arguments.iter().map(argument_xml).collect();
    format!("{open}>{items}</ListOfExtensionObject>")
}

fn argument_xml(argument: &Argument) -> String {
    let dimensions = match &argument.array_dimensions {
        Some(lengths) => {
            let lengths: String = lengths
                .split(',')
                .map(|length| format!("<UInt32>{}</UInt32>", length.trim()))
                .collect();
            format!("<ArrayDimensions>{lengths}</ArrayDimensions>")
        }
        None => "<ArrayDimensions/>".to_string(),
    };
    let description = match &argument.description {
        Some(text) => {
            let locale = text
                .locale
                .as_ref()
                .map(|locale| format!("<Locale>{}</Locale>", escape(locale)))
                .unwrap_or_default();
            format!(
                "<Description>{locale}<Text>{}</Text></Description>",
                escape(&text.text)
            )
        }
        None => "<Description/>".to_string(),
    };
    format!(
        "<ExtensionObject><TypeId><Identifier>{ARGUMENT_ENCODING_ID}</Identifier></TypeId><Body><Argument>\
         <Name>{}</Name><DataType><Identifier>{}</Identifier></DataType>\
         <ValueRank>{}</ValueRank>{dimensions}{description}\
         </Argument></Body></ExtensionObject>",
        escape(&argument.name),
        escape(&argument.data_type),
        argument.value_rank,
    )
}

/// 名前空間接頭辞を除いた要素名・子要素・テキストだけの簡単な要素木
#[derive(Debug, Default)]
struct XmlElement {
    name: String,
    children: Vec<XmlElement>,
    text: String,
}

impl XmlElement {
    /// 子要素が `name` の要素 1 つだけのとき、そのテキスト
    fn child_text(&self, name: &str) -> Option<String> {
        match self.children.as_slice() {
            [child] if child.name == name => Some(child.text.clone()),
            _ => None,
        }
    }
}

/// XML を要素木として読む。ルート要素が 1 つだけでなければ `None`
fn parse_element(raw: &str) -> Option<XmlElement> {
    let mut reader = Reader::from_str(raw.trim());
    let mut stack: Vec<XmlElement> = Vec::new();
    let mut root = None;
    loop {
        let event = reader.read_event().ok()?;
        let completed = match event {
            Event::Start(start) => {
                stack.push(XmlElement {
                    name: local_name(start.local_name().as_ref())?,
                    ..XmlElement::default()
                });
                None
            }
            Event::Empty(empty) => Some(XmlElement {
                name: local_name(empty.local_name().as_ref())?,
                ..XmlElement::default()
            }),
            Event::End(_) => {
                let mut element = stack.pop()?;
                element.text = element.text.trim().to_string();
                Some(element)
            }
            Event::Text(text) => {
                let text = text.unescape().ok()?;
                match stack.last_mut() {
                    Some(parent) => parent.text.push_str(&text),
                    None if text.trim().is_empty() => {}
                    None => return None,
                }
                None
            }
            Event::Eof => return root.filter(|_| stack.is_empty()),
            _ => None,
        };
        if let Some(element) = completed {
            match stack.last_mut() {
                Some(parent) => parent.children.push(element),
                None if root.is_none() => root = Some(element),
                None => return None,
            }
        }
    }
}

fn local_name(bytes: &[u8]) -> Option<String> {
    std::str::from_utf8(bytes).ok().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::LocalizedText;

    /// MachineVision の NodeSet と同じ書式（接頭辞 `uax:`、空要素は自己終了タグ）
    const PREFIXED: &str = r#"<uax:ListOfExtensionObject xmlns:uax="http://opcfoundation.org/UA/2008/02/Types.xsd">
        <uax:ExtensionObject>
          <uax:TypeId>
            <uax:Identifier>i=297</uax:Identifier>
          </uax:TypeId>
          <uax:Body>
            <uax:Argument>
              <uax:Name>InternalId</uax:Name>
              <uax:DataType>
                <uax:Identifier>ns=1;i=3008</uax:Identifier>
              </uax:DataType>
              <uax:ValueRank>-1</uax:ValueRank>
              <uax:ArrayDimensions />
              <uax:Description />
            </uax:Argument>
          </uax:Body>
        </uax:ExtensionObject>
        <uax:ExtensionObject>
          <uax:TypeId><uax:Identifier>i=297</uax:Identifier></uax:TypeId>
          <uax:Body>
            <uax:Argument>
              <uax:Name>Samples</uax:Name>
              <uax:DataType><uax:Identifier>i=11</uax:Identifier></uax:DataType>
              <uax:ValueRank>2</uax:ValueRank>
              <uax:ArrayDimensions><uax:UInt32>3</uax:UInt32><uax:UInt32>4</uax:UInt32></uax:ArrayDimensions>
              <uax:Description><uax:Locale>en</uax:Locale><uax:Text>Values &amp; more</uax:Text></uax:Description>
            </uax:Argument>
          </uax:Body>
        </uax:ExtensionObject>
      </uax:ListOfExtensionObject>"#;

    fn samples() -> Argument {
        Argument {
            name: "Samples".into(),
            data_type: "i=11".into(),
            value_rank: 2,
            array_dimensions: Some("3,4".into()),
            description: Some(LocalizedText {
                locale: Some("en".into()),
                text: "Values & more".into(),
            }),
        }
    }

    #[test]
    fn reads_arguments_with_any_prefix() {
        assert_eq!(
            arguments_from_value(PREFIXED),
            Some(vec![Argument::new("InternalId", "ns=1;i=3008"), samples()])
        );
    }

    #[test]
    fn reads_optional_parts_as_absent() {
        // ValueRank・ArrayDimensions・Description・TypeId は省略できる。空の一覧も読める
        let raw = r#"<ListOfExtensionObject xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd">
          <ExtensionObject><Body><Argument>
            <Name>Mode</Name><DataType><Identifier>i=6</Identifier></DataType>
            <Description><Text></Text></Description>
          </Argument></Body></ExtensionObject></ListOfExtensionObject>"#;
        assert_eq!(
            arguments_from_value(raw),
            Some(vec![Argument::new("Mode", "i=6")])
        );
        assert_eq!(
            arguments_from_value("<ListOfExtensionObject/>"),
            Some(vec![])
        );
        assert_eq!(arguments_from_value(""), Some(vec![]));
    }

    #[test]
    fn does_not_read_other_contents() {
        for raw in [
            // 単一の ExtensionObject（配列でない）
            "<ExtensionObject><Body><Argument><Name>A</Name></Argument></Body></ExtensionObject>",
            // Argument 以外の構造体
            "<ListOfExtensionObject><ExtensionObject><Body><EnumValueType/></Body></ExtensionObject></ListOfExtensionObject>",
            // 未知の要素
            "<ListOfExtensionObject><ExtensionObject><Body><Argument><Name>A</Name><DataType><Identifier>i=1</Identifier></DataType><Extra/></Argument></Body></ExtensionObject></ListOfExtensionObject>",
            // DataType がない・数値でない ValueRank・UInt32 でない次元
            "<ListOfExtensionObject><ExtensionObject><Body><Argument><Name>A</Name></Argument></Body></ExtensionObject></ListOfExtensionObject>",
            "<ListOfExtensionObject><ExtensionObject><Body><Argument><Name>A</Name><DataType><Identifier>i=1</Identifier></DataType><ValueRank>x</ValueRank></Argument></Body></ExtensionObject></ListOfExtensionObject>",
            "<ListOfExtensionObject><ExtensionObject><Body><Argument><Name>A</Name><DataType><Identifier>i=1</Identifier></DataType><ArrayDimensions><UInt32>-1</UInt32></ArrayDimensions></Argument></Body></ExtensionObject></ListOfExtensionObject>",
            // 壊れた XML・後ろに続く内容
            "<ListOfExtensionObject><ExtensionObject>",
            "<ListOfExtensionObject/><ListOfExtensionObject/>",
            "plain text",
        ] {
            assert_eq!(arguments_from_value(raw), None, "{raw}");
        }
    }

    #[test]
    fn writes_arguments_in_the_types_namespace() {
        let xml = arguments_value_xml(&[Argument::new("A<B", "i=6"), samples()]);
        assert_eq!(
            xml,
            concat!(
                r#"<ListOfExtensionObject xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd">"#,
                "<ExtensionObject><TypeId><Identifier>i=297</Identifier></TypeId><Body><Argument>",
                "<Name>A&lt;B</Name><DataType><Identifier>i=6</Identifier></DataType>",
                "<ValueRank>-1</ValueRank><ArrayDimensions/><Description/>",
                "</Argument></Body></ExtensionObject>",
                "<ExtensionObject><TypeId><Identifier>i=297</Identifier></TypeId><Body><Argument>",
                "<Name>Samples</Name><DataType><Identifier>i=11</Identifier></DataType>",
                "<ValueRank>2</ValueRank><ArrayDimensions><UInt32>3</UInt32><UInt32>4</UInt32></ArrayDimensions>",
                "<Description><Locale>en</Locale><Text>Values &amp; more</Text></Description>",
                "</Argument></Body></ExtensionObject>",
                "</ListOfExtensionObject>"
            )
        );
    }

    #[test]
    fn written_arguments_read_back() {
        let arguments = vec![Argument::new("A", "ns=1;s=Point"), samples()];
        assert_eq!(
            arguments_from_value(&arguments_value_xml(&arguments)),
            Some(arguments)
        );
        assert_eq!(
            arguments_value_xml(&[]),
            r#"<ListOfExtensionObject xmlns="http://opcfoundation.org/UA/2008/02/Types.xsd"/>"#
        );
    }
}
