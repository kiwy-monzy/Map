//! Non-interactive smoke walk: Dar es Salaam → first district → ward → mtaa →
//! road → house number, printing the POSTCODE and the ADDRESS CODE.
//!
//! Run with: `cargo run --example postcode`

use napa_rs::{NapaClient, Result};

fn main() -> Result<()> {
    let client = NapaClient::new();

    let regions = client.regions()?;
    println!("regions: {}", regions.len());
    let dar = regions
        .iter()
        .find(|r| r.name.eq_ignore_ascii_case("DAR ES SALAAM"))
        .expect("Dar es Salaam region");
    println!("region: {} {} (postcode {:?})", dar.id, dar.name, dar.postcode_str());

    let districts = client.districts(dar.id)?;
    println!("districts: {} (first: {})", districts.len(), districts[0].name);

    let wards = client.wards(districts[0].id)?;
    println!(
        "wards of {}: {} (first: {})",
        districts[0].name,
        wards.len(),
        wards[0].name
    );

    let ward = &wards[0];
    let streets = client.streets(ward.id)?;
    println!(
        "mtaa of {}: {} (first: {})",
        ward.name,
        streets.len(),
        streets.first().map(|s| s.name.as_str()).unwrap_or("—")
    );

    let street = streets.first().expect("a mtaa");
    let roads = client.roads(street.id)?;
    println!(
        "roads of {}: {} (first: {})",
        street.name,
        roads.len(),
        roads.first().map(|r| r.name.as_str()).unwrap_or("—")
    );

    println!(
        "\n=> POSTCODE of {} / {}: {:?}",
        districts[0].name,
        ward.name,
        ward.postcode_str()
    );

    if let Some(road) = roads.first() {
        let addresses = client.addresses(road.id)?;
        println!(
            "addresses of {}: {} (first: {})",
            road.name,
            addresses.len(),
            addresses
                .first()
                .map(|a| a.display())
                .unwrap_or("—".into())
        );
        if let Some(a) = addresses.first() {
            println!("\n=> ADDRESS CODE: {}", a.address_code().unwrap_or("—"));
            println!("=> TRIMMED CODE: {}", a.trimmed_code.as_deref().unwrap_or("—"));
            println!("=> LAT/LON: {:?} / {:?}", a.latitude, a.longitude);
        }
    } else {
        println!("(no roads under this mtaa — address code needs a road)");
    }

    Ok(())
}
