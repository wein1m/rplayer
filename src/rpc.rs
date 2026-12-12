use std::sync::mpsc::{channel, Sender};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use discord_rich_presence::{
    activity::{Activity, ActivityType, Assets, Timestamps},
    DiscordIpc, DiscordIpcClient,
};

use crate::scanner::scanner::TrackAudio;

const CLIENT_ID: &str = "1578811836172603466";

enum RpcMsg {
    Update {
        title: String,
        artist: String,
        duration: u64,
        progress: u64,
        is_paused: bool,
    },
}

pub struct Rpc {
    tx: Sender<RpcMsg>,
}

impl Rpc {
    pub fn new() -> Self {
        let (tx, rx) = channel::<RpcMsg>();

        thread::spawn(move || {
            let mut client = DiscordIpcClient::new(CLIENT_ID);
            let mut connected = client.connect().is_ok();

            while let Ok(msg) = rx.recv() {
                if !connected {
                    connected = client.connect().is_ok();
                }

                if !connected {
                    continue;
                }

                match msg {
                    RpcMsg::Update {
                        title,
                        artist,
                        duration,
                        progress,
                        is_paused,
                    } => {
                        let state_text = if is_paused {
                            format!("{artist} (Pwaused)")
                        } else {
                            artist
                        };

                        let mut activity = Activity::new()
                            .activity_type(ActivityType::Listening)
                            .details(&title)
                            .state(&state_text)
                            .assets(
                                Assets::new()
                                    .large_image("default_cover")
                            );

                        if !is_paused {
                            let now = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map(|d| d.as_secs() as i64)
                                .unwrap_or(0);
                            let start = now - progress as i64;
                            let end = start + duration as i64;

                            activity = activity.timestamps(
                                Timestamps::new()
                                    .start(start)
                                    .end(end),
                            );
                        }

                        if client.set_activity(activity).is_err() {
                            connected = false;
                        }
                    }
                }
            }

            if connected {
                let _ = client.close();
            }
        });

        Self { tx }
    }

    pub fn update(&self, song: &TrackAudio, progress: u64, is_paused: bool) {
        let _ = self.tx.send(RpcMsg::Update {
            title: song.track_title.clone(),
            artist: song.track_artist.clone(),
            duration: song.track_duration,
            progress,
            is_paused,
        });
    }
}
