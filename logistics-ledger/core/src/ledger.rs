//! Ledger normalization, merging and cross-month moves — ported from
//! packages/core/src/usecases/ledger.ts and syncLogic.ts.

use crate::models::*;
use crate::timeutil::*;

fn safe_number(v: f64) -> f64 {
    if v.is_finite() && v >= 0.0 {
        v
    } else {
        0.0
    }
}

fn parse_legacy_delivery(text: &str) -> (f64, f64) {
    // Sum "送123" into in-kind, "赔45" into compensation (legacy regex).
    let mut in_kind = 0.0;
    let mut comp = 0.0;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '送' || c == '赔' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            let start = j;
            let mut seen_dot = false;
            while j < chars.len()
                && (chars[j].is_ascii_digit() || (chars[j] == '.' && !seen_dot))
            {
                if chars[j] == '.' {
                    seen_dot = true;
                }
                j += 1;
            }
            if j > start {
                let num: String = chars[start..j].iter().collect();
                if let Ok(n) = num.parse::<f64>() {
                    if c == '送' {
                        in_kind += n;
                    } else {
                        comp += n;
                    }
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    (in_kind, comp)
}

/// Migrate legacy trip shapes in place (status/route/deliveryFee/
/// deliveryCompensation fields, timestamp normalization, device ids).
pub fn normalize_ledger(mut ledger: MonthlyLedger) -> MonthlyLedger {
    ledger.created_at = ledger.created_at.as_deref().map(to_shanghai_iso);
    ledger.updated_at = ledger.updated_at.as_deref().map(to_shanghai_iso);
    ledger.created_by_device_id = ledger
        .created_by_device_id
        .as_deref()
        .map(short_device_id);
    ledger.updated_by_device_id = ledger
        .updated_by_device_id
        .as_deref()
        .map(short_device_id);
    let file_created_by = ledger.created_by_device_id.clone();
    let file_updated_by = ledger.updated_by_device_id.clone();

    for trip in ledger.trips.iter_mut() {
        trip.extra.remove("status");
        if let Some(route) = trip.route.take() {
            if let Some((dep, arr)) = route.split_once('-') {
                if trip.departure_station.is_empty() {
                    trip.departure_station = dep.to_string();
                }
                if trip.arrival_station.is_empty() {
                    trip.arrival_station = arr.to_string();
                }
            }
        }
        let delivery_fee = trip
            .extra
            .remove("deliveryFee")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let mut in_kind = safe_number(trip.in_kind_compensation);
        if in_kind == 0.0 {
            in_kind = safe_number(delivery_fee);
        }
        let mut comp = safe_number(trip.compensation);
        if let Some(legacy) = trip.delivery_compensation.take() {
            if !legacy.trim().is_empty() {
                let (li, lc) = parse_legacy_delivery(&legacy.replace('，', ","));
                if in_kind == 0.0 && li > 0.0 {
                    in_kind = li;
                }
                if comp == 0.0 && lc > 0.0 {
                    comp = lc;
                }
            }
        }
        trip.in_kind_compensation = in_kind;
        trip.compensation = comp;
        if !trip.created_at.is_empty() {
            trip.created_at = to_shanghai_iso(&trip.created_at);
        }
        if !trip.updated_at.is_empty() {
            trip.updated_at = to_shanghai_iso(&trip.updated_at);
        }
        trip.created_by_device_id = Some(
            trip.created_by_device_id
                .as_deref()
                .map(short_device_id)
                .or_else(|| file_created_by.clone())
                .or_else(|| file_updated_by.clone())
                .unwrap_or_else(|| "unknown".to_string()),
        );
        trip.updated_by_device_id = Some(
            trip.updated_by_device_id
                .as_deref()
                .map(short_device_id)
                .or_else(|| file_updated_by.clone())
                .or_else(|| file_created_by.clone())
                .unwrap_or_else(|| "unknown".to_string()),
        );
    }
    ledger
}

/// Merge two ledgers by trip id, newer updatedAt wins (legacy mergeLedger).
pub fn merge_ledger(local: &MonthlyLedger, remote: &MonthlyLedger) -> MonthlyLedger {
    let mut trips: Vec<Trip> = Vec::new();
    for trip in &local.trips {
        trips.push(trip.clone());
    }
    for trip in &remote.trips {
        match trips.iter_mut().find(|t| t.id == trip.id) {
            None => trips.push(trip.clone()),
            Some(existing) => {
                if merge_ts_ms(Some(&trip.updated_at))
                    > merge_ts_ms(Some(&existing.updated_at))
                {
                    *existing = trip.clone();
                }
            }
        }
    }
    let remote_wins = merge_ts_ms(remote.updated_at.as_deref())
        > merge_ts_ms(local.updated_at.as_deref());
    let winner = if remote_wins { remote } else { local };
    MonthlyLedger {
        version: local.version.clone(),
        year: local.year,
        month: local.month,
        trips,
        created_at: local
            .created_at
            .clone()
            .or_else(|| remote.created_at.clone())
            .or_else(|| winner.created_at.clone()),
        created_by_device_id: local
            .created_by_device_id
            .clone()
            .or_else(|| remote.created_by_device_id.clone())
            .or_else(|| winner.created_by_device_id.clone()),
        updated_at: winner.updated_at.clone(),
        updated_by_device_id: winner.updated_by_device_id.clone(),
        extra: winner.extra.clone(),
    }
}

/// Whole-file LWW for shared settings (legacy mergeSettings).
pub fn merge_settings(local: &SharedSettings, remote: &SharedSettings) -> SharedSettings {
    let remote_wins = merge_ts_ms(remote.updated_at.as_deref())
        > merge_ts_ms(local.updated_at.as_deref());
    let mut winner = if remote_wins {
        remote.clone()
    } else {
        local.clone()
    };
    winner.created_at = local
        .created_at
        .clone()
        .or_else(|| remote.created_at.clone())
        .or_else(|| winner.created_at.clone());
    winner.created_by_device_id = local
        .created_by_device_id
        .clone()
        .or_else(|| remote.created_by_device_id.clone())
        .or_else(|| winner.created_by_device_id.clone());
    winner
}

/// Cross-month move: source keeps a tombstone, target upserts by id.
/// Caller writes target first, then source.
pub fn move_trip(
    source: &MonthlyLedger,
    target: &MonthlyLedger,
    updated_trip: Trip,
    device_id: &str,
) -> Option<(MonthlyLedger, MonthlyLedger)> {
    if !source.trips.iter().any(|t| t.id == updated_trip.id) {
        return None;
    }
    let now = now_shanghai_iso();
    let who = short_device_id(device_id);
    let mut moved = updated_trip;
    moved.is_deleted = Some(false);
    moved.updated_at = now.clone();
    moved.updated_by_device_id = Some(who.clone());

    let mut next_source = source.clone();
    for t in next_source.trips.iter_mut() {
        if t.id == moved.id {
            t.is_deleted = Some(true);
            t.updated_at = now.clone();
            t.updated_by_device_id = Some(who.clone());
        }
    }
    let mut next_target = target.clone();
    match next_target.trips.iter_mut().find(|t| t.id == moved.id) {
        Some(existing) => *existing = moved,
        None => next_target.trips.push(moved),
    }
    Some((next_source, next_target))
}

pub fn stamp_trip_new(trip: &mut Trip, device_id: &str) {
    let now = now_shanghai_iso();
    let who = short_device_id(device_id);
    trip.id = new_id();
    trip.created_at = now.clone();
    trip.updated_at = now;
    trip.created_by_device_id = Some(who.clone());
    trip.updated_by_device_id = Some(who);
}

pub fn stamp_trip_update(trip: &mut Trip, device_id: &str) {
    trip.updated_at = now_shanghai_iso();
    trip.updated_by_device_id = Some(short_device_id(device_id));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trip(id: &str, updated: &str, income: f64) -> Trip {
        Trip {
            id: id.into(),
            date: "2026-12-01".into(),
            arrival_income: income,
            created_at: updated.into(),
            updated_at: updated.into(),
            ..Default::default()
        }
    }

    #[test]
    fn merge_newer_wins_and_tombstone_survives() {
        let mut local = MonthlyLedger::empty(2026, 12);
        local.trips.push(trip("a", "2026-12-01T10:00:00.000+08:00", 100.0));
        let mut remote = MonthlyLedger::empty(2026, 12);
        let mut deleted = trip("a", "2026-12-02T10:00:00.000+08:00", 100.0);
        deleted.is_deleted = Some(true);
        remote.trips.push(deleted);
        remote.trips.push(trip("b", "2026-12-02T10:00:00.000+08:00", 50.0));
        let merged = merge_ledger(&local, &remote);
        assert_eq!(merged.trips.len(), 2);
        assert!(merged.trips.iter().find(|t| t.id == "a").unwrap().deleted());
    }

    #[test]
    fn cross_month_move_leaves_tombstone() {
        let mut source = MonthlyLedger::empty(2026, 1);
        source.trips.push(trip("a", "2026-01-31T10:00:00.000+08:00", 100.0));
        let target = MonthlyLedger::empty(2026, 2);
        let mut updated = trip("a", "", 100.0);
        updated.date = "2026-02-01".into();
        let (src, tgt) = move_trip(&source, &target, updated, "dev_x").unwrap();
        assert!(src.trips[0].deleted());
        assert_eq!(tgt.trips.len(), 1);
        assert!(!tgt.trips[0].deleted());
        // re-running upserts, no duplicate
        let (_, tgt2) = move_trip(&src, &tgt, tgt.trips[0].clone(), "dev_x").unwrap();
        assert_eq!(tgt2.trips.len(), 1);
    }

    #[test]
    fn normalize_legacy_fields() {
        let mut ledger = MonthlyLedger::empty(2026, 12);
        let mut t = trip("a", "2026-12-01T02:00:00Z", 100.0);
        t.delivery_compensation = Some("送100，赔50".into());
        t.route = Some("昆明-广东".into());
        ledger.trips.push(t);
        let n = normalize_ledger(ledger);
        assert_eq!(n.trips[0].in_kind_compensation, 100.0);
        assert_eq!(n.trips[0].compensation, 50.0);
        assert_eq!(n.trips[0].departure_station, "昆明");
        assert_eq!(n.trips[0].updated_at, "2026-12-01T10:00:00.000+08:00");
    }
}
