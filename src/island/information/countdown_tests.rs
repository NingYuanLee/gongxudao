//! 主岛计时区与固定门洞、状态板、点击边界。
use super::*;
use time_cards::{preview_countdown, Countdown};

#[test]
fn countdown_keeps_its_width_and_hit_target_next_to_the_fixed_home() {
    let calendar = calendar::for_date(2026, 12, 19);
    let weather = weather::View {
        compact: "冻毛毛雨 -12℃".into(),
        icon: crate::icons::weather_icon::from_code(56, false),
        ..Default::default()
    };
    let sample = |phase, seconds, running| {
        preview_countdown(Some(Countdown {
            phase,
            seconds,
            running,
            ringing: false,
        }))
    };
    assert_eq!(time_cards::digits(1), "00:01");
    assert_eq!(time_cards::digits(99 * 60), "99:00");
    unsafe {
        let dc = GetDC(null_mut());
        for d in [96, 120, 144, 168, 192, 216, 240, 288] {
            for conditions in [&weather, &weather::View::default()] {
                let columns = || layout(d, &calendar, conditions, 102);
                preview_countdown(None);
                let idle = columns();
                assert!(idle.countdown.is_none());
                sample(Phase::Focus, 5940, true);
                let active = columns();
                let col = active.countdown.unwrap();
                let end = active.clock_x + active.clock_span;
                assert_eq!(col.icon_x, idle.clock_x + idle.clock_span + TOMATO_GAP);
                assert_eq!(active.seconds_x, idle.seconds_x);
                assert_eq!(
                    active.base_width - idle.base_width,
                    active.clock_span - idle.clock_span
                );
                assert!(end + BOARD_GAP <= active.weather_x);
                assert!(active.unread_x + active.unread_width < active.clipboard_x);
                assert_eq!(active.calendar_x, CALENDAR_X);
                let p = crate::shell::silhouette::padding(d);
                let tap = |x| {
                    active.hit(
                        d,
                        POINT {
                            x: p + scale(x, d),
                            y: p + scale(16, d),
                        },
                    )
                };
                for x in [active.seconds_x, col.icon_x + 12, col.digits_x(), end - 1] {
                    assert_eq!(tap(x), Some(OPEN_POMODORO));
                }
                assert_eq!(tap(end), None);
                assert_eq!(tap(active.unread_x + 1), Some(OPEN_NOTIFICATIONS));
                for (phase, remaining, running) in [
                    (Phase::Focus, 59, true),
                    (Phase::Short, 129, false),
                    (Phase::Long, 1, true),
                ] {
                    sample(phase, remaining, running);
                    let next = columns();
                    assert_eq!(next.calendar_x, active.calendar_x);
                    assert_eq!(next.base_width, active.base_width);
                    assert_eq!(next.spans(), active.spans());
                    let width = measure(dc, d, &time_cards::digits(remaining), COUNTDOWN).cx;
                    assert!(scale(col.digits_x(), d) + width <= scale(end, d));
                }
                preview_countdown(None);
                assert_eq!(columns().spans(), idle.spans());
            }
        }
        ReleaseDC(null_mut(), dc);
    }
}
