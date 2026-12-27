//! GPS satellite positions backend.
//!
//! * [`parser`] reads GPS records from RINEX 2.x and 3.x navigation files.
//! * [`orbit`] turns broadcast ephemerides into ECEF positions.
//! * [`api`] serves those positions over HTTP, as described in `API_CONTRACT.md`.

pub mod api;
pub mod orbit;
pub mod parser;
