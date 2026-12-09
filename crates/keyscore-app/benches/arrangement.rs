//! 배치 뷰 장면 계산 벤치(S4-T1 게이트: 트랙 64 × 클립 200). GPUI `paint_quad` 비용은 SP-2가 쟀다.
//! 기준값은 `benches/baseline.json`, 비교는 `scripts/bench-check.py`.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use keyscore_app::arrangement::scene::{self, Scene, SceneInput};
use keyscore_app::arrangement::{ClipSelection, Viewport};
use keyscore_core::{Channel, Clip, MeterMap, Project, Tick, Track, TrackColor};

const BAR: u64 = 960 * 4;
const TRACKS: u8 = 64;
const CLIPS: u64 = 200;

/// 트랙 64개, 트랙마다 한 마디 클립 200개(한 마디 간격, 짝수 트랙은 반 마디 밀림).
fn project() -> Project {
    let mut p = Project::new();
    for t in 0..TRACKS {
        let mut track = Track::new(
            format!("T{t}"),
            Channel::new(t % 16 + 1).unwrap(),
            TrackColor::new(t % 12).unwrap(),
        );
        let shift = if t % 2 == 0 { BAR / 2 } else { 0 };
        for c in 0..CLIPS {
            let mut clip = Clip::new(Tick::new(c * 2 * BAR + shift), BAR).unwrap();
            clip.set_name(format!("C{c}"));
            track.insert_clip(clip).unwrap();
        }
        p.push_track(track).unwrap();
    }
    p
}

fn bench(c: &mut Criterion) {
    let p = project();
    let meter = MeterMap::default();
    let selection = ClipSelection::all(&p);
    // 400마디(클립 200개 + 틈) 전체가 1600 px에 들어가는 배율, 64줄 × 16 px
    let viewport = Viewport {
        first_tick: 0.0,
        px_per_tick: 1600.0 / (401.0 * 3840.0),
        width: 1600.0,
        first_row: 0.0,
        row_height: 16.0,
        height: 1024.0,
    };
    let input = SceneInput {
        tracks: p.tracks(),
        meter: &meter,
        cursor: Some((10, Tick::new(40 * BAR))),
        selection: &selection,
        playhead: Some(Tick::new(5000)),
        viewport,
    };
    let mut out = Scene::default();
    scene::build(&input, &mut out);
    assert_eq!(out.clips.len(), 64 * 200);
    c.bench_function("arrangement/scene_64x200", |b| {
        b.iter(|| {
            scene::build(black_box(&input), &mut out);
            black_box(out.clips.len())
        });
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
