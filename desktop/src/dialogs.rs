use std::rc::Rc;

use windows_reactor::*;

use crate::app::{Action, DialogKind, DialogState, Field, Message, Root};
use crate::models::format_size;

pub fn render(root: &Root, dialog: &DialogState, context: &mut ViewContext<Root>) -> ContentDialog {
    let mut fields: Vec<View> = Vec::new();
    let mut confirmation = false;

    match &dialog.kind {
        DialogKind::NewFolder => {
            fields.push(text_box("目录名称", &dialog.text1, Field::Dialog1, context));
        }
        DialogKind::Rename => {
            if !dialog.text2.is_empty() {
                fields.push(muted_text(&format!("原路径：{}", dialog.text2)));
            }
            fields.push(text_box("新名称", &dialog.text1, Field::Dialog1, context));
        }
        DialogKind::Copy | DialogKind::Move | DialogKind::CrossCopy | DialogKind::CrossMove => {
            if matches!(dialog.kind, DialogKind::CrossCopy | DialogKind::CrossMove) {
                fields.push(choice_box(
                    "目标账号",
                    &dialog.choices,
                    dialog.choice,
                    Field::Dialog4,
                    context,
                ));
            }
            fields.push(text_box("目标目录", &dialog.text1, Field::Dialog1, context));
        }
        DialogKind::CrossDownload => {
            fields.push(choice_box(
                "目标账号",
                &dialog.choices,
                dialog.choice,
                Field::Dialog4,
                context,
            ));
            fields.push(text_box(
                "本地下载目录",
                &dialog.text1,
                Field::Dialog1,
                context,
            ));
        }
        DialogKind::Share => {
            fields.push(choice_box(
                "有效期",
                &dialog.choices,
                dialog.choice,
                Field::Dialog4,
                context,
            ));
            fields.push(text_box(
                "提取码（4 位字母/数字，留空自动生成）",
                &dialog.text2,
                Field::Dialog2,
                context,
            ));
            if !dialog.text3.is_empty() {
                fields.push(muted_text(&dialog.text3));
            }
        }
        DialogKind::ShareExpire => {
            fields.push(choice_box(
                "新有效期",
                &dialog.choices,
                dialog.choice,
                Field::Dialog4,
                context,
            ));
            if !dialog.text3.is_empty() {
                fields.push(muted_text(&dialog.text3));
            }
        }
        DialogKind::ShareResult => {
            fields.push(selectable_text(&format!("分享链接：{}", dialog.text1)));
            if !dialog.text2.is_empty() {
                fields.push(selectable_text(&format!("提取码：{}", dialog.text2)));
            }
            if !dialog.text3.is_empty() {
                fields.push(muted_text(&dialog.text3));
            }
        }
        DialogKind::UserProfile => {
            if let Some(account) = root.active_account() {
                fields.push(
                    TextBlock::new()
                        .text(format!(
                            "{} · {}",
                            account.display_name(),
                            account.vip_label()
                        ))
                        .font_size(18.0)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .into(),
                );
                fields.push(selectable_text(&format!("用户名：{}", account.username)));
                fields.push(selectable_text(&format!("UID：{}", account.uid)));
                if account.login_time > 0 {
                    if let Some(dt) = chrono::DateTime::from_timestamp(account.login_time, 0) {
                        fields.push(muted_text(&format!(
                            "登录时间：{}",
                            dt.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M")
                        )));
                    }
                }
                if let (Some(used), Some(total)) = (account.used_space, account.total_space) {
                    if total > 0 {
                        let pct = (used as f64 * 100.0 / total as f64).clamp(0.0, 100.0);
                        fields.push(
                            ProgressBar::new()
                                .value(pct)
                                .maximum(100.0)
                                .show_error(pct >= 90.0)
                                .into(),
                        );
                        fields.push(muted_text(&format!(
                            "已用空间：{} / {} ({pct:.1}%)",
                            format_size(used),
                            format_size(total)
                        )));
                    }
                }
            } else {
                fields.push(muted_text("当前未登录账号"));
            }
        }
        DialogKind::FilePreview => {
            fields.push(selectable_text(&format!("文件：{}", dialog.text1)));
            if !dialog.text2.is_empty() {
                fields.push(selectable_text(&format!("地址 / 路径：{}", dialog.text2)));
            }
            if !dialog.text3.is_empty() {
                fields.push(muted_text(&dialog.text3));
            }
        }
        DialogKind::Transfer => {
            fields.push(text_box(
                "分享链接（粘贴含提取码文本可自动识别）",
                &dialog.text1,
                Field::Dialog1,
                context,
            ));
            fields.push(text_box(
                "提取码（可选）",
                &dialog.text2,
                Field::Dialog2,
                context,
            ));
            if dialog.choices.len() > 1 {
                fields.push(choice_box(
                    "目标账号",
                    &dialog.choices,
                    dialog.choice,
                    Field::Dialog4,
                    context,
                ));
            }
            fields.push(text_box(
                "网盘保存路径",
                &dialog.text3,
                Field::Dialog3,
                context,
            ));
            fields.push(toggle("转存后自动下载到本地", dialog.checked, context));
            if dialog.checked {
                fields.push(text_box(
                    "本地下载目录（留空使用默认目录）",
                    &dialog.text4,
                    Field::Dialog4,
                    context,
                ));
            }
        }
        DialogKind::ShareDirectDownload => {
            fields.push(muted_text(
                "分享直下将自动借用网盘临时目录中转下载，下载完成后自动清理临时目录。",
            ));
            fields.push(text_box(
                "分享链接（粘贴含提取码文本可自动识别）",
                &dialog.text1,
                Field::Dialog1,
                context,
            ));
            fields.push(text_box(
                "提取码（可选）",
                &dialog.text2,
                Field::Dialog2,
                context,
            ));
            fields.push(text_box(
                "本地下载目录",
                &dialog.text3,
                Field::Dialog3,
                context,
            ));
        }
        DialogKind::NewSubscription | DialogKind::EditSubscription => {
            fields.push(text_box("订阅名称", &dialog.text1, Field::Dialog1, context));
            fields.push(text_box("分享链接", &dialog.text2, Field::Dialog2, context));
            fields.push(text_box(
                "提取码（编辑时留空可清除）",
                &dialog.text3,
                Field::Dialog3,
                context,
            ));
            fields.push(choice_box(
                "同步目标",
                &dialog.choices,
                dialog.choice,
                Field::Dialog4,
                context,
            ));
            if !dialog.choices3.is_empty() {
                fields.push(choice_box(
                    "目标账号",
                    &dialog.choices3,
                    dialog.choice3,
                    Field::DialogChoice3,
                    context,
                ));
            }
            if dialog.choice == 0 || dialog.choice == 2 {
                fields.push(text_box(
                    "网盘目标目录",
                    &dialog.text5,
                    Field::Dialog5,
                    context,
                ));
            }
            if dialog.choice == 1 || dialog.choice == 2 {
                fields.push(text_box(
                    "本地目标目录",
                    &dialog.text6,
                    Field::Dialog6,
                    context,
                ));
            }
            fields.push(choice_box(
                "调度方式",
                &dialog.choices2,
                dialog.choice2,
                Field::DialogChoice2,
                context,
            ));
            if dialog.choice2 != 3 {
                fields.push(text_box(
                    match dialog.choice2 {
                        1 => "每日执行时间（HH:MM）",
                        2 => "Cron 表达式（5 段，如 0 3 * * *）",
                        _ => "轮询间隔（秒，最少 600）",
                    },
                    &dialog.text4,
                    Field::Dialog4,
                    context,
                ));
            }
            fields.push(choice_box(
                "冲突策略",
                &dialog.choices4,
                dialog.choice4,
                Field::DialogChoice4,
                context,
            ));
            fields.push(multiline_box(
                "限定子路径（每行一条，空为全部）",
                &dialog.text7,
                Field::Dialog7,
                72.0,
                context,
            ));
            fields.push(multiline_box(
                "排除通配符（每行一条，如 *.tmp）",
                &dialog.text8,
                Field::Dialog8,
                72.0,
                context,
            ));
            fields.push(toggle(
                "分享者删除时同步删除目标副本",
                dialog.checked,
                context,
            ));
            fields.push(toggle2("启用订阅", dialog.checked2, context));
        }
        DialogKind::NewBackup => {
            fields.push(text_box("配置名称", &dialog.text1, Field::Dialog1, context));
            fields.push(choice_box(
                "备份方向",
                &dialog.choices,
                dialog.choice,
                Field::Dialog4,
                context,
            ));
            fields.push(text_box("本地路径", &dialog.text2, Field::Dialog2, context));
            fields.push(text_box("网盘路径", &dialog.text3, Field::Dialog3, context));
            fields.push(choice_box(
                "冲突策略",
                &dialog.choices3,
                dialog.choice3,
                Field::DialogChoice3,
                context,
            ));
            fields.push(choice_box(
                "轮询模式",
                &dialog.choices2,
                dialog.choice2,
                Field::DialogChoice2,
                context,
            ));
            fields.push(text_box(
                "轮询间隔（分钟）",
                &dialog.text4,
                Field::Dialog4,
                context,
            ));
            fields.push(text_box(
                "监听防抖（毫秒）",
                &dialog.text5,
                Field::Dialog5,
                context,
            ));
            fields.push(text_box(
                "包含扩展名（逗号分隔）",
                &dialog.text6,
                Field::Dialog6,
                context,
            ));
            fields.push(text_box(
                "排除扩展名（逗号分隔）",
                &dialog.text7,
                Field::Dialog7,
                context,
            ));
            fields.push(text_box(
                "排除目录（逗号分隔）",
                &dialog.text8,
                Field::Dialog8,
                context,
            ));
            fields.push(choice_box(
                "加密",
                &dialog.choices4,
                dialog.choice4,
                Field::DialogChoice4,
                context,
            ));
            fields.push(toggle("启用文件系统监听", dialog.checked, context));
            fields.push(toggle2("启用定时轮询", dialog.checked2, context));
        }
        DialogKind::EditBackup => {
            // 上游 v2.4.2 契约：路径、方向、加密创建后不可修改，仅编辑名称与冲突策略，
            // 避免运行中改名被策略校验拦截或覆盖已有配置。
            fields.push(muted_text(&format!(
                "方向：{}  |  本地：{}  |  网盘：{}",
                dialog.text6, dialog.text2, dialog.text3
            )));
            fields.push(muted_text(
                "目录、方向与加密方式创建后不可修改；如需变更请新建备份配置。",
            ));
            fields.push(text_box("配置名称", &dialog.text1, Field::Dialog1, context));
            fields.push(choice_box(
                "冲突策略",
                &dialog.choices3,
                dialog.choice3,
                Field::DialogChoice3,
                context,
            ));
        }
        DialogKind::UploadOptions => {
            fields.push(text_box(
                "网盘目标目录",
                &dialog.text1,
                Field::Dialog1,
                context,
            ));
            fields.push(choice_box(
                "上传冲突策略",
                &dialog.choices,
                dialog.choice,
                Field::Dialog4,
                context,
            ));
            fields.push(toggle("启用加密", dialog.checked, context));
            fields.push(toggle2(
                "跳过秒传（强制真实上传）",
                dialog.checked2,
                context,
            ));
        }
        DialogKind::CloudDownload => {
            fields.push(multiline_box(
                "下载链接（HTTP / 磁力 / ed2k）",
                &dialog.text1,
                Field::Dialog1,
                76.0,
                context,
            ));
            fields.push(text_box(
                "网盘保存路径",
                &dialog.text2,
                Field::Dialog2,
                context,
            ));
            fields.push(toggle("完成后自动下载到本地", dialog.checked, context));
            if dialog.checked {
                fields.push(text_box(
                    "本地下载目录（留空使用默认目录）",
                    &dialog.text3,
                    Field::Dialog3,
                    context,
                ));
            }
        }
        DialogKind::ImportKey => {
            fields.push(choice_box(
                "加密算法",
                &dialog.choices,
                dialog.choice,
                Field::Dialog4,
                context,
            ));
            fields.push(multiline_box(
                "密钥内容",
                &dialog.text1,
                Field::Dialog1,
                120.0,
                context,
            ));
        }
        DialogKind::ConfirmDeleteTask(kind, _) => {
            fields.push(
                TextBlock::new()
                    .text(if dialog.text1.is_empty() {
                        "确定删除该任务？"
                    } else {
                        &dialog.text1
                    })
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
            if matches!(
                kind,
                crate::models::TaskKind::Download | crate::models::TaskKind::Folder
            ) {
                fields.push(toggle(
                    "同时删除已下载的本地文件（未完成任务仅清理临时文件）",
                    dialog.checked,
                    context,
                ));
            }
        }
        DialogKind::ConfirmDeleteAccount(_) => {
            fields.push(
                TextBlock::new()
                    .text(&dialog.text1)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
            fields.push(toggle(
                "若该账号存在运行中任务则强制中止并删除",
                dialog.checked,
                context,
            ));
        }
        DialogKind::ConfirmDeleteFiles
        | DialogKind::ConfirmDeleteLocalFiles
        | DialogKind::ConfirmCancelShares
        | DialogKind::ConfirmCancelTransfer(_)
        | DialogKind::ConfirmCancelCloud(_)
        | DialogKind::ConfirmClearFailed(_)
        | DialogKind::ConfirmClearCompleted(_)
        | DialogKind::ConfirmDeleteSubscription(_)
        | DialogKind::ConfirmDeleteBackup(_)
        | DialogKind::ConfirmResetBackupSync(_)
        | DialogKind::ConfirmBackupCleanup
        | DialogKind::ConfirmDeleteCloud(_)
        | DialogKind::ConfirmDeleteKey
        | DialogKind::ConfirmResetRecommended
        | DialogKind::ConfirmCleanupTempDirs
        | DialogKind::ConfirmLogout => {
            confirmation = true;
        }
    }

    if confirmation || (!dialog.text1.is_empty() && fields.is_empty()) {
        fields.push(
            TextBlock::new()
                .text(if dialog.text1.is_empty() {
                    "确定继续？"
                } else {
                    &dialog.text1
                })
                .text_wrapping(TextWrapping::Wrap)
                .into(),
        );
    }

    let secondary = if dialog.secondary.is_empty() {
        "取消"
    } else {
        dialog.secondary.as_str()
    };

    let needs_scroll = fields.len() > 5;
    let body = StackPanel::new().spacing(10.0).children(fields);
    let content: View = if needs_scroll {
        ScrollView::new().max_height(500.0).content(body).into()
    } else {
        body.into()
    };

    ContentDialog::new()
        .title(&dialog.title)
        .primary_button_text(&dialog.primary)
        .secondary_button_text(secondary)
        .close_button_text("")
        .content(content)
        .is_open(true)
        .on_closed(
            context.callback(|result: ContentDialogResult| match result {
                ContentDialogResult::Primary => Message::Action(Action::DialogSubmit),
                _ => Message::Action(Action::DialogClose),
            }),
        )
}

fn muted_text(text: &str) -> View {
    TextBlock::new()
        .text(text)
        .font_size(12.0)
        .foreground(ThemeBrush::PrimaryText)
        .text_wrapping(TextWrapping::Wrap)
        .into()
}

fn selectable_text(text: &str) -> View {
    TextBlock::new()
        .text(text)
        .font_size(13.0)
        .text_wrapping(TextWrapping::Wrap)
        .is_text_selection_enabled(true)
        .into()
}

fn text_box(header: &str, value: &str, field: Field, context: &mut ViewContext<Root>) -> View {
    TextBox::new()
        .header(header)
        .text(value)
        .on_text_changed(
            context.callback(move |text: Rc<str>| Message::SetText(field, text.to_string())),
        )
        .into()
}

fn multiline_box(
    header: &str,
    value: &str,
    field: Field,
    height: f64,
    context: &mut ViewContext<Root>,
) -> View {
    TextBox::new()
        .header(header)
        .accepts_return(true)
        .text_wrapping(TextWrapping::Wrap)
        .height(height)
        .text(value)
        .on_text_changed(
            context.callback(move |text: Rc<str>| Message::SetText(field, text.to_string())),
        )
        .into()
}

fn choice_box(
    header: &str,
    choices: &[String],
    selected: usize,
    field: Field,
    context: &mut ViewContext<Root>,
) -> View {
    ComboBox::new()
        .header(header)
        .items_source(choices.to_vec())
        .selected_index(selected)
        .on_selection_changed(
            context.callback(move |index: Option<usize>| {
                Message::SetChoice(field, index.unwrap_or(0))
            }),
        )
        .into()
}

fn toggle(header: &str, value: bool, context: &mut ViewContext<Root>) -> View {
    ToggleSwitch::new()
        .header(header)
        .is_on(value)
        .on_toggled(context.callback(|value: bool| Message::SetBool(Field::Dialog4, value)))
        .into()
}

fn toggle2(header: &str, value: bool, context: &mut ViewContext<Root>) -> View {
    ToggleSwitch::new()
        .header(header)
        .is_on(value)
        .on_toggled(context.callback(|value: bool| Message::SetBool(Field::DialogBool2, value)))
        .into()
}
