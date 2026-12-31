// 阴历换算：静态表由 .NET ChineseLunisolarCalendar 生成（1901-02-19 ~ 2101-01-28）
use crate::lunar_data::{MONTH_IDX, MONTHS, SPRING};

const STEM: &[&str] = &["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"];
const BRANCH: &[&str] = &["子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥"];
const LUNAR_MONTH: &[&str] = &["", "正", "二", "三", "四", "五", "六", "七", "八", "九", "十", "冬", "腊"];

/// 公历日期距 1900-01-01 的天数（Howard Hinnant days_from_civil）
pub fn days_since_1900(y: u16, m: u16, d: u16) -> i32 {
    let y = y as i32 - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = m as i32 + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + d as i32 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468 + 25567
}

/// 返回 (农历年, 月, 日, 是否闰月, 干支)
pub fn lunar_parts(y: u16, m: u16, d: u16) -> Option<(i32, i32, i32, bool, String)> {
    let days = days_since_1900(y, m, d);
    if days < SPRING[0] || days >= SPRING[201] { return None; }
    let mut lo = 0usize;
    let mut hi = 199usize;
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        if SPRING[mid] <= days { lo = mid; } else { hi = mid - 1; }
    }
    let ly = 1901 + lo as i32;
    let mut rem = days - SPRING[lo];
    let mut idx = MONTH_IDX[lo] as usize;
    while idx < MONTHS.len() {
        let v = MONTHS[idx];
        let mdays = (v >> 8) as i32;
        if rem < mdays {
            let lm = ((v >> 1) & 0x7f) as i32;
            let leap = (v & 1) != 0;
            let ld = rem + 1;
            let gan = (ly - 4).rem_euclid(10) as usize;
            let zhi = (ly - 4).rem_euclid(12) as usize;
            return Some((ly, lm, ld, leap, format!("{}{}", STEM[gan], BRANCH[zhi])));
        }
        rem -= mdays;
        idx += 1;
    }
    None
}

/// 面向界面的中文阴历日期，例如「农历冬月廿三 · 丙午年」
pub fn lunar_text(y: u16, m: u16, d: u16) -> Option<String> {
    let (_, lm, ld, leap, gz) = lunar_parts(y, m, d)?;
    let mtxt = if leap { format!("闰{}月", LUNAR_MONTH[lm as usize]) }
        else if lm == 1 { "正月".to_string() }
        else { format!("{}月", LUNAR_MONTH[lm as usize]) };
    let dtxt = match ld {
        1..=10 => ["初一","初二","初三","初四","初五","初六","初七","初八","初九","初十"][ld as usize - 1],
        11..=19 => ["十一","十二","十三","十四","十五","十六","十七","十八","十九"][ld as usize - 11],
        20 => "二十",
        21..=29 => ["廿一","廿二","廿三","廿四","廿五","廿六","廿七","廿八","廿九"][ld as usize - 21],
        _ => "三十",
    };
    Some(format!("农历{}{} · {}年", mtxt, dtxt, gz))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_dates() {
        assert_eq!(lunar_parts(1903, 6, 25).unwrap(), (1903, 5, 1, true, "癸卯".to_string()));
        assert_eq!(lunar_parts(2026, 12, 31).unwrap(), (2026, 11, 23, false, "丙午".to_string()));
        assert_eq!(lunar_text(2026, 12, 31).unwrap(), "农历冬月廿三 · 丙午年");
        assert_eq!(lunar_parts(2101, 1, 28).unwrap().0, 2100);
    }
    #[test]
    fn matches_dotnet_calendar_for_full_range() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/target/lunar_expect.txt");
        let data = match std::fs::read_to_string(path) {
            Ok(data) => data,
            Err(_) => {
                eprintln!("skip full-range check: generate target/lunar_expect.txt first");
                return;
            }
        };
        let mut day = days_since_1900(1901, 2, 19);
        let mut checked = 0usize;
        for line in data.lines() {
            let p: Vec<&str> = line.split(',').collect();
            if p.len() != 4 { continue; }
            let (gy, gm, gd, gleap) = (p[0].parse::<i32>().unwrap(), p[1].parse::<i32>().unwrap(),
                p[2].parse::<i32>().unwrap(), p[3].parse::<i32>().unwrap() != 0);
            let (y, mo, d) = civil_from_days_since_1900(day);
            let got = lunar_parts(y, mo, d).unwrap_or_else(|| panic!("within range at day={} date={}-{:02}-{:02}", day, y, mo, d));
            assert_eq!((got.0, got.1, got.2, got.3), (gy, gm, gd, gleap),
                "mismatch at {}-{:02}-{:02}: got {:?}, expected {:?}", y, mo, d, got, (gy, gm, gd, gleap));
            day += 1;
            checked += 1;
        }
        assert_eq!(checked, 73028);
        assert_eq!(lunar_text(2026, 12, 31).unwrap(), "农历冬月廿三 · 丙午年");
    }
    fn civil_from_days_since_1900(z: i32) -> (u16, u16, u16) {
        let z = z + 719468 - 25567;
        let era = if z >= 0 { z } else { z - 146096 } / 146097;
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = mp + if mp < 10 { 3 } else { -9 };
        ((y + if m <= 2 { 1 } else { 0 }) as u16, m as u16, d as u16)
    }
}
