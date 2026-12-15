use crate::app::App;
use crate::tui::{Keybindings, ui};
use std::io::Result;
use std::time::{Duration, Instant};

use crossterm::event::{self, KeyCode};
use ratatui::widgets::TableState;
use ratatui::DefaultTerminal;

// #[derive(Debug, Default)]
// pub struct Song {
//     artist: String,
//     title: String,
//     duration: String
// }

pub struct TUI<'a> {
    pub state: TableState,
    pub app: &'a mut App,
    pub progress: u64,
    last_seek: Option<Instant>,
    pub searching: bool,
    pub search_query: String,
    pub search_results: Vec<usize>,
    pub search_state: TableState,
    search_dirty: bool,
    last_search_input: Option<Instant>,
}

impl<'a> TUI<'a> {
    pub fn new(app: &'a mut App) -> Self {
        // let songs: Vec<TrackAudio> = vec![
        //     TrackAudio { artist: "RADWIMPS".into(), title: "Track One".into(), duration: "3:12".into() },
        //     TrackAudio { artist: "Dehumanizing Itatrain Worship".into(), title: "Track Two".into(), duration: "4:05".into() },
        //     TrackAudio { artist: "Awairo".into(), title: "Track Three".into(), duration: "2:59".into() },
        // ];

        Self{
            state: TableState::default().with_selected(0),
            app,
            progress: 0,
            last_seek: Some(Instant::now()),
            searching: false,
            search_query: String::new(),
            search_results: Vec::new(),
            search_state: TableState::default(),
            search_dirty: false,
            last_search_input: None,
        }
    }


    pub fn run(mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        let tick_rate = Duration::from_secs(1);
        let debounce_rate = Duration::from_millis(200);
        let mut last_tick = Instant::now();

        loop {
            terminal.draw(|frame| ui::render(&mut self, frame))?;

            let mut timeout = tick_rate.saturating_sub(last_tick.elapsed());
            if self.search_dirty {
                if let Some(last_input) = self.last_search_input {
                    let debounce = debounce_rate.saturating_sub(last_input.elapsed());
                    timeout = timeout.min(debounce);
                }
            }

            if !event::poll(timeout)? {
                if self.search_dirty
                    && self
                        .last_search_input
                        .is_some_and(|t| t.elapsed() >= debounce_rate)
                {
                    self.apply_search();
                }

                if last_tick.elapsed() >= tick_rate {
                    self.on_tick();
                    last_tick = Instant::now();
                }
                continue
            }

            if let Some(key) = event::read()?.as_key_press_event() {
                if self.searching {
                    match key.code {
                        KeyCode::Esc => self.exit_search(),
                        KeyCode::Enter => {
                            if let Some(sel) = self.search_state.selected() {
                                if let Some(&song_idx) = self.search_results.get(sel) {
                                    self.app.move_after_current(song_idx);
                                }
                            }
                            self.exit_search();
                        }
                        KeyCode::Tab => {
                            if self.search_dirty {
                                self.apply_search();
                            }
                            self.search_next();
                        }
                        KeyCode::BackTab => {
                            if self.search_dirty {
                                self.apply_search();
                            }
                            self.search_prev();
                        }
                        KeyCode::Backspace => {
                            self.search_query.pop();
                            self.search_dirty = true;
                            self.last_search_input = Some(Instant::now());
                        }
                        KeyCode::Char(c) => {
                            self.search_query.push(c);
                            self.search_dirty = true;
                            self.last_search_input = Some(Instant::now());
                        }
                        _ => {}
                    }
                    continue;
                }

                match key.code {
                    KeyCode::Char('q') => return Ok(()),

                    KeyCode::Char(Keybindings::SEEK_FORWARD) => self.seek_forward(10),
                    KeyCode::Char(Keybindings::SEEK_BACKWARD) => self.seek_backward(10),

                    KeyCode::Char(Keybindings::PAUSE) | KeyCode::Pause => self.app.toggle_pause(self.progress),

                    KeyCode::Char(Keybindings::NEXT_TRACK) => self.next_row(),
                    KeyCode::Char(Keybindings::PREV_TRACK) => self.prev_row(),
                    KeyCode::Char(Keybindings::SEARCH) => self.enter_search(),
                    _ => {}
                } 
            }
        }
    }

    fn enter_search(&mut self) {
        self.searching = true;
        self.search_query.clear();
        self.search_results = (0..self.app.songs.len()).collect();
        self.search_state = TableState::default();
        self.search_dirty = false;
        self.last_search_input = None;
    }

    fn exit_search(&mut self) {
        self.searching = false;
        self.search_query.clear();
        self.search_results.clear();
        self.search_state = TableState::default();
        self.search_dirty = false;
        self.last_search_input = None;

        if let Some(id) = self.app.current_song_idx() {
            self.state.select(Some(id));
        }
    }

    fn apply_search(&mut self) {
        let query = self.search_query.trim().to_lowercase();
        self.search_results = if query.is_empty() {
            (0..self.app.songs.len()).collect()
        } else {
            self.app
                .songs
                .iter()
                .enumerate()
                .filter(|(_, song)| {
                    song.track_title.to_lowercase().contains(&query)
                        || song.track_artist.to_lowercase().contains(&query)
                })
                .map(|(i, _)| i)
                .collect()
        };

        self.search_state = TableState::default();
        self.search_dirty = false;
        self.last_search_input = None;
    }

    fn search_next(&mut self) {
        if self.search_results.is_empty() {
            self.search_state.select(None);
            return;
        }

        let i = match self.search_state.selected() {
            Some(i) => {
                if i >= self.search_results.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.search_state.select(Some(i));
    }

    fn search_prev(&mut self) {
        if self.search_results.is_empty() {
            self.search_state.select(None);
            return;
        }

        let i = match self.search_state.selected() {
            Some(0) | None => self.search_results.len() - 1,
            Some(i) => i - 1,
        };
        self.search_state.select(Some(i));
    }

    fn next_row(&mut self) {
        let i = match self.state.selected() {
            Some(i) => {
                if i >= self.app.songs.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.state.select(Some(i));

        self.app.next_song().unwrap();
        self.progress = 0;
    }

    fn prev_row(&mut self) {
        let i = match self.state.selected() {
            Some(i) => {
                if i == 0 {
                    i
                } else {
                    i - 1
                }
            }
            None => 0,
        };
        self.state.select(Some(i));

        self.app.prev_song(&mut self.progress).unwrap();
        self.progress = 0;
    }

    fn seek_forward(&mut self, sec: u64) {
        if self
            .last_seek
            .is_some_and(|last| last.elapsed() < Duration::from_millis(300))
        {
            return;
        };

        self.app.seek_to(self.progress + sec, &mut self.progress);

        self.last_seek = Some(Instant::now());
    }

    fn seek_backward(&mut self, sec: u64) {
        if self
            .last_seek
            .is_some_and(|last| last.elapsed() < Duration::from_millis(300))
        {
            return;
        };

        self.app.seek_to(self.progress.saturating_sub(sec), &mut self.progress);

        self.last_seek = Some(Instant::now());
    }

    fn on_tick(&mut self) {
        let _ = self.app.handle_mpris_commands(&mut self.progress);

        if let Some(id) = self.app.current_song_idx() {
            self.state.select(Some(id));
        }

        if !self.app.music_player.is_paused() {
            self.progress += 1;
            self.app.mpris_progress(self.progress);
        }

        if self.progress >= self.max_duration() {
            self.next_row();
        }
    }

    pub fn max_duration(&self) -> u64 {
        self.app.get_current_song()
            .map(|song| song.track_duration)
            .unwrap_or(0)
    }

}
