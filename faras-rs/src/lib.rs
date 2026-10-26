//! `faras-rs` — a client for the **Faras** ride-hailing API (East Africa).
//!
//! Faras (https://faras.com) is the East-African ride-hailing app that runs
//! Boda (motorcycle), Bajaj (tricycle), Faras and Faras XL (car) trips. It
//! covers **5 countries / 14 cities**: Kenya (Nairobi, Mombasa, Nakuru,
//! Eldoret), Tanzania (Dar es Salaam, Arusha, Dodoma, Mwanza), Uganda
//! (Kampala, Mbarara), Ethiopia (Addis Ababa) and Sudan (Khartoum, Wad
//! Madani, Port Sudan).
//!
//! The mobile app talks to a small JSON REST API on
//! `https://tma.faras.com`; this crate wraps every endpoint that was captured
//! on 2026-10-16, plus the image CDN on `https://images.faras.com`. The API
//! itself is country-agnostic — the city comes from `country` + `city` +
//! `city_id` in the request body.
//!
//! ## Authentication
//!
//! A session is a **token + user id** pair. It comes out of `/userslogin` and
//! is sent in the JSON body of every authenticated call — there is no cookie
//! and no `Authorization` header.
//!
//! ```text
//! POST /verification              → send an OTP to the phone number
//! POST /check_user_otp            → check the OTP
//! POST /userslogin                → token + user_id (the OTP goes into `number`)
//! ```
//!
//! ## Endpoints
//!
//! | Endpoint | Needs a session | Gives |
//! |---|---|---|
//! | `POST /userslogin` | – | token, user id, rider profile |
//! | `POST /verification` | – | asks Faras to send an OTP |
//! | `POST /check_user_otp` | – | validates the OTP |
//! | `POST /typelist_selectedcountrycity` | yes | city rules, enabled services, service types + prices |
//! | `POST /calculate_trip_fares` | yes | one quote per service type + the route |
//! | `POST /get_nearby_providers` | yes | drivers around a point |
//! | `POST /get_payment_method` | yes | payment options, wallet balance |
//! | `POST /get_recent_locations` | yes | recently searched places |
//! | `POST /usergettripstatus` | yes | status of the running trip (`453` = none) |
//! | `POST /userhistory` | yes | trip history |
//! | `POST /getuserpromotions` | yes | promotions, miles, referral bonus |
//! | `POST /getsettingdetailuser` | yes | server-side feature flags |
//! | `POST /get_delivery_types` | – | delivery types of a city |
//! | `GET  /get_all_gif_ads` | – | the GIF ads of the home screen |
//! | `GET  images.faras.com/ride/…` | – | service images, map pins, profile pictures |
//!
//! ## Library
//!
//! ```no_run
//! use faras_rs::{FarasClient, GeoPoint, TripFareRequest};
//!
//! let mut client = FarasClient::new();
//!
//! // 1. log in (the OTP is what the user received by SMS)
//! let login = client.login(&faras_rs::LoginRequest::manual("700000000", "+255").with_otp("8122"))?;
//! let token = login.token.clone().unwrap();
//!
//! // 2. ask for a quote
//! let req = TripFareRequest::new(
//!     "62d3c16fd39b259429b67607",                 // city id (Dar es Salaam)
//!     GeoPoint::new(-6.778_014, 39.223_797),      // pickup
//!     GeoPoint::new(-6.772_694, 39.219_642),      // destination
//! );
//! let fares = client.trip_fares(&req)?;
//!
//! for price in &fares.prices {
//!     println!("{:>10?}  TSh {:?}", price.typename, price.total);
//! }
//! # Ok::<(), faras_rs::Error>(())
//! ```
//!
//! ## The fare formula
//!
//! [`fare`] re-computes the quote locally, which is handy for offline
//! estimates and for checking what the server did:
//!
//! ```text
//! total = max(base + per_km·km + per_min·min, min_fare)
//! ```
//!
//! ## Politeness
//!
//! The client rate-limits itself (default 250 ms between requests) and
//! retries 5xx / transport failures with a small backoff. Use the sessions
//! you own, and be gentle with the live API.

pub mod client;
pub mod error;
pub mod fare;
pub mod model;
pub mod session;

pub use client::{FarasClient, DEFAULT_BASE, DEFAULT_IMAGE_BASE};
pub use error::{Error, Result};
pub use fare::{estimate, Extras, FareBreakdown, PriceRules};
pub use model::*;
pub use session::{Session, DEFAULT_COUNTRY_PHONE_CODE, DEFAULT_DEVICE_TIMEZONE};
