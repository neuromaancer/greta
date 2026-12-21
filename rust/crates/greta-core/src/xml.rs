//! Small helpers to read Greta's data files the way `DefaultXMLTree` does.

use std::path::Path;

use roxmltree::Node;

use crate::fml::{elements, named};

/// Reads `path` as text; errors name the file.
pub(crate) fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// `XMLTree.findNodeCalled(name)`: the first child element of that name, case ignored.
pub(crate) fn first_child<'a, 'input>(
    node: Node<'a, 'input>,
    name: &str,
) -> Option<Node<'a, 'input>> {
    elements(node).find(|child| named(*child, name))
}

/// The first text child, as `findNodeCalled(XML.TEXT_NODE_NAME)` gives it.
pub(crate) fn first_text<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    node.children()
        .find(|child| child.is_text())
        .and_then(|child| child.text())
}

/// `XMLTree.getAttributeNumber` when the attribute is present (`Double.parseDouble` ignores surrounding whitespace).
pub(crate) fn number(node: Node, name: &str) -> Result<Option<f64>, String> {
    node.attribute(name)
        .map(|text| {
            text.trim().parse().map_err(|_| {
                format!(
                    "attribute {name} of <{}> is not a number: {text:?}",
                    node.tag_name().name()
                )
            })
        })
        .transpose()
}
