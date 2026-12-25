use std::rc::Rc;

use windows_reactor::*;

use crate::app::{
    is_active, is_completed_status, is_failed_status, is_pausable, is_resumable, is_waiting_status,
    Action, Field, Message, Page, Root, SettingField, TaskFilter,
};
use crate::models::{
    format_eta, format_iso_time, format_size, format_speed, AccountSummary, FileItem, LocalEntry,
    ShareRecord, TaskItem, TaskKind,
};

const MUTED: f64 = 12.0;

pub fn main_view(root: &Root, context: &mut ViewContext<Root>) -> View {
    let current = root.page;
    let items = Page::ALL
        .iter()
        .map(|page| {
            NavigationViewItem::new()
                .content(page.title())
                .tag(page.tag())
                .icon(page.icon())
                .is_selected(*page == current)
                .into()
        })
        .collect::<Vec<View>>();

    let selected = nav_selected(root, context);
    let content = Grid::new()
        .rows([GridLength::Auto, GridLength::STAR])
        .children((
            header_view(root, context),
            Border::new()
                .grid_row(1)
                .padding(24.0)
                .content(scroll_page(root, context)),
        ));

    NavigationView::new()
        .pane_title("BaiduPCS-WinUI")
        .menu_items(items)
        .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
        .is_settings_visible(false)
        .pane_display_mode(NavigationViewPaneDisplayMode::Auto)
        .on_selected_tag_changed(selected)
        .content(content)
        .into()
}

fn nav_selected(
    _root: &Root,
    context: &mut ViewContext<Root>,
) -> impl IntoPayloadCallback<Option<Rc<str>>> + 'static {
    context.callback(|tag: Option<Rc<str>>| {
        Message::Action(Action::Navigate(Page::from_tag(
            tag.as_deref().unwrap_or("files"),
        )))
    })
}

fn header_view(root: &Root, context: &mut ViewContext<Root>) -> View {
    let names: Vec<String> = root
        .accounts
        .iter()
        .map(|account| format!("{} · {}", account.display_name(), account.vip_label()))
        .collect();
    let uids: Vec<u64> = root.accounts.iter().map(|account| account.uid).collect();
    let selected = root
        .accounts
        .iter()
        .position(|account| Some(account.uid) == root.active_uid);
    let account_picker = ComboBox::new()
        .width(280.0)
        .items_source(names)
        .selected_index(selected)
        .on_selection_changed(context.callback(move |index: Option<usize>| {
            let uid = index.and_then(|index| uids.get(index).copied());
            match uid {
                Some(uid) => Message::Action(Action::SwitchAccount(uid)),
                None => Message::Action(Action::RefreshSummary),
            }
        }));

    let dl_failed = if root.summary.download.failed > 0 {
        format!("（失败 {}）", root.summary.download.failed)
    } else {
        String::new()
    };
    let up_failed = if root.summary.upload.failed > 0 {
        format!("（失败 {}）", root.summary.upload.failed)
    } else {
        String::new()
    };
    let summary = format!(
        "下载 {} · {}{}   上传 {} · {}{}",
        progress_label(&root.summary.download),
        format_speed(root.summary.download.speed),
        dl_failed,
        progress_label(&root.summary.upload),
        format_speed(root.summary.upload.speed),
        up_failed,
    );

    let readonly_badge: View = if root.readonly {
        TextBlock::new()
            .grid_column(1)
            .text("只读模式")
            .font_size(MUTED)
            .font_weight(FontWeight::SEMI_BOLD)
            .foreground(ThemeBrush::SystemCritical)
            .vertical_alignment(VerticalAlignment::Center)
            .into()
    } else {
        Grid::new().grid_column(1).into()
    };

    let header_actions = StackPanel::new()
        .grid_column(2)
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            Button::new()
                .content("账号信息")
                .on_click(context.message(Message::Action(Action::ShowProfile))),
            Button::new()
                .content("添加账号")
                .on_click(context.message(Message::Action(Action::ShowLogin))),
            Button::new()
                .content("退出")
                .on_click(context.message(Message::Action(Action::Logout))),
        ));

    let mut rows_children: Vec<View> = vec![
        Grid::new()
            .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
            .column_spacing(12.0)
            .children((account_picker, readonly_badge, header_actions))
            .into(),
        TextBlock::new()
            .text(summary)
            .font_size(MUTED)
            .foreground(ThemeBrush::PrimaryText)
            .text_wrapping(TextWrapping::Wrap)
            .into(),
    ];

    if root.settings.ui_quick_bar && root.accounts.len() > 1 {
        let pills: Vec<View> = root
            .accounts
            .iter()
            .map(|account| {
                let uid = account.uid;
                let active = Some(uid) == root.active_uid;
                let label = if active {
                    format!("● {}", account.display_name())
                } else {
                    account.display_name().to_string()
                };
                Button::new()
                    .content(label)
                    .on_click(
                        context.callback(move |_| Message::Action(Action::SwitchAccount(uid))),
                    )
                    .into()
            })
            .collect();
        rows_children.push(
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(6.0)
                .children(pills)
                .into(),
        );
    }

    Border::new()
        .padding(Thickness::new(24.0, 10.0, 24.0, 10.0))
        .background(ThemeBrush::CardBackground)
        .content(StackPanel::new().spacing(6.0).children(rows_children))
        .into()
}

fn progress_label(summary: &crate::models::TransferSummary) -> String {
    if summary.remaining == 0 && summary.scanning {
        return "扫描中".into();
    }
    if summary.remaining == 0 {
        return "空闲".into();
    }
    if summary.active == 0 {
        format!("{} 个已暂停", summary.remaining)
    } else if summary.total_bytes > 0 {
        format!(
            "{}/{} 个 · {}%",
            summary.active,
            summary.remaining,
            summary.done_bytes.saturating_mul(100) / summary.total_bytes.max(1)
        )
    } else {
        format!("{} 个任务", summary.active)
    }
}

fn scroll_page(root: &Root, context: &mut ViewContext<Root>) -> View {
    let page = match root.page {
        Page::Files => files_page(root, context),
        Page::Local => local_page(root, context),
        Page::Downloads => tasks_page(root, context, TaskKind::Download),
        Page::Uploads => tasks_page(root, context, TaskKind::Upload),
        Page::Transfers => tasks_page(root, context, TaskKind::Transfer),
        Page::ShareSync => share_sync_page(root, context),
        Page::AutoBackup => autobackup_page(root, context),
        Page::CloudDl => cloud_page(root, context),
        Page::Shares => shares_page(root, context),
        Page::Settings => settings_page(root, context),
        Page::Login => login_view(root, context),
    };
    ScrollView::new().content(page).into()
}

fn page_header(title: &str, subtitle: impl AsRef<str>, actions: impl Into<View>) -> View {
    Border::new()
        .padding(Thickness::new(0.0, 0.0, 0.0, 16.0))
        .content(
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .children((
                    StackPanel::new().spacing(4.0).children((
                        TextBlock::new()
                            .text(title)
                            .font_size(28.0)
                            .font_weight(FontWeight::SEMI_BOLD),
                        TextBlock::new()
                            .text(subtitle)
                            .font_size(MUTED)
                            .foreground(ThemeBrush::PrimaryText)
                            .text_wrapping(TextWrapping::Wrap),
                    )),
                    Border::new()
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(actions),
                )),
        )
        .into()
}

fn notice_view(root: &Root, context: &mut ViewContext<Root>) -> View {
    match &root.notice {
        Some(notice) => InfoBar::new()
            .is_open(true)
            .is_closable(true)
            .severity(if notice.error {
                InfoBarSeverity::Error
            } else {
                InfoBarSeverity::Success
            })
            .title(if notice.error {
                "操作失败"
            } else {
                "提示"
            })
            .message(&notice.text)
            .on_closed(context.message(Message::Action(Action::DismissNotice)))
            .into(),
        None => Grid::new().height(0.0).into(),
    }
}

fn empty_state(text: &str) -> View {
    Border::new()
        .padding(40.0)
        .content(
            TextBlock::new()
                .text(text)
                .font_size(14.0)
                .foreground(ThemeBrush::PrimaryText)
                .horizontal_alignment(HorizontalAlignment::Center),
        )
        .into()
}

fn table_header_lengths(columns: &[(&str, GridLength)]) -> View {
    let mut grid = Grid::new()
        .column_spacing(10.0)
        .columns(columns.iter().map(|(_, len)| *len));
    let children: Vec<View> = columns
        .iter()
        .enumerate()
        .map(|(index, (label, _))| {
            TextBlock::new()
                .grid_column(index as i32)
                .text(*label)
                .font_size(MUTED)
                .font_weight(FontWeight::SEMI_BOLD)
                .foreground(ThemeBrush::PrimaryText)
                .into()
        })
        .collect();
    grid = grid.children(children);
    Border::new()
        .padding(Thickness::new(10.0, 8.0, 10.0, 8.0))
        .background(ThemeBrush::SolidBackground)
        .content(grid)
        .into()
}

fn row_border(content: View, menu: Option<Menu>) -> View {
    let view: View = Border::new()
        .padding(Thickness::new(10.0, 6.0, 10.0, 6.0))
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
        .content(content)
        .into();
    match menu {
        Some(menu) => view.menu(menu),
        None => view,
    }
}

fn file_menu(
    item: &FileItem,
    index: usize,
    has_multi_account: bool,
    context: &mut ViewContext<Root>,
) -> Menu {
    let mut items = Vec::new();
    if item.is_dir() {
        items.push(MenuItem::item("open", "打开目录"));
    } else {
        items.push(MenuItem::item("preview", "预览 / 播放"));
    }
    items.push(MenuItem::item("download", "下载"));
    items.push(MenuItem::item("rename", "重命名"));
    items.push(MenuItem::item("copy", "复制到…"));
    items.push(MenuItem::item("move", "移动到…"));
    items.push(MenuItem::item("share", "分享"));
    if has_multi_account {
        items.push(MenuItem::separator("sep_cross"));
        items.push(MenuItem::item("cross_copy", "跨账号复制"));
        items.push(MenuItem::item("cross_move", "跨账号移动"));
        items.push(MenuItem::item("cross_download", "用其他账号下载"));
    }
    items.push(MenuItem::separator("sep"));
    items.push(MenuItem::item("delete", "删除"));

    Menu::new(
        items,
        context.callback(move |key: Key| {
            let action = match key.as_str().unwrap_or_default() {
                "open" => Action::FileOpen(index),
                "preview" => Action::FilePreviewRow(index),
                "download" => Action::FileDownloadRow(index),
                "rename" => Action::FileRenameRow(index),
                "copy" => Action::FileCopyRow(index),
                "move" => Action::FileMoveRow(index),
                "share" => Action::FileShareRow(index),
                "cross_copy" => Action::FileCrossCopyRow(index),
                "cross_move" => Action::FileCrossMoveRow(index),
                "cross_download" => Action::FileCrossDownloadRow(index),
                "delete" => Action::FileDeleteRow(index),
                _ => Action::Refresh,
            };
            Message::Action(action)
        }),
    )
}

fn sort_label(label: &str, active: bool, desc: bool) -> String {
    if active {
        format!("{label} {}", if desc { "↓" } else { "↑" })
    } else {
        label.to_string()
    }
}

fn files_page(root: &Root, context: &mut ViewContext<Root>) -> View {
    let toolbar = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            Button::new()
                .content("刷新")
                .on_click(context.message(Message::Action(Action::Refresh))),
            Button::new()
                .content("新建目录")
                .on_click(context.message(Message::Action(Action::FileNewFolder))),
            Button::new()
                .content("上传文件")
                .on_click(context.message(Message::Action(Action::FileUpload))),
            Button::new()
                .content("上传文件夹")
                .on_click(context.message(Message::Action(Action::FileUploadFolder))),
            Button::new()
                .content("转存")
                .on_click(context.message(Message::Action(Action::TransferAdd))),
            Button::new()
                .content("分享直下")
                .on_click(context.message(Message::Action(Action::ShareDirectAdd))),
        ));

    let mut crumbs: Vec<View> = Vec::new();
    crumbs.push(
        Button::new()
            .content("根目录")
            .on_click(context.message(Message::Action(Action::FileDir("/".into()))))
            .into(),
    );
    let mut accumulated = String::new();
    for segment in root.file_dir.split('/').filter(|part| !part.is_empty()) {
        accumulated.push('/');
        accumulated.push_str(segment);
        let target = accumulated.clone();
        crumbs.push(
            TextBlock::new()
                .text("/")
                .vertical_alignment(VerticalAlignment::Center)
                .into(),
        );
        crumbs.push(
            Button::new()
                .content(segment)
                .on_click(context.message(Message::Action(Action::FileDir(target))))
                .into(),
        );
    }
    if root.file_searching {
        crumbs.push(
            TextBlock::new()
                .text(format!("  ·  搜索：{}", root.file_search))
                .font_size(13.0)
                .font_weight(FontWeight::SEMI_BOLD)
                .vertical_alignment(VerticalAlignment::Center)
                .into(),
        );
    }
    let path: View = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(4.0)
        .children(crumbs)
        .into();

    let search = TextBox::new()
        .width(220.0)
        .placeholder_text("搜索网盘文件")
        .text(&root.file_search)
        .on_text_changed(
            context.callback(|text: Rc<str>| Message::SetText(Field::FileSearch, text.to_string())),
        );
    let search_actions = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(6.0)
        .children((
            search,
            Button::new()
                .content("搜索")
                .on_click(context.message(Message::Action(Action::FileSearch))),
            Button::new()
                .content("清除")
                .on_click(context.message(Message::Action(Action::FileClearSearch))),
        ));

    let browse_row = Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(12.0)
        .children((path, search_actions.grid_column(1)));

    let mut controls_row_children: Vec<View> = vec![
        CheckBox::new()
            .content("全选")
            .min_width(0.0)
            .is_checked(!root.files.is_empty() && root.file_selected.len() == root.files.len())
            .on_click(context.message(Message::Action(Action::FileToggleSelectAll)))
            .into(),
        Button::new()
            .content(sort_label("名称", root.file_sort == "name", root.file_desc))
            .is_enabled(!root.file_searching)
            .on_click(context.message(Message::Action(Action::FileSort("name".into()))))
            .into(),
        Button::new()
            .content(sort_label("时间", root.file_sort == "time", root.file_desc))
            .is_enabled(!root.file_searching)
            .on_click(context.message(Message::Action(Action::FileSort("time".into()))))
            .into(),
        Button::new()
            .content(sort_label("大小", root.file_sort == "size", root.file_desc))
            .is_enabled(!root.file_searching)
            .on_click(context.message(Message::Action(Action::FileSort("size".into()))))
            .into(),
        TextBlock::new()
            .text(format!(
                "{} 项 · 已选 {}",
                root.file_total,
                root.file_selected.len()
            ))
            .font_size(MUTED)
            .vertical_alignment(VerticalAlignment::Center)
            .into(),
    ];

    if root.file_dir != "/" && !root.file_searching {
        controls_row_children.insert(
            1,
            Button::new()
                .content("上级")
                .on_click(context.message(Message::Action(Action::FileUp)))
                .into(),
        );
    }

    let controls_row = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children(controls_row_children);

    let batch_bar: View = if root.file_selected.is_empty() {
        Grid::new().height(0.0).into()
    } else {
        let mut batch_buttons: Vec<View> = vec![
            Button::new()
                .content("下载")
                .on_click(context.message(Message::Action(Action::FileDownload)))
                .into(),
            Button::new()
                .content("分享")
                .on_click(context.message(Message::Action(Action::FileShare)))
                .into(),
            Button::new()
                .content("复制")
                .on_click(context.message(Message::Action(Action::FileCopy)))
                .into(),
            Button::new()
                .content("移动")
                .on_click(context.message(Message::Action(Action::FileMove)))
                .into(),
            Button::new()
                .content("删除")
                .on_click(context.message(Message::Action(Action::FileDelete)))
                .into(),
        ];
        if root.accounts.len() > 1 {
            batch_buttons.push(
                Button::new()
                    .content("跨账号复制")
                    .on_click(context.message(Message::Action(Action::FileCrossCopy)))
                    .into(),
            );
            batch_buttons.push(
                Button::new()
                    .content("跨账号移动")
                    .on_click(context.message(Message::Action(Action::FileCrossMove)))
                    .into(),
            );
            batch_buttons.push(
                Button::new()
                    .content("其他账号下载")
                    .on_click(context.message(Message::Action(Action::FileCrossDownload)))
                    .into(),
            );
        }
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children(batch_buttons)
            .into()
    };

    let table = file_table(root, context);
    let body = if root.file_loading {
        empty_state("正在加载文件列表…")
    } else if let Some(error) = &root.file_error {
        empty_state(&format!("加载失败：{error}"))
    } else if root.files.is_empty() {
        empty_state(if root.file_searching {
            "没有匹配的文件"
        } else {
            "此目录为空"
        })
    } else {
        table
    };

    let load_more: View = if root.file_has_more {
        Border::new()
            .padding(Thickness::new(0.0, 8.0, 0.0, 0.0))
            .horizontal_alignment(HorizontalAlignment::Center)
            .content(
                Button::new()
                    .content("加载更多")
                    .on_click(context.message(Message::Action(Action::FileLoadMore))),
            )
            .into()
    } else {
        Grid::new().height(0.0).into()
    };

    StackPanel::new()
        .spacing(10.0)
        .children((
            page_header("网盘管理", "浏览、搜索并管理当前账号的网盘文件", toolbar),
            notice_view(root, context),
            browse_row,
            controls_row,
            batch_bar,
            Border::new()
                .corner_radius(8.0)
                .border_brush(ThemeBrush::CardStroke)
                .border_thickness(1.0)
                .content(StackPanel::new().children((
                    table_header_lengths(&[
                        ("", GridLength::Pixel(36.0)),
                        ("名称", GridLength::STAR),
                        ("大小", GridLength::Pixel(88.0)),
                        ("修改时间", GridLength::Pixel(132.0)),
                        ("操作", GridLength::Pixel(236.0)),
                    ]),
                    body,
                ))),
            load_more,
        ))
        .into()
}

fn file_table(root: &Root, context: &mut ViewContext<Root>) -> View {
    let files = Rc::new(root.files.clone());
    let selected = root.file_selected.clone();
    let has_multi_account = root.accounts.len() > 1;
    let revision = root.generation;
    let files_key = Rc::clone(&files);
    let rows: Vec<View> = files
        .iter()
        .enumerate()
        .map(|(index, item)| {
            file_row(
                item,
                index,
                selected.contains(&item.fs_id),
                has_multi_account,
                context,
            )
        })
        .collect();
    let source = VirtualSource::new(
        revision,
        files.len(),
        move |index| {
            format!(
                "file-{}-{}",
                files_key.get(index).map(|f| f.fs_id).unwrap_or(0),
                revision
            )
        },
        move |index| {
            rows.get(index)
                .cloned()
                .unwrap_or_else(|| empty_state("数据项不存在"))
        },
    );
    ItemsRepeater::new().virtual_source(source).into()
}

fn file_row(
    item: &FileItem,
    index: usize,
    checked: bool,
    has_multi_account: bool,
    context: &mut ViewContext<Root>,
) -> View {
    let enc_prefix = if item.is_any_encrypted() {
        "[加密] "
    } else {
        ""
    };
    let label = if item.is_dir() {
        format!("📁 {enc_prefix}{}", item.display_name())
    } else {
        format!("📄 {enc_prefix}{}", item.display_name())
    };
    let name: View = HyperlinkButton::new()
        .content(label)
        .on_click(context.callback(move |_| Message::Action(Action::FileOpen(index))))
        .into();

    let size = if item.is_dir() {
        "—".to_string()
    } else {
        format_size(item.display_size())
    };
    let modified = format_timestamp(item.server_mtime);
    let mut row_btns: Vec<View> = vec![
        Button::new()
            .content("下载")
            .on_click(context.callback(move |_| Message::Action(Action::FileDownloadRow(index))))
            .into(),
        Button::new()
            .content("改名")
            .is_enabled(!item.is_any_encrypted())
            .on_click(context.callback(move |_| Message::Action(Action::FileRenameRow(index))))
            .into(),
        Button::new()
            .content("分享")
            .on_click(context.callback(move |_| Message::Action(Action::FileShareRow(index))))
            .into(),
    ];
    if !item.is_dir() {
        row_btns.push(
            Button::new()
                .content("预览")
                .on_click(context.callback(move |_| Message::Action(Action::FilePreviewRow(index))))
                .into(),
        );
    }
    let actions = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(4.0)
        .children(row_btns);
    let content = Grid::new()
        .columns([
            GridLength::Pixel(36.0),
            GridLength::STAR,
            GridLength::Pixel(88.0),
            GridLength::Pixel(132.0),
            GridLength::Pixel(236.0),
        ])
        .column_spacing(10.0)
        .children((
            CheckBox::new()
                .min_width(0.0)
                .is_checked(checked)
                .on_click(context.callback(move |_| Message::Action(Action::FileToggle(index)))),
            Border::new()
                .grid_column(1)
                .vertical_alignment(VerticalAlignment::Center)
                .content(name),
            TextBlock::new()
                .grid_column(2)
                .text(size)
                .vertical_alignment(VerticalAlignment::Center),
            TextBlock::new()
                .grid_column(3)
                .text(modified)
                .font_size(MUTED)
                .vertical_alignment(VerticalAlignment::Center),
            Border::new()
                .grid_column(4)
                .vertical_alignment(VerticalAlignment::Center)
                .content(actions),
        ));
    row_border(
        content.into(),
        Some(file_menu(item, index, has_multi_account, context)),
    )
}

fn local_page(root: &Root, context: &mut ViewContext<Root>) -> View {
    let mut toolbar_items: Vec<View> = vec![
        Button::new()
            .content("上级")
            .on_click(context.message(Message::Action(Action::LocalUp)))
            .into(),
        Button::new()
            .content("刷新")
            .on_click(context.message(Message::Action(Action::Refresh)))
            .into(),
    ];
    if !root.local_selected.is_empty() {
        toolbar_items.push(
            Button::new()
                .content(format!("删除 ({})", root.local_selected.len()))
                .on_click(context.message(Message::Action(Action::LocalDelete)))
                .into(),
        );
        toolbar_items.push(
            Button::new()
                .content("上传选中")
                .on_click(context.message(Message::Action(Action::LocalUploadSelected)))
                .into(),
        );
    }
    let toolbar = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children(toolbar_items);

    let sort_row = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            CheckBox::new()
                .content("全选")
                .min_width(0.0)
                .is_checked(
                    !root.local_entries.is_empty()
                        && root.local_selected.len() == root.local_entries.len(),
                )
                .on_click(context.message(Message::Action(Action::LocalToggleSelectAll))),
            Button::new()
                .content(sort_label(
                    "名称",
                    root.local_sort == "name",
                    root.local_desc,
                ))
                .on_click(context.message(Message::Action(Action::LocalSort("name".into())))),
            Button::new()
                .content(sort_label(
                    "大小",
                    root.local_sort == "size",
                    root.local_desc,
                ))
                .on_click(context.message(Message::Action(Action::LocalSort("size".into())))),
            Button::new()
                .content(sort_label(
                    "修改时间",
                    root.local_sort == "updated_at",
                    root.local_desc,
                ))
                .on_click(context.message(Message::Action(Action::LocalSort("updated_at".into())))),
            TextBlock::new()
                .text(if root.local_path.is_empty() {
                    "默认下载目录".to_string()
                } else {
                    root.local_path.clone()
                })
                .font_size(MUTED)
                .is_text_selection_enabled(true)
                .vertical_alignment(VerticalAlignment::Center),
        ));

    let body = if root.local_loading {
        empty_state("正在读取本地目录…")
    } else if let Some(error) = &root.local_error {
        empty_state(&format!("读取失败：{error}"))
    } else if root.local_entries.is_empty() {
        empty_state("此目录为空")
    } else {
        local_table(root, context)
    };

    let load_more: View = if root.local_has_more {
        Border::new()
            .padding(Thickness::new(0.0, 8.0, 0.0, 0.0))
            .horizontal_alignment(HorizontalAlignment::Center)
            .content(
                Button::new()
                    .content("加载更多")
                    .on_click(context.message(Message::Action(Action::LocalLoadMore))),
            )
            .into()
    } else {
        Grid::new().height(0.0).into()
    };

    StackPanel::new()
        .spacing(10.0)
        .children((
            page_header(
                "本地文件",
                "管理下载目录中的本地文件：浏览、排序、预览打开或删除",
                toolbar,
            ),
            notice_view(root, context),
            sort_row,
            Border::new()
                .corner_radius(8.0)
                .border_brush(ThemeBrush::CardStroke)
                .border_thickness(1.0)
                .content(StackPanel::new().children((
                    table_header_lengths(&[
                        ("", GridLength::Pixel(36.0)),
                        ("名称", GridLength::STAR),
                        ("大小", GridLength::Pixel(96.0)),
                        ("修改时间", GridLength::Pixel(140.0)),
                        ("操作", GridLength::Pixel(90.0)),
                    ]),
                    body,
                ))),
            load_more,
        ))
        .into()
}

fn local_table(root: &Root, context: &mut ViewContext<Root>) -> View {
    let entries = Rc::new(root.local_entries.clone());
    let selected = root.local_selected.clone();
    let revision = root.generation;
    let key_entries = Rc::clone(&entries);
    let rows: Vec<View> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| local_row(entry, index, selected.contains(&entry.id), context))
        .collect();
    let source = VirtualSource::new(
        revision,
        entries.len(),
        move |index| {
            format!(
                "local-{index}-{revision}-{}",
                key_entries.get(index).map(|e| e.id.as_str()).unwrap_or("")
            )
        },
        move |index| {
            rows.get(index)
                .cloned()
                .unwrap_or_else(|| empty_state("数据项不存在"))
        },
    );
    ItemsRepeater::new().virtual_source(source).into()
}

fn local_row(
    entry: &LocalEntry,
    index: usize,
    checked: bool,
    context: &mut ViewContext<Root>,
) -> View {
    let label = if entry.is_dir() {
        format!("📁 {}", entry.name)
    } else {
        format!("📄 {}", entry.name)
    };
    let name = HyperlinkButton::new()
        .content(label)
        .on_click(context.callback(move |_| Message::Action(Action::LocalOpen(index))));
    let size = entry.size.map(format_size).unwrap_or_else(|| "—".into());
    let action_btn: View = if entry.is_dir() {
        Button::new()
            .content("进入")
            .on_click(context.callback(move |_| Message::Action(Action::LocalOpen(index))))
            .into()
    } else {
        Button::new()
            .content("打开")
            .on_click(context.callback(move |_| Message::Action(Action::LocalPreview(index))))
            .into()
    };
    let content = Grid::new()
        .columns([
            GridLength::Pixel(36.0),
            GridLength::STAR,
            GridLength::Pixel(96.0),
            GridLength::Pixel(140.0),
            GridLength::Pixel(90.0),
        ])
        .column_spacing(10.0)
        .children((
            CheckBox::new()
                .min_width(0.0)
                .is_checked(checked)
                .on_click(context.callback(move |_| Message::Action(Action::LocalToggle(index)))),
            Border::new()
                .grid_column(1)
                .vertical_alignment(VerticalAlignment::Center)
                .content(name),
            TextBlock::new()
                .grid_column(2)
                .text(size)
                .vertical_alignment(VerticalAlignment::Center),
            TextBlock::new()
                .grid_column(3)
                .text(format_iso_time(&entry.updated_at))
                .font_size(MUTED)
                .vertical_alignment(VerticalAlignment::Center),
            Border::new()
                .grid_column(4)
                .vertical_alignment(VerticalAlignment::Center)
                .content(action_btn),
        ));
    row_border(content.into(), None)
}

fn tasks_page(root: &Root, context: &mut ViewContext<Root>, kind: TaskKind) -> View {
    let (title, subtitle, tasks) = match kind {
        TaskKind::Download => (
            "下载管理",
            "查看文件与文件夹下载进度、暂停继续、删除任务并打开本地目录",
            &root.downloads,
        ),
        TaskKind::Upload => (
            "上传管理",
            "管理上传队列、批量操作与失败任务",
            &root.uploads,
        ),
        TaskKind::Transfer => (
            "转存管理",
            "从分享链接转存到网盘或直接下载到本地",
            &root.transfers,
        ),
        TaskKind::Folder => ("文件夹下载", "文件夹下载任务", &root.downloads),
    };
    let mut toolbar_btns: Vec<View> = vec![Button::new()
        .content("刷新")
        .on_click(context.message(Message::Action(Action::Refresh)))
        .into()];
    match kind {
        TaskKind::Download | TaskKind::Folder => {
            toolbar_btns.push(
                Button::new()
                    .content("全部暂停")
                    .on_click(context.message(Message::Action(Action::TaskBatchPause(kind))))
                    .into(),
            );
            toolbar_btns.push(
                Button::new()
                    .content("全部继续")
                    .on_click(context.message(Message::Action(Action::TaskBatchResume(kind))))
                    .into(),
            );
            toolbar_btns.push(
                Button::new()
                    .content("打开下载目录")
                    .on_click(context.message(Message::Action(Action::TaskOpenFolder)))
                    .into(),
            );
        }
        TaskKind::Upload => {
            toolbar_btns.push(
                Button::new()
                    .content("全部暂停")
                    .on_click(context.message(Message::Action(Action::TaskBatchPause(kind))))
                    .into(),
            );
            toolbar_btns.push(
                Button::new()
                    .content("全部继续")
                    .on_click(context.message(Message::Action(Action::TaskBatchResume(kind))))
                    .into(),
            );
        }
        TaskKind::Transfer => {
            toolbar_btns.push(
                Button::new()
                    .content("新建转存")
                    .on_click(context.message(Message::Action(Action::TransferAdd)))
                    .into(),
            );
            toolbar_btns.push(
                Button::new()
                    .content("分享直下")
                    .on_click(context.message(Message::Action(Action::ShareDirectAdd)))
                    .into(),
            );
        }
    }
    toolbar_btns.push(
        Button::new()
            .content("清除已完成")
            .on_click(context.message(Message::Action(Action::TaskClearCompleted(kind))))
            .into(),
    );
    toolbar_btns.push(
        Button::new()
            .content("清除失败")
            .on_click(context.message(Message::Action(Action::TaskClearFailed(kind))))
            .into(),
    );
    let toolbar = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(6.0)
        .children(toolbar_btns);

    let active_count = tasks.iter().filter(|t| is_active(&t.status)).count();
    let waiting_count = tasks
        .iter()
        .filter(|t| is_waiting_status(&t.status))
        .count();
    let completed_count = tasks
        .iter()
        .filter(|t| is_completed_status(&t.status))
        .count();
    let failed_count = tasks.iter().filter(|t| is_failed_status(&t.status)).count();

    let filters = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(6.0)
        .children((
            filter_button(
                &format!("全部 ({})", tasks.len()),
                TaskFilter::All,
                root.task_filter,
                context,
            ),
            filter_button(
                &format!("进行中 ({active_count})"),
                TaskFilter::Active,
                root.task_filter,
                context,
            ),
            filter_button(
                &format!("等待/暂停 ({waiting_count})"),
                TaskFilter::Waiting,
                root.task_filter,
                context,
            ),
            filter_button(
                &format!("已完成 ({completed_count})"),
                TaskFilter::Completed,
                root.task_filter,
                context,
            ),
            filter_button(
                &format!("失败 ({failed_count})"),
                TaskFilter::Failed,
                root.task_filter,
                context,
            ),
        ));

    let sort_bar: View = if kind == TaskKind::Download {
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(6.0)
            .children((
                TextBlock::new()
                    .text("排序：")
                    .font_size(MUTED)
                    .vertical_alignment(VerticalAlignment::Center),
                Button::new()
                    .content(sort_label(
                        "状态",
                        root.task_sort == "status",
                        root.task_desc,
                    ))
                    .on_click(context.message(Message::Action(Action::TaskSort("status".into())))),
                Button::new()
                    .content(sort_label(
                        "创建时间",
                        root.task_sort == "created_at",
                        root.task_desc,
                    ))
                    .on_click(
                        context.message(Message::Action(Action::TaskSort("created_at".into()))),
                    ),
                Button::new()
                    .content(sort_label("名称", root.task_sort == "name", root.task_desc))
                    .on_click(context.message(Message::Action(Action::TaskSort("name".into())))),
                Button::new()
                    .content(sort_label("大小", root.task_sort == "size", root.task_desc))
                    .on_click(context.message(Message::Action(Action::TaskSort("size".into())))),
                Button::new()
                    .content(sort_label(
                        "进度",
                        root.task_sort == "progress",
                        root.task_desc,
                    ))
                    .on_click(
                        context.message(Message::Action(Action::TaskSort("progress".into()))),
                    ),
                Button::new()
                    .content(sort_label(
                        "速度",
                        root.task_sort == "speed",
                        root.task_desc,
                    ))
                    .on_click(context.message(Message::Action(Action::TaskSort("speed".into())))),
            ))
            .into()
    } else {
        Grid::new().height(0.0).into()
    };

    let filtered: Vec<TaskItem> = tasks
        .iter()
        .filter(|task| match root.task_filter {
            TaskFilter::All => true,
            TaskFilter::Active => is_active(&task.status),
            TaskFilter::Waiting => is_waiting_status(&task.status),
            TaskFilter::Completed => is_completed_status(&task.status),
            TaskFilter::Failed => is_failed_status(&task.status),
        })
        .cloned()
        .collect();
    let body = if filtered.is_empty() {
        empty_state("暂无任务")
    } else {
        task_table(filtered, kind, context)
    };
    let detail = value_detail(root.task_detail.as_ref(), "任务详情");
    StackPanel::new()
        .spacing(10.0)
        .children((
            page_header(title, subtitle, toolbar),
            notice_view(root, context),
            filters,
            sort_bar,
            Border::new()
                .corner_radius(8.0)
                .border_brush(ThemeBrush::CardStroke)
                .border_thickness(1.0)
                .content(
                    StackPanel::new().children((
                        Border::new()
                            .padding(Thickness::new(12.0, 8.0, 12.0, 8.0))
                            .background(ThemeBrush::CardBackground)
                            .content(
                                Grid::new()
                                    .columns([
                                        GridLength::STAR,
                                        GridLength::Pixel(90.0),
                                        GridLength::Pixel(220.0),
                                        GridLength::Pixel(110.0),
                                    ])
                                    .column_spacing(10.0)
                                    .children((
                                        TextBlock::new().text("名称").font_size(MUTED),
                                        TextBlock::new()
                                            .grid_column(1)
                                            .text("状态")
                                            .font_size(MUTED),
                                        TextBlock::new()
                                            .grid_column(2)
                                            .text("进度")
                                            .font_size(MUTED),
                                        TextBlock::new()
                                            .grid_column(3)
                                            .text(if kind == TaskKind::Transfer {
                                                "文件数"
                                            } else {
                                                "速度 / ETA"
                                            })
                                            .font_size(MUTED),
                                    )),
                            ),
                        body,
                    )),
                ),
            detail,
        ))
        .into()
}

fn value_detail(value: Option<&serde_json::Value>, title: &str) -> View {
    let Some(value) = value else {
        return Grid::new().height(0.0).into();
    };
    let text = serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string());
    section_card(
        title,
        TextBlock::new()
            .text(text)
            .font_size(12.0)
            .text_wrapping(TextWrapping::Wrap)
            .is_text_selection_enabled(true),
    )
}

fn filter_button(
    label: &str,
    filter: TaskFilter,
    current: TaskFilter,
    context: &mut ViewContext<Root>,
) -> View {
    Button::new()
        .content(if current == filter {
            format!("● {label}")
        } else {
            label.to_string()
        })
        .on_click(context.callback(move |_| Message::Action(Action::TaskFilterChanged(filter))))
        .into()
}

fn task_table(tasks: Vec<TaskItem>, kind: TaskKind, context: &mut ViewContext<Root>) -> View {
    let tasks = Rc::new(tasks);
    let revision = tasks.len() as u64 + 1;
    let key_tasks = Rc::clone(&tasks);
    let rows: Vec<View> = tasks
        .iter()
        .map(|task| task_row(task, kind, context))
        .collect();
    let source = VirtualSource::new(
        revision,
        tasks.len(),
        move |index| {
            key_tasks
                .get(index)
                .map(|task| format!("{}:{}", task.id, task.status))
                .unwrap_or_else(|| index.to_string())
        },
        move |index| {
            rows.get(index)
                .cloned()
                .unwrap_or_else(|| empty_state("任务不存在"))
        },
    );
    ItemsRepeater::new().virtual_source(source).into()
}

fn task_row(task: &TaskItem, page_kind: TaskKind, context: &mut ViewContext<Root>) -> View {
    let kind = task.effective_kind(page_kind);
    let active = is_active(&task.status);
    let pausable = is_pausable(&task.status);
    let resumable = is_resumable(&task.status);
    let completed = is_completed_status(&task.status);
    let failed = is_failed_status(&task.status);
    let id = task.id.clone();

    let mut badges = Vec::new();
    if task.is_folder {
        badges.push("[文件夹]");
    }
    if task.is_encrypted {
        badges.push("[加密]");
    }
    if task.is_rapid_upload {
        badges.push("[秒传]");
    }
    if task.is_share_direct_download {
        badges.push("[直下]");
    }
    let display_title = if badges.is_empty() {
        task.name.clone()
    } else {
        format!("{} {}", badges.join(" "), task.name)
    };

    let progress = ProgressBar::new()
        .value(task.progress)
        .maximum(100.0)
        .show_error(failed)
        .show_paused(task.status == "paused");
    let progress_subtext = if kind == TaskKind::Transfer {
        if task.total_count > 0 {
            format!(
                "{:.0}% · {}/{} 个文件",
                task.progress, task.transferred_count, task.total_count
            )
        } else {
            format!("{:.0}%", task.progress)
        }
    } else if task.is_folder && task.total_files > 0 {
        let skipped = if task.skipped_count > 0 {
            format!("（跳过 {}）", task.skipped_count)
        } else {
            String::new()
        };
        format!(
            "{:.1}% · {}/{} 文件{skipped}",
            task.progress, task.completed_files, task.total_files
        )
    } else {
        format!(
            "{:.1}% · {} / {}",
            task.progress,
            format_size(task.done_bytes),
            format_size(task.total_bytes)
        )
    };
    let progress_info = StackPanel::new().spacing(4.0).children((
        progress,
        TextBlock::new()
            .text(progress_subtext)
            .font_size(11.0)
            .foreground(ThemeBrush::PrimaryText),
    ));
    let speed = if kind == TaskKind::Transfer {
        if task.total_count > 0 {
            format!("{}/{} 文件", task.transferred_count, task.total_count)
        } else {
            "—".into()
        }
    } else {
        format!(
            "{}\n{}",
            format_speed(task.speed),
            format_eta(task.done_bytes, task.total_bytes, task.speed)
        )
    };

    let mut actions: Vec<View> = Vec::new();
    if kind != TaskKind::Transfer {
        if pausable {
            actions.push(
                Button::new()
                    .content("暂停")
                    .on_click(context.callback({
                        let id = id.clone();
                        move |_| Message::Action(Action::TaskPause(kind, id.clone()))
                    }))
                    .into(),
            );
        } else if resumable {
            actions.push(
                Button::new()
                    .content(if failed { "重试" } else { "继续" })
                    .on_click(context.callback({
                        let id = id.clone();
                        move |_| Message::Action(Action::TaskResume(kind, id.clone()))
                    }))
                    .into(),
            );
        }
    } else if active {
        actions.push(
            Button::new()
                .content("取消")
                .on_click(context.callback({
                    let id = id.clone();
                    move |_| Message::Action(Action::TaskCancelTransfer(id.clone()))
                }))
                .into(),
        );
    }
    if completed && matches!(kind, TaskKind::Download | TaskKind::Folder) {
        actions.push(
            Button::new()
                .content("打开文件夹")
                .on_click(context.callback({
                    let id = id.clone();
                    move |_| Message::Action(Action::TaskOpenLocal(kind, id.clone()))
                }))
                .into(),
        );
    }
    if kind == TaskKind::Upload {
        actions.push(
            Button::new()
                .content("定位网盘")
                .on_click(context.callback({
                    let id = id.clone();
                    move |_| Message::Action(Action::TaskOpenRemote(kind, id.clone()))
                }))
                .into(),
        );
    }
    if kind == TaskKind::Folder {
        actions.push(
            Button::new()
                .content("跳过明细")
                .on_click(context.callback({
                    let id = id.clone();
                    move |_| Message::Action(Action::TaskSkipped(kind, id.clone()))
                }))
                .into(),
        );
    }
    actions.push(
        Button::new()
            .content("详情")
            .on_click(context.callback({
                let id = id.clone();
                move |_| Message::Action(Action::TaskDetail(kind, id.clone()))
            }))
            .into(),
    );
    actions.push(
        Button::new()
            .content("删除")
            .on_click(context.callback({
                let id = id.clone();
                move |_| Message::Action(Action::TaskDelete(kind, id.clone()))
            }))
            .into(),
    );
    if task.status == "scanning" && kind == TaskKind::Folder {
        actions.push(
            Button::new()
                .content("取消扫描")
                .on_click(context.callback({
                    let id = id.clone();
                    move |_| Message::Action(Action::TaskScanCancel(kind, id.clone()))
                }))
                .into(),
        );
    }

    let action_panel: View = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(4.0)
        .children(actions)
        .into();
    let content = Grid::new()
        .rows([GridLength::Auto, GridLength::Auto])
        .columns([
            GridLength::STAR,
            GridLength::Pixel(90.0),
            GridLength::Pixel(220.0),
            GridLength::Pixel(110.0),
        ])
        .column_spacing(10.0)
        .row_spacing(6.0)
        .children((
            StackPanel::new().spacing(2.0).children((
                TextBlock::new()
                    .text(display_title)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .text_trimming(TextTrimming::CharacterEllipsis),
                TextBlock::new()
                    .text(task.detail.clone())
                    .font_size(11.0)
                    .foreground(if failed {
                        ThemeBrush::SystemCritical
                    } else {
                        ThemeBrush::PrimaryText
                    })
                    .text_trimming(TextTrimming::CharacterEllipsis),
            )),
            TextBlock::new()
                .grid_column(1)
                .text(task_status_label(&task.status))
                .vertical_alignment(VerticalAlignment::Center),
            Border::new().grid_column(2).content(progress_info),
            TextBlock::new()
                .grid_column(3)
                .text(speed)
                .font_size(MUTED)
                .vertical_alignment(VerticalAlignment::Center),
            Border::new()
                .grid_row(1)
                .grid_column(0)
                .grid_column_span(4)
                .content(action_panel),
        ));
    row_border(content.into(), None)
}

fn task_status_label(status: &str) -> &'static str {
    match status {
        "pending" | "waiting" => "等待中",
        "queued" => "排队中",
        "checking_share" => "解析分享",
        "checking_rapid" => "校验秒传",
        "downloading" => "下载中",
        "uploading" => "上传中",
        "transferring" => "转存中",
        "scanning" => "扫描中",
        "encrypting" => "加密中",
        "decrypting" => "解密中",
        "cleaning" => "清理中",
        "paused" => "已暂停",
        "completed" | "finished" | "success" => "已完成",
        "transferred" => "已转存",
        "rapid_upload_success" => "秒传完成",
        "failed" | "error" => "失败",
        "transfer_failed" => "转存失败",
        "download_failed" => "下载失败",
        "cancelled" => "已取消",
        _ => "未知",
    }
}

fn share_sync_page(root: &Root, context: &mut ViewContext<Root>) -> View {
    let toolbar = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            Button::new()
                .content("新建订阅")
                .on_click(context.message(Message::Action(Action::SubscriptionAdd))),
            Button::new()
                .content("刷新")
                .on_click(context.message(Message::Action(Action::Refresh))),
        ));
    let body = if root.subscriptions.is_empty() {
        empty_state("暂无分享订阅")
    } else {
        let list: Vec<View> = root
            .subscriptions
            .iter()
            .enumerate()
            .map(|(index, sub)| subscription_row(sub, index, context))
            .collect();
        Border::new()
            .corner_radius(8.0)
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(1.0)
            .content(StackPanel::new().children(list))
            .into()
    };
    let runs: Vec<View> = root
        .subscription_runs
        .iter()
        .filter(|run| {
            let needle = root.subscription_run_filter.trim().to_ascii_lowercase();
            needle.is_empty()
                || serde_json::to_string(run)
                    .unwrap_or_default()
                    .to_ascii_lowercase()
                    .contains(&needle)
        })
        .map(|run| {
            let run_id = run
                .get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string();
            let status = run
                .get("status")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("unknown");
            let started = run
                .get("started_at")
                .and_then(serde_json::Value::as_i64)
                .map(format_timestamp)
                .or_else(|| {
                    run.get("started_at")
                        .and_then(serde_json::Value::as_str)
                        .map(format_iso_time)
                })
                .unwrap_or_else(|| "—".into());
            let total = run.get("total_count").and_then(serde_json::Value::as_u64).unwrap_or(0);
            let added = run.get("added_count").and_then(serde_json::Value::as_u64).unwrap_or(0);
            let modified = run.get("modified_count").and_then(serde_json::Value::as_u64).unwrap_or(0);
            let failed = run.get("failed_count").and_then(serde_json::Value::as_u64).unwrap_or(0);
            let excluded = run.get("excluded_count").and_then(serde_json::Value::as_u64).unwrap_or(0);
            let summary = format!(
                "{started} · {} · 共 {total} 项（新增 {added} / 修改 {modified} / 失败 {failed} / 排除 {excluded}）",
                task_status_label(status)
            );
            row_border(
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(8.0)
                    .children((
                        TextBlock::new()
                            .text(summary)
                            .font_size(12.0)
                            .text_wrapping(TextWrapping::Wrap)
                            .vertical_alignment(VerticalAlignment::Center),
                        Button::new()
                            .grid_column(1)
                            .content("文件明细")
                            .is_enabled(!run_id.is_empty())
                            .on_click(context.callback(move |_| {
                                Message::Action(Action::SubscriptionRunItems(run_id.clone()))
                            })),
                    ))
                    .into(),
                None,
            )
        })
        .collect();
    let run_items_view: View = if root.subscription_run_items_for.is_none() {
        Grid::new().height(0.0).into()
    } else {
        let item_rows: Vec<View> = root
            .subscription_run_items
            .iter()
            .map(|item| {
                let path = item
                    .get("relative_path")
                    .or_else(|| item.get("path"))
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default();
                let action = item
                    .get("action")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("-");
                let status = item
                    .get("status")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("-");
                let reason = item
                    .get("error")
                    .or_else(|| item.get("reason"))
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default();
                let line = if reason.is_empty() {
                    format!("[{action} / {status}] {path}")
                } else {
                    format!("[{action} / {status}] {path} — {reason}")
                };
                row_border(
                    TextBlock::new()
                        .text(line)
                        .font_size(12.0)
                        .text_wrapping(TextWrapping::Wrap)
                        .into(),
                    None,
                )
            })
            .collect();
        section_card(
            "运行文件明细",
            if item_rows.is_empty() {
                empty_state("本轮无文件动作明细")
            } else {
                Border::new()
                    .corner_radius(8.0)
                    .border_brush(ThemeBrush::CardStroke)
                    .border_thickness(1.0)
                    .content(StackPanel::new().children(item_rows))
                    .into()
            },
        )
    };
    let runs_view: View = if root.subscription_runs_for.is_none() {
        Grid::new().height(0.0).into()
    } else {
        section_card(
            "运行历史",
            StackPanel::new().spacing(8.0).children((
                TextBox::new()
                    .header("筛选（状态 / 时间 / 关键词）")
                    .text(&root.subscription_run_filter)
                    .on_text_changed(context.callback(|text: Rc<str>| {
                        Message::SetText(Field::SubscriptionRunFilter, text.to_string())
                    })),
                if runs.is_empty() {
                    empty_state("暂无运行记录")
                } else {
                    Border::new()
                        .corner_radius(8.0)
                        .border_brush(ThemeBrush::CardStroke)
                        .border_thickness(1.0)
                        .content(StackPanel::new().children(runs))
                        .into()
                },
            )),
        )
    };
    StackPanel::new()
        .spacing(12.0)
        .children((
            page_header(
                "分享同步",
                "订阅分享链接，按固定间隔、每日或 Cron 计划自动同步到网盘或本地",
                toolbar,
            ),
            notice_view(root, context),
            body,
            runs_view,
            run_items_view,
        ))
        .into()
}

fn subscription_row(
    sub: &serde_json::Value,
    _index: usize,
    context: &mut ViewContext<Root>,
) -> View {
    let id = sub
        .get("id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    let name = sub
        .get("name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("未命名订阅")
        .to_string();
    let url = sub
        .get("share_url")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    let enabled = sub
        .get("enabled")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    let link_invalid = sub
        .get("link_invalid")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let owner = sub
        .get("owner_uid")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let targets = sub
        .get("targets")
        .and_then(serde_json::Value::as_array)
        .map(|targets| targets.len())
        .unwrap_or(0);
    let poll = schedule_text(sub);
    let target_id = id.clone();
    let toggle_id = id.clone();
    let trigger_id = id.clone();
    let resume_id = id.clone();
    let scan_id = id.clone();
    let edit_id = id.clone();
    let runs_id = id.clone();
    let targets_text = sub
        .get("targets")
        .and_then(serde_json::Value::as_array)
        .map(|targets| {
            targets
                .iter()
                .map(
                    |target| match target.get("kind").and_then(serde_json::Value::as_str) {
                        Some("netdisk") => format!(
                            "网盘 {}",
                            target
                                .get("remote_path")
                                .and_then(serde_json::Value::as_str)
                                .unwrap_or("/")
                        ),
                        Some("local") => format!(
                            "本地 {}",
                            target
                                .get("local_path")
                                .and_then(serde_json::Value::as_str)
                                .unwrap_or_default()
                        ),
                        _ => "未知目标".into(),
                    },
                )
                .collect::<Vec<_>>()
                .join(" · ")
        })
        .unwrap_or_default();
    let conflict_label = match sub
        .get("conflict_strategy")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("overwrite")
    {
        "skip" => "跳过",
        "auto_rename" | "versioned" => "自动重命名",
        _ => "覆盖",
    };
    let rules = format!(
        "冲突 {conflict_label} · 删除同步 {} · 排除 {} 条",
        if sub
            .get("delete_missing")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        {
            "开"
        } else {
            "关"
        },
        sub.get("exclude_patterns")
            .and_then(serde_json::Value::as_array)
            .map(Vec::len)
            .unwrap_or(0)
    );
    let mut action_btns: Vec<View> = vec![
        ToggleSwitch::new()
            .min_width(0.0)
            .is_on(enabled)
            .on_toggled(context.callback(move |value: bool| {
                Message::Action(Action::SubscriptionToggle(toggle_id.clone(), value))
            }))
            .into(),
        Button::new()
            .content("立即同步")
            .on_click(context.callback(move |_| {
                Message::Action(Action::SubscriptionTrigger(trigger_id.clone()))
            }))
            .into(),
    ];
    if link_invalid {
        action_btns.push(
            Button::new()
                .content("已更新链接，恢复")
                .on_click(context.callback(move |_| {
                    Message::Action(Action::SubscriptionResume(resume_id.clone()))
                }))
                .into(),
        );
    }
    action_btns.push(
        Button::new()
            .content("编辑")
            .on_click(
                context
                    .callback(move |_| Message::Action(Action::SubscriptionEdit(edit_id.clone()))),
            )
            .into(),
    );
    action_btns.push(
        Button::new()
            .content("运行历史")
            .on_click(
                context
                    .callback(move |_| Message::Action(Action::SubscriptionRuns(runs_id.clone()))),
            )
            .into(),
    );
    action_btns.push(
        Button::new()
            .content("取消扫描")
            .on_click(context.callback(move |_| {
                Message::Action(Action::SubscriptionCancelScan(scan_id.clone()))
            }))
            .into(),
    );
    action_btns.push(
        Button::new()
            .content("删除")
            .on_click(
                context.callback(move |_| {
                    Message::Action(Action::SubscriptionDelete(target_id.clone()))
                }),
            )
            .into(),
    );

    // 两行布局：信息区自适应占满宽度，操作栏独占第二行，彻底避免任何按钮被裁切。
    let content = Grid::new()
        .rows([GridLength::Auto, GridLength::Auto])
        .columns([GridLength::Pixel(260.0), GridLength::STAR])
        .column_spacing(12.0)
        .row_spacing(8.0)
        .children((
            StackPanel::new().spacing(2.0).children((
                TextBlock::new()
                    .text(if link_invalid {
                        format!("[链接失效] {name}")
                    } else {
                        name
                    })
                    .font_weight(FontWeight::SEMI_BOLD)
                    .foreground(if link_invalid {
                        ThemeBrush::SystemCritical
                    } else {
                        ThemeBrush::PrimaryText
                    }),
                TextBlock::new()
                    .text(format!("UID {owner} · {targets} 个目标"))
                    .font_size(MUTED)
                    .foreground(ThemeBrush::PrimaryText),
                TextBlock::new()
                    .text(targets_text)
                    .font_size(11.0)
                    .foreground(ThemeBrush::PrimaryText)
                    .text_trimming(TextTrimming::CharacterEllipsis),
            )),
            StackPanel::new().grid_column(1).spacing(2.0).children((
                TextBlock::new()
                    .text(url)
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .is_text_selection_enabled(true),
                TextBlock::new()
                    .text(poll)
                    .font_size(MUTED)
                    .foreground(ThemeBrush::PrimaryText),
                TextBlock::new().text(rules).font_size(11.0),
            )),
            StackPanel::new()
                .grid_row(1)
                .grid_column(0)
                .grid_column_span(2)
                .orientation(Orientation::Horizontal)
                .spacing(6.0)
                .children(action_btns),
        ));
    row_border(content.into(), None)
}

fn schedule_text(sub: &serde_json::Value) -> String {
    let poll = sub.get("poll_config");
    let mode = poll
        .and_then(|value| value.get("mode"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("interval");
    let label = match mode {
        "scheduled" => {
            let hour = poll
                .and_then(|value| value.get("schedule_hour"))
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(3);
            let minute = poll
                .and_then(|value| value.get("schedule_minute"))
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            format!("每日 {hour:02}:{minute:02}")
        }
        "cron" => format!(
            "Cron {}",
            poll.and_then(|value| value.get("cron_expr"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or("* * * * *")
        ),
        "disabled" => "未启用轮询".into(),
        _ => {
            let seconds = poll
                .and_then(|value| value.get("interval_secs"))
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(1800);
            format!("每 {} 分钟", seconds / 60)
        }
    };
    if sub
        .get("link_invalid")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        format!(
            "{label} · 链接失效：{}",
            sub.get("link_invalid_reason")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("需更新链接")
        )
    } else {
        label
    }
}

fn autobackup_page(root: &Root, context: &mut ViewContext<Root>) -> View {
    let toolbar = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            Button::new()
                .content("新建配置")
                .on_click(context.message(Message::Action(Action::BackupAdd))),
            Button::new()
                .content("刷新")
                .on_click(context.message(Message::Action(Action::Refresh))),
            Button::new()
                .content("清理历史")
                .on_click(context.message(Message::Action(Action::BackupCleanup))),
        ));
    let configs: Vec<View> = root
        .backups
        .iter()
        .map(|config| backup_row(config, context))
        .collect();
    let configs_view: View = if configs.is_empty() {
        empty_state("暂无备份配置")
    } else {
        Border::new()
            .corner_radius(8.0)
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(1.0)
            .content(StackPanel::new().children(configs))
            .into()
    };
    let task_views: Vec<View> = root
        .backup_tasks
        .iter()
        .map(|task| backup_task_row(task, context))
        .collect();
    let tasks_view: View = if task_views.is_empty() {
        empty_state("选择配置后将显示任务明细")
    } else {
        Border::new()
            .corner_radius(8.0)
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(1.0)
            .content(StackPanel::new().children(task_views))
            .into()
    };
    let status_bar: View = if root.backup_status.is_null() {
        Grid::new().height(0.0).into()
    } else {
        let cfg_cnt = root
            .backup_status
            .get("config_count")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        let active_cnt = root
            .backup_status
            .get("active_task_count")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        let watching = root
            .backup_status
            .get("watcher_running")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let enc = root
            .backup_status
            .get("encryption_enabled")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        Border::new()
            .padding(Thickness::new(14.0, 10.0, 14.0, 10.0))
            .corner_radius(8.0)
            .background(ThemeBrush::CardBackground)
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(1.0)
            .content(
                TextBlock::new()
                    .text(format!(
                        "备份配置：{cfg_cnt}   ·   活跃任务：{active_cnt}   ·   文件监听：{}   ·   加密状态：{}",
                        if watching { "运行中" } else { "未运行" },
                        if enc { "已启用" } else { "未启用" }
                    ))
                    .font_size(MUTED),
            )
            .into()
    };
    StackPanel::new()
        .spacing(12.0)
        .children((
            page_header(
                "自动备份",
                "上传、下载与双向同步备份配置；查看任务明细与同步状态",
                toolbar,
            ),
            notice_view(root, context),
            status_bar,
            configs_view,
            TextBlock::new()
                .text("任务明细")
                .font_size(18.0)
                .font_weight(FontWeight::SEMI_BOLD),
            tasks_view,
            backup_files_view(root, context),
        ))
        .into()
}

fn backup_row(config: &serde_json::Value, context: &mut ViewContext<Root>) -> View {
    let id = config
        .get("id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
    let name = config
        .get("name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("备份配置")
        .to_string();
    let local_path = config
        .get("local_path")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let remote_path = config
        .get("remote_path")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let direction = config
        .get("direction")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("upload");
    let enabled = config
        .get("enabled")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    let encrypted = config
        .get("encrypt_enabled")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let toggle_id = id.clone();
    let trigger_id = id.clone();
    let task_id = id.clone();
    let delete_id = id.clone();
    let edit_id = id.clone();
    let reset_id = id.clone();
    let direction_label = match direction {
        "download" => "下载备份",
        "sync" => "双向同步",
        _ => "上传备份",
    };
    let path_text = match direction {
        "download" => format!("网盘 {remote_path}\n→ 本地 {local_path}"),
        "sync" => format!("本地 {local_path}\n⇄ 网盘 {remote_path}"),
        _ => format!("本地 {local_path}\n→ 网盘 {remote_path}"),
    };
    let content = Grid::new()
        .rows([GridLength::Auto, GridLength::Auto])
        .columns([GridLength::Pixel(220.0), GridLength::STAR])
        .column_spacing(12.0)
        .row_spacing(6.0)
        .children((
            StackPanel::new().spacing(2.0).children((
                TextBlock::new()
                    .text(if encrypted {
                        format!("[加密] {name}")
                    } else {
                        name
                    })
                    .font_weight(FontWeight::SEMI_BOLD),
                TextBlock::new()
                    .text(direction_label)
                    .font_size(MUTED)
                    .foreground(ThemeBrush::PrimaryText),
            )),
            TextBlock::new()
                .grid_column(1)
                .text(path_text)
                .font_size(MUTED)
                .is_text_selection_enabled(true)
                .text_wrapping(TextWrapping::Wrap),
            StackPanel::new()
                .grid_row(1)
                .grid_column(0)
                .grid_column_span(2)
                .orientation(Orientation::Horizontal)
                .spacing(6.0)
                .children((
                    ToggleSwitch::new()
                        .min_width(0.0)
                        .is_on(enabled)
                        .on_toggled(context.callback(move |value: bool| {
                            Message::Action(Action::BackupToggle(toggle_id.clone(), value))
                        })),
                    Button::new()
                        .content("立即备份")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::BackupTrigger(trigger_id.clone()))
                        })),
                    Button::new()
                        .content("任务")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::BackupShowTasks(task_id.clone()))
                        })),
                    Button::new().content("编辑").on_click(
                        context.callback(move |_| {
                            Message::Action(Action::BackupEdit(edit_id.clone()))
                        }),
                    ),
                    Button::new()
                        .content("重置同步")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::BackupResetSync(reset_id.clone()))
                        })),
                    Button::new()
                        .content("删除")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::BackupDelete(delete_id.clone()))
                        })),
                )),
        ));
    row_border(content.into(), None)
}

fn backup_task_row(task: &serde_json::Value, context: &mut ViewContext<Root>) -> View {
    let id = task
        .get("id")
        .and_then(serde_json::Value::as_str)
        .or_else(|| task.get("config_id").and_then(serde_json::Value::as_str))
        .unwrap_or("任务")
        .to_string();
    let name = id.clone();
    let status = task
        .get("status")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("unknown");
    let total = task
        .get("total_count")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let done = task
        .get("completed_count")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let failed = task
        .get("failed_count")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let files_id = id.clone();
    let pause_id = id.clone();
    let resume_id = id.clone();
    let cancel_id = id.clone();
    let delete_id = id.clone();
    let content = Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(12.0)
        .children((
            TextBlock::new()
                .text(format!(
                    "{name} · {} · 已完成 {done}/{total} · 失败 {failed}",
                    crate::pages::task_status_label(status)
                ))
                .vertical_alignment(VerticalAlignment::Center),
            StackPanel::new()
                .grid_column(1)
                .orientation(Orientation::Horizontal)
                .spacing(4.0)
                .children((
                    Button::new()
                        .content("文件")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::BackupShowFiles(files_id.clone()))
                        })),
                    Button::new()
                        .content("暂停")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::BackupTaskAction(
                                pause_id.clone(),
                                "pause".into(),
                            ))
                        })),
                    Button::new()
                        .content("继续")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::BackupTaskAction(
                                resume_id.clone(),
                                "resume".into(),
                            ))
                        })),
                    Button::new()
                        .content("取消")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::BackupTaskAction(
                                cancel_id.clone(),
                                "cancel".into(),
                            ))
                        })),
                    Button::new()
                        .content("删除")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::BackupTaskAction(
                                delete_id.clone(),
                                "delete".into(),
                            ))
                        })),
                )),
        ));
    row_border(content.into(), None)
}

fn backup_files_view(root: &Root, context: &mut ViewContext<Root>) -> View {
    if root.backup_files_for.is_none() {
        return Grid::new().height(0.0).into();
    }
    let task_id = root.backup_files_for.clone().unwrap_or_default();
    let rows: Vec<View> =
        root.backup_files
            .iter()
            .map(|file| {
                let file_id = file
                    .get("id")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let local = file
                    .get("local_path")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default();
                let remote = file
                    .get("remote_path")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default();
                let status = file
                    .get("status")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("unknown");
                let retry_task = task_id.clone();
                row_border(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .children((
                            TextBlock::new()
                                .text(format!("{local} → {remote} · {status}"))
                                .font_size(12.0)
                                .text_trimming(TextTrimming::CharacterEllipsis),
                            Button::new().grid_column(1).content("重试").on_click(
                                context.callback(move |_| {
                                    Message::Action(Action::BackupRetryFile(
                                        retry_task.clone(),
                                        file_id.clone(),
                                    ))
                                }),
                            ),
                        ))
                        .into(),
                    None,
                )
            })
            .collect();
    section_card(
        "文件明细",
        if rows.is_empty() {
            empty_state("暂无文件明细")
        } else {
            Border::new()
                .corner_radius(8.0)
                .border_brush(ThemeBrush::CardStroke)
                .border_thickness(1.0)
                .content(StackPanel::new().children(rows))
                .into()
        },
    )
}

fn cloud_page(root: &Root, context: &mut ViewContext<Root>) -> View {
    let toolbar = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            Button::new()
                .content("添加链接")
                .on_click(context.message(Message::Action(Action::CloudAdd))),
            Button::new()
                .content("刷新")
                .on_click(context.message(Message::Action(Action::CloudRefresh))),
        ));
    let rows: Vec<View> = root
        .cloud_tasks
        .iter()
        .map(|task| cloud_row(task, context))
        .collect();
    let body: View = if rows.is_empty() {
        empty_state("暂无离线下载任务")
    } else {
        Border::new()
            .corner_radius(8.0)
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(1.0)
            .content(StackPanel::new().children(rows))
            .into()
    };
    StackPanel::new()
        .spacing(12.0)
        .children((
            page_header(
                "离线下载",
                "添加 HTTP、磁力或 ed2k 链接，完成后自动下载到本地",
                toolbar,
            ),
            notice_view(root, context),
            body,
            value_detail(root.cloud_detail.as_ref(), "离线任务详情"),
        ))
        .into()
}

fn cloud_row(task: &serde_json::Value, context: &mut ViewContext<Root>) -> View {
    let id = task
        .get("task_id")
        .and_then(serde_json::Value::as_i64)
        .map(|value| value.to_string())
        .unwrap_or_default();
    let name = task
        .get("task_name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("离线任务")
        .to_string();
    let status_num = task.get("status").and_then(serde_json::Value::as_i64);
    let status = task
        .get("status_text")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(match status_num {
            Some(0) => "下载成功",
            Some(1) => "下载中",
            Some(2) => "系统错误",
            Some(3) => "资源不存在",
            Some(4) => "下载超时",
            Some(5) => "资源存在但下载失败",
            Some(6) => "存储空间不足",
            Some(7) => "任务取消",
            _ => "未知",
        });
    let is_running = status_num == Some(1) || matches!(status, "下载中" | "等待中" | "进行中");
    let save_path = task
        .get("save_path")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("/");
    let total = task
        .get("file_size")
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(0)
        .max(0) as u64;
    let done = task
        .get("finished_size")
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(0)
        .max(0) as u64;
    let progress = if total > 0 {
        (done as f64 * 100.0 / total as f64).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let cancel_id = id.clone();
    let delete_id = id.clone();
    let detail_id = id.clone();
    let mut btns: Vec<View> = vec![Button::new()
        .content("详情")
        .on_click(
            context.callback(move |_| Message::Action(Action::CloudDetail(detail_id.clone()))),
        )
        .into()];
    if is_running {
        btns.push(
            Button::new()
                .content("取消")
                .on_click(
                    context
                        .callback(move |_| Message::Action(Action::CloudCancel(cancel_id.clone()))),
                )
                .into(),
        );
    }
    btns.push(
        Button::new()
            .content("删除")
            .on_click(
                context.callback(move |_| Message::Action(Action::CloudDelete(delete_id.clone()))),
            )
            .into(),
    );
    let content = Grid::new()
        .columns([
            GridLength::STAR,
            GridLength::Pixel(110.0),
            GridLength::Pixel(280.0),
        ])
        .column_spacing(12.0)
        .children((
            StackPanel::new().spacing(2.0).children((
                TextBlock::new()
                    .text(name)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .text_trimming(TextTrimming::CharacterEllipsis),
                TextBlock::new()
                    .text(format!(
                        "保存路径：{save_path}  ·  {}",
                        task.get("source_url")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or_default()
                    ))
                    .font_size(MUTED)
                    .foreground(ThemeBrush::PrimaryText)
                    .text_trimming(TextTrimming::CharacterEllipsis),
            )),
            TextBlock::new()
                .grid_column(1)
                .text(status)
                .vertical_alignment(VerticalAlignment::Center),
            StackPanel::new().grid_column(2).spacing(4.0).children((
                ProgressBar::new().value(progress).maximum(100.0),
                TextBlock::new()
                    .text(format!(
                        "{progress:.0}% · {} / {}",
                        format_size(done),
                        format_size(total)
                    ))
                    .font_size(11.0),
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(6.0)
                    .children(btns),
            )),
        ));
    row_border(content.into(), None)
}

fn shares_page(root: &Root, context: &mut ViewContext<Root>) -> View {
    let page_summary = if root.share_total > 0 {
        format!("第 {} 页 · 共 {} 条", root.share_page, root.share_total)
    } else {
        format!("第 {} 页 · 本页 {} 条", root.share_page, root.share_count)
    };
    let toolbar = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            Button::new()
                .content("上一页")
                .is_enabled(root.share_page > 1)
                .on_click(context.message(Message::Action(Action::SharePage(-1)))),
            TextBlock::new()
                .text(page_summary)
                .vertical_alignment(VerticalAlignment::Center),
            Button::new()
                .content("下一页")
                .is_enabled(root.share_has_more)
                .on_click(context.message(Message::Action(Action::SharePage(1)))),
            Button::new()
                .content("刷新")
                .on_click(context.message(Message::Action(Action::Refresh))),
        ));
    let actions = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            CheckBox::new()
                .content("全选")
                .min_width(0.0)
                .is_checked(
                    !root.shares.is_empty() && root.share_selected.len() == root.shares.len(),
                )
                .on_click(context.message(Message::Action(Action::ShareToggleSelectAll))),
            Button::new()
                .content(format!("取消选中 ({})", root.share_selected.len()))
                .is_enabled(!root.share_selected.is_empty())
                .on_click(context.message(Message::Action(Action::ShareCancelSelected))),
            Button::new()
                .content(format!("修改有效期 ({})", root.share_selected.len()))
                .is_enabled(!root.share_selected.is_empty())
                .on_click(context.message(Message::Action(Action::ShareExpire))),
        ));
    let rows: Vec<View> = root
        .shares
        .iter()
        .enumerate()
        .map(|(index, record)| {
            share_row(
                record,
                index,
                root.share_selected.contains(&record.share_id),
                root.settings.ui_highlight_dead_shares,
                root.settings.ui_disable_dead_share_actions,
                context,
            )
        })
        .collect();
    let body: View = if rows.is_empty() {
        empty_state("暂无分享记录")
    } else {
        Border::new()
            .corner_radius(8.0)
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(1.0)
            .content(StackPanel::new().children(rows))
            .into()
    };
    StackPanel::new()
        .spacing(12.0)
        .children((
            page_header(
                "分享管理",
                "管理已创建的分享链接、有效期、访问与转存次数",
                toolbar,
            ),
            notice_view(root, context),
            actions,
            body,
        ))
        .into()
}

fn share_row(
    record: &ShareRecord,
    index: usize,
    checked: bool,
    highlight_dead: bool,
    disable_dead_actions: bool,
    context: &mut ViewContext<Root>,
) -> View {
    let link = if record.shortlink.starts_with("http") {
        record.shortlink.clone()
    } else {
        format!(
            "https://pan.baidu.com/s/{}",
            record.shortlink.trim_start_matches('/')
        )
    };
    let dead = record.is_dead();
    let lock_actions = dead && disable_dead_actions;
    let share_id = record.share_id;
    let mut stats = vec![
        record.status_label().to_string(),
        format!("浏览 {}", record.view_count),
    ];
    if let Some(dl) = record.download_count {
        stats.push(format!("下载 {dl}"));
    }
    if let Some(tr) = record.transfer_count {
        stats.push(format!("保存 {tr}"));
    }
    let expire_label = if record.expired_type == 1 {
        "永久有效".to_string()
    } else if record.expired_type == -1 || (dead && record.expired_time <= 0) {
        "已过期".to_string()
    } else {
        format_timestamp(record.expired_time)
    };
    let content = Grid::new()
        .rows([GridLength::Auto, GridLength::Auto])
        .columns([
            GridLength::Pixel(36.0),
            GridLength::STAR,
            GridLength::Pixel(120.0),
        ])
        .column_spacing(10.0)
        .row_spacing(6.0)
        .children((
            CheckBox::new()
                .min_width(0.0)
                .is_checked(checked)
                .on_click(context.callback(move |_| Message::Action(Action::ShareToggle(index)))),
            StackPanel::new().grid_column(1).spacing(2.0).children((
                TextBlock::new()
                    .text(format!("{}  ·  {}", record.typical_path, link))
                    .font_weight(FontWeight::SEMI_BOLD)
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .foreground(if dead && highlight_dead {
                        ThemeBrush::SystemCritical
                    } else {
                        ThemeBrush::PrimaryText
                    }),
                TextBlock::new().text(stats.join(" · ")).font_size(MUTED),
            )),
            TextBlock::new()
                .grid_column(2)
                .text(expire_label)
                .font_size(MUTED)
                .vertical_alignment(VerticalAlignment::Center),
            StackPanel::new()
                .grid_row(1)
                .grid_column(1)
                .grid_column_span(2)
                .orientation(Orientation::Horizontal)
                .spacing(6.0)
                .children((
                    Button::new()
                        .content("提取码 / 详情")
                        .is_enabled(!lock_actions)
                        .on_click(
                            context
                                .callback(move |_| Message::Action(Action::ShareDetail(share_id))),
                        ),
                    Button::new()
                        .content("复制链接")
                        .is_enabled(!lock_actions)
                        .on_click(
                            context.callback(move |_| Message::Action(Action::ShareCopy(index))),
                        ),
                    Button::new()
                        .content("复制提取码")
                        .is_enabled(!lock_actions)
                        .on_click(
                            context.callback(move |_| {
                                Message::Action(Action::ShareCopyPassword(index))
                            }),
                        ),
                    Button::new().content("取消分享").on_click(
                        context
                            .callback(move |_| Message::Action(Action::ShareCancelOne(share_id))),
                    ),
                )),
        ));
    row_border(content.into(), None)
}

fn settings_page(root: &Root, context: &mut ViewContext<Root>) -> View {
    let account_rows: Vec<View> = root
        .accounts
        .iter()
        .map(|account| account_row(account, root, context))
        .collect();
    let header_actions = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            Button::new()
                .content("恢复推荐配置")
                .on_click(context.message(Message::Action(Action::SettingsResetRecommended))),
            Button::new()
                .content("保存设置")
                .on_click(context.message(Message::Action(Action::SettingsSave))),
        ));

    let budget_summary = if root.budget.is_null() {
        "正在读取多账号配额…".to_string()
    } else {
        let dl_m = root
            .budget
            .get("machine_budget_download")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        let up_m = root
            .budget
            .get("machine_budget_upload")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        let per = root
            .budget
            .get("per_account")
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| {
                        let uid = item
                            .get("uid")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(0);
                        let used_dl = item
                            .get("used_download")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(0);
                        let cap_dl = item
                            .get("vip_cap_download")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(0);
                        let used_up = item
                            .get("used_upload")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(0);
                        let cap_up = item
                            .get("vip_cap_upload")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(0);
                        format!(
                            "UID {uid}：下载 {used_dl}/{cap_dl} 线程，上传 {used_up}/{cap_up} 线程"
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        if per.is_empty() {
            format!("机器总上限：下载 {dl_m} 线程 · 上传 {up_m} 线程")
        } else {
            format!("机器总上限：下载 {dl_m} 线程 · 上传 {up_m} 线程\n{per}")
        }
    };

    let transfer_card = section_card(
        "传输与冲突策略",
        StackPanel::new().spacing(10.0).children((
            Grid::new()
                .columns([GridLength::Pixel(200.0), GridLength::STAR])
                .row_spacing(8.0)
                .column_spacing(12.0)
                .rows([
                    GridLength::Auto,
                    GridLength::Auto,
                    GridLength::Auto,
                    GridLength::Auto,
                    GridLength::Auto,
                    GridLength::Auto,
                    GridLength::Auto,
                    GridLength::Auto,
                ])
                .children((
                    label("下载线程数"),
                    number_box(
                        root.settings.download_threads as f64,
                        1.0,
                        64.0,
                        SettingField::DownloadThreads,
                        context,
                    ),
                    label("下载分片 MB").grid_row(1),
                    number_box(
                        root.settings.download_chunk_mb as f64,
                        1.0,
                        32.0,
                        SettingField::DownloadChunk,
                        context,
                    )
                    .grid_row(1),
                    label("下载并发任务").grid_row(2),
                    number_box(
                        root.settings.download_concurrent as f64,
                        1.0,
                        32.0,
                        SettingField::DownloadConcurrent,
                        context,
                    )
                    .grid_row(2),
                    label("下载最大重试次数").grid_row(3),
                    number_box(
                        root.settings.download_max_retries as f64,
                        0.0,
                        10.0,
                        SettingField::DownloadMaxRetries,
                        context,
                    )
                    .grid_row(3),
                    label("上传线程数").grid_row(4),
                    number_box(
                        root.settings.upload_threads as f64,
                        1.0,
                        64.0,
                        SettingField::UploadThreads,
                        context,
                    )
                    .grid_row(4),
                    label("上传分片 MB").grid_row(5),
                    number_box(
                        root.settings.upload_chunk_mb as f64,
                        1.0,
                        32.0,
                        SettingField::UploadChunk,
                        context,
                    )
                    .grid_row(5),
                    label("上传并发任务").grid_row(6),
                    number_box(
                        root.settings.upload_concurrent as f64,
                        1.0,
                        32.0,
                        SettingField::UploadConcurrent,
                        context,
                    )
                    .grid_row(6),
                    label("上传最大重试次数").grid_row(7),
                    number_box(
                        root.settings.upload_max_retries as f64,
                        0.0,
                        10.0,
                        SettingField::UploadMaxRetries,
                        context,
                    )
                    .grid_row(7),
                )),
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(8.0)
                .children((
                    TextBox::new()
                        .header("默认下载目录")
                        .text(&root.download_target)
                        .on_text_changed(context.callback(|text: Rc<str>| {
                            Message::SetText(Field::DownloadTarget, text.to_string())
                        })),
                    Button::new()
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Bottom)
                        .content("选择…")
                        .on_click(
                            context.message(Message::Action(Action::SettingsPickDownloadDir)),
                        ),
                )),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(12.0)
                .children((
                    ComboBox::new()
                        .header("下载冲突策略")
                        .width(200.0)
                        .items_source([
                            "覆盖 (overwrite)",
                            "自动重命名 (auto_rename)",
                            "跳过 (skip)",
                        ])
                        .selected_index(conflict_index(&root.settings.download_conflict, false))
                        .on_selection_changed(context.callback(|index: Option<usize>| {
                            Message::SetChoice(
                                Field::Setting(SettingField::DownloadConflict),
                                index.unwrap_or(0),
                            )
                        })),
                    ComboBox::new()
                        .header("上传冲突策略")
                        .width(200.0)
                        .items_source([
                            "智能去重 (smart_dedup)",
                            "自动重命名 (auto_rename)",
                            "覆盖 (overwrite)",
                        ])
                        .selected_index(conflict_index(&root.settings.upload_conflict, true))
                        .on_selection_changed(context.callback(|index: Option<usize>| {
                            Message::SetChoice(
                                Field::Setting(SettingField::UploadConflict),
                                index.unwrap_or(0),
                            )
                        })),
                    ComboBox::new()
                        .header("转存默认行为")
                        .width(180.0)
                        .items_source(["仅转存到网盘", "转存并自动下载"])
                        .selected_index(
                            if root.settings.transfer_default_behavior == "transfer_and_download" {
                                1
                            } else {
                                0
                            },
                        )
                        .on_selection_changed(context.callback(|index: Option<usize>| {
                            Message::SetChoice(
                                Field::Setting(SettingField::TransferDefaultBehavior),
                                index.unwrap_or(0),
                            )
                        })),
                )),
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR, GridLength::STAR])
                .column_spacing(12.0)
                .children((
                    ToggleSwitch::new()
                        .header("下载时每次询问目录")
                        .is_on(root.settings.download_ask_each_time)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(
                                Field::Setting(SettingField::DownloadAskEachTime),
                                value,
                            )
                        })),
                    ToggleSwitch::new()
                        .grid_column(1)
                        .header("上传跳过隐藏文件")
                        .is_on(root.settings.upload_skip_hidden_files)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(Field::Setting(SettingField::UploadSkipHidden), value)
                        })),
                    ToggleSwitch::new()
                        .grid_column(2)
                        .header("上传全局跳过秒传")
                        .is_on(root.settings.upload_skip_rapid_upload)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(Field::Setting(SettingField::UploadSkipRapid), value)
                        })),
                )),
        )),
    );

    let proxy_status_text = if root.proxy_status.is_null() {
        "代理状态：未检测".to_string()
    } else {
        let st = root
            .proxy_status
            .get("status")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("normal");
        let label = match st {
            "fallen_back_to_direct" | "FallenBackToDirect" => "已回退直连",
            "probing" | "Probing" => "探测恢复中",
            _ => "正常",
        };
        format!("当前代理运行状态：{label}")
    };

    let network_card = section_card(
        "代理与消息通知",
        StackPanel::new().spacing(10.0).children(vec![
            TextBlock::new()
                .text(proxy_status_text)
                .font_size(MUTED)
                .into(),
            ComboBox::new()
                .header("代理类型")
                .width(220.0)
                .items_source(["不使用代理", "HTTP", "SOCKS5"])
                .selected_index(proxy_index(&root.settings.proxy))
                .on_selection_changed(context.callback(|index: Option<usize>| {
                    Message::SetChoice(Field::Setting(SettingField::ProxyType), index.unwrap_or(0))
                }))
                .into(),
            Grid::new()
                .columns([GridLength::STAR, GridLength::Pixel(160.0)])
                .column_spacing(12.0)
                .children((
                    TextBox::new()
                        .header("代理主机")
                        .text(&root.settings.proxy_host)
                        .on_text_changed(context.callback(|text: Rc<str>| {
                            Message::SetText(
                                Field::Setting(SettingField::ProxyHost),
                                text.to_string(),
                            )
                        })),
                    number_box(
                        root.settings.proxy_port as f64,
                        0.0,
                        65535.0,
                        SettingField::ProxyPort,
                        context,
                    )
                    .grid_column(1)
                    .header("代理端口"),
                ))
                .into(),
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR])
                .column_spacing(12.0)
                .children((
                    TextBox::new()
                        .header("代理用户名（可选）")
                        .text(&root.settings.proxy_username)
                        .on_text_changed(context.callback(|text: Rc<str>| {
                            Message::SetText(
                                Field::Setting(SettingField::ProxyUsername),
                                text.to_string(),
                            )
                        })),
                    PasswordBox::new()
                        .grid_column(1)
                        .header("代理密码（可选）")
                        .password(&root.settings.proxy_password)
                        .on_password_changed(context.callback(|text: Rc<str>| {
                            Message::SetText(
                                Field::Setting(SettingField::ProxyPassword),
                                text.to_string(),
                            )
                        })),
                ))
                .into(),
            ToggleSwitch::new()
                .header("代理故障时回退直连")
                .is_on(root.settings.proxy_allow_fallback)
                .on_toggled(context.callback(|value: bool| {
                    Message::SetBool(Field::Setting(SettingField::ProxyFallback), value)
                }))
                .into(),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .children((
                    Button::new()
                        .content("测试当前代理配置")
                        .on_click(context.message(Message::Action(Action::SettingsTestProxy))),
                    Button::new()
                        .content("测试当前通知配置")
                        .on_click(context.message(Message::Action(Action::SettingsTestNotify))),
                ))
                .into(),
            ToggleSwitch::new()
                .header("启用任务通知总开关")
                .is_on(root.settings.notify_enabled)
                .on_toggled(context.callback(|value: bool| {
                    Message::SetBool(Field::Setting(SettingField::NotifyEnabled), value)
                }))
                .into(),
            TextBlock::new()
                .text("Gotify")
                .font_weight(FontWeight::SEMI_BOLD)
                .into(),
            ToggleSwitch::new()
                .header("启用 Gotify")
                .is_on(root.settings.gotify_enabled)
                .on_toggled(context.callback(|value: bool| {
                    Message::SetBool(Field::Setting(SettingField::GotifyEnabled), value)
                }))
                .into(),
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR])
                .column_spacing(12.0)
                .children((
                    TextBox::new()
                        .header("Gotify 服务地址")
                        .text(&root.settings.gotify_server_url)
                        .on_text_changed(context.callback(|text: Rc<str>| {
                            Message::SetText(
                                Field::Setting(SettingField::GotifyServer),
                                text.to_string(),
                            )
                        })),
                    PasswordBox::new()
                        .grid_column(1)
                        .header("App Token")
                        .password(&root.settings.gotify_app_token)
                        .on_password_changed(context.callback(|text: Rc<str>| {
                            Message::SetText(
                                Field::Setting(SettingField::GotifyToken),
                                text.to_string(),
                            )
                        })),
                ))
                .into(),
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR])
                .column_spacing(12.0)
                .children((
                    number_box(
                        root.settings.gotify_priority as f64,
                        0.0,
                        10.0,
                        SettingField::GotifyPriority,
                        context,
                    )
                    .grid_column(0)
                    .header("Gotify 优先级 (0-10)"),
                    number_box(
                        root.settings.notify_share_sync_file_list_limit as f64,
                        0.0,
                        50.0,
                        SettingField::NotifyFileListLimit,
                        context,
                    )
                    .grid_column(1)
                    .header("分享同步通知列出文件数 (0-50)"),
                ))
                .into(),
            TextBlock::new()
                .text("通用 Webhook")
                .font_weight(FontWeight::SEMI_BOLD)
                .into(),
            ToggleSwitch::new()
                .header("启用通用 Webhook")
                .is_on(root.settings.webhook_enabled)
                .on_toggled(context.callback(|value: bool| {
                    Message::SetBool(Field::Setting(SettingField::WebhookEnabled), value)
                }))
                .into(),
            Grid::new()
                .columns([
                    GridLength::STAR,
                    GridLength::Pixel(130.0),
                    GridLength::Pixel(130.0),
                ])
                .column_spacing(12.0)
                .children((
                    TextBox::new()
                        .header("Webhook 地址")
                        .text(&root.settings.webhook_url)
                        .on_text_changed(context.callback(|text: Rc<str>| {
                            Message::SetText(
                                Field::Setting(SettingField::WebhookUrl),
                                text.to_string(),
                            )
                        })),
                    ComboBox::new()
                        .grid_column(1)
                        .header("请求方法")
                        .items_source(["POST", "PUT", "GET"])
                        .selected_index(match root.settings.webhook_method.as_str() {
                            "PUT" => 1,
                            "GET" => 2,
                            _ => 0,
                        })
                        .on_selection_changed(context.callback(|index: Option<usize>| {
                            Message::SetChoice(
                                Field::Setting(SettingField::WebhookMethod),
                                index.unwrap_or(0),
                            )
                        })),
                    number_box(
                        root.settings.webhook_timeout_secs as f64,
                        1.0,
                        60.0,
                        SettingField::WebhookTimeout,
                        context,
                    )
                    .grid_column(2)
                    .header("超时 (秒)"),
                ))
                .into(),
            TextBox::new()
                .header("Webhook Content-Type")
                .text(&root.settings.webhook_content_type)
                .on_text_changed(context.callback(|text: Rc<str>| {
                    Message::SetText(
                        Field::Setting(SettingField::WebhookContentType),
                        text.to_string(),
                    )
                }))
                .into(),
            TextBox::new()
                .header("自定义请求头（每行一项：Header-Name: Value）")
                .accepts_return(true)
                .text_wrapping(TextWrapping::Wrap)
                .height(64.0)
                .text(&root.settings.webhook_headers_text)
                .on_text_changed(context.callback(|text: Rc<str>| {
                    Message::SetText(
                        Field::Setting(SettingField::WebhookHeaders),
                        text.to_string(),
                    )
                }))
                .into(),
            TextBox::new()
                .header("Body 模板（留空使用默认模板；支持 {{event}} {{title}} {{message}} {{files}} 等）")
                .accepts_return(true)
                .text_wrapping(TextWrapping::Wrap)
                .height(80.0)
                .text(&root.settings.webhook_body_template)
                .on_text_changed(context.callback(|text: Rc<str>| {
                    Message::SetText(
                        Field::Setting(SettingField::WebhookBodyTemplate),
                        text.to_string(),
                    )
                }))
                .into(),
            TextBlock::new()
                .text("触发事件开关（全部 9 项）")
                .font_weight(FontWeight::SEMI_BOLD)
                .into(),
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR, GridLength::STAR])
                .rows([GridLength::Auto, GridLength::Auto, GridLength::Auto])
                .column_spacing(12.0)
                .row_spacing(8.0)
                .children((
                    ToggleSwitch::new()
                        .header("下载完成")
                        .is_on(root.settings.notify_download)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(Field::Setting(SettingField::NotifyDownload), value)
                        })),
                    ToggleSwitch::new()
                        .grid_column(1)
                        .header("下载失败")
                        .is_on(root.settings.notify_download_failed)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(
                                Field::Setting(SettingField::NotifyDownloadFailed),
                                value,
                            )
                        })),
                    ToggleSwitch::new()
                        .grid_column(2)
                        .header("转存完成")
                        .is_on(root.settings.notify_transfer)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(Field::Setting(SettingField::NotifyTransfer), value)
                        })),
                    ToggleSwitch::new()
                        .grid_row(1)
                        .header("转存失败")
                        .is_on(root.settings.notify_transfer_failed)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(
                                Field::Setting(SettingField::NotifyTransferFailed),
                                value,
                            )
                        })),
                    ToggleSwitch::new()
                        .grid_row(1)
                        .grid_column(1)
                        .header("分享同步更新")
                        .is_on(root.settings.notify_share_sync)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(Field::Setting(SettingField::NotifyShareSync), value)
                        })),
                    ToggleSwitch::new()
                        .grid_row(1)
                        .grid_column(2)
                        .header("分享同步失败")
                        .is_on(root.settings.notify_share_sync_failed)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(
                                Field::Setting(SettingField::NotifyShareSyncFailed),
                                value,
                            )
                        })),
                    ToggleSwitch::new()
                        .grid_row(2)
                        .header("分享链接失效")
                        .is_on(root.settings.notify_share_sync_link_invalid)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(
                                Field::Setting(SettingField::NotifyShareSyncLinkInvalid),
                                value,
                            )
                        })),
                    ToggleSwitch::new()
                        .grid_row(2)
                        .grid_column(1)
                        .header("自动备份完成")
                        .is_on(root.settings.notify_autobackup)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(Field::Setting(SettingField::NotifyAutobackup), value)
                        })),
                    ToggleSwitch::new()
                        .grid_row(2)
                        .grid_column(2)
                        .header("自动备份失败")
                        .is_on(root.settings.notify_autobackup_failed)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(
                                Field::Setting(SettingField::NotifyAutobackupFailed),
                                value,
                            )
                        })),
                ))
                .into(),
        ]),
    );

    let share_card = section_card(
        "分享临时目录与同步规则词表",
        StackPanel::new().spacing(10.0).children((
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(8.0)
                .children((
                    TextBox::new()
                        .header("分享直下网盘临时目录（须以 / 开头的网盘路径）")
                        .text(&root.settings.share_temp_dir)
                        .on_text_changed(context.callback(|text: Rc<str>| {
                            Message::SetText(
                                Field::Setting(SettingField::ShareTempDir),
                                text.to_string(),
                            )
                        })),
                    Button::new()
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Bottom)
                        .content("清理残留临时目录")
                        .on_click(
                            context.message(Message::Action(Action::SettingsCleanupTempDirs)),
                        ),
                )),
            TextBlock::new()
                .text("以下常用排除词表按行分隔（支持包含逗号的正则量词如 {1,3}）。")
                .font_size(MUTED)
                .text_wrapping(TextWrapping::Wrap),
            TextBox::new()
                .header("排除通配符词表（每行一条）")
                .accepts_return(true)
                .text_wrapping(TextWrapping::Wrap)
                .height(80.0)
                .text(root.settings.exclude_preset_rules.join("\n"))
                .on_text_changed(context.callback(|text: Rc<str>| {
                    Message::SetText(
                        Field::Setting(SettingField::ExcludePresets),
                        text.to_string(),
                    )
                })),
            TextBox::new()
                .header("排除正则词表（每行一条）")
                .accepts_return(true)
                .text_wrapping(TextWrapping::Wrap)
                .height(80.0)
                .text(root.settings.exclude_regex_preset_rules.join("\n"))
                .on_text_changed(context.callback(|text: Rc<str>| {
                    Message::SetText(
                        Field::Setting(SettingField::ExcludeRegexPresets),
                        text.to_string(),
                    )
                })),
        )),
    );

    let watch_text = if root.watch_capability.is_null() {
        "文件系统监听能力：检测中…".to_string()
    } else {
        let avail = root
            .watch_capability
            .get("available")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let backend_name = root
            .watch_capability
            .get("backend")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("ReadDirectoryChangesW");
        format!(
            "文件系统实时监听：{}（引擎：{backend_name}）",
            if avail {
                "可用"
            } else {
                "不可用（将使用轮询模式）"
            }
        )
    };

    let ui_card = section_card(
        "界面偏好与系统能力",
        StackPanel::new().spacing(10.0).children((
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR])
                .rows([GridLength::Auto, GridLength::Auto])
                .column_spacing(12.0)
                .row_spacing(8.0)
                .children((
                    ToggleSwitch::new()
                        .header("按账号记忆上次浏览目录")
                        .is_on(root.settings.ui_remember_path)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(Field::Setting(SettingField::UiRememberPath), value)
                        })),
                    ToggleSwitch::new()
                        .grid_column(1)
                        .header("顶部显示多账号快捷切换条")
                        .is_on(root.settings.ui_quick_bar)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(Field::Setting(SettingField::UiQuickBar), value)
                        })),
                    ToggleSwitch::new()
                        .grid_row(1)
                        .header("高亮失效分享")
                        .is_on(root.settings.ui_highlight_dead_shares)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(Field::Setting(SettingField::UiHighlightDead), value)
                        })),
                    ToggleSwitch::new()
                        .grid_row(1)
                        .grid_column(1)
                        .header("失效分享只能取消（锁定其他操作）")
                        .is_on(root.settings.ui_disable_dead_share_actions)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(
                                Field::Setting(SettingField::UiDisableDeadShareActions),
                                value,
                            )
                        })),
                )),
            TextBlock::new()
                .text(watch_text)
                .font_size(MUTED)
                .text_wrapping(TextWrapping::Wrap),
            TextBlock::new()
                .text(
                    "BaiduPCS-WinUI 原生 WinUI 3 客户端 · 跟随系统明暗主题、高对比度与 DPI 缩放。",
                )
                .font_size(MUTED)
                .text_wrapping(TextWrapping::Wrap),
        )),
    );

    let encryption_card = section_card(
        "加密密钥与离线解密导出",
        StackPanel::new().spacing(10.0).children((
            TextBlock::new()
                .text(encryption_text(&root.encryption))
                .is_text_selection_enabled(true)
                .text_wrapping(TextWrapping::Wrap),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .children((
                    Button::new()
                        .content("刷新状态")
                        .on_click(context.message(Message::Action(Action::EncryptionRefresh))),
                    Button::new()
                        .content("生成密钥")
                        .on_click(context.message(Message::Action(Action::EncryptionGenerate))),
                    Button::new()
                        .content("导入密钥")
                        .on_click(context.message(Message::Action(Action::EncryptionImport))),
                    Button::new()
                        .content("复制密钥")
                        .on_click(context.message(Message::Action(Action::EncryptionExport))),
                    Button::new()
                        .content("删除密钥")
                        .on_click(context.message(Message::Action(Action::EncryptionDelete))),
                )),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .children((
                    Button::new()
                        .content("导出解密数据包 (ZIP)")
                        .on_click(context.message(Message::Action(Action::EncryptionExportBundle))),
                    Button::new()
                        .content("导出密钥配置 (JSON)")
                        .on_click(context.message(Message::Action(Action::EncryptionExportKeys))),
                    Button::new().content("导出映射数据 (JSON)").on_click(
                        context.message(Message::Action(Action::EncryptionExportMapping)),
                    ),
                )),
        )),
    );

    let accounts_card = section_card(
        "账号与资源配额",
        StackPanel::new().spacing(10.0).children((
            StackPanel::new().children(account_rows),
            TextBlock::new()
                .text(budget_summary)
                .font_size(MUTED)
                .text_wrapping(TextWrapping::Wrap),
            Button::new()
                .content("添加账号")
                .on_click(context.message(Message::Action(Action::ShowLogin))),
        )),
    );

    let bottom_save = Border::new()
        .horizontal_alignment(HorizontalAlignment::Right)
        .content(
            Button::new()
                .content("保存全部设置")
                .on_click(context.message(Message::Action(Action::SettingsSave))),
        );

    StackPanel::new()
        .spacing(14.0)
        .children((
            page_header(
                "系统设置",
                "所有设置保存在 %LOCALAPPDATA%\\BaiduPCS-Rust",
                header_actions,
            ),
            notice_view(root, context),
            accounts_card,
            transfer_card,
            network_card,
            share_card,
            ui_card,
            encryption_card,
            bottom_save,
        ))
        .into()
}

fn label(text: &str) -> TextBlock {
    TextBlock::new()
        .text(text)
        .vertical_alignment(VerticalAlignment::Center)
}

fn number_box(
    value: f64,
    min: f64,
    max: f64,
    setting: SettingField,
    context: &mut ViewContext<Root>,
) -> NumberBox {
    NumberBox::new()
        .grid_column(1)
        .value(value)
        .minimum(min)
        .maximum(max)
        .small_change(1.0)
        .spin_button_placement_mode(NumberBoxSpinButtonPlacementMode::Compact)
        .on_value_changed(context.callback(move |value: Option<f64>| {
            Message::SetText(
                Field::Setting(setting),
                format!("{}", value.unwrap_or(0.0) as u64),
            )
        }))
}

fn conflict_index(value: &str, upload: bool) -> usize {
    if upload {
        match value {
            "auto_rename" | "versioned" => 1,
            "overwrite" => 2,
            _ => 0,
        }
    } else {
        match value {
            "auto_rename" | "versioned" => 1,
            "skip" => 2,
            _ => 0,
        }
    }
}

fn proxy_index(value: &str) -> usize {
    match value {
        "http" => 1,
        "socks5" => 2,
        _ => 0,
    }
}

fn encryption_text(value: &serde_json::Value) -> String {
    if value.is_null() {
        return "尚未读取加密状态。".into();
    }
    let configured = value
        .get("has_key")
        .or_else(|| value.get("configured"))
        .or_else(|| value.get("enabled"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let algorithm = value
        .get("algorithm")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("AES-256-GCM");
    if configured {
        format!("已配置加密密钥 · {algorithm}")
    } else {
        "尚未配置加密密钥。生成或导入密钥后可对备份与上传启用加密。".into()
    }
}

fn section_card(title: &str, content: impl Into<View>) -> View {
    Border::new()
        .corner_radius(10.0)
        .padding(18.0)
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .content(
            StackPanel::new().spacing(12.0).children((
                TextBlock::new()
                    .text(title)
                    .font_size(18.0)
                    .font_weight(FontWeight::SEMI_BOLD),
                content,
            )),
        )
        .into()
}

fn account_row(account: &AccountSummary, root: &Root, context: &mut ViewContext<Root>) -> View {
    let active = Some(account.uid) == root.active_uid;
    let uid = account.uid;
    let delete_uid = account.uid;
    let content =
        Grid::new()
            .columns([
                GridLength::Pixel(260.0),
                GridLength::STAR,
                GridLength::Pixel(260.0),
            ])
            .column_spacing(10.0)
            .children((
                StackPanel::new().spacing(2.0).children((
                    TextBlock::new()
                        .text(if active {
                            format!("✓ {}", account.display_name())
                        } else {
                            account.display_name().to_string()
                        })
                        .font_weight(FontWeight::SEMI_BOLD),
                    TextBlock::new()
                        .text(format!("UID {} · {}", account.uid, account.vip_label()))
                        .font_size(MUTED),
                )),
                TextBlock::new()
                    .grid_column(1)
                    .text(account_quota(account))
                    .font_size(MUTED)
                    .vertical_alignment(VerticalAlignment::Center),
                StackPanel::new()
                    .grid_column(2)
                    .orientation(Orientation::Horizontal)
                    .spacing(6.0)
                    .children({
                        let mut btns: Vec<View> = Vec::new();
                        if !active {
                            btns.push(
                                Button::new()
                                    .content("切换")
                                    .on_click(context.callback(move |_| {
                                        Message::Action(Action::SwitchAccount(uid))
                                    }))
                                    .into(),
                            );
                        }
                        btns.push(
                            Button::new()
                                .content("删除")
                                .on_click(context.callback(move |_| {
                                    Message::Action(Action::DeleteAccount(delete_uid))
                                }))
                                .into(),
                        );
                        btns
                    }),
            ));
    row_border(content.into(), None)
}

fn account_quota(account: &AccountSummary) -> String {
    match (account.used_space, account.total_space) {
        (Some(used), Some(total)) if total > 0 => format!(
            "{} / {} ({:.1}%)",
            format_size(used),
            format_size(total),
            used as f64 * 100.0 / total as f64
        ),
        _ => "空间信息不可用".into(),
    }
}

pub fn login_view(root: &Root, context: &mut ViewContext<Root>) -> View {
    let qr_area: View = if let Some(bytes) = &root.qr_image {
        Border::new()
            .width(240.0)
            .height(240.0)
            .background(Brush::Solid(Color::rgb(255, 255, 255)))
            .padding(8.0)
            .content(
                Image::new()
                    .source_data(EncodedImage::new(bytes.clone()))
                    .width(220.0)
                    .height(220.0)
                    .stretch(Stretch::Uniform),
            )
            .into()
    } else {
        Border::new()
            .width(240.0)
            .height(240.0)
            .background(ThemeBrush::CardBackground)
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(1.0)
            .corner_radius(12.0)
            .content(
                TextBlock::new()
                    .text(if root.qr_loading {
                        "正在获取二维码…"
                    } else if let Some(error) = &root.qr_error {
                        error
                    } else {
                        "点击下方按钮获取二维码"
                    })
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Center)
                    .text_wrapping(TextWrapping::Wrap),
            )
            .into()
    };

    let mut cookie_btns: Vec<View> = vec![Button::new()
        .content(if root.cookie_loading {
            "登录中…"
        } else if root.login_confirming {
            "确认账号中…"
        } else if root.accounts.is_empty() {
            "登录"
        } else {
            "添加账号"
        })
        .is_enabled(
            !root.cookie_loading && !root.login_confirming && !root.cookie_input.trim().is_empty(),
        )
        .on_click(
            context.message(Message::Action(if root.accounts.is_empty() {
                Action::CookieLogin
            } else {
                Action::AddAccountCookie
            })),
        )
        .into()];
    if !root.accounts.is_empty() {
        cookie_btns.push(
            Button::new()
                .content("返回")
                .on_click(context.message(Message::Action(Action::Navigate(Page::Files))))
                .into(),
        );
    }

    let cookie_panel = StackPanel::new().spacing(8.0).children((
        TextBox::new()
            .header("Cookie 登录（passport.baidu.com 完整 Cookie）")
            .placeholder_text("粘贴 passport.baidu.com 的完整 Cookie（pan.baidu.com 缺少 PTOKEN 会导致新建目录/转存受限）")
            .accepts_return(true)
            .text_wrapping(TextWrapping::Wrap)
            .height(110.0)
            .text(&root.cookie_input)
            .on_text_changed(
                context.callback(|text: Rc<str>| Message::SetText(Field::Cookie, text.to_string())),
            ),
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children(cookie_btns),
        TextBlock::new()
            .text(root.cookie_error.as_deref().unwrap_or_default())
            .foreground(ThemeBrush::SystemCritical)
            .text_wrapping(TextWrapping::Wrap),
    ));

    let content = Border::new()
        .width(540.0)
        .padding(32.0)
        .corner_radius(16.0)
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .content(
            StackPanel::new().spacing(16.0).children((
                notice_view(root, context),
                TextBlock::new()
                    .text("BaiduPCS-WinUI")
                    .font_size(30.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .horizontal_alignment(HorizontalAlignment::Center),
                TextBlock::new()
                    .text("使用百度 App 扫码，或粘贴 passport.baidu.com 的 Cookie 添加账号")
                    .foreground(ThemeBrush::PrimaryText)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .text_wrapping(TextWrapping::Wrap),
                Border::new()
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .content(qr_area),
                TextBlock::new()
                    .text(&root.qr_status)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .text_wrapping(TextWrapping::Wrap),
                Border::new()
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .content(
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(8.0)
                            .children((
                                Button::new()
                                    .content(if root.qr_loading {
                                        "获取中…"
                                    } else if root.qr.is_some() {
                                        "重新获取二维码"
                                    } else {
                                        "获取二维码"
                                    })
                                    .is_enabled(!root.qr_loading && !root.login_confirming)
                                    .on_click(context.message(Message::Action(Action::StartQr))),
                                Button::new()
                                    .content("立即检查扫码状态")
                                    .is_enabled(
                                        root.qr.is_some()
                                            && !root.qr_polling
                                            && !root.qr_loading
                                            && !root.login_confirming,
                                    )
                                    .on_click(context.message(Message::Action(Action::PollQr))),
                            )),
                    ),
                Grid::new().height(1.0).background(ThemeBrush::CardStroke),
                cookie_panel,
            )),
        );

    Border::new()
        .padding(32.0)
        .content(
            Border::new()
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .content(content),
        )
        .into()
}

fn format_timestamp(value: i64) -> String {
    if value <= 0 {
        return "—".into();
    }
    chrono::DateTime::from_timestamp(value, 0)
        .map(|time| {
            time.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "—".into())
}
