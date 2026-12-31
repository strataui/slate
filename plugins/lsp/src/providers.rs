use std::sync::Arc;

use strata_editor::{
    CompletionItem, CompletionProvider, DefinitionProvider, HoverInfo, HoverProvider, LanguageId,
    Position, RequestContext, SourceLocation,
};

use super::client::LspClient;
use super::manager::LspPlugin;

pub(super) struct SlateLspProvider {
    pub(super) language_id: LanguageId,
    pub(super) lsp: Arc<LspPlugin>,
}

impl SlateLspProvider {
    fn ready_client(
        &self,
        text: &str,
        ctx: &RequestContext,
    ) -> Option<(Arc<LspClient>, String)> {
        if !self.lsp.has_server_config(self.language_id.as_str()) {
            return None;
        }
        let uri = ctx.uri.as_deref()?;
        let root_uri = ctx
            .workspace_root
            .as_deref()
            .map(|r| {
                if r.starts_with("file://") {
                    r.to_string()
                } else {
                    format!("file://{r}")
                }
            })
            .unwrap_or_else(|| "file:///".to_string());
        let client = self
            .lsp
            .ensure_client_for(self.language_id.as_str(), &root_uri)?;
        client.did_open_or_sync(uri, self.language_id.as_str(), text);
        Some((client, uri.to_string()))
    }
}

impl HoverProvider for SlateLspProvider {
    fn language_id(&self) -> LanguageId {
        self.language_id.clone()
    }

    fn provide_hover(&self, _text: &str, _pos: Position) -> Option<HoverInfo> {
        None
    }

    fn provide_hover_with_context(
        &self,
        text: &str,
        pos: Position,
        ctx: &RequestContext,
    ) -> Option<HoverInfo> {
        let (client, uri) = self.ready_client(text, ctx)?;
        client.hover(&uri, pos.line, pos.col).ok().flatten()
    }
}

impl DefinitionProvider for SlateLspProvider {
    fn language_id(&self) -> LanguageId {
        self.language_id.clone()
    }

    fn provide_definition(
        &self,
        text: &str,
        pos: Position,
        ctx: &RequestContext,
    ) -> Vec<SourceLocation> {
        let Some((client, uri)) = self.ready_client(text, ctx) else {
            return Vec::new();
        };
        client
            .definition(&uri, pos.line, pos.col)
            .unwrap_or_default()
    }
}

impl CompletionProvider for SlateLspProvider {
    fn language_id(&self) -> LanguageId {
        self.language_id.clone()
    }

    fn provide_completions(&self, _text: &str, _pos: Position) -> Vec<CompletionItem> {
        Vec::new()
    }

    fn provide_completions_with_context(
        &self,
        text: &str,
        pos: Position,
        ctx: &RequestContext,
    ) -> Vec<CompletionItem> {
        let Some((client, uri)) = self.ready_client(text, ctx) else {
            return Vec::new();
        };
        client
            .completion(&uri, pos.line, pos.col)
            .unwrap_or_default()
    }
}
