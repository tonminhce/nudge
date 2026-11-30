use super::tokenizer::meaningful_tokens;
use super::tokenizer::parse_number;
use super::tokenizer::parse_string_literal;
use super::tokenizer::Token;
use super::tokenizer::TokenType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    Negate,
    Plus,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    Or,
    And,
    BitwiseOr,
    BitwiseXor,
    BitwiseAnd,
    Equal,
    NotEqual,
    GreaterThan,
    GreaterThanOrEqual,
    LessThan,
    LessThanOrEqual,
    In,
    LeftShift,
    RightShift,
    UnsignedRightShift,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Power,
}

impl BinaryOperator {
    fn from_symbol(symbol: &str) -> Option<Self> {
        Some(match symbol {
            "or" | "||" => Self::Or,
            "and" | "&&" => Self::And,
            "|" => Self::BitwiseOr,
            "^" => Self::BitwiseXor,
            "&" => Self::BitwiseAnd,
            "==" => Self::Equal,
            "!=" => Self::NotEqual,
            ">" => Self::GreaterThan,
            ">=" => Self::GreaterThanOrEqual,
            "<" => Self::LessThan,
            "<=" => Self::LessThanOrEqual,
            "in" => Self::In,
            "<<" => Self::LeftShift,
            ">>" => Self::RightShift,
            ">>>" => Self::UnsignedRightShift,
            "+" => Self::Add,
            "-" => Self::Subtract,
            "*" => Self::Multiply,
            "/" => Self::Divide,
            "%" => Self::Remainder,
            "**" => Self::Power,
            _ => return None,
        })
    }

    fn precedence(self) -> u8 {
        match self {
            Self::Or => 1,
            Self::And => 2,
            Self::BitwiseOr => 3,
            Self::BitwiseXor => 4,
            Self::BitwiseAnd => 5,
            Self::Equal | Self::NotEqual => 6,
            Self::GreaterThan
            | Self::GreaterThanOrEqual
            | Self::LessThan
            | Self::LessThanOrEqual => 7,
            Self::In => 8,
            Self::LeftShift | Self::RightShift | Self::UnsignedRightShift => 9,
            Self::Add | Self::Subtract => 10,
            Self::Multiply | Self::Divide | Self::Remainder => 11,
            Self::Power => 12,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    Number(f64),
    String(String),
    Boolean(bool),
    Path(String),
    Call {
        name: String,
        arguments: Vec<Expression>,
    },
    Unary {
        operator: UnaryOperator,
        operand: Box<Expression>,
    },
    Binary {
        operator: BinaryOperator,
        left: Box<Expression>,
        right: Box<Expression>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub message: String,
    pub code: &'static str,
}

impl ParseError {
    fn new(message: impl Into<String>, code: &'static str) -> Self {
        Self {
            message: message.into(),
            code,
        }
    }

    fn syntax(token: &str) -> Self {
        Self::new(format!("Unexpected \"{token}\""), "INVALID_SYNTAX")
    }

    fn incomplete() -> Self {
        Self::new("Expression is incomplete", "INCOMPLETE_EXPRESSION")
    }
}

pub fn parse_expression(expression: &str) -> Result<Expression, ParseError> {
    let tokens = meaningful_tokens(expression);

    if tokens.is_empty() {
        return Err(ParseError::new("Expression is empty", "EMPTY_EXPRESSION"));
    }

    if tokens
        .iter()
        .any(|token| token.token_type == TokenType::UnclosedString)
    {
        return Err(ParseError::new(
            "A text value is missing its closing quote",
            "UNCLOSED_TEXT",
        ));
    }

    let mut parser = Parser {
        tokens,
        position: 0,
    };

    let parsed = parser.parse_expression(0)?;

    if parser.position < parser.tokens.len() {
        let token = parser.tokens[parser.position].text.clone();
        return Err(ParseError::syntax(token.as_str()));
    }

    Ok(parsed)
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn peek_symbol(&self, symbol: &str) -> bool {
        self.peek().is_some_and(|token| {
            token.token_type == TokenType::Symbol && token.text == symbol
        })
    }

    fn parse_expression(&mut self, min_precedence: u8) -> Result<Expression, ParseError> {
        let mut left = self.parse_unary()?;

        loop {
            let Some(token) = self.peek() else {
                break;
            };

            if token.token_type != TokenType::Symbol && token.token_type != TokenType::Path
            {
                break;
            }

            let Some(operator) = BinaryOperator::from_symbol(token.text.as_str()) else {
                break;
            };

            let precedence = operator.precedence();
            if precedence < min_precedence {
                break;
            }

            self.position += 1;

            if operator == BinaryOperator::Power {
                return Err(ParseError::new(
                    "Operator ** is not allowed",
                    "INVALID_SYNTAX",
                ));
            }

            let right = self.parse_expression(precedence + 1)?;

            left = Expression::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expression, ParseError> {
        let Some(token) = self.peek().cloned() else {
            return Err(ParseError::incomplete());
        };

        let operator = match token.token_type {
            TokenType::Symbol if token.text == "-" => Some(UnaryOperator::Negate),
            TokenType::Symbol if token.text == "+" => Some(UnaryOperator::Plus),
            TokenType::Path if token.text == "not" => Some(UnaryOperator::Not),
            _ => None,
        };

        let Some(operator) = operator else {
            return self.parse_primary();
        };

        self.position += 1;

        let operand = self.parse_unary()?;

        Ok(Expression::Unary {
            operator,
            operand: Box::new(operand),
        })
    }

    fn read_dotted_path(&mut self, first: String) -> String {
        let mut path = first;

        while self.peek_symbol(".") {
            let Some(next) = self.tokens.get(self.position + 1) else {
                break;
            };
            if next.token_type != TokenType::Path {
                break;
            }
            self.position += 2;
            path.push('.');
            path.push_str(next.text.as_str());
        }

        path
    }

    fn parse_primary(&mut self) -> Result<Expression, ParseError> {
        let Some(token) = self.peek().cloned() else {
            return Err(ParseError::incomplete());
        };

        match token.token_type {
            TokenType::Number => {
                self.position += 1;
                let Some(number) = parse_number(token.text.as_str()) else {
                    return Err(ParseError::syntax(token.text.as_str()));
                };
                Ok(Expression::Number(number))
            }
            TokenType::String => {
                self.position += 1;
                let Some(value) = parse_string_literal(token.text.as_str()) else {
                    return Err(ParseError::new(
                        "A text value is missing its closing quote",
                        "UNCLOSED_TEXT",
                    ));
                };
                Ok(Expression::String(value))
            }
            TokenType::Path => {
                self.position += 1;

                if token.text == "true" {
                    return Ok(Expression::Boolean(true));
                }
                if token.text == "false" {
                    return Ok(Expression::Boolean(false));
                }

                if self.peek_symbol("(") {
                    self.position += 1;
                    let mut arguments = Vec::new();

                    if !self.peek_symbol(")") {
                        loop {
                            arguments.push(self.parse_expression(0)?);

                            if self.peek_symbol(",") {
                                self.position += 1;
                                continue;
                            }
                            break;
                        }
                    }

                    if !self.peek_symbol(")") {
                        return Err(ParseError::incomplete());
                    }
                    self.position += 1;

                    return Ok(Expression::Call {
                        name: token.text.clone(),
                        arguments,
                    });
                }

                Ok(Expression::Path(self.read_dotted_path(token.text)))
            }
            TokenType::Symbol if token.text == "(" => {
                self.position += 1;
                let inner = self.parse_expression(0)?;
                if !self.peek_symbol(")") {
                    return Err(ParseError::incomplete());
                }
                self.position += 1;
                Ok(inner)
            }
            TokenType::Symbol => Err(ParseError::syntax(token.text.as_str())),
            TokenType::Whitespace | TokenType::UnclosedString => {
                Err(ParseError::syntax(token.text.as_str()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(expression: &str) -> Expression {
        parse_expression(expression).expect("the expression parses")
    }

    #[test]
    fn comparison_and_conjunction_bind_in_the_upstream_order() {
        let parsed = parse("company.employees > 100 and company.name == 'Acme'");
        assert_eq!(
            parsed,
            Expression::Binary {
                operator: BinaryOperator::And,
                left: Box::new(Expression::Binary {
                    operator: BinaryOperator::GreaterThan,
                    left: Box::new(Expression::Path(String::from("company.employees"))),
                    right: Box::new(Expression::Number(100.0)),
                }),
                right: Box::new(Expression::Binary {
                    operator: BinaryOperator::Equal,
                    left: Box::new(Expression::Path(String::from("company.name"))),
                    right: Box::new(Expression::String(String::from("Acme"))),
                }),
            }
        );
    }

    #[test]
    fn arithmetic_binds_tighter_than_comparison() {
        let parsed = parse("a + b * 2 > 10");
        let Expression::Binary {
            operator: BinaryOperator::GreaterThan,
            left,
            ..
        } = parsed
        else {
            panic!("the comparison is the root");
        };
        assert_eq!(
            *left,
            Expression::Binary {
                operator: BinaryOperator::Add,
                left: Box::new(Expression::Path(String::from("a"))),
                right: Box::new(Expression::Binary {
                    operator: BinaryOperator::Multiply,
                    left: Box::new(Expression::Path(String::from("b"))),
                    right: Box::new(Expression::Number(2.0)),
                }),
            }
        );
    }

    #[test]
    fn a_call_reads_its_arguments_until_the_closing_parenthesis() {
        assert_eq!(
            parse("not isDefined(company.employees)"),
            Expression::Unary {
                operator: UnaryOperator::Not,
                operand: Box::new(Expression::Call {
                    name: String::from("isDefined"),
                    arguments: vec![Expression::Path(String::from("company.employees"))],
                }),
            }
        );
    }

    #[test]
    fn the_in_operator_binds_tighter_than_a_comparison() {
        let parsed = parse("a in b == c");
        let Expression::Binary {
            operator: BinaryOperator::Equal,
            left,
            ..
        } = parsed
        else {
            panic!("the equality is the root");
        };
        assert_eq!(
            *left,
            Expression::Binary {
                operator: BinaryOperator::In,
                left: Box::new(Expression::Path(String::from("a"))),
                right: Box::new(Expression::Path(String::from("b"))),
            }
        );
    }

    #[test]
    fn an_unclosed_quote_is_reported_as_missing_text() {
        let error = parse_expression("'Paris").expect_err("the expression is broken");
        assert_eq!(error.code, "UNCLOSED_TEXT");
    }

    #[test]
    fn an_incomplete_expression_is_reported_as_incomplete() {
        let error = parse_expression("company.employees >").expect_err("the expression is broken");
        assert_eq!(error.code, "INCOMPLETE_EXPRESSION");
    }

    #[test]
    fn the_power_operator_is_refused() {
        let error = parse_expression("a ** b").expect_err("the expression is broken");
        assert_eq!(error.code, "INVALID_SYNTAX");
    }

    #[test]
    fn a_spaced_member_dot_still_reads_as_one_path() {
        assert_eq!(
            parse("company . employees > 1"),
            Expression::Binary {
                operator: BinaryOperator::GreaterThan,
                left: Box::new(Expression::Path(String::from("company.employees"))),
                right: Box::new(Expression::Number(1.0)),
            }
        );
    }

    #[test]
    fn a_stray_symbol_is_reported_with_its_text() {
        let error = parse_expression("a @ b").expect_err("the expression is broken");
        assert_eq!(error.code, "INVALID_SYNTAX");
        assert_eq!(error.message, "Unexpected \"@\"");
    }
}
