use std::fs::File;
use std::io::{self, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::stream;
use reqwest::{Body, Method};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use wonton_l10n::l10n;
use wonton_protocol::{FileFailure, FileId};

use super::offset::Offset;
use super::open::source_error;
use crate::files::FilesLink;
use crate::files::api::{Api, Problem, TUS_RESUMABLE, TUS_VERSION, checked, interrupted, pausable};
use crate::l10n::{CATALOG, language};

const CHUNK: usize = 256 * 1024;
/// 这么久读不走一块就算卡住了：本地代理的缓冲满了说明隧道不动了。
const STALL: Duration = Duration::from_secs(60);
/// 字节发完后等多久：最后一个 PATCH 的回答要等核心把文件放进 `transfers`，大文件跨文件系统要复制。
const PLACEMENT: Duration = Duration::from_secs(10 * 60);

/// 这次 PATCH 的动静：看门狗靠它判断卡没卡住。
struct Activity {
    last: Mutex<Instant>,
    finished: AtomicBool,
    /// 读原文件失败：这不是网络的问题，接着传也一样。
    failed: Mutex<Option<Problem>>,
}

impl Activity {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            last: Mutex::new(Instant::now()),
            finished: AtomicBool::new(false),
            failed: Mutex::new(None),
        })
    }

    fn touch(&self) {
        *self.last.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }

    async fn stalled(&self) {
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let idle = self
                .last
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .elapsed();
            let limit = if self.finished.load(Ordering::Relaxed) {
                PLACEMENT
            } else {
                STALL
            };
            if idle > limit {
                return;
            }
        }
    }
}

/// 问传到哪了，传完剩下的。
pub(super) async fn send(
    link: &Arc<FilesLink>,
    api: &Api,
    id: &str,
    file: &FileId,
    source: File,
) -> Result<(), Problem> {
    let at = Offset::query(api, file).await?;
    link.store.progress(id, at.offset);
    if at.complete() {
        return Ok(());
    }
    let total = at.length.ok_or_else(|| {
        Problem::Failed(
            FileFailure::Protocol,
            l10n!(CATALOG, language(), "files-upload-head-no-length"),
        )
    })?;
    let mut source = tokio::fs::File::from_std(source);
    source
        .seek(SeekFrom::Start(at.offset))
        .await
        .map_err(|e| source_error(&e))?;
    let activity = Activity::new();
    let remaining = total - at.offset;
    let body = body(
        link.clone(),
        id.to_owned(),
        source,
        at.offset,
        remaining,
        activity.clone(),
    );
    let request = api
        .stream(Method::PATCH, &Api::upload_path(file))
        .header(TUS_RESUMABLE, TUS_VERSION)
        .header("Upload-Offset", at.offset)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/offset+octet-stream",
        )
        .header(reqwest::header::CONTENT_LENGTH, remaining)
        .body(body);
    let sent = match tokio::select! {
        sent = request.send() => sent,
        () = activity.stalled() => {
            return Err(Problem::Interrupted(l10n!(
                CATALOG,
                language(),
                "files-upload-stalled"
            )));
        }
    } {
        Ok(sent) => sent,
        // 核心不读请求体就回 503 时连接先关，客户端可能先看到写失败：问一句进度，问出服务的毛病就照实说，
        // 别把这次说成等连接恢复。
        Err(error) => return Err(what_while_down(api, file, interrupted(error)).await),
    };
    let failed = activity
        .failed
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(failed) = failed {
        return Err(failed);
    }
    let response = tokio::select! {
        checked = checked(sent) => checked.map_err(pausable)?,
        () = activity.stalled() => {
            return Err(Problem::Interrupted(l10n!(
                CATALOG,
                language(),
                "files-upload-no-response"
            )));
        }
    };
    drop(response);
    Ok(())
}

fn body(
    link: Arc<FilesLink>,
    id: String,
    source: tokio::fs::File,
    start: u64,
    remaining: u64,
    activity: Arc<Activity>,
) -> Body {
    let state = (source, remaining, start);
    Body::wrap_stream(stream::unfold(
        state,
        move |(mut source, remaining, sent)| {
            let (link, id, activity) = (link.clone(), id.clone(), activity.clone());
            async move {
                if remaining == 0 {
                    return None;
                }
                let mut chunk = vec![0; usize::try_from(remaining).unwrap_or(CHUNK).min(CHUNK)];
                match source.read(&mut chunk).await {
                    Ok(read) if read > 0 => {
                        chunk.truncate(read);
                        let sent = sent + read as u64;
                        let remaining = remaining - read as u64;
                        link.store.progress(&id, sent);
                        activity.touch();
                        // 带 Content-Length 时 hyper 写完最后一块就不再要 body，走不到上面的 `remaining == 0`。
                        if remaining == 0 {
                            activity.finished.store(true, Ordering::Relaxed);
                        }
                        Some((Ok(chunk), (source, remaining, sent)))
                    }
                    Ok(_) => {
                        let short = io::Error::new(io::ErrorKind::UnexpectedEof, "source shrank");
                        *activity.failed.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(Problem::Failed(
                                FileFailure::LocalSourceUnavailable,
                                l10n!(CATALOG, language(), "files-upload-source-shrank"),
                            ));
                        Some((Err(short), (source, 0, sent)))
                    }
                    Err(e) => {
                        *activity.failed.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(source_error(&e));
                        Some((Err(e), (source, 0, sent)))
                    }
                }
            }
        },
    ))
}

/// 这次传不动时顺带问一句进度：问出服务的毛病（或者核心写明的失败）就照实说；答得上来、或者问也问不上，
/// 还是按原来的算。
async fn what_while_down(api: &Api, file: &FileId, problem: Problem) -> Problem {
    match Offset::query(api, file).await {
        Err(err @ Problem::ServicesDown(_)) | Err(err @ Problem::Failed(..)) => err,
        _ => problem,
    }
}
