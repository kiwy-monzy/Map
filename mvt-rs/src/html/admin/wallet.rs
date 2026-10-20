//! Admin → Apple Wallet: browse sample passes, preview/edit their `pass.json`,
//! grab a LAN download URL + QR so an iPhone can add the pass.
//!
//! Renders through the shared admin layout (`admin/layout_admin.html`) like every
//! other admin page. The QR/links point at the PUBLIC `/wallet/...` endpoints
//! (no admin session), built from the detected LAN base URL.

use askama::Template;
use salvo::http::StatusCode;
use salvo::prelude::*;
use serde::Deserialize;

use applewallet::{samples, PKPass};

use crate::error::AppResult;
use crate::get_wallet_kit;
use crate::html::utils::{make_base, BaseTemplateData};

struct SampleCard {
    id: String,
    name: String,
    style: String,
    description: String,
    colour: String,
    download_url: String,
    qr_svg: String,
}

#[derive(Template)]
#[template(path = "admin/wallet.html")]
struct WalletTemplate {
    base: BaseTemplateData,
    configured: bool,
    apns_ready: bool,
    base_url: String,
    pass_type: String,
    samples: Vec<SampleCard>,
}

#[derive(Template)]
#[template(path = "admin/wallet_preview.html")]
struct WalletPreviewTemplate {
    base: BaseTemplateData,
    id: String,
    pass_json: String,
}

/// `GET /admin/wallet`
#[handler]
pub async fn wallet_page(res: &mut Response, depot: &mut Depot) -> AppResult<()> {
    let (base, _) = make_base(depot).await;

    let template = match get_wallet_kit() {
        None => WalletTemplate {
            base,
            configured: false,
            apns_ready: false,
            base_url: String::new(),
            pass_type: String::new(),
            samples: Vec::new(),
        },
        Some(kit) => {
            let lan = kit.config.base_url.trim_end_matches('/').to_string();
            let cards = samples::sample_catalog()
                .into_iter()
                .map(|s| {
                    let download_url = format!("{lan}/wallet/sample/{}.pkpass", s.id);
                    let qr_svg = kit.qr_svg(&download_url).unwrap_or_default();
                    SampleCard {
                        id: s.id,
                        name: s.name,
                        style: s.pass_style,
                        description: s.description,
                        colour: s.colour,
                        download_url,
                        qr_svg,
                    }
                })
                .collect();
            WalletTemplate {
                base,
                configured: true,
                apns_ready: kit.apns_ready(),
                base_url: lan,
                pass_type: kit.config.pass_type_id.clone(),
                samples: cards,
            }
        }
    };

    res.render(Text::Html(template.render()?));
    Ok(())
}

/// `GET /admin/wallet/preview/{id}` — pretty-printed `pass.json` for editing.
#[handler]
pub async fn preview_pass(req: &mut Request, res: &mut Response, depot: &mut Depot) -> AppResult<()> {
    let (base, _) = make_base(depot).await;
    let id = req.param::<String>("id").unwrap_or_default();
    let Some(pass) = samples::sample_pass_by_id(&id) else {
        res.status_code(StatusCode::NOT_FOUND);
        res.render(Text::Plain("Unknown sample"));
        return Ok(());
    };
    let pass_json = serde_json::to_string_pretty(&pass).unwrap_or_default();
    let template = WalletPreviewTemplate { base, id, pass_json };
    res.render(Text::Html(template.render()?));
    Ok(())
}

#[derive(Deserialize)]
struct SignForm {
    pass_json: String,
    filename: Option<String>,
}

/// `POST /admin/wallet/sign` — sign edited `pass.json` and stream the `.pkpass`.
#[handler]
pub async fn sign_edited(req: &mut Request, res: &mut Response) -> AppResult<()> {
    let Some(kit) = get_wallet_kit() else {
        res.status_code(StatusCode::SERVICE_UNAVAILABLE);
        return Ok(());
    };
    let form: SignForm = match req.parse_form().await {
        Ok(f) => f,
        Err(_) => {
            res.status_code(StatusCode::BAD_REQUEST);
            return Ok(());
        }
    };
    // Validate it parses as a pass, then sign the exact bytes.
    if serde_json::from_str::<PKPass>(&form.pass_json).is_err() {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render(Text::Plain("That isn't valid pass.json."));
        return Ok(());
    }
    match kit.sign_json(form.pass_json.as_bytes()) {
        Ok(bytes) => {
            let name = form.filename.unwrap_or_else(|| "pass".into());
            res.headers_mut().insert(
                salvo::http::header::CONTENT_TYPE,
                "application/vnd.apple.pkpass".parse().unwrap(),
            );
            res.headers_mut().insert(
                salvo::http::header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}.pkpass\"").parse().unwrap(),
            );
            res.body(salvo::http::ResBody::Once(bytes::Bytes::from(bytes)));
        }
        Err(e) => {
            tracing::error!("sign edited pass failed: {e}");
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
        }
    }
    Ok(())
}
