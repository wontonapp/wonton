//! tusd 回话的读法：状态、响应头、整体读回的响应体，以及取进度和错误值。

use super::*;

pub(in crate::gateway) struct Answer {
    pub(in crate::gateway) status: StatusCode,
    pub(in crate::gateway) headers: hyper::HeaderMap,
    pub(in crate::gateway) body: Vec<u8>,
}

impl Answer {
    pub(in crate::gateway) async fn read(response: Response<hyper::body::Incoming>) -> Self {
        let (parts, body) = response.into_parts();
        Self {
            status: parts.status,
            headers: parts.headers,
            body: body.collect().await.unwrap().to_bytes().to_vec(),
        }
    }

    pub(in crate::gateway) fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", |v| v.to_str().unwrap())
    }

    pub(in crate::gateway) fn offset(&self) -> u64 {
        self.header("upload-offset").parse().unwrap()
    }
}
