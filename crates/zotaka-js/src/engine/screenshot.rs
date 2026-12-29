use zotaka_protocol::ProtocolError;

use super::{PageRuntime, ScreenshotOutcome};
use crate::host::FetchOutcome;

impl PageRuntime {
    pub fn screenshot<F>(
        &mut self,
        annotate: bool,
        highlight_ref: Option<&str>,
        fetch: &mut F,
    ) -> Result<ScreenshotOutcome, ProtocolError>
    where
        F: FnMut(&str, &[(String, String)], &str, bool) -> FetchOutcome,
    {
        let mut fetch_image = |url: &str| -> Result<Vec<u8>, String> {
            match fetch(url, &[], "image", false) {
                FetchOutcome::Ready(resource) => {
                    if !(200..300).contains(&resource.status) {
                        return Err(format!(
                            "image fetch failed for {url}: http status {}",
                            resource.status
                        ));
                    }
                    Ok(resource.body)
                }
                FetchOutcome::Failed(message) => Err(message),
                FetchOutcome::Pending(_) => Err("unexpected deferred image fetch".to_owned()),
            }
        };
        let mut page = self.host.page.borrow_mut();
        let rendered = page.screenshot(annotate, highlight_ref, &mut fetch_image)?;
        let url = page.url().to_owned();
        let title = page.title();
        let generation = page.generation();
        let next_ref = page.refs_next();
        drop(page);
        Ok(ScreenshotOutcome {
            url,
            title,
            generation,
            width: rendered.width,
            height: rendered.height,
            png: rendered.png,
            annotations: rendered.annotations,
            highlight_box: rendered.highlight_box,
            next_ref,
        })
    }
}
