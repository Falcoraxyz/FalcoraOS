//! Serializable page-state types consumed by AI clients over MCP.
//!
//! The snapshot format is deliberately compact and index-addressable so that
//! text-only LLMs can reason about a page without vision: every interactive
//! element gets an integer id that later actions (`click`, `fill`) can target.

use serde::{Deserialize, Serialize};

/// One interactive / notable element on the page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElementInfo {
    /// Stable index into the snapshot's element list — use with `TargetSelector::Index`.
    pub id: usize,
    /// Role of the element, e.g. `button`, `link`, `textbox`, `checkbox`.
    pub role: String,
    /// Visible label / accessible name.
    pub name: String,
    /// CSS selector generated for this element (fallback addressing).
    pub selector: String,
    /// For links: the href. For inputs: current value.
    pub value: Option<String>,
}

/// A structured, LLM-friendly capture of the current page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageSnapshot {
    pub url: String,
    pub title: String,
    /// Truncated visible text of the page.
    pub text_preview: String,
    /// All interactive elements found on the page.
    pub elements: Vec<ElementInfo>,
    /// Whether the page finished loading when captured.
    pub ready: bool,
}

impl PageSnapshot {
    /// Find an element by its snapshot id.
    pub fn element(&self, id: usize) -> Option<&ElementInfo> {
        self.elements.iter().find(|e| e.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn element_lookup_by_id() {
        let snap = PageSnapshot {
            url: "https://example.com".into(),
            title: "Example".into(),
            text_preview: "Hello".into(),
            elements: vec![
                ElementInfo {
                    id: 0,
                    role: "button".into(),
                    name: "OK".into(),
                    selector: "#ok".into(),
                    value: None,
                },
                ElementInfo {
                    id: 1,
                    role: "link".into(),
                    name: "Docs".into(),
                    selector: "a.docs".into(),
                    value: Some("/docs".into()),
                },
            ],
            ready: true,
        };
        assert_eq!(snap.element(1).unwrap().name, "Docs");
        assert!(snap.element(9).is_none());
    }
}
