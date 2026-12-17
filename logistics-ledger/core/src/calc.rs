//! Calculation formulas — 用户 2026-12-17 定版基线（取代旧三套口径）。
//!
//!   每车利润   = 到站收入 + 发站现付 − 送货 − 赔偿 − 车运价 − 临时加价
//!   总收入利润 = Σ每车利润（亏损照常扣减）
//!   发站应     = Σ(每车利润 × 发站比例)；到站应 = Σ(每车利润 × (1−比例))
//!                亏损同比例分担。比例优先级：年度+线路 > 年度 > 全局
//!                fazhanRate > 旧标量 fazhanRevenueRate > 1.0（未配置）
//!   水分       = 每车 max(发站初计 − 到站收入, 0)；到站超初计按多的算、
//!                水分记 0 不抵扣其它车，超出部分单独统计提示
//!   车运价汇总 = Σ(车运价 + 临时加价)，明细分开
//!   送货赔偿   = Σ(送货 + 赔偿)；发站总现付 = Σ发站现付
//! 先筛选再汇总：调用方先按年/月/线路/发站/到站/车牌/车型过滤，
//! 已删除不算，逐项相加。
//!
//! 验算例：车运价2000 初计5200 现付300 送货100 赔偿50 到站5000
//!   → 利润3150，发站45%=1417.50，到站55%=1732.50，水分200。

use crate::models::{SharedSettings, Trip};
use serde::Serialize;

/// 比例归一：存量可能存 0.45 或 45，统一 0-1 钳制（与前端 normalizeRate 一致）。
pub fn normalize_rate(v: f64) -> f64 {
    let r = if v > 1.0 && v <= 100.0 { v / 100.0 } else { v };
    r.clamp(0.0, 1.0)
}

pub fn rate_for(settings: &SharedSettings, trip: &Trip) -> f64 {
    let year = trip.date.get(..4).unwrap_or("");
    if let Some(by_route) = settings
        .fazhan_revenue_rate_by_year_and_route
        .as_ref()
        .and_then(|m| m.get(year))
    {
        let key = format!("{}→{}", trip.departure_station, trip.arrival_station);
        if let Some(r) = by_route.get(&key) {
            return normalize_rate(*r);
        }
    }
    if let Some(r) = settings
        .fazhan_revenue_rate_by_year
        .as_ref()
        .and_then(|m| m.get(year))
    {
        return normalize_rate(*r);
    }
    if let Some(r) = settings.fazhan_rate {
        return normalize_rate(r);
    }
    if let Some(r) = settings.fazhan_revenue_rate {
        return normalize_rate(r);
    }
    1.0
}

/// 每车利润（定版公式）。
pub fn trip_profit(t: &Trip) -> f64 {
    t.arrival_income + t.departure_cash - t.in_kind_compensation - t.compensation
        - t.freight
        - t.temp_surcharge
}

/// 每车水分：到站超初计时记 0，不出现负数抵扣其它车。
pub fn trip_shuifen(t: &Trip) -> f64 {
    (t.initial_calc - t.arrival_income).max(0.0)
}

/// 到站超出初计的金额（>0 时报表黄色提示）。
pub fn trip_over_initial(t: &Trip) -> f64 {
    (t.arrival_income - t.initial_calc).max(0.0)
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub total_trips: usize,
    /// 总收入利润 = Σ每车利润。
    pub total_profit: f64,
    pub arrival_income: f64,
    pub departure_cash: f64,
    /// 车运价汇总（含临时加价）。
    pub freight: f64,
    /// 正常车运价合计（不含临时加价，明细分开显示）。
    pub freight_base: f64,
    pub temp_surcharge: f64,
    /// 送货赔偿 = Σ(送货 + 赔偿)。
    pub compensation_all: f64,
    pub fazhan_income: f64,
    pub daozhan_income: f64,
    pub shuifen: f64,
    pub loss_trips: usize,
    /// 亏损合计（正数金额）。
    pub loss_total: f64,
    /// 到站超初计车数与超出合计。
    pub over_trips: usize,
    pub over_total: f64,
}

pub fn summarize(settings: &SharedSettings, trips: &[Trip]) -> Summary {
    let mut s = Summary::default();
    for t in trips.iter().filter(|t| !t.deleted()) {
        let rate = rate_for(settings, t);
        let profit = trip_profit(t);
        s.total_trips += 1;
        s.total_profit += profit;
        s.arrival_income += t.arrival_income;
        s.departure_cash += t.departure_cash;
        s.freight += t.freight + t.temp_surcharge;
        s.freight_base += t.freight;
        s.temp_surcharge += t.temp_surcharge;
        s.compensation_all += t.in_kind_compensation + t.compensation;
        s.fazhan_income += profit * rate;
        s.daozhan_income += profit * (1.0 - rate);
        s.shuifen += trip_shuifen(t);
        if profit < 0.0 {
            s.loss_trips += 1;
            s.loss_total += -profit;
        }
        let over = trip_over_initial(t);
        if over > 0.0 {
            s.over_trips += 1;
            s.over_total += over;
        }
    }
    s
}

/// 发站初计建议值 = 每车利润公式（录入页留空自动采用）。
pub fn suggested_initial_calc(
    arrival_income: f64,
    departure_cash: f64,
    freight: f64,
    temp_surcharge: f64,
    in_kind: f64,
    compensation: f64,
) -> f64 {
    arrival_income + departure_cash - freight - temp_surcharge - in_kind - compensation
}

/// Legacy validatePlate: 5-8 chars of CJK / letters / digits.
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

    fn example_trip() -> Trip {
        Trip {
            date: "2026-12-16".into(),
            departure_station: "昆明".into(),
            arrival_station: "广东".into(),
            plate: "湘AC1111".into(),
            arrival_income: 5000.0,
            departure_cash: 300.0,
            freight: 2000.0,
            temp_surcharge: 0.0,
            in_kind_compensation: 100.0,
            compensation: 50.0,
            initial_calc: 5200.0,
            ..Default::default()
        }
    }

    #[test]
    fn baseline_example() {
        let mut settings = SharedSettings::default();
        settings.fazhan_rate = Some(0.45);
        let s = summarize(&settings, &[example_trip()]);
        assert_eq!(s.total_trips, 1);
        assert_eq!(s.total_profit, 3150.0);
        assert!((s.fazhan_income - 1417.5).abs() < 1e-9);
        assert!((s.daozhan_income - 1732.5).abs() < 1e-9);
        assert_eq!(s.shuifen, 200.0);
        assert_eq!(s.freight, 2000.0);
        assert_eq!(s.compensation_all, 150.0);
        assert_eq!(s.departure_cash, 300.0);
        assert_eq!(s.loss_trips, 0);
        assert_eq!(s.over_trips, 0);
        assert_eq!(suggested_initial_calc(5000.0, 300.0, 2000.0, 0.0, 100.0, 50.0), 3150.0);
    }

    #[test]
    fn over_initial_shuifen_zero_no_offset_and_loss() {
        let mut settings = SharedSettings::default();
        settings.fazhan_rate = Some(0.45);
        let over = Trip {
            date: "2026-12-17".into(),
            departure_station: "昆明".into(),
            arrival_station: "广东".into(),
            arrival_income: 4300.0,
            freight: 1000.0,
            initial_calc: 4000.0,
            ..Default::default()
        };
        let loss = Trip {
            date: "2026-12-15".into(),
            departure_station: "昆明".into(),
            arrival_station: "广东".into(),
            arrival_income: 2000.0,
            freight: 2600.0,
            temp_surcharge: 200.0,
            in_kind_compensation: 300.0,
            compensation: 100.0,
            initial_calc: 3000.0,
            ..Default::default()
        };
        let s = summarize(&settings, &[example_trip(), over, loss]);
        assert_eq!(s.total_profit, 5250.0);
        assert_eq!(s.shuifen, 1200.0);
        assert_eq!(s.over_trips, 1);
        assert_eq!(s.over_total, 300.0);
        assert_eq!(s.loss_trips, 1);
        assert_eq!(s.loss_total, 1200.0);
        assert_eq!(s.freight, 5800.0);
        assert_eq!(s.freight_base, 5600.0);
        assert_eq!(s.temp_surcharge, 200.0);
        assert!((s.fazhan_income - 5250.0 * 0.45).abs() < 1e-9);
    }

    #[test]
    fn rate_priority_route_year_global() {
        let mut settings = SharedSettings::default();
        settings.fazhan_rate = Some(0.45);
        let mut by_year = BTreeMap::new();
        by_year.insert("2026".to_string(), 0.5);
        settings.fazhan_revenue_rate_by_year = Some(by_year);
        let mut by_route = BTreeMap::new();
        by_route.insert("昆明→广东".to_string(), 0.9);
        let mut outer = BTreeMap::new();
        outer.insert("2026".to_string(), by_route);
        settings.fazhan_revenue_rate_by_year_and_route = Some(outer);
        assert_eq!(rate_for(&settings, &example_trip()), 0.9);
        let mut other = example_trip();
        other.arrival_station = "大理".into();
        assert_eq!(rate_for(&settings, &other), 0.5);
        other.date = "2025-01-01".into();
        assert_eq!(rate_for(&settings, &other), 0.45);
        settings.fazhan_rate = None;
        settings.fazhan_revenue_rate_by_year = None;
        settings.fazhan_revenue_rate_by_year_and_route = None;
        assert_eq!(rate_for(&settings, &other), 1.0);
    }

    #[test]
    fn deleted_excluded() {
        let settings = SharedSettings::default();
        let mut t = example_trip();
        t.is_deleted = Some(true);
        assert_eq!(summarize(&settings, &[t]).total_trips, 0);
    }

    #[test]
    fn plate_validation() {
        assert!(validate_plate("云A12345"));
        assert!(!validate_plate("云A12"));
        assert!(!validate_plate("云A1234567"));
    }
}
