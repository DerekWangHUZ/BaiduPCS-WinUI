use std::rc::Rc;

use windows_reactor::*;

use crate::app::{Action, DialogKind, DialogState, Field, Message, Root};

pub fn render(
    _root: &Root,
    dialog: &DialogState,
    context: &mut ViewContext<Root>,
) -> ContentDialog {
    let mut fields: Vec<View> = Vec::new();
    let mut confirmation = false;

    match &dialog.kind {
        DialogKind::NewFolder => {
            fields.push(text_box("目录名称", &dialog.text1, Field::Dialog1, context));
        }
        DialogKind::Rename => {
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
            fields.push(text_box(
                "有效期（天，-1 为永久）",
                &dialog.text1,
                Field::Dialog1,
                context,
            ));
            if dialog.text3 != "expire" {
                fields.push(text_box(
                    "提取码（留空自动生成）",
                    &dialog.text2,
                    Field::Dialog2,
                    context,
                ));
                if !dialog.text3.is_empty() {
                    fields.push(
                        TextBlock::new()
                            .text(&dialog.text3)
                            .font_size(12.0)
                            .foreground(ThemeBrush::PrimaryText)
                            .into(),
                    );
                }
            }
        }
        DialogKind::Transfer => {
            fields.push(text_box("分享链接", &dialog.text1, Field::Dialog1, context));
            fields.push(text_box("提取码", &dialog.text2, Field::Dialog2, context));
            fields.push(text_box("保存路径", &dialog.text3, Field::Dialog3, context));
            fields.push(toggle("转存后自动下载", dialog.checked, context));
        }
        DialogKind::NewSubscription => {
            fields.push(text_box("订阅名称", &dialog.text1, Field::Dialog1, context));
            fields.push(text_box("分享链接", &dialog.text2, Field::Dialog2, context));
            fields.push(text_box("提取码", &dialog.text3, Field::Dialog3, context));
            fields.push(choice_box(
                "同步目标",
                &dialog.choices,
                dialog.choice,
                Field::Dialog4,
                context,
            ));
            fields.push(choice_box(
                "目标账号",
                &dialog.choices3,
                dialog.choice3,
                Field::DialogChoice3,
                context,
            ));
            fields.push(text_box(
                "网盘目标目录",
                &dialog.text5,
                Field::Dialog5,
                context,
            ));
            fields.push(text_box(
                "本地目标目录",
                &dialog.text6,
                Field::Dialog6,
                context,
            ));
            fields.push(choice_box(
                "调度方式",
                &dialog.choices2,
                dialog.choice2,
                Field::DialogChoice2,
                context,
            ));
            fields.push(text_box(
                "间隔秒数 / 每日 HH:MM / Cron 表达式",
                &dialog.text4,
                Field::Dialog4,
                context,
            ));
            fields.push(choice_box(
                "冲突策略",
                &dialog.choices4,
                dialog.choice4,
                Field::DialogChoice4,
                context,
            ));
            fields.push(text_box(
                "限定子路径（逗号分隔，空为全部）",
                &dialog.text7,
                Field::Dialog7,
                context,
            ));
            fields.push(text_box(
                "排除通配符（逗号/换行分隔）",
                &dialog.text8,
                Field::Dialog8,
                context,
            ));
            fields.push(toggle(
                "分享者删除时同步删除目标副本",
                dialog.checked,
                context,
            ));
            fields.push(toggle2("启用订阅", dialog.checked2, context));
        }
        DialogKind::EditSubscription => {
            fields.push(text_box("订阅名称", &dialog.text1, Field::Dialog1, context));
            fields.push(text_box("分享链接", &dialog.text2, Field::Dialog2, context));
            fields.push(text_box("提取码", &dialog.text3, Field::Dialog3, context));
            fields.push(choice_box(
                "同步目标",
                &dialog.choices,
                dialog.choice,
                Field::Dialog4,
                context,
            ));
            fields.push(choice_box(
                "目标账号",
                &dialog.choices3,
                dialog.choice3,
                Field::DialogChoice3,
                context,
            ));
            fields.push(text_box(
                "网盘目标目录",
                &dialog.text5,
                Field::Dialog5,
                context,
            ));
            fields.push(text_box(
                "本地目标目录",
                &dialog.text6,
                Field::Dialog6,
                context,
            ));
            fields.push(choice_box(
                "调度方式",
                &dialog.choices2,
                dialog.choice2,
                Field::DialogChoice2,
                context,
            ));
            fields.push(text_box(
                "间隔秒数 / 每日 HH:MM / Cron 表达式",
                &dialog.text4,
                Field::Dialog4,
                context,
            ));
            fields.push(choice_box(
                "冲突策略",
                &dialog.choices4,
                dialog.choice4,
                Field::DialogChoice4,
                context,
            ));
            fields.push(text_box(
                "限定子路径（逗号分隔）",
                &dialog.text7,
                Field::Dialog7,
                context,
            ));
            fields.push(text_box(
                "排除通配符（逗号/换行分隔）",
                &dialog.text8,
                Field::Dialog8,
                context,
            ));
            fields.push(toggle(
                "分享者删除时同步删除目标副本",
                dialog.checked,
                context,
            ));
            fields.push(toggle2("启用订阅", dialog.checked2, context));
        }
        DialogKind::NewBackup | DialogKind::EditBackup => {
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
            fields.push(text_box(
                "轮询间隔（分钟）",
                &dialog.text4,
                Field::Dialog4,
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
            fields.push(text_box("下载链接", &dialog.text1, Field::Dialog1, context));
            fields.push(text_box("保存路径", &dialog.text2, Field::Dialog2, context));
            fields.push(toggle("完成后自动下载到本地", dialog.checked, context));
        }
        DialogKind::ImportKey => {
            fields.push(
                TextBox::new()
                    .header("密钥内容")
                    .accepts_return(true)
                    .text_wrapping(TextWrapping::Wrap)
                    .height(140.0)
                    .text(&dialog.text1)
                    .on_text_changed(context.callback(|text: Rc<str>| {
                        Message::SetText(Field::Dialog1, text.to_string())
                    }))
                    .into(),
            );
        }
        DialogKind::ConfirmDeleteFiles
        | DialogKind::ConfirmDeleteAccount(_)
        | DialogKind::ConfirmCancelShares
        | DialogKind::ConfirmDeleteTask(_, _)
        | DialogKind::ConfirmDeleteSubscription(_)
        | DialogKind::ConfirmDeleteBackup(_)
        | DialogKind::ConfirmResetBackupSync(_)
        | DialogKind::ConfirmBackupCleanup
        | DialogKind::ConfirmDeleteCloud(_)
        | DialogKind::ConfirmDeleteKey => {
            confirmation = true;
        }
    }

    if confirmation || !dialog.text1.is_empty() && fields.is_empty() {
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

    ContentDialog::new()
        .title(&dialog.title)
        .primary_button_text(&dialog.primary)
        .secondary_button_text(secondary)
        .close_button_text("")
        .content(StackPanel::new().spacing(10.0).children(fields))
        .is_open(true)
        .on_closed(
            context.callback(|result: ContentDialogResult| match result {
                ContentDialogResult::Primary => Message::Action(Action::DialogSubmit),
                _ => Message::Action(Action::DialogClose),
            }),
        )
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
