//! Admin → Rooms: live view of active WebRTC rooms and who is in each one.
//! Data comes from the signaling hub via `/admin/rooms/data` (polled by JS).

use askama::Template;
use salvo::prelude::*;

use crate::error::AppResult;
use crate::html::utils::{make_base, BaseTemplateData};

#[derive(Template)]
#[template(path = "admin/rooms.html")]
struct RoomsTemplate {
    base: BaseTemplateData,
}

/// `GET /admin/rooms`
#[handler]
pub async fn rooms_page(res: &mut Response, depot: &mut Depot) -> AppResult<()> {
    let (base, _) = make_base(depot).await;
    res.render(Text::Html(RoomsTemplate { base }.render()?));
    Ok(())
}
