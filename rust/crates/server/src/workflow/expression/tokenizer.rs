#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    Whitespace,
    Number,
    String,
    UnclosedString,
    Path,
    Symbol,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub token_type: TokenType,
    pub text: String,
    pub start: usize,
    pub end: usize,
}

fn is_path_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_' || character == '$'
}

fn is_path_continue(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_' || character == '$'
}

fn read_path(expression: &str, start: usize) -> usize {
    let bytes = expression.as_bytes();
    let mut index = start;

    while index < bytes.len() {
        if is_path_start(bytes[index] as char) {
            index += 1;
            while index < bytes.len() && is_path_continue(bytes[index] as char) {
                index += 1;
            }
            if index < bytes.len() && bytes[index] == b'.' {
                let lookahead = index + 1;
                if lookahead < bytes.len() && is_path_start(bytes[lookahead] as char) {
                    index = lookahead;
                    continue;
                }
            }
            return index;
        }
        return index;
    }

    index
}

fn read_number(expression: &str, start: usize) -> usize {
    let bytes = expression.as_bytes();
    let mut index = start;

    while index < bytes.len() && bytes[index].is_ascii_digit() {
        index += 1;
    }

    if index < bytes.len() && bytes[index] == b'.' {
        let lookahead = index + 1;
        if lookahead < bytes.len() && bytes[lookahead].is_ascii_digit() {
            index = lookahead;
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                index += 1;
            }
        }
    }

    index
}

const MULTI_CHARACTER_SYMBOLS: &[&str] = &[
    ">>>", "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "**",
];

fn read_symbol(expression: &str, start: usize) -> usize {
    for symbol in MULTI_CHARACTER_SYMBOLS {
        if expression[start..].starts_with(symbol) {
            return start + symbol.len();
        }
    }

    start + 1
}

fn read_string(expression: &str, start: usize) -> (TokenType, usize) {
    let quote = expression.as_bytes()[start] as char;
    let bytes = expression.as_bytes();
    let mut index = start + 1;

    while index < bytes.len() {
        if bytes[index] == b'\\' {
            index += 2;
            continue;
        }
        if bytes[index] as char == quote {
            return (TokenType::String, index + 1);
        }
        index += 1;
    }

    (TokenType::UnclosedString, bytes.len())
}

pub fn tokenize_expression(expression: &str) -> Vec<Token> {
    let bytes = expression.as_bytes();
    let mut tokens = Vec::new();
    let mut start = 0;

    while start < bytes.len() {
        let character = bytes[start] as char;
        let (token_type, end) = if character == '"' || character == '\'' {
            read_string(expression, start)
        } else if character.is_ascii_whitespace() {
            let mut end = start;
            while end < bytes.len() && (bytes[end] as char).is_ascii_whitespace() {
                end += 1;
            }
            (TokenType::Whitespace, end)
        } else if character.is_ascii_digit() {
            (TokenType::Number, read_number(expression, start))
        } else if is_path_start(character) {
            (TokenType::Path, read_path(expression, start))
        } else {
            (TokenType::Symbol, read_symbol(expression, start))
        };

        tokens.push(Token {
            token_type,
            text: expression[start..end].to_string(),
            start,
            end,
        });
        start = end;
    }

    tokens
}

pub fn meaningful_tokens(expression: &str) -> Vec<Token> {
    tokenize_expression(expression)
        .into_iter()
        .filter(|token| token.token_type != TokenType::Whitespace)
        .collect()
}

pub fn parse_number(text: &str) -> Option<f64> {
    text.parse::<f64>().ok()
}

pub fn parse_string_literal(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    if bytes.len() < 2 {
        return None;
    }

    let quote = bytes[0] as char;
    let inner = &text[1..text.len() - 1];
    let mut result = String::with_capacity(inner.len());
    let mut characters = inner.chars();

    while let Some(character) = characters.next() {
        if character != '\\' {
            result.push(character);
            continue;
        }
        match characters.next() {
            Some('n') => result.push('\n'),
            Some('t') => result.push('\t'),
            Some('r') => result.push('\r'),
            Some('\\') => result.push('\\'),
            Some('\'') => result.push('\''),
            Some('"') => result.push('"'),
            Some(other) => result.push(other),
            None => break,
        }
    }

    let _ = quote;
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_read_dotted_identifiers_and_stop_at_a_trailing_dot() {
        let tokens = meaningful_tokens("company.address.addressCity");
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].token_type, TokenType::Path);
        assert_eq!(tokens[0].text, "company.address.addressCity");
    }

    #[test]
    fn numbers_read_integers_and_decimals() {
        let tokens = meaningful_tokens("100 12.5 .5");
        assert_eq!(tokens[0].token_type, TokenType::Number);
        assert_eq!(tokens[0].text, "100");
        assert_eq!(tokens[1].token_type, TokenType::Number);
        assert_eq!(tokens[1].text, "12.5");
        assert_eq!(tokens[2].token_type, TokenType::Symbol);
        assert_eq!(tokens[2].text, ".");
        assert_eq!(tokens[3].token_type, TokenType::Number);
        assert_eq!(tokens[3].text, "5");
    }

    #[test]
    fn strings_end_at_the_matching_quote_and_unescape_escapes() {
        let tokens = meaningful_tokens("'Paris' \"a\\\"b\"");
        assert_eq!(tokens[0].token_type, TokenType::String);
        assert_eq!(tokens[0].text, "'Paris'");
        assert_eq!(tokens[1].token_type, TokenType::String);
        assert_eq!(parse_string_literal(tokens[1].text.as_str()).as_deref(), Some("a\"b"));
    }

    #[test]
    fn an_unterminated_string_is_its_own_token_type() {
        let tokens = meaningful_tokens("'Paris");
        assert_eq!(tokens[0].token_type, TokenType::UnclosedString);
        assert_eq!(tokens[0].text, "'Paris");
    }

    #[test]
    fn the_operators_read_as_single_symbols() {
        let tokens = meaningful_tokens("a == b && c != d <= e >= f");
        let symbols = tokens
            .iter()
            .filter(|token| token.token_type == TokenType::Symbol)
            .map(|token| token.text.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            symbols,
            vec!["==", "&&", "!=", "<=", ">="]
        );
    }
}
