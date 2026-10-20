use askama::Template;
use salvo::prelude::*;
use serde::Deserialize;

use crate::{
    error::{AppError, AppResult},
    get_bolt_service,
    html::utils::{make_base, BaseTemplateData},
};

#[derive(Template)]
#[template(path = "admin/fleet.html")]
struct FleetTemplate {
    base: BaseTemplateData,
    bolt_logged_in: bool,
    bolt_pending_phone: Option<String>,
    bolt_pending_channel: Option<String>,
    flash: Option<String>,
    flash_kind: String,
}

async fn render_page(
    depot: &mut Depot,
    flash: Option<String>,
    flash_kind: &str,
) -> AppResult<String> {
    let (base, _) = make_base(depot).await;
    let svc = get_bolt_service().await;
    let svc = svc.read().await;
    let bolt_logged_in = svc.is_logged_in();
    drop(svc);

    let pending = PENDING_VERIFICATION.lock().ok().and_then(|g| g.clone());
    let (bolt_pending_phone, bolt_pending_channel) = match pending {
        Some((p, c)) => (Some(p), Some(c)),
        None => (None, None),
    };

    let template = FleetTemplate {
        base,
        bolt_logged_in,
        bolt_pending_phone,
        bolt_pending_channel,
        flash,
        flash_kind: flash_kind.to_string(),
    };
    Ok(template.render()?)
}

#[handler]
pub async fn fleet_page(res: &mut Response, depot: &mut Depot) -> AppResult<()> {
    res.render(Text::Html(render_page(depot, None, "info").await?));
    Ok(())
}

// Verification flow remembers the last phone+channel between the "start" POST
// (which sends an OTP) and the "confirm" POST (which submits the code), so the
// admin only has to fill the code form. One pending verification per server.
static PENDING_VERIFICATION: std::sync::Mutex<Option<(String, String)>> =
    std::sync::Mutex::new(None);

fn set_pending(phone: &str, channel: &str) {
    if let Ok(mut g) = PENDING_VERIFICATION.lock() {
        *g = Some((phone.to_string(), channel.to_string()));
    }
}

fn clear_pending() {
    if let Ok(mut g) = PENDING_VERIFICATION.lock() {
        *g = None;
    }
}

fn pending_phone_channel() -> Option<(String, String)> {
    PENDING_VERIFICATION.lock().ok().and_then(|g| g.clone())
}

#[derive(Deserialize)]
struct StartForm {
    phone: String,
    channel: String,
    #[serde(default)]
    lat: Option<f64>,
    #[serde(default)]
    lng: Option<f64>,
}

#[derive(Deserialize)]
struct ConfirmForm {
    code: String,
}

fn random_device_uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Reuse a persisted device UUID so Bolt sees the admin as the same device
/// across login attempts and restarts.
fn admin_device_uuid() -> String {
    use std::fs;
    use std::path::PathBuf;
    let dir = PathBuf::from(
        crate::get_fleet_data_dir(),
    );
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("device-uuid");
    if let Ok(s) = fs::read_to_string(&path) {
        let trimmed = s.trim().to_string();
        if !trimmed.is_empty() {
            return trimmed;
        }
    }
    let id = random_device_uuid();
    let _ = fs::write(&path, &id);
    id
}

#[handler]
pub async fn bolt_start(
    req: &mut Request,
    res: &mut Response,
    depot: &mut Depot,
) -> AppResult<()> {
    let form: StartForm = match req.parse_form().await {
        Ok(f) => f,
        Err(e) => {
            res.render(Text::Html(
                render_page(depot, Some(format!("Invalid form: {e}")), "error").await?,
            ));
            return Ok(());
        }
    };
    let channel = match form.channel.to_ascii_lowercase().as_str() {
        "sms" | "whatsapp" | "phone" => form.channel.to_ascii_lowercase(),
        other => {
            res.render(Text::Html(
                render_page(
                    depot,
                    Some(format!("Unsupported channel '{other}' (use sms, whatsapp, or phone)")),
                    "error",
                )
                .await?,
            ));
            return Ok(());
        }
    };
    let phone = form.phone.trim().to_string();
    if !phone.starts_with('+') || phone.len() < 7 {
        res.render(Text::Html(
            render_page(
                depot,
                Some("Phone must be in international E.164 format, e.g. +255712345678".into()),
                "error",
            )
            .await?,
        ));
        return Ok(());
    }

    let lat = form.lat.unwrap_or(-6.8160);
    let lng = form.lng.unwrap_or(39.2880);
    let country = bolt::country_infer::infer_country_iso2(lat, lng);
    let timezone = bolt::country_infer::timezone_for_country_iso2(country);
    let device = admin_device_uuid();

    let svc = get_bolt_service().await;
    let result = {
        let mut s = svc.write().await;
        s.start_verification(&phone, &device, lat, lng, country, timezone, &channel)
            .await
    };
    match result {
        Ok(()) => {
            set_pending(&phone, &channel);
            res.render(Text::Html(
                render_page(
                    depot,
                    Some(format!("Verification code sent via {channel} to {phone}")),
                    "success",
                )
                .await?,
            ));
        }
        Err(e) => {
            res.render(Text::Html(
                render_page(depot, Some(format!("Bolt error: {e}")), "error").await?,
            ));
        }
    }
    Ok(())
}

#[handler]
pub async fn bolt_confirm(
    req: &mut Request,
    res: &mut Response,
    depot: &mut Depot,
) -> AppResult<()> {
    let form: ConfirmForm = req
        .parse_form()
        .await
        .map_err(|e| AppError::ValidationError(e.to_string()))?;
    let Some((phone, _ch)) = pending_phone_channel() else {
        res.render(Text::Html(
            render_page(depot, Some("No pending verification — start a new one.".into()), "error")
                .await?,
        ));
        return Ok(());
    };
    let lat = -6.8160_f64;
    let lng = 39.2880_f64;
    let country = bolt::country_infer::infer_country_iso2(lat, lng);
    let timezone = bolt::country_infer::timezone_for_country_iso2(country);

    let svc = get_bolt_service().await;
    let result = {
        let mut s = svc.write().await;
        s.confirm_verification(&phone, form.code.trim(), lat, lng, country, timezone)
            .await
    };
    match result {
        Ok(_) => {
            clear_pending();
            res.render(Text::Html(
                render_page(depot, Some("Bolt session verified and saved.".into()), "success")
                    .await?,
            ));
        }
        Err(e) => {
            res.render(Text::Html(
                render_page(depot, Some(format!("Bolt confirm failed: {e}")), "error").await?,
            ));
        }
    }
    Ok(())
}

#[handler]
pub async fn bolt_logout(res: &mut Response, depot: &mut Depot) -> AppResult<()> {
    clear_pending();
    // Best-effort: replace in-memory service with a fresh one and wipe the
    // persisted session file. We don't have a dedicated logout on the type, so
    // recreate with the same data dir and delete its session file.
    let dir = crate::get_fleet_data_dir();
    let _ = std::fs::remove_file(std::path::PathBuf::from(&dir).join("bolt-session.json"));
    let svc = get_bolt_service().await;
    let mut s = svc.write().await;
    *s = fleet_lib::BoltService::with_data_dir(std::path::PathBuf::from(dir));
    drop(s);
    res.render(Text::Html(
        render_page(depot, Some("Logged out of Bolt.".into()), "info").await?,
    ));
    Ok(())
}
