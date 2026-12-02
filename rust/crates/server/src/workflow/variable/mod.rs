pub mod path;
pub mod resolve;
pub mod template;
pub mod value;

pub use path::eval_from_context;
pub use path::parse_path_segments;
pub use path::token_inner;
pub use resolve::is_variable_reference;
pub use resolve::resolve_input;
pub use resolve::resolve_string_template;
pub use template::find_malformed_template_variable;
pub use template::format_template_variable_with_fallback;
pub use template::parse_template_variable_with_fallback;
pub use template::replace_template_variables;
pub use value::VariableValue;

#[cfg(test)]
mod tests;
