use super::fade::MAX_SECONDS;
use serde::{Deserialize, Serialize};
pub const SLEEP: usize = 0;
pub const TIME: usize = 1;
pub const DELAY: usize = 2;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Choices {
    pub values: [[u16; 5]; 3],
    pub indices: [usize; 3],
    pub relative: bool,
    pub half: bool,
    pub midnight_top: bool,
    pub fine: bool,
    /// Last duration of each fade, even if its switch is off.
    pub fade_seconds: [u16; 2],
}
impl Default for Choices {
    fn default() -> Self {
        Self {
            values: [
                [15, 30, 45, 60, 90],
                [420, 450, 480, 510, 540],
                [30, 60, 90, 120, 180],
            ],
            indices: [1, 0, 0],
            relative: false,
            half: false,
            midnight_top: false,
            fine: false,
            fade_seconds: [30, 60],
        }
    }
}
impl Choices {
    pub fn valid(&self) -> bool {
        self.indices.iter().all(|&i| i < 5)
            && self
                .fade_seconds
                .iter()
                .all(|s| (1..=MAX_SECONDS).contains(s))
            && self
                .values
                .iter()
                .enumerate()
                .all(|(k, v)| v.iter().all(|&n| Self::limits(k).contains(&n)))
    }
    pub fn limits(kind: usize) -> std::ops::RangeInclusive<u16> {
        if kind == TIME {
            0..=1439
        } else {
            1..=720
        }
    }
    pub fn kind(&self, alarm: bool) -> usize {
        if !alarm {
            SLEEP
        } else if self.relative {
            DELAY
        } else {
            TIME
        }
    }
    pub fn value(&self, kind: usize) -> u16 {
        self.values[kind][self.indices[kind]]
    }
    pub fn max_fade(&self, alarm: bool) -> u16 {
        if alarm {
            MAX_SECONDS
        } else {
            self.value(SLEEP).min(MAX_SECONDS / 60) * 60
        }
    }
    pub fn label(kind: usize, n: u16) -> String {
        if kind == TIME {
            format!("{:02}:{:02}", n / 60, n % 60)
        } else {
            n.to_string()
        }
    }
    pub fn parse(kind: usize, text: &str) -> Option<u16> {
        let s = text
            .trim()
            .chars()
            .map(|c| match c {
                '：' => ':',
                '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
                _ => c,
            })
            .collect::<String>();
        if !s.bytes().all(|c| c.is_ascii_digit() || c == b':') {
            return None;
        }
        let n = if kind == TIME {
            let (h, m) = s.split_once(':')?;
            let (hh, mm) = (h.parse::<u16>().ok()?, m.parse::<u16>().ok()?);
            if h.is_empty() || h.len() > 2 || m.len() != 2 || hh > 23 || mm > 59 {
                return None;
            }
            hh * 60 + mm
        } else {
            s.parse().ok()?
        };
        Self::limits(kind).contains(&n).then_some(n)
    }
}
#[test]
fn separate_time_and_delay_slots() {
    let mut a = Choices::default();
    assert!(a.valid());
    assert_eq!(a.value(SLEEP), 30);
    for k in [SLEEP, TIME, DELAY] {
        for n in Choices::limits(k) {
            assert_eq!(Choices::parse(k, &Choices::label(k, n)), Some(n))
        }
    }
    assert_eq!(Choices::parse(TIME, "24:00"), None);
    assert_eq!(Choices::parse(TIME, "２３：５９"), Some(1439));
    assert_eq!(Choices::parse(SLEEP, "１２"), Some(12));
    assert_eq!(Choices::parse(DELAY, "0"), None);
    a.indices[DELAY] = 3;
    a.values[DELAY][3] = 111;
    assert_eq!(a.value(TIME), 420);
    a.relative = true;
    assert_eq!(a.value(a.kind(true)), 111);
    a.indices[SLEEP] = 5;
    assert!(!a.valid());
}

#[test]
fn previous_choices_restore_safe_fades_and_allow_repeated_slots() {
    let mut old = serde_json::to_value(Choices::default()).unwrap();
    old.as_object_mut().unwrap().remove("fade_seconds");
    let mut a: Choices = serde_json::from_value(old).unwrap();
    assert_eq!(a.fade_seconds, [30, 60]);
    a.values[SLEEP] = [1, 2, 2, 4, 720];
    assert!(a.valid());
    assert_eq!(a.max_fade(false), 120);
    assert_eq!(a.max_fade(true), 600);
    a.indices[SLEEP] = 4;
    assert_eq!(a.max_fade(false), 600);
    a.fade_seconds = [600, 600];
    assert!(a.valid());
    a.fade_seconds[0] = 601;
    assert!(!a.valid());
}
