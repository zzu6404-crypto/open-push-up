// Thin bindings to the browser bridge in web/main.ts (globalThis.opu).
use js_sys::{Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = isNative)]
    fn js_is_native() -> bool;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = lsGet)]
    fn js_ls_get(key: &str) -> Option<String>;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = lsSet)]
    fn js_ls_set(key: &str, value: &str);
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = lsRemove)]
    fn js_ls_remove(key: &str);
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = origin)]
    fn js_origin() -> String;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = pathname)]
    fn js_pathname() -> String;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = todayLocal)]
    fn js_today_local() -> String;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = nowIso)]
    fn js_now_iso() -> String;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = nowMs)]
    fn js_now_ms() -> f64;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = formatDate)]
    fn js_format_date(date: &str, kind: &str) -> String;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = cardDateLabel)]
    fn js_card_date_label(iso: &str) -> String;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = http)]
    fn js_http(method: &str, url: &str, headers_json: &str, body: Option<String>, timeout_ms: f64) -> Promise;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = oauthStart)]
    fn js_oauth_start(provider: &str, start_url: &str, native: bool) -> Promise;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = oauthTakeResult)]
    fn js_oauth_take_result() -> Option<String>;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = oauthSetNativeCallback)]
    fn js_oauth_set_native_cb(cb: &Closure<dyn FnMut(String)>);
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = widgetUpdate)]
    fn js_widget_update(json: &str) -> Promise;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = remindersSync)]
    fn js_reminders_sync(challenge_json: &str, ledger_json: &str, today: &str) -> Promise;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = preloadPose)]
    fn js_preload_pose();
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = recorderStart)]
    fn js_recorder_start(
        update_cb: &Closure<dyn FnMut(String, f64)>,
        done_cb: &Closure<dyn FnMut(web_sys::Blob, f64)>,
        error_cb: &Closure<dyn FnMut(String)>,
    ) -> Promise;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = recorderStop)]
    fn js_recorder_stop();
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = recorderCancel)]
    fn js_recorder_cancel();
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = analyzeVideoJson)]
    fn js_analyze_video(blob: &web_sys::Blob, mode: &str, known_duration_ms: f64, progress_cb: &Closure<dyn FnMut(f64)>) -> Promise;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = cardRender)]
    fn js_card_render(svg: &str) -> Promise;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = cardShare)]
    fn js_card_share(filename: &str) -> Promise;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = cardDownload)]
    fn js_card_download(filename: &str) -> bool;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = cardHasPng)]
    fn js_card_has_png() -> bool;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = copyText)]
    fn js_copy_text(text: &str) -> Promise;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = navigate)]
    fn js_navigate(url: &str);
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = reload)]
    pub fn reload();
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = scrollTop)]
    pub fn scroll_top();
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = setBodyOverflow)]
    pub fn set_body_overflow(v: &str);
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = historyReplaceRoot)]
    pub fn history_replace_root();
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = setTicker)]
    pub fn set_ticker(cb: &Closure<dyn FnMut()>, ms: i32) -> i32;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = setTimer)]
    pub fn set_timer(cb: &Closure<dyn FnMut()>, ms: i32) -> i32;
    #[wasm_bindgen(js_namespace = ["globalThis", "opu"], js_name = clearTimer)]
    pub fn clear_timer(id: i32);
}

pub fn is_native() -> bool {
    js_is_native()
}

pub fn ls_get(key: &str) -> Option<String> {
    js_ls_get(key)
}
pub fn ls_set(key: &str, value: &str) {
    js_ls_set(key, value)
}
pub fn ls_remove(key: &str) {
    js_ls_remove(key)
}
pub fn origin() -> String {
    js_origin()
}
pub fn pathname() -> String {
    js_pathname()
}
pub fn today_local() -> String {
    js_today_local()
}
pub fn now_iso() -> String {
    js_now_iso()
}
pub fn now_ms() -> f64 {
    js_now_ms()
}
pub fn format_date(date: &str, kind: &str) -> String {
    js_format_date(date, kind)
}
pub fn card_date_label(iso: &str) -> String {
    js_card_date_label(iso)
}
pub async fn wait(promise: Promise) -> Result<JsValue, JsValue> {
    JsFuture::from(promise).await
}

pub struct HttpRes {
    pub status: u16,
    pub ok: bool,
    pub text: String,
    pub error: String,
}

fn prop(obj: &JsValue, key: &str) -> JsValue {
    Reflect::get(obj, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED)
}

/// JSON body of a fetch response as text; network failures never panic.
pub async fn http(
    method: &str,
    url: &str,
    headers: &[(&str, String)],
    body: Option<&serde_json::Value>,
    timeout_ms: u32,
) -> HttpRes {
    let mut map = serde_json::Map::new();
    for (k, v) in headers {
        map.insert((*k).to_string(), serde_json::Value::String(v.clone()));
    }
    let headers_json = serde_json::Value::Object(map).to_string();
    let body_str = body.map(|b| b.to_string());
    let promise = js_http(method, url, &headers_json, body_str, timeout_ms as f64);
    match wait(promise).await {
        Ok(val) => HttpRes {
            status: prop(&val, "status").as_f64().unwrap_or(0.0) as u16,
            ok: prop(&val, "ok").as_bool().unwrap_or(false),
            text: prop(&val, "text").as_string().unwrap_or_default(),
            error: prop(&val, "error").as_string().unwrap_or_default(),
        },
        Err(_) => HttpRes {
            status: 0,
            ok: false,
            text: String::new(),
            error: "network".into(),
        },
    }
}

pub fn oauth_take_result() -> Option<String> {
    js_oauth_take_result()
}

pub fn oauth_set_native_cb(cb: &Closure<dyn FnMut(String)>) {
    js_oauth_set_native_cb(cb);
}

/// Starts the provider redirect. On native the callback receives JSON `{provider, code, error}`.
pub async fn oauth_start(provider: &str, start_url: &str, native: bool) {
    let _ = wait(js_oauth_start(provider, start_url, native)).await;
}

pub async fn widget_update(json: &str) {
    let _ = wait(js_widget_update(json)).await;
}

pub async fn reminders_sync(challenge_json: &str, ledger_json: &str, today: &str) {
    let _ = wait(js_reminders_sync(challenge_json, ledger_json, today)).await;
}

pub fn preload_pose() {
    js_preload_pose();
}

pub fn recorder_start(
    update_cb: &Closure<dyn FnMut(String, f64)>,
    done_cb: &Closure<dyn FnMut(web_sys::Blob, f64)>,
    error_cb: &Closure<dyn FnMut(String)>,
) -> Promise {
    js_recorder_start(update_cb, done_cb, error_cb)
}
pub fn recorder_stop() {
    js_recorder_stop()
}
pub fn recorder_cancel() {
    js_recorder_cancel()
}

pub fn analyze_video(blob: &web_sys::Blob, mode: &str, known_duration_ms: f64, progress_cb: &Closure<dyn FnMut(f64)>) -> Promise {
    js_analyze_video(blob, mode, known_duration_ms, progress_cb)
}

pub fn card_render(svg: &str) -> Promise {
    js_card_render(svg)
}
pub fn card_share(filename: &str) -> Promise {
    js_card_share(filename)
}
pub fn card_download(filename: &str) -> bool {
    js_card_download(filename)
}
pub fn card_has_png() -> bool {
    js_card_has_png()
}
pub fn copy_text(text: &str) -> Promise {
    js_copy_text(text)
}
pub fn navigate(url: &str) {
    js_navigate(url)
}
