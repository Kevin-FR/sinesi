use sns_ui_egui::Workbench;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

struct Application(Workbench);

impl eframe::App for Application {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        self.0.show(ui);
    }
}

#[wasm_bindgen]
pub async fn start_workbench(canvas: HtmlCanvasElement, webgl_only: bool) -> Result<(), JsValue> {
    let app = Workbench::browser()
        .await
        .map_err(|error| JsValue::from_str(&error))?;
    let mut options = eframe::WebOptions::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(config) = &mut options.wgpu_options.wgpu_setup {
        config.instance_descriptor.backends = if webgl_only {
            eframe::wgpu::Backends::GL
        } else {
            eframe::wgpu::Backends::BROWSER_WEBGPU | eframe::wgpu::Backends::GL
        };
    }
    eframe::WebRunner::new()
        .start(
            canvas,
            options,
            Box::new(move |context| {
                context
                    .egui_ctx
                    .set_theme(eframe::egui::ThemePreference::Light);
                Ok(Box::new(Application(app)))
            }),
        )
        .await
}
