use std::path::PathBuf;
use rand::seq::SliceRandom;
use crate::audio::MusicPlayer;
use crate::scanner::scanner::TrackAudio;
use crate::tui::TUI;
use crate::scanner;
use crate::mpris::{Mpris, MprisCommand};
use crate::rpc::Rpc;

pub struct App {
    pub music_player: MusicPlayer,
    music_path: PathBuf,
    pub songs: Vec<TrackAudio>,
    current_song: Option<usize>,
    pub mpris: Mpris,
    pub rpc: Rpc,
    shuffle: bool,
}

impl App {
    pub fn new(music_path: PathBuf, shuffle: bool) -> Result<Self, Box<dyn std::error::Error>> {
        Self::validate_path(&music_path)?;

        Ok(Self {
            music_player: MusicPlayer::new()?,
            music_path,
            songs: Vec::new(),
            current_song: Some(0),
            mpris: Mpris::new()?,
            rpc: Rpc::new(),
            shuffle,
        })
    }

    fn validate_path(path: &PathBuf) -> Result<(), Box<dyn std::error::Error>> {
        if !path.exists() {
            return Err(format!("Path is not exist: {}", path.display()).into());
        }

        if !path.is_dir() {
            return Err(format!("Path is not a directory: {}", path.display()).into());
        }

        Ok(())
    }

    pub fn get_current_song(&self) -> Option<&TrackAudio>{
        self.current_song
            .and_then(|i| self.songs.get(i))
    }

    pub fn current_song_idx(&self) -> Option<usize> {
        self.current_song
    }

    fn select_song(&mut self, id: usize) {
        self.current_song = Some(id)
    }

    pub fn move_after_current(&mut self, song_idx: usize) {
        let Some(mut current) = self.current_song else {
            return;
        };

        if song_idx == current || song_idx == current + 1 {
            return;
        }

        let song = self.songs.remove(song_idx);
        if song_idx < current {
            current -= 1;
            self.current_song = Some(current);
        }

        let insert_pos = (current + 1).min(self.songs.len());
        self.songs.insert(insert_pos, song);
    }

    pub fn next_song(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if self.current_song.unwrap() == self.songs.len() - 1 {
            self.select_song(0)
        } else {
            self.select_song(self.current_song.unwrap() + 1)
        }

        self.update_song()?;

        Ok(())
    }

    pub fn prev_song(&mut self, progress: &mut u64) -> Result<(), Box<dyn std::error::Error>> {
        if self.current_song.unwrap() == 0 {
            *progress = 0;
            self.music_player.seek(0);
            self.mpris.seeked(0);
            if let Some(song) = self.get_current_song() {
                self.rpc.update(song, 0, self.music_player.is_paused());
            }
            return Ok(())
        }

        self.select_song(
            self.current_song.unwrap() - 1);

        self.update_song()?;

        Ok(())
    }

    fn update_song(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(i) = self.current_song {
            if let Some(song) = self.songs.get(i) {
                self.music_player.play_file(song.path.as_str())?;

                let track_id = format!(
                    "/org/mpris/MediaPlayer2/Track/{i}"
                );
                self.mpris.update_song(&song, track_id);
                self.mpris.set_playback_status(false);
                self.mpris.set_position(0);
                self.rpc.update(&song, 0, false);
            }
        }

        Ok(())
    }

    pub fn toggle_pause(&mut self, progress: u64) {
        self.music_player.pause();
        let is_paused = self.music_player.is_paused();
        self.mpris.set_playback_status(is_paused);
        if let Some(song) = self.get_current_song() {
            self.rpc.update(song, progress, is_paused);
        }
    }

    pub fn seek_to(&mut self, position: u64, progress: &mut u64) {
        let duration = self.get_current_song()
            .map(|song| song.track_duration)
            .unwrap_or(0);

        let position = position.min(duration);

        self.music_player.seek(position);
        *progress = position;
        self.mpris.seeked(position);

        let is_paused = self.music_player.is_paused();
        if let Some(song) = self.get_current_song() {
            self.rpc.update(song, position, is_paused);
        }
    }

    pub fn mpris_progress(&self, progress: u64) {
        self.mpris.set_position(progress);
    }

    pub fn handle_mpris_commands(&mut self, progress: &mut u64) -> Result<(), Box<dyn std::error::Error>> {
        while let Some(cmd) = self.mpris.poll_command() {
            match cmd {
                MprisCommand::Seek(offset) => {
                    let current = *progress as i64;
                    let offset = offset.as_micros() / 1_000_000;

                    let target = (current + offset).max(0) as u64;
                    self.seek_to(target, progress);
                }
                MprisCommand::SetPosition { track_id, position } => {
                    let Some(current_id) = self.current_track_id() else {
                        continue;
                    };

                    if track_id != current_id {
                        continue;
                    }

                    let target = (position.as_micros() / 1_000_000).max(0) as u64;
                    self.seek_to(target, progress)
                }
                MprisCommand::Next => {
                    self.next_song()?;
                    *progress =0;
                }
                MprisCommand::Previous => {
                    self.prev_song(progress)?;
                }
                MprisCommand::PlayPause => {
                    self.toggle_pause(*progress);
                }
                MprisCommand::Play => {
                    if self.music_player.is_paused() {
                        self.toggle_pause(*progress);
                    }
                }
                MprisCommand::Pause => {
                    if !self.music_player.is_paused() {
                        self.toggle_pause(*progress);
                    }
                }
            }
        }
        Ok(())
    }

    fn current_track_id(&self) -> Option<String> {
        self.current_song
            .map(|i| format!("/org/mpris/MediaPlayer2/Track/{i}"))
    }

    pub fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.songs = scanner::scan_music(&self.music_path)?;

        if self.shuffle {
            self.songs.shuffle(&mut rand::rng())
        }

        self.update_song()?;

        ratatui::run(|term| 
            TUI::new(self).run(term)
        )?;

        Ok(())
    }
}
