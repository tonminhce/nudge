use std::collections::HashMap;

use quick_xml::events::BytesStart;
use quick_xml::events::Event;
use quick_xml::Reader;

#[derive(Debug)]
pub struct RenderedNode {
    pub tag: String,
    pub role: Option<String>,
    pub parent_role: Option<String>,
    pub ancestor_classes: Vec<String>,
    pub attributes: HashMap<String, String>,
}

impl RenderedNode {
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }

    pub fn has_class(&self, name: &str) -> bool {
        self.attribute("class")
            .is_some_and(|classes| classes.split_whitespace().any(|class| class == name))
    }

    pub fn has_ancestor_class(&self, name: &str) -> bool {
        self.ancestor_classes
            .iter()
            .any(|classes| classes.split_whitespace().any(|class| class == name))
    }
}

const VOID_ELEMENTS: [&str; 6] = ["br", "hr", "img", "input", "link", "meta"];

pub fn rendered_nodes(html: &str) -> Vec<RenderedNode> {
    let normalized_html = self_closing_void_elements(&html.replace("<!>", ""));
    let mut reader = Reader::from_str(&normalized_html);
    reader.config_mut().trim_text(true);
    let mut stack = Vec::<(String, Option<String>, Option<String>)>::new();
    let mut nodes = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => {
                let node = rendered_node(&start, nearest_role(&stack), ancestor_classes(&stack));
                stack.push((
                    node.tag.clone(),
                    node.role.clone(),
                    node.attribute("class").map(str::to_owned),
                ));
                nodes.push(node);
            }
            Ok(Event::Empty(start)) => {
                nodes.push(rendered_node(
                    &start,
                    nearest_role(&stack),
                    ancestor_classes(&stack),
                ));
            }
            Ok(Event::End(_)) => {
                stack.pop();
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => panic!("rendered view must be valid HTML XML: {error}"),
        }
    }
    nodes
}

fn nearest_role(stack: &[(String, Option<String>, Option<String>)]) -> Option<String> {
    stack.iter().rev().find_map(|(_, role, _)| role.clone())
}

fn ancestor_classes(stack: &[(String, Option<String>, Option<String>)]) -> Vec<String> {
    stack
        .iter()
        .filter_map(|(_, _, class)| class.clone())
        .collect()
}

fn rendered_node(
    element: &BytesStart<'_>,
    parent_role: Option<String>,
    ancestor_classes: Vec<String>,
) -> RenderedNode {
    let attributes = element
        .attributes()
        .filter_map(Result::ok)
        .filter_map(|attribute| {
            let key = String::from_utf8(attribute.key.as_ref().to_vec()).ok()?;
            let value = String::from_utf8(attribute.value.to_vec()).ok()?;
            Some((key, value))
        })
        .collect::<HashMap<_, _>>();
    RenderedNode {
        tag: String::from_utf8(element.name().as_ref().to_vec()).unwrap(),
        role: attributes.get("role").cloned(),
        parent_role,
        ancestor_classes,
        attributes,
    }
}

fn self_closing_void_elements(html: &str) -> String {
    let chars = html.chars().collect::<Vec<char>>();
    let mut out = String::with_capacity(html.len());
    let mut index = 0;
    while index < chars.len() {
        if chars[index] != '<' {
            out.push(chars[index]);
            index += 1;
            continue;
        }
        if chars.get(index + 1) == Some(&'!') {
            let end = chars[index..]
                .iter()
                .position(|character| *character == '>')
                .map(|offset| index + offset)
                .unwrap_or(chars.len());
            out.extend(&chars[index..=end.min(chars.len() - 1)]);
            index = end + 1;
            continue;
        }
        let mut name_end = index + 1;
        while name_end < chars.len()
            && (chars[name_end].is_ascii_alphanumeric() || chars[name_end] == '-')
        {
            name_end += 1;
        }
        let name = chars[index + 1..name_end]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        let mut cursor = name_end;
        let mut quote: Option<char> = None;
        while cursor < chars.len() {
            let character = chars[cursor];
            match quote {
                Some(open) if character == open => quote = None,
                Some(_) => {}
                None if character == '"' || character == '\'' => quote = Some(character),
                None if character == '>' => break,
                None => {}
            }
            cursor += 1;
        }
        if cursor >= chars.len() {
            out.extend(&chars[index..]);
            break;
        }
        out.extend(&chars[index..cursor]);
        if VOID_ELEMENTS.contains(&name.as_str()) && chars[cursor - 1] != '/' {
            out.push('/');
        }
        out.push('>');
        index = cursor + 1;
    }
    out
}
