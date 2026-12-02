//! Pure calendar boundaries and exact allocation of recorded elapsed time.
use crate::tracking::Activity;
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use std::collections::{BTreeMap, HashMap};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Request {
    pub from: String,
    pub through: String,
    pub timezone: String,
    pub from_time: String,
    pub through_time: String,
}
impl Default for Request {
    fn default() -> Self {
        let zone = TimeZone::system();
        let name = zone.iana_name().unwrap_or("UTC");
        Self::recent(1, name).unwrap_or_else(|_| Self {
            from: "1970-01-01".into(),
            through: "1970-01-01".into(),
            timezone: "UTC".into(),
            from_time: "00:00".into(),
            through_time: "24:00".into(),
        })
    }
}
impl Request {
    pub fn recent(days: usize, timezone: &str) -> Result<Self> {
        Self::recent_at(days, timezone, Timestamp::now())
    }
    /// Whole local days ending with the date of `now` in the selected time zone.
    pub fn recent_at(days: usize, timezone: &str, now: Timestamp) -> Result<Self> {
        let zone = TimeZone::get(timezone)?;
        let today = now.to_zoned_datetime(zone).date();
        let mut first = today;
        for _ in 1..days {
            first = first.yesterday()?;
        }
        Ok(Self {
            from: first.to_string(),
            through: today.to_string(),
            timezone: timezone.into(),
            from_time: "00:00".into(),
            through_time: "24:00".into(),
        })
    }
    pub fn bounds(&self) -> Result<(i64, i64)> {
        let first: Date = self.from.parse()?;
        let last: Date = self.through.parse()?;
        let begin = parse_minute(&self.from_time, false)?;
        let end = parse_minute(&self.through_time, true)?;
        if (last, end) <= (first, begin) {
            return Err(std::io::Error::other(crate::i18n::message(
                "errors.until_after_from",
                &[],
            ))
            .into());
        }
        let zone = TimeZone::get(&self.timezone)?;
        let start_ms = minute_boundary(first, begin, &zone)?;
        let end_ms = minute_boundary(last, end, &zone)?;
        if end_ms < start_ms {
            return Err(std::io::Error::other(crate::i18n::message(
                "errors.until_follows_from",
                &[],
            ))
            .into());
        }
        Ok((start_ms, end_ms))
    }
}
/// First local day start strictly after `after_ms`, resolved like report day boundaries.
/// `None` means no later start can be determined, so nothing should be split.
pub(crate) fn next_day_start(after_ms: i64, zone: &TimeZone) -> Option<i64> {
    let today = Timestamp::from_millisecond(after_ms)
        .ok()?
        .to_zoned_datetime(zone.clone())
        .date();
    let next = today
        .tomorrow()
        .ok()?
        .to_zoned_datetime(zone.clone())
        .ok()?
        .start_of_day()
        .ok()?
        .timestamp()
        .as_millisecond();
    (next > after_ms).then_some(next)
}
fn parse_minute(text: &str, allow_end: bool) -> Result<u16> {
    let bytes = text.as_bytes();
    if bytes.len() != 5
        || bytes[2] != b':'
        || ![bytes[0], bytes[1], bytes[3], bytes[4]]
            .iter()
            .all(u8::is_ascii_digit)
    {
        return Err(std::io::Error::other(crate::i18n::message("errors.time_format", &[])).into());
    }
    let hour = (bytes[0] - b'0') as u16 * 10 + (bytes[1] - b'0') as u16;
    let minute = (bytes[3] - b'0') as u16 * 10 + (bytes[4] - b'0') as u16;
    if minute >= 60 || hour >= 24 && !(allow_end && hour == 24 && minute == 0) {
        return Err(std::io::Error::other(crate::i18n::message("errors.time_range", &[])).into());
    }
    Ok(hour * 60 + minute)
}
fn minute_boundary(mut date: Date, minute: u16, zone: &TimeZone) -> Result<i64> {
    if minute == 1440 {
        date = date.tomorrow()?;
    }
    if minute == 0 || minute == 1440 {
        return Ok(date
            .to_zoned_datetime(zone.clone())?
            .start_of_day()?
            .timestamp()
            .as_millisecond());
    }
    zone.to_ambiguous_zoned_datetime(date.at((minute / 60) as i8, (minute % 60) as i8, 0, 0))
        .unambiguous()
        .map(|zoned| zoned.timestamp().as_millisecond())
        .map_err(|_| {
            std::io::Error::other(crate::i18n::message("errors.time_ambiguous", &[])).into()
        })
}
/// Resolve typed civil boundaries without choosing a side of a skipped or repeated hour.
pub fn local_moment(date: &str, time: &str, allow_end: bool, timezone: &str) -> Result<i64> {
    let date: Date = date.parse()?;
    let (minute_text, second) = if time.len() == 8 {
        let bytes = time.as_bytes();
        if bytes[5] != b':' || !bytes[6..].iter().all(u8::is_ascii_digit) {
            return Err(
                std::io::Error::other(crate::i18n::message("errors.time_format", &[])).into(),
            );
        }
        let second = (bytes[6] - b'0') * 10 + bytes[7] - b'0';
        if second >= 60 {
            return Err(
                std::io::Error::other(crate::i18n::message("errors.time_range", &[])).into(),
            );
        }
        (
            time.get(..5).ok_or_else(|| {
                std::io::Error::other(crate::i18n::message("errors.time_format", &[]))
            })?,
            second,
        )
    } else {
        (time, 0)
    };
    let minute = parse_minute(minute_text, allow_end)?;
    if minute == 1440 && second != 0 {
        return Err(std::io::Error::other(crate::i18n::message("errors.time_range", &[])).into());
    }
    let zone = TimeZone::get(timezone)?;
    // Keep the report boundary rules, then require the exact civil second to be unique,
    // including midnight (which reports alone may resolve to a shifted day start).
    minute_boundary(date, minute, &zone)?;
    let (date, minute) = if minute == 1440 {
        (date.tomorrow()?, 0)
    } else {
        (date, minute)
    };
    zone.to_ambiguous_zoned_datetime(date.at(
        (minute / 60) as i8,
        (minute % 60) as i8,
        second as i8,
        0,
    ))
    .unambiguous()
    .map(|z| z.timestamp().as_millisecond())
    .map_err(|_| std::io::Error::other(crate::i18n::message("errors.time_ambiguous", &[])).into())
}
#[derive(Clone, Debug)]
pub struct Day {
    pub date: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub saved_ms: u64,
}
#[derive(Clone, Debug)]
pub struct Range {
    pub request: Request,
    pub start_ms: i64,
    pub end_ms: i64,
    pub days: Vec<Day>,
    zone: TimeZone,
}
impl Range {
    pub fn new(request: &Request) -> Result<Self> {
        let mut date: Date = request.from.parse()?;
        let mut last: Date = request.through.parse()?;
        let (start_ms, end_ms) = request.bounds()?;
        if request.through_time == "00:00" {
            last = last.yesterday()?;
        }
        let zone = TimeZone::get(&request.timezone)?;
        let mut days = Vec::new();
        while date <= last {
            if days.len() == 3660 {
                return Err(std::io::Error::other(crate::i18n::message(
                    "errors.too_many_days",
                    &[],
                ))
                .into());
            }
            let next = date.tomorrow()?;
            let day_start = date
                .to_zoned_datetime(zone.clone())?
                .start_of_day()?
                .timestamp()
                .as_millisecond();
            let day_end = next
                .to_zoned_datetime(zone.clone())?
                .start_of_day()?
                .timestamp()
                .as_millisecond();
            days.push(Day {
                date: date.to_string(),
                start_ms: day_start.max(start_ms),
                end_ms: day_end.min(end_ms),
                saved_ms: 0,
            });
            date = next;
        }
        Ok(Self {
            request: request.clone(),
            start_ms,
            end_ms,
            days,
            zone,
        })
    }
    /// Minutes since local midnight on the clock in the selected time zone.
    fn clock_minute(&self, ms: i64) -> f32 {
        let Ok(time) = Timestamp::from_millisecond(ms) else {
            return 0.0;
        };
        let local = time.to_zoned_datetime(self.zone.clone());
        f32::from(local.hour()) * 60.0
            + f32::from(local.minute())
            + f32::from(local.second()) / 60.0
            + f32::from(local.millisecond()) / 60_000.0
    }
    /// Divide a record's time between the local hours it covers, keeping its exact total.
    fn add_to_rhythm(&self, rhythm: &mut [[u64; 24]; 7], record: &Record, start: i64, end: i64) {
        let mut at = start;
        while at < end {
            let Ok(time) = Timestamp::from_millisecond(at) else {
                return;
            };
            let local = time.to_zoned_datetime(self.zone.clone());
            let into_hour = i64::from(local.minute()) * 60_000
                + i64::from(local.second()) * 1000
                + i64::from(local.millisecond());
            let next = (at + 3_600_000 - into_hour).min(end);
            let weekday = local.weekday().to_monday_zero_offset() as usize;
            let cell = &mut rhythm[weekday][local.hour() as usize];
            *cell = cell.saturating_add(allocated(record, at, next));
            at = next;
        }
    }
    pub fn format_time(&self, ms: i64) -> String {
        Timestamp::from_millisecond(ms)
            .map(|t| {
                t.to_zoned_datetime(self.zone.clone())
                    .strftime("%Y-%m-%d %H:%M:%S %:z")
                    .to_string()
            })
            .unwrap_or_else(|_| "Invalid timestamp".into())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Saved,
    Running,
    Review,
}
#[derive(Clone, Debug)]
pub struct Record {
    pub id: i64,
    pub start_ms: i64,
    pub end_ms: i64,
    pub elapsed_ms: u64,
    pub state: State,
    pub activity: Activity,
    pub reason: String,
}
#[derive(Debug)]
pub struct History {
    pub record: Record,
    pub clipped_ms: u64,
}
#[derive(Clone, Debug)]
pub struct Group {
    pub project: String,
    pub project_id: Option<i64>,
    pub task: Option<String>,
    pub saved_ms: u64,
    newest_id: i64,
}
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct GroupKey {
    project: Option<i64>,
    task: Option<String>,
}
/// Longest period drawn day by day. Longer periods still get the weekly rhythm.
pub const CHART_MAX_DAYS: usize = 92;

/// One session's part of one day, positioned by local clock time.
#[derive(Clone, Debug)]
pub struct ChartSegment {
    pub session: i64,
    pub day: usize,
    pub start_minute: f32,
    /// The start plus the real duration, which sets the length of the drawn block.
    pub end_minute: f32,
    /// What the local clock reads at the end. On a daylight-saving day this differs from
    /// `end_minute`, and 1440 means the end of the day.
    pub end_clock: f32,
    pub elapsed_ms: u64,
    pub project: Option<i64>,
    pub task: Option<String>,
    pub state: State,
}
#[derive(Clone, Debug)]
pub struct ChartPart {
    pub project: Option<i64>,
    pub ms: u64,
}
#[derive(Clone, Debug)]
pub struct ChartDay {
    pub long_label: String,
    pub short_label: String,
    /// Finished time by project, in the order of `Chart::series`.
    pub saved: Vec<ChartPart>,
    pub running: Option<ChartPart>,
    pub review_ms: u64,
}
impl ChartDay {
    /// Finished and running time. As in report totals, review time is left out.
    pub fn total_ms(&self) -> u64 {
        self.saved
            .iter()
            .chain(&self.running)
            .fold(0, |total: u64, part| total.saturating_add(part.ms))
    }
}
#[derive(Clone, Debug)]
pub struct ChartSeries {
    pub project: Option<i64>,
    pub title: String,
    pub total_ms: u64,
}
/// Graphical views of the same elapsed time as the report's totals.
#[derive(Clone, Debug, Default)]
pub struct Chart {
    pub sessions: BTreeMap<i64, Record>,
    /// Empty when the period is longer than `CHART_MAX_DAYS`.
    pub days: Vec<ChartDay>,
    pub segments: Vec<ChartSegment>,
    /// Every project with drawn time, largest first.
    pub series: Vec<ChartSeries>,
    /// Finished and running time by weekday, Monday first, and local hour.
    pub rhythm: [[u64; 24]; 7],
    /// How many days of the period fall on each weekday, Monday first.
    pub weekday_counts: [u32; 7],
    pub too_long: bool,
}
impl Chart {
    fn compute(range: &Range, records: &[Record]) -> Self {
        let mut chart = Chart {
            too_long: range.days.len() > CHART_MAX_DAYS,
            ..Default::default()
        };
        let mut days: Vec<(ChartDay, BTreeMap<Option<i64>, u64>)> = Vec::new();
        for day in &range.days {
            let Ok(date) = day.date.parse::<Date>() else {
                continue;
            };
            chart.weekday_counts[date.weekday().to_monday_zero_offset() as usize] += 1;
            if !chart.too_long {
                let weekday = date.weekday().to_monday_zero_offset() as usize;
                let month = (date.month() - 1) as usize;
                days.push((
                    ChartDay {
                        long_label: crate::i18n::long_date(weekday, date.day(), month),
                        short_label: crate::i18n::short_date(weekday, date.day()),
                        saved: Vec::new(),
                        running: None,
                        review_ms: 0,
                    },
                    BTreeMap::new(),
                ));
            }
        }
        let mut series = BTreeMap::<Option<i64>, (String, u64, i64)>::new();
        for record in records.iter().filter(|r| counted(r, range)) {
            if !chart.too_long {
                chart.sessions.insert(record.id, record.clone());
            }
            let project = record.activity.project.as_ref();
            let id = project.map(|p| p.id);
            let first = range
                .days
                .partition_point(|day| day.end_ms <= record.start_ms);
            let mut drawn = false;
            for (index, day) in range.days.iter().enumerate().skip(first) {
                if day.start_ms >= record.end_ms {
                    break;
                }
                let (start, end) = (
                    record.start_ms.max(day.start_ms),
                    record.end_ms.min(day.end_ms),
                );
                if start >= end {
                    continue;
                }
                let elapsed_ms = allocated(record, start, end);
                drawn = true;
                if record.state != State::Review {
                    range.add_to_rhythm(&mut chart.rhythm, record, start, end);
                    let total = &mut series.entry(id).or_default().1;
                    *total = total.saturating_add(elapsed_ms);
                }
                let Some((row, saved)) = days.get_mut(index) else {
                    continue;
                };
                match record.state {
                    State::Saved => {
                        let total = saved.entry(id).or_default();
                        *total = total.saturating_add(elapsed_ms);
                    }
                    State::Running => {
                        row.running = Some(ChartPart {
                            project: id,
                            ms: elapsed_ms,
                        });
                    }
                    State::Review => row.review_ms = row.review_ms.saturating_add(elapsed_ms),
                }
                let start_minute = range.clock_minute(start);
                let clock = range.clock_minute(end);
                chart.segments.push(ChartSegment {
                    session: record.id,
                    day: index,
                    start_minute,
                    // Real duration, since local clock times repeat when daylight saving ends.
                    end_minute: (start_minute + (end - start) as f32 / 60_000.0).min(1440.0),
                    end_clock: if clock == 0.0 && end >= day.end_ms {
                        1440.0
                    } else {
                        clock
                    },
                    elapsed_ms,
                    project: id,
                    task: project.and_then(|p| p.task.clone()),
                    state: record.state,
                });
            }
            if drawn {
                let entry = series.entry(id).or_default();
                if record.id >= entry.2 {
                    entry.0 = record.activity.label().to_owned();
                    entry.2 = record.id;
                }
            }
        }
        chart.series = series
            .into_iter()
            .map(|(project, (title, total_ms, _))| ChartSeries {
                project,
                title,
                total_ms,
            })
            .collect();
        chart.sort_series();
        chart.days = days
            .into_iter()
            .map(|(mut row, saved)| {
                row.saved = chart
                    .series
                    .iter()
                    .filter_map(|series| {
                        saved.get(&series.project).map(|&ms| ChartPart {
                            project: series.project,
                            ms,
                        })
                    })
                    .collect();
                row
            })
            .collect();
        chart
    }
    fn sort_series(&mut self) {
        self.series.sort_by(|a, b| {
            b.total_ms
                .cmp(&a.total_ms)
                .then_with(|| a.title.cmp(&b.title))
        });
    }
}
#[derive(Debug)]
pub struct Report {
    pub range: Range,
    pub saved_ms: u64,
    pub running_ms: u64,
    pub review_ms: u64,
    pub groups: Vec<Group>,
    pub projects: Vec<Group>,
    pub history: Vec<History>,
    pub matching_sessions: usize,
    /// English text for exports, which never depend on the interface language.
    pub diagnostics: Vec<String>,
    /// The sessions behind the diagnostics, so the interface can describe them in its language.
    pub invalid_sessions: Vec<i64>,
    pub generated_ms: i64,
    /// Only the interface draws charts, so exports leave this out.
    pub chart: Option<Chart>,
}
impl Report {
    /// Totals show each project's current name, while session rows keep the recorded one.
    pub fn use_current_titles(&mut self, titles: &HashMap<i64, String>) {
        for groups in [&mut self.groups, &mut self.projects] {
            for group in groups.iter_mut() {
                if let Some(title) = group.project_id.and_then(|id| titles.get(&id)) {
                    group.project = title.clone();
                }
            }
            sort_groups(groups);
        }
        if let Some(chart) = &mut self.chart {
            for series in &mut chart.series {
                if let Some(title) = series.project.and_then(|id| titles.get(&id)) {
                    series.title = title.clone();
                }
            }
            chart.sort_series();
        }
    }
}
/// Whether a record has a valid interval that reaches into the selected range.
fn counted(record: &Record, range: &Range) -> bool {
    range.start_ms != range.end_ms
        && valid_interval(record)
        && record.start_ms < range.end_ms
        && record.end_ms >= range.start_ms
        && (record.end_ms != range.start_ms || record.start_ms == record.end_ms)
}
fn valid_interval(record: &Record) -> bool {
    record.end_ms >= record.start_ms && (record.end_ms != record.start_ms || record.elapsed_ms == 0)
}
fn sort_groups(groups: &mut [Group]) {
    groups.sort_by(|a, b| {
        b.saved_ms
            .cmp(&a.saved_ms)
            .then_with(|| a.project.cmp(&b.project))
    });
}

/// Cumulative rounding makes adjacent clips add to the original elapsed duration.
pub(crate) fn allocated(record: &Record, start: i64, end: i64) -> u64 {
    let span = i128::from(record.end_ms) - i128::from(record.start_ms);
    if span <= 0 {
        return 0;
    }
    let prefix = |at: i64| {
        let offset = (i128::from(at) - i128::from(record.start_ms)).clamp(0, span) as u128;
        (u128::from(record.elapsed_ms) * offset / span as u128) as u64
    };
    prefix(end).saturating_sub(prefix(start))
}

/// The days that a record can add time to. Days are consecutive and ordered, and a day the
/// record does not overlap would receive nothing, so a report over years still costs one
/// pass over its days plus the days each record actually spans.
fn overlapping_days<'a>(days: &'a mut [Day], record: &Record) -> &'a mut [Day] {
    let first = days.partition_point(|day| day.end_ms <= record.start_ms);
    let days = &mut days[first..];
    let count = days.partition_point(|day| day.start_ms < record.end_ms);
    &mut days[..count]
}

pub fn compute(range: Range, records: Vec<Record>, generated_ms: i64) -> Report {
    let chart = Chart::compute(&range, &records);
    let mut report = compute_with_limit(range, records, generated_ms, Some(200));
    report.chart = Some(chart);
    report
}
pub(crate) fn compute_all(range: Range, records: Vec<Record>, generated_ms: i64) -> Report {
    compute_with_limit(range, records, generated_ms, None)
}
fn compute_with_limit(
    mut range: Range,
    records: Vec<Record>,
    generated_ms: i64,
    limit: Option<usize>,
) -> Report {
    let mut groups = BTreeMap::<GroupKey, Group>::new();
    let (mut saved_ms, mut running_ms, mut review_ms) = (0u64, 0u64, 0u64);
    let mut history = Vec::new();
    let mut diagnostics = Vec::new();
    let mut invalid_sessions = Vec::new();
    for record in records {
        if range.start_ms == range.end_ms {
            continue;
        }
        if !valid_interval(&record) {
            diagnostics.push(format!(
                "Session {} has an invalid wall interval; its duration is excluded.",
                record.id
            ));
            invalid_sessions.push(record.id);
            continue;
        }
        if !counted(&record, &range) {
            continue;
        }
        let ms = allocated(&record, range.start_ms, range.end_ms);
        match record.state {
            State::Saved => {
                saved_ms = saved_ms.saturating_add(ms);
                for day in overlapping_days(&mut range.days, &record) {
                    day.saved_ms =
                        day.saved_ms
                            .saturating_add(allocated(&record, day.start_ms, day.end_ms));
                }
                let project = record.activity.project.as_ref();
                let task = project.and_then(|p| p.task.clone());
                let project_id = project.map(|p| p.id);
                let key = GroupKey {
                    project: project_id,
                    task: task.clone(),
                };
                let group = groups.entry(key).or_insert_with(|| Group {
                    project: record.activity.label().into(),
                    project_id,
                    task,
                    saved_ms: 0,
                    newest_id: record.id,
                });
                if record.id >= group.newest_id {
                    group.project = record.activity.label().into();
                    group.newest_id = record.id;
                }
                group.saved_ms = group.saved_ms.saturating_add(ms);
            }
            State::Running => running_ms = running_ms.saturating_add(ms),
            State::Review => review_ms = review_ms.saturating_add(ms),
        }
        history.push(History {
            record,
            clipped_ms: ms,
        });
    }
    history.sort_by_key(|h| std::cmp::Reverse((h.record.start_ms, h.record.id)));
    let matching_sessions = history.len();
    if let Some(limit) = limit {
        history.truncate(limit);
    }
    let mut projects = BTreeMap::<Option<i64>, Group>::new();
    let mut task_groups = Vec::new();
    for (key, group) in groups {
        let project = projects.entry(key.project).or_insert_with(|| {
            let mut p = group.clone();
            p.task = None;
            p.saved_ms = 0;
            p
        });
        if group.newest_id >= project.newest_id {
            project.project = group.project.clone();
            project.newest_id = group.newest_id;
        }
        project.saved_ms = project.saved_ms.saturating_add(group.saved_ms);
        task_groups.push(group);
    }
    let mut groups = task_groups;
    sort_groups(&mut groups);
    let mut projects: Vec<_> = projects.into_values().collect();
    sort_groups(&mut projects);
    Report {
        range,
        saved_ms,
        running_ms,
        review_ms,
        groups,
        projects,
        history,
        matching_sessions,
        diagnostics,
        invalid_sessions,
        generated_ms,
        chart: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_moments_keep_seconds_reject_dst_gaps_and_repeats_and_limit_end_of_day() {
        let zone = "America/New_York";
        for (date, time) in [
            ("2026-03-08", "02:30"),
            ("2026-03-08", "02:30:45"),
            ("2026-11-01", "01:30"),
            ("2026-11-01", "01:30:45"),
        ] {
            assert_eq!(
                local_moment(date, time, false, zone)
                    .unwrap_err()
                    .to_string(),
                crate::i18n::message("errors.time_ambiguous", &[])
            );
        }
        let minute = local_moment("2026-01-01", "12:30", false, zone).unwrap();
        assert_eq!(
            local_moment("2026-01-01", "12:30:45", false, zone).unwrap(),
            minute + 45000
        );
        assert!(local_moment("2026-01-01", "24:00", false, zone).is_err());
        assert_eq!(
            local_moment("2026-01-01", "24:00", true, zone).unwrap(),
            local_moment("2026-01-02", "00:00", false, zone).unwrap()
        );
        assert!(local_moment("2026-01-01", "24:00:01", true, zone).is_err());
        for time in [
            "12:30:60",
            "12:30:99",
            "12:30:x1",
            "1:00",
            "12:30:001",
            "invalid",
        ] {
            assert!(
                local_moment("2026-01-01", time, true, zone).is_err(),
                "{time}"
            );
        }
    }
    fn range(from: &str, through: &str, timezone: &str) -> Range {
        Range::new(&Request {
            from: from.into(),
            through: through.into(),
            timezone: timezone.into(),
            from_time: "00:00".into(),
            through_time: "24:00".into(),
        })
        .unwrap()
    }
    fn record(start: i64, end: i64, elapsed: u64, state: State) -> Record {
        Record {
            id: 1,
            start_ms: start,
            end_ms: end,
            elapsed_ms: elapsed,
            state,
            activity: Activity::default(),
            reason: "test".into(),
        }
    }
    fn minute_range(from: &str, start: &str, until: &str, end: &str, zone: &str) -> Range {
        Range::new(&Request {
            from: from.into(),
            through: until.into(),
            timezone: zone.into(),
            from_time: start.into(),
            through_time: end.into(),
        })
        .unwrap()
    }
    #[test]
    fn minute_filters_clip_daily_totals_and_adjacent_ranges_exactly() {
        let all = minute_range("2026-01-01", "23:30", "2026-01-02", "00:30", "UTC");
        let start = all.start_ms;
        let end = all.end_ms;
        assert_eq!(end - start, 3_600_000);
        let make = || {
            record(
                start - 30 * 60_000,
                end + 30 * 60_000,
                7_200_003,
                State::Saved,
            )
        };
        let report = compute(all, vec![make()], 0);
        assert_eq!(
            report.saved_ms,
            report.range.days.iter().map(|d| d.saved_ms).sum::<u64>()
        );
        assert_eq!(report.range.days.len(), 2);
        assert_eq!(report.range.days[0].start_ms, start);
        assert_eq!(report.range.days[1].end_ms, end);
        let first = compute(
            minute_range("2026-01-01", "23:30", "2026-01-01", "24:00", "UTC"),
            vec![make()],
            0,
        );
        let second = compute(
            minute_range("2026-01-02", "00:00", "2026-01-02", "00:30", "UTC"),
            vec![make()],
            0,
        );
        assert_eq!(first.saved_ms + second.saved_ms, report.saved_ms);
        let utc = minute_range("2026-10-27", "06:15", "2026-10-27", "07:30", "UTC");
        let local = minute_range(
            "2026-10-27",
            "09:15",
            "2026-10-27",
            "10:30",
            "Europe/Istanbul",
        );
        assert_eq!((utc.start_ms, utc.end_ms), (local.start_ms, local.end_ms));
    }
    #[test]
    fn minute_boundaries_reject_invalid_and_ambiguous_times() {
        let mut request = Request {
            from: "2026-10-27".into(),
            through: "2026-10-27".into(),
            timezone: "UTC".into(),
            from_time: "09:15".into(),
            through_time: "10:30".into(),
        };
        for text in ["9:15", "24:00", "09:60", "aa:bb", ""] {
            request.from_time = text.into();
            assert!(request.bounds().is_err());
        }
        request.from_time = "09:15".into();
        for text in ["24:01", "09:15", "08:00"] {
            request.through_time = text.into();
            assert!(request.bounds().is_err());
        }
        request.timezone = "America/New_York".into();
        request.from = "2026-03-08".into();
        request.through = request.from.clone();
        request.from_time = "02:15".into();
        request.through_time = "03:30".into();
        assert!(request.bounds().is_err());
        request.from = "2026-11-01".into();
        request.through = request.from.clone();
        request.from_time = "01:30".into();
        request.through_time = "02:30".into();
        assert!(request.bounds().is_err());
        request.timezone = "UTC".into();
        assert!(request.bounds().is_ok());
    }
    #[test]
    fn until_minute_is_excluded_and_until_midnight_does_not_add_an_extra_day() {
        let range = minute_range("2026-01-01", "23:00", "2026-01-02", "00:00", "UTC");
        assert_eq!(range.days.len(), 1);
        let end = range.end_ms;
        let start = range.start_ms;
        let report = compute(
            range,
            vec![
                record(end, end + 1000, 1000, State::Running),
                record(start - 1000, start, 1000, State::Saved),
            ],
            0,
        );
        assert_eq!(report.matching_sessions, 0);
    }
    #[test]
    fn calendar_boundaries_handle_dst_midnight_gaps_and_skipped_dates() {
        for (date, hours) in [("2026-03-08", 23), ("2026-11-01", 25)] {
            let range = range(date, date, "America/New_York");
            assert_eq!(range.end_ms - range.start_ms, hours * 3_600_000);
        }
        let gap = range("2015-10-18", "2015-10-18", "America/Sao_Paulo");
        assert_eq!(gap.end_ms - gap.start_ms, 23 * 3_600_000);
        let skipped = range("2011-12-30", "2011-12-30", "Pacific/Apia");
        assert_eq!(skipped.end_ms, skipped.start_ms);
        let start = skipped.start_ms;
        assert_eq!(
            compute(
                skipped,
                vec![record(start - 1000, start + 1000, 2000, State::Saved)],
                0
            )
            .matching_sessions,
            0
        );
    }
    #[test]
    fn midnight_and_adjacent_ranges_preserve_elapsed_even_with_drift() {
        let all = range("2026-01-01", "2026-01-02", "UTC");
        let middle = all.days[1].start_ms;
        let make = || record(middle - 1000, middle + 2000, 3001, State::Saved);
        let report = compute(all, vec![make()], 0);
        assert_eq!(report.saved_ms, 3001);
        assert_eq!(
            report.range.days.iter().map(|d| d.saved_ms).sum::<u64>(),
            3001
        );
        let first = compute(range("2026-01-01", "2026-01-01", "UTC"), vec![make()], 0);
        let second = compute(range("2026-01-02", "2026-01-02", "UTC"), vec![make()], 0);
        assert_eq!(first.saved_ms + second.saved_ms, 3001);
        assert_eq!(allocated(&make(), middle - 500, middle + 500), 1000);
    }
    #[test]
    fn uncertain_and_live_time_are_separate_and_history_keeps_old_titles() {
        let range = range("2026-01-01", "2026-01-01", "UTC");
        let start = range.start_ms;
        let mut saved = record(start, start + 1000, 1000, State::Saved);
        saved.activity.project = Some(crate::tracking::Project {
            id: 1,
            title: "Archived \u{1f331}".into(),
            task: Some("Old task".into()),
        });
        let mut renamed = saved.clone();
        renamed.id = 2;
        renamed.start_ms += 1000;
        renamed.end_ms += 1000;
        renamed.activity.project.as_mut().unwrap().title = "New title".into();
        let mut other_project = renamed.clone();
        other_project.id = 3;
        other_project.activity.project.as_mut().unwrap().id = 2;
        let report = compute(
            range,
            vec![
                saved,
                renamed,
                other_project,
                record(start + 3000, start + 4000, 1000, State::Review),
                record(start + 4000, start + 5000, 1000, State::Running),
            ],
            0,
        );
        assert_eq!(report.saved_ms, 3000);
        assert_eq!(report.review_ms, 1000);
        assert_eq!(report.running_ms, 1000);
        assert_eq!(report.groups.len(), 2);
        assert_eq!(report.groups[0].project, "New title");
        assert!(
            report
                .history
                .iter()
                .any(|h| h.record.activity.label() == "Archived \u{1f331}")
        );
        assert_eq!(report.groups.iter().map(|g| g.saved_ms).sum::<u64>(), 3000);
    }
    #[test]
    fn history_limit_never_truncates_totals_and_invalid_intervals_are_explicit() {
        let range = range("2026-01-01", "2026-01-01", "UTC");
        let start = range.start_ms;
        let mut records: Vec<_> = (0..250)
            .map(|i| {
                let mut r = record(start + i * 1000, start + (i + 1) * 1000, 1000, State::Saved);
                r.id = i;
                r
            })
            .collect();
        records.push(record(start, start, 10, State::Saved));
        let report = compute(range, records, 0);
        assert_eq!(report.saved_ms, 250_000);
        assert_eq!(report.history.len(), 200);
        assert_eq!(report.matching_sessions, 250);
        assert_eq!(report.diagnostics.len(), 1);
    }
    /// Deterministic generator: failures reproduce without adding a test dependency.
    struct Sequence(u64);
    impl Sequence {
        fn next(&mut self, bound: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) % bound
        }
    }
    fn project(id: i64, title: &str, task: Option<&str>) -> crate::tracking::Project {
        crate::tracking::Project {
            id,
            title: title.into(),
            task: task.map(Into::into),
        }
    }
    /// Non-overlapping sessions, with elapsed time deviating slightly from the wall span.
    fn timeline(rng: &mut Sequence, mut at: i64, end: i64) -> Vec<Record> {
        let mut records = Vec::new();
        let mut id = 0;
        while at < end {
            at += rng.next(7_200_000) as i64;
            let span = 1 + rng.next(14_400_000);
            let elapsed = span + rng.next(2_001) - rng.next(2_001).min(span);
            id += 1;
            let mut record = record(at, at + span as i64, elapsed, State::Saved);
            record.id = id;
            record.activity.project = match rng.next(4) {
                0 => None,
                1 => Some(project(1, "Alpha", None)),
                2 => Some(project(1, "Alpha", Some("Task \u{1f331}"))),
                _ => Some(project(2, "Beta", None)),
            };
            at = record.end_ms;
            records.push(record);
        }
        records
    }
    #[test]
    fn day_rows_of_a_long_period_match_allocation_over_every_day() {
        // A period of more than a year across two daylight saving changes, with sessions that
        // span several days and sessions clipped by both ends of the period.
        let zone = "Europe/London";
        let whole = range("2025-01-01", "2026-02-04", zone);
        let mut rng = Sequence(0x10ad);
        let mut records = timeline(
            &mut rng,
            whole.start_ms - 86_400_000,
            whole.end_ms + 86_400_000,
        );
        for (index, start) in [
            whole.start_ms - 3_600_000,
            whole.days[200].start_ms - 1,
            whole.end_ms - 7_200_000,
        ]
        .into_iter()
        .enumerate()
        {
            let span = 3 * 86_400_000 + 12_345;
            let mut long = record(start, start + span, span as u64 - 999, State::Saved);
            long.id = 1_000_000 + index as i64;
            records.push(long);
        }
        let report = compute_all(whole.clone(), records.clone(), 0);
        for (row, day) in report.range.days.iter().zip(&whole.days) {
            let expected: u64 = records
                .iter()
                .filter(|r| valid_interval(r) && counted(r, &whole))
                .map(|r| allocated(r, day.start_ms, day.end_ms))
                .sum();
            assert_eq!(row.saved_ms, expected, "{}", day.date);
        }
        assert_eq!(
            report.range.days.iter().map(|d| d.saved_ms).sum::<u64>(),
            report.saved_ms
        );
    }
    #[test]
    fn totals_agree_for_every_grouping_and_partition_across_calendar_boundaries() {
        // 23-, 25-hour, gap-at-midnight and skipped-date days are all inside these ranges.
        for (zone, from, through) in [
            ("UTC", "2026-01-01", "2026-01-10"),
            ("Europe/Istanbul", "2026-10-25", "2026-11-04"),
            ("America/New_York", "2026-03-06", "2026-03-10"),
            ("America/New_York", "2026-10-30", "2026-11-03"),
            ("America/Sao_Paulo", "2015-10-16", "2015-10-20"),
            ("Pacific/Apia", "2011-12-28", "2012-01-02"),
            ("Asia/Kathmandu", "2026-05-01", "2026-05-05"),
            ("Australia/Lord_Howe", "2026-04-03", "2026-04-07"),
        ] {
            let mut rng = Sequence(zone.len() as u64 ^ 0x5eed);
            let whole = range(from, through, zone);
            let (begin, end) = (whole.start_ms, whole.end_ms);
            let dates: Vec<String> = whole.days.iter().map(|d| d.date.clone()).collect();
            // Sessions begin before the range and end after it, so clipping is exercised.
            let records = timeline(&mut rng, begin - 18_000_000, end + 18_000_000);
            let report = compute_all(whole, records.clone(), 0);
            let context = format!("{zone} {from}..{through}");
            assert!(report.diagnostics.is_empty(), "{context}");
            assert_eq!(
                report.range.days.iter().map(|d| d.saved_ms).sum::<u64>(),
                report.saved_ms,
                "days must add up: {context}"
            );
            assert_eq!(
                report.groups.iter().map(|g| g.saved_ms).sum::<u64>(),
                report.saved_ms,
                "tasks must add up: {context}"
            );
            assert_eq!(
                report.projects.iter().map(|g| g.saved_ms).sum::<u64>(),
                report.saved_ms,
                "projects must add up: {context}"
            );
            assert_eq!(
                report.history.iter().map(|h| h.clipped_ms).sum::<u64>(),
                report.saved_ms,
                "sessions must add up: {context}"
            );
            // Every calendar day queried on its own equals that day's row in the long report.
            for (index, date) in dates.iter().enumerate() {
                let single = compute_all(range(date, date, zone), records.clone(), 0);
                assert_eq!(
                    single.saved_ms, report.range.days[index].saved_ms,
                    "single-day report for {date}: {context}"
                );
            }
            // Arbitrary adjacent minute windows partition the range without loss or overlap.
            let mut cuts = vec![begin];
            while *cuts.last().unwrap() < end {
                let step = (60_000 + rng.next(20_000_000) as i64).min(end - cuts.last().unwrap());
                cuts.push(cuts.last().unwrap() + step);
            }
            let mut sum = 0;
            for pair in cuts.windows(2) {
                sum += records
                    .iter()
                    .map(|r| allocated(r, pair[0], pair[1]))
                    .sum::<u64>();
            }
            assert_eq!(sum, report.saved_ms, "adjacent windows: {context}");
            // A session wholly inside the range contributes exactly its recorded duration.
            let inside: Vec<_> = records
                .iter()
                .filter(|r| r.start_ms >= begin && r.end_ms <= end)
                .cloned()
                .collect();
            assert!(!inside.is_empty(), "{context}");
            let expected = inside.iter().map(|r| r.elapsed_ms).sum::<u64>();
            let contained = compute_all(range(from, through, zone), inside, 0);
            assert_eq!(contained.saved_ms, expected, "full durations: {context}");
        }
    }
    #[test]
    fn chart_totals_match_the_report_across_calendar_boundaries() {
        for (zone, from, through) in [
            ("UTC", "2026-01-01", "2026-01-10"),
            ("Europe/Istanbul", "2026-10-25", "2026-11-04"),
            ("America/New_York", "2026-03-06", "2026-03-10"),
            ("America/New_York", "2026-10-30", "2026-11-03"),
            ("America/Sao_Paulo", "2015-10-16", "2015-10-20"),
            ("Pacific/Apia", "2011-12-28", "2012-01-02"),
            ("Asia/Kathmandu", "2026-05-01", "2026-05-05"),
            ("Australia/Lord_Howe", "2026-04-03", "2026-04-07"),
        ] {
            let mut rng = Sequence(zone.len() as u64 ^ 0xc0ffee);
            let whole = range(from, through, zone);
            let (begin, end) = (whole.start_ms, whole.end_ms);
            let records = timeline(&mut rng, begin - 18_000_000, end + 18_000_000);
            let report = compute(whole, records, 0);
            let chart = report.chart.as_ref().unwrap();
            let context = format!("{zone} {from}..{through}");
            assert_eq!(chart.days.len(), report.range.days.len(), "{context}");
            for (row, day) in chart.days.iter().zip(&report.range.days) {
                assert_eq!(row.total_ms(), day.saved_ms, "{context} {}", day.date);
                assert!(row.running.is_none() && row.review_ms == 0);
            }
            assert_eq!(
                chart.segments.iter().map(|s| s.elapsed_ms).sum::<u64>(),
                report.saved_ms,
                "segments must add up: {context}"
            );
            assert_eq!(
                chart.rhythm.iter().flatten().sum::<u64>(),
                report.saved_ms,
                "the weekly rhythm must add up: {context}"
            );
            assert_eq!(
                chart.series.iter().map(|s| s.total_ms).sum::<u64>(),
                report.saved_ms,
                "the series must add up: {context}"
            );
            for segment in &chart.segments {
                assert!(segment.day < chart.days.len(), "{context}");
                assert!(
                    (0.0..=1440.0).contains(&segment.start_minute)
                        && segment.start_minute <= segment.end_minute
                        && segment.end_minute <= 1440.0,
                    "{context}: {segment:?}"
                );
            }
            assert_eq!(
                chart.weekday_counts.iter().sum::<u32>() as usize,
                report.range.days.len(),
                "{context}"
            );
        }
    }
    #[test]
    fn chart_places_sessions_on_the_local_clock_and_divides_them_at_midnight() {
        let whole = range("2026-10-26", "2026-10-27", "Europe/Istanbul");
        let (first, second) = (whole.days[0].start_ms, whole.days[1].start_ms);
        // From 22:30 to 01:30 local time, across midnight, then one later session.
        let mut crossing = record(
            first + 22 * 3_600_000 + 1_800_000,
            second + 5_400_000,
            10_800_000,
            State::Saved,
        );
        crossing.activity.project = Some(project(7, "Recorded title", Some("Task")));
        let mut later = record(
            second + 9 * 3_600_000,
            second + 10 * 3_600_000,
            3_600_000,
            State::Saved,
        );
        later.id = 2;
        let mut report = compute(whole, vec![crossing, later], 0);
        report.use_current_titles(&HashMap::from([(7, "Current title".to_owned())]));
        let chart = report.chart.as_ref().unwrap();
        let spans: Vec<(usize, f32, f32, u64)> = chart
            .segments
            .iter()
            .map(|s| (s.day, s.start_minute, s.end_minute, s.elapsed_ms))
            .collect();
        assert_eq!(
            spans,
            [
                (0, 1350.0, 1440.0, 5_400_000),
                (1, 0.0, 90.0, 5_400_000),
                (1, 540.0, 600.0, 3_600_000),
            ]
        );
        assert_eq!(chart.days[0].long_label, "Mon 26 Oct");
        assert_eq!(chart.days[1].short_label, "Tue 27");
        assert_eq!(chart.series[0].title, "Current title");
        assert_eq!(chart.series[0].total_ms, 10_800_000);
        assert_eq!(chart.series[1].title, "Unassigned focus");
        assert_eq!(chart.segments[0].task.as_deref(), Some("Task"));
        // 26 October 2026 is a Monday: its evening hours, then Tuesday's early and later ones.
        assert_eq!(chart.rhythm[0][22], 1_800_000);
        assert_eq!(chart.rhythm[0][23], 3_600_000);
        assert_eq!(chart.rhythm[1][0], 3_600_000);
        assert_eq!(chart.rhythm[1][1], 1_800_000);
        assert_eq!(chart.rhythm[1][9], 3_600_000);
        assert_eq!(&chart.weekday_counts[..3], [1, 1, 0]);
    }
    #[test]
    fn chart_segments_know_what_the_clock_reads_at_their_end() {
        // Clocks jump from 02:00 to 03:00 on 8 March 2026 in New York.
        let spring = range("2026-03-08", "2026-03-08", "America/New_York");
        let (start, end) = (spring.start_ms, spring.end_ms);
        let hour = 3_600_000;
        let session = record(
            start + hour,
            start + 3 * hour,
            2 * hour as u64,
            State::Saved,
        );
        let whole = record(start, end, 23 * hour as u64, State::Saved);
        let chart = compute(spring.clone(), vec![session], 0).chart.unwrap();
        let segment = &chart.segments[0];
        assert_eq!(
            (segment.start_minute, segment.end_minute, segment.end_clock),
            (60.0, 180.0, 240.0),
            "two real hours from 01:00 end at 04:00 on the clock"
        );
        let chart = compute(spring, vec![whole], 0).chart.unwrap();
        assert_eq!(
            (chart.segments[0].end_minute, chart.segments[0].end_clock),
            (1380.0, 1440.0),
            "the 23-hour day is drawn by its length and ends at 24:00"
        );
        // A period ending inside a day shows where it was clipped, not the end of the day.
        let partial = minute_range("2026-01-01", "00:00", "2026-01-01", "10:30", "UTC");
        let start = partial.start_ms;
        let long = record(start, start + 12 * hour, 12 * hour as u64, State::Saved);
        let chart = compute(partial, vec![long], 0).chart.unwrap();
        assert_eq!(chart.segments[0].end_clock, 630.0);
    }
    #[test]
    fn damaged_durations_saturate_in_the_chart_like_the_totals() {
        let whole = range("2026-01-01", "2026-01-01", "UTC");
        let start = whole.start_ms;
        let damaged = (0..3)
            .map(|index| {
                let at = start + index * 1000;
                let mut row = record(at, at + 1000, i64::MAX as u64, State::Saved);
                row.id = index + 1;
                row
            })
            .collect();
        let chart = compute(whole, damaged, 0).chart.unwrap();
        assert_eq!(chart.days[0].total_ms(), u64::MAX);
        assert_eq!(chart.series[0].total_ms, u64::MAX);
        // 1 January 2026 is a Thursday.
        assert_eq!(chart.rhythm[3][0], u64::MAX);
    }
    #[test]
    fn chart_keeps_running_and_review_time_apart_like_the_totals() {
        let whole = range("2026-01-01", "2026-01-01", "UTC");
        let start = whole.start_ms;
        let mut saved = record(start, start + 1000, 1000, State::Saved);
        saved.activity.project = Some(project(1, "Alpha", None));
        let mut running = record(start + 2000, start + 3000, 1000, State::Running);
        running.id = 2;
        running.activity.project = Some(project(1, "Alpha", None));
        let mut review = record(start + 4000, start + 9000, 5000, State::Review);
        review.id = 3;
        review.activity.project = Some(project(2, "Beta", None));
        let report = compute(whole, vec![saved, running, review], 0);
        let chart = report.chart.as_ref().unwrap();
        let day = &chart.days[0];
        assert_eq!(day.total_ms(), report.saved_ms + report.running_ms);
        assert_eq!(day.review_ms, report.review_ms);
        assert_eq!(day.saved[0].ms, 1000);
        assert_eq!(day.running.as_ref().unwrap().ms, 1000);
        assert_eq!(
            chart.rhythm.iter().flatten().sum::<u64>(),
            2000,
            "review time stays out, as in Total"
        );
        assert_eq!(chart.segments.len(), 3);
        // A project with only review time still appears, so its outline has a name.
        let beta = chart.series.iter().find(|s| s.title == "Beta").unwrap();
        assert_eq!(beta.total_ms, 0);
    }
    #[test]
    fn long_periods_keep_only_the_weekly_rhythm_and_exports_build_no_chart() {
        let long = range("2026-01-01", "2026-04-30", "UTC");
        assert!(long.days.len() > CHART_MAX_DAYS);
        let start = long.start_ms;
        let session = || {
            record(
                start + 3_600_000,
                start + 7_200_000,
                3_600_000,
                State::Saved,
            )
        };
        let report = compute(long, vec![session()], 0);
        let chart = report.chart.as_ref().unwrap();
        assert!(chart.too_long && chart.days.is_empty() && chart.segments.is_empty());
        // 1 January 2026 is a Thursday.
        assert_eq!(chart.rhythm[3][1], 3_600_000);
        assert_eq!(chart.series[0].total_ms, 3_600_000);
        assert_eq!(
            chart.weekday_counts.iter().sum::<u32>() as usize,
            report.range.days.len()
        );
        let fits = range("2026-01-01", "2026-04-02", "UTC");
        assert_eq!(fits.days.len(), CHART_MAX_DAYS);
        assert!(!compute(fits, vec![], 0).chart.unwrap().too_long);
        let exported = compute_all(range("2026-01-01", "2026-01-01", "UTC"), vec![session()], 0);
        assert!(exported.chart.is_none());
    }
    #[test]
    fn chart_skips_invalid_sessions_like_the_totals() {
        let whole = range("2026-01-01", "2026-01-01", "UTC");
        let start = whole.start_ms;
        let report = compute(
            whole,
            vec![
                record(start + 5000, start + 1000, 1000, State::Saved),
                record(start, start, 10, State::Saved),
            ],
            0,
        );
        assert_eq!(report.diagnostics.len(), 2);
        let chart = report.chart.unwrap();
        assert!(chart.segments.is_empty() && chart.series.is_empty());
    }
    #[test]
    fn half_open_boundaries_count_a_session_touching_midnight_on_one_side_only() {
        let first = range("2026-01-01", "2026-01-01", "UTC");
        let midnight = first.end_ms;
        let ends_at = || record(midnight - 1000, midnight, 1000, State::Saved);
        let starts_at = || record(midnight, midnight + 1000, 1000, State::Saved);
        let next = || range("2026-01-02", "2026-01-02", "UTC");
        assert_eq!(compute(first.clone(), vec![ends_at()], 0).saved_ms, 1000);
        assert_eq!(compute(next(), vec![ends_at()], 0).matching_sessions, 0);
        assert_eq!(compute(first, vec![starts_at()], 0).matching_sessions, 0);
        assert_eq!(compute(next(), vec![starts_at()], 0).saved_ms, 1000);
        let both = range("2026-01-01", "2026-01-02", "UTC");
        let report = compute(both, vec![ends_at(), starts_at()], 0);
        let days: Vec<_> = report.range.days.iter().map(|d| d.saved_ms).collect();
        assert_eq!((report.saved_ms, days), (2000, vec![1000, 1000]));
    }
    #[test]
    fn day_rows_cover_only_the_selected_minutes_on_partial_first_and_last_days() {
        let all = minute_range("2026-01-01", "22:00", "2026-01-03", "02:00", "UTC");
        let (begin, end) = (all.start_ms, all.end_ms);
        let span = (end - begin) as u64;
        let report = compute(
            all,
            vec![record(
                begin - 3_600_000,
                end + 3_600_000,
                span + 7_200_000,
                State::Saved,
            )],
            0,
        );
        let days: Vec<_> = report.range.days.iter().map(|d| d.saved_ms).collect();
        assert_eq!(days, vec![7_200_000, 86_400_000, 7_200_000]);
        assert_eq!(report.saved_ms, span);
    }
    #[test]
    fn invalid_request_is_rejected() {
        for request in [
            Request {
                from: "invalid".into(),
                through: "2026-01-01".into(),
                timezone: "UTC".into(),
                from_time: "00:00".into(),
                through_time: "24:00".into(),
            },
            Request {
                from: "2026-02-01".into(),
                through: "2026-01-01".into(),
                timezone: "UTC".into(),
                from_time: "00:00".into(),
                through_time: "24:00".into(),
            },
            Request {
                from: "2026-01-01".into(),
                through: "2026-01-01".into(),
                timezone: "No/Such_Zone".into(),
                from_time: "00:00".into(),
                through_time: "24:00".into(),
            },
        ] {
            assert!(Range::new(&request).is_err());
        }
    }
}
