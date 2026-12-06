//! webapp 构建产物的内嵌静态服务（debug 模式运行时读盘，release 嵌入二进制）。

use axum::{
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../webapp/dist/"]
struct Assets;

/// SPA 静态资源处理：命中文件直接返回，未命中回退 index.html。
pub async fn static_handler(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };

    match Assets::get(path) {
        Some(content) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            ([(header::CONTENT_TYPE, mime.as_ref())], content.data).into_response()
        }
        None => match Assets::get("index.html") {
            Some(content) => ([(header::CONTENT_TYPE, "text/html")], content.data).into_response(),
            None => (
                StatusCode::NOT_FOUND,
                "webapp not built: run `npm --prefix webapp run build` first",
            )
                .into_response(),
        },
    }
}
