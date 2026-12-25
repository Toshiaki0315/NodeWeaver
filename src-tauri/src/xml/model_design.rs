//! UA-ModelCompiler の入力形式（ModelDesign XML）の読み書き

use std::collections::HashMap;
use std::rc::Rc;

use quick_xml::escape::escape;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::domain::model_design::{
    DesignClass, DesignField, DesignName, DesignNode, DesignReference, ModelDesign, UA_NAMESPACE,
};
use crate::xml::{validate_non_empty_xml, XmlError};

/// ModelDesign の要素の名前空間
const DESIGN_NAMESPACE: &str = "http://opcfoundation.org/UA/ModelDesign.xsd";

/// 接頭辞（既定の名前空間は空文字）から名前空間 URI への対応
type Scope = Rc<HashMap<String, String>>;

/// 名前空間接頭辞を除いた要素名・属性・子要素・テキストの要素木
struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Element>,
    text: String,
    scope: Scope,
}

impl Element {
    fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    fn required(&self, name: &str) -> Result<&str, XmlError> {
        self.attribute(name)
            .ok_or_else(|| XmlError::MissingAttribute {
                element: self.name.clone(),
                attribute: name.into(),
            })
    }

    fn flag(&self, name: &str) -> bool {
        matches!(self.attribute(name).map(str::trim), Some("true" | "1"))
    }

    fn text_attribute(&self, name: &str) -> Option<String> {
        self.attribute(name).map(str::to_string)
    }

    fn number<T: std::str::FromStr>(&self, name: &str) -> Result<Option<T>, XmlError> {
        self.attribute(name)
            .map(|value| {
                value
                    .trim()
                    .parse()
                    .map_err(|_| XmlError::InvalidAttribute {
                        element: self.name.clone(),
                        attribute: name.into(),
                        value: value.into(),
                    })
            })
            .transpose()
    }

    fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|child| child.name == name)
    }

    fn child_text(&self, name: &str) -> Option<String> {
        self.child(name).map(|child| child.text.clone())
    }

    /// `name` の子要素の、さらに子要素
    fn grandchildren<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a Element> + 'a {
        self.child(name)
            .into_iter()
            .flat_map(|child| child.children.iter())
    }

    /// QName の値を名前空間付きの名前にする。接頭辞の無い名前は既定の名前空間
    /// （ModelDesign 自身の名前空間ならモデルの名前空間）、宣言の無い接頭辞や
    /// 名前として読めない値は名前空間なしのまま残す
    fn qname(&self, value: &str, target: &str) -> DesignName {
        let value = value.trim();
        match value.split_once(':') {
            Some((prefix, local)) => match self.scope.get(prefix) {
                Some(uri) => DesignName::new(uri.clone(), local),
                None => DesignName::new("", value),
            },
            None if is_plain_name(value) => {
                let namespace = self
                    .scope
                    .get("")
                    .filter(|uri| uri.as_str() != DESIGN_NAMESPACE)
                    .map_or(target, String::as_str);
                DesignName::new(namespace, value)
            }
            None => DesignName::new("", value),
        }
    }

    fn qname_attribute(&self, name: &str, target: &str) -> Option<DesignName> {
        self.attribute(name).map(|value| self.qname(value, target))
    }
}

fn is_plain_name(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

fn malformed(err: impl std::fmt::Display) -> XmlError {
    XmlError::Malformed(err.to_string())
}

fn start_element(start: &BytesStart, scope: &Scope) -> Result<Element, XmlError> {
    let mut attributes = Vec::new();
    let mut declared = Vec::new();
    for attribute in start.attributes() {
        let attribute = attribute.map_err(malformed)?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(malformed)?
            .to_string();
        let value = attribute.unescape_value().map_err(malformed)?.into_owned();
        if key == "xmlns" {
            declared.push((String::new(), value));
        } else if let Some(prefix) = key.strip_prefix("xmlns:") {
            declared.push((prefix.to_string(), value));
        } else {
            attributes.push((key, value));
        }
    }
    let scope = if declared.is_empty() {
        Rc::clone(scope)
    } else {
        let mut map = (**scope).clone();
        map.extend(declared);
        Rc::new(map)
    };
    let name = std::str::from_utf8(start.local_name().as_ref())
        .map_err(malformed)?
        .to_string();
    Ok(Element {
        name,
        attributes,
        children: Vec::new(),
        text: String::new(),
        scope,
    })
}

fn parse(xml: &str) -> Result<Element, XmlError> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<Element> = Vec::new();
    let root_scope: Scope = Rc::default();
    loop {
        let event = reader.read_event().map_err(malformed)?;
        let completed = match event {
            Event::Start(start) => {
                let scope = stack.last().map_or(&root_scope, |parent| &parent.scope);
                let element = start_element(&start, scope)?;
                stack.push(element);
                None
            }
            Event::Empty(empty) => {
                let scope = stack.last().map_or(&root_scope, |parent| &parent.scope);
                Some(start_element(&empty, scope)?)
            }
            Event::End(_) => stack.pop().map(|mut element| {
                element.text = element.text.trim().to_string();
                element
            }),
            Event::Text(text) => {
                if let Some(parent) = stack.last_mut() {
                    parent.text.push_str(&text.unescape().map_err(malformed)?);
                }
                None
            }
            Event::CData(data) => {
                if let Some(parent) = stack.last_mut() {
                    parent
                        .text
                        .push_str(&String::from_utf8_lossy(&data.into_inner()));
                }
                None
            }
            Event::Eof => return Err(malformed("no root element")),
            _ => None,
        };
        if let Some(element) = completed {
            match stack.last_mut() {
                Some(parent) => parent.children.push(element),
                None => return Ok(element),
            }
        }
    }
}

/// ModelDesign XML を読む
pub fn read_model_design(xml: &str) -> Result<ModelDesign, XmlError> {
    validate_non_empty_xml(xml)?;
    let root = parse(xml)?;
    if root.name != "ModelDesign" {
        return Err(XmlError::NotModelDesign(root.name));
    }
    let target = root.required("TargetNamespace")?.trim().to_string();
    let mut namespaces: Vec<String> = Vec::new();
    for namespace in root.grandchildren("Namespaces") {
        let uri = namespace.text.clone();
        if uri != target && uri != UA_NAMESPACE && !namespaces.contains(&uri) {
            namespaces.push(uri);
        }
    }
    let nodes = read_nodes(root.children.iter(), &target)?;
    Ok(ModelDesign {
        target_version: root.text_attribute("TargetVersion"),
        target_publication_date: root.text_attribute("TargetPublicationDate"),
        target_namespace: target,
        namespaces,
        nodes,
    })
}

fn read_nodes<'a>(
    elements: impl Iterator<Item = &'a Element>,
    target: &str,
) -> Result<Vec<DesignNode>, XmlError> {
    elements
        .filter_map(|element| {
            DesignClass::from_element_name(&element.name)
                .map(|class| read_node(element, class, target))
        })
        .collect()
}

fn read_node(element: &Element, class: DesignClass, target: &str) -> Result<DesignNode, XmlError> {
    let symbolic = element.required("SymbolicName")?.trim();
    let symbolic = symbolic.rsplit(':').next().unwrap_or(symbolic);
    let mut node = DesignNode::new(class, symbolic);
    node.browse_name = element.text_attribute("BrowseName");
    node.display_name = element.child_text("DisplayName");
    node.description = element.child_text("Description");
    node.numeric_id = element.number("NumericId")?;
    node.is_abstract = element.flag("IsAbstract");
    node.base_type = element.qname_attribute("BaseType", target);
    node.type_definition = element.qname_attribute("TypeDefinition", target);
    node.modelling_rule = element.text_attribute("ModellingRule");
    node.reference_type = element.qname_attribute("ReferenceType", target);
    node.data_type = element.qname_attribute("DataType", target);
    node.value_rank = element.text_attribute("ValueRank");
    node.array_dimensions = element.text_attribute("ArrayDimensions");
    node.access_level = element.text_attribute("AccessLevel");
    node.historizing = element.flag("Historizing");
    node.symmetric = element.flag("Symmetric");
    node.inverse_name = element.child_text("InverseName");
    node.is_option_set = element.flag("IsOptionSet");
    node.fields = read_fields(element, "Fields", target)?;
    node.input_arguments = read_fields(element, "InputArguments", target)?;
    node.output_arguments = read_fields(element, "OutputArguments", target)?;
    node.references = element
        .grandchildren("References")
        .map(|reference| read_reference(reference, target))
        .collect::<Result<_, _>>()?;
    node.children = read_nodes(element.grandchildren("Children"), target)?;
    Ok(node)
}

fn read_fields(element: &Element, list: &str, target: &str) -> Result<Vec<DesignField>, XmlError> {
    element
        .grandchildren(list)
        .map(|field| {
            let mut read = DesignField::new(field.required("Name")?);
            read.data_type = field.qname_attribute("DataType", target);
            read.value_rank = field.text_attribute("ValueRank");
            read.identifier = field.number("Identifier")?;
            read.is_optional = field.flag("IsOptional");
            read.description = field.child_text("Description");
            Ok(read)
        })
        .collect()
}

fn read_reference(element: &Element, target: &str) -> Result<DesignReference, XmlError> {
    let part = |name: &str| {
        element
            .child(name)
            .map(|child| child.qname(&child.text, target))
            .ok_or_else(|| XmlError::MissingAttribute {
                element: element.name.clone(),
                attribute: name.into(),
            })
    };
    Ok(DesignReference {
        reference_type: part("ReferenceType")?,
        target: part("TargetId")?,
        is_inverse: element.flag("IsInverse"),
    })
}

/// ModelDesign XML を書く。モデルの名前空間を既定の名前空間、OPC UA を `ua`、
/// ほかの名前空間を `ns1`, `ns2`, … とする
pub fn write_model_design(design: &ModelDesign) -> String {
    let mut others = design.namespaces.clone();
    for node in &design.nodes {
        used_namespaces(node, &mut others);
    }
    others.retain(|uri| !uri.is_empty() && *uri != design.target_namespace && uri != UA_NAMESPACE);
    let writer = DesignXmlWriter {
        target: &design.target_namespace,
        others: &others,
    };
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<opc:ModelDesign");
    let mut root = vec![
        ("xmlns:opc".to_string(), DESIGN_NAMESPACE.to_string()),
        ("xmlns:ua".to_string(), UA_NAMESPACE.to_string()),
        ("xmlns".to_string(), design.target_namespace.clone()),
    ];
    for (index, uri) in others.iter().enumerate() {
        root.push((format!("xmlns:ns{}", index + 1), uri.clone()));
    }
    root.push(("TargetNamespace".into(), design.target_namespace.clone()));
    if let Some(version) = &design.target_version {
        root.push(("TargetVersion".into(), version.clone()));
    }
    if let Some(date) = &design.target_publication_date {
        root.push(("TargetPublicationDate".into(), date.clone()));
    }
    for (key, value) in &root {
        out.push_str(&format!(" {key}=\"{}\"", escape(value.as_str())));
    }
    out.push_str(">\n  <opc:Namespaces>\n");
    let mut names: Vec<String> = Vec::new();
    for uri in std::iter::once(&design.target_namespace).chain(&others) {
        let mut name = namespace_name(uri);
        if names.contains(&name) {
            name = format!("{name}{}", names.len() + 1);
        }
        out.push_str(&format!(
            "    <opc:Namespace Name=\"{0}\" Prefix=\"{0}\" XmlPrefix=\"{0}\">{1}</opc:Namespace>\n",
            escape(name.as_str()),
            escape(uri.as_str())
        ));
        names.push(name);
    }
    out.push_str(&format!(
        "    <opc:Namespace Name=\"OpcUa\" Prefix=\"Opc.Ua\" XmlNamespace=\"http://opcfoundation.org/UA/2008/02/Types.xsd\" XmlPrefix=\"OpcUa\">{UA_NAMESPACE}</opc:Namespace>\n"
    ));
    out.push_str("  </opc:Namespaces>\n");
    for node in &design.nodes {
        writer.node(&mut out, node, 1);
    }
    out.push_str("</opc:ModelDesign>\n");
    super::without_forbidden_chars(out)
}

fn used_namespaces(node: &DesignNode, found: &mut Vec<String>) {
    let mut add = |name: &Option<DesignName>| {
        if let Some(name) = name {
            if !found.contains(&name.namespace) {
                found.push(name.namespace.clone());
            }
        }
    };
    for name in [
        &node.base_type,
        &node.type_definition,
        &node.reference_type,
        &node.data_type,
    ] {
        add(name);
    }
    for field in node
        .fields
        .iter()
        .chain(&node.input_arguments)
        .chain(&node.output_arguments)
    {
        add(&field.data_type);
    }
    for reference in &node.references {
        add(&Some(reference.reference_type.clone()));
        add(&Some(reference.target.clone()));
    }
    for child in &node.children {
        used_namespaces(child, found);
    }
}

/// 名前空間 URI の最後の区切りの英数字（`Namespace` 要素の Name）
fn namespace_name(uri: &str) -> String {
    let name: String = uri
        .split(['/', ':', '#'])
        .rev()
        .find(|part| part.chars().any(char::is_alphanumeric))
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    match name.chars().next() {
        Some(first) if first.is_ascii_alphabetic() => name,
        _ => format!("Model{name}"),
    }
}

struct DesignXmlWriter<'a> {
    target: &'a str,
    others: &'a [String],
}

impl DesignXmlWriter<'_> {
    fn qname(&self, name: &DesignName) -> String {
        if name.namespace == self.target {
            name.name.clone()
        } else if name.namespace == UA_NAMESPACE {
            format!("ua:{}", name.name)
        } else if let Some(index) = self.others.iter().position(|uri| *uri == name.namespace) {
            format!("ns{}:{}", index + 1, name.name)
        } else {
            name.name.clone()
        }
    }

    fn node(&self, out: &mut String, node: &DesignNode, depth: usize) {
        let indent = "  ".repeat(depth);
        let mut attributes: Vec<(&str, String)> =
            vec![("SymbolicName", node.symbolic_name.clone())];
        let names = [
            ("BaseType", &node.base_type),
            ("TypeDefinition", &node.type_definition),
            ("ReferenceType", &node.reference_type),
            ("DataType", &node.data_type),
        ];
        for (key, value) in names {
            if let Some(value) = value {
                attributes.push((key, self.qname(value)));
            }
        }
        let texts = [
            ("BrowseName", &node.browse_name),
            ("ModellingRule", &node.modelling_rule),
            ("ValueRank", &node.value_rank),
            ("ArrayDimensions", &node.array_dimensions),
            ("AccessLevel", &node.access_level),
        ];
        for (key, value) in texts {
            if let Some(value) = value {
                attributes.push((key, value.clone()));
            }
        }
        if let Some(id) = node.numeric_id {
            attributes.push(("NumericId", id.to_string()));
        }
        let flags = [
            ("IsAbstract", node.is_abstract),
            ("Historizing", node.historizing),
            ("Symmetric", node.symmetric),
            ("IsOptionSet", node.is_option_set),
        ];
        for (key, value) in flags {
            if value {
                attributes.push((key, "true".into()));
            }
        }
        let mut body = String::new();
        let inner = "  ".repeat(depth + 1);
        text_element(&mut body, &inner, "DisplayName", &node.display_name);
        text_element(&mut body, &inner, "Description", &node.description);
        if !node.children.is_empty() {
            body.push_str(&format!("{inner}<opc:Children>\n"));
            for child in &node.children {
                self.node(&mut body, child, depth + 2);
            }
            body.push_str(&format!("{inner}</opc:Children>\n"));
        }
        if !node.references.is_empty() {
            let deeper = "  ".repeat(depth + 2);
            let deepest = "  ".repeat(depth + 3);
            body.push_str(&format!("{inner}<opc:References>\n"));
            for reference in &node.references {
                let inverse = if reference.is_inverse {
                    " IsInverse=\"true\""
                } else {
                    ""
                };
                body.push_str(&format!(
                    "{deeper}<opc:Reference{inverse}>\n{deepest}<opc:ReferenceType>{}</opc:ReferenceType>\n{deepest}<opc:TargetId>{}</opc:TargetId>\n{deeper}</opc:Reference>\n",
                    escape(self.qname(&reference.reference_type).as_str()),
                    escape(self.qname(&reference.target).as_str()),
                ));
            }
            body.push_str(&format!("{inner}</opc:References>\n"));
        }
        text_element(&mut body, &inner, "InverseName", &node.inverse_name);
        self.fields(&mut body, depth + 1, "Fields", "Field", &node.fields);
        self.fields(
            &mut body,
            depth + 1,
            "InputArguments",
            "Argument",
            &node.input_arguments,
        );
        self.fields(
            &mut body,
            depth + 1,
            "OutputArguments",
            "Argument",
            &node.output_arguments,
        );
        open_tag(out, &indent, node.class.element_name(), &attributes, &body);
    }

    fn fields(
        &self,
        out: &mut String,
        depth: usize,
        list: &str,
        item: &str,
        fields: &[DesignField],
    ) {
        if fields.is_empty() {
            return;
        }
        let indent = "  ".repeat(depth);
        let inner = "  ".repeat(depth + 1);
        out.push_str(&format!("{indent}<opc:{list}>\n"));
        for field in fields {
            let mut attributes: Vec<(&str, String)> = vec![("Name", field.name.clone())];
            if let Some(data_type) = &field.data_type {
                attributes.push(("DataType", self.qname(data_type)));
            }
            if let Some(value_rank) = &field.value_rank {
                attributes.push(("ValueRank", value_rank.clone()));
            }
            if let Some(identifier) = field.identifier {
                attributes.push(("Identifier", identifier.to_string()));
            }
            if field.is_optional {
                attributes.push(("IsOptional", "true".into()));
            }
            let mut body = String::new();
            text_element(
                &mut body,
                &"  ".repeat(depth + 2),
                "Description",
                &field.description,
            );
            open_tag(out, &inner, item, &attributes, &body);
        }
        out.push_str(&format!("{indent}</opc:{list}>\n"));
    }
}

fn text_element(out: &mut String, indent: &str, name: &str, text: &Option<String>) {
    if let Some(text) = text {
        out.push_str(&format!(
            "{indent}<opc:{name}>{}</opc:{name}>\n",
            escape(text.as_str())
        ));
    }
}

/// 属性付きの要素を書く。中身が無ければ空要素にする
fn open_tag(out: &mut String, indent: &str, name: &str, attributes: &[(&str, String)], body: &str) {
    out.push_str(&format!("{indent}<opc:{name}"));
    for (key, value) in attributes {
        out.push_str(&format!(" {key}=\"{}\"", escape(value.as_str())));
    }
    if body.is_empty() {
        out.push_str(" />\n");
    } else {
        out.push_str(&format!(">\n{body}{indent}</opc:{name}>\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model_design::{DesignClass, DesignField, DesignNode, DesignReference};

    const BOILER: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<opc:ModelDesign xmlns:opc="http://opcfoundation.org/UA/ModelDesign.xsd"
    xmlns:ua="http://opcfoundation.org/UA/" xmlns:tns="urn:boiler" xmlns:o="urn:other"
    TargetNamespace="urn:boiler" TargetVersion="1.2" TargetPublicationDate="2026-01-02T00:00:00Z">
  <opc:Namespaces>
    <opc:Namespace Name="Boiler" Prefix="Boiler">urn:boiler</opc:Namespace>
    <opc:Namespace Name="Other">urn:other</opc:Namespace>
    <opc:Namespace Name="OpcUa">http://opcfoundation.org/UA/</opc:Namespace>
  </opc:Namespaces>
  <!-- a comment -->
  <opc:ObjectType SymbolicName="tns:BoilerType" BaseType="ua:BaseObjectType" IsAbstract="true" NumericId="1000">
    <opc:Description>A &amp; boiler</opc:Description>
    <opc:Children>
      <opc:Variable SymbolicName="tns:Level" DataType="ua:Double" ValueRank="Array" ArrayDimensions="3"
          AccessLevel="ReadWrite" Historizing="true" ModellingRule="Mandatory" TypeDefinition="ua:AnalogItemType"
          BrowseName="Level 1">
        <opc:DisplayName>Water level</opc:DisplayName>
      </opc:Variable>
      <opc:Method SymbolicName="tns:Start" ModellingRule="Optional">
        <opc:InputArguments>
          <opc:Argument Name="Speed" DataType="ua:Int32" ValueRank="Scalar">
            <opc:Description>rpm</opc:Description>
          </opc:Argument>
        </opc:InputArguments>
        <opc:OutputArguments>
          <opc:Argument Name="Ok" DataType="ua:Boolean" />
        </opc:OutputArguments>
      </opc:Method>
    </opc:Children>
    <opc:References>
      <opc:Reference IsInverse="true">
        <opc:ReferenceType>ua:Organizes</opc:ReferenceType>
        <opc:TargetId>o:Folder</opc:TargetId>
      </opc:Reference>
    </opc:References>
  </opc:ObjectType>
  <opc:DataType SymbolicName="tns:Mode" BaseType="ua:Enumeration" IsOptionSet="false">
    <opc:Fields>
      <opc:Field Name="Off" Identifier="0" />
      <opc:Field Name="On" Identifier="1" IsOptional="true" />
    </opc:Fields>
  </opc:DataType>
  <opc:ReferenceType SymbolicName="tns:Feeds" BaseType="ua:NonHierarchicalReferences" Symmetric="false">
    <opc:InverseName>FedBy</opc:InverseName>
  </opc:ReferenceType>
</opc:ModelDesign>"#;

    fn boiler() -> ModelDesign {
        let mut level = DesignNode::new(DesignClass::Variable, "Level");
        level.data_type = Some(DesignName::new(UA_NAMESPACE, "Double"));
        level.value_rank = Some("Array".into());
        level.array_dimensions = Some("3".into());
        level.access_level = Some("ReadWrite".into());
        level.historizing = true;
        level.modelling_rule = Some("Mandatory".into());
        level.type_definition = Some(DesignName::new(UA_NAMESPACE, "AnalogItemType"));
        level.browse_name = Some("Level 1".into());
        level.display_name = Some("Water level".into());
        let mut start = DesignNode::new(DesignClass::Method, "Start");
        start.modelling_rule = Some("Optional".into());
        let mut speed = DesignField::new("Speed");
        speed.data_type = Some(DesignName::new(UA_NAMESPACE, "Int32"));
        speed.value_rank = Some("Scalar".into());
        speed.description = Some("rpm".into());
        start.input_arguments = vec![speed];
        let mut ok = DesignField::new("Ok");
        ok.data_type = Some(DesignName::new(UA_NAMESPACE, "Boolean"));
        start.output_arguments = vec![ok];
        let mut boiler = DesignNode::new(DesignClass::ObjectType, "BoilerType");
        boiler.base_type = Some(DesignName::new(UA_NAMESPACE, "BaseObjectType"));
        boiler.is_abstract = true;
        boiler.numeric_id = Some(1000);
        boiler.description = Some("A & boiler".into());
        boiler.children = vec![level, start];
        boiler.references = vec![DesignReference {
            reference_type: DesignName::new(UA_NAMESPACE, "Organizes"),
            target: DesignName::new("urn:other", "Folder"),
            is_inverse: true,
        }];
        let mut mode = DesignNode::new(DesignClass::DataType, "Mode");
        mode.base_type = Some(DesignName::new(UA_NAMESPACE, "Enumeration"));
        let mut off = DesignField::new("Off");
        off.identifier = Some(0);
        let mut on = DesignField::new("On");
        on.identifier = Some(1);
        on.is_optional = true;
        mode.fields = vec![off, on];
        let mut feeds = DesignNode::new(DesignClass::ReferenceType, "Feeds");
        feeds.base_type = Some(DesignName::new(UA_NAMESPACE, "NonHierarchicalReferences"));
        feeds.inverse_name = Some("FedBy".into());
        ModelDesign {
            target_namespace: "urn:boiler".into(),
            target_version: Some("1.2".into()),
            target_publication_date: Some("2026-01-02T00:00:00Z".into()),
            namespaces: vec!["urn:other".into()],
            nodes: vec![boiler, mode, feeds],
        }
    }

    #[test]
    fn reads_a_model_design_document() {
        assert_eq!(read_model_design(BOILER), Ok(boiler()));
    }

    #[test]
    fn writes_a_document_that_reads_back_the_same() {
        let written = write_model_design(&boiler());
        assert!(written.starts_with("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<opc:ModelDesign"));
        assert!(written.contains(r#"xmlns:opc="http://opcfoundation.org/UA/ModelDesign.xsd""#));
        assert!(written
            .contains(r#"<opc:ObjectType SymbolicName="BoilerType" BaseType="ua:BaseObjectType""#));
        assert!(written.contains("<opc:TargetId>ns1:Folder</opc:TargetId>"));
        assert!(written.contains("A &amp; boiler"));
        assert_eq!(read_model_design(&written), Ok(boiler()));
    }

    #[test]
    fn names_without_a_namespace_or_prefix_are_kept() {
        let mut design = boiler();
        design.nodes[0].base_type = Some(DesignName::new("", "ns=3;i=5"));
        let written = write_model_design(&design);
        assert!(written.contains(r#"BaseType="ns=3;i=5""#));
        assert_eq!(read_model_design(&written), Ok(design));
        // 接頭辞なしの QName は既定の名前空間、宣言の無い接頭辞は名前空間なし
        let xml = r#"<ModelDesign xmlns="http://opcfoundation.org/UA/ModelDesign.xsd" TargetNamespace="urn:t">
            <ObjectType SymbolicName="A" BaseType="B"><Children><Object SymbolicName="x:C" TypeDefinition="zz:D"/></Children></ObjectType>
            </ModelDesign>"#;
        let read = read_model_design(xml).unwrap();
        assert_eq!(read.nodes[0].base_type, Some(DesignName::new("urn:t", "B")));
        assert_eq!(read.nodes[0].children[0].symbolic_name, "C");
        assert_eq!(
            read.nodes[0].children[0].type_definition,
            Some(DesignName::new("", "zz:D"))
        );
        assert!(read.namespaces.is_empty());
    }

    #[test]
    fn rejects_other_documents_and_bad_values() {
        assert_eq!(read_model_design("  "), Err(XmlError::EmptyContent));
        assert_eq!(
            read_model_design("<UANodeSet/>"),
            Err(XmlError::NotModelDesign("UANodeSet".into()))
        );
        assert!(matches!(
            read_model_design("<opc:ModelDesign"),
            Err(XmlError::Malformed(_))
        ));
        assert_eq!(
            read_model_design("<ModelDesign/>"),
            Err(XmlError::MissingAttribute {
                element: "ModelDesign".into(),
                attribute: "TargetNamespace".into()
            })
        );
        let bad = r#"<ModelDesign TargetNamespace="urn:t"><Object SymbolicName="A" NumericId="x"/></ModelDesign>"#;
        assert_eq!(
            read_model_design(bad),
            Err(XmlError::InvalidAttribute {
                element: "Object".into(),
                attribute: "NumericId".into(),
                value: "x".into()
            })
        );
        let bad = r#"<ModelDesign TargetNamespace="urn:t"><DataType SymbolicName="A"><Fields><Field Name="a" Identifier="q"/></Fields></DataType></ModelDesign>"#;
        assert!(matches!(
            read_model_design(bad),
            Err(XmlError::InvalidAttribute { .. })
        ));
        let bad = r#"<ModelDesign TargetNamespace="urn:t"><Object NumericId="1"/></ModelDesign>"#;
        assert!(matches!(
            read_model_design(bad),
            Err(XmlError::MissingAttribute { .. })
        ));
        let bad = r#"<ModelDesign TargetNamespace="urn:t"><Object SymbolicName="A"><References><Reference><TargetId>ua:X</TargetId></Reference></References></Object></ModelDesign>"#;
        assert!(matches!(
            read_model_design(bad),
            Err(XmlError::MissingAttribute { .. })
        ));
        let bad = r#"<ModelDesign TargetNamespace="urn:t"><DataType SymbolicName="A"><Fields><Field/></Fields></DataType></ModelDesign>"#;
        assert!(matches!(
            read_model_design(bad),
            Err(XmlError::MissingAttribute { .. })
        ));
        // 知らない要素は読み飛ばす
        let ok = r#"<ModelDesign TargetNamespace="urn:t"><Dictionary/><Object SymbolicName="A" IsAbstract="1"><Category>x</Category></Object></ModelDesign>"#;
        let read = read_model_design(ok).unwrap();
        assert_eq!(read.nodes.len(), 1);
        assert!(read.nodes[0].is_abstract);
    }
}
