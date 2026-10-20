fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut config = prost_build::Config::new();
    let ser = "#[derive(serde::Serialize, serde::Deserialize)]#[serde(default)]";

    // --- info window (detail) ---
    for msg in [
        "marinetraffic.infowindow.InfoWindowJson",
        "marinetraffic.infowindow.InfoWindowData",
        "marinetraffic.infowindow.ShipRow",
    ] {
        config.type_attribute(msg, ser);
    }

    config.field_attribute(
        "marinetraffic.infowindow.InfoWindowJson.result_type",
        r#"#[serde(rename = "type")]"#,
    );
    config.field_attribute(
        "marinetraffic.infowindow.InfoWindowData.area_ships",
        r#"#[serde(rename = "areaShips")]"#,
    );

    let ship_row = "marinetraffic.infowindow.ShipRow";
    for (field, json) in [
        ("lat", "LAT"),
        ("lon", "LON"),
        ("speed", "SPEED"),
        ("course", "COURSE"),
        ("heading", "HEADING"),
        ("elapsed", "ELAPSED"),
        ("destination", "DESTINATION"),
        ("flag", "FLAG"),
        ("length", "LENGTH"),
        ("rot", "ROT"),
        ("shipname", "SHIPNAME"),
        ("shiptype", "SHIPTYPE"),
        ("ship_id", "SHIP_ID"),
        ("width", "WIDTH"),
        ("l_fore", "L_FORE"),
        ("w_left", "W_LEFT"),
        ("invalid_dimensions", "INVALID_DIMENSIONS"),
        ("dwt", "DWT"),
        ("gt_shiptype", "GT_SHIPTYPE"),
    ] {
        config.field_attribute(
            &format!("{ship_row}.{field}"),
            &format!(r#"#[serde(rename = "{json}")]"#),
        );
    }

    // --- mobile tile (map) ---
    for msg in [
        "marinetraffic.tile_mob.GetDataJson4MobResponse",
        "marinetraffic.tile_mob.TileMobVessel",
    ] {
        config.type_attribute(msg, ser);
    }

    config.field_attribute(
        "marinetraffic.tile_mob.GetDataJson4MobResponse.data",
        r#"#[serde(rename = "DATA", default, deserialize_with = "crate::serde_tile::deserialize_data")]"#,
    );
    config.field_attribute(
        "marinetraffic.tile_mob.GetDataJson4MobResponse.cluster",
        r#"#[serde(rename = "CLUSTER")]"#,
    );
    config.field_attribute(
        "marinetraffic.tile_mob.GetDataJson4MobResponse.timestamp",
        r#"#[serde(rename = "TS", alias = "TIMESTAMP", alias = "GENERATED")]"#,
    );
    config.field_attribute(
        "marinetraffic.tile_mob.GetDataJson4MobResponse.station",
        r#"#[serde(rename = "STATION")]"#,
    );

    let tile_v = "marinetraffic.tile_mob.TileMobVessel";
    for (field, json) in [
        ("ship_id", "SHIP_ID"),
        ("lat", "LAT"),
        ("lon", "LON"),
        ("shiptype", "SHIPTYPE"),
        ("speed", "SPEED"),
        ("course", "COURSE"),
        ("heading", "HEADING"),
        ("shipname", "SHIPNAME"),
        ("mmsi", "MMSI"),
        ("rot", "ROT"),
        ("destination", "DESTINATION"),
        ("flag", "FLAG"),
        ("length", "LENGTH"),
        ("width", "WIDTH"),
    ] {
        config.field_attribute(
            &format!("{tile_v}.{field}"),
            &format!(r#"#[serde(rename = "{json}")]"#),
        );
    }

    config.compile_protos(
        &["proto/info_window.proto", "proto/tile_mob.proto"],
        &["proto/"],
    )?;
    Ok(())
}
