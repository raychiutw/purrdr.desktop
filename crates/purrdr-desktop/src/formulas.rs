use std::sync::Arc;

use gpui_kit::component::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
    markdown_ast,
};
use gpui_kit::prelude::*;
use gpui_kit::{App, Window, img};
use purrdr_desktop_core::{Formula, formula_in_code};

use crate::drawings::Drawn;

const NAME: &str = "formula";

pub struct Formulas(pub Vec<(Formula, Arc<Drawn>)>);

impl MarkdownPlugin for Formulas {
    fn name(&self) -> &str {
        NAME
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        _: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::InlineCode(code) = node else {
            return None;
        };
        let formula = formula_in_code(&code.value)?;
        let written = formula.written();
        Some(
            MarkdownNode::new(NAME, formula)
                .text(written.clone())
                .markdown(written.clone())
                .accessibility_label(written),
        )
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        _: &InlineRenderContext,
        _: &mut Window,
        _: &mut App,
    ) -> Option<InlineElement> {
        let formula = node.data::<Formula>()?;
        let (_, drawn) = self.0.iter().find(|(known, _)| known == formula)?;
        let shown = img(drawn.picture.clone())
            .flex_none()
            .w(drawn.size.width)
            .h(drawn.size.height);
        Some(InlineElement::new(shown).with_baseline(drawn.baseline))
    }
}
