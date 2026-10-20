//! Public Apple Wallet endpoints:
//!   * signed `.pkpass` downloads (samples + issued passes) — these are the URLs
//!     the QR codes point at, reachable from the iPhone over the LAN;
//!   * the pass-update web service Wallet calls to register devices and fetch
//!     refreshed passes (`/wallet/v1/...`), backed by APNs push.
//!
//! Auth for the web service is the per-pass token in `Authorization: ApplePass
//! <token>` — NOT the admin session, since these are hit by the device.

use applewallet::{samples, webservice::*};
use bytes::Bytes;
use salvo::http::header;
use salvo::http::StatusCode;
use salvo::prelude::*;

use crate::get_wallet_kit;

const PKPASS_MIME: &str = "application/vnd.apple.pkpass";

fn render_pkpass(res: &mut Response, bytes: Vec<u8>, filename: &str) {
    res.headers_mut()
        .insert(header::CONTENT_TYPE, PKPASS_MIME.parse().unwrap());
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"{filename}\"")
            .parse()
            .unwrap(),
    );
    res.body(salvo::http::ResBody::Once(Bytes::from(bytes)));
}

fn unavailable(res: &mut Response) {
    res.status_code(StatusCode::SERVICE_UNAVAILABLE);
    res.render(Text::Plain(
        "Apple Wallet signing material not configured on this server.",
    ));
}

/// `GET /wallet/sample/{id}.pkpass` — sign a fresh sample and return it.
#[handler]
pub async fn download_sample(req: &mut Request, res: &mut Response) {
    let Some(kit) = get_wallet_kit() else {
        return unavailable(res);
    };
    let id = req.param::<String>("id").unwrap_or_default();
    let id = id.trim_end_matches(".pkpass");
    let Some(pass) = samples::sample_pass_by_id(id) else {
        res.status_code(StatusCode::NOT_FOUND);
        res.render(Text::Plain("Unknown sample pass"));
        return;
    };
    // Samples are issued as updatable so they can be pushed/refreshed later.
    match kit.issue_updatable(&pass) {
        Ok(issued) => render_pkpass(res, issued.pkpass, &format!("{id}.pkpass")),
        Err(e) => {
            tracing::error!("wallet sample sign failed: {e}");
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Text::Plain("Unable to generate pass"));
        }
    }
}

/// `GET /wallet/pass/{serial}.pkpass` — re-sign an already-issued, stored pass.
#[handler]
pub async fn download_pass(req: &mut Request, res: &mut Response) {
    let Some(kit) = get_wallet_kit() else {
        return unavailable(res);
    };
    let serial = req.param::<String>("serial").unwrap_or_default();
    let serial = serial.trim_end_matches(".pkpass");
    match kit.sign_stored(&kit.config.pass_type_id, serial) {
        Ok(bytes) => render_pkpass(res, bytes, &format!("{serial}.pkpass")),
        Err(_) => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(Text::Plain("Unknown pass"));
        }
    }
}

// ───────────────────────── Apple Wallet web service ─────────────────────────

fn bearer_apple_pass(req: &Request) -> Option<String> {
    let raw = req.headers().get(header::AUTHORIZATION)?.to_str().ok()?;
    raw.strip_prefix("ApplePass ").map(|s| s.to_string())
}

/// POST `/v1/devices/{deviceId}/registrations/{passType}/{serial}`
#[handler]
pub async fn register_device(req: &mut Request, res: &mut Response) {
    let Some(kit) = get_wallet_kit() else {
        return unavailable(res);
    };
    let device_id = req.param::<String>("device_id").unwrap_or_default();
    let pass_type = req.param::<String>("pass_type").unwrap_or_default();
    let serial = req.param::<String>("serial").unwrap_or_default();

    let token = bearer_apple_pass(req).unwrap_or_default();
    if !kit.verify_auth(&pass_type, &serial, &token) {
        res.status_code(StatusCode::UNAUTHORIZED);
        return;
    }
    let body: RegistrationBody = match req.parse_json().await {
        Ok(b) => b,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            return;
        }
    };
    kit.store().register_device(DeviceRegistration {
        device_id,
        pass_type,
        serial,
        push_token: body.push_token,
    });
    res.status_code(StatusCode::CREATED);
}

/// DELETE `/v1/devices/{deviceId}/registrations/{passType}/{serial}`
#[handler]
pub async fn unregister_device(req: &mut Request, res: &mut Response) {
    let Some(kit) = get_wallet_kit() else {
        return unavailable(res);
    };
    let device_id = req.param::<String>("device_id").unwrap_or_default();
    let pass_type = req.param::<String>("pass_type").unwrap_or_default();
    let serial = req.param::<String>("serial").unwrap_or_default();
    let token = bearer_apple_pass(req).unwrap_or_default();
    if !kit.verify_auth(&pass_type, &serial, &token) {
        res.status_code(StatusCode::UNAUTHORIZED);
        return;
    }
    kit.store().unregister_device(&device_id, &pass_type, &serial);
    res.status_code(StatusCode::OK);
}

/// GET `/v1/devices/{deviceId}/registrations/{passType}?passesUpdatedSince=tag`
#[handler]
pub async fn list_updated_serials(req: &mut Request, res: &mut Response) {
    let Some(kit) = get_wallet_kit() else {
        return unavailable(res);
    };
    let device_id = req.param::<String>("device_id").unwrap_or_default();
    let pass_type = req.param::<String>("pass_type").unwrap_or_default();
    let since = req.query::<String>("passesUpdatedSince");

    let (serials, last_updated) =
        kit.store()
            .serials_updated_since(&device_id, &pass_type, since.as_deref());
    if serials.is_empty() {
        res.status_code(StatusCode::NO_CONTENT);
        return;
    }
    res.render(Json(SerialList {
        last_updated,
        serial_numbers: serials,
    }));
}

/// GET `/v1/passes/{passType}/{serial}` — latest signed pass for the device.
#[handler]
pub async fn get_latest_pass(req: &mut Request, res: &mut Response) {
    let Some(kit) = get_wallet_kit() else {
        return unavailable(res);
    };
    let pass_type = req.param::<String>("pass_type").unwrap_or_default();
    let serial = req.param::<String>("serial").unwrap_or_default();
    let token = bearer_apple_pass(req).unwrap_or_default();
    if !kit.verify_auth(&pass_type, &serial, &token) {
        res.status_code(StatusCode::UNAUTHORIZED);
        return;
    }
    match kit.sign_stored(&pass_type, &serial) {
        Ok(bytes) => render_pkpass(res, bytes, &format!("{serial}.pkpass")),
        Err(_) => {
            res.status_code(StatusCode::NOT_FOUND);
        }
    }
}

/// POST `/v1/log` — Wallet posts diagnostics here; we just record them.
#[handler]
pub async fn web_service_log(req: &mut Request, res: &mut Response) {
    if let Ok(body) = req.parse_json::<LogBody>().await {
        for line in body.logs {
            tracing::info!(target: "applewallet::device", "{line}");
        }
    }
    res.status_code(StatusCode::OK);
}
