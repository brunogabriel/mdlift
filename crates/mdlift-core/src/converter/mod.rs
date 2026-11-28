use std::{future::Future, path::Path};

use anyhow::Result;

pub mod firecrawl;

/// A converter owns its format support and returns Markdown, independent of the UI.
pub trait Converter {
    fn supports(&self, path: &Path) -> bool;
    fn convert(&self, path: &Path) -> impl Future<Output = Result<String>>;
}
