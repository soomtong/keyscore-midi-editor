//! S2-T5a 적대적 리뷰 5(좁은 확인). 깨뜨린 시도는 `docs/reports/s2-t5a/review-5.md` 부록에 있다.

mod support;
use support::OpenNow as _;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Action, AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use keyscore_app::actions::transport;
use keyscore_app::engine::{self, EngineOptions};
use keyscore_app::window::ProjectWindow;
use keyscore_app::{init, open_project_window};
use keyscore_core::{Project, ksq};

struct Loopback {
    rx: mpsc::Receiver<Vec<u8>>,
    _input: coremidi::InputPort,
    _client: coremidi::Client,
}

fn unique(name: &str) -> String {
    format!("KS rv5a5 {} {name}", std::process::id())
}

fn start(cx: &mut TestAppContext, name: &str) -> Loopback {
    let dir = std::env::temp_dir().join(format!("ks-rv5a5-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| init(cx, dir.join("settings.json")));
    let port = unique(name);
    let options = EngineOptions {
        client_name: format!("ks-rv5a5-{name}"),
        port_name: port.clone(),
    };
    cx.update(|cx| engine::install(cx, &options)).unwrap();
    loopback(&port)
}

fn loopback(name: &str) -> Loopback {
    let (tx, rx) = mpsc::channel();
    let client = coremidi::Client::new("ks-rv5a5-rx").unwrap();
    let input = client
        .input_port("in", move |list: &coremidi::PacketList| {
            for p in list {
                for msg in split(p.data()) {
                    let _ = tx.send(msg);
                }
            }
        })
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let source = loop {
        if let Some(s) = coremidi::Source::from_name(name) {
            break s;
        }
        assert!(Instant::now() < deadline, "{name}이 보이지 않는다");
        std::thread::sleep(Duration::from_millis(10));
    };
    input.connect_source(&source).unwrap();
    Loopback {
        rx,
        _input: input,
        _client: client,
    }
}

fn split(data: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let len = match data[i] & 0xF0 {
            0xC0 | 0xD0 => 2,
            0xF0 => 1,
            _ => 3,
        };
        out.push(data[i..(i + len).min(data.len())].to_vec());
        i += len;
    }
    out
}

fn wait_for(
    rx: &mpsc::Receiver<Vec<u8>>,
    limit: Duration,
    pred: impl Fn(&[u8]) -> bool,
) -> Option<Vec<Vec<u8>>> {
    let mut got = Vec::new();
    let deadline = Instant::now() + limit;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok(m) => {
                let hit = pred(&m);
                got.push(m);
                if hit {
                    return Some(got);
                }
            }
            Err(_) => return None,
        }
    }
}

fn note_on(pitch: u8) -> impl Fn(&[u8]) -> bool {
    move |m| m.len() == 3 && m[0] & 0xF0 == 0x90 && m[1] == pitch && m[2] > 0
}

fn open(cx: &mut TestAppContext, p: Project) -> (AnyWindowHandle, Entity<ProjectWindow>) {
    let (handle, view) = cx.open_now(|cx| open_project_window(p, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .unwrap();
    (handle, view)
}

fn run(cx: &mut TestAppContext, handle: AnyWindowHandle, action: impl Action) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_action(Box::new(action), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

const WAIT: Duration = Duration::from_secs(2);

/// 4분음표마다 같은 음(`pitch`)을 32번(시작은 델타).
fn every_beat(pitch: u8) -> String {
    (0..32)
        .map(|i| format!("[{}, 240, {pitch}, 51492]", if i == 0 { 0 } else { 480 }))
        .collect::<Vec<_>>()
        .join(", ")
}
fn shared(a: &str, b: &str) -> Project {
    let text = format!(
        r#"{{"tempo": [[0, 500000]], "tracks": [
        {{"port": "virtual", "channel": 1, "program": 5{a},
         "clips": [{{"start": 0, "length": 15360, "notes": [{}]}}]}},
        {{"port": "virtual", "channel": 1, "program": 9{b},
         "clips": [{{"start": 0, "length": 15360, "notes": [[0, 240, 64, 51492]]}}]}}]}}"#,
        every_beat(60)
    );
    ksq::from_str(&text).unwrap().0
}
/// `got`에서 `before` 앞의 채널 1 마지막 프로그램.
fn last_program_before(got: &[Vec<u8>], before: usize, status: u8) -> Option<u8> {
    got[..before]
        .iter()
        .rev()
        .find(|m| m.len() == 2 && m[0] == status)
        .map(|m| m[1])
}

fn last_program(a: &str, b: &str, name: &str, cx: &mut TestAppContext) -> Option<u8> {
    let first_audible = (!a.contains("mute") || a.contains("solo")) && !b.contains("solo");
    let pitch = if first_audible { 60 } else { 64 };
    let lb = start(cx, name);
    let (handle, _view) = open(cx, shared(a, b));
    run(cx, handle, transport::Play);
    let got = wait_for(&lb.rx, WAIT, note_on(pitch)).expect("Note On");
    run(cx, handle, transport::Stop);
    last_program_before(&got, got.len() - 1, 0xC0)
}

#[gpui_kit::test]
fn muted_later_track_does_not_override_audible_first_program(cx: &mut TestAppContext) {
    assert_eq!(last_program("", r#", "mute": true"#, "mute-b", cx), Some(5));
}

#[gpui_kit::test]
fn muted_first_track_does_not_override_audible_later_program(cx: &mut TestAppContext) {
    assert_eq!(last_program(r#", "mute": true"#, "", "mute-a", cx), Some(9));
}

#[gpui_kit::test]
fn soloed_later_track_wins_shared_program(cx: &mut TestAppContext) {
    assert_eq!(last_program("", r#", "solo": true"#, "solo-b", cx), Some(9));
}

#[gpui_kit::test]
fn audible_tracks_sharing_channel_let_later_track_win(cx: &mut TestAppContext) {
    assert_eq!(last_program("", "", "both", cx), Some(9));
}

#[gpui_kit::test]
fn mute_and_solo_on_same_first_track_keeps_solo_program(cx: &mut TestAppContext) {
    assert_eq!(
        last_program(r#", "solo": true, "mute": true"#, "", "solo-mute", cx),
        Some(5)
    );
}

/// 들리지 않는 트랙만 쓰는 채널의 프로그램은 재생 시작 때 chase로 나간다.
#[gpui_kit::test]
fn program_of_muted_only_channel_is_sent_at_play_start(cx: &mut TestAppContext) {
    let lb = start(cx, "chase");
    let text = format!(
        r#"{{"tempo": [[0, 500000]], "tracks": [
        {{"port": "virtual", "channel": 3, "program": 21, "mute": true,
         "clips": [{{"start": 0, "length": 15360, "notes": [[0, 240, 70, 51492]]}}]}},
        {{"port": "virtual", "channel": 1, "program": 5,
         "clips": [{{"start": 0, "length": 15360, "notes": [{}]}}]}}]}}"#,
        every_beat(60)
    );
    let (handle, _view) = open(cx, ksq::from_str(&text).unwrap().0);
    run(cx, handle, transport::Play);
    let got = wait_for(&lb.rx, WAIT, note_on(60)).expect("Note On 60");
    run(cx, handle, transport::Stop);
    assert!(got.iter().any(|m| m == &[0xC2, 21]), "{got:?}");
    assert!(!got.iter().any(|m| m.len() == 3 && m[1] == 70), "{got:?}");
}
