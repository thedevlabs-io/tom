//! Which other apps use the microphone or play sound right now.

use std::collections::{HashMap, HashSet};

use pulseaudio::protocol::{
    ClientInfo, ClientInfoList, Command, Prop, SinkInputInfoList, SourceInfo, SourceInfoList, SourceOutputInfoList,
};
use tom_core::Failure;
use tom_core::call_watcher::Activity;

use super::sound_server::Connection;

/// What the sound server knows about the apps that are connected to it.
struct Apps {
    /// The number of each connection, with its app.
    clients: HashMap<u32, ClientInfo>,
    listening: HashSet<u32>,
    playing: HashSet<u32>,
}

impl Apps {
    fn now() -> Result<Self, Failure> {
        let mut connection = Connection::open()?;
        let clients: ClientInfoList = connection.ask(&Command::GetClientInfoList)?;
        let sources: SourceInfoList = connection.ask(&Command::GetSourceInfoList)?;
        let microphones: HashSet<u32> =
            sources.iter().filter(|source| is_microphone(source)).map(|source| source.index).collect();
        let recordings: SourceOutputInfoList = connection.ask(&Command::GetSourceOutputInfoList)?;
        let sounds: SinkInputInfoList = connection.ask(&Command::GetSinkInputInfoList)?;
        let listening =
            recordings.iter().filter(|recording| !recording.corked && microphones.contains(&recording.source_index));
        let playing = sounds.iter().filter(|sound| !sound.corked);
        Ok(Self {
            listening: listening.filter_map(|recording| recording.client_index).collect(),
            playing: playing.filter_map(|sound| sound.client_index).collect(),
            clients: clients.into_iter().map(|client| (client.index, client)).collect(),
        })
    }
}

fn is_microphone(source: &SourceInfo) -> bool {
    source.monitor_of_sink_index.is_none()
}

pub fn now() -> Vec<Activity> {
    let Ok(apps) = Apps::now() else { return Vec::new() };
    let mut activities: HashMap<u32, Activity> = HashMap::new();
    for (number, client) in &apps.clients {
        // An app can have several connections, such as one for the microphone and one for the others' voices.
        let app = process(client).unwrap_or(*number);
        if app == std::process::id() {
            continue;
        }
        let activity = activities.entry(app).or_insert(Activity { app, uses_microphone: false, plays_sound: false });
        activity.uses_microphone |= apps.listening.contains(number);
        activity.plays_sound |= apps.playing.contains(number);
    }
    activities.into_values().collect()
}

/// The app that is probably in a call.
pub fn call_app_name() -> Option<String> {
    let apps = Apps::now().ok()?;
    let own = std::process::id();
    let client =
        apps.clients.iter().find(|(number, client)| apps.listening.contains(number) && process(client) != Some(own))?;
    property(client.1, Prop::ApplicationName)
}

fn process(client: &ClientInfo) -> Option<u32> {
    property(client, Prop::ApplicationProcessId)?.parse().ok()
}

fn property(client: &ClientInfo, name: Prop) -> Option<String> {
    let value = client.props.get(name)?;
    Some(String::from_utf8_lossy(value).trim_end_matches('\0').to_owned())
}
