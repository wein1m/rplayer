use ratatui::layout::{Alignment, Constraint, Flex, Layout, Margin, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Gauge, Padding, Paragraph, Row, Scrollbar,
    ScrollbarOrientation, ScrollbarState, Table,
};
use ratatui::Frame;

use crate::tui::Colors;
use super::app::TUI;

pub fn render(tui: &mut TUI, frame: &mut Frame) {
    let layout = Layout::vertical([
        Constraint::Fill(2), 
        Constraint::Length(5)
    ]);
    let rects = frame.area().layout_vec(&layout);

    render_table(tui, frame, rects[0]);
    render_player(tui, frame, rects[1]);
}

fn render_player(tui: &mut TUI, frame: &mut Frame, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Thick)
        .border_style(Style::default().fg(Colors::BORDER))
        .padding(Padding::horizontal(1));
    
    frame.render_widget(&block, area);

    let inner = block.inner(area);

    let [top, bottom] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(1)
    ])
    .areas(inner);

    let [title, controls, duration] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Fill(1),
        Constraint::Fill(1),
    ])
    .flex(Flex::SpaceBetween)
    .areas(top);

    let track_title = tui.app.get_current_song()
        .map(|song| song.track_title.as_str())
        .unwrap_or("");

    let controls_icon = if tui.app.music_player.is_paused() {
        "󰒮 󰐊 󰒭"
    } else {
        "󰒮 󰏤 󰒭"
    };

    frame.render_widget(
        Paragraph::new(track_title).alignment(Alignment::Left), 
        title
    );
    frame.render_widget(
        Paragraph::new(controls_icon).alignment(Alignment::Center),
        controls
    );

    frame.render_widget(
        Paragraph::new(format!(
        "{} / {}",
        format_time(tui.progress),
        format_time(tui.max_duration()),
    )
    ).alignment(Alignment::Right)
    ,duration);

    let ratio = tui.progress as f64 / tui.max_duration() as f64;

    let progress_bar = Gauge::default()
        .label("")
        .ratio(ratio)
        .gauge_style(
            Style::default()
                .fg(Colors::BG_HOVER)
                .bg(Color::Black)
        );

    frame.render_widget(progress_bar, bottom); 
}


fn render_table(tui: &mut TUI, frame: &mut Frame, area: Rect) {
    let row_style = Style::default().fg(Colors::TEXT);
    let selected_row_style = Style::default()
        .bg(Colors::BG_HOVER)
        .fg(Colors::TEXT_HOVER);

    let header = ["Artist", "Title", "Duration"]
        .into_iter()
        .map(Cell::from)
        .collect::<Row>()
        .bottom_margin(1)
    ;

    let title = if tui.searching {
        format!("  /{}  ", tui.search_query)
    } else {
        String::from("  Song List  ")
    };

    let block = Block::default()
        .title_alignment(Alignment::Center)
        .title(title).bold()
        .borders(Borders::ALL)
        .border_type(BorderType::Thick)
        .border_style(Style::default().fg(Colors::BORDER))
        .padding(Padding::uniform(1))
    ;

    let rows: Vec<Row> = if tui.searching {
        tui.search_results
            .iter()
            .filter_map(|&idx| tui.app.songs.get(idx))
            .map(|song| {
                Row::new([
                    Cell::from(song.track_artist.as_str()),
                    Cell::from(song.track_title.as_str()),
                    Cell::from(format_time(song.track_duration))
                ])
                .style(row_style)
            })
            .collect()
    } else {
        tui.app.songs.iter().map(|song| {
            Row::new([
                Cell::from(song.track_artist.as_str()),
                Cell::from(song.track_title.as_str()),
                Cell::from(format_time(song.track_duration))
            ])
            .style(row_style)
        })
        .collect()
    };

    let total = rows.len();
    let visible_rows = block.inner(area).height.saturating_sub(2) as usize;
    let table_state = if tui.searching {
        &mut tui.search_state
    } else {
        &mut tui.state
    };

    if visible_rows > 0 {
        if let Some(selected) = table_state.selected() {
            let half = visible_rows / 2;
            let max_offset = total.saturating_sub(visible_rows);
            *table_state.offset_mut() = selected.saturating_sub(half).min(max_offset);
        }
    }

    let t = Table::new(
        rows, 
        [           
            Constraint::Percentage(30),
            Constraint::Percentage(50),
            Constraint::Percentage(20),
        ],
    )
    .header(header)
    .block(block)
    .row_highlight_style(selected_row_style);

    let scroll_pos = table_state.selected().unwrap_or(0);
    frame.render_stateful_widget(t, area, table_state);

    let mut scrollbar_state = ScrollbarState::new(total)
        .position(scroll_pos);

    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .begin_symbol(None)
        .end_symbol(None)
        .track_symbol(None)
        .thumb_symbol("│")
        .thumb_style(Style::default().fg(Colors::TEXT));

    frame.render_stateful_widget(
        scrollbar,
        area.inner(Margin {
            vertical: 2,
            horizontal: 1,
        }),
        &mut scrollbar_state,
    );
}

pub fn format_time(secs: u64) -> String {
    let min = secs / 60;
    let sec = secs % 60;

    format!("{:02}:{:02}", min, sec)
}
