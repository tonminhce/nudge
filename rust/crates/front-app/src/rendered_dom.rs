use std::collections::HashMap;

use quick_xml::events::BytesStart;
use quick_xml::events::Event;
use quick_xml::Reader;

#[derive(Debug)]
pub struct RenderedNode {
    pub tag: String,
    pub role: Option<String>,
    pub parent_role: Option<String>,
    pub parent_classes: Vec<String>,
    pub ancestor_roles: Vec<String>,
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

    pub fn parent_has_class(&self, name: &str) -> bool {
        self.parent_classes.iter().any(|class| class == name)
    }

    pub fn has_ancestor_role(&self, name: &str) -> bool {
        self.ancestor_roles.iter().any(|role| role == name)
    }
}

const VOID_ELEMENTS: [&str; 6] = ["br", "hr", "img", "input", "link", "meta"];

pub fn rendered_nodes(html: &str) -> Vec<RenderedNode> {
    let normalized_html = self_closing_void_elements(&html.replace("<!>", ""));
    let mut reader = Reader::from_str(&normalized_html);
    reader.config_mut().trim_text(true);
    let mut stack = Vec::<(Option<String>, Vec<String>)>::new();
    let mut nodes = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => {
                let node = rendered_node(&start, &stack);
                stack.push((node.role.clone(), node_classes(&node)));
                nodes.push(node);
            }
            Ok(Event::Empty(start)) => {
                nodes.push(rendered_node(&start, &stack));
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

fn node_classes(node: &RenderedNode) -> Vec<String> {
    node.attribute("class")
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn rendered_node(
    element: &BytesStart<'_>,
    stack: &[(Option<String>, Vec<String>)],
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
    let parent_classes = stack
        .iter()
        .flat_map(|(_, classes)| classes.iter().cloned())
        .collect::<Vec<_>>();
    let ancestor_roles = stack
        .iter()
        .filter_map(|(role, _)| role.clone())
        .collect::<Vec<_>>();
    RenderedNode {
        tag: String::from_utf8(element.name().as_ref().to_vec()).unwrap(),
        role: attributes.get("role").cloned(),
        parent_role: stack.last().and_then(|(role, _)| role.clone()),
        parent_classes,
        ancestor_roles,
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
