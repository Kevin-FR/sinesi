//! The browser handles selection, persistence and download as host services.
use super::Workbench;
use js_sys::{Array, Promise, Uint8Array};
use std::{sync::mpsc, time::Duration};
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen(module = "/js/document-store.js")]
extern "C" {
    #[wasm_bindgen(js_name = claimDocument)]
    fn claim_document(id: &str) -> Promise;
    #[wasm_bindgen(js_name = storeDocument)]
    fn store_document(id: &str, bytes: Uint8Array) -> Promise;
    #[wasm_bindgen(js_name = loadDocument)]
    fn load_document() -> Promise;
    #[wasm_bindgen(js_name = storeDraft)]
    fn store_draft(id: &str, bytes: Uint8Array) -> Promise;
    #[wasm_bindgen(js_name = forgetDraft)]
    fn forget_draft(id: &str) -> Promise;
    #[wasm_bindgen(js_name = loadDraft)]
    fn load_draft() -> Promise;
}

pub(super) async fn select(
    filter: &str,
    extensions: &[&str],
    maximum: usize,
) -> Result<Option<(String, Vec<u8>)>, String> {
    let dialog = rfd::AsyncFileDialog::new();
    let dialog = if extensions.is_empty() {
        dialog.set_title(filter)
    } else {
        dialog.add_filter(filter, extensions)
    };
    let Some(selection) = dialog.pick_file().await else {
        return Ok(None);
    };
    let file = selection.inner();
    if file.size() > maximum as f64 {
        return Err("resource.limit_exceeded".into());
    }
    let buffer = JsFuture::from(file.array_buffer())
        .await
        .map_err(|_| "project.io")?;
    let bytes = Uint8Array::new(&buffer).to_vec();
    if bytes.len() > maximum {
        return Err("resource.limit_exceeded".into());
    }
    Ok(Some((selection.file_name(), bytes)))
}

pub(super) async fn claim(id: &str) -> Result<(), String> {
    JsFuture::from(claim_document(id))
        .await
        .map(|_| ())
        .map_err(storage_error)
}

pub(super) async fn store(id: &str, bytes: &[u8]) -> Result<(), String> {
    JsFuture::from(store_document(id, Uint8Array::from(bytes)))
        .await
        .map(|_| ())
        .map_err(storage_error)
}

pub(super) async fn restore(draft: bool) -> Result<Option<Vec<u8>>, String> {
    let request = if draft { load_draft() } else { load_document() };
    let value = JsFuture::from(request).await.map_err(storage_error)?;
    if value.is_undefined() {
        return Ok(None);
    }
    let data = value
        .dyn_into::<Uint8Array>()
        .map_err(|_| "project.invalid_format")?;
    if data.length() as usize > sns_model::MAX_PROJECT_DOCUMENT_BYTES {
        return Err("resource.limit_exceeded".into());
    }
    Ok(Some(data.to_vec()))
}

fn storage_error(error: JsValue) -> String {
    if let Some(error) = error.dyn_ref::<js_sys::Error>() {
        let message = String::from(error.message());
        if matches!(
            message.as_str(),
            "browser.project_owned" | "browser.saved_project_missing"
        ) {
            return message;
        }
    }
    if let Some(error) = error.dyn_ref::<web_sys::DomException>()
        && error.name() == "QuotaExceededError"
    {
        return "browser.storage_quota".into();
    }
    "browser.storage_unavailable".into()
}

fn preferences_storage() -> Result<web_sys::Storage, String> {
    web_sys::window()
        .ok_or("browser.storage_unavailable")?
        .local_storage()
        .map_err(storage_error)?
        .ok_or_else(|| "browser.storage_unavailable".into())
}

pub(super) fn load_preferences() -> Result<sns_settings::Settings, String> {
    let json = preferences_storage()?
        .get_item("sinesi-preferences-v2")
        .map_err(storage_error)?;
    json.map_or_else(
        || Ok(sns_settings::Settings::default()),
        |json| sns_settings::decode_settings(json.as_bytes()),
    )
}

pub(super) fn store_preferences(settings: &sns_settings::Settings) -> Result<(), String> {
    let bytes = sns_settings::encode_settings(settings)?;
    let json = std::str::from_utf8(&bytes).map_err(|_| "project.invalid_json")?;
    preferences_storage()?
        .set_item("sinesi-preferences-v2", json)
        .map_err(storage_error)
}

pub(super) fn download(name: &str, mime: &str, bytes: &[u8]) -> Result<(), String> {
    let window = web_sys::window().ok_or("project.io")?;
    let document = window.document().ok_or("project.io")?;
    let anchor = document
        .create_element("a")
        .map_err(|_| "project.io")?
        .dyn_into::<web_sys::HtmlAnchorElement>()
        .map_err(|_| "project.io")?;
    let parts = Array::new();
    parts.push(&Uint8Array::from(bytes));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)
        .map_err(|_| "project.io")?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|_| "project.io")?;
    anchor.set_href(&url);
    anchor.set_download(name);
    anchor.click();
    let revoke = wasm_bindgen::closure::Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    let _ =
        window.set_timeout_with_callback_and_timeout_and_arguments_0(revoke.unchecked_ref(), 1_000);
    Ok(())
}

type Stamp = (u64, u64);

#[derive(Default)]
pub(super) struct Recovery {
    pub(super) active: bool,
    pub(super) recovered: bool,
    last: Option<Stamp>,
    due: Option<(Stamp, f64)>,
    write: Option<RecoveryWrite>,
}

struct RecoveryWrite {
    stamp: Stamp,
    receipt: mpsc::Receiver<Result<(), String>>,
}

impl Workbench {
    pub(super) fn discard_browser_recovery(&mut self) {
        if !self.browser_recovery.active {
            return;
        }
        let pending = self.browser_recovery.last.is_some() || self.browser_recovery.recovered;
        self.browser_recovery.recovered = false;
        self.browser_recovery.last = None;
        self.browser_recovery.due = None;
        if pending {
            let id = self.project().project_id.clone();
            let request = forget_draft(id.as_str());
            wasm_bindgen_futures::spawn_local(async move {
                let _ = JsFuture::from(request).await;
            });
        }
    }

    pub(super) fn poll_browser_recovery(&mut self, context: &egui::Context) {
        let stamp = (self.worker.epoch, self.editor.revision());
        if let Some(write) = &self.browser_recovery.write {
            match write.receipt.try_recv() {
                Ok(result) => {
                    if write.stamp == stamp
                        && let Err(error) = result
                    {
                        self.error.get_or_insert(error);
                    }
                    self.browser_recovery.write = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    context.request_repaint_after(Duration::from_millis(50));
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.browser_recovery.write = None,
            }
        }
        if !self.browser_recovery.active
            || !self.editor.dirty()
            || self.worker.pending_commands()
            || self.browser_recovery.last == Some(stamp)
        {
            return;
        }
        let now = context.input(|input| input.time);
        let due = match self.browser_recovery.due {
            Some((previous, due)) if previous == stamp => due,
            _ => {
                self.browser_recovery.due = Some((stamp, now + 1.5));
                context.request_repaint_after(Duration::from_millis(1500));
                return;
            }
        };
        if due > now {
            context.request_repaint_after(Duration::from_secs_f64(due - now));
            return;
        }
        let project = self.project().clone();
        let (sender, receipt) = mpsc::sync_channel(1);
        self.browser_recovery.write = Some(RecoveryWrite { stamp, receipt });
        self.browser_recovery.last = Some(stamp);
        wasm_bindgen_futures::spawn_local(async move {
            let result = async {
                let bytes =
                    sns_project::encode_project(&project).map_err(|error| error.to_string())?;
                JsFuture::from(store_draft(
                    project.project_id.as_str(),
                    Uint8Array::from(bytes.as_slice()),
                ))
                .await
                .map(|_| ())
                .map_err(storage_error)
            }
            .await;
            let _ = sender.send(result);
        });
        context.request_repaint_after(Duration::from_millis(50));
    }
}
