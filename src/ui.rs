use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Cell, Clear, Paragraph, Row, Table, Wrap};

use crate::app::{App, NoticeLevel, state_label};
use crate::virsh::{URI, Vm, VmState};

fn state_style(state: &VmState) -> Style {
    let color = match state {
        VmState::Running => Color::Green,
        VmState::Paused => Color::Yellow,
        VmState::Blocked => Color::Magenta,
        VmState::Crashed => Color::Red,
        VmState::PmSuspended => Color::Blue,
        VmState::ShutOff => Color::DarkGray,
        VmState::Other(_) => Color::Gray,
    };
    Style::new().fg(color)
}

fn centered(width: u16, height: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(area.height.saturating_sub(height) / 2),
            Constraint::Length(height),
            Constraint::Min(0),
        ])
        .split(area);
    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(area.width.saturating_sub(width) / 2),
            Constraint::Length(width),
            Constraint::Min(0),
        ])
        .split(vertical[1]);
    horizontal[1]
}

fn header(f: &mut Frame, app: &App, area: Rect) {
    let t = app.lang.text();
    let mut spans = vec![
        Span::styled(
            format!(" {} ", t.title),
            Style::new()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(URI, Style::new().fg(Color::DarkGray)),
        Span::raw("  "),
        Span::styled(
            format!("[{}]", app.lang.code()),
            Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        ),
    ];
    if let Some(err) = &app.conn_error {
        spans.push(Span::raw("  "));
        spans.push(Span::styled(
            format!("⚠ {}: {}", t.conn_failed, err.lines().next().unwrap_or("")),
            Style::new().fg(Color::Red),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn vm_table(f: &mut Frame, app: &mut App, area: Rect) {
    let t = app.lang.text();
    let vms = app.vms.as_deref().unwrap_or(&[]);
    let title = format!(" {} ({}) ", t.panel_vms, vms.len());
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(Color::DarkGray))
        .title(Span::styled(title, Style::new().fg(Color::Cyan)));

    if vms.is_empty() {
        let msg = if app.vms.is_none() {
            t.loading
        } else {
            t.no_vms
        };
        f.render_widget(
            Paragraph::new(msg)
                .style(Style::new().fg(Color::DarkGray))
                .alignment(Alignment::Center)
                .block(block),
            area,
        );
        return;
    }

    let widths = [
        Constraint::Length(4),
        Constraint::Min(16),
        Constraint::Length(14),
        Constraint::Length(5),
    ];

    let rows: Vec<Row> = vms
        .iter()
        .enumerate()
        .map(|(i, vm)| {
            let selected = i == app.selected;
            let row_style = if selected {
                Style::new()
                    .bg(Color::Rgb(28, 42, 66))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new()
            };
            let cursor = if selected { "▶" } else { " " };
            let cells = vec![
                Cell::from(format!(
                    "{cursor}{}",
                    vm.id
                        .map(|i| i.to_string())
                        .unwrap_or_else(|| t.dash.into())
                )),
                Cell::from(vm.name.clone()),
                Cell::from(state_label(app.lang, &vm.state)).style(state_style(&vm.state)),
                Cell::from(if vm.autostart { t.yes } else { t.no }).style(if vm.autostart {
                    Style::new().fg(Color::Green)
                } else {
                    Style::new().fg(Color::DarkGray)
                }),
            ];
            Row::new(cells).style(row_style)
        })
        .collect();

    let header_row = Row::new(vec![
        Cell::from(t.col_id),
        Cell::from(t.col_name),
        Cell::from(t.col_state),
        Cell::from(t.col_auto),
    ])
    .style(
        Style::new()
            .fg(Color::Gray)
            .add_modifier(Modifier::UNDERLINED),
    );

    let table = Table::new(rows, widths)
        .header(header_row)
        .column_spacing(1)
        .block(block);

    f.render_stateful_widget(table, area, &mut app.table);
}

fn details_lines(app: &App, vm: &Vm) -> Vec<Line<'static>> {
    let t = app.lang.text();
    let dash = t.dash;
    let kv = |label: &str, value: String| {
        Line::from(vec![
            Span::styled(format!("{label:<12}"), Style::new().fg(Color::Gray)),
            Span::raw(value),
        ])
    };

    let mut lines = Vec::new();
    lines.push(Line::from(vec![
        Span::styled(format!("{:<12}", t.lab_state), Style::new().fg(Color::Gray)),
        Span::styled(
            state_label(app.lang, &vm.state).to_string(),
            state_style(&vm.state).add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(kv(
        t.lab_id,
        vm.id.map(|i| i.to_string()).unwrap_or_else(|| dash.into()),
    ));
    lines.push(kv(
        t.lab_cpus,
        vm.vcpus
            .map(|c| c.to_string())
            .unwrap_or_else(|| dash.into()),
    ));
    lines.push(kv(
        t.lab_mem,
        vm.memory_mib()
            .map(|m| format!("{m} MiB"))
            .unwrap_or_else(|| dash.into()),
    ));
    lines.push(kv(
        t.lab_auto,
        if vm.autostart {
            t.yes.into()
        } else {
            t.no.into()
        },
    ));
    lines.push(kv(
        t.lab_net,
        if vm.net.is_empty() {
            dash.into()
        } else {
            vm.net.join(", ")
        },
    ));
    lines.push(Line::from(""));
    lines.push(kv(
        t.lab_uuid,
        if vm.uuid.is_empty() {
            dash.into()
        } else {
            vm.uuid.clone()
        },
    ));
    lines
}

fn details(f: &mut Frame, app: &App, area: Rect) {
    let t = app.lang.text();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(Color::DarkGray))
        .title(Span::styled(
            format!(" {} ", t.panel_details),
            Style::new().fg(Color::Cyan),
        ));

    let lines = match app.current() {
        Some(vm) => details_lines(app, vm),
        None => vec![
            Line::from(Span::styled(
                t.no_selection,
                Style::new().fg(Color::DarkGray),
            )),
            Line::from(Span::styled(t.pick_hint, Style::new().fg(Color::DarkGray))),
        ],
    };

    f.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false }),
        area,
    );
}

fn footer(f: &mut Frame, app: &App, area: Rect) {
    let t = app.lang.text();
    let keys: Vec<Span> = t
        .footer
        .iter()
        .flat_map(|(k, d)| {
            vec![
                Span::styled(
                    format!(" {k} "),
                    Style::new().fg(Color::Black).bg(Color::Gray),
                ),
                Span::styled(format!("{d}   "), Style::new().fg(Color::DarkGray)),
            ]
        })
        .collect();

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(2), Constraint::Length(1)])
        .split(area);

    f.render_widget(
        Paragraph::new(Line::from(keys)).wrap(Wrap { trim: true }),
        chunks[0],
    );

    let notice_line = match &app.notice {
        Some(n) => {
            let style = match n.level {
                NoticeLevel::Info => Style::new().fg(Color::Green),
                NoticeLevel::Warn => Style::new().fg(Color::Yellow),
                NoticeLevel::Error => Style::new().fg(Color::Red).add_modifier(Modifier::BOLD),
            };
            Line::from(Span::styled(format!(" {}", n.text), style))
        }
        None => Line::from(Span::styled(
            format!(" l — {}   ? — {}", t.lang_switch, t.help_title),
            Style::new().fg(Color::DarkGray),
        )),
    };
    f.render_widget(Paragraph::new(notice_line), chunks[1]);
}

fn confirm_popup(f: &mut Frame, app: &App) {
    let Some(confirm) = &app.confirm else { return };
    let t = app.lang.text();
    let area = centered(64, 7, f.area());
    let body = [
        Line::from(Span::styled(
            t.confirm_body.replacen("{}", &confirm.vm, 1),
            Style::new().fg(Color::White),
        )),
        Line::from(""),
        Line::from(Span::styled(
            t.confirm_hint,
            Style::new().fg(Color::DarkGray),
        )),
    ];
    let popup = Paragraph::new(body.to_vec())
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Double)
                .border_style(Style::new().fg(Color::Red))
                .title(Span::styled(
                    format!(" {} ", t.confirm_title),
                    Style::new().fg(Color::Red).add_modifier(Modifier::BOLD),
                ))
                .style(Style::new().bg(Color::Rgb(20, 20, 24))),
        );
    f.render_widget(Clear, area);
    f.render_widget(popup, area);
}

fn help_popup(f: &mut Frame, app: &App) {
    if !app.show_help {
        return;
    }
    let t = app.lang.text();
    let height = t.help.len() as u16 + 4;
    let area = centered(66, height, f.area());
    let mut lines: Vec<Line> = Vec::new();
    for (key, desc) in t.help {
        lines.push(Line::from(vec![
            Span::styled(format!(" {key:<16}"), Style::new().fg(Color::Yellow)),
            Span::raw(desc.to_string()),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        format!(" {} ", t.help_close),
        Style::new().fg(Color::DarkGray),
    )));
    let popup = Paragraph::new(lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(Color::Cyan))
            .title(Span::styled(
                format!(" {} ", t.help_title),
                Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ))
            .style(Style::new().bg(Color::Rgb(16, 18, 24))),
    );
    f.render_widget(Clear, area);
    f.render_widget(popup, area);
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(6),
            Constraint::Length(3),
        ])
        .split(area);

    header(f, app, chunks[0]);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(chunks[1]);

    vm_table(f, app, body[0]);
    details(f, app, body[1]);
    footer(f, app, chunks[2]);

    confirm_popup(f, app);
    help_popup(f, app);
}
