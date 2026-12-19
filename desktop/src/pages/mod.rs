use std::rc::Rc;

use windows_reactor::*;

use crate::app::{is_active, Action, Field, Message, Page, Root, SettingField, TaskFilter};
use crate::models::{
    format_eta, format_size, format_speed, AccountSummary, FileItem, LocalEntry, ShareRecord,
    TaskItem, TaskKind,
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
        .pane_title("BaiduPCS-Rust")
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
        .width(300.0)
        .items_source(names)
        .selected_index(selected)
        .on_selection_changed(context.callback(move |index: Option<usize>| {
            let uid = index.and_then(|index| uids.get(index).copied());
            match uid {
                Some(uid) => Message::Action(Action::SwitchAccount(uid)),
                None => Message::Action(Action::RefreshSummary),
            }
        }));

    let summary = format!(
        "下载 {} · {}  上传 {} · {}",
        progress_label(&root.summary.download),
        format_speed(root.summary.download.speed),
        progress_label(&root.summary.upload),
        format_speed(root.summary.upload.speed),
    );
    let readonly = if root.readonly {
        "只读模式"
    } else {
        "可写"
    };

    Border::new()
        .padding(Thickness::new(24.0, 12.0, 24.0, 12.0))
        .background(ThemeBrush::CardBackground)
        .content(
            Grid::new()
                .rows([GridLength::Auto, GridLength::Auto])
                .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                .column_spacing(12.0)
                .row_spacing(6.0)
                .children((
                    account_picker,
                    TextBlock::new()
                        .grid_column(1)
                        .text(readonly)
                        .font_size(MUTED)
                        .vertical_alignment(VerticalAlignment::Center),
                    Button::new()
                        .grid_column(2)
                        .content("添加账号")
                        .on_click(context.message(Message::Action(Action::ShowLogin))),
                    TextBlock::new()
                        .grid_row(1)
                        .text(summary)
                        .font_size(MUTED)
                        .foreground(ThemeBrush::PrimaryText)
                        .text_wrapping(TextWrapping::Wrap),
                )),
        )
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

fn table_header(columns: &[(&str, f64)]) -> View {
    let mut grid = Grid::new()
        .column_spacing(10.0)
        .columns(columns.iter().map(|(_, width)| GridLength::Pixel(*width)));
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

fn file_menu(index: usize, context: &mut ViewContext<Root>) -> Menu {
    Menu::new(
        [
            MenuItem::item("open", "打开"),
            MenuItem::item("download", "下载"),
            MenuItem::item("rename", "重命名"),
            MenuItem::item("share", "分享"),
            MenuItem::item("cross_copy", "跨账号复制"),
            MenuItem::item("cross_move", "跨账号移动"),
            MenuItem::item("cross_download", "跨账号下载"),
            MenuItem::separator("sep"),
            MenuItem::item("delete", "删除"),
        ],
        context.callback(move |key: Key| {
            let action = match key.as_str().unwrap_or_default() {
                "open" => Action::FileOpen(index),
                "download" => Action::FileDownload,
                "rename" => Action::FileRename,
                "share" => Action::FileShare,
                "cross_copy" => Action::FileCrossCopy,
                "cross_move" => Action::FileCrossMove,
                "cross_download" => Action::FileCrossDownload,
                "delete" => Action::FileDelete,
                _ => Action::Refresh,
            };
            Message::Action(action)
        }),
    )
}

fn files_page(root: &Root, context: &mut ViewContext<Root>) -> View {
    let toolbar = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            Button::new()
                .content("上级")
                .on_click(context.message(Message::Action(Action::FileUp))),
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
        ));

    let path: View = if root.file_searching {
        TextBlock::new()
            .text(format!("搜索结果：{}", root.file_search))
            .font_size(14.0)
            .font_weight(FontWeight::SEMI_BOLD)
            .into()
    } else {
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
                Button::new()
                    .content(segment)
                    .on_click(context.message(Message::Action(Action::FileDir(target))))
                    .into(),
            );
        }
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(4.0)
            .children(crumbs)
            .into()
    };

    let search = TextBox::new()
        .width(260.0)
        .placeholder_text("搜索网盘文件")
        .text(&root.file_search)
        .on_text_changed(
            context.callback(|text: Rc<str>| Message::SetText(Field::FileSearch, text.to_string())),
        );
    let search_actions = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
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

    let selection = StackPanel::new().spacing(8.0).children((
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children((
                CheckBox::new()
                    .content("全选")
                    .is_checked(
                        !root.files.is_empty() && root.file_selected.len() == root.files.len(),
                    )
                    .on_click(
                        context.callback(move |_| Message::Action(Action::FileSelectVisible(true))),
                    ),
                Button::new()
                    .content("下载")
                    .on_click(context.message(Message::Action(Action::FileDownload))),
                Button::new()
                    .content("分享")
                    .on_click(context.message(Message::Action(Action::FileShare))),
                Button::new()
                    .content("复制")
                    .on_click(context.message(Message::Action(Action::FileCopy))),
                Button::new()
                    .content("移动")
                    .on_click(context.message(Message::Action(Action::FileMove))),
                Button::new()
                    .content("删除")
                    .on_click(context.message(Message::Action(Action::FileDelete))),
                TextBlock::new()
                    .text(format!(
                        "{} 项 · 已选 {}",
                        root.file_total,
                        root.file_selected.len()
                    ))
                    .font_size(MUTED)
                    .vertical_alignment(VerticalAlignment::Center),
            )),
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children((
                Button::new()
                    .content("跨账号复制")
                    .on_click(context.message(Message::Action(Action::FileCrossCopy))),
                Button::new()
                    .content("跨账号移动")
                    .on_click(context.message(Message::Action(Action::FileCrossMove))),
                Button::new()
                    .content("跨账号下载")
                    .on_click(context.message(Message::Action(Action::FileCrossDownload))),
            )),
    ));

    let sort = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            Button::new()
                .content(if root.file_sort == "name" {
                    "名称 ↓↑"
                } else {
                    "按名称"
                })
                .on_click(context.message(Message::Action(Action::FileSort("name".into())))),
            Button::new()
                .content("按时间")
                .on_click(context.message(Message::Action(Action::FileSort("time".into())))),
            Button::new()
                .content("按大小")
                .on_click(context.message(Message::Action(Action::FileSort("size".into())))),
        ));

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

    StackPanel::new()
        .spacing(12.0)
        .children((
            page_header("网盘管理", "浏览、搜索并管理当前账号的网盘文件", toolbar),
            notice_view(root, context),
            browse_row,
            sort,
            selection,
            Border::new()
                .corner_radius(8.0)
                .border_brush(ThemeBrush::CardStroke)
                .border_thickness(1.0)
                .content(StackPanel::new().children((
                    table_header(&[
                        ("", 40.0),
                        ("名称", 420.0),
                        ("大小", 100.0),
                        ("修改时间", 160.0),
                        ("操作", 260.0),
                    ]),
                    body,
                ))),
        ))
        .into()
}

fn file_table(root: &Root, context: &mut ViewContext<Root>) -> View {
    let files = Rc::new(root.files.clone());
    let selected = root.file_selected.clone();
    let revision = root.generation;
    let files_key = Rc::clone(&files);
    let rows: Vec<View> = files
        .iter()
        .enumerate()
        .map(|(index, item)| file_row(item, index, selected.contains(&item.fs_id), context))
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

fn file_row(item: &FileItem, index: usize, checked: bool, context: &mut ViewContext<Root>) -> View {
    let name = if item.is_dir() {
        Button::new()
            .content(format!("📁 {}", item.display_name()))
            .on_click(context.callback(move |_| Message::Action(Action::FileOpen(index))))
    } else {
        Button::new().content(format!("📄 {}", item.display_name()))
    };
    let size = if item.is_dir() {
        "—".to_string()
    } else {
        format_size(item.display_size())
    };
    let modified = format_timestamp(item.server_mtime);
    let actions = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(4.0)
        .children((
            Button::new()
                .content("下载")
                .on_click(context.message(Message::Action(Action::FileDownload))),
            Button::new()
                .content("改名")
                .on_click(context.message(Message::Action(Action::FileRename))),
            Button::new()
                .content("分享")
                .on_click(context.message(Message::Action(Action::FileShare))),
        ));
    let content = Grid::new()
        .columns([
            GridLength::Pixel(40.0),
            GridLength::Pixel(420.0),
            GridLength::Pixel(100.0),
            GridLength::Pixel(160.0),
            GridLength::Pixel(260.0),
        ])
        .column_spacing(10.0)
        .children((
            CheckBox::new()
                .is_checked(checked)
                .on_click(context.callback(move |_| Message::Action(Action::FileToggle(index)))),
            Border::new().grid_column(1).content(name),
            TextBlock::new()
                .grid_column(2)
                .text(size)
                .vertical_alignment(VerticalAlignment::Center),
            TextBlock::new()
                .grid_column(3)
                .text(modified)
                .font_size(MUTED)
                .vertical_alignment(VerticalAlignment::Center),
            Border::new().grid_column(4).content(actions),
        ));
    row_border(content.into(), Some(file_menu(index, context)))
}

fn local_page(root: &Root, context: &mut ViewContext<Root>) -> View {
    let toolbar = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            CheckBox::new()
                .content("全选")
                .is_checked(
                    !root.local_entries.is_empty()
                        && root.local_selected.len() == root.local_entries.len(),
                )
                .on_click(
                    context.callback(move |_| Message::Action(Action::LocalSelectVisible(true))),
                ),
            Button::new()
                .content("上级")
                .on_click(context.message(Message::Action(Action::LocalUp))),
            Button::new()
                .content("刷新")
                .on_click(context.message(Message::Action(Action::Refresh))),
            Button::new()
                .content("上传选中文件")
                .on_click(context.message(Message::Action(Action::LocalDownload))),
            Button::new()
                .content("选择文件上传")
                .on_click(context.message(Message::Action(Action::FileUpload))),
        ));
    let path = TextBlock::new()
        .text(if root.local_path.is_empty() {
            "默认下载目录".to_string()
        } else {
            root.local_path.clone()
        })
        .is_text_selection_enabled(true);
    let body = if root.local_loading {
        empty_state("正在读取本地目录…")
    } else if let Some(error) = &root.local_error {
        empty_state(&format!("读取失败：{error}"))
    } else if root.local_entries.is_empty() {
        empty_state("此目录为空")
    } else {
        local_table(root, context)
    };
    StackPanel::new()
        .spacing(12.0)
        .children((
            page_header(
                "本地文件",
                "浏览下载目录，选择文件上传到当前网盘目录",
                toolbar,
            ),
            notice_view(root, context),
            path,
            Border::new()
                .corner_radius(8.0)
                .border_brush(ThemeBrush::CardStroke)
                .border_thickness(1.0)
                .content(StackPanel::new().children((
                    table_header(&[
                        ("", 40.0),
                        ("名称", 480.0),
                        ("大小", 120.0),
                        ("修改时间", 180.0),
                    ]),
                    body,
                ))),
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
    let name = if entry.is_dir() {
        Button::new()
            .content(format!("📁 {}", entry.name))
            .on_click(context.callback(move |_| Message::Action(Action::LocalOpen(index))))
    } else {
        Button::new().content(format!("📄 {}", entry.name))
    };
    let size = entry.size.map(format_size).unwrap_or_else(|| "—".into());
    let content = Grid::new()
        .columns([
            GridLength::Pixel(40.0),
            GridLength::Pixel(480.0),
            GridLength::Pixel(120.0),
            GridLength::Pixel(180.0),
        ])
        .column_spacing(10.0)
        .children((
            CheckBox::new()
                .is_checked(checked)
                .on_click(context.callback(move |_| Message::Action(Action::LocalToggle(index)))),
            Border::new().grid_column(1).content(name),
            TextBlock::new()
                .grid_column(2)
                .text(size)
                .vertical_alignment(VerticalAlignment::Center),
            TextBlock::new()
                .grid_column(3)
                .text(entry.updated_at.clone())
                .font_size(MUTED)
                .vertical_alignment(VerticalAlignment::Center),
        ));
    row_border(content.into(), None)
}

fn tasks_page(root: &Root, context: &mut ViewContext<Root>, kind: TaskKind) -> View {
    let (title, subtitle, tasks) = match kind {
        TaskKind::Download => (
            "下载管理",
            "查看进度、暂停继续、删除任务，并定位下载目录",
            &root.downloads,
        ),
        TaskKind::Upload => ("上传管理", "管理上传队列与失败任务", &root.uploads),
        TaskKind::Transfer => ("转存管理", "从分享链接转存到当前账号网盘", &root.transfers),
        TaskKind::Folder => ("文件夹下载", "文件夹下载任务", &root.downloads),
    };
    let toolbar = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            Button::new()
                .content("刷新")
                .on_click(context.message(Message::Action(Action::Refresh))),
            if kind == TaskKind::Transfer {
                Button::new()
                    .content("新建转存")
                    .on_click(context.message(Message::Action(Action::TransferAdd)))
            } else {
                Button::new()
                    .content("打开下载目录")
                    .on_click(context.message(Message::Action(Action::TaskOpenFolder)))
            },
            Button::new()
                .content("清除失败")
                .on_click(context.message(Message::Action(Action::TaskClearFailed))),
        ));
    let filters = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            filter_button("全部", TaskFilter::All, root.task_filter, context),
            filter_button("进行中", TaskFilter::Active, root.task_filter, context),
            filter_button("已完成", TaskFilter::Completed, root.task_filter, context),
            filter_button("失败", TaskFilter::Failed, root.task_filter, context),
        ));
    let filtered: Vec<TaskItem> = tasks
        .iter()
        .filter(|task| match root.task_filter {
            TaskFilter::All => true,
            TaskFilter::Active => is_active(&task.status),
            TaskFilter::Completed => matches!(task.status.as_str(), "completed" | "success"),
            TaskFilter::Failed => matches!(task.status.as_str(), "failed" | "error"),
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
        .spacing(12.0)
        .children((
            page_header(title, subtitle, toolbar),
            notice_view(root, context),
            filters,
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
                                            .text("速度 / ETA")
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

fn task_row(task: &TaskItem, kind: TaskKind, context: &mut ViewContext<Root>) -> View {
    let active = is_active(&task.status);
    let id = task.id.clone();
    let progress = ProgressBar::new()
        .value(task.progress)
        .maximum(100.0)
        .show_error(matches!(task.status.as_str(), "failed" | "error"))
        .show_paused(task.status == "paused");
    let progress_info = StackPanel::new().spacing(4.0).children((
        progress,
        TextBlock::new()
            .text(format!(
                "{:.1}% · {} / {}",
                task.progress,
                format_size(task.done_bytes),
                format_size(task.total_bytes)
            ))
            .font_size(11.0)
            .foreground(ThemeBrush::PrimaryText),
    ));
    let speed = format!(
        "{}\n{}",
        format_speed(task.speed),
        format_eta(task.done_bytes, task.total_bytes, task.speed)
    );
    let mut actions: Vec<View> = Vec::new();
    if kind != TaskKind::Transfer {
        actions.push(
            Button::new()
                .content(if active { "暂停" } else { "继续" })
                .on_click(context.callback({
                    let id = id.clone();
                    move |_| {
                        Message::Action(if active {
                            Action::TaskPause(kind, id.clone())
                        } else {
                            Action::TaskResume(kind, id.clone())
                        })
                    }
                }))
                .into(),
        );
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
    actions.push(
        Button::new()
            .content("删除")
            .on_click(context.callback({
                let id = id.clone();
                move |_| Message::Action(Action::TaskDelete(kind, id.clone()))
            }))
            .into(),
    );
    actions.push(
        Button::new()
            .content("详情")
            .on_click(context.callback({
                let id = id.clone();
                move |_| Message::Action(Action::TaskDetail(kind, id.clone()))
            }))
            .into(),
    );
    if matches!(kind, TaskKind::Download | TaskKind::Upload) {
        actions.push(
            Button::new()
                .content("定位")
                .on_click(context.callback({
                    let id = id.clone();
                    move |_| Message::Action(Action::TaskOpenRemote(kind, id.clone()))
                }))
                .into(),
        );
    }
    if task.status == "scanning" {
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
    if task.status == "failed" || task.status == "error" || !task.detail.is_empty() {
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
                    .text(task.name.clone())
                    .font_weight(FontWeight::SEMI_BOLD)
                    .text_trimming(TextTrimming::CharacterEllipsis),
                TextBlock::new()
                    .text(task.detail.clone())
                    .font_size(11.0)
                    .foreground(ThemeBrush::PrimaryText)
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
        "downloading" => "下载中",
        "uploading" => "上传中",
        "transferring" => "转存中",
        "scanning" => "扫描中",
        "paused" => "已暂停",
        "completed" | "success" => "已完成",
        "failed" | "error" => "失败",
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
            let status = run
                .get("status")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("unknown");
            let started = run
                .get("started_at")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let summary = run
                .get("diff_summary")
                .map(|value| value.to_string())
                .unwrap_or_default();
            row_border(
                TextBlock::new()
                    .text(format!("{started} · {status} · {summary}"))
                    .font_size(12.0)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
                None,
            )
        })
        .collect();
    let runs_view: View = if root.subscription_runs_for.is_none() {
        Grid::new().height(0.0).into()
    } else {
        section_card(
            "运行历史",
            StackPanel::new().spacing(8.0).children((
                TextBox::new()
                    .header("筛选（状态 / 时间 / 文件名）")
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
    let rules = format!(
        "冲突 {} · 删除同步 {} · 排除 {} 条",
        sub.get("conflict_strategy")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("overwrite"),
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
    let content = Grid::new()
        .columns([
            GridLength::Pixel(260.0),
            GridLength::STAR,
            GridLength::Pixel(220.0),
        ])
        .column_spacing(12.0)
        .children((
            StackPanel::new().spacing(2.0).children((
                TextBlock::new()
                    .text(name)
                    .font_weight(FontWeight::SEMI_BOLD),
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
                .grid_column(2)
                .orientation(Orientation::Horizontal)
                .spacing(4.0)
                .children((
                    ToggleSwitch::new()
                        .is_on(enabled)
                        .on_toggled(context.callback(move |value: bool| {
                            Message::Action(Action::SubscriptionToggle(toggle_id.clone(), value))
                        })),
                    Button::new()
                        .content("立即同步")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::SubscriptionTrigger(trigger_id.clone()))
                        })),
                    Button::new()
                        .content("编辑")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::SubscriptionEdit(edit_id.clone()))
                        })),
                    Button::new()
                        .content("运行历史")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::SubscriptionRuns(runs_id.clone()))
                        })),
                    Button::new()
                        .content("取消扫描")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::SubscriptionCancelScan(scan_id.clone()))
                        })),
                    Button::new()
                        .content("删除")
                        .on_click(context.callback(move |_| {
                            Message::Action(Action::SubscriptionDelete(target_id.clone()))
                        })),
                )),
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
    StackPanel::new()
        .spacing(12.0)
        .children((
            page_header(
                "自动备份",
                "上传、下载与双向同步备份配置；查看任务明细与同步状态",
                toolbar,
            ),
            notice_view(root, context),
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
    let content = Grid::new()
        .rows([GridLength::Auto, GridLength::Auto])
        .columns([GridLength::Pixel(220.0), GridLength::STAR])
        .column_spacing(12.0)
        .row_spacing(6.0)
        .children((
            StackPanel::new().spacing(2.0).children((
                TextBlock::new()
                    .text(name)
                    .font_weight(FontWeight::SEMI_BOLD),
                TextBlock::new()
                    .text(direction_label)
                    .font_size(MUTED)
                    .foreground(ThemeBrush::PrimaryText),
            )),
            TextBlock::new()
                .grid_column(1)
                .text(format!("{local_path}\n→ {remote_path}"))
                .font_size(MUTED)
                .is_text_selection_enabled(true)
                .text_wrapping(TextWrapping::Wrap),
            StackPanel::new()
                .grid_row(1)
                .grid_column(0)
                .grid_column_span(2)
                .orientation(Orientation::Horizontal)
                .spacing(4.0)
                .children((
                    ToggleSwitch::new()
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
    let status = task
        .get("status_text")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("未知");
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
        done as f64 * 100.0 / total as f64
    } else {
        0.0
    };
    let cancel_id = id.clone();
    let delete_id = id.clone();
    let download_id = id.clone();
    let detail_id = id.clone();
    let content = Grid::new()
        .columns([
            GridLength::Pixel(300.0),
            GridLength::Pixel(140.0),
            GridLength::Pixel(360.0),
        ])
        .column_spacing(12.0)
        .children((
            StackPanel::new().spacing(2.0).children((
                TextBlock::new()
                    .text(name)
                    .font_weight(FontWeight::SEMI_BOLD),
                TextBlock::new()
                    .text(
                        task.get("source_url")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or_default(),
                    )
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
                    .text(format!("{} / {}", format_size(done), format_size(total)))
                    .font_size(11.0),
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(4.0)
                    .children((
                        Button::new()
                            .content("下载到本地")
                            .on_click(context.callback(move |_| {
                                Message::Action(Action::CloudDownload(download_id.clone()))
                            })),
                        Button::new()
                            .content("详情")
                            .on_click(context.callback(move |_| {
                                Message::Action(Action::CloudDetail(detail_id.clone()))
                            })),
                        Button::new()
                            .content("取消")
                            .on_click(context.callback(move |_| {
                                Message::Action(Action::CloudCancel(cancel_id.clone()))
                            })),
                        Button::new()
                            .content("删除")
                            .on_click(context.callback(move |_| {
                                Message::Action(Action::CloudDelete(delete_id.clone()))
                            })),
                    )),
            )),
        ));
    row_border(content.into(), None)
}

fn shares_page(root: &Root, context: &mut ViewContext<Root>) -> View {
    let toolbar = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            Button::new()
                .content("上一页")
                .on_click(context.message(Message::Action(Action::SharePage(-1)))),
            TextBlock::new()
                .text(format!("第 {} 页", root.share_page))
                .vertical_alignment(VerticalAlignment::Center),
            Button::new()
                .content("下一页")
                .on_click(context.message(Message::Action(Action::SharePage(1)))),
            Button::new()
                .content("刷新")
                .on_click(context.message(Message::Action(Action::Refresh))),
        ));
    let actions = StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(8.0)
        .children((
            Button::new()
                .content("取消选中分享")
                .on_click(context.message(Message::Action(Action::ShareCancelSelected))),
            Button::new()
                .content("修改有效期")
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
    let expired = record.is_dead();
    let content = Grid::new()
        .columns([
            GridLength::Pixel(40.0),
            GridLength::Pixel(340.0),
            GridLength::STAR,
            GridLength::Pixel(260.0),
        ])
        .column_spacing(10.0)
        .children((
            CheckBox::new()
                .is_checked(checked)
                .on_click(context.callback(move |_| Message::Action(Action::ShareToggle(index)))),
            StackPanel::new().grid_column(1).spacing(2.0).children((
                TextBlock::new()
                    .text(link)
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .foreground(if expired {
                        ThemeBrush::SystemCritical
                    } else {
                        ThemeBrush::PrimaryText
                    }),
                TextBlock::new()
                    .text(format!(
                        "{} · 浏览 {} · 下载 {} · 转存 {}",
                        if expired { "已失效" } else { "有效" },
                        record.view_count,
                        record.download_count,
                        record.transfer_count
                    ))
                    .font_size(MUTED),
            )),
            TextBlock::new()
                .grid_column(2)
                .text(record.typical_path.clone())
                .font_size(MUTED)
                .text_trimming(TextTrimming::CharacterEllipsis),
            StackPanel::new()
                .grid_column(3)
                .orientation(Orientation::Horizontal)
                .spacing(4.0)
                .children((
                    Button::new().content("复制链接").on_click(
                        context.callback(move |_| Message::Action(Action::ShareCopy(index))),
                    ),
                    Button::new().content("复制提取码").on_click(
                        context
                            .callback(move |_| Message::Action(Action::ShareCopyPassword(index))),
                    ),
                    TextBlock::new()
                        .text(if record.expired_type == 1 {
                            "永久".to_string()
                        } else {
                            format_timestamp(record.expired_time)
                        })
                        .font_size(MUTED)
                        .vertical_alignment(VerticalAlignment::Center),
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
    let quota = root
        .active_account()
        .map(account_quota)
        .unwrap_or_else(|| "未登录".into());
    let save = Button::new()
        .content("保存设置")
        .on_click(context.message(Message::Action(Action::SettingsSave)));

    let transfer_card = section_card(
        "传输默认值",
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
                        1024.0,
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
                    label("上传线程数").grid_row(3),
                    number_box(
                        root.settings.upload_threads as f64,
                        1.0,
                        64.0,
                        SettingField::UploadThreads,
                        context,
                    )
                    .grid_row(3),
                    label("上传分片 MB").grid_row(4),
                    number_box(
                        root.settings.upload_chunk_mb as f64,
                        1.0,
                        1024.0,
                        SettingField::UploadChunk,
                        context,
                    )
                    .grid_row(4),
                    label("上传并发任务").grid_row(5),
                    number_box(
                        root.settings.upload_concurrent as f64,
                        1.0,
                        32.0,
                        SettingField::UploadConcurrent,
                        context,
                    )
                    .grid_row(5),
                )),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .children((
                    TextBox::new()
                        .header("默认下载目录")
                        .width(520.0)
                        .text(&root.download_target)
                        .on_text_changed(context.callback(|text: Rc<str>| {
                            Message::SetText(Field::DownloadTarget, text.to_string())
                        })),
                    Button::new().content("选择…").on_click(
                        context.message(Message::Action(Action::SettingsPickDownloadDir)),
                    ),
                )),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .children((
                    ComboBox::new()
                        .header("下载冲突策略")
                        .width(220.0)
                        .items_source(["覆盖", "保留旧版本", "跳过"])
                        .selected_index(conflict_index(&root.settings.download_conflict, false))
                        .on_selection_changed(context.callback(|index: Option<usize>| {
                            Message::SetChoice(
                                Field::Setting(SettingField::DownloadConflict),
                                index.unwrap_or(0),
                            )
                        })),
                    ComboBox::new()
                        .header("上传冲突策略")
                        .width(220.0)
                        .items_source(["智能秒传", "覆盖", "保留旧版本", "跳过"])
                        .selected_index(conflict_index(&root.settings.upload_conflict, true))
                        .on_selection_changed(context.callback(|index: Option<usize>| {
                            Message::SetChoice(
                                Field::Setting(SettingField::UploadConflict),
                                index.unwrap_or(0),
                            )
                        })),
                )),
        )),
    );

    let network_card = section_card(
        "代理与通知",
        StackPanel::new().spacing(10.0).children((
            ComboBox::new()
                .header("代理类型")
                .width(220.0)
                .items_source(["不使用代理", "HTTP", "SOCKS5"])
                .selected_index(proxy_index(&root.settings.proxy))
                .on_selection_changed(context.callback(|index: Option<usize>| {
                    Message::SetChoice(Field::Setting(SettingField::ProxyType), index.unwrap_or(0))
                })),
            Grid::new()
                .columns([GridLength::Pixel(320.0), GridLength::Pixel(160.0)])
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
                )),
            Grid::new()
                .columns([GridLength::Pixel(320.0), GridLength::Pixel(320.0)])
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
                    TextBox::new()
                        .grid_column(1)
                        .header("代理密码（可选）")
                        .text(&root.settings.proxy_password)
                        .on_text_changed(context.callback(|text: Rc<str>| {
                            Message::SetText(
                                Field::Setting(SettingField::ProxyPassword),
                                text.to_string(),
                            )
                        })),
                )),
            ToggleSwitch::new()
                .header("代理故障时回退直连")
                .is_on(root.settings.proxy_allow_fallback)
                .on_toggled(context.callback(|value: bool| {
                    Message::SetBool(Field::Setting(SettingField::ProxyFallback), value)
                })),
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .children((
                    Button::new()
                        .content("测试代理")
                        .on_click(context.message(Message::Action(Action::SettingsTestProxy))),
                    Button::new()
                        .content("测试通知")
                        .on_click(context.message(Message::Action(Action::SettingsTestNotify))),
                )),
            ToggleSwitch::new()
                .header("启用任务通知")
                .is_on(root.settings.notify_enabled)
                .on_toggled(context.callback(|value: bool| {
                    Message::SetBool(Field::Setting(SettingField::NotifyEnabled), value)
                })),
            TextBlock::new()
                .text("Gotify")
                .font_weight(FontWeight::SEMI_BOLD),
            ToggleSwitch::new()
                .header("启用 Gotify")
                .is_on(root.settings.gotify_enabled)
                .on_toggled(context.callback(|value: bool| {
                    Message::SetBool(Field::Setting(SettingField::GotifyEnabled), value)
                })),
            Grid::new()
                .columns([GridLength::Pixel(360.0), GridLength::Pixel(260.0)])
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
                    TextBox::new()
                        .grid_column(1)
                        .header("App Token")
                        .text(&root.settings.gotify_app_token)
                        .on_text_changed(context.callback(|text: Rc<str>| {
                            Message::SetText(
                                Field::Setting(SettingField::GotifyToken),
                                text.to_string(),
                            )
                        })),
                )),
            number_box(
                root.settings.gotify_priority as f64,
                0.0,
                10.0,
                SettingField::GotifyPriority,
                context,
            )
            .header("Gotify 优先级"),
            TextBlock::new()
                .text("Webhook")
                .font_weight(FontWeight::SEMI_BOLD),
            ToggleSwitch::new()
                .header("启用通用 Webhook")
                .is_on(root.settings.webhook_enabled)
                .on_toggled(context.callback(|value: bool| {
                    Message::SetBool(Field::Setting(SettingField::WebhookEnabled), value)
                })),
            Grid::new()
                .columns([GridLength::Pixel(440.0), GridLength::Pixel(140.0)])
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
                )),
            Grid::new()
                .columns([GridLength::STAR, GridLength::STAR])
                .rows([GridLength::Auto, GridLength::Auto])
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
                        .header("转存完成")
                        .is_on(root.settings.notify_upload)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(Field::Setting(SettingField::NotifyUpload), value)
                        })),
                    ToggleSwitch::new()
                        .grid_row(1)
                        .header("分享同步")
                        .is_on(root.settings.notify_share_sync)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(Field::Setting(SettingField::NotifyShareSync), value)
                        })),
                    ToggleSwitch::new()
                        .grid_row(1)
                        .grid_column(1)
                        .header("自动备份")
                        .is_on(root.settings.notify_autobackup)
                        .on_toggled(context.callback(|value: bool| {
                            Message::SetBool(Field::Setting(SettingField::NotifyAutobackup), value)
                        })),
                )),
        )),
    );

    let share_card = section_card(
        "分享临时目录与规则",
        StackPanel::new().spacing(10.0).children((
            StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(8.0)
                .children((
                    TextBox::new()
                        .header("分享直下临时目录")
                        .width(520.0)
                        .text(&root.settings.share_temp_dir)
                        .on_text_changed(context.callback(|text: Rc<str>| {
                            Message::SetText(
                                Field::Setting(SettingField::ShareTempDir),
                                text.to_string(),
                            )
                        })),
                    Button::new()
                        .content("选择…")
                        .on_click(context.message(Message::Action(Action::SettingsPickShareTemp))),
                )),
            TextBlock::new()
                .text("订阅编辑器中可维护包含/排除规则；以下词表会作为快速选择项保存。")
                .font_size(MUTED)
                .text_wrapping(TextWrapping::Wrap),
            TextBox::new()
                .header("排除通配符词表（逗号/换行分隔）")
                .accepts_return(true)
                .text_wrapping(TextWrapping::Wrap)
                .height(90.0)
                .text(root.settings.exclude_preset_rules.join(", "))
                .on_text_changed(context.callback(|text: Rc<str>| {
                    Message::SetText(
                        Field::Setting(SettingField::ExcludePresets),
                        text.to_string(),
                    )
                })),
            TextBox::new()
                .header("排除正则词表（逗号/换行分隔）")
                .accepts_return(true)
                .text_wrapping(TextWrapping::Wrap)
                .height(90.0)
                .text(root.settings.exclude_regex_preset_rules.join(", "))
                .on_text_changed(context.callback(|text: Rc<str>| {
                    Message::SetText(
                        Field::Setting(SettingField::ExcludeRegexPresets),
                        text.to_string(),
                    )
                })),
        )),
    );

    let ui_card = section_card(
        "界面偏好",
        StackPanel::new().spacing(10.0).children((
            ToggleSwitch::new()
                .header("按账号记忆上次浏览目录")
                .is_on(root.settings.ui_remember_path)
                .on_toggled(context.callback(|value: bool| {
                    Message::SetBool(Field::Setting(SettingField::UiRememberPath), value)
                })),
            ToggleSwitch::new()
                .header("显示账号快捷切换条")
                .is_on(root.settings.ui_quick_bar)
                .on_toggled(context.callback(|value: bool| {
                    Message::SetBool(Field::Setting(SettingField::UiQuickBar), value)
                })),
            ToggleSwitch::new()
                .header("高亮失效分享")
                .is_on(root.settings.ui_highlight_dead_shares)
                .on_toggled(context.callback(|value: bool| {
                    Message::SetBool(Field::Setting(SettingField::UiHighlightDead), value)
                })),
            TextBlock::new()
                .text("界面统一使用简体中文并跟随系统明暗主题、高对比度与 DPI 缩放。")
                .font_size(MUTED)
                .text_wrapping(TextWrapping::Wrap),
        )),
    );

    let encryption_card = section_card(
        "加密密钥",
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
                        .content("复制导出密钥")
                        .on_click(context.message(Message::Action(Action::EncryptionExport))),
                    Button::new()
                        .content("删除密钥")
                        .on_click(context.message(Message::Action(Action::EncryptionDelete))),
                )),
        )),
    );

    let accounts_card = section_card(
        "账号与配额",
        StackPanel::new().spacing(10.0).children((
            TextBlock::new().text(quota).font_size(MUTED),
            StackPanel::new().children(account_rows),
            Button::new()
                .content("添加账号")
                .on_click(context.message(Message::Action(Action::ShowLogin))),
        )),
    );

    StackPanel::new()
        .spacing(14.0)
        .children((
            page_header(
                "系统设置",
                "所有设置保存在 %LOCALAPPDATA%\\BaiduPCS-Rust",
                save,
            ),
            notice_view(root, context),
            accounts_card,
            transfer_card,
            network_card,
            share_card,
            ui_card,
            encryption_card,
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
            "smart_dedup" => 0,
            "overwrite" => 1,
            "versioned" => 2,
            _ => 3,
        }
    } else {
        match value {
            "overwrite" => 0,
            "versioned" => 1,
            _ => 2,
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
        .get("configured")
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
    let content = Grid::new()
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
                .spacing(4.0)
                .children((
                    Button::new().content("切换").on_click(
                        context.callback(move |_| Message::Action(Action::SwitchAccount(uid))),
                    ),
                    Button::new().content("删除").on_click(
                        context
                            .callback(move |_| Message::Action(Action::DeleteAccount(delete_uid))),
                    ),
                )),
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

    let cookie_panel = StackPanel::new().spacing(8.0).children((
        TextBox::new()
            .header("Cookie 登录")
            .placeholder_text("粘贴 pan.baidu.com 的完整 Cookie")
            .accepts_return(true)
            .text_wrapping(TextWrapping::Wrap)
            .height(120.0)
            .text(&root.cookie_input)
            .on_text_changed(
                context.callback(|text: Rc<str>| Message::SetText(Field::Cookie, text.to_string())),
            ),
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .children((
                Button::new()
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
                        !root.cookie_loading
                            && !root.login_confirming
                            && !root.cookie_input.trim().is_empty(),
                    )
                    .on_click(
                        context.message(Message::Action(if root.accounts.is_empty() {
                            Action::CookieLogin
                        } else {
                            Action::AddAccountCookie
                        })),
                    ),
                Button::new()
                    .content("返回")
                    .on_click(context.message(Message::Action(Action::Navigate(Page::Files)))),
            )),
        TextBlock::new()
            .text(root.cookie_error.as_deref().unwrap_or_default())
            .foreground(ThemeBrush::PrimaryText)
            .text_wrapping(TextWrapping::Wrap),
    ));

    let content = Border::new()
        .max_width(640.0)
        .padding(32.0)
        .corner_radius(16.0)
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(1.0)
        .content(
            StackPanel::new().spacing(18.0).children((
                notice_view(root, context),
                TextBlock::new()
                    .text("BaiduPCS-Rust")
                    .font_size(30.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .horizontal_alignment(HorizontalAlignment::Center),
                TextBlock::new()
                    .text("使用百度 App 扫码，或粘贴 Cookie 添加账号")
                    .foreground(ThemeBrush::PrimaryText)
                    .horizontal_alignment(HorizontalAlignment::Center),
                Border::new()
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .content(qr_area),
                TextBlock::new()
                    .text(&root.qr_status)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .text_wrapping(TextWrapping::Wrap),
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
                            .content("我已扫码，立即检查")
                            .is_enabled(
                                root.qr.is_some()
                                    && !root.qr_polling
                                    && !root.qr_loading
                                    && !root.login_confirming,
                            )
                            .on_click(context.message(Message::Action(Action::PollQr))),
                    )),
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
