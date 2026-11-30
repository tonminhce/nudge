use quick_xml::events::BytesStart;
use quick_xml::events::Event;
use quick_xml::Reader;
use quick_xml::Writer;

const ALLOWED_TAGS: &[&str] = &[
    "svg",
    "g",
    "defs",
    "desc",
    "title",
    "metadata",
    "symbol",
    "use",
    "a",
    "switch",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "text",
    "tspan",
    "textPath",
    "linearGradient",
    "radialGradient",
    "stop",
    "pattern",
    "clipPath",
    "mask",
    "marker",
    "view",
    "filter",
    "feBlend",
    "feColorMatrix",
    "feComponentTransfer",
    "feComposite",
    "feConvolveMatrix",
    "feDiffuseLighting",
    "feDisplacementMap",
    "feDistantLight",
    "feDropShadow",
    "feFlood",
    "feFuncA",
    "feFuncB",
    "feFuncG",
    "feFuncR",
    "feGaussianBlur",
    "feImage",
    "feMerge",
    "feMergeNode",
    "feMorphology",
    "feOffset",
    "fePointLight",
    "feSpecularLighting",
    "feSpotLight",
    "feTile",
    "feTurbulence",
];

pub fn sanitize_svg(input: &[u8]) -> Result<Vec<u8>, String> {
    let text =
        std::str::from_utf8(input).map_err(|_| String::from("SVG content must be valid UTF-8"))?;

    if contains_doctype(text.as_bytes()) {
        return Err(String::from("SVG document types are not allowed"));
    }

    let mut reader = Reader::from_str(text);
    let mut writer = Writer::new(Vec::new());
    let mut suppressed = 0_usize;
    let mut root_seen = false;
    let mut root_closed = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                if suppressed != 0 {
                    suppressed += 1;

                    continue;
                }

                let name = local_name(element.name().as_ref());
                let allowed = allowed_tag(&name);

                if !root_seen {
                    if name != "svg" {
                        return Err(String::from("SVG content must have an svg root element"));
                    }

                    root_seen = true;
                }

                if !allowed {
                    suppressed = 1;

                    continue;
                }

                writer
                    .write_event(Event::Start(sanitized_element(element)?))
                    .map_err(|_| String::from("SVG could not be serialized"))?;
            }
            Ok(Event::Empty(element)) => {
                if suppressed != 0 {
                    continue;
                }

                let name = local_name(element.name().as_ref());

                if !root_seen {
                    if name != "svg" {
                        return Err(String::from("SVG content must have an svg root element"));
                    }

                    root_seen = true;
                }

                if allowed_tag(&name) {
                    writer
                        .write_event(Event::Empty(sanitized_element(element)?))
                        .map_err(|_| String::from("SVG could not be serialized"))?;
                    if name == "svg" {
                        root_closed = true;
                    }
                }
            }
            Ok(Event::End(element)) => {
                if suppressed != 0 {
                    suppressed -= 1;

                    continue;
                }

                if element.name().as_ref() == b"svg" {
                    root_closed = true;
                }
                writer
                    .write_event(Event::End(element))
                    .map_err(|_| String::from("SVG could not be serialized"))?;
            }
            Ok(Event::Text(text)) if suppressed == 0 => {
                writer
                    .write_event(Event::Text(text))
                    .map_err(|_| String::from("SVG could not be serialized"))?;
            }
            Ok(Event::CData(text)) if suppressed == 0 => {
                writer
                    .write_event(Event::CData(text))
                    .map_err(|_| String::from("SVG could not be serialized"))?;
            }
            Ok(Event::Decl(declaration)) => {
                writer
                    .write_event(Event::Decl(declaration))
                    .map_err(|_| String::from("SVG could not be serialized"))?;
            }
            Ok(Event::DocType(_)) => {
                return Err(String::from("SVG document types are not allowed"));
            }
            Ok(Event::PI(_)) | Ok(Event::Comment(_)) => {}
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(_) => return Err(String::from("SVG content is not well-formed XML")),
        }
    }

    if !root_seen || !root_closed || suppressed != 0 {
        return Err(String::from("SVG content is not well-formed XML"));
    }

    Ok(writer.into_inner())
}

fn sanitized_element(element: BytesStart) -> Result<BytesStart, String> {
    let name = std::str::from_utf8(element.name().as_ref())
        .map_err(|_| String::from("SVG element name is not valid UTF-8"))?
        .to_owned();
    let mut output = BytesStart::new(name);

    for attribute in element.attributes() {
        let attribute = attribute.map_err(|_| String::from("SVG attribute is invalid"))?;
        let name = local_name(attribute.key.as_ref());
        let attribute_name = String::from_utf8_lossy(attribute.key.as_ref()).into_owned();
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, element.decoder())
            .map_err(|_| String::from("SVG attribute value is invalid"))?;

        if let Some(value) = safe_attribute(&name, &value) {
            output.push_attribute((attribute_name.as_str(), value.as_str()));
        }
    }

    Ok(output)
}

fn safe_attribute(name: &str, value: &str) -> Option<String> {
    let lower_name = name.to_ascii_lowercase();
    let lower_value = value.to_ascii_lowercase();
    let namespace = lower_name == "xmlns" || lower_name.starts_with("xmlns:");

    if lower_name.starts_with("on") {
        return None;
    }

    if matches!(
        lower_name.as_str(),
        "action" | "formaction" | "poster" | "background"
    ) {
        return None;
    }

    if lower_name == "href" {
        return value.starts_with('#').then(|| value.to_string());
    }

    if lower_name == "src" {
        return safe_data_image(&lower_value).then(|| value.to_string());
    }

    if namespace {
        return Some(value.to_string());
    }

    if lower_value.contains("javascript:")
        || lower_value.contains("data:text/html")
        || lower_value.contains("expression(")
        || lower_value.contains("@import")
    {
        return None;
    }

    if (lower_value.contains("url(") || lower_name == "style") && !safe_css_urls(&lower_value) {
        return None;
    }

    Some(value.to_string())
}

fn safe_css_urls(value: &str) -> bool {
    let mut remaining = value;

    while let Some(index) = remaining.find("url(") {
        let after = &remaining[index + 4..];
        let Some(end) = after.find(')') else {
            return false;
        };
        let target = after[..end].trim();

        if !target.starts_with('#') || target[1..].contains(['(', ')', '\'', '"']) {
            return false;
        }

        remaining = &after[end + 1..];
    }

    true
}

fn safe_data_image(value: &str) -> bool {
    [
        "data:image/png;base64,",
        "data:image/jpeg;base64,",
        "data:image/gif;base64,",
        "data:image/webp;base64,",
        "data:image/avif;base64,",
        "data:image/bmp;base64,",
    ]
    .iter()
    .any(|prefix| value.starts_with(prefix) && value.len() > prefix.len())
}

fn allowed_tag(name: &str) -> bool {
    ALLOWED_TAGS
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(name))
}

fn local_name(name: &[u8]) -> String {
    let name = String::from_utf8_lossy(name);

    name.rsplit(':').next().unwrap_or(&name).to_string()
}

fn contains_doctype(input: &[u8]) -> bool {
    input.windows(9).any(|window| {
        window
            .iter()
            .zip(b"<!doctype")
            .all(|(left, right)| left.eq_ignore_ascii_case(right))
    })
}

#[cfg(test)]
mod tests {
    use super::sanitize_svg;

    #[test]
    fn svg_sanitizer_removes_scripts_handlers_and_unsafe_links() {
        let output = sanitize_svg(
            br#"<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"><script>alert(2)</script><path d="M0 0h10v10z" fill="red"/><a href="javascript:alert(3)">link</a></svg>"#,
        )
        .expect("sanitizing SVG");
        let text = String::from_utf8(output).expect("UTF-8 SVG");
        assert!(text.contains("<path"));
        assert!(text.contains("fill=\"red\""));
        assert!(!text.contains("script"));
        assert!(!text.contains("onload"));
        assert!(!text.contains("javascript:"));
        assert!(!text.contains("href="));
    }

    #[test]
    fn svg_sanitizer_rejects_doctypes_malformed_xml_and_non_svg_roots() {
        assert!(sanitize_svg(br#"<!DOCTYPE svg><svg/>"#).is_err());
        assert!(sanitize_svg(br#"<svg><path></svg>"#).is_err());
        assert!(sanitize_svg(br#"<html/>"#).is_err());
        assert!(sanitize_svg(br#"<svg>"#).is_err());
    }

    #[test]
    fn svg_sanitizer_preserves_safe_fragments_and_internal_links() {
        let output = sanitize_svg(
            br##"<svg><defs><path id="shape" d="M0 0h1v1z"/></defs><use href="#shape"/></svg>"##,
        )
        .expect("sanitizing safe SVG");
        let text = String::from_utf8(output).expect("UTF-8 SVG");
        assert!(text.contains("id=\"shape\""));
        assert!(text.contains("href=\"#shape\""));
    }

    #[test]
    fn svg_sanitizer_removes_entity_encoded_unsafe_links() {
        let output = sanitize_svg(br#"<svg><a href="javascript&#58;alert(1)">link</a></svg>"#)
            .expect("sanitizing entity-encoded link");
        let text = String::from_utf8(output).expect("UTF-8 SVG");

        assert!(!text.contains("href="));
        assert!(!text.contains("javascript"));
    }
}
