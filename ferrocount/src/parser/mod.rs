mod converter;

use tree_sitter::Parser;
use tree_sitter_ferrocount::LANGUAGE;

use crate::error::ParseError;
use crate::types::Directive;

use converter::AstConverter;

/// Parse a string containing ferrocount syntax
pub fn parse_file(content: &str) -> Result<Vec<Directive>, ParseError> {
    let mut parser = Parser::new();
    parser
        .set_language(&LANGUAGE.into())
        .map_err(|_| ParseError::TreeSitterError)?;

    let tree = parser
        .parse(content, None)
        .ok_or(ParseError::TreeSitterError)?;

    let root = tree.root_node();
    let converter = AstConverter::new(content);

    let mut directives = Vec::new();
    let mut cursor = root.walk();

    for child in root.children(&mut cursor) {
        // Skip comments and newlines
        if matches!(child.kind(), "comment" | "\n") {
            continue;
        }

        // Try to convert the node to a directive
        if let Ok(directive) = converter.convert_directive(child) {
            directives.push(directive);
        }
    }

    Ok(directives)
}
