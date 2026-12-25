//! Interest rate meetings from the Federal Reserve's public calendar page.

use chrono::{NaiveDate, Utc};
use reqwest::Client;

use super::{ProviderError, http::fetch_text};

pub const CALENDAR_URL: &str = "https://www.federalreserve.gov/monetarypolicy/fomccalendars.htm";
/// Eight are scheduled each year. Fewer means that the page was not understood.
const FEWEST_MEETINGS: usize = 6;
const MONTHS: [&str; 12] =
    ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

/// The last day of each scheduled meeting, when the decision is published.
pub async fn decision_dates(client: &Client) -> Result<Vec<NaiveDate>, ProviderError> {
    let page = fetch_text(client.get(CALENDAR_URL)).await?;
    let dates = parse(&page);
    let this_year = Utc::now().date_naive();
    if !dates.iter().any(|date| *date >= this_year) {
        return Err(ProviderError::Data("the Fed calendar has no upcoming meetings"));
    }
    Ok(dates)
}

fn parse(page: &str) -> Vec<NaiveDate> {
    let mut dates = Vec::new();
    let mut sections = page.split(" FOMC Meetings</a>");
    let year_before = |text: &str| text.get(text.len().checked_sub(4)?..)?.parse::<i32>().ok();
    let mut year = sections.next().and_then(year_before);
    for section in sections {
        if let Some(year) = year {
            let meetings: Vec<NaiveDate> = section
                .split("fomc-meeting__month")
                .skip(1)
                .filter_map(|row| decision_date(row, year))
                .collect();
            if meetings.len() >= FEWEST_MEETINGS {
                dates.extend(meetings);
            }
        }
        year = year_before(section);
    }
    dates
}

/// Reads rows such as "January 26-27", "March 16-17*", and "Apr/May 30-1".
/// Notation votes and unscheduled meetings have other formats and are skipped.
fn decision_date(row: &str, year: i32) -> Option<NaiveDate> {
    let month = between(row, "<strong>", "</strong>")?.rsplit('/').next()?.to_lowercase();
    let month = MONTHS.iter().position(|name| month.starts_with(name))?;
    let (_, cell) = row.split_once("fomc-meeting__date")?;
    let days = between(cell, ">", "<")?.trim().trim_end_matches('*');
    let (_, last_day) = days.split_once('-')?;
    NaiveDate::from_ymd_opt(year, u32::try_from(month).ok()? + 1, last_day.trim().parse().ok()?)
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    text.split_once(start)?.1.split_once(end).map(|(found, _)| found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_decision_dates_from_the_real_page() {
        let dates = parse(include_str!("../../tests/fixtures/fed_calendar.html"));
        let year = |year: &str| -> Vec<String> {
            dates.iter().map(ToString::to_string).filter(|date| date.starts_with(year)).collect()
        };
        assert_eq!(
            year("2027"),
            [
                "2027-01-27",
                "2027-03-17",
                "2027-04-28",
                "2027-06-09",
                "2027-07-28",
                "2027-09-15",
                "2027-10-27",
                "2027-11-17"
            ]
        );
        assert_eq!(year("2026").len(), 8);
        assert_eq!(year("2025").len(), 8, "the notation vote is not a meeting");
        assert!(year("2024").contains(&"2024-05-01".into()), "April 30 to May 1");
    }

    #[test]
    fn a_changed_page_yields_nothing() {
        assert!(parse("").is_empty());
        assert!(parse("<h4>2027 FOMC Meetings</a></h4><p>January 26-27</p>").is_empty());
    }
}
