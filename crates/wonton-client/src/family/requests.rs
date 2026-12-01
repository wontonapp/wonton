//! 加入请求：重取列表、同意、拒绝。

use std::sync::Arc;

use crate::plugins::api::READ_TIMEOUT;

use super::FamilyLink;
use super::rows::request_items;

impl FamilyLink {
    pub(super) fn refresh_requests(self: &Arc<Self>, loading: bool) {
        let link = Arc::clone(self);
        self.spawn(async move {
            if loading {
                link.view
                    .send_modify(|view| view.join_requests.loading = true);
            }
            let fetched = link.requests().await;
            link.view.send_modify(|view| {
                view.join_requests.loading = false;
                match fetched {
                    Ok(list) => {
                        view.join_requests.requests = request_items(list, &view.roles.roles);
                        view.join_requests.problem = None;
                    }
                    Err(problem) => view.join_requests.problem = Some(problem),
                }
            });
        });
    }

    pub(super) fn decide_request(self: &Arc<Self>, id: String, approve: bool) {
        let link = Arc::clone(self);
        self.spawn(async move {
            let done = async {
                let api = link.api()?;
                let decision = if approve { "approve" } else { "reject" };
                let segments = ["members", "join-requests", id.as_str(), decision];
                api.call_empty(reqwest::Method::POST, &segments, None::<&()>, READ_TIMEOUT)
                    .await
                    .map(drop)
            }
            .await;
            link.view.send_modify(|view| match done {
                Ok(()) => view.join_requests.problem = None,
                Err(problem) => view.join_requests.problem = Some(problem),
            });
            link.refresh(false);
        });
    }
}
