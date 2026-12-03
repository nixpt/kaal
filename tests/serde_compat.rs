//! Wire compatibility with chrono's serde output and input.
#![cfg(feature = "serde")]

mod common;

use common::{cases, report, Rng};
use kaal::compat as k;
use serde::{Deserialize, Serialize};

fn instant(r: &mut Rng) -> (i64, u32) {
    let nanos = match r.below(4) {
        0 => 0,
        1 => (r.below(1000) * 1_000_000) as u32,
        2 => (r.below(1_000_000) * 1000) as u32,
        _ => r.below(1_000_000_000) as u32,
    };
    let secs = match r.below(4) {
        0 => r.range(-62_135_596_800, 253_402_300_799),
        1 => r.range(-2_000_000_000, 4_000_000_000),
        2 => r.range(-8_000_000_000_000, 8_000_000_000_000),
        _ => r.range(-1000, 1000),
    };
    (secs, nanos)
}

#[test]
fn datetime_json_is_identical_and_round_trips_across_libraries() {
    let mut r = Rng::new(21);
    let n = cases();
    for _ in 0..n {
        let (secs, nanos) = instant(&mut r);
        let off = (r.range(-86_399, 86_399) / if r.below(2) == 0 { 60 } else { 1 }
            * if r.below(3) == 0 { 60 } else { 1 }) as i32;
        let off = off.clamp(-86_399, 86_399);
        let cu = chrono::DateTime::<chrono::Utc>::from_timestamp(secs, nanos).unwrap();
        let ku = k::DateTime::<k::Utc>::from_timestamp(secs, nanos).unwrap();
        let cj = serde_json::to_string(&cu).unwrap();
        assert_eq!(cj, serde_json::to_string(&ku).unwrap());
        assert_eq!(
            cj,
            serde_json::to_string(&kaal::Timestamp::new(secs, nanos).unwrap()).unwrap()
        );
        // chrono-written reads back identically in kaal, and the reverse.
        let back: k::DateTime<k::Utc> = serde_json::from_str(&cj).unwrap();
        assert_eq!(back, ku);
        let back_c: chrono::DateTime<chrono::Utc> =
            serde_json::from_str(&serde_json::to_string(&ku).unwrap()).unwrap();
        assert_eq!(back_c, cu);
        let kt: kaal::Timestamp = serde_json::from_str(&cj).unwrap();
        assert_eq!((kt.as_secs(), kt.subsec_nanos()), (secs, nanos));

        if (-8_000_000_000_000..8_000_000_000_000).contains(&secs) {
            let cf = cu.with_timezone(&chrono::FixedOffset::east_opt(off).unwrap());
            let kf = ku.with_timezone(&k::FixedOffset::east_opt(off).unwrap());
            let cj = serde_json::to_string(&cf).unwrap();
            assert_eq!(cj, serde_json::to_string(&kf).unwrap(), "off {off}");
            assert_eq!(
                cj,
                serde_json::to_string(&kaal::Zoned::new(
                    kaal::Timestamp::new(secs, nanos).unwrap(),
                    kaal::Offset::east(off).unwrap()
                ))
                .unwrap()
            );
            // chrono rounds an offset to the minute on output, so +/-23:59:30 and beyond print
            // as +/-24:00, which neither library can read back.
            let cback = serde_json::from_str::<chrono::DateTime<chrono::FixedOffset>>(&cj);
            let kback = serde_json::from_str::<k::DateTime<k::FixedOffset>>(&cj);
            assert_eq!(cback.is_ok(), kback.is_ok(), "{cj}");
            let (Ok(cback), Ok(kback)) = (cback, kback) else {
                continue;
            };
            assert_eq!(
                (cback.timestamp(), cback.offset().local_minus_utc()),
                (kback.timestamp(), kback.offset().local_minus_utc())
            );
            if off % 60 == 0 {
                assert_eq!(
                    (kback.timestamp(), kback.offset().local_minus_utc()),
                    (secs, off)
                );
            }
            // Deserializing a fixed-offset string into UTC converts.
            let as_utc_k: k::DateTime<k::Utc> = serde_json::from_str(&cj).unwrap();
            let as_utc_c: chrono::DateTime<chrono::Utc> = serde_json::from_str(&cj).unwrap();
            assert_eq!(as_utc_k.timestamp(), as_utc_c.timestamp());
        }
    }
    report("serde_datetime", n);
}

#[test]
fn deserialize_accepts_and_rejects_the_same_strings() {
    let mut r = Rng::new(22);
    let n = cases();
    let tails = [
        "Z",
        "z",
        "+09:00",
        "-00:00",
        "+0900",
        "+09",
        "+24:00",
        "\u{2212}05:30",
        " UTC",
        "",
        "+23:59",
        "+99:00",
    ];
    for _ in 0..n {
        let (secs, nanos) = instant(&mut r);
        let cu = chrono::DateTime::<chrono::Utc>::from_timestamp(
            secs.clamp(-62_135_596_800, 253_402_300_799),
            nanos,
        )
        .unwrap();
        let mut s = cu.format("%Y-%m-%dT%H:%M:%S").to_string();
        if r.below(2) == 0 {
            s.push_str(&format!(".{:09}", nanos)[..1 + r.range(1, 9) as usize]);
        }
        s.push_str(r.pick_str(&tails));
        let json = serde_json::to_string(&s).unwrap();
        let c = serde_json::from_str::<chrono::DateTime<chrono::FixedOffset>>(&json);
        let kz = serde_json::from_str::<k::DateTime<k::FixedOffset>>(&json);
        match (c, kz) {
            (Ok(c), Ok(kz)) => assert_eq!(c.timestamp(), kz.timestamp(), "{s}"),
            (Err(ce), Err(ke)) => assert_eq!(ce.to_string(), ke.to_string(), "{s}"),
            (c, kz) => panic!("accept/reject mismatch for {s}: chrono={c:?} kaal={kz:?}"),
        }
    }
    report("serde_deserialize_strings", n);
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct KaalTs {
    #[serde(with = "kaal::serde::ts_seconds")]
    s: k::DateTime<k::Utc>,
    #[serde(with = "kaal::serde::ts_milliseconds")]
    ms: k::DateTime<k::Utc>,
    #[serde(with = "kaal::serde::ts_microseconds")]
    us: kaal::Timestamp,
    #[serde(with = "kaal::serde::ts_nanoseconds")]
    ns: k::DateTime<k::Utc>,
    #[serde(with = "kaal::serde::ts_seconds_option")]
    so: Option<k::DateTime<k::Utc>>,
    #[serde(with = "kaal::serde::ts_milliseconds_option")]
    mso: Option<kaal::Timestamp>,
    #[serde(with = "kaal::serde::ts_microseconds_option")]
    uso: Option<k::DateTime<k::Utc>>,
    #[serde(with = "kaal::serde::ts_nanoseconds_option")]
    nso: Option<kaal::Timestamp>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct ChronoTs {
    #[serde(with = "chrono::serde::ts_seconds")]
    s: chrono::DateTime<chrono::Utc>,
    #[serde(with = "chrono::serde::ts_milliseconds")]
    ms: chrono::DateTime<chrono::Utc>,
    #[serde(with = "chrono::serde::ts_microseconds")]
    us: chrono::DateTime<chrono::Utc>,
    #[serde(with = "chrono::serde::ts_nanoseconds")]
    ns: chrono::DateTime<chrono::Utc>,
    #[serde(with = "chrono::serde::ts_seconds_option")]
    so: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(with = "chrono::serde::ts_milliseconds_option")]
    mso: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(with = "chrono::serde::ts_microseconds_option")]
    uso: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(with = "chrono::serde::ts_nanoseconds_option")]
    nso: Option<chrono::DateTime<chrono::Utc>>,
}

fn int_json(r: &mut Rng) -> String {
    match r.below(8) {
        0 => "null".to_string(),
        1 => r.range(-2_000_000_000, 4_000_000_000).to_string(),
        2 => r
            .range(-8_000_000_000_000_000, 8_000_000_000_000_000)
            .to_string(),
        3 => r.next().to_string(),
        4 => (r.next() as i64).to_string(),
        5 => r.range(-100, 100).to_string(),
        6 => "\"x\"".to_string(),
        _ => "1.5".to_string(),
    }
}

#[test]
fn ts_modules_behave_like_chrono() {
    let mut r = Rng::new(23);
    let n = cases();
    for _ in 0..n {
        let json = format!(
            "{{\"s\":{},\"ms\":{},\"us\":{},\"ns\":{},\"so\":{},\"mso\":{},\"uso\":{},\"nso\":{}}}",
            int_json(&mut r),
            int_json(&mut r),
            int_json(&mut r),
            int_json(&mut r),
            int_json(&mut r),
            int_json(&mut r),
            int_json(&mut r),
            int_json(&mut r)
        );
        let c = serde_json::from_str::<ChronoTs>(&json);
        let kz = serde_json::from_str::<KaalTs>(&json);
        match (c, kz) {
            (Ok(c), Ok(kz)) => {
                let ck = serde_json::to_string(&c);
                let kk = serde_json::to_string(&kz);
                assert_eq!(ck.is_ok(), kk.is_ok(), "serialize ok-ness for {json}");
                if let (Ok(ck), Ok(kk)) = (ck, kk) {
                    assert_eq!(ck, kk, "from {json}");
                }
            }
            (Err(ce), Err(ke)) => {
                assert_eq!(ce.to_string(), ke.to_string(), "error text for {json}")
            }
            (c, kz) => panic!("accept/reject mismatch for {json}: chrono={c:?} kaal={kz:?}"),
        }
    }
    report("serde_ts_modules", n);
}

#[test]
fn span_and_date_serde_match() {
    let mut r = Rng::new(24);
    let n = cases();
    for _ in 0..n {
        let ms = r.range(-9_000_000_000_000_000, 9_000_000_000_000_000);
        let c = chrono::TimeDelta::try_milliseconds(ms).unwrap();
        let s = kaal::Span::milliseconds(ms);
        assert_eq!(
            serde_json::to_string(&c).unwrap(),
            serde_json::to_string(&s).unwrap(),
            "ms {ms}"
        );
        let tuple = format!(
            "[{},{}]",
            r.range(-9_300_000_000_000_000, 9_300_000_000_000_000),
            r.range(-2_000_000_000, 2_000_000_000)
        );
        let cd = std::panic::catch_unwind(|| {
            serde_json::from_str::<chrono::TimeDelta>(&tuple).map(|d| d.to_string())
        });
        let kd = serde_json::from_str::<kaal::Span>(&tuple).map(|d| d.to_string());
        // chrono panics on some out-of-range tuples (a known bug); kaal reports an error.
        if let Ok(cd) = cd {
            assert_eq!(cd.is_ok(), kd.is_ok(), "{tuple}");
            if let (Ok(a), Ok(b)) = (cd, kd) {
                assert_eq!(a, b, "{tuple}");
            }
        } else {
            assert!(kd.is_err(), "{tuple}");
        }
        let y = r.range(-262_143, 262_142) as i32;
        let (m, d) = (r.range(1, 12) as u32, r.range(1, 28) as u32);
        let cdate = chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap();
        let kdate = k::NaiveDate::from_ymd(y, m, d);
        let cj = serde_json::to_string(&cdate).unwrap();
        assert_eq!(cj, serde_json::to_string(&kdate).unwrap());
        assert_eq!(cj, serde_json::to_string(&kdate.into_date()).unwrap());
        assert_eq!(serde_json::from_str::<k::NaiveDate>(&cj).unwrap(), kdate);
    }
    report("serde_span_date", n * 3);
}
