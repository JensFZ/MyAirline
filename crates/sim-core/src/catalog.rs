//! The read model for immutable content.
//!
//! The snapshot carries only what changes; airports and aircraft types are
//! fetched once when a campaign is opened. Keeping them out of the per-frame
//! snapshot is what lets the snapshot stay small enough to send every tick.

use serde::{Deserialize, Serialize};
use sim_content::Content;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub airports: Vec<AirportView>,
    pub aircraft_types: Vec<AircraftTypeView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct AirportView {
    pub code: String,
    pub name: String,
    pub city: String,
    pub country: String,
    pub lat: f32,
    pub lon: f32,
    pub runway_m: u32,
    pub movement_fee_per_tonne: f64,
    pub passenger_fee: f64,
    /// Population the airport draws on, in millions. It is what the demand
    /// model is built from, so it is also the honest measure of how big an
    /// airport is - runway length is not: Athens and Dubai have the same
    /// 4000 m, and eight times the difference in traffic.
    pub catchment: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct AircraftTypeView {
    pub id: String,
    pub name: String,
    pub seats: u32,
    pub mtow_t: f32,
    pub range_km: f32,
    pub cruise_kmh: f32,
    pub price: f64,
    pub min_runway_m: u32,
    pub turnaround_min: u32,
}

impl Catalog {
    pub fn of(content: &Content) -> Self {
        Self {
            airports: content
                .airports()
                .map(|a| AirportView {
                    code: a.code.clone(),
                    name: a.name.clone(),
                    city: a.city.clone(),
                    country: a.country.clone(),
                    lat: a.lat,
                    lon: a.lon,
                    runway_m: a.runway_m,
                    movement_fee_per_tonne: a.movement_fee_per_tonne,
                    passenger_fee: a.passenger_fee,
                    catchment: a.catchment,
                })
                .collect(),
            aircraft_types: content
                .aircraft_types()
                .map(|t| AircraftTypeView {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    seats: t.seats,
                    mtow_t: t.mtow_t,
                    range_km: t.range_km,
                    cruise_kmh: t.cruise_kmh,
                    price: t.price,
                    min_runway_m: t.min_runway_m,
                    turnaround_min: t.turnaround_min,
                })
                .collect(),
        }
    }
}
