use serde_json::Value;
use wonton_l10n::Arg;
use wonton_protocol::{AgentPermissionRequest, Answer, CardChoice, CardLine};

use super::super::file_results::human_size;
use super::draft::{Draft, choices};
use super::text::{arguments_line, emphasized, line};
use crate::files::share_fs::saving::{SaveTarget, StagedFile};
use crate::l10n;
use crate::plugin::languages::Languages;

/// 卸载插件。
pub fn uninstall(
    requester: &str,
    title: &str,
    delete_data: bool,
    arguments: &Value,
    langs: &Languages,
) -> Draft {
    let data = if delete_data {
        emphasized(l10n::text(langs, "chat-card-uninstall-purge", &[]))
    } else {
        line(l10n::text(langs, "chat-card-uninstall-keep", &[]))
    };
    Draft {
        title: l10n::text(
            langs,
            "chat-card-uninstall-title",
            &[("requester", requester.into()), ("title", title.into())],
        ),
        lines: vec![data],
        choices: choices(
            &l10n::text(langs, "chat-choice-uninstall", &[]),
            &l10n::text(langs, "chat-choice-cancel", &[]),
        ),
        scope: None,
        plugin_id: None,
        secret_inputs: Vec::new(),
        settings: None,
        category: Some(wonton_protocol::ConfirmationCategory::ToolCall {
            tool: wonton_protocol::ConfirmationTool {
                name: "wonton__uninstall_plugin".to_owned(),
                plugin_title: title.to_owned(),
                arguments: serde_json::to_string_pretty(arguments).expect("JSON value serializes"),
                impact: if delete_data {
                    wonton_protocol::ConfirmationToolImpact::Destructive {
                        target: Some(title.to_owned()),
                    }
                } else {
                    wonton_protocol::ConfirmationToolImpact::ChangesData
                },
                runs_as_root: false,
            },
        }),
        permissions: Vec::new(),
        devices: Vec::new(),
    }
}

/// Bot 想往主人的主面板钉页（ADR-0052）：标题和说明由工具给，按钮是同意和拒绝。
pub fn pin_main(title: String, note: String, allow: &str, deny: &str) -> Draft {
    Draft {
        title,
        lines: vec![line(note)],
        choices: choices(allow, deny),
        scope: None,
        plugin_id: None,
        secret_inputs: Vec::new(),
        settings: None,
        category: None,
        permissions: Vec::new(),
        devices: Vec::new(),
    }
}

/// Agent 自己的工具要动手（ADR-0035）：按钮是 Agent 给的选项，没有拒绝类选项时加一个“取消”。
pub fn agent_permission(
    requester: &str,
    request: &AgentPermissionRequest,
    langs: &Languages,
) -> Draft {
    let mut lines: Vec<_> = request.description.iter().map(line).collect();
    lines.extend(
        request
            .arguments
            .as_ref()
            .map(|args| arguments_line(args, langs)),
    );
    let mut buttons: Vec<_> = request
        .options
        .iter()
        .map(|option| CardChoice {
            answer: option.kind.answer(),
            label: option.name.clone(),
            choice_id: Some(option.choice_id.clone()),
        })
        .collect();
    if !buttons.iter().any(|button| button.answer == Answer::Reject) {
        buttons.push(CardChoice {
            answer: Answer::Reject,
            label: l10n::text(langs, "chat-choice-cancel", &[]),
            choice_id: None,
        });
    }
    Draft {
        title: l10n::text(
            langs,
            "chat-card-agent-title",
            &[
                ("requester", requester.into()),
                ("title", request.title.as_str().into()),
            ],
        ),
        lines,
        choices: buttons,
        scope: None,
        plugin_id: None,
        secret_inputs: Vec::new(),
        settings: None,
        category: None,
        permissions: Vec::new(),
        devices: Vec::new(),
    }
}

/// Bot 把文件存进共享文件夹（ADR-0027）。目标就是共享文件夹本身时没有更大的范围可选。
pub fn save_file(
    requester: &str,
    files: &[StagedFile],
    target: &SaveTarget,
    langs: &Languages,
) -> Draft {
    const LISTED: usize = 10;
    let folder = target.folder();
    let mut lines: Vec<CardLine> = files
        .iter()
        .take(LISTED)
        .map(|file| {
            line(format!(
                "· {}",
                l10n::text(
                    langs,
                    "chat-card-save-file",
                    &[
                        ("name", file.name.as_str().into()),
                        ("size", human_size(file.size).into()),
                    ],
                )
            ))
        })
        .collect();
    if files.len() > LISTED {
        lines.push(line(l10n::text(
            langs,
            "chat-card-save-more",
            &[("count", Arg::from((files.len() - LISTED) as u64))],
        )));
    }
    if files.len() > 1 {
        let total: u64 = files.iter().map(|file| file.size).sum();
        lines.push(line(l10n::text(
            langs,
            "chat-card-save-total",
            &[("total", human_size(total).into())],
        )));
    }
    lines.push(emphasized(l10n::text(
        langs,
        "chat-card-save-unreviewed",
        &[],
    )));
    let mut buttons = vec![CardChoice {
        answer: Answer::Approve,
        label: l10n::text(
            langs,
            "chat-card-save-allow",
            &[("folder", folder.as_str().into())],
        ),
        choice_id: None,
    }];
    if !target.dirs.is_empty() {
        buttons.push(CardChoice {
            answer: Answer::ApproveWider,
            label: l10n::text(
                langs,
                "chat-card-save-allow",
                &[("folder", target.share.as_str().into())],
            ),
            choice_id: None,
        });
    }
    buttons.push(CardChoice {
        answer: Answer::Reject,
        label: l10n::text(langs, "chat-choice-deny", &[]),
        choice_id: None,
    });
    Draft {
        title: l10n::text(
            langs,
            "chat-card-save-title",
            &[
                ("requester", requester.into()),
                ("count", Arg::from(files.len() as u64)),
                ("folder", folder.into()),
            ],
        ),
        lines,
        choices: buttons,
        scope: None,
        plugin_id: None,
        secret_inputs: Vec::new(),
        settings: None,
        category: None,
        permissions: Vec::new(),
        devices: Vec::new(),
    }
}
