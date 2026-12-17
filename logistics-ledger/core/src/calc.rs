//! Calculation formulas — LEGACY MOBILE definitions, ported verbatim.
//!
//! TODO（待用户定版）: desktop / mobile / requirements document disagree on
//! 总收入、发站/到站应收入、发站初计、总水分. Until the user decides, this
//! module keeps the old mobile formulas in one place so they can be changed
//! in exactly one spot:
//!   总收入       = Σ(到站收入 + 发站现付)
//!   发站应收入   = Σ((到站收入 + 发站现付) × rate)
//!   到站应收入   = Σ((到站收入 + 发站现付) × (1 - rate))
//!   水分         = Σ(发站初计 - 到站收入)
//!   累计赔偿     = Σ(送货 + 赔偿)
//!   发站初计建议 = 到站收入 + 发站现付 - 车费 - 送货 - 赔偿
//! rate: fazhanRevenueRateByYearAndRoute[year]["发站→到站"]
//!       -> fazhanRevenueRateByYear[year] -> 1.0

use crate::models::{SharedSettings, Trip};
use serde::Serialize;

pub fn rate_for(settings: &SharedSettings, trip: &Trip) -> f64 {
    let year = trip.date.get(..4).unwrap_or("");
    if let Some(by_route) = settings
        .fazhan_revenue_rate_by_year_and_route
        .as_ref()
        .and_then(|m| m.get(year))
    {
        let key = format!("{}→{}", trip.departure_station, trip.arrival_station);
        if let Some(r) = by_route.get(&key) {
            return *r;
        }
    }
    if let Some(r) = settings
        .fazhan_revenue_rate_by_year
        .as_ref()
        .and_then(|m| m.get(year))
    {
        return *r;
    }
    1.0
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub total_trips: usize,
    pub total_income: f64,
    pub arrival_income: f64,
    pub departure_cash: f64,
    pub freight: f64,
    pub compensation_all: f64,
    pub fazhan_income: f64,
    pub daozhan_income: f64,
    pub shuifen: f64,
}

pub fn summarize(settings: &SharedSettings, trips: &[Trip]) -> Summary {
    let mut s = Summary::default();
    for t in trips.iter().filter(|t| !t.deleted()) {
        let rate = rate_for(settings, t);
        let base = t.arrival_income + t.departure_cash;
        s.total_trips += 1;
        s.total_income += base;
        s.arrival_income += t.arrival_income;
        s.departure_cash += t.departure_cash;
        s.freight += t.freight;
        s.compensation_all += t.in_kind_compensation + t.compensation;
        s.fazhan_income += base * rate;
        s.daozhan_income += base * (1.0 - rate);
        s.shuifen += t.initial_calc - t.arrival_income;
    }
    s
}

/// 发站初计建议值（旧移动端公式，待用户定版）。
pub fn suggested_initial_calc(
    arrival_income: f64,
    departure_cash: f64,
    freight: f64,
    in_kind: f64,
    compensation: f64,
) -> f64 {
    arrival_income + departure_cash - freight - in_kind - compensation
}

/// Legacy validatePlate: 5-8 chars of CJK / letters / digits.
/// (UI copy says 5-10; kept verbatim until the user decides.)
pub fn validate_plate(plate: &str) -> bool {
    let chars: Vec<char> = plate.chars().collect();
    (5..=8).contains(&chars.len())
        && chars
            .iter()
            .all(|c| ('\u{4e00}'..='\u{9fa5}').contains(c) || c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Trip;
    use std::collections::BTreeMap;

    fn trip(arrival: f64, cash: f64) -> Trip {
        Trip {
            date: "2026-12-01".into(),
            departure_station: "昆明".into(),
            arrival_station: "广东".into(),
            arrival_income: arrival,
            departure_cash: cash,
            freight: 50.0,
            initial_calc: 70.0,
            ..Default::default()
        }
    }

    #[test]
    fn mobile_formulas() {
        let mut settings = SharedSettings::default();
        let mut by_route = BTreeMap::new();
        by_route.insert("昆明→广东".to_string(), 0.9);
        let mut outer = BTreeMap::new();
        outer.insert("2026".to_string(), by_route);
        settings.fazhan_revenue_rate_by_year_and_route = Some(outer);
        let s = summarize(&settings, &[trip(100.0, 20.0)]);
        assert_eq!(s.total_income, 120.0);
        assert!((s.fazhan_income - 108.0).abs() < 1e-9);
        assert!((s.daozhan_income - 12.0).abs() < 1e-9);
        assert_eq!(s.shuifen, -30.0);
        assert_eq!(suggested_initial_calc(100.0, 20.0, 50.0, 0.0, 0.0), 70.0);
    }

    #[test]
    fn plate_validation() {
        assert!(validate_plate("云A12345"));
        assert!(!validate_plate("云A12"));
        assert!(!validate_plate("云A1234567"));
    }
}
